# WhoBot AI CLI

Local speech, language and phone tools for Linux. A Rust CLI with optional CPU inference, a loopback HTTP API and an MCP stdio server.

[WhoBot](https://www.whobot.com/) 提供的本地命令行工具。可以整理手机号名单、转写录音、合成语音、对话和生成文本向量。安装主程序不下载模型。按需安装运行时和权重，推理在本机完成，不要求注册或使用 GPU。

## 一键安装

[打开安装页，选择模式并复制命令](https://whobot-ai.github.io/whobot-ai-cli/) · [下载发行包](https://github.com/whobot-ai/whobot-ai-cli/releases/latest) · [查看安装脚本](install.sh)

在 Linux x86_64 终端执行这一行。默认安装 CLI 和离线号码库，不下载 AI 权重，无需 sudo 或编译。

```sh
curl -fsSL https://whobot-ai.github.io/whobot-ai-cli/install | sh
```

安装后可以立即试用。若当前终端找不到命令，按安装提示使用完整路径 `~/.local/bin/whobot-ai` 或重开终端。

```sh
whobot-ai phone 13800138000
whobot-ai llm '你好'
```

首次在交互终端使用 AI 功能时，CLI 会显示缺少的权重大小。输入 `y` 安装本次需要的模型和运行时，完成后继续原命令。直接回车取消。离线模式、重定向、管道、HTTP 和 MCP 不自动下载模型，请提前运行 `whobot-ai setup` 并指定所需功能。

### 使用包管理器

Linux x86_64、glibc 2.34 及以上。选择一种方式即可。Python 包要求 Python 3.9 及以上，pip 用户建议在虚拟环境中安装。

| 渠道 | 安装命令 |
|---|---|
| uv | `uv tool install whobot-ai` |
| pip | `pip install whobot-ai` |
| pipx | `pipx install whobot-ai` |
| Homebrew | `brew install whobot-ai/tap/whobot-ai` |
| mise | `mise use -g 'github:whobot-ai/whobot-ai-cli[matching=whobot-ai-linux]@0.2.4'` |
| npm | `npm i -g https://github.com/whobot-ai/whobot-ai-cli/releases/download/v0.2.4/whobot-ai-0.2.4.tgz` |

也可临时试用，下面两条命令任选一条。

```sh
uvx whobot-ai --version
npx -y https://github.com/whobot-ai/whobot-ai-cli/releases/download/v0.2.4/whobot-ai-0.2.4.tgz --version
```

[PyPI](https://pypi.org/project/whobot-ai/) 提供 pip、uv、uvx 和 pipx 安装。[Homebrew Tap](https://github.com/whobot-ai/homebrew-tap) 提供 Linux 配方。mise 从 GitHub 安装指定版本。npm 和 npx 使用 GitHub Release 的预编译包，暂未在 npm 注册表发布。

包管理器版第一次在线运行 phone 时下载并校验号码库。准备离线使用可先执行 `whobot-ai setup phone`。首次使用 AI 功能时可按提示安装，或执行 `whobot-ai setup standard`、`whobot-ai setup full`。模型和运行时在各渠道间共享。升级和卸载请使用原包管理器，例如 `uv tool upgrade whobot-ai` 或 `pip install -U whobot-ai`。

### 安装时配好 AI

```sh
# 标准版
curl -fsSL https://whobot-ai.github.io/whobot-ai-cli/install | sh -s -- standard
# 完整版
curl -fsSL https://whobot-ai.github.io/whobot-ai-cli/install | sh -s -- full
```

| 模式 | 安装内容 | 模型总量 |
|---|---|---:|
| `minimal`（默认） | 手机号查询、CSV 工具 | 0 |
| `standard` | 最简版 + SenseVoice 转写、Qwen3 0.6B 对话、Qwen3-TTS 0.6B 合成 | 1.30 GiB |
| `full` | 标准版 + Qwen3 Embedding 0.6B 文本向量 | 1.90 GiB |

每项 AI 功能只预装一个默认模型。表中未计运行时、号码库和临时文件。安装不会启动常驻服务，推理时仅加载所选模型。已验证 Debian 12。安装需要 curl、GNU tar、gzip、sha256sum 等基础工具。AI 运行时依赖 glibc、libstdc++、OpenSSL 3 和 libgomp。缺少系统 FFmpeg 时安装器通过 unzip 提取独立副本。

### 加装、更新和卸载

命令安装在 `~/.local/bin/whobot-ai`。如有需要，安装器会追加 PATH 到 Bash 或 Zsh 配置，重开终端生效。设置 `WHOBOT_NO_PATH=1` 可跳过。已有安装可以直接加装，切换到较小的模式会保留已下载文件。

```sh
whobot-ai setup full --dry-run  # 预览清单，无需联网
whobot-ai setup full            # 补齐四项功能
whobot-ai setup asr             # 单独安装转写，也可选 llm、tts、embed
whobot-ai setup whisper         # 单独安装 Whisper 和转写组件
whobot-ai update --check        # 只检查版本
whobot-ai update                # 有新版才安装，保留已有模型
whobot-ai update --auto status  # 查看自动更新设置
whobot-ai update --auto off     # 关闭自动更新，改为 on 可重新开启
whobot-ai uninstall             # 卸载一键安装版，保留模型和运行时
```

**一键安装版从 v0.2.3 起默认开启自动更新。** 在交互终端成功使用 phone、asr、llm、tts、embed 或 doctor 后，CLI 最多每 24 小时在后台检查一次 GitHub 稳定版。发现新版时先校验安装脚本和程序包，再安装到当前用户目录，下次运行生效。没有常驻服务，未使用 CLI 时不会定时联网。更新保留模型、运行时和自动更新设置。

离线查号和推理本身无需联网。如需完全避免后台检查，请执行 `whobot-ai update --auto off`，或单次使用 `whobot-ai --offline phone 13800138000`。管道、重定向、HTTP、MCP 和基准测试均不触发后台检查。检查只请求 GitHub 公开发布信息，不上传号码、音频或提示词。手动检查和更新不受每日频率限制。网络异常时可直接运行 `whobot-ai update` 查看错误并重试。

0.2.2 用户运行一次 `whobot-ai update` 即可升级。0.2.1 用户可重新运行一键安装命令升级。下载中断后重新运行相同的 setup 命令即可继续。若安装页无法访问，可以直接使用 GitHub Releases。

```sh
curl -fsSL https://github.com/whobot-ai/whobot-ai-cli/releases/latest/download/install.sh | sh
```

## 手机号与 CSV

```sh
whobot-ai phone 13800138000
whobot-ai phone '020 7946 0958' --region GB --json
printf 'name,phone\nAlice,13800138000\nBob,+86 13800138000\n' > demo.csv
whobot-ai phone batch demo.csv --json
whobot-ai phone validate demo.csv -o checked.csv
whobot-ai phone normalize demo.csv
whobot-ai phone dedup demo.csv
whobot-ai phone stats demo.csv
whobot-ai phone mask demo.csv --column phone
cat demo.csv | whobot-ai phone mask -
```

- 输入 UTF-8 CSV，首行为表头。支持 phone、mobile、tel、手机号等。遇到多列候选时用 --column 明确指定。默认输出 CSV，--json 输出每行一个 JSON 对象。-o 不覆盖已有文件。
- batch 补充国家、号码类型、归属地与号段运营商。validate 添加 valid 和 e164 两列。normalize 还会把有效号码替换为国际格式。dedup 按国际格式去重，保留第一行及所有无效行。stats 按地区与号段运营商计数。mask 仅遮盖选定列，无效号码整格遮盖，其他列保持原样。
- 默认地区 CN。号码库为 phone.dat 2312 版，支持 WHOBOT_PHONE_DB 指定文件。号段资料可能过时，无法反映携号转网后的实际运营商。国际号码提供国家或地区、区号和类型。手机号语法有效不表示实际在网。

## 本地语音与对话

```sh
whobot-ai asr meeting.mp3 -o meeting.txt
whobot-ai --offline asr video.mp4 -t 2
whobot-ai models pull funasr
whobot-ai asr interview.wav -m funasr --hotword 明鉴
whobot-ai llm '一句话解释量化' -n 80
whobot-ai llm chat
whobot-ai asr meeting.wav | whobot-ai llm --prompt '列出三条行动项'
whobot-ai tts '你好，欢迎使用语音助手。' -o hello.wav
whobot-ai embed '北京欢迎你'
```

ASR 默认 SenseVoice，另支持 funasr、whisper（Tiny）、cohere-nano、cohere。用 --language en 指定英文。音频在低能量位置分块，跨块可能丢字，输出纯文本。对话默认 Qwen3 0.6B Q4，qwen3-1.7b 为可选权重。使用 /exit 退出，多轮历史仅在内存里，每轮重新启动推理。上下文为 4096 token，长文本需分段。--perf 可输出原生计时。

TTS 默认 Qwen3-TTS 0.6B Base，输出 24 kHz WAV。一键安装版已包含 CPU 优化。源码用户若需优化 CPU 占用，安装 CMake、make、g++ 和 patch 后执行 `scripts/build-tts-cpu.sh`，该步骤只重建音频库。默认种子为 42，0.6B 的极短中文输入（含标点不超过 4 个字符）用 43。若出现持续生成或合成失败，可用 `--seed` 更换种子。音色由 Base 模型生成，未提供固定音色选择。为兼容旧版，`-m qwen3-tts` 仍为 1.7B Base。低内存电脑也可以复用 whobot-asr 组件，运行 `whobot-ai models pull melo` 后使用 `whobot-ai tts -m melo '你好'`。

## HTTP 和 MCP

```sh
whobot-ai serve --port 8080
```

服务只监听 127.0.0.1，串行执行任务，退出即停。设置 WHOBOT_API_KEY 后要求 Bearer 密钥。使用 MCP 的客户端可将启动命令设为 whobot-ai 的绝对路径，参数为 `["mcp"]`。两种接口均不会自动下载模型。详见 [HTTP 请求和 MCP 配置](API.md)。

## 下载、磁盘与性能

```sh
whobot-ai doctor
whobot-ai models list --disk
whobot-ai models verify sensevoice
whobot-ai models clean sensevoice --dry-run
whobot-ai models rm sensevoice --dry-run
whobot-ai bench asr meeting.wav --runs 3
whobot-ai bench tts --runs 3
```

- 模型默认放在 ~/.local/share/whobot-ai。WHOBOT_AI_HOME 可指定已存在的绝对目录，外接盘还可用 WHOBOT_AI_MOUNT 指定挂载点，挂载检查失败时停止操作。请勿跨主机同时写同一模型目录。
- pull 在当前电脑并发探测 Hugging Face 和 ModelScope 同名仓库，比较最大缺失文件前 512 KiB 的下载耗时。优先使用较快的可用源，失败时切换。部分模型仅一个源可用。支持断点续传，SHA-256 校验通过后才发布文件。已完整且通过校验的权重不会重复下载。--offline 禁止 pull。
- clean 删除指定模型的下载分片，rm 同时删除其权重。去掉 --dry-run 才执行。普通推理只检查大小，怀疑损坏时请执行 verify。
- bench 在新进程重复运行，报告端到端耗时，包含加载。默认最多使用四个推理线程。具体测量条件和已知限制见 [性能报告](BENCHMARK.md)。

## 开发与许可

```sh
cargo fmt --check
cargo test --locked --release --features sherpa-onnx
cargo clippy --locked --release --features sherpa-onnx --all-targets -- -D warnings
```

代码采用 [Apache-2.0](LICENSE)。模型、号码库和原生依赖各自授权，见 [第三方说明](THIRD_PARTY.md)。仓库不含权重、录音、客户名单或号码数据库。

## 从源码构建（可选）

已验证 Debian 12 x86_64 和 Rust 1.98。请使用较新的 stable Rust、C++ 工具链、curl、tar、sha256sum。预编译运行时依赖 glibc、libstdc++、OpenSSL 3 和 libgomp。转写另需系统 FFmpeg。Python 仅用于可选测试。

```sh
git clone https://github.com/whobot-ai/whobot-ai-cli.git
cd whobot-ai-cli
cargo build --release --locked --bin whobot-ai
export PATH="$PWD/target/release:$PATH"
whobot-ai --help
whobot-ai phone '+44 20 7946 0958' --json
whobot-ai models list --disk
```

只安装需要的部分。以下命令均在仓库根目录执行。

| 功能 | 运行时 | 默认模型或数据 |
|---|---|---|
| 中国大陆号码归属地 | 内置 | `scripts/phone-data.sh` |
| 文件转写 | `cargo build --release --locked --features sherpa-onnx --bin whobot-asr` | `whobot-ai models pull sensevoice` |
| 本地对话 | `scripts/runtime.sh llm` | `whobot-ai models pull qwen3` |
| 语音合成 | `scripts/runtime.sh tts` | `whobot-ai models pull qwen3-tts-0.6b` |
| 文本向量 | `scripts/runtime.sh embed`，需 g++ | `whobot-ai models pull qwen3-embedding` |
