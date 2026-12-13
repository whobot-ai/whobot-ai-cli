use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
pub(crate) type Entry = (String, u64, String, String);
pub fn catalog() -> BTreeMap<String, Vec<Entry>> {
    serde_json::from_str(include_str!("../models.json")).unwrap()
}
pub fn home() -> Result<PathBuf> {
    if let Some(mount) = std::env::var_os("WHOBOT_AI_MOUNT") {
        ensure!(
            Command::new("mountpoint")
                .arg("-q")
                .arg(mount)
                .status()?
                .success(),
            "模型盘未挂载"
        );
    }
    let root = if let Some(h) = std::env::var_os("WHOBOT_AI_HOME") {
        let p = PathBuf::from(h);
        ensure!(
            p.is_absolute() && p.is_dir(),
            "WHOBOT_AI_HOME 必须是已存在的绝对目录"
        );
        p
    } else {
        PathBuf::from(std::env::var_os("HOME").context("set WHOBOT_AI_HOME")?)
            .join(".local/share/whobot-ai")
    };
    Ok(root)
}
pub fn ready(dir: &Path, m: &str) -> Result<Vec<PathBuf>> {
    let list = catalog();
    let files = list.get(m).context("未知模型")?;
    files
        .iter()
        .map(|(f, n, _, _)| {
            let p = dir.join(f);
            ensure!(
                p.metadata().is_ok_and(|v| v.len() == *n),
                "缺少模型文件，请执行 whobot-ai models pull {m}"
            );
            Ok(p)
        })
        .collect()
}
pub(crate) fn verify(p: &Path, h: &str) -> Result<()> {
    let mut file = fs::File::open(p)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == h,
        "SHA256 mismatch: {}",
        p.display()
    );
    Ok(())
}
pub fn manage(op: &str, name: Option<String>, offline: bool, dry: bool) -> Result<()> {
    let root = home()?.join("models");
    let list = catalog();
    if op == "list" {
        for (m, files) in list {
            let dir = root.join(&m);
            let size = files
                .iter()
                .map(|(f, _, _, _)| dir.join(f).metadata().map_or(0, |x| x.len()))
                .sum::<u64>();
            println!(
                "{m:16} {:>6.1} / {:>6.1} MiB  {}",
                size as f64 / 1048576.,
                files.iter().map(|x| x.1).sum::<u64>() as f64 / 1048576.,
                if ready(&dir, &m).is_ok() {
                    "ready"
                } else {
                    "-"
                }
            );
        }
        return Ok(());
    }
    let name = name.context("请指定模型")?;
    let files = list.get(&name).context("未知模型")?;
    let dir = root.join(&name);
    if op == "pull" {
        ensure!(!offline, "离线模式禁止下载");
        fs::create_dir_all(&dir)?;
    }
    ensure!(
        !dir.is_symlink() && !root.is_symlink(),
        "unexpected symlink"
    );
    let lock = fs::File::open(&dir).context("模型目录不存在")?;
    lock.try_lock().context("模型正在管理中")?;
    if op == "pull" {
        return crate::download::pull(&dir, files);
    }
    for (f, _, h, _) in files {
        let p = dir.join(f);
        let part = dir.join(format!("{f}.part"));
        ensure!(
            !p.parent().unwrap().is_symlink() && !p.is_symlink() && !part.is_symlink(),
            "unexpected symlink"
        );
        match op {
            "verify" => verify(&p, h)?,
            "rm" | "clean" => {
                for file in [part, p.clone()] {
                    if file.exists() && (op == "rm" || file != p) {
                        println!("{}", file.display());
                        if !dry {
                            fs::remove_file(file)?;
                        }
                    }
                }
            }
            _ => bail!("unknown action"),
        }
    }
    Ok(())
}
pub fn usage() -> Result<()> {
    let root = home()?;
    let mut partial = 0;
    let mut models = 0;
    for (m, files) in catalog() {
        for (f, _, _, _) in files {
            let dir = root.join("models").join(&m);
            partial += dir
                .join(format!("{f}.part"))
                .metadata()
                .map_or(0, |x| x.len());
            models += dir.join(f).metadata().map_or(0, |x| x.len());
        }
    }
    let runtime: u64 = ["runtime", "runtime/tts-cpu"]
        .into_iter()
        .flat_map(|dir| fs::read_dir(root.join(dir)))
        .flatten()
        .flatten()
        .filter_map(|x| x.path().symlink_metadata().ok())
        .filter(|x| x.is_file())
        .map(|x| x.len())
        .sum();
    println!(
        "模型 {:.1} MiB  下载分片 {:.1} MiB  runtime {:.1} MiB",
        models as f64 / 1048576.,
        partial as f64 / 1048576.,
        runtime as f64 / 1048576.
    );
    Ok(())
}
