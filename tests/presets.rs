use std::process::Command;

#[test]
fn presets_only_select_defaults() {
    for (args, expected) in [
        (vec![], ""),
        (vec!["standard"], "sensevoice, qwen3, qwen3-tts-0.6b"),
        (
            vec!["full"],
            "sensevoice, qwen3, qwen3-tts-0.6b, qwen3-embedding",
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_whobot-ai"))
            .args(["--offline", "setup", "--dry-run"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
        let plan = String::from_utf8(out.stdout).unwrap();
        assert_eq!(plan.split(" · ").nth(2).unwrap().trim(), expected);
    }
}

#[test]
fn optional_model_does_not_add_its_default() {
    for name in [
        "whisper",
        "funasr",
        "cohere",
        "cohere-nano",
        "melo",
        "qwen3-tts",
        "qwen3-1.7b",
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_whobot-ai"))
            .args(["--offline", "setup", name, "--dry-run"])
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout)
                .unwrap()
                .split(" · ")
                .nth(2)
                .unwrap()
                .trim(),
            name
        );
    }
}

#[cfg(unix)]
#[test]
fn managed_cli_never_downloads_without_consent() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("whobot-ai");
    std::fs::copy(env!("CARGO_BIN_EXE_whobot-ai"), &bin).unwrap();
    std::fs::write(home.path().join(".whobot-managed"), "").unwrap();
    for args in [vec!["llm", "hi"], vec!["--offline", "llm", "hi"]] {
        let out = Command::new(&bin)
            .args(args)
            .env_remove("WHOBOT_AI_MOUNT")
            .env("WHOBOT_AI_HOME", home.path())
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("setup qwen3"));
        assert!(out.stdout.is_empty());
        assert!(!home.path().join("models").exists());
    }
}
