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
