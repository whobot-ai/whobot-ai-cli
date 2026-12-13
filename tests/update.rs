#![cfg(unix)]
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn update_policy_and_integrity() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let dir = root.join(".local/lib/whobot-ai");
    fs::create_dir_all(&dir).unwrap();
    let bin = dir.join("whobot-ai");
    fs::copy(env!("CARGO_BIN_EXE_whobot-ai"), &bin).unwrap();
    fs::write(dir.join(".whobot-managed"), "").unwrap();
    let curl = root.join("curl");
    fs::write(&curl, r#"#!/bin/sh
set -eu
test -z "${WHOBOT_API_KEY:-}"
while [ $# -gt 0 ]; do
 case "$1" in
 -o) shift; out=$1;;
 https://*) url=$1;;
 esac
 shift
done
echo "$url" >> "$HOME/log"
case "$url" in
 https://api.github.com/repos/whobot-ai/whobot-ai-cli/releases/latest) cat "$HOME/release";;
 https://github.com/whobot-ai/whobot-ai-cli/releases/download/v99.0.0/install.sh) cp "$HOME/installer" "$out";;
 *) exit 22;;
esac
"#).unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let installer = r#"set -eu
test -z "${WHOBOT_DIST_DIR:-}"
echo applied > "$HOME/applied"
printf '#!/bin/sh\necho whobot-ai 99.0.0\n' > "$HOME/new"
chmod +x "$HOME/new"
mv "$HOME/new" "$HOME/.local/lib/whobot-ai/whobot-ai"
"#;
    fs::write(root.join("installer"), installer).unwrap();
    let digest = format!("sha256:{:x}", Sha256::digest(installer));
    let release = |tag: &str, hash: &str| {
        let data = serde_json::json!({"tag_name":tag,"draft":false,"prerelease":false,
        "assets":[{"name":"install.sh","digest":hash}]});
        fs::write(root.join("release"), data.to_string()).unwrap();
    };
    let run = |args: &[&str]| {
        Command::new(&bin)
            .env("HOME", root)
            .env("PATH", format!("{}:/usr/bin:/bin", root.display()))
            .env("WHOBOT_API_KEY", "dummy")
            .env("WHOBOT_DIST_DIR", "ignore")
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    };
    release("v99.0.0", &digest);
    assert!(!run(&["--offline", "update"]));
    assert!(!run(&["--offline", "update", "--check"]));
    assert!(!run(&["update", "--check", "--auto", "on"]));
    assert!(run(&["--offline", "update", "--auto", "off"]));
    assert!(run(&["update", "--background"]));
    assert!(run(&["phone", "+442079460958"]));
    assert!(!root.join("log").exists());
    assert!(run(&["update", "--check"]));
    assert!(run(&["update", "--auto", "on"]));
    release("v0.0.1", &digest);
    assert!(run(&["update", "--background"]));
    assert!(run(&["update", "--background"]));
    release(concat!("v", env!("CARGO_PKG_VERSION")), &digest);
    assert!(run(&["update"]));
    assert_eq!(
        fs::read_to_string(root.join("log"))
            .unwrap()
            .lines()
            .count(),
        3
    );
    release("v99.0.0", "sha256:bad");
    assert!(!run(&["update"]));
    assert!(!root.join("applied").exists());
    release("v99.0.0", &digest);
    fs::remove_file(dir.join(".update-check")).unwrap();
    assert!(run(&["update", "--background"]));
    assert!(root.join("applied").exists());
}
