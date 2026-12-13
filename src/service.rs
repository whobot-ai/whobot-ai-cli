use crate::{files, phone, runtime, store};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    process::{Command, Stdio},
};
use tiny_http::{Header, Method, Request, Response, Server};

const LIMIT: usize = 25 * 1024 * 1024;
pub(crate) const EMB: &str = "qwen3-embedding";
fn req<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|x| !x.trim().is_empty())
        .with_context(|| format!("需要字段 {k}"))
}
fn model<'a>(v: &'a V, default: &'a str) -> &'a str {
    v["model"].as_str().unwrap_or(default)
}

pub fn embed(input: &V, threads: &str) -> Result<V> {
    let texts = match input {
        V::Array(a) => a.as_slice(),
        _ => std::slice::from_ref(input),
    };
    ensure!(
        !texts.is_empty() && texts.len() <= 32,
        "一次支持 1 至 32 条文本"
    );
    let sep = "<#whobot-sep#>";
    let mut lines = vec![];
    for t in texts {
        let s = t.as_str().context("input 必须是文本")?;
        ensure!(!s.trim().is_empty() && !s.contains(sep), "无效文本");
        lines.push(s);
    }
    let text = lines.join(sep);
    ensure!(text.len() < 8192, "输入过长");
    let root = store::home()?;
    let p = files(&root, EMB)?;
    let o = runtime(&root, "llama-embedding")
        .env_remove("WHOBOT_API_KEY")
        .arg("-m")
        .arg(&p[0])
        .args([
            "-t",
            threads,
            "-ngl",
            "0",
            "--pooling",
            "last",
            "--embd-output-format",
            "array",
            "--embd-separator",
            sep,
            "-c",
            "2048",
            "-b",
            "2048",
            "-ub",
            "2048",
            "-p",
            &text,
        ])
        .stdin(Stdio::null())
        .output()
        .context("请安装 llama-embedding")?;
    ensure!(o.status.success(), "向量生成失败，请缩短文本");
    let rows: Vec<Vec<f32>> = serde_json::from_slice(&o.stdout)?;
    ensure!(rows.len() == texts.len(), "向量数量不匹配");
    let data = rows
        .into_iter()
        .enumerate()
        .map(|(i, v)| json!({"object":"embedding","index":i,"embedding":v}))
        .collect::<Vec<_>>();
    Ok(json!({"object":"list","model":EMB,"data":data}))
}
fn worker(task: &str, model: &str, threads: &str) -> Result<Command> {
    let mut c = Command::new(std::env::current_exe()?);
    c.env_remove("WHOBOT_API_KEY")
        .args(["--offline", "-t", threads, task])
        .arg(format!("--model={model}"));
    Ok(c)
}
fn execute(c: &mut Command, data: &[u8]) -> Result<String> {
    let mut f = tempfile::tempfile()?;
    f.write_all(data)?;
    std::io::Seek::rewind(&mut f)?;
    let out = c.stdin(f).output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if let Some(line) = err.lines().find(|l| l.contains("models pull")) {
            bail!("{}", line)
        }
        bail!("推理失败，请检查模型、参数及运行时");
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
fn transcribe(v: &V, data: &[u8], threads: &str) -> Result<V> {
    ensure!(!data.is_empty() && data.len() <= LIMIT, "无效音频大小");
    let mut c = worker("asr", model(v, "sensevoice"), threads)?;
    c.arg("-").arg(format!(
        "--language={}",
        v["language"].as_str().unwrap_or("zh")
    ));
    Ok(json!({"text":execute(&mut c,data)?}))
}
fn speech(v: &V, threads: &str) -> Result<Vec<u8>> {
    let s = req(v, "input")?;
    ensure!(s.chars().count() <= 500, "请分段合成，每次最多 500 个字符");
    ensure!(
        v["response_format"].is_null() || v["response_format"] == "wav",
        "仅支持 WAV"
    );
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join("speech.wav");
    let mut c = worker("tts", model(v, "qwen3-tts-0.6b"), threads)?;
    c.arg("-o").arg(&file).arg(format!(
        "--language={}",
        v["language"].as_str().unwrap_or("zh")
    ));
    if let Some(seed) = v["seed"].as_u64() {
        c.arg("--seed").arg(seed.to_string());
    }
    execute(&mut c, s.as_bytes())?;
    Ok(fs::read(file)?)
}
fn chat(v: &V, threads: &str) -> Result<V> {
    ensure!(
        v["stream"].is_null() || v["stream"] == false,
        "仅支持 stream=false"
    );
    let m = model(v, "qwen3");
    let messages = v["messages"].as_array().context("需要 messages")?;
    ensure!(
        !messages.is_empty() && messages.len() <= 100,
        "消息数量无效"
    );
    let mut prompt = String::new();
    for (i, msg) in messages.iter().enumerate() {
        let role = req(msg, "role")?;
        ensure!(
            matches!(role, "user" | "system" | "assistant"),
            "不支持的角色"
        );
        let content = req(msg, "content")?;

        prompt.push_str(&format!("<|im_start|>{role}\n"));
        prompt.push_str(content);
        if i + 1 < messages.len() {
            prompt.push_str("<|im_end|>\n");
        }
    }
    let mut c = worker("llm", m, threads)?;
    c.env("WHOBOT_CHAT_TEMPLATE", "1");
    let n = v["max_tokens"].as_u64().unwrap_or(256);
    ensure!((1..=4096).contains(&n) && prompt.len() < 15800, "请求过长");
    c.arg("-n").arg(n.to_string());
    let content = execute(&mut c, prompt.as_bytes())?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(
        json!({"id":format!("chatcmpl-{}",now.as_nanos()),"created":now.as_secs(),"object":"chat.completion","model":m,"choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":"stop"}]}),
    )
}
fn lookup(v: &V) -> Result<V> {
    phone::query(req(v, "number")?, v["region"].as_str().unwrap_or("CN"))
}
fn models() -> V {
    json!({"object":"list","data":store::catalog().keys().map(|m|json!({"id":m,"object":"model","owned_by":"local"})).collect::<Vec<_>>()})
}

fn header<'a>(r: &'a Request, key: &'static str) -> Option<&'a str> {
    r.headers()
        .iter()
        .find(|h| h.field.equiv(key))
        .map(|h| h.value.as_str())
}
fn multipart(ct: &str, data: &[u8]) -> Result<(V, Vec<u8>)> {
    let b = ct
        .split(';')
        .find_map(|x| x.trim().strip_prefix("boundary="))
        .context("缺少 boundary")?
        .trim_matches('"');
    ensure!(!b.is_empty() && b.len() <= 70, "boundary 格式错误");
    let boundary = format!("\r\n--{b}");
    let mut rest = data
        .strip_prefix(format!("--{b}").as_bytes())
        .context("无效 multipart")?;
    let mut v = json!({});
    let mut audio = None;
    while !rest.starts_with(b"--") {
        let pos = rest
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .context("缺少分隔符")?;
        let h = std::str::from_utf8(&rest[..pos])?;
        let key = h
            .lines()
            .flat_map(|l| l.split(';'))
            .find_map(|s| s.trim().strip_prefix("name="))
            .context("字段名错误")?
            .trim_matches('"');
        rest = &rest[pos + 4..];
        let end = rest
            .windows(boundary.len())
            .position(|w| w == boundary.as_bytes())
            .context("无效 multipart")?;
        match key {
            "file" => audio = Some(rest[..end].to_vec()),
            "model" | "language" => {
                v[key] = V::String(std::str::from_utf8(&rest[..end])?.to_owned())
            }
            _ => {}
        }
        rest = &rest[end + boundary.len()..];
    }
    Ok((v, audio.context("需要 file")?))
}
fn route(r: &mut Request, t: &str) -> Result<(&'static str, Vec<u8>)> {
    let url = r.url().to_owned();
    let j = |v: V| Ok(("application/json", v.to_string().into_bytes()));
    if r.method() == &Method::Get {
        return match url.as_str() {
            "/health" => j(json!({"status":"ok"})),
            "/v1/models" => j(models()),
            _ => bail!("无效路径"),
        };
    }
    ensure!(r.method() == &Method::Post, "需要 POST");
    let ct = header(r, "Content-Type").unwrap_or("").to_owned();
    let mut data = Vec::new();
    r.as_reader()
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= LIMIT, "请求过大");
    if url == "/v1/audio/transcriptions" {
        let (v, audio) = multipart(&ct, &data)?;
        return j(transcribe(&v, &audio, t)?);
    }
    ensure!(ct.starts_with("application/json"), "需要 application/json");
    let v: V = serde_json::from_slice(&data)?;
    match url.as_str() {
        "/v1/phone" => j(lookup(&v)?),
        "/v1/chat/completions" => j(chat(&v, t)?),
        "/v1/audio/speech" => Ok(("audio/wav", speech(&v, t)?)),
        "/v1/embeddings" => {
            ensure!(model(&v, EMB) == EMB, "不支持该模型");
            j(embed(&v["input"], t)?)
        }
        _ => bail!("无效路径"),
    }
}
pub fn http(port: u16, t: &str) -> Result<()> {
    let srv = Server::http(("127.0.0.1", port)).map_err(|e| anyhow::anyhow!("{e}"))?;
    let addr = srv.server_addr().to_ip().unwrap();
    eprintln!("http://{addr}");
    let auth = std::env::var("WHOBOT_API_KEY")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|x| format!("Bearer {x}"));
    for mut r in srv.incoming_requests() {
        let host = header(&r, "Host").unwrap_or("");
        let (status, ct, data) = if header(&r, "Origin").is_some()
            || !(host == addr.to_string() || host == format!("localhost:{}", addr.port()))
        {
            (
                403,
                "application/json",
                br#"{"error":{"message":"local clients only"}}"#.to_vec(),
            )
        } else if auth
            .as_ref()
            .is_some_and(|a| header(&r, "Authorization") != Some(a.as_str()))
        {
            (
                401,
                "application/json",
                br#"{"error":{"message":"unauthorized"}}"#.to_vec(),
            )
        } else if r.body_length().is_some_and(|n| n > LIMIT) {
            (
                413,
                "application/json",
                br#"{"error":{"message":"request too large"}}"#.to_vec(),
            )
        } else {
            match route(&mut r, t) {
                Ok((ct, d)) => (200, ct, d),
                Err(e) => (
                    400,
                    "application/json",
                    json!({"error":{"message":e.to_string()}})
                        .to_string()
                        .into_bytes(),
                ),
            }
        };
        let _ = r.respond(
            Response::from_data(data)
                .with_status_code(status)
                .with_header(Header::from_bytes("Content-Type", ct).unwrap()),
        );
    }
    Ok(())
}

fn tools() -> V {
    let mut list = vec![];
    for (name, desc, key) in [
        ("phone", "Lookup a phone number offline", "number"),
        ("asr", "Transcribe base64-encoded audio", "audio"),
        ("tts", "Generate a WAV clip from text", "input"),
        ("llm", "Chat with a local model", "input"),
        ("embed", "Compute a text embedding", "input"),
        ("models", "List available model names", ""),
    ] {
        let mut props = json!({});
        let mut required = vec![];
        if !key.is_empty() {
            props[key] = json!({"type":"string"});
            required.push(key);
        }
        if name == "phone" {
            props["region"] = json!({"type":"string"});
        }
        if matches!(name, "tts" | "asr" | "llm") {
            props["model"] = json!({"type":"string"});
        }
        if matches!(name, "tts" | "asr") {
            props["language"] = json!({"type":"string"});
        }
        list.push(json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}));
    }
    json!({"tools":list})
}
fn call(name: &str, a: &V, t: &str) -> Result<V> {
    let value=match name{
 "phone"=>lookup(a)?,
 "asr"=>transcribe(a,&B64.decode(req(a,"audio")?)?,t)?,
 "tts"=>return Ok(json!({"content":[{"type":"audio","mimeType":"audio/wav","data":B64.encode(speech(a,t)?)}]})),
 "llm"=>chat(&json!({"model":model(a,"qwen3"),"messages":[{"role":"user","content":req(a,"input")?}]}),t)?["choices"][0]["message"]["content"].clone(),
 "embed"=>embed(&a["input"],t)?,
 "models"=>models(),
 _=>bail!("unknown tool")
 };
    let text = if let V::String(s) = value {
        s
    } else {
        value.to_string()
    };
    Ok(json!({"content":[{"type":"text","text":text}]}))
}
fn rpc(line: &str, t: &str) -> Option<V> {
    let err = |id: V, code: i32, msg: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}});
    let Ok(v) = serde_json::from_str::<V>(line) else {
        return Some(err(V::Null, -32700, "Parse error"));
    };
    let id = v["id"].clone();
    if v["jsonrpc"] != "2.0" || !v["method"].is_string() {
        return Some(err(id, -32600, "Invalid Request"));
    }
    v.get("id")?;
    let params = &v["params"];
    let result = match v["method"].as_str()? {
        "initialize" => {
            let ver = params["protocolVersion"]
                .as_str()
                .filter(|v| ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"].contains(v))
                .unwrap_or("2025-06-18");
            json!({"protocolVersion":ver,"capabilities":{"tools":{}},"serverInfo":{"name":"whobot-ai","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => match call(
            params["name"].as_str().unwrap_or(""),
            &params["arguments"],
            t,
        ) {
            Ok(v) => v,
            Err(e) => json!({"isError":true,"content":[{"type":"text","text":e.to_string()}]}),
        },
        _ => return Some(err(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn mcp(t: &str) -> Result<()> {
    let mut stdin = io::stdin().lock();
    loop {
        let mut line = String::new();
        if stdin
            .by_ref()
            .take((LIMIT * 2 + 1) as u64)
            .read_line(&mut line)?
            == 0
        {
            break;
        }
        ensure!(line.len() <= LIMIT * 2, "MCP frame too large");
        if let Some(response) = rpc(&line, t) {
            println!("{response}");
            io::stdout().flush()?;
        }
    }
    Ok(())
}
