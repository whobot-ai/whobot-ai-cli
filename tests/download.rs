#![cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn fastest_mirror_and_integrity_fallback() {
    let root = std::env::temp_dir().join(format!("mirror-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let curl = root.join("curl");
    fs::write(
        &curl,
        r#"#!/bin/sh
probe=no
while [ $# -gt 0 ]; do
 case "$1" in
 --range) probe=yes; shift; bytes=${1#0-};;
 -o) shift; out=$1;;
 https://*) url=$1;;
 esac
 shift
done
case "$url" in
 https://huggingface.co/*) hub=hf; sec=1.8;;
 https://modelscope.cn/*) hub=ms; sec=0.2;;
 *) exit 3;;
esac
if [ "$probe" = yes ]; then
 echo "206 $((bytes+1)) $sec"; exit 0
fi
echo "$hub" >>"$WHOBOT_AI_HOME/order"
if [ "$hub" = ms ]; then echo bad >"$out"; exit 0; fi
exit 22
"#,
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let pull = || {
        Command::new(env!("CARGO_BIN_EXE_whobot-ai"))
            .env_remove("WHOBOT_AI_MOUNT")
            .env("WHOBOT_AI_HOME", &root)
            .env("PATH", &root)
            .args(["models", "pull", "sensevoice"])
            .output()
            .unwrap()
    };
    assert!(!pull().status.success());
    assert_eq!(fs::read_to_string(root.join("order")).unwrap(), "ms\nhf\n");
    assert!(!root.join("models/sensevoice/model.int8.onnx").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn non_download_commands_never_probe() {
    let root = std::env::temp_dir().join(format!("cached-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let curl = root.join("curl");
    fs::write(
        &curl,
        "#!/bin/sh\necho network >> \"$WHOBOT_AI_HOME/event\"\nexit 22\n",
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_whobot-ai"))
            .env_remove("WHOBOT_AI_MOUNT")
            .env("WHOBOT_AI_HOME", &root)
            .env("PATH", &root)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(run(&["models", "list"]).status.success());
    assert!(!run(&["tts", "离线"]).status.success());
    assert!(
        !run(&["--offline", "models", "pull", "qwen3-tts-0.6b"])
            .status
            .success()
    );
    assert!(!root.join("event").exists());
    std::fs::remove_dir_all(root).unwrap();
}
