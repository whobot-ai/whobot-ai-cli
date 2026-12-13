use anyhow::{Context, Result, ensure};
use clap::Args;
use std::{
    process::{Command, Stdio},
    time::Instant,
};

#[derive(Args)]
pub struct Options {
    /// Task to measure. ASR requires a local file.
    #[arg(value_parser=["asr","tts","llm","embed","phone"])]
    task: String,
    /// Audio path, phone number or prompt
    input: Option<String>,
    #[arg(short, long)]
    model: Option<String>,
    #[arg(long,default_value_t=3,value_parser=clap::value_parser!(u32).range(1..=50))]
    runs: u32,
}

pub fn run(opts: Options, threads: &str) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut times = vec![];
    let task = opts.task.as_str();
    let input = match task {
        "asr" => opts.input.context("请指定音频文件")?,
        "phone" => opts.input.unwrap_or_else(|| "13800138000".into()),
        _ => opts
            .input
            .unwrap_or_else(|| "你好，欢迎使用语音助手。".into()),
    };
    ensure!(
        task != "phone"
            || input
                .chars()
                .all(|c| c.is_ascii_digit() || "+- ()".contains(c)),
        "请输入单个号码"
    );
    ensure!(task != "llm" || input != "chat", "请指定非交互提示");
    for i in 0..opts.runs {
        let mut c = Command::new(std::env::current_exe()?);
        c.args(["--offline", "-t", threads, task]);
        if let Some(m) = &opts.model {
            c.arg(format!("--model={m}"));
        }
        if task == "tts" {
            c.arg("-o").arg(dir.path().join(format!("{i}.wav")));
        }
        if task == "llm" {
            c.args(["-n", "64"]);
        }
        c.args(["--", &input])
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        let start = Instant::now();
        let status = c.status()?;
        times.push(start.elapsed().as_micros() as f64 / 1000.0);
        ensure!(status.success(), "基准测试失败");
    }
    times.sort_unstable_by(f64::total_cmp);
    let n = times.len();
    let median = (times[n / 2] + times[(n - 1) / 2]) / 2.;
    println!(
        "{}",
        serde_json::json!({"task":task,"model":opts.model,"threads":threads.parse::<u32>()?,"runs":n,"median_ms":median,"max_ms":times[n-1],"times_ms":times})
    );
    Ok(())
}
