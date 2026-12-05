# OmniIME 官方在线资源仓库

OmniIME 官方静态资源仓库，面向 Linux (Fcitx5)、Windows (TSF) 与 Android 三端提供插件、领域词库、皮肤主题、表情包、自定义键盘布局与本地语音模型的签名分发与在线更新。

- **主仓库地址（GitHub Pages）**：`https://poweran2020.github.io/omni-ime-repo/v1`
- **备用镜像地址（GitHub Raw）**：`https://raw.githubusercontent.com/powerAn2020/omni-ime-repo/main/v1`
- **官方签名 Key ID**：`omniime-official-2026`（Ed25519 公钥 SHA-256 指纹：`96217a94457d38926a4943eb41404f7f2fb21567b717d1fc402a46ab2b219ed9`）

## 已迁移内置插件列表

| 插件 ID | 名称 | 当前版本 | 源码路径 |
| :--- | :--- | :---: | :--- |
| `org.omniime.calc-evaluator` | 快捷计算器 | `1.0.0` | `sources/plugins/calc-evaluator` |
| `org.omniime.clip-cleaner` | ClearURLs 链接清洗器 | `1.0.0` | `sources/plugins/clip-cleaner` |
| `org.omniime.dev-toolkit` | 开发者工具箱 | `1.0.0` | `sources/plugins/dev-toolkit` |
| `org.omniime.emoji-search` | Emoji 与颜文字检索 | `1.0.0` | `sources/plugins/emoji-search` |
| `org.omniime.ai-inline-assist` | AI 行内翻译与润色 | `1.0.0` | `sources/plugins/ai-inline-assist` |

## 后续如何更新插件

1. 修改 `sources/plugins/<plugin>/src/` 代码并提升 `plugin.toml` 与 `Cargo.toml` 中的语义版本号（如 `1.0.1`）。
2. 推送至 `main` 分支后，GitHub Actions（`.github/workflows/publish-repo.yml`）会自动使用 `wasm32-wasip2` 编译、生成 `.omniplugin` 归档包与 `manifest.json`，使用仓秘钥 `OMNIIME_REPO_SIGNING_KEY_B64` 完成 Ed25519 签名并提交至 `v1/`。
3. 如需本地调试构建：
   ```bash
   python3 scripts/build_repo.py --key-file ~/.config/omniime/keys/official-repo-ed25519.pkcs8.b64
   ```
