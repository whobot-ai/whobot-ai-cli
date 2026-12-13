use crate::store;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "whobot-ai/whobot-ai-cli";
const DISABLED: &str = ".auto-update-off";
const CHECK: &str = ".update-check";

#[derive(clap::Args)]
#[group(multiple = false)]
pub struct Options {
    /// 只比较版本，不安装
    #[arg(long)]
    check: bool,
    /// 设置或查看自动更新（默认开启）
    #[arg(long, value_parser=["on","off","status"])]
    auto: Option<String>,
    #[arg(long, hide = true)]
    background: bool,
}

fn managed() -> Result<PathBuf> {
    ensure!(
        !crate::install::packaged(&std::env::current_exe()?),
        "请使用原包管理器更新 whobot-ai"
    );
    let home = std::env::var_os("HOME").context("缺少 HOME")?;
    let dir = PathBuf::from(home)
        .join(".local/lib/whobot-ai")
        .canonicalize()
        .context("未找到一键安装目录")?;
    ensure!(
        dir.join(".whobot-managed").is_file() && dir.join("whobot-ai") == std::env::current_exe()?,
        "仅一键安装版支持自更新"
    );
    Ok(dir)
}

fn due(dir: &Path) -> bool {
    !dir.join(DISABLED).exists()
        && fs::metadata(dir.join(CHECK))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|elapsed| elapsed >= Duration::from_secs(86400))
}

pub fn schedule() {
    if !(io::stdin().is_terminal() && io::stdout().is_terminal() && io::stderr().is_terminal()) {
        return;
    }
    let Ok(dir) = managed() else { return };
    if !due(&dir) {
        return;
    }
    let mut child = Command::new(dir.join("whobot-ai"));
    child
        .args(["update", "--background"])
        .env_remove("WHOBOT_API_KEY")
        .env_remove("WHOBOT_DIST_DIR")
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: setsid is async-signal-safe and no allocations occur before exec.
        unsafe {
            child.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    let _ = child.spawn();
}

fn version(s: &str) -> Result<[u64; 3]> {
    let mut v = [0; 3];
    let mut parts = s.split('.');
    for n in &mut v {
        let part = parts.next().context("版本号不完整")?;
        *n = part.parse()?;
        ensure!(part == n.to_string(), "版本号格式错误");
    }
    ensure!(parts.next().is_none(), "仅支持稳定版本");
    Ok(v)
}

fn curl() -> Command {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "--proto",
        "=https",
        "-fsSL",
        "--connect-timeout",
        "5",
        "--max-time",
        "20",
    ])
    .env_remove("WHOBOT_API_KEY");
    cmd
}

fn latest() -> Result<Value> {
    let out = curl()
        .args(["--max-filesize", "1048576"])
        .arg(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .output()?;
    ensure!(out.status.success(), "无法检查 GitHub 稳定版，请稍后重试");
    let release: Value = serde_json::from_slice(&out.stdout)?;
    ensure!(
        release["draft"] == false && release["prerelease"] == false,
        "跳过非正式版本"
    );
    Ok(release)
}

fn lock(dir: &Path) -> Result<File> {
    let file = File::open(dir)?;
    file.try_lock().context("正在安装或更新，请稍后重试")?;
    ensure!(managed()? == dir, "安装目录已变化");
    Ok(file)
}

fn apply(dir: &Path, release: &Value, tag: &str, background: bool) -> Result<()> {
    let digest = release["assets"]
        .as_array()
        .context("缺少发布附件")?
        .iter()
        .find(|a| a["name"] == "install.sh")
        .and_then(|a| a["digest"].as_str())
        .and_then(|s| s.strip_prefix("sha256:"))
        .context("缺少安装脚本 SHA-256，已停止更新")?;
    let tmp = tempfile::tempdir_in(dir.parent().context("安装路径错误")?)?;
    let script = tmp.path().join("install.sh");
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/install.sh");
    ensure!(
        curl()
            .args(["--max-filesize", "1048576", "-o"])
            .arg(&script)
            .arg(url)
            .status()?
            .success(),
        "安装脚本下载失败"
    );
    store::verify(&script, digest)?;
    let _lock = lock(dir)?;
    if background && dir.join(DISABLED).exists() {
        return Ok(());
    }
    let result = Command::new("sh")
        .arg(script)
        .env_remove("WHOBOT_API_KEY")
        .env_remove("WHOBOT_DIST_DIR")
        .env("WHOBOT_NO_PATH", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    ensure!(result.success(), "更新失败，请重新运行 whobot-ai update");
    let out = Command::new(dir.join("whobot-ai"))
        .arg("--version")
        .output()?;
    ensure!(
        out.status.success()
            && String::from_utf8_lossy(&out.stdout).trim() == format!("whobot-ai {}", &tag[1..]),
        "更新后的版本验证失败"
    );
    println!("已更新到 {tag}，下次运行生效");
    Ok(())
}

pub fn run(opt: Options, offline: bool) -> Result<()> {
    if let Some(mode) = opt.auto {
        let dir = managed()?;
        let _lock = lock(&dir)?;
        let flag = dir.join(DISABLED);
        match mode.as_str() {
            "on" if flag.exists() => fs::remove_file(&flag)?,
            "off" => fs::write(&flag, "")?,
            _ => {}
        }
        println!(
            "自动更新 · {}",
            if flag.exists() {
                "已关闭"
            } else {
                "已开启，每 24 小时最多检查一次"
            }
        );
        return Ok(());
    }
    ensure!(!offline, "--offline 禁止联网检查或更新");
    let dir = if opt.check { None } else { Some(managed()?) };
    if let Some(dir) = &dir {
        let _lock = lock(dir)?;
        if opt.background && !due(dir) {
            return Ok(());
        }
        fs::write(dir.join(CHECK), "")?;
    }
    let release = latest()?;
    let tag = release["tag_name"].as_str().context("缺少版本号")?;
    let new = version(tag.strip_prefix('v').context("无效版本标签")?)?;
    println!("当前版本 v{VERSION} · 最新稳定版 {tag}");
    if new <= version(VERSION)? {
        println!("无需更新");
    } else if let Some(dir) = dir {
        apply(&dir, &release, tag, opt.background)?;
    } else {
        println!("有新版本，运行 whobot-ai update 即可更新");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_stable_versions_only() {
        assert!(version("0.10.0").unwrap() > version("0.9.99").unwrap());
        for s in ["1", "1.0", "1.2.3-beta", "1.0.0/other", "01.0.0", "1.2.3.4"] {
            assert!(version(s).is_err());
        }
    }
}
