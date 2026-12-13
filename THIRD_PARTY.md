# 第三方组件

本项目的 Apache-2.0 许可证仅覆盖自有代码。源码包不包含预训练权重、号码数据或预编译推理引擎。Cargo.lock 列出 Rust 依赖及版本。正式再分发前请复核各组件的许可与声明。

- 号码查询使用 [phonenumber](https://crates.io/crates/phonenumber) 和 [ls0f/phone](https://github.com/ls0f/phone/tree/bfbfe19cfe5024616a28327e81178d289bc7720d)。phone.dat 独立下载，未确认其再分发许可。
- 语音组件使用 [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx/tree/v1.13.8) 和 [ONNX Runtime](https://github.com/microsoft/onnxruntime)。优先使用系统 [FFmpeg](https://ffmpeg.org/)，缺失时一键安装脚本从 [imageio-ffmpeg 0.6.0](https://pypi.org/project/imageio-ffmpeg/0.6.0/) 下载并提取。
- 对话、向量与 Qwen3-TTS 使用 [llama.cpp b13171](https://github.com/ggml-org/llama.cpp/releases/tag/b13171) 的 Linux x64 CPU 构建。运行时脚本保留上游 LICENSE。scripts/tts-cpu.patch 是基于 b13171 的可选修改，相关 MIT 声明见 scripts/LLAMA-LICENSE。
- 模型下载清单 models.json 按文件列出名称、字节数、SHA-256、含版本号的来源 URL。部分为社区转换件，版本和上游原始权重的行为可能有差异。

## 模型来源

- sensevoice · [csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/tree/2365baeacb507f821a0c8120fcee3d484dba7a07)
- funasr · [csukuangfj/sherpa-onnx-funasr-nano-int8-2025-12-30](https://huggingface.co/csukuangfj/sherpa-onnx-funasr-nano-int8-2025-12-30/tree/6f16bd378457e13f36ccf3910df9017f96c346fb)
- whisper · [csukuangfj/sherpa-onnx-whisper-tiny](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny/tree/65176e2deb88badc814a94058666cadccc29b61c)
- qwen3 · [unsloth/Qwen3-0.6B-GGUF](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/tree/50968a4468ef4233ed78cd7c3de230dd1d61a56b)
- qwen3-1.7b · [unsloth/Qwen3-1.7B-GGUF](https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/tree/d7f544eead698dbd1f15126ef60b45a1e1933222)
- cohere-nano · [Sporer/sherpa-onnx-cohere-transcribe-2.0-nano-int8](https://huggingface.co/Sporer/sherpa-onnx-cohere-transcribe-2.0-nano-int8/tree/9bff1a1247b6d156ed361deecbebbc644faeba79)
- cohere · [sakurasui/cohere-transcribe-2.0-sherpa-onnx-int8](https://huggingface.co/sakurasui/cohere-transcribe-2.0-sherpa-onnx-int8/tree/cce722ae2ae71194fa1050f2b1b8369a4087fa12)
- qwen3-tts · [ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF](https://huggingface.co/ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF/tree/ca27d74bc954b73dadab5b71ca265d87fc861a7c)
- melo · [csukuangfj/vits-melo-tts-zh_en](https://huggingface.co/csukuangfj/vits-melo-tts-zh_en/tree/a0d5c6a264c0ef92d70d8661d8cc502d79627cd6)
- qwen3-tts-0.6b · [Shlomo426/Qwen3-TTS-12Hz-0.6B-Base-GGUF](https://huggingface.co/Shlomo426/Qwen3-TTS-12Hz-0.6B-Base-GGUF/tree/ac1bee0d893e9ad87a884681c778d1c2acf6d3e1)
- qwen3-embedding · [Qwen/Qwen3-Embedding-0.6B-GGUF](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/tree/370f27d7550e0def9b39c1f16d3fbaa13aa67728)
