use std::io::Write;
use std::process::{Command, Stdio};
fn run(args: &[&str], data: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_whobot-ai"))
        .arg("phone")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(data.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
const CSV: &str = "name,手机号\r\n\"甲,乙\",13800138000\r\n丙,+86 13800138000\r\n丁,123\r\n";
#[test]
fn batch() {
    let r = run(&["dedup", "-"], CSV);
    assert!(r.status.success());
    let out = String::from_utf8(r.stdout).unwrap();
    assert!(out.contains("\"甲,乙\"") && !out.contains("丙") && out.contains("丁,123"));
    let r = run(&["mask", "-"], CSV);
    let m = String::from_utf8(r.stdout).unwrap();
    assert!(m.contains("138****8000") && !m.contains("13800138000") && m.contains("丁,****"));
    let r = run(&["normalize", "-", "--json"], CSV);
    let rows = std::str::from_utf8(&r.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["手机号"], "+8613800138000");
    assert_eq!(rows[2]["valid"], false);
}
#[test]
fn rejects_ambiguous_columns_and_never_clobbers() {
    assert!(!run(&["mask", "-"], "phone,手机\n1,2\n").status.success());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file.csv");
    std::fs::write(&path, "keep").unwrap();
    assert!(
        !run(&["validate", "-", "-o", path.to_str().unwrap()], CSV)
            .status
            .success()
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "keep");
}
