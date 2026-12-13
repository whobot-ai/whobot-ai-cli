use std::{
    io::Write,
    process::{Command, Stdio},
};
#[test]
fn mcp_handshake_and_errors_work_without_weights() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_whobot-ai"))
        .arg("mcp")
        .env("WHOBOT_AI_MOUNT", "/nonexistent-whobot-mount")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"phone","arguments":{"number":"+442079460958"}}}
{"jsonrpc":"2.0","id":4,"method":"unknown"}
"#).unwrap();
    let out = c.wait_with_output().unwrap();
    assert!(out.status.success());
    let v = std::str::from_utf8(&out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(v.len(), 4);
    assert_eq!(v[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(v[1]["result"]["tools"].as_array().unwrap().len(), 6);
    assert!(
        v[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("GB")
    );
    assert_eq!(v[3]["error"]["code"], -32601);
}
