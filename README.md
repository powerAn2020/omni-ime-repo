# OmniIME 官方在线资源仓库

OmniIME 官方静态资源仓库，面向 Linux (Fcitx5)、Windows (TSF) 与 Android 三端提供 **Wasm 插件、领域词库、皮肤主题、表情包、自定义键盘布局、本地文本增强模型与语音识别模型** 的 Ed25519 签名分发与在线更新。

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
| `org.omniime.text.daily-zh` | 日常中文 · 三元语言模型 | `2.0.0` | `sources/text_models/daily-zh` |

模型包只包含经限额和格式校验的文本数据，不携带原生执行代码。新版客户端可在“语音与文本增强”中启用候选重排、简拼、整句或语音纠正能力。

### 7. 本地语音识别模型（`asr_model` · GitHub Release `.zip`）

| 包 ID | 名称 | 当前版本 | 配置路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.asr.sensevoice-small-int8` | SenseVoice Small 多语种离线 (int8) | `2025.09.09` | `sources/asr_models/models.json` |
| `org.omniime.asr.zipformer-zh-en-streaming-int8` | Streaming Zipformer 中英流式 (int8) | `2023.02.20` | `sources/asr_models/models.json` |
| `org.omniime.asr.paraformer-zh-small-int8` | Paraformer-zh Small 中文轻量 (int8) | `2024.03.09` | `sources/asr_models/models.json` |

---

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
