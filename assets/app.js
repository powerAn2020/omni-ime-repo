"use strict";

const MODULES = [
  {
    id: "all",
    title: "全部模块",
    icon: "📦",
    format: "v1 统一索引",
    specDesc: "展示官方仓库中已发布的全部在线资源包。",
  },
  {
    id: "plugin",
    title: "扩展插件",
    icon: "🧩",
    format: ".omniplugin (Wasm)",
    specDesc: "omniime:plugin@1.2 沙盒扩展：计算器、链接清洗、开发者命令、表情检索、AI 润色等。",
  },
  {
    id: "lexicon",
    title: "领域词库",
    icon: "📚",
    format: ".omnilex / .odict",
    specDesc: "L0/L1 压缩领域词库与 Rime 方案包，支持在线下载与零重启热加载。",
  },
  {
    id: "skin",
    title: "皮肤主题",
    icon: "🎨",
    format: ".omniskin / theme.json",
    specDesc: "三端统一声明式设计 Token（浅色/深色色彩、圆角、间距与键盘配色）。",
  },
  {
    id: "emoji",
    title: "表情包",
    icon: "😄",
    format: ".omniemoji / emojis.json",
    specDesc: "扩展 Emoji、中文语义关键词、颜文字及可复用贴纸分组包。",
  },
  {
    id: "keyboard_layout",
    title: "键盘布局",
    icon: "⌨️",
    format: ".omnilayout / layout.json",
    specDesc: "声明式 Android 键盘行列映射（支持上滑与长按扩展键）及桌面键位配置。",
  },
  {
    id: "text_model",
    title: "文本增强模型",
    icon: "文",
    format: "model.json + zh.olm (.zip)",
    specDesc: "离线中文语言模型，用于候选重排、简拼、整句和听写纠正。",
  },
  {
    id: "inference_runtime",
    title: "加速运行时",
    icon: "⚙️",
    format: "官方签名原生套件 (.zip)",
    specDesc: "独立的 GPU 加速组件，安装时校验平台、全部文件及实际设备。首个 CUDA 套件仅支持 Linux x86_64，Android 继续使用 APK 内置运行时。",
  },
  {
    id: "asr_model",
    title: "语音识别模型",
    icon: "🎙️",
    format: "sherpa-onnx (.zip / .tar.zst)",
    specDesc: "本地离线语音转文字模型梯队（SenseVoice-Small / Streaming Zipformer / Paraformer-zh / Silero VAD）。",
  },
];

const state = {
  repoMeta: null,
  indexData: null,
  manifestCache: new Map(),
  activeModule: "all",
  search: "",
  platform: "all",
};

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = String(text);
  return node;
}

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return idx === 0 ? `${val} B` : `${val.toFixed(1)} ${units[idx]}`;
}

function formatDate(iso) {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", { hour12: false });
}

function resolveV1Url(relOrAbs) {
  if (!relOrAbs) return "./v1/";
  const raw = String(relOrAbs).trim();
  if (raw.startsWith("https://") || raw.startsWith("http://")) return raw;
  return `./v1/${raw.replace(/^\.?\//, "")}`;
}

function getLatestRelease(pkg) {
  if (!pkg || !Array.isArray(pkg.releases) || pkg.releases.length === 0) return null;
  return pkg.releases.find((r) => r.version === pkg.latest_version) || pkg.releases[0];
}

function moduleMeta(id) {
  return MODULES.find((m) => m.id === id) || { id, title: id, icon: "📦", format: id, specDesc: "" };
}

/* Modern Web Guidance: 2-state color scheme toggle */
function setupThemeToggle() {
  const meta = document.querySelector('meta[name="color-scheme"]');
  const btn = document.getElementById("theme-toggle");
  const systemDarkQuery = window.matchMedia("(prefers-color-scheme: dark)");

  function getStored() {
    try {
      const v = localStorage.getItem("color-scheme");
      return v === "light" || v === "dark" ? v : null;
    } catch {
      return null;
    }
  }

  function applyScheme(stored) {
    meta.content = stored ?? "light dark";
  }

  btn.addEventListener("click", () => {
    const sysDark = systemDarkQuery.matches;
    const currentRendered = getStored() ?? (sysDark ? "dark" : "light");
    const target = currentRendered === "dark" ? "light" : "dark";
    const matchesSystem = (target === "dark") === sysDark;
    try {
      if (matchesSystem) {
        localStorage.removeItem("color-scheme");
      } else {
        localStorage.setItem("color-scheme", target);
      }
    } catch (_) {}
    applyScheme(matchesSystem ? null : target);
  });

  window.addEventListener("storage", (e) => {
    if (e.key === "color-scheme") {
      applyScheme(getStored());
    }
  });
}

/* Modern Web Guidance: Copy button using Invoker Commands + fallback */
function setupCopyButtons() {
  const timers = new WeakMap();
  let lastMessage = "";

  function legacyCopy(text) {
    const previousFocus = document.activeElement;
    const field = Object.assign(document.createElement("textarea"), { value: text });
    field.setAttribute("readonly", "");
    field.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
    document.body.append(field);
    field.select();
    try {
      return document.execCommand("copy");
    } finally {
      field.remove();
      previousFocus?.focus?.({ preventScroll: true });
    }
  }

  function report(button, ok) {
    const tip = button.nextElementSibling;
    if (!tip) return;
    clearTimeout(timers.get(button));
    button.removeAttribute("data-copied");
    button.removeAttribute("data-failed");
    let message = ok ? "已复制" : "复制失败";
    if (message === lastMessage) message += "\u00A0";
    lastMessage = message;
    tip.textContent = "";
    void button.offsetWidth;
    button.setAttribute(ok ? "data-copied" : "data-failed", "");
    requestAnimationFrame(() => {
      tip.textContent = message;
    });
    timers.set(
      button,
      setTimeout(() => {
        button.removeAttribute("data-copied");
        button.removeAttribute("data-failed");
        tip.textContent = "";
      }, 2000)
    );
  }

  async function copy(button, target) {
    if (!button || !target) return;
    const text = target.matches("input, textarea") ? target.value : target.innerText.trim();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      report(button, true);
    } catch {
      try {
        if (!legacyCopy(text)) throw new Error("Copy failed");
        report(button, true);
      } catch {
        report(button, false);
      }
    }
  }

  document.addEventListener(
    "command",
    (event) => {
      if (event.command && event.command.startsWith("--copy")) {
        copy(event.source, event.target);
      }
    },
    true
  );

  if (!("CommandEvent" in window)) {
    document.addEventListener("click", (event) => {
      if (event.defaultPrevented) return;
      const button = event.target.closest('button[command^="--copy"]');
      if (!button) return;
      const target = document.getElementById(button.getAttribute("commandfor"));
      if (target) copy(button, target);
    });
  }
}

/* Modern Web Guidance: Dialog light-dismiss fallback for Safari */
function setupDialog() {
  const dialog = document.getElementById("pkg-dialog");
  const closeBtn = document.getElementById("dlg-close-btn");
  closeBtn.addEventListener("click", () => dialog.close());

  if (!("closedBy" in HTMLDialogElement.prototype)) {
    dialog.addEventListener("click", (event) => {
      if (event.target !== dialog) return;
      const rect = dialog.getBoundingClientRect();
      const inside =
        rect.top <= event.clientY &&
        event.clientY <= rect.top + rect.height &&
        rect.left <= event.clientX &&
        event.clientX <= rect.left + rect.width;
      if (!inside) dialog.close();
    });
  }
}

function renderModules() {
  const grid = document.getElementById("module-grid");
  grid.replaceChildren();
  const packages = state.indexData?.packages || [];

  for (const mod of MODULES) {
    const count =
      mod.id === "all"
        ? packages.length
        : packages.filter((p) => p.resource_type === mod.id).length;

    const btn = el("button", "module-tab");
    btn.type = "button";
    btn.role = "tab";
    btn.setAttribute("aria-selected", state.activeModule === mod.id ? "true" : "false");

    const top = el("div", "module-tab-top");
    top.append(el("span", "module-icon", mod.icon), el("span", "module-count", count));

    btn.append(top, el("span", "module-title", mod.title), el("span", "module-format", mod.format));
    btn.addEventListener("click", () => {
      state.activeModule = mod.id;
      window.history.replaceState(null, "", mod.id === "all" ? "#all" : `#module=${mod.id}`);
      renderModules();
      renderCatalog();
    });

    grid.append(btn);
  }
}

function matchesSearchAndPlatform(pkg) {
  const release = getLatestRelease(pkg);
  if (state.platform !== "all") {
    const platforms = release?.compatibility?.platforms || [];
    if (platforms.length > 0 && !platforms.includes(state.platform)) {
      return false;
    }
  }
  const q = state.search.trim().toLowerCase();
  if (!q) return true;
  const hay = [
    pkg.id,
    pkg.name,
    pkg.summary,
    pkg.author,
    ...(pkg.tags || []),
    pkg.resource_type,
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  return hay.includes(q);
}

function createPackageCard(pkg) {
  const rel = getLatestRelease(pkg);
  const mod = moduleMeta(pkg.resource_type);
  const card = el("article", "card");

  const header = el("div", "card-header");
  const badges = el("div", "card-badges");
  badges.append(el("span", "badge", `${mod.icon} ${mod.title}`));
  if (rel?.signature) {
    badges.append(el("span", "badge badge-signed", "✓ 官方 Ed25519 签名"));
  }

  const titleRow = el("div", "card-title-row");
  titleRow.append(el("h3", null, pkg.name), el("span", "pkg-version", `v${pkg.latest_version}`));

  const idCode = el("code", "pkg-id", pkg.id);
  header.append(badges, titleRow, idCode);

  const body = el("div", "card-body");
  body.append(el("p", null, pkg.summary || "暂无简介"));

  const metaChips = el("div", "meta-chips");
  if (rel) {
    metaChips.append(el("span", "chip", formatBytes(rel.size_bytes)));
    const platforms = rel.compatibility?.platforms || [];
    if (platforms.length > 0) {
      metaChips.append(el("span", "chip", platforms.join(" / ")));
    }
  }
  if (pkg.license) {
    metaChips.append(el("span", "chip", pkg.license));
  }
  body.append(metaChips);

  if (Array.isArray(pkg.tags) && pkg.tags.length > 0) {
    const tagList = el("div", "tag-list");
    for (const tag of pkg.tags) {
      tagList.append(el("span", "chip", `#${tag}`));
    }
    body.append(tagList);
  }

  const footer = el("footer", "card-footer");
  const detailBtn = el("button", "btn btn-ghost", "查看详情与校验");
  detailBtn.type = "button";
  detailBtn.addEventListener("click", () => openPackageDialog(pkg));

  footer.append(detailBtn);
  if (rel?.download_url) {
    const resolvedUrl = resolveV1Url(rel.download_url);
    const dl = el("a", "btn btn-primary", "下载归档包");
    dl.href = resolvedUrl;
    if (resolvedUrl.startsWith("https://")) {
      dl.target = "_blank";
      dl.rel = "noopener noreferrer";
    } else {
      dl.setAttribute("download", "");
    }
    footer.append(dl);
  }

  card.append(header, body, footer);
  return card;
}

function createEmptyModuleGuideCard(mod) {
  const card = el("article", "card card-guide");

  const header = el("div", "card-header");
  const badges = el("div", "card-badges");
  badges.append(
    el("span", "badge", `${mod.icon} ${mod.title}`),
    el("span", "badge badge-spec", "模块规范已就绪 · 待上架资源")
  );
  const titleRow = el("div", "card-title-row");
  titleRow.append(el("h3", null, `${mod.title} (${mod.id})`));
  const fmt = el("code", "pkg-id", mod.format);
  header.append(badges, titleRow, fmt);

  const body = el("div", "card-body");
  body.append(
    el("p", null, mod.specDesc),
    el(
      "p",
      null,
      `当前官方仓库尚未发布 ${mod.id} 资源包。客户端已内置该类型的校验与热加载适配器，将资源打包签名写入 v1/packages/${mod.id}/ 并更新 index.v1.json 即可上线。`
    )
  );

  const footer = el("footer", "card-footer");
  const specLink = el("a", "btn btn-ghost", "在 GitHub 仓添加资源");
  specLink.href = "https://github.com/powerAn2020/omni-ime-repo";
  specLink.target = "_blank";
  specLink.rel = "noopener noreferrer";
  footer.append(specLink);

  card.append(header, body, footer);
  return card;
}

function renderCatalog() {
  const grid = document.getElementById("package-grid");
  const countLabel = document.getElementById("catalog-count");
  grid.replaceChildren();

  const allPackages = state.indexData?.packages || [];
  const visible = allPackages.filter(
    (p) =>
      (state.activeModule === "all" || p.resource_type === state.activeModule) &&
      matchesSearchAndPlatform(p)
  );

  countLabel.textContent = `显示 ${visible.length} 个资源包`;

  if (visible.length > 0) {
    for (const pkg of visible) {
      grid.append(createPackageCard(pkg));
    }
  } else if (state.activeModule !== "all" && !state.search.trim()) {
    grid.append(createEmptyModuleGuideCard(moduleMeta(state.activeModule)));
  } else {
    grid.append(el("article", "card card-guide", "没有找到匹配的资源包，请尝试调整搜索词或平台筛选。"));
  }

  // In "all" view with no active filter, also show the remaining module overview cards cleanly.
  if (state.activeModule === "all" && !state.search.trim() && state.platform === "all") {
    const emptyModules = MODULES.filter(
      (m) => m.id !== "all" && !allPackages.some((p) => p.resource_type === m.id)
    );
    for (const mod of emptyModules) {
      grid.append(createEmptyModuleGuideCard(mod));
    }
  }
}

async function openPackageDialog(pkg) {
  const dialog = document.getElementById("pkg-dialog");
  const rel = getLatestRelease(pkg);
  const mod = moduleMeta(pkg.resource_type);

  document.getElementById("dlg-module-badge").textContent = `${mod.icon} ${mod.title}`;
  document.getElementById("dlg-pkg-id").textContent = `${pkg.id} · v${pkg.latest_version}`;
  document.getElementById("pkg-dialog-title").textContent = pkg.name;
  document.getElementById("dlg-summary").textContent = pkg.summary || "";
  document.getElementById("dlg-usage-guide").textContent = "正在加载 manifest.json 详细信息…";
  document.getElementById("dlg-archive-sha").textContent = rel?.sha256 || "—";
  document.getElementById("dlg-archive-sig").textContent = rel?.signature || "—";

  const dlLink = document.getElementById("dlg-download-link");
  const resolvedDl = rel?.download_url ? resolveV1Url(rel.download_url) : "#";
  dlLink.href = resolvedDl;
  if (resolvedDl.startsWith("https://")) {
    dlLink.target = "_blank";
    dlLink.rel = "noopener noreferrer";
    dlLink.removeAttribute("download");
  } else {
    dlLink.removeAttribute("target");
    dlLink.removeAttribute("rel");
    dlLink.setAttribute("download", "");
  }

  const manifestLink = document.getElementById("dlg-manifest-link");
  manifestLink.href = rel?.manifest_url ? resolveV1Url(rel.manifest_url) : "#";

  const compatDl = document.getElementById("dlg-compat-dl");
  compatDl.replaceChildren();
  const compatEntries = [
    ["作者", pkg.author || "—"],
    ["许可证", pkg.license || "—"],
    ["最低应用版本", rel?.compatibility?.min_app_version || "—"],
    ["插件 WIT ABI", rel?.compatibility?.plugin_abi_version || "—"],
    ["支持平台", (rel?.compatibility?.platforms || []).join(", ") || "全部"],
    ["支持架构", (rel?.compatibility?.arch || []).join(", ") || "全部"],
    ["归档大小", formatBytes(rel?.size_bytes || 0)],
    ["发布时间", formatDate(rel?.published_at)],
  ];
  if (rel?.compatibility?.min_ram_mb > 0) {
    compatEntries.push(["建议最低内存", `${rel.compatibility.min_ram_mb} MB`]);
  }
  if (pkg.resource_type === "asr_model" && rel?.meta_preview) {
    if (Array.isArray(rel.meta_preview.languages) && rel.meta_preview.languages.length > 0) {
      compatEntries.push(["识别语种", rel.meta_preview.languages.join(", ")]);
    }
    if (rel.meta_preview.decoding_mode) {
      compatEntries.push(["解码模式", rel.meta_preview.decoding_mode]);
    }
  }
  for (const [k, v] of compatEntries) {
    const wrap = el("div");
    wrap.append(el("dt", null, k), el("dd", null, v));
    compatDl.append(wrap);
  }

  const tbody = document.getElementById("dlg-files-tbody");
  tbody.replaceChildren();
  const loadingRow = el("tr");
  const loadingCell = el("td", null, "加载中…");
  loadingCell.colSpan = 3;
  loadingRow.append(loadingCell);
  tbody.append(loadingRow);

  dialog.showModal();

  if (!rel?.manifest_url) {
    document.getElementById("dlg-usage-guide").textContent = pkg.summary || "无附加使用说明";
    tbody.replaceChildren();
    return;
  }

  try {
    let manifest = state.manifestCache.get(rel.manifest_url);
    if (!manifest) {
      const resp = await fetch(resolveV1Url(rel.manifest_url));
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      manifest = await resp.json();
      state.manifestCache.set(rel.manifest_url, manifest);
    }

    document.getElementById("dlg-usage-guide").textContent =
      manifest.usage_guide || pkg.summary || "无附加使用说明";

    tbody.replaceChildren();
    for (const f of manifest.files || []) {
      const tr = el("tr");
      const tdPath = el("td");
      tdPath.append(el("code", null, f.path));
      const tdSize = el("td", null, formatBytes(f.size_bytes));
      const tdSha = el("td");
      tdSha.append(el("code", null, f.sha256));
      tr.append(tdPath, tdSize, tdSha);
      tbody.append(tr);
    }
  } catch (err) {
    document.getElementById("dlg-usage-guide").textContent = `加载 manifest.json 失败：${err.message}`;
    tbody.replaceChildren();
  }
}

async function loadRepositoryData() {
  const errBox = document.getElementById("load-error");
  const errText = document.getElementById("load-error-text");
  errBox.hidden = true;

  try {
    const [repoResp, indexResp] = await Promise.all([
      fetch("./v1/repo.json"),
      fetch("./v1/index.v1.json"),
    ]);
    if (!repoResp.ok || !indexResp.ok) {
      throw new Error(`HTTP ${repoResp.status} / ${indexResp.status}`);
    }
    state.repoMeta = await repoResp.json();
    state.indexData = await indexResp.json();

    document.getElementById("stat-repo-status").textContent = `✓ ${state.repoMeta.name || "官方源"} 在线`;
    document.getElementById("stat-total-pkgs").textContent = `已上架资源包：${(state.indexData.packages || []).length}`;
    document.getElementById("stat-updated").textContent = `索引更新：${formatDate(state.indexData.generated_at || state.repoMeta.updated_at)}`;

    const keyId = state.repoMeta.signing_keys?.[0]?.key_id || "omniime-official-2026";
    document.getElementById("stat-key-id").textContent = `签名密钥：${keyId}`;

    renderModules();
    renderCatalog();
  } catch (err) {
    errText.textContent = `无法加载在线仓库数据 (${err.message})。`;
    errBox.hidden = false;
    document.getElementById("stat-repo-status").textContent = "⚠ 索引加载失败";
  }
}

function readHashModule() {
  const h = window.location.hash;
  if (h.startsWith("#module=")) {
    const id = h.slice("#module=".length);
    if (MODULES.some((m) => m.id === id)) {
      state.activeModule = id;
    }
  }
}

document.addEventListener("DOMContentLoaded", () => {
  setupThemeToggle();
  setupCopyButtons();
  setupDialog();
  readHashModule();

  document.getElementById("search-input").addEventListener("input", (e) => {
    state.search = e.target.value;
    renderCatalog();
  });
  document.getElementById("platform-filter").addEventListener("change", (e) => {
    state.platform = e.target.value;
    renderCatalog();
  });
  document.getElementById("retry-load-btn").addEventListener("click", loadRepositoryData);

  loadRepositoryData();
});
