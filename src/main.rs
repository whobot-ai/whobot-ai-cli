mod bench;
mod download;
mod phone;
mod service;
mod store;
use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use std::{
    fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const ASR: &str = "sensevoice";
const LLM: &str = "qwen3";
const TTS: &str = "qwen3-tts-0.6b";
#[derive(Parser)]
#[command(version, about = "WhoBot AI · local CPU tools")]
struct Cli {
    #[command(subcommand)]
    cmd: Task,
    /// Never download files
    #[arg(long, global = true)]
    offline: bool,
    /// CPU inference threads (default up to 4)
    #[arg(short='t',long,global=true,value_parser=clap::value_parser!(u32).range(1..=64))]
    threads: Option<u32>,
}
#[derive(Subcommand)]
enum Task {
    /// Install a preset or add one capability and its default model
    Setup {
        #[arg(default_value="minimal",value_parser=["minimal","standard","full","phone","asr","llm","tts","embed","melo"])]
        mode: String,
        /// Print the model plan without downloading or installing
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove the managed CLI, preserving models and runtime data
    Uninstall,
    /// Offline number lookup
    Phone(phone::Options),
    /// Measure end-to-end time using installed models
    Bench(bench::Options),
    /// Start a loopback HTTP API, one inference request at a time
    Serve {
        #[arg(long, default_value_t = 8080)]
        port: u16,
    },
    /// Run a local MCP server over stdin/stdout
    Mcp,
    /// Embed a text string or stdin with Qwen3
    Embed { text: Option<String> },
    /// Manage individual model weights
    Models {
        #[arg(value_parser=["list","pull","verify","rm","clean"])]
        action: String,
        name: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        disk: bool,
    },
    /// Transcribe local media via ffmpeg
    Asr {
        file: PathBuf,
        #[arg(short,long,default_value=ASR,value_parser=["sensevoice","funasr","whisper","cohere","cohere-nano"])]
        model: String,
        #[arg(short, long, default_value = "zh")]
        language: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        hotword: Option<String>,
    },
    /// Generate text from a question, stdin or "chat"
    Llm {
        text: Option<String>,
        #[arg(long)]
        prompt: Option<String>,
        #[arg(short,long,default_value=LLM,value_parser=["qwen3","qwen3-1.7b"])]
        model: String,
        #[arg(short='n',long,default_value="256",value_parser=clap::value_parser!(u32).range(1..=4096))]
        tokens: u32,
        #[arg(long)]
        perf: bool,
    },
    /// Synthesize WAV on CPU (Qwen3-TTS 0.6B by default)
    Tts {
        #[arg(short,long,default_value=TTS,value_parser=["qwen3-tts-0.6b","qwen3-tts","melo"])]
        model: String,
        /// Qwen3-TTS sampling seed (42, or 43 for very short Chinese 0.6B prompts)
        #[arg(long)]
        seed: Option<u32>,
        text: Option<String>,
        #[arg(short, long, default_value = "output.wav")]
        output: PathBuf,
        #[arg(short, long, default_value = "zh")]
        language: String,
    },
    /// Show local runtime paths
    Doctor,
}
fn input(s: Option<String>) -> Result<String> {
    let mut text = String::new();
    if let Some(t) = s {
        text = t
    } else {
        io::stdin().read_to_string(&mut text)?;
    }
    ensure!(!text.trim().is_empty(), "请输入文本");
    Ok(text)
}
fn runtime(root: &Path, name: &str) -> Command {
    if name == "ffmpeg"
        && let Ok(exe) = std::env::current_exe()
        && exe.with_file_name(name).is_file()
    {
        return Command::new(exe.with_file_name(name));
    }
    let p = root.join("runtime").join(name);
    if p.exists() {
        let mut cmd = Command::new(&p);
        // The optional CPU library is ABI-matched to the bundled llama-tts only.
        let cpu = root.join("runtime/tts-cpu");
        if name == "llama-tts" && cpu.join("libmtmd.so.1").is_file() {
            let mut paths = vec![cpu, root.join("runtime")];
            if let Some(search) = std::env::var_os("LD_LIBRARY_PATH") {
                paths.extend(std::env::split_paths(&search));
            }
            if let Ok(search) = std::env::join_paths(paths) {
                cmd.env("LD_LIBRARY_PATH", search);
            }
        }
        cmd
    } else {
        Command::new(name)
    }
}
fn files(root: &Path, m: &str) -> Result<Vec<PathBuf>> {
    let size = store::catalog()[m].iter().map(|e| e.1).sum::<u64>() as f64 / 1048576.;
    store::ready(&root.join("models").join(m), m)
        .with_context(|| format!("{m} ({size:.1} MiB) 尚未就绪，使用 whobot-ai models pull {m}"))
}
fn setup(mode: &str, dry_run: bool) -> Result<()> {
    let models: &[&str] = match mode {
        "minimal" | "phone" => &[],
        "standard" => &[ASR, LLM, TTS],
        "full" => &[ASR, LLM, TTS, service::EMB],
        "asr" => &[ASR],
        "llm" => &[LLM],
        "tts" => &[TTS],
        "embed" => &[service::EMB],
        "melo" => &["melo"],
        _ => anyhow::bail!("未知安装模式"),
    };
    let catalog = store::catalog();
    let bytes: u64 = models.iter().flat_map(|m| &catalog[*m]).map(|f| f.1).sum();
    println!(
        "{mode} · 模型总量 {:.1} MiB · {}",
        bytes as f64 / 1048576.,
        models.join(", ")
    );
    if !dry_run {
        if !models.is_empty() {
            store::home()?;
        }
        manage_install(mode)?;
        for m in models {
            store::manage("pull", Some(m.to_string()), false, false)?;
        }
    }
    Ok(())
}
fn manage_install(mode: &str) -> Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("找不到安装目录")?;
    let script = dir.join("scripts/setup.sh");
    ensure!(
        dir.join(".whobot-managed").is_file() && script.is_file(),
        "此操作仅适用于一键安装版，源码构建请参考 README"
    );
    ensure!(
        Command::new("sh").arg(script).arg(mode).status()?.success(),
        "安装管理操作未完成"
    );
    Ok(())
}
fn main() -> Result<()> {
    // SAFETY: restore standard Unix pipeline behavior before starting any threads.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args = Cli::parse();
    let threads = args
        .threads
        .unwrap_or_else(|| {
            std::thread::available_parallelism().map_or(1, |x| x.get().min(4) as u32)
        })
        .to_string();
    match args.cmd {
        Task::Setup { mode, dry_run } => {
            ensure!(dry_run || !args.offline, "--offline 禁止安装组件");
            setup(&mode, dry_run)?;
        }
        Task::Uninstall => manage_install("uninstall")?,
        Task::Phone(opt) => phone::run(opt)?,
        Task::Bench(opt) => bench::run(opt, &threads)?,
        Task::Serve { port } => service::http(port, &threads)?,
        Task::Mcp => service::mcp(&threads)?,
        Task::Embed { text } => println!(
            "{}",
            service::embed(&serde_json::Value::String(input(text)?), &threads)?
        ),
        Task::Models {
            action,
            name,
            dry_run,
            disk,
        } => {
            ensure!(!disk || action == "list", "--disk 仅限 list");
            if disk {
                store::usage()?;
            }
            ensure!(
                !dry_run || matches!(action.as_str(), "rm" | "clean"),
                "--dry-run 仅限 rm/clean"
            );
            store::manage(&action, name, args.offline, dry_run)?;
        }
        Task::Doctor => {
            let root = store::home()?;
            println!("home: {}\nthreads: {threads}", root.display());
            println!(
                "whobot-asr: {}",
                std::env::current_exe()?
                    .with_file_name("whobot-asr")
                    .exists()
            );
            for name in ["ffmpeg", "llama-completion", "llama-tts", "llama-embedding"] {
                println!(
                    "{name}: {}",
                    runtime(&root, name)
                        .arg(if name == "ffmpeg" {
                            "-version"
                        } else {
                            "--version"
                        })
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .is_ok_and(|s| s.success())
                );
            }
        }
        Task::Asr {
            file,
            model,
            language,
            output,
            hotword,
        } => {
            ensure!(file.is_file() || file == Path::new("-"), "输入文件不存在");
            ensure!(
                hotword.is_none() || model == "funasr",
                "--hotword 仅限 funasr"
            );
            let root = store::home()?;
            files(&root, &model)?;
            let mut cmd = Command::new(std::env::current_exe()?.with_file_name("whobot-asr"));
            cmd.arg(root.join("models").join(&model))
                .arg(&model)
                .arg(file)
                .arg(language)
                .arg(threads);
            if let Some(h) = hotword {
                cmd.arg("--hotword").arg(h);
            }
            if let Some(out) = output {
                ensure!(
                    out.extension().is_some_and(|x| x == "txt"),
                    "当前仅支持 .txt"
                );
                let f = fs::File::create_new(&out)?;
                if !cmd.stdout(f).status().is_ok_and(|v| v.success()) {
                    fs::remove_file(out)?;
                    anyhow::bail!("转写失败，请检查 whobot-asr 和 ffmpeg")
                }
            } else {
                ensure!(
                    cmd.status().context("请安装 whobot-asr")?.success(),
                    "转写失败"
                );
            }
        }
        Task::Llm {
            text,
            prompt,
            model,
            tokens,
            perf,
        } => {
            let root = store::home()?;
            let paths = files(&root, &model)?;
            let chat =
                text.as_deref() == Some("chat") || (text.is_none() && io::stdin().is_terminal());
            let mut history = String::new();
            if let Some(p) = prompt {
                history = format!("<|im_start|>system\n{p}<|im_end|>\n");
            }
            loop {
                let q = if chat {
                    eprint!("> ");
                    let mut s = String::new();
                    if io::stdin().read_line(&mut s)? == 0 || s.trim() == "/exit" {
                        break;
                    }
                    if s.trim().is_empty() {
                        continue;
                    }
                    s
                } else {
                    input(text.clone())?
                };
                if std::env::var_os("WHOBOT_CHAT_TEMPLATE").is_none() {
                    history.push_str("<|im_start|>user\n");
                }
                history.push_str(q.trim());
                history.push_str("<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n");
                ensure!(history.len() < 16000, "上下文过长，请重新开始对话");
                let mut cmd = runtime(&root, "llama-completion");
                cmd.arg("-m").arg(&paths[0]).args([
                    "--no-conversation",
                    "--no-display-prompt",
                    "--no-warmup",
                    "--simple-io",
                    "-c",
                    "4096",
                    "-b",
                    "128",
                    "-ub",
                    "128",
                    "-ngl",
                    "0",
                    "-t",
                    &threads,
                    "-n",
                    &tokens.to_string(),
                    "-p",
                    &history,
                ]);
                if !perf {
                    cmd.stderr(Stdio::null());
                }
                let mut child = cmd
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .spawn()
                    .context("请安装 llama-completion")?;
                let mut reader = child.stdout.take().unwrap();
                let mut response = Vec::new();
                let mut pending = Vec::new();
                let marker = b" [end of text]";
                let mut buf = [0; 4096];
                let mut stdout = io::stdout().lock();
                loop {
                    let n = reader.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    pending.extend_from_slice(&buf[..n]);

                    while let Some(idx) = pending.windows(marker.len()).position(|w| w == marker) {
                        pending.drain(idx..idx + marker.len());
                    }
                    let keep = (0..marker.len().min(pending.len() + 1))
                        .rev()
                        .find(|&k| pending.ends_with(&marker[..k]))
                        .unwrap();
                    let emit = pending.len() - keep;
                    stdout.write_all(&pending[..emit])?;
                    stdout.flush()?;
                    response.extend(pending.drain(..emit));
                }
                stdout.write_all(&pending)?;
                response.extend(pending);
                ensure!(child.wait()?.success(), "生成失败，使用 --perf 查看详情");
                let response = std::str::from_utf8(&response)?.trim();
                writeln!(stdout)?;
                if !chat {
                    break;
                }
                history.push_str(response);
                history.push_str("<|im_end|>\n");
            }
        }
        Task::Tts {
            model,
            seed,
            text,
            output,
            language,
        } => {
            let root = store::home()?;
            let paths = files(&root, &model)?;
            let text = input(text)?;
            ensure!(!output.exists() && !output.is_symlink(), "输出文件已存在");
            let ok = if model == "melo" {
                ensure!(seed.is_none(), "--seed 仅限 Qwen3-TTS");
                ensure!(matches!(language.as_str(), "zh" | "en"), "Melo 支持 zh/en");
                Command::new(std::env::current_exe()?.with_file_name("whobot-asr"))
                    .arg(root.join("models/melo"))
                    .arg("melo")
                    .arg(&output)
                    .arg(&language)
                    .arg(&threads)
                    .arg("--text")
                    .arg(&text)
                    .status()
                    .context("请安装 whobot-asr")?
            } else {
                // Seed 42 can exhaust the context on short greetings such as “你好。”.
                let default_seed =
                    if model == TTS && language == "zh" && text.trim().chars().count() <= 4 {
                        43
                    } else {
                        42
                    };
                runtime(&root, "llama-tts")
                    .arg("-m")
                    .arg(&paths[0])
                    .arg("-mm")
                    .arg(&paths[1])
                    .args([
                        "-s",
                        &seed.unwrap_or(default_seed).to_string(),
                        "-fit",
                        "off",
                        "--no-repack",
                        "-c",
                        if text.len() <= 180 { "512" } else { "2048" },
                        "-b",
                        "64",
                        "-ub",
                        "64",
                        "--tts-lang",
                        &language,
                        "-t",
                        &threads,
                        "-ngl",
                        "0",
                        "-p",
                        &text,
                        "-o",
                    ])
                    .arg(&output)
                    .stdout(Stdio::null())
                    .status()
                    .context("请安装 llama-tts")?
            };
            ensure!(
                ok.success() && output.metadata()?.len() > 44,
                "语音合成失败"
            );
            println!("{}", output.display());
        }
    }
    io::stdout().flush()?;
    Ok(())
}
