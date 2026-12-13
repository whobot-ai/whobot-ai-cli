use std::process::Command;
fn cli() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_whobot-ai"));
    c.env("WHOBOT_AI_MOUNT", "/nonexistent-whobot-mount");
    c
}
#[test]
fn help_without_disk() {
    assert!(cli().arg("--help").output().unwrap().status.success());
}
#[test]
fn missing_disk_fails_closed() {
    let r = cli()
        .args(["models", "pull", "sensevoice"])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("未挂载"));
}
#[test]
fn international() {
    let r = cli()
        .args(["phone", "+44 20 7946 0958", "--json"])
        .output()
        .unwrap();
    let data: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    assert_eq!(data["region"], "GB");
    assert!(data["prefix_carrier"].is_null());
}
#[test]
fn invalid_phone() {
    assert!(
        !cli()
            .args(["phone", "123"])
            .output()
            .unwrap()
            .status
            .success()
    );
}
#[test]
fn cn_lookup() {
    let dir = std::env::temp_dir().join(format!("whobot-phone-{}", std::process::id()));
    let mut buf = vec![0; 512];
    buf[4..8].copy_from_slice(&512u32.to_le_bytes());
    let record = "北京|北京|100000|010";
    buf[8..8 + record.len()].copy_from_slice(record.as_bytes());
    buf.extend(1380013u32.to_le_bytes());
    buf.extend(8u32.to_le_bytes());
    buf.push(1);
    std::fs::File::create_new(&dir).unwrap();
    std::fs::write(&dir, buf).unwrap();
    let r = cli()
        .env("WHOBOT_PHONE_DB", &dir)
        .args(["phone", "+86 138-0013-8000", "--json"])
        .output()
        .unwrap();
    std::fs::remove_file(dir).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    assert_eq!(data["city"], "北京");
    assert_eq!(data["prefix_carrier"], "中国移动");
}
#[test]
fn isolated_models() {
    let dir = std::env::temp_dir().join(format!("whobot-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let call = |args: &[&str]| {
        cli()
            .env_remove("WHOBOT_AI_MOUNT")
            .env("WHOBOT_AI_HOME", &dir)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(
        !call(&["--offline", "models", "pull", "sensevoice"])
            .status
            .success()
    );
    assert!(!call(&["llm", "hello"]).status.success());
    assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
    let d = dir.join("models/sensevoice");
    std::fs::create_dir_all(&d).unwrap();
    let part = d.join("tokens.txt.part");
    std::fs::write(&part, b"incomplete").unwrap();
    let other = d.join("mine");
    std::fs::write(&other, b"keep").unwrap();
    assert!(!call(&["models", "verify", "sensevoice"]).status.success());
    assert!(
        call(&["models", "clean", "sensevoice", "--dry-run"])
            .status
            .success()
    );
    assert!(part.exists());
    assert!(call(&["models", "clean", "sensevoice"]).status.success());
    assert!(!part.exists());
    assert!(other.exists());
    assert!(!call(&["models", "rm", ".."]).status.success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn downstream_closes_early() {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;
    let (tx, rx) = UnixStream::pair().unwrap();
    drop(rx);
    let result = cli()
        .env_remove("WHOBOT_AI_MOUNT")
        .args(["models", "list"])
        .stdout(OwnedFd::from(tx))
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&result.stderr).contains("panicked"));
}

#[test]
fn default_tts_requests_only_the_small_qwen() {
    let root = std::env::temp_dir().join(format!("tts-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let r = cli()
        .env_remove("WHOBOT_AI_MOUNT")
        .env("WHOBOT_AI_HOME", &root)
        .args(["--offline", "tts", "测试"])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("models pull qwen3-tts-0.6b"));
    std::fs::remove_dir(root).unwrap();
}
