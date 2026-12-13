# 本机接口

运行 `whobot-ai serve --port 8080`，另开终端发送请求。用 `--port 0` 可动态分配端口，监听地址写入 stderr。只接受本机命令行和服务端客户端，不开放浏览器跨域访问。多人共用的电脑建议启动前设置 WHOBOT_API_KEY，客户端相应增加 `Authorization: Bearer <key>` 请求头。不要将服务反向代理到公网。原生推理程序可能通过进程参数接收文本。

## HTTP

接口兼容常见 OpenAI 风格的非流式请求子集。模型名使用 models list 中的标识。模型列表表示可选项，安装状态请用 CLI 查询。请求体上限 25 MiB，一次处理一个请求。上传音频文件本身，不能传服务器路径。

```sh
base=http://127.0.0.1:8080
curl -fsS "$base/health"
curl -fsS "$base/v1/models"
curl -fsS "$base/v1/phone" -H 'Content-Type: application/json' -d '{"number":"13800138000","region":"CN"}'
curl -fsS "$base/v1/chat/completions" -H 'Content-Type: application/json' -d '{"model":"qwen3","messages":[{"role":"user","content":"你好"}],"max_tokens":64,"stream":false}'
curl -fsS "$base/v1/audio/speech" -H 'Content-Type: application/json' -d '{"input":"你好，欢迎使用语音助手。","response_format":"wav","language":"zh"}' -o speech.wav
curl -fsS "$base/v1/audio/transcriptions" -F file=@speech.wav -F model=sensevoice -F language=zh
curl -fsS "$base/v1/embeddings" -H 'Content-Type: application/json' -d '{"model":"qwen3-embedding","input":["北京","上海"]}'
```

对话支持 system、user、assistant 文本消息，不支持流式输出或工具调用。合成仅返回 WAV，每次限制 500 字符，建议先分句。向量接口使用 Qwen3-Embedding 0.6B Q8，输出 1024 维，单次最多 32 条文本，合计须小于 8192 字节并符合 2048 token 上下文。未安装所需组件时请求失败，不会回退到云端。

## MCP stdio

客户端配置示例。请替换二进制绝对路径。如果使用自定义模型目录，请给 MCP 进程设置相同的 WHOBOT_AI_HOME。

```json
{
  "mcpServers": {
    "whobot": {
      "command": "/path/to/whobot-ai/target/release/whobot-ai",
      "args": ["mcp"]
    }
  }
}
```

| 工具 | 必填参数 | 返回 |
|---|---|---|
| phone | number | 号码信息 JSON 文本 |
| models | 无 | 模型目录 JSON 文本 |
| asr | audio，音频的 Base64 | 含 text 的 JSON 文本 |
| tts | input | MCP audio 内容，audio/wav |
| llm | input | 单轮对话文本 |
| embed | input | 向量 JSON 文本 |

MCP 使用换行分隔的 JSON-RPC。工具列表提供可选参数。服务不提供 shell、任意文件读取或模型管理接口。配置使用云端模型的 Agent 时，传给 Agent 的内容仍可能由客户端发送至第三方。
