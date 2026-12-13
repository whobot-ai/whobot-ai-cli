# whobot-ai CPU 实测

2026-12-13，在 Debian 12 KVM 虚拟机上编译和运行。系统报告 Xeon 6982P-C、4 核 8 线程、14.7 GiB 内存，支持 AVX2 和 AVX-512。模型在本地 NVMe 分区。测试没有使用 GPU，也没有通过 SSHFS 读取权重。共享虚拟机可能有调度波动，结果无法直接外推到家用笔记本。

## 0.2.0 默认配置

默认 TTS 为 Qwen3-TTS 0.6B Base，权重和投影约 728 MiB。使用 scripts/build-tts-cpu.sh 构建音频库，按需读取词向量行，声码器分块从 72 帧改为 16 帧，保留原注意力窗口。未安装补丁的标准后端也能工作，实测资源消耗较高。

在 0.1.1 完成 CPU 优化后，用固定随机种子 42、4 个推理线程、相同短句“你好，欢迎使用语音助手。”各跑 5 次。0.2.0 沿用这一配置。

| 模型 | 生成音频时长 | 新进程中位数 | 最慢 | 峰值 RSS |
|---|---:|---:|---:|---:|
| Qwen3-TTS 0.6B | 2.40 秒 | 2.61 秒 | 2.80 秒 | 1104 MiB |
| Qwen3-TTS 1.7B | 2.16 秒 | 3.66 秒 | 3.91 秒 | 1791 MiB |

未固定种子时出现过短句生成 12.8 秒音频的情况。固定种子能提高复现性，不保证任意文本的长度和发音。合成后用 ASR 回读仅作功能验证。不同 CPU、推理库和采样配置会影响生成内容。

## 0.1.0 基线数据

### 体积和启动

| 项目 | 结果 |
|---|---:|
| CLI 主程序，未压缩 | 3.76 MiB |
| 可选号码库 | 4.30 MiB |
| 可选语音组件，ASR 与 Melo 共用 | 28.95 MiB |
| 可选 llama.cpp CPU 运行时，安装两个入口 | 约 38 MiB |
| --help 中位数 / p95 | 0.8 / 0.9 ms |
| 已收录大陆号段查询中位数 / p95 | 0.8 / 0.9 ms |

命令启动测试各 50 次，号码为 13800138000。命中号段后直接二分查找，优化前中位数 78 ms。国际号码仍走完整的国际号码规则。各组件体积不含系统依赖、FFmpeg 和权重。

### 转写

音频来自 [SenseVoice 的 zh.wav](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/resolve/2365baeacb507f821a0c8120fcee3d484dba7a07/test_wavs/zh.wav)。每次新建进程，包括加载、FFmpeg 解码和转写。每组运行 5 次，文件缓存未清空。下表使用约 5.59 秒的原始短句和 4 个推理线程。

| 模型 | 权重与词表 MiB | 中位数 秒 | 最大 RSS MiB | 输出示例 |
|---|---:|---:|---:|---|
| SenseVoice Small INT8 | 228.5 | 1.01 | 341 | 开饭时间早上9点至下午5点。 |
| Whisper Tiny INT8 | 98.8 | 0.64 | 251 | 開放時間早上9點 去下5 5點 |
| Fun-ASR-Nano INT8 | 962.8 | 4.21 | 1772 | 开饭时间早上九点至下午五点。 |
| Cohere 2 Nano INT8 | 493.9 | 1.85 | 586 | 开放时间早上九点至下午五点。 |
| Cohere 2 INT8 | 2059.8 | 5.93 | 2267 | 开放时间早上九点至下午五点。 |

将同一段语音循环并截取到 60 秒，测试 SenseVoice 的吞吐。重复音频不能用于给模型的中文准确率排名，也没有覆盖多人会议、静音和噪声。

| 推理线程 | 中位数 秒 | 最慢 秒 | 实时倍数 | 最大 RSS MiB |
|---:|---:|---:|---:|---:|
| 1 | 4.58 | 4.71 | 13.1× | 385 |
| 2 | 2.95 | 2.95 | 20.3× | 384 |
| 4 | 2.21 | 2.30 | 27.1× | 387 |

### 对话和合成

- Qwen3 0.6B Q4_K_M 权重 378.3 MiB。输入“一句话介绍北京”，5 次首个非空白输出的中位时间 0.52 秒。另用 27 token 提示、上限 128 个输出 token 测量，原生解码速度中位数 85.36 token/s，完整进程中位耗时 2.10 秒，最大 RSS 1274 MiB。模型生成长度不同，数数任务有漏项和格式错误。
- Melo INT8 权重和词典 57.8 MiB。短句“你好，欢迎使用语音助手。”生成约 2 秒音频，进程中位耗时 3.65 秒，最大 RSS 226 MiB。
- Qwen3-TTS 1.7B Base Q4 + Q8 投影共 1413.7 MiB。同一句生成 2.08 至 2.80 秒音频，进程中位耗时 5.57 秒，最大 RSS 4660 MiB。限制上下文和批大小前为 6.95 秒及 8023 MiB。尚未验证 0.6B CustomVoice。
- 两种合成模型的短句端到端速度都未达到实时目标。Melo 连续读五遍同一句的补测中，4 线程生成约 10.1 秒音频需 12.46 秒（3 次中位数）。WAV 格式和转写回读仅作功能验证，未做主观音质评测。

## 复现

先构建 release 版本，安装所需组件，设置 WHOBOT_AI_HOME 并拉取待测模型。测试脚本需要 Python 3、FFmpeg 和 ffprobe。生产 CLI 不需要 Python。请使用专用样本目录，脚本会重新生成 samples/60.wav。

```sh
mkdir -p "$WHOBOT_AI_HOME/samples"
curl -fsSL https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/resolve/2365baeacb507f821a0c8120fcee3d484dba7a07/test_wavs/zh.wav -o "$WHOBOT_AI_HOME/samples/zh.wav"
python3 scripts/bench.py help phone sensevoice 60s-1 60s-2 60s-4
python3 scripts/bench.py llm first melo tts tts17
```

Linux wait4 的 ru_maxrss 统计进程树中单个进程的最高驻留量，未合计同时存在的所有进程。线程数仅控制推理后端，未设置 CPU 亲和性。这里报告的是新进程启动耗时，未模拟物理磁盘冷读。ASR 基准在开发阶段先行完成，后续加入 Melo 分支并调整了采样分块的 Rust 迭代写法，最终版本另做转写冒烟测试。

完整接口测试可执行 `python3 scripts/api-test.py`。需要安装默认推理组件、号码库、qwen3-embedding 权重以及以上样本，HTTP 测试只监听随机本机端口。
