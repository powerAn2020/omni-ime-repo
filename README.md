# OmniIME 官方在线资源仓库

OmniIME 官方静态资源仓库，面向 Linux (Fcitx5)、Windows (TSF) 与 Android 三端提供 **Wasm 插件、领域词库、皮肤主题、表情包、自定义键盘布局、文本与语音模型、独立加速运行时** 的 Ed25519 签名分发与在线更新。

- **主仓库地址（GitHub Pages）**：`https://poweran2020.github.io/omni-ime-repo/v1`
- **备用镜像地址（GitHub Raw）**：`https://raw.githubusercontent.com/powerAn2020/omni-ime-repo/main/v1`
- **官方签名 Key ID**：`omniime-official-2026`（Ed25519 公钥 SHA-256 指纹：`96217a94457d38926a4943eb41404f7f2fb21567b717d1fc402a46ab2b219ed9`）

---

## 七大资源总览（共 30 项）

### 1. 扩展插件（`plugin` · `.omniplugin`）

| 包 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.ai-inline-assist` | AI 行内翻译与润色 | `1.0.0` | `sources/plugins/ai-inline-assist` |
| `org.omniime.calc-evaluator` | 快捷计算器 | `1.0.0` | `sources/plugins/calc-evaluator` |
| `org.omniime.clip-cleaner` | ClearURLs 链接清洗器 | `1.0.0` | `sources/plugins/clip-cleaner` |
| `org.omniime.cn-finance-date` | 日期与中文大写金额 | `1.0.0` | `sources/plugins/cn-finance-date` |
| `org.omniime.dev-toolkit` | 开发者工具箱 | `1.0.0` | `sources/plugins/dev-toolkit` |
| `org.omniime.emoji-search` | Emoji 与颜文字检索 | `1.0.0` | `sources/plugins/emoji-search` |
| `org.omniime.text-case-tools` | 代码命名与文本格式化 | `1.0.0` | `sources/plugins/text-case-tools` |
| `org.omniime.unit-converter` | 单位与颜色换算 | `1.0.0` | `sources/plugins/unit-converter` |
| `org.omniime.webdav-backup` | WebDAV 云端备份 | `1.0.0` | `sources/plugins/webdav-backup` |

### 2. 领域词库（`lexicon` · `.zip` / `OMNIODIC` v1 `.odict`）

| 包 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.dict.finance` | 金融财经与会计词库 | `1.0.0` | `sources/lexicons/finance` |
| `org.omniime.dict.it-programming` | IT 与编程专业词库 | `1.0.0` | `sources/lexicons/it-programming` |
| `org.omniime.dict.legal` | 法律法规与合同词库 | `1.0.0` | `sources/lexicons/legal` |
| `org.omniime.dict.medicine` | 临床医学与药学词库 | `1.0.0` | `sources/lexicons/medicine` |
| `org.omniime.dict.poetry-idioms` | 诗词名句与高频成语词库 | `1.0.0` | `sources/lexicons/poetry-idioms` |

### 3. 皮肤主题（`skin` · `.omniskin`）

| 包 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.skin.catppuccin-latte` | Catppuccin Latte · 拿铁浅色 | `1.0.0` | `sources/skins/catppuccin-latte` |
| `org.omniime.skin.catppuccin-mocha` | Catppuccin Mocha · 摩卡深色 | `1.0.0` | `sources/skins/catppuccin-mocha` |
| `org.omniime.skin.nord-frost` | Nord Frost · 北欧极光 | `1.0.0` | `sources/skins/nord-frost` |
| `org.omniime.skin.oled-pure-black` | OLED 纯黑极简 | `1.0.0` | `sources/skins/oled-pure-black` |
| `org.omniime.skin.sakura-soft` | 落樱微粉 · 柔光 | `1.0.0` | `sources/skins/sakura-soft` |
| `org.omniime.skin.solarized-light` | Solarized Light · 护眼经典 | `1.0.0` | `sources/skins/solarized-light` |

### 4. 表情与符号包（`emoji` · `.omniemoji`）

| 包 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.emoji.kaomoji-pro` | 颜文字大全 Pro | `1.0.0` | `sources/emojis/kaomoji-pro` |
| `org.omniime.emoji.social-zh-pack` | 高频社交与办公 Emoji 精选 | `1.0.0` | `sources/emojis/social-zh-pack` |
| `org.omniime.emoji.tech-math-symbols` | 数学逻辑与工程符号集 | `1.0.0` | `sources/emojis/tech-math-symbols` |

### 5. 键盘布局（`keyboard_layout` · `.omnilayout`）

| 包 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.layout.coder-symbols` | 程序员全符号编程键盘 | `1.0.0` | `sources/keyboard_layouts/coder-symbols` |
| `org.omniime.layout.numpad-pro` | 专业数字九宫与财务符号键盘 | `1.0.0` | `sources/keyboard_layouts/numpad-pro` |
| `org.omniime.layout.vim-terminal` | Vim / SSH 终端效率布局 | `1.0.0` | `sources/keyboard_layouts/vim-terminal` |

### 6. 本地文本增强模型（`text_model` · 签名归档 `.zip`）

| 包 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.text.daily-zh` | 日常中文 · 三元语言模型 | `2.1.0` | `sources/text_models/daily-zh` |

模型包只包含经限额和格式校验的文本数据，不携带原生执行代码。新版客户端可在“语音与文本增强”中启用候选重排、简拼、整句或语音纠正能力。

### 7. 本地语音识别模型（`asr_model` · GitHub Release `.zip`）

| 包 ID | 名称 | 当前版本 | 配置路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.asr.sensevoice-small-int8` | SenseVoice Small 多语种离线 (int8) | `2025.09.09` | `sources/asr_models/models.json` |
| `org.omniime.asr.zipformer-zh-en-streaming-int8` | Streaming Zipformer 中英流式 (int8) | `2023.02.20` | `sources/asr_models/models.json` |
| `org.omniime.asr.paraformer-zh-small-int8` | Paraformer-zh Small 中文轻量 (int8) | `2024.03.09` | `sources/asr_models/models.json` |

---

### 8. 独立加速运行时（`inference_runtime` · GitHub Release `.zip`）

首个套件 `org.omniime.runtime.asr.zipformer.cuda` 仅支持 Linux x86_64 NVIDIA GPU，用于中英流式 Zipformer 编码器。包含 CUDA 12.8、cuDNN、ONNX Runtime 1.24.4 和固定 FP32 图；模型包仍不能包含原生程序。安装需官方签名、完整文件校验及实际 GPU 图自检，失败保留原版。Android 继续使用 APK 内置库，Windows 尚不兼容此独立套件。

源码清单在 `sources/inference_runtimes/<id>/<version>/`，每版保留 `manifest.json` 及 `release.json`。manifest 单独签名，ZIP 以完整字节签名；日常 CI 验证 manifest 后复用 Release 资产，不下载数 GB 的原生包，也不会被孤立包清理删除。历史版本保持可用，客户端可回滚。

发布流程（官方密钥仅从环境或本地密钥文件读取，不提交私钥）：

1. 在主工程用 `scripts/package-cuda-runtime.py` 构建并实际探测 GPU，附带上游全部条款、第三方通知和构建来源。
2. `python3 scripts/register_runtime.py --artifacts /path/to/artifacts --key-file /path/to/official-key.pkcs8.b64`，流式复核全部归档内容后签名，并登记小型源清单。相同版本禁止替换不同字节。
3. 使用正式签名归档，在隔离 Linux 宿主完成网络下载、实际自检、听写、失败保留、启停和回滚测试。
4. 创建 `inference-runtimes-v1` Release，上传 ZIP 与 `.sig`；不要把大归档放进 Git。提交源清单和构建器，由 CI 签名索引。
5. 核对 Pages / Raw 的运行时分类、搜索、签名和下载，再用正式源安装验证。

发布 CI 使用 `--reuse-published-plugins` 校验并保留已上架插件的原归档，避免更新模型或运行时时因 Rust 编译器变化重写旧插件。同版本的插件元数据变更会报错；插件源代码更新必须提升版本。新版本仍正常编译和签名。

依赖 NVIDIA 专有可再分发条款，安装前应阅读包内 `licenses/`。主存至少 4 GiB、显存至少 1 GiB 可用，glibc 2.34+，建议驱动 570.26+。

## 模型与共享词库依赖

文本模型在 package.json、语音模型在 models.json 的模型条目中可选声明以下 meta 字段。运行时版本表示宿主接口版本，语音接口 ID 为 org.omniime.runtime.asr.cpu。缺省沿用内置 CPU 接口，无需重复下载。

中英流式 Zipformer 也可在新版本中要求 `org.omniime.runtime.asr.zipformer.cuda`，由支持独立运行时的客户端组合安装和保护依赖；旧客户端会拒绝未知运行时。现有正式 Zipformer 仍保留 CPU 缺省，Linux 用户可单独安装 CUDA 加速包，不影响 Android 和 CPU 用户。

~~~json
{
  "meta": {
    "required_runtime": {"id": "org.omniime.runtime.text.cpu", "version": "^1"},
    "required_l1_packs": [{"id": "org.omniime.dict.medicine", "version": "^1"}]
  }
}
~~~

词库引用仓库包 ID，最多 32 个，不使用词库内的 pack_id。客户端按 SemVer 匹配，并检查同源签名、其他启用模型的版本要求及本地状态。发布前应升级模型版本，使用支持组合安装的客户端测试缺包、冲突、升级和回滚。旧版客户端不解析依赖，不应把必需词库写入面向旧客户端的现有版本。正式 daily-zh 未绑定示例医学词库。

需要在多个兼容词库中任选一个时，可把上述数组中的单项替换为以下依赖组。不同组必须同时满足，包 ID 在整个数组中唯一（含替代项共不超过 32 个），每个 any_of 至少两项，不嵌套。发布时仓库至少收录每组中的一个包。客户端优先复用同源、已启用且兼容的词库；否则按列表顺序选能与其他模型共存的版本。安装确认只计算选中项。已停用的词库不会被自动打开。只认识单项依赖的客户端将拒绝这种新格式。

~~~json
{"any_of": [
  {"id": "org.example.medical-full", "version": "^2"},
  {"id": "org.example.medical-lite", "version": "^1"}
]}
~~~

构建器从归档清单将依赖和解压大小写入签名索引的 meta_preview。原生库不作为模型或词库数据分发。

## 构建与发布工作流

### GitHub Actions 自动构建（`.github/workflows/publish-repo.yml`）

1. 当推送修改至 `main` 分支的 `sources/**`、`scripts/**` 或 `.github/workflows/publish-repo.yml` 时自动触发。
2. 支持手动 `workflow_dispatch`，可选 `rebuild_asr: true` 强制重新从上游 `k2-fsa/sherpa-onnx` 下载、校验、打包、签名并覆盖上传 GitHub Release（默认 Tag：`asr-models-v1`）。
3. 默认情况下，若 `v1/index.v1.json` 中已存在同 `(id, version)` 且签名有效的 ASR Release（`https://` 地址、`size_bytes > 0`、`sha256`、`signature` 与 `v1/packages/asr_model/<id>/<ver>/manifest.json` 完整），脚本会自动复用以加速日常构建。
4. 工作流使用 `OMNIIME_REPO_SIGNING_KEY_B64` 完成全部归档、`index.v1.json` 与 `repo.json` 的 Ed25519 签名，并将更新后的 `v1/` 提交推送至 `main`。

### 本地调试与验证

1. 跳过 ASR 大文件下载、快速构建并签名其余资源：
   ```bash
   python3 scripts/build_repo.py \
     --key-file ~/.config/omniime/keys/official-repo-ed25519.pkcs8.b64 \
     --skip-asr-download
   ```
2. 完整构建并上传 ASR 模型至 GitHub Release（需配置 `GH_TOKEN` / 登录 `gh`）：
   ```bash
   python3 scripts/build_repo.py \
     --key-file ~/.config/omniime/keys/official-repo-ed25519.pkcs8.b64 \
     --upload-asr-release \
     --force-rebuild-asr \
     --release-tag asr-models-v1
   ```
