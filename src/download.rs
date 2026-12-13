//! Select a mirror once per pull, using the requesting machine's connection.
use anyhow::{Context, Result, bail, ensure};
use std::{fs, path::Path, process::Command, thread};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hub {
    HuggingFace,
    ModelScope,
}
impl Hub {
    fn url(self, hf: &str) -> Result<String> {
        if self == Self::HuggingFace {
            return Ok(hf.to_owned());
        }
        let (repo, rest) = hf
            .strip_prefix("https://huggingface.co/")
            .and_then(|s| s.split_once("/resolve/"))
            .context("无效模型地址")?;
        let (_, file) = rest.split_once('/').context("无效模型版本")?;
        Ok(format!(
            "https://modelscope.cn/models/{repo}/resolve/master/{file}"
        ))
    }
}

fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args([
        "-q",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "-fsSL",
        "--connect-timeout",
        "5",
    ]);
    c
}

fn speed(hub: Hub, hf: &str, size: u64) -> Option<f64> {
    let bytes = size.min(512 * 1024);
    let out = curl()
        .args([
            "--max-time",
            "5",
            "--max-filesize",
            &bytes.to_string(),
            "--range",
            &format!("0-{}", bytes - 1),
            "-o",
            "/dev/null",
            "-w",
            "%{http_code} %{size_download} %{time_total}",
        ])
        .arg(hub.url(hf).ok()?)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let data = std::str::from_utf8(&out.stdout).ok()?;
    let mut parts = data.split_whitespace();
    let code = parts.next()?;
    if !(code == "206" || code == "200" && bytes == size)
        || parts.next()?.parse::<u64>().ok()? != bytes
    {
        return None;
    }
    let seconds = parts.next()?.parse::<f64>().ok()?;
    (seconds > 0.).then_some(bytes as f64 / seconds)
}

pub struct Mirrors([Hub; 2]);
impl Mirrors {
    pub fn select(hf: &str, size: u64) -> Self {
        let [a, b] = [Hub::HuggingFace, Hub::ModelScope];
        let (x, y) = thread::scope(|s| {
            let h = s.spawn(|| speed(a, hf, size));
            let y = speed(b, hf, size);
            (h.join().unwrap_or(None), y)
        });
        let show = |rate: Option<f64>| {
            rate.map(|r| format!("{:.0} KiB/s", r / 1024.))
                .unwrap_or_else(|| "无有效样本".to_owned())
        };
        let order = if y > x { [b, a] } else { [a, b] };
        eprintln!(
            "Hugging Face {} · ModelScope {} · 优先 {:?}",
            show(x),
            show(y),
            order[0]
        );
        Self(order)
    }
    pub fn fetch(
        &mut self,
        hf: &str,
        size: u64,
        hash: &str,
        part: &Path,
        dest: &Path,
    ) -> Result<()> {
        for i in 0..2 {
            let hub = self.0[i];
            let url = hub.url(hf)?;
            for _ in 0..2 {
                let offset = part.metadata().map_or(0, |m| m.len());
                if offset >= size {
                    if offset == size && crate::store::verify(part, hash).is_ok() {
                        fs::rename(part, dest)?;
                        return Ok(());
                    }
                    fs::remove_file(part)?;
                    continue;
                }
                eprintln!(
                    "{hub:?} · {} · 剩余 {:.1} MiB",
                    dest.file_name().unwrap().to_string_lossy(),
                    (size - offset) as f64 / 1048576.
                );
                let status = curl()
                    .args([
                        "--speed-limit",
                        "1024",
                        "--speed-time",
                        "20",
                        "--max-filesize",
                        &size.to_string(),
                        "-C",
                        "-",
                        "-o",
                    ])
                    .arg(part)
                    .arg(&url)
                    .status()
                    .context("需要 curl")?;
                if !status.success() {
                    if offset > 0 && matches!(status.code(), Some(33 | 36)) {
                        fs::remove_file(part)?;
                        continue;
                    }
                    break;
                }
                if part.metadata()?.len() == size && crate::store::verify(part, hash).is_ok() {
                    fs::rename(part, dest)?;
                    self.0.swap(0, i);
                    return Ok(());
                }
                fs::remove_file(part)?;
                eprintln!("{hub:?} 校验失败");
                if offset == 0 {
                    break;
                }
            }
            if i == 0 {
                eprintln!("切换下载源");
            }
        }
        bail!("两个来源均未完成下载，请重试 models pull")
    }
}
pub fn pull(dir: &Path, files: &[crate::store::Entry]) -> Result<()> {
    let mut missing = Vec::new();
    for (f, n, h, url) in files {
        let dest = dir.join(f);
        let part = dir.join(format!("{f}.part"));
        ensure!(
            !dest.parent().unwrap().is_symlink() && !dest.is_symlink() && !part.is_symlink(),
            "unexpected symlink"
        );
        if dest.metadata().is_ok_and(|m| m.len() == *n) && crate::store::verify(&dest, h).is_ok() {
            continue;
        }
        if part.metadata().is_ok_and(|m| m.len() == *n) && crate::store::verify(&part, h).is_ok() {
            fs::rename(&part, &dest)?;
            continue;
        }
        missing.push((dest, part, *n, h, url));
    }
    missing.sort_by_key(|x| std::cmp::Reverse(x.2));
    let Some(first) = missing.first() else {
        return Ok(());
    };
    let mut mirrors = Mirrors::select(first.4, first.2);
    for (dest, part, n, h, url) in missing {
        fs::create_dir_all(dest.parent().unwrap())?;
        mirrors.fetch(url, n, h, &part, &dest)?;
    }
    Ok(())
}
