use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
};
#[derive(Parser)]
struct Args {
    dir: PathBuf,
    model: String,
    file: PathBuf,
    language: String,
    threads: i32,
    #[arg(long)]
    hotword: Option<String>,
    #[arg(long)]
    text: Option<String>,
}
fn cut(s: &[f32]) -> usize {
    // Split at the quietest 40 ms in the last four seconds.
    let start = s.len() - 64000;
    start
        + s[start..]
            .as_chunks::<640>()
            .0
            .iter()
            .enumerate()
            .map(|(i, c)| (i, c.iter().map(|x| x * x).sum::<f32>()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
            * 640
        + 320
}
fn main() -> Result<()> {
    let a = Args::parse();
    let path = |name: &str| Some(a.dir.join(name).to_string_lossy().into_owned());
    if a.model == "melo" {
        use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig};
        let mut config = OfflineTtsConfig::default();
        config.model.num_threads = a.threads;
        config.model.provider = Some("cpu".into());
        let v = &mut config.model.vits;
        v.model = path("model.int8.onnx");
        v.lexicon = path("lexicon.txt");
        v.tokens = path("tokens.txt");
        config.rule_fsts = Some(
            ["phone.fst", "date.fst", "number.fst", "new_heteronym.fst"]
                .iter()
                .filter_map(|f| path(f))
                .collect::<Vec<_>>()
                .join(","),
        );
        let engine = OfflineTts::create(&config).context("Melo initialization failed")?;
        let audio = engine
            .generate_with_config(
                &a.text.context("missing text")?,
                &GenerationConfig::default(),
                None::<fn(&[f32], f32) -> bool>,
            )
            .context("synthesis failed")?;
        ensure!(
            !a.file.exists() && audio.save(a.file.to_str().context("invalid path")?),
            "cannot save WAV"
        );
        return Ok(());
    }
    let mut c = OfflineRecognizerConfig::default();
    let m = &mut c.model_config;
    m.num_threads = a.threads;
    m.provider = Some("cpu".into());
    let lang = Some(a.language);
    match a.model.as_str() {
        "sensevoice" => {
            m.tokens = path("tokens.txt");
            m.sense_voice.model = path("model.int8.onnx");
            m.sense_voice.language = lang;
            m.sense_voice.use_itn = true;
        }
        "funasr" => {
            let f = &mut m.funasr_nano;
            f.encoder_adaptor = path("encoder_adaptor.int8.onnx");
            f.embedding = path("embedding.int8.onnx");
            f.llm = path("llm.int8.onnx");
            f.tokenizer = path("Qwen3-0.6B");
            f.language = lang.map(|s| match s.as_str() {
                "zh" => "中文".into(),
                "en" => "英文".into(),
                "ja" => "日文".into(),
                _ => s,
            });
            f.max_new_tokens = 256;
            f.temperature = 0.000001;
            f.hotwords = a.hotword;
            f.itn = 1;
        }
        "whisper" => {
            m.tokens = path("tiny-tokens.txt");
            m.whisper.encoder = path("tiny-encoder.int8.onnx");
            m.whisper.decoder = path("tiny-decoder.int8.onnx");
            m.whisper.task = Some("transcribe".into());
            m.whisper.language = lang;
        }
        "cohere" | "cohere-nano" => {
            m.tokens = path("tokens.txt");
            let f = &mut m.cohere_transcribe;
            f.encoder = path("encoder.onnx");
            f.decoder = path("decoder.onnx");
            f.language = lang;
            f.use_punct = true;
            f.use_itn = true;
        }
        _ => bail!("unknown model"),
    }
    let rec = OfflineRecognizer::create(&c).context("cannot load model")?;
    let pipe = a.file == std::path::Path::new("-");
    let local = std::env::current_exe()?.with_file_name("ffmpeg");
    let mut decoder = Command::new(if local.is_file() {
        local
    } else {
        PathBuf::from("ffmpeg")
    })
    .args([
        "-nostdin",
        "-v",
        "error",
        "-protocol_whitelist",
        if pipe { "pipe" } else { "file,pipe" },
        "-i",
    ])
    .arg(if pipe {
        PathBuf::from("pipe:0")
    } else {
        a.file.canonicalize()?
    })
    .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
    .stdout(Stdio::piped())
    .spawn()
    .context("install ffmpeg")?;
    let mut reader = decoder.stdout.take().unwrap();
    let mut buf = vec![0u8; 24 * 16000 * 2];
    let mut seen = false;
    let mut used = 0;
    let result = (|| -> Result<()> {
        loop {
            let n = reader.read(&mut buf[used..])?;
            used += n;
            if n != 0 && used < buf.len() {
                continue;
            }
            if used == 0 {
                break;
            }
            let samples: Vec<f32> = buf[..used]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.)
                .collect();
            let end = if n == 0 { samples.len() } else { cut(&samples) };
            seen = true;
            if samples[..end].iter().any(|x| x.abs() > 0.0001) {
                let s = rec.create_stream();
                s.accept_waveform(16000, &samples[..end]);
                rec.decode(&s);
                let text = s.get_result().context("ASR failed")?.text;
                writeln!(std::io::stdout(), "{}", text.trim())?;
            }
            buf.copy_within(2 * end..used, 0);
            used -= 2 * end;
            if n == 0 {
                break;
            }
        }
        Ok(())
    })();
    drop(reader);
    let status = decoder.wait()?;
    result?;
    ensure!(seen && status.success(), "invalid or empty audio");
    Ok(())
}
#[test]
fn quiet_boundary() {
    let mut x = vec![1.; 384000];
    x[340000..342000].fill(0.);
    assert!((340000..342000).contains(&cut(&x)));
}
