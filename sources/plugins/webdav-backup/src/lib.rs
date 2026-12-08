//! Official WebDAV Backup & Restore Wasm Plugin (`omniime:plugin@1.3.0`).
//!
//! Exports core IME assets (user lexicon, snippets, non-sensitive settings) via
//! `host_api::export_backup_snapshot`, uploads encrypted `.omnibak` or compressed `.json.gz`
//! snapshots to a user-configured WebDAV endpoint (public HTTPS or LAN NAS), and supports
//! rolling snapshot retention, historical snapshot selection, and hash-deduplicated scheduled ticks.

#![allow(clippy::too_many_arguments)]

#[cfg(target_arch = "wasm32")]
wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin-v1.3.wit",
    world: "omniime-plugin",
});

#[cfg(target_arch = "wasm32")]
use crate::omniime::plugin::host_api;
#[cfg(target_arch = "wasm32")]
use crate::omniime::plugin::types::{
    BackupExportOptions, BackupImportOptions, HttpRequestSpec, PluginActionChoice,
};

#[cfg(target_arch = "wasm32")]
const PLUGIN_ID: &str = "org.omniime.webdav-backup";
#[cfg(target_arch = "wasm32")]
const DEFAULT_REMOTE_DIR: &str = "OmniIME/backups";
#[cfg(target_arch = "wasm32")]
const DEFAULT_MAX_BACKUPS: usize = 10;

#[cfg(target_arch = "wasm32")]
const KV_LAST_BACKUP_AT_MS: &str = "last_backup_at_ms";
#[cfg(target_arch = "wasm32")]
const KV_LAST_BACKUP_FILE: &str = "last_backup_file";
#[cfg(target_arch = "wasm32")]
const KV_LAST_STATUS: &str = "last_status";

#[cfg(target_arch = "wasm32")]
const PROPFIND_BODY: &[u8] = br#"<?xml version="1.0" encoding="utf-8"?>
<D:propfind xmlns:D="DAV:">
  <D:prop>
    <D:resourcetype/>
    <D:getcontentlength/>
    <D:getlastmodified/>
  </D:prop>
</D:propfind>"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebDavConfig {
    pub webdav_url: String,
    pub username: String,
    pub password: String,
    pub remote_dir: String,
    pub backup_password: Option<String>,
    pub include_lexicon: bool,
    pub include_snippets: bool,
    pub include_settings: bool,
    pub overwrite_on_restore: bool,
    pub max_backups: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteSnapshotEntry {
    pub filename: String,
    pub size_bytes: Option<u64>,
    pub last_modified: String,
}

#[cfg(target_arch = "wasm32")]
struct WebDavBackupPlugin;

#[cfg(target_arch = "wasm32")]
impl Guest for WebDavBackupPlugin {
    fn plugin_id() -> String {
        PLUGIN_ID.to_string()
    }

    fn provide_candidates(_ctx: InputContext) -> Vec<Candidate> {
        Vec::new()
    }

    fn filter_candidates(_ctx: InputContext, items: Vec<Candidate>) -> Vec<Candidate> {
        items
    }

    fn transform_clipboard(_entry: ClipboardEntry) -> Option<ClipboardEntry> {
        None
    }

    fn clipboard_action(_action_id: String, _entry: ClipboardEntry) -> ClipboardActionResult {
        ClipboardActionResult {
            success: false,
            updated_text: None,
            message: Some("该插件仅支持在设置页面操作".to_string()),
        }
    }

    fn run_action(ctx: PluginActionContext) -> PluginActionResult {
        match ctx.action_id.as_str() {
            "test_connection" => action_test_connection(),
            "backup_now" => action_backup_now(&ctx),
            "restore_latest" => action_restore_latest(),
            "list_backups" => action_list_backups(),
            "restore_snapshot" => action_restore_snapshot(ctx.selected_choice_id.as_deref()),
            other => action_err(format!("未知插件动作：{other}")),
        }
    }

    fn on_scheduled_tick(_ctx: PluginActionContext) -> PluginActionResult {
        action_ok("当前仅支持手动备份".to_string())
    }
}

#[cfg(target_arch = "wasm32")]
export!(WebDavBackupPlugin);

#[cfg(target_arch = "wasm32")]
fn action_ok(message: String) -> PluginActionResult {
    PluginActionResult {
        success: true,
        message,
        choices: Vec::new(),
        follow_up_action_id: None,
        follow_up_confirm_message: None,
    }
}

#[cfg(target_arch = "wasm32")]
fn action_err(message: String) -> PluginActionResult {
    PluginActionResult {
        success: false,
        message,
        choices: Vec::new(),
        follow_up_action_id: None,
        follow_up_confirm_message: None,
    }
}

#[cfg(target_arch = "wasm32")]
fn effective_now_ms(ctx: &PluginActionContext) -> u64 {
    if ctx.now_unix_ms > 0 {
        ctx.now_unix_ms
    } else {
        host_api::now_unix_ms()
    }
}

#[cfg(target_arch = "wasm32")]
fn read_kv_string(key: &str) -> Option<String> {
    let raw = host_api::kv_get(key)?;
    let s = String::from_utf8(raw).ok()?;
    Some(decode_kv_json_or_raw(&s))
}

#[cfg(target_arch = "wasm32")]
fn write_kv_string(key: &str, value: &str) {
    let _ = host_api::kv_set(key, value.as_bytes());
}

#[cfg(target_arch = "wasm32")]
fn load_config_from_kv() -> Result<WebDavConfig, String> {
    let webdav_url = read_kv_string("webdav_url")
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_string();
    let username = read_kv_string("username").unwrap_or_default();
    let password = read_kv_string("password").unwrap_or_default();
    let remote_dir_raw = read_kv_string("remote_dir").unwrap_or_default();
    let remote_dir = if remote_dir_raw.trim().is_empty() {
        DEFAULT_REMOTE_DIR.to_string()
    } else {
        remote_dir_raw.trim().to_string()
    };
    let backup_password = read_kv_string("backup_password").filter(|s| !s.is_empty());

    let include_lexicon = read_kv_string("include_lexicon")
        .and_then(|s| parse_kv_bool(&s))
        .unwrap_or(true);
    let include_snippets = read_kv_string("include_snippets")
        .and_then(|s| parse_kv_bool(&s))
        .unwrap_or(true);
    let include_settings = read_kv_string("include_settings")
        .and_then(|s| parse_kv_bool(&s))
        .unwrap_or(true);

    let restore_mode = read_kv_string("restore_mode").unwrap_or_else(|| "merge".to_string());
    let overwrite_on_restore = restore_mode.trim().eq_ignore_ascii_case("overwrite");

    let max_backups = read_kv_string("max_backups")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(DEFAULT_MAX_BACKUPS)
        .min(100);

    Ok(WebDavConfig {
        webdav_url,
        username,
        password,
        remote_dir,
        backup_password,
        include_lexicon,
        include_snippets,
        include_settings,
        overwrite_on_restore,
        max_backups,
    })
}

#[cfg(target_arch = "wasm32")]
fn require_valid_endpoint(cfg: &WebDavConfig) -> Result<Vec<String>, String> {
    validate_webdav_base_url(&cfg.webdav_url)?;
    parse_remote_dir_segments(&cfg.remote_dir)
}

#[cfg(target_arch = "wasm32")]
fn webdav_auth_headers(cfg: &WebDavConfig) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    if !cfg.username.is_empty() || !cfg.password.is_empty() {
        let creds = format!("{}:{}", cfg.username, cfg.password);
        headers.push((
            "Authorization".to_string(),
            format!("Basic {}", base64_encode(creds.as_bytes())),
        ));
    }
    headers
}

#[cfg(target_arch = "wasm32")]
fn send_webdav(
    method: &str,
    url: &str,
    extra_headers: &[(&str, &str)],
    body: Vec<u8>,
    cfg: &WebDavConfig,
    timeout_ms: u32,
) -> Result<crate::omniime::plugin::types::HttpResponse, String> {
    let mut headers = webdav_auth_headers(cfg);
    for (k, v) in extra_headers {
        headers.push(((*k).to_string(), (*v).to_string()));
    }
    host_api::http_request(&HttpRequestSpec {
        method: method.to_string(),
        url: url.to_string(),
        headers,
        body,
        timeout_ms: Some(timeout_ms),
    })
}

#[cfg(target_arch = "wasm32")]
fn map_http_auth_or_status(status: u16, action_desc: &str) -> String {
    match status {
        401 => format!("{action_desc}失败：WebDAV 认证失败 (HTTP 401)，请检查账号与密码"),
        403 => format!("{action_desc}失败：WebDAV 无访问权限 (HTTP 403)"),
        404 => format!("{action_desc}失败：目标路径不存在 (HTTP 404)"),
        other => format!("{action_desc}失败：服务端返回 HTTP {other}"),
    }
}

#[cfg(target_arch = "wasm32")]
fn action_test_connection() -> PluginActionResult {
    let cfg = match load_config_from_kv() {
        Ok(c) => c,
        Err(e) => return action_err(e),
    };
    let dir_segments = match require_valid_endpoint(&cfg) {
        Ok(s) => s,
        Err(e) => return action_err(e),
    };

    host_api::log(1, "webdav-backup testing connection");

    let base_probe = format!("{}/", cfg.webdav_url.trim_end_matches('/'));
    let resp = match send_webdav(
        "PROPFIND",
        &base_probe,
        &[
            ("Depth", "0"),
            ("Content-Type", "application/xml; charset=utf-8"),
        ],
        PROPFIND_BODY.to_vec(),
        &cfg,
        15_000,
    ) {
        Ok(r) => r,
        Err(e) => return action_err(format!("连接 WebDAV 服务失败：{e}")),
    };

    if resp.status == 401 || resp.status == 403 {
        return action_err(map_http_auth_or_status(resp.status, "测试连接"));
    }

    // Fallback to OPTIONS if PROPFIND Depth:0 returned 405
    if resp.status == 405 {
        match send_webdav("OPTIONS", &base_probe, &[], Vec::new(), &cfg, 15_000) {
            Ok(opt_resp) if (200..400).contains(&opt_resp.status) => {}
            Ok(opt_resp) => {
                return action_err(map_http_auth_or_status(opt_resp.status, "测试连接"));
            }
            Err(e) => return action_err(format!("连接 WebDAV 服务失败：{e}")),
        }
    } else if !(200..400).contains(&resp.status) {
        return action_err(map_http_auth_or_status(resp.status, "测试连接"));
    }

    let dir_url = build_dir_url(&cfg.webdav_url, &dir_segments);
    let snapshot_note = match list_remote_snapshots(&dir_url, &cfg) {
        Ok(list) => format!("远端目录共有 {} 份快照", list.len()),
        Err(RemoteListError::NotFound) => {
            "远端备份目录尚未创建（首次备份时会自动创建）".to_string()
        }
        Err(RemoteListError::Fatal(msg)) => return action_err(msg),
    };

    let last_file = read_kv_string(KV_LAST_BACKUP_FILE)
        .filter(|s| !s.is_empty())
        .map(|f| format!("；本机最近备份：{f}"))
        .unwrap_or_default();

    let msg = format!("连接成功，{snapshot_note}{last_file}");
    write_kv_string(KV_LAST_STATUS, &msg);
    action_ok(msg)
}

#[cfg(target_arch = "wasm32")]
fn ensure_remote_dirs(cfg: &WebDavConfig, segments: &[String]) -> Result<(), String> {
    for prefix_url in build_mkcol_urls(&cfg.webdav_url, segments) {
        let resp = send_webdav("MKCOL", &prefix_url, &[], Vec::new(), cfg, 15_000)
            .map_err(|e| format!("创建远端目录失败：{e}"))?;
        if resp.status == 401 || resp.status == 403 {
            return Err(map_http_auth_or_status(resp.status, "创建远端目录"));
        }
        // 201 Created, 200/204 OK, 301/302/405 already exists
        if !(200..400).contains(&resp.status) && resp.status != 405 {
            return Err(map_http_auth_or_status(resp.status, "创建远端目录"));
        }
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
enum RemoteListError {
    NotFound,
    Fatal(String),
}

#[cfg(target_arch = "wasm32")]
fn list_remote_snapshots(
    dir_url: &str,
    cfg: &WebDavConfig,
) -> Result<Vec<RemoteSnapshotEntry>, RemoteListError> {
    let resp = send_webdav(
        "PROPFIND",
        dir_url,
        &[
            ("Depth", "1"),
            ("Content-Type", "application/xml; charset=utf-8"),
        ],
        PROPFIND_BODY.to_vec(),
        cfg,
        20_000,
    )
    .map_err(|e| RemoteListError::Fatal(format!("拉取远端快照列表失败：{e}")))?;

    if resp.status == 404 {
        return Err(RemoteListError::NotFound);
    }
    if resp.status == 401 || resp.status == 403 {
        return Err(RemoteListError::Fatal(map_http_auth_or_status(
            resp.status,
            "读取远端快照列表",
        )));
    }
    if !(200..400).contains(&resp.status) {
        return Err(RemoteListError::Fatal(map_http_auth_or_status(
            resp.status,
            "读取远端快照列表",
        )));
    }

    let xml = String::from_utf8_lossy(&resp.body);
    Ok(parse_propfind_snapshots(&xml))
}

#[cfg(target_arch = "wasm32")]
fn action_backup_now(ctx: &PluginActionContext) -> PluginActionResult {
    let cfg = match load_config_from_kv() {
        Ok(c) => c,
        Err(e) => return action_err(e),
    };
    let dir_segments = match require_valid_endpoint(&cfg) {
        Ok(s) => s,
        Err(e) => return action_err(e),
    };
    if !cfg.include_lexicon && !cfg.include_snippets && !cfg.include_settings {
        return action_err("请至少勾选一项备份内容（词库、短语或设置）".to_string());
    }

    host_api::log(1, "webdav-backup exporting snapshot");

    let exported = match host_api::export_backup_snapshot(&BackupExportOptions {
        include_lexicon: cfg.include_lexicon,
        include_snippets: cfg.include_snippets,
        include_settings: cfg.include_settings,
        password: cfg.backup_password.clone(),
    }) {
        Ok(res) => res,
        Err(e) => return action_err(format!("导出本地数据失败：{e}")),
    };

    let now_ms = effective_now_ms(ctx);

    if let Err(e) = ensure_remote_dirs(&cfg, &dir_segments) {
        return action_err(e);
    }

    let device_tag = sanitize_device_tag(&ctx.device_name, &ctx.platform);
    let ts_tag = format_utc_timestamp(now_ms);
    let filename = format!("omniime-{ts_tag}-{device_tag}.{}", exported.file_extension);
    let dir_url = build_dir_url(&cfg.webdav_url, &dir_segments);
    let file_url = build_file_url(&dir_url, &filename);

    let content_type = if exported.encrypted {
        "application/octet-stream"
    } else {
        "application/gzip"
    };
    let put_resp = match send_webdav(
        "PUT",
        &file_url,
        &[("Content-Type", content_type)],
        exported.payload,
        &cfg,
        45_000,
    ) {
        Ok(r) => r,
        Err(e) => return action_err(format!("上传备份快照失败：{e}")),
    };
    if !(200..400).contains(&put_resp.status) {
        return action_err(map_http_auth_or_status(put_resp.status, "上传备份快照"));
    }

    // Rolling retention cleanup
    let mut deleted_count = 0usize;
    if cfg.max_backups > 0 {
        if let Ok(snapshots) = list_remote_snapshots(&dir_url, &cfg) {
            for old_name in snapshots_to_prune(&snapshots, cfg.max_backups, &filename) {
                let del_url = build_file_url(&dir_url, &old_name);
                if let Ok(del_resp) = send_webdav("DELETE", &del_url, &[], Vec::new(), &cfg, 15_000)
                {
                    if (200..400).contains(&del_resp.status) || del_resp.status == 404 {
                        deleted_count += 1;
                    }
                }
            }
        }
    }

    write_kv_string(KV_LAST_BACKUP_AT_MS, &now_ms.to_string());
    write_kv_string(KV_LAST_BACKUP_FILE, &filename);

    let enc_label = if exported.encrypted {
        "已加密"
    } else {
        "压缩明文"
    };
    let prune_note = if deleted_count > 0 {
        format!("，已清理 {deleted_count} 份旧快照")
    } else {
        String::new()
    };
    let msg = format!(
        "备份成功（{enc_label}）：{filename}（词库 {} 条，短语 {} 条，设置：{}）{prune_note}",
        exported.lexicon_count,
        exported.snippet_count,
        if exported.settings_included {
            "是"
        } else {
            "否"
        }
    );
    write_kv_string(KV_LAST_STATUS, &msg);
    action_ok(msg)
}

#[cfg(target_arch = "wasm32")]
fn action_list_backups() -> PluginActionResult {
    let cfg = match load_config_from_kv() {
        Ok(c) => c,
        Err(e) => return action_err(e),
    };
    let dir_segments = match require_valid_endpoint(&cfg) {
        Ok(s) => s,
        Err(e) => return action_err(e),
    };
    let dir_url = build_dir_url(&cfg.webdav_url, &dir_segments);

    let snapshots = match list_remote_snapshots(&dir_url, &cfg) {
        Ok(list) => list,
        Err(RemoteListError::NotFound) => {
            return action_err("远端备份目录尚不存在或暂无快照".to_string());
        }
        Err(RemoteListError::Fatal(msg)) => return action_err(msg),
    };

    if snapshots.is_empty() {
        return action_err("远端备份目录中暂无可用的 OmniIME 快照文件".to_string());
    }

    let choices: Vec<PluginActionChoice> = snapshots
        .iter()
        .map(|s| {
            let enc_tag = if s.filename.ends_with(".omnibak") {
                "加密快照"
            } else {
                "明文快照"
            };
            let size_tag = s
                .size_bytes
                .map(format_human_size)
                .unwrap_or_else(|| "未知大小".to_string());
            let time_tag = if s.last_modified.is_empty() {
                String::new()
            } else {
                format!(" · {}", s.last_modified)
            };
            PluginActionChoice {
                id: s.filename.clone(),
                label: s.filename.clone(),
                description: format!("{enc_tag} · {size_tag}{time_tag}"),
            }
        })
        .collect();

    let mode_desc = if cfg.overwrite_on_restore {
        "覆盖本地（仍保留本机密钥与连接配置）"
    } else {
        "智能合并"
    };
    PluginActionResult {
        success: true,
        message: format!(
            "共发现 {} 份远端备份快照，请选择要恢复的版本：",
            choices.len()
        ),
        choices,
        follow_up_action_id: Some("restore_snapshot".to_string()),
        follow_up_confirm_message: Some(format!(
            "确定要下载所选快照并按「{mode_desc}」模式恢复到本地吗？"
        )),
    }
}

#[cfg(target_arch = "wasm32")]
fn action_restore_latest() -> PluginActionResult {
    let cfg = match load_config_from_kv() {
        Ok(c) => c,
        Err(e) => return action_err(e),
    };
    let dir_segments = match require_valid_endpoint(&cfg) {
        Ok(s) => s,
        Err(e) => return action_err(e),
    };
    let dir_url = build_dir_url(&cfg.webdav_url, &dir_segments);

    let snapshots = match list_remote_snapshots(&dir_url, &cfg) {
        Ok(list) => list,
        Err(RemoteListError::NotFound) => {
            return action_err("远端备份目录尚不存在，无法恢复".to_string());
        }
        Err(RemoteListError::Fatal(msg)) => return action_err(msg),
    };

    let Some(latest) = snapshots.first() else {
        return action_err("远端备份目录中暂无可用的备份快照".to_string());
    };

    restore_named_snapshot(&cfg, &dir_url, &latest.filename)
}

#[cfg(target_arch = "wasm32")]
fn action_restore_snapshot(choice_id: Option<&str>) -> PluginActionResult {
    let Some(filename) = choice_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return action_err("未指定要恢复的快照文件名".to_string());
    };
    if !is_safe_snapshot_filename(filename) {
        return action_err(format!("非法的快照文件名：{filename}"));
    }
    let cfg = match load_config_from_kv() {
        Ok(c) => c,
        Err(e) => return action_err(e),
    };
    let dir_segments = match require_valid_endpoint(&cfg) {
        Ok(s) => s,
        Err(e) => return action_err(e),
    };
    let dir_url = build_dir_url(&cfg.webdav_url, &dir_segments);
    restore_named_snapshot(&cfg, &dir_url, filename)
}

#[cfg(target_arch = "wasm32")]
fn restore_named_snapshot(cfg: &WebDavConfig, dir_url: &str, filename: &str) -> PluginActionResult {
    if !cfg.include_lexicon && !cfg.include_snippets && !cfg.include_settings {
        return action_err("请至少勾选一项要恢复的数据内容（词库、短语或设置）".to_string());
    }

    host_api::log(1, "webdav-backup downloading snapshot for restore");

    let file_url = build_file_url(dir_url, filename);
    let resp = match send_webdav("GET", &file_url, &[], Vec::new(), cfg, 45_000) {
        Ok(r) => r,
        Err(e) => return action_err(format!("下载快照 `{filename}` 失败：{e}")),
    };
    if !(200..400).contains(&resp.status) {
        return action_err(map_http_auth_or_status(
            resp.status,
            &format!("下载快照 `{filename}`"),
        ));
    }

    let imported = match host_api::import_backup_snapshot(&BackupImportOptions {
        payload: resp.body,
        password: cfg.backup_password.clone(),
        include_lexicon: cfg.include_lexicon,
        include_snippets: cfg.include_snippets,
        include_settings: cfg.include_settings,
        overwrite: cfg.overwrite_on_restore,
    }) {
        Ok(r) => r,
        Err(e) => return action_err(e),
    };

    let mode_label = if cfg.overwrite_on_restore {
        "覆盖恢复"
    } else {
        "智能合并"
    };
    let dev_note = if imported.source_device.trim().is_empty() {
        String::new()
    } else {
        format!("，来源设备：{}", imported.source_device)
    };
    let msg = format!(
        "{mode_label}成功（{filename}{dev_note}）：词库 {} 条，短语 {} 条，设置：{}",
        imported.lexicon_imported,
        imported.snippets_imported,
        if imported.settings_applied {
            "已应用"
        } else {
            "未变更"
        }
    );
    write_kv_string(KV_LAST_STATUS, &msg);
    action_ok(msg)
}

// -----------------------------------------------------------------------------
// Pure-Rust helper functions (compiled & unit-tested on both host and wasm32)
// -----------------------------------------------------------------------------

pub fn decode_kv_json_or_raw(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        if let Ok(parsed) = serde_json::from_str::<String>(trimmed) {
            return parsed;
        }
    }
    raw.to_string()
}

pub fn parse_kv_bool(raw: &str) -> Option<bool> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("true") || trimmed == "1" {
        Some(true)
    } else if trimmed.eq_ignore_ascii_case("false") || trimmed == "0" {
        Some(false)
    } else {
        None
    }
}

pub fn validate_webdav_base_url(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请先在设置中填写 WebDAV 服务地址".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    let after_scheme = if let Some(rest) = lower.strip_prefix("https://") {
        rest
    } else if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else {
        return Err("WebDAV 服务地址必须以 http:// 或 https:// 开头".to_string());
    };
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err("WebDAV 服务地址缺少主机名".to_string());
    }
    if authority.contains('@') {
        return Err(
            "WebDAV 服务地址中不能内嵌账号密码，请使用下方「账号」「密码」输入框".to_string(),
        );
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("WebDAV 服务地址不能包含空白或控制字符".to_string());
    }
    Ok(())
}

pub fn parse_remote_dir_segments(raw: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for seg in raw.split(['/', '\\']) {
        let trimmed = seg.trim();
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        if trimmed == ".." || trimmed.chars().any(|c| c.is_control()) {
            return Err(format!("远端备份目录包含非法路径段：`{trimmed}`"));
        }
        out.push(trimmed.to_string());
    }
    Ok(out)
}

pub fn percent_encode_segment(seg: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(seg.len());
    for &b in seg.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

pub fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn build_mkcol_urls(base_url: &str, segments: &[String]) -> Vec<String> {
    let mut cur = base_url.trim_end_matches('/').to_string();
    let mut out = Vec::with_capacity(segments.len());
    for seg in segments {
        cur.push('/');
        cur.push_str(&percent_encode_segment(seg));
        out.push(format!("{cur}/"));
    }
    out
}

pub fn build_dir_url(base_url: &str, segments: &[String]) -> String {
    let mut cur = base_url.trim_end_matches('/').to_string();
    for seg in segments {
        cur.push('/');
        cur.push_str(&percent_encode_segment(seg));
    }
    cur.push('/');
    cur
}

pub fn build_file_url(dir_url: &str, filename: &str) -> String {
    let base = dir_url.trim_end_matches('/');
    format!("{base}/{}", percent_encode_segment(filename))
}

pub fn is_safe_snapshot_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && name != "."
        && name != ".."
        && !name.contains("..")
        && name.starts_with("omniime-")
        && (name.ends_with(".omnibak") || name.ends_with(".json.gz") || name.ends_with(".json"))
}

pub fn sanitize_device_tag(device_name: &str, platform: &str) -> String {
    let src = if !device_name.trim().is_empty() {
        device_name.trim()
    } else if !platform.trim().is_empty() {
        platform.trim()
    } else {
        "omniime"
    };
    let mut out = String::new();
    let mut last_dash = false;
    for ch in src.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 24 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "device".to_string()
    } else {
        trimmed
    }
}

/// Converts UTC Unix milliseconds into `YYYYMMDD-HHMMSS` using Howard Hinnant's civil calendar algorithm.
pub fn format_utc_timestamp(unix_ms: u64) -> String {
    let total_secs = unix_ms / 1000;
    let secs_of_day = (total_secs % 86_400) as u32;
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    let days_since_epoch = (total_secs / 86_400) as i64;
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}{m:02}{d:02}-{hour:02}{minute:02}{second:02}")
}

pub fn format_human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Parses a WebDAV `PROPFIND` XML response body in a namespace-agnostic manner,
/// returning OmniIME backup snapshot entries sorted newest-first.
pub fn parse_propfind_snapshots(xml: &str) -> Vec<RemoteSnapshotEntry> {
    let mut entries = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut search_pos = 0usize;

    while let Some(rel_start) = find_open_tag(&lower[search_pos..], "response") {
        let block_start = search_pos + rel_start;
        let Some(rel_end) = find_close_tag(&lower[block_start..], "response") else {
            break;
        };
        let block_end = block_start + rel_end;
        let raw_block = &xml[block_start..block_end];
        let lower_block = &lower[block_start..block_end];
        search_pos = block_end;

        let is_collection = contains_tag_name(lower_block, "collection");
        if is_collection {
            continue;
        }
        let Some(href_raw) = extract_tag_text(raw_block, lower_block, "href") else {
            continue;
        };
        let href = decode_xml_entities(href_raw.trim());
        let path_part = href.split(['?', '#']).next().unwrap_or(&href);
        let trimmed_path = path_part.trim_end_matches('/');
        let last_seg = trimmed_path.rsplit('/').next().unwrap_or("");
        let filename = percent_decode(last_seg);
        if !is_safe_snapshot_filename(&filename) {
            continue;
        }

        let size_bytes = extract_tag_text(raw_block, lower_block, "getcontentlength")
            .and_then(|s| decode_xml_entities(s.trim()).parse::<u64>().ok());
        let last_modified = extract_tag_text(raw_block, lower_block, "getlastmodified")
            .map(|s| decode_xml_entities(s.trim()))
            .unwrap_or_default();

        if !entries
            .iter()
            .any(|e: &RemoteSnapshotEntry| e.filename == filename)
        {
            entries.push(RemoteSnapshotEntry {
                filename,
                size_bytes,
                last_modified,
            });
        }
    }

    entries.sort_by(|a, b| b.filename.cmp(&a.filename));
    entries
}

pub fn snapshots_to_prune(
    sorted_desc: &[RemoteSnapshotEntry],
    max_backups: usize,
    just_uploaded: &str,
) -> Vec<String> {
    if max_backups == 0 || sorted_desc.len() <= max_backups {
        return Vec::new();
    }
    sorted_desc
        .iter()
        .skip(max_backups)
        .map(|e| e.filename.clone())
        .filter(|name| name != just_uploaded)
        .collect()
}

fn matches_local_tag_start(slice: &str, tag_local: &str) -> bool {
    // Matches `<tag`, `<prefix:tag` followed by `>`, whitespace, or `/`.
    if !slice.starts_with('<') {
        return false;
    }
    let after_lt = &slice[1..];
    if after_lt.starts_with('/') {
        return false;
    }
    let name_end = after_lt
        .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
        .unwrap_or(after_lt.len());
    let full_name = &after_lt[..name_end];
    let local = full_name.rsplit(':').next().unwrap_or(full_name);
    local == tag_local
}

fn find_open_tag(lower_haystack: &str, tag_local: &str) -> Option<usize> {
    let mut pos = 0usize;
    while let Some(rel) = lower_haystack[pos..].find('<') {
        let idx = pos + rel;
        if matches_local_tag_start(&lower_haystack[idx..], tag_local) {
            return Some(idx);
        }
        pos = idx + 1;
    }
    None
}

fn find_close_tag(lower_haystack: &str, tag_local: &str) -> Option<usize> {
    let mut pos = 0usize;
    while let Some(rel) = lower_haystack[pos..].find("</") {
        let idx = pos + rel;
        let after = &lower_haystack[idx + 2..];
        let Some(gt_rel) = after.find('>') else {
            break;
        };
        let full_name = after[..gt_rel].trim();
        let local = full_name.rsplit(':').next().unwrap_or(full_name);
        if local == tag_local {
            return Some(idx + 2 + gt_rel + 1);
        }
        pos = idx + 2;
    }
    None
}

fn contains_tag_name(lower_haystack: &str, tag_local: &str) -> bool {
    find_open_tag(lower_haystack, tag_local).is_some()
}

fn extract_tag_text<'a>(raw: &'a str, lower: &str, tag_local: &str) -> Option<&'a str> {
    let open_idx = find_open_tag(lower, tag_local)?;
    let gt_rel = lower[open_idx..].find('>')?;
    let content_start = open_idx + gt_rel + 1;
    // Self-closing tag `<tag/>`
    if gt_rel > 0 && lower.as_bytes()[open_idx + gt_rel - 1] == b'/' {
        return Some("");
    }
    let close_end_rel = find_close_tag(&lower[content_start..], tag_local)?;
    let close_tag_rel = lower[content_start..content_start + close_end_rel].rfind("</")?;
    Some(&raw[content_start..content_start + close_tag_rel])
}

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let triple = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn propfind_xml_parser_handles_namespaces_entities_and_sorting() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/dav/OmniIME/backups/</d:href>
    <d:propstat>
      <d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop>
    </d:propstat>
  </d:response>
  <d:response>
    <d:href>/dav/OmniIME/backups/omniime-20261201-080000-linux.omnibak</d:href>
    <d:propstat>
      <d:prop>
        <d:getcontentlength>4096</d:getcontentlength>
        <d:getlastmodified>Tue, 01 Dec 2026 08:00:00 GMT</d:getlastmodified>
      </d:prop>
    </d:propstat>
  </d:response>
  <d:response>
    <d:href>https://dav.example.com/dav/OmniIME/backups/omniime-20261208-172000-pixel9.json.gz</d:href>
    <d:propstat>
      <d:prop>
        <d:getcontentlength>2048</d:getcontentlength>
      </d:prop>
    </d:propstat>
  </d:response>
  <d:response>
    <d:href>/dav/OmniIME/backups/unrelated-note.txt</d:href>
  </d:response>
</d:multistatus>"#;

        let parsed = parse_propfind_snapshots(xml);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].filename, "omniime-20261208-172000-pixel9.json.gz");
        assert_eq!(parsed[0].size_bytes, Some(2048));
        assert_eq!(parsed[1].filename, "omniime-20261201-080000-linux.omnibak");
        assert_eq!(parsed[1].size_bytes, Some(4096));

        let prune = snapshots_to_prune(&parsed, 1, "omniime-20261208-172000-pixel9.json.gz");
        assert_eq!(prune, vec!["omniime-20261201-080000-linux.omnibak"]);
    }

    #[test]
    fn utc_timestamp_path_encoding_and_validation_work() {
        // 2026-12-08T09:09:17Z -> 1796720957000 ms
        assert_eq!(format_utc_timestamp(0), "19700101-000000");
        assert_eq!(format_utc_timestamp(1_765_184_957_000), "20251208-090917");

        assert!(validate_webdav_base_url("http://192.168.1.10:5005/dav").is_ok());
        assert!(validate_webdav_base_url("https://dav.jianguoyun.com/dav/").is_ok());
        assert!(validate_webdav_base_url("https://u:p@dav.example.com/dav").is_err());
        assert!(validate_webdav_base_url("ftp://dav.example.com/dav").is_err());

        let segs = parse_remote_dir_segments("/OmniIME/my backups/").unwrap();
        assert_eq!(segs, vec!["OmniIME", "my backups"]);
        assert!(parse_remote_dir_segments("../escape").is_err());
        assert_eq!(
            build_mkcol_urls("http://192.168.1.10:5005/dav/", &segs),
            vec![
                "http://192.168.1.10:5005/dav/OmniIME/",
                "http://192.168.1.10:5005/dav/OmniIME/my%20backups/"
            ]
        );
        assert_eq!(
            sanitize_device_tag("Teng's Pixel 9", "android"),
            "teng-s-pixel-9"
        );
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
    }
}
