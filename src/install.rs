use crate::{ASR, LLM, TTS, service, store};
use anyhow::{Context, Result, ensure};
use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::Command,
};

// Package managers own the immutable bundle. Downloaded helpers belong to the user.
pub fn packaged(exe: &Path) -> bool {
    !exe.with_file_name(".whobot-managed").is_file()
        && exe
            .with_file_name("scripts")
            .join("archive.sha256")
            .is_file()
}

pub fn asset(name: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    if packaged(&exe) {
        let home = PathBuf::from(std::env::var_os("HOME").context("缺少 HOME")?);
        ensure!(home.is_absolute(), "HOME 需要绝对路径");
        return Ok(home.join(".local/share/whobot-ai/components").join(name));
    }
    Ok(exe.with_file_name(name))
}

fn component(model: &str) -> &'static str {
    match model {
        LLM | "qwen3-1.7b" => "llm",
        TTS | "qwen3-tts" => "tts",
        service::EMB => "embed",
        "melo" => "melo",
        _ => "asr",
    }
}

// Only direct CLI invocations can ask for downloads. API workers run offline.
pub fn prepare(root: &Path, model: &str, offline: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    if !exe.with_file_name(".whobot-managed").is_file() && !packaged(&exe) {
        return Ok(());
    }
    let runner = match component(model) {
        "llm" => root.join("runtime/llama-completion"),
        "tts" => root.join("runtime/llama-tts"),
        "embed" => root.join("runtime/llama-embedding"),
        _ => asset("whobot-asr")?,
    };
    let dir = root.join("models").join(model);
    if runner.is_file() && store::ready(&dir, model).is_ok() {
        return Ok(());
    }
    let missing: u64 = store::catalog()[model]
        .iter()
        .filter(|(f, n, _, _)| !dir.join(f).metadata().is_ok_and(|m| m.len() == *n))
        .map(|e| e.1)
        .sum();
    let hint = format!("请运行 whobot-ai setup {model}");
    ensure!(
        !offline
            && io::stdin().is_terminal()
            && io::stdout().is_terminal()
            && io::stderr().is_terminal(),
        "{model} 或运行时未安装，{hint}"
    );
    eprint!(
        "安装 {model} 及所需运行时并继续？缺少的模型文件共 {:.1} MiB [y/N] ",
        missing as f64 / 1048576.
    );
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    ensure!(
        matches!(
            answer.trim().to_ascii_lowercase().as_str(),
            "y" | "yes" | "是"
        ),
        "已取消。{hint}"
    );
    ensure!(
        Command::new(exe)
            .args(["setup", model])
            .stdout(io::stderr())
            .status()?
            .success(),
        "安装未完成，{hint} 继续"
    );
    Ok(())
}

pub fn setup(mode: &str, dry_run: bool) -> Result<()> {
    let single = [mode];
    let models: &[&str] = match mode {
        "minimal" | "phone" => &[],
        "standard" => &[ASR, LLM, TTS],
        "full" => &[ASR, LLM, TTS, service::EMB],
        "asr" => &[ASR],
        "llm" => &[LLM],
        "tts" => &[TTS],
        "embed" => &[service::EMB],
        _ if store::catalog().contains_key(mode) => &single,
        _ => anyhow::bail!(
            "请选择 minimal、standard、full、asr、llm、tts、embed 或 whobot-ai models list 中的模型"
        ),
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
        let component = if catalog.contains_key(mode) {
            component(mode)
        } else {
            mode
        };
        manage_install(component)?;
        for m in models {
            store::manage("pull", Some(m.to_string()), false, false)?;
        }
    }
    Ok(())
}
pub fn manage_install(mode: &str) -> Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("找不到安装目录")?;
    let package = packaged(&exe);
    let data = if package {
        ensure!(mode != "uninstall", "请使用原包管理器卸载 whobot-ai");
        let path = asset("phone.dat")?.parent().unwrap().to_owned();
        std::fs::create_dir_all(&path)?;
        path
    } else {
        dir.to_owned()
    };
    let lock = std::fs::File::open(&data)?;
    lock.try_lock().context("正在安装或更新，请稍后重试")?;
    let script = dir.join("scripts/setup.sh");
    ensure!(
        (package || dir.join(".whobot-managed").is_file()) && script.is_file(),
        "此操作仅适用于一键安装版，源码构建请参考 README"
    );
    ensure!(
        Command::new("sh")
            .arg(script)
            .arg(mode)
            .env_remove("WHOBOT_API_KEY")
            .status()?
            .success(),
        "安装管理操作未完成"
    );
    Ok(())
}
