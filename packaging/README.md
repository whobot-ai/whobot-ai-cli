# WhoBot AI CLI

CPU speech recognition, speech synthesis, local chat, embeddings and phone tools in Rust.

Linux x86_64 · glibc 2.34+ · curl, tar and sha256sum. No GPU or local compiler required.

```sh
whobot-ai --version
whobot-ai phone 13800138000
whobot-ai setup full --dry-run
whobot-ai llm '你好'
whobot-ai tts '欢迎使用语音助手。' -o hello.wav
whobot-ai asr hello.wav
```

This distribution includes the Rust CLI and CPU helpers. The first online phone command downloads a checksummed number database. Use `whobot-ai setup phone` before offline use. Interactive AI commands offer to install their model and runtime. For scripts, use `whobot-ai setup asr`, `whobot-ai setup standard` or `whobot-ai setup full` in advance. The full preset installs one default model per capability, about 1.90 GiB in total. No AI weights are bundled.

Use your package manager to upgrade or uninstall. Models and runtime data remain under `~/.local/share/whobot-ai` by default.

[使用指南 / Documentation](https://github.com/whobot-ai/whobot-ai-cli#readme) · [Third-party notices](https://github.com/whobot-ai/whobot-ai-cli/blob/main/THIRD_PARTY.md)
