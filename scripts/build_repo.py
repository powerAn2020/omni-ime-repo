#!/usr/bin/env python3
"""Build, sign (Ed25519), and publish OmniIME official online resource repository v1."""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import fnmatch
import hashlib
import io
import json
import math
import os
import re
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile
from urllib.parse import urlsplit
from pathlib import Path
from typing import Any

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

REPO_ID = "official"
REPO_NAME = "OmniIME 官方资源仓库"
REPO_DESC = "OmniIME 官方插件、词库、主题、表情、键盘、文本与语音模型及独立加速运行时静态仓库"
GITHUB_REPO = "powerAn2020/omni-ime-repo"
HOMEPAGE = f"https://github.com/{GITHUB_REPO}"
MIRROR_URL = f"https://raw.githubusercontent.com/{GITHUB_REPO}/main/v1"
KEY_ID = "omniime-official-2026"
KEY_VALID_FROM = "2026-12-05T00:00:00Z"
DEFAULT_RELEASE_TAG = "asr-models-v1"

ODICT_MAGIC = b"OMNIODIC"
ODICT_VERSION = 1
FORBIDDEN_SKIN_EXTENSIONS = {
    "wasm",
    "lua",
    "so",
    "dll",
    "dylib",
    "exe",
    "bat",
    "cmd",
    "sh",
    "ps1",
}
HEX_COLOR_RE = re.compile(r"^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$")
VERSION_RE = re.compile(
    r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$"
)
PKG_ID_RE = re.compile(r"^[a-z0-9._-]{3,96}$")


def load_signing_key(key_file: Path | None) -> Ed25519PrivateKey:
    env_b64 = os.environ.get("OMNIIME_REPO_SIGNING_KEY_B64", "").strip()
    if env_b64:
        raw = base64.b64decode(env_b64)
        key = serialization.load_der_private_key(raw, password=None)
    elif key_file is not None and key_file.exists():
        raw = base64.b64decode(key_file.read_text(encoding="utf-8").strip())
        key = serialization.load_der_private_key(raw, password=None)
    else:
        raise RuntimeError(
            "Missing signing key: set OMNIIME_REPO_SIGNING_KEY_B64 or pass --key-file"
        )
    if not isinstance(key, Ed25519PrivateKey):
        raise TypeError("Signing key must be an Ed25519 PKCS#8 private key")
    return key


def sign_repo_bytes(priv: Ed25519PrivateKey, payload: bytes) -> str:
    sig_b64 = base64.b64encode(priv.sign(payload)).decode("ascii")
    return f"ed25519:{KEY_ID}:{sig_b64}"


def sign_plugin_wasm(priv: Ed25519PrivateKey, wasm_bytes: bytes) -> str:
    sig_b64 = base64.b64encode(priv.sign(wasm_bytes)).decode("ascii")
    return f"ed25519:{sig_b64}"


def validate_package_id(pkg_id: str) -> None:
    if (
        pkg_id != pkg_id.strip()
        or pkg_id.startswith(".")
        or pkg_id.endswith(".")
        or ".." in pkg_id
        or not PKG_ID_RE.match(pkg_id)
    ):
        raise ValueError(f"Invalid package id: {pkg_id!r}")


def validate_version_str(version: str) -> None:
    if (
        not version
        or version != version.strip()
        or len(version) > 64
        or ".." in version
        or "/" in version
        or "\\" in version
        or not VERSION_RE.match(version)
    ):
        raise ValueError(f"Invalid version string: {version!r}")


def validate_safe_rel_path(raw: str, field_name: str = "path") -> str:
    trimmed = raw.strip()
    if not trimmed:
        raise ValueError(f"{field_name} must not be empty")
    lower = trimmed.lower()
    if "://" in lower or lower.startswith(("http:", "https:", "file:", "data:")):
        raise ValueError(f"{field_name} forbids URI references: {raw!r}")
    if (
        trimmed.startswith(("/", "\\"))
        or "\\" in trimmed
        or "\x00" in trimmed
        or (len(trimmed) >= 2 and trimmed[0].isalpha() and trimmed[1] == ":")
    ):
        raise ValueError(f"{field_name} must be a relative POSIX path: {raw!r}")
    parts = [p for p in trimmed.split("/") if p and p != "."]
    if not parts or any(p == ".." for p in parts):
        raise ValueError(f"{field_name} contains unsafe traversal: {raw!r}")
    return "/".join(parts)


def normalize_compatibility(raw: dict[str, Any] | None, *, default_abi: str | None = None) -> dict[str, Any]:
    compat = raw or {}
    return {
        "min_app_version": str(compat.get("min_app_version", "0.1.0")),
        "max_app_version": compat.get("max_app_version"),
        "plugin_abi_version": compat.get("plugin_abi_version", default_abi),
        "platforms": list(compat.get("platforms") or ["linux", "windows", "android"]),
        "arch": list(compat.get("arch") or ["x86_64", "aarch64"]),
        "min_ram_mb": int(compat.get("min_ram_mb") or 0),
    }


def rewrite_plugin_toml(raw_toml: str, wasm_sig: str) -> str:
    """Rewrite entry = "main.wasm" and set signature under [package]."""
    out_lines: list[str] = []
    in_package = False
    wrote_sig = False
    entry_re = re.compile(r'^(\s*entry\s*=\s*)"[^"]*"(.*)$')
    sig_re = re.compile(r'^(\s*signature\s*=\s*).*$')

    for line in raw_toml.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            if in_package and not wrote_sig:
                out_lines.append(f'signature = "{wasm_sig}"')
                wrote_sig = True
            in_package = stripped == "[package]"
            out_lines.append(line)
            continue

        if in_package:
            m_entry = entry_re.match(line)
            if m_entry:
                out_lines.append(f'{m_entry.group(1)}"main.wasm"{m_entry.group(2)}')
                continue
            m_sig = sig_re.match(line)
            if m_sig:
                out_lines.append(f'signature = "{wasm_sig}"')
                wrote_sig = True
                continue
        out_lines.append(line)

    if in_package and not wrote_sig:
        out_lines.append(f'signature = "{wasm_sig}"')

    return "\n".join(out_lines) + "\n"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    total = 0
    with path.open("rb") as fh:
        while chunk := fh.read(1024 * 1024):
            h.update(chunk)
            total += len(chunk)
    return h.hexdigest(), total


def write_deterministic_zip(out_path: Path, entries: list[tuple[str, bytes | Path]]) -> None:
    """Create a deterministic zip archive streaming large Path payloads cleanly."""
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for arcname, source in sorted(entries, key=lambda item: item[0]):
            info = zipfile.ZipInfo(arcname, date_time=(2026, 12, 5, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            if isinstance(source, bytes):
                zf.writestr(info, source)
            else:
                with zf.open(info, "w") as dst, source.open("rb") as src:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)


def make_deterministic_zip_bytes(entries: list[tuple[str, bytes | Path]]) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for arcname, source in sorted(entries, key=lambda item: item[0]):
            info = zipfile.ZipInfo(arcname, date_time=(2026, 12, 5, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            if isinstance(source, bytes):
                zf.writestr(info, source)
            else:
                with zf.open(info, "w") as dst, source.open("rb") as src:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)
    return buf.getvalue()


def build_manifest_bytes(
    *,
    pkg_id: str,
    resource_type: str,
    name: str,
    version: str,
    author: str,
    license_id: str,
    summary: str,
    usage_guide: str,
    homepage: str | None,
    compatibility: dict[str, Any],
    payload_entries: list[tuple[str, bytes | Path]],
    meta: dict[str, Any],
) -> tuple[bytes, list[dict[str, Any]], int]:
    files_meta: list[dict[str, Any]] = []
    payload_size_sum = 0
    for arcname, source in sorted(payload_entries, key=lambda item: item[0]):
        if isinstance(source, bytes):
            digest = sha256_bytes(source)
            size_bytes = len(source)
        else:
            digest, size_bytes = sha256_file(source)
        files_meta.append({"path": arcname, "sha256": digest, "size_bytes": size_bytes})
        payload_size_sum += size_bytes

    manifest_obj: dict[str, Any] = {
        "schema_version": 1,
        "id": pkg_id,
        "resource_type": resource_type,
        "name": name,
        "version": version,
        "author": author,
        "license": license_id,
        "summary": summary,
        "usage_guide": usage_guide,
        "homepage": homepage,
        "unpacked_size_bytes": 0,
        "compatibility": compatibility,
        "files": files_meta,
        "meta": meta,
    }
    for _ in range(3):
        tentative = (json.dumps(manifest_obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        manifest_obj["unpacked_size_bytes"] = len(tentative) + payload_size_sum
    manifest_bytes = (json.dumps(manifest_obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    return manifest_bytes, files_meta, int(manifest_obj["unpacked_size_bytes"])


def emit_standard_zip_package(
    *,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    pkg_id: str,
    resource_type: str,
    name: str,
    version: str,
    author: str,
    license_id: str,
    summary: str,
    usage_guide: str,
    homepage: str | None,
    tags: list[str],
    changelog: str,
    published_at: str,
    compatibility: dict[str, Any],
    meta: dict[str, Any],
    archive_filename: str,
    payload_entries: list[tuple[str, bytes | Path]],
    kept_dirs: set[Path],
    icon_url: str | None = None,
    extra_v1_files: list[tuple[str, bytes]] | None = None,
) -> dict[str, Any]:
    validate_package_id(pkg_id)
    validate_version_str(version)

    manifest_bytes, _, _ = build_manifest_bytes(
        pkg_id=pkg_id,
        resource_type=resource_type,
        name=name,
        version=version,
        author=author,
        license_id=license_id,
        summary=summary,
        usage_guide=usage_guide,
        homepage=homepage,
        compatibility=compatibility,
        payload_entries=payload_entries,
        meta=meta,
    )

    archive_bytes = make_deterministic_zip_bytes(
        [("manifest.json", manifest_bytes), *payload_entries]
    )
    archive_sha256 = sha256_bytes(archive_bytes)
    archive_sig = sign_repo_bytes(priv, archive_bytes)

    rel_pkg_dir = f"packages/{resource_type}/{pkg_id}/{version}"
    rel_manifest = f"{rel_pkg_dir}/manifest.json"
    rel_archive = f"{rel_pkg_dir}/{archive_filename}"

    out_pkg_dir = v1_dir / rel_pkg_dir
    out_pkg_dir.mkdir(parents=True, exist_ok=True)
    kept_dirs.add(out_pkg_dir.resolve())

    (out_pkg_dir / "manifest.json").write_bytes(manifest_bytes)
    (out_pkg_dir / archive_filename).write_bytes(archive_bytes)
    (out_pkg_dir / f"{archive_filename}.sig").write_text(archive_sig + "\n", encoding="utf-8")
    for fname, fdata in extra_v1_files or []:
        (out_pkg_dir / fname).write_bytes(fdata)

    return {
        "id": pkg_id,
        "resource_type": resource_type,
        "name": name,
        "summary": summary,
        "author": author,
        "license": license_id,
        "homepage": homepage,
        "icon_url": icon_url,
        "tags": tags,
        "latest_version": version,
        "releases": [
            {
                "version": version,
                "published_at": published_at,
                "changelog": changelog,
                "manifest_url": rel_manifest,
                "download_url": rel_archive,
                "archive_format": "zip",
                "size_bytes": len(archive_bytes),
                "sha256": archive_sha256,
                "signature": archive_sig,
                "compatibility": compatibility,
                "meta_preview": meta,
            }
        ],
    }


def ensure_wasm_built(plugin_dir: Path, entry_rel: str, prebuilt_root: Path | None) -> Path:
    if prebuilt_root is not None:
        candidate = prebuilt_root / plugin_dir.name / entry_rel
        if candidate.is_file():
            return candidate

    local_wasm = plugin_dir / entry_rel
    if prebuilt_root is None:
        subprocess.run(
            ["cargo", "build", "--target", "wasm32-wasip2", "--release", "--locked"],
            cwd=plugin_dir,
            check=True,
        )
    if not local_wasm.is_file():
        raise FileNotFoundError(f"Built wasm binary not found at {local_wasm}")
    return local_wasm


def derive_plugin_tags(pkg_id: str, hooks: dict[str, Any]) -> list[str]:
    tags = ["official", "wasm"]
    if "candidate_provider" in hooks:
        tags.append("command-palette")
    if "clipboard_transform" in hooks or "clipboard_action" in hooks:
        tags.append("clipboard")
    if hooks.get("candidate_provider", {}).get("async_mode"):
        tags.append("async")
    short = pkg_id.rsplit(".", 1)[-1]
    if short not in tags:
        tags.append(short)
    return tags


def build_plugins(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    prebuilt_root: Path | None,
    now_iso: str,
    kept_dirs: set[Path],
    reuse_published: bool = False,
) -> list[dict[str, Any]]:
    sources_dir = repo_root / "sources" / "plugins"
    if not sources_dir.is_dir():
        return []

    packages: list[dict[str, Any]] = []
    for plugin_dir in sorted(p for p in sources_dir.iterdir() if p.is_dir()):
        toml_path = plugin_dir / "plugin.toml"
        if not toml_path.is_file():
            continue
        raw_toml = toml_path.read_text(encoding="utf-8")
        parsed = tomllib.loads(raw_toml)
        pkg = parsed["package"]
        hooks = parsed.get("hooks", {})

        pkg_id = str(pkg["id"])
        name = str(pkg["name"])
        version = str(pkg["version"])
        api_version = str(pkg.get("api_version", "1.2"))
        runtime = str(pkg.get("runtime", "wasm"))
        entry_rel = str(pkg["entry"])
        author = str(pkg.get("author", "OmniIME Team"))
        license_id = str(pkg.get("license", "Apache-2.0 OR MIT"))
        summary = str(pkg.get("summary", ""))
        usage_guide = str(pkg.get("usage_guide", ""))
        default_enabled = bool(pkg.get("enabled", True))
        changelog = str(pkg.get("changelog", "Official plugin release on OmniIME repository."))

        if reuse_published:
            reused = reuse_published_plugin(v1_dir, priv, pkg_id, version, raw_toml)
            if reused is not None:
                for release in reused["releases"]:
                    kept_dirs.add((v1_dir / "packages/plugin" / pkg_id / release["version"]).resolve())
                packages.append(reused)
                continue

        wasm_path = ensure_wasm_built(plugin_dir, entry_rel, prebuilt_root)
        wasm_bytes = wasm_path.read_bytes()
        wasm_sig = sign_plugin_wasm(priv, wasm_bytes)
        bundle_toml_bytes = rewrite_plugin_toml(raw_toml, wasm_sig).encode("utf-8")

        payload_entries: list[tuple[str, bytes | Path]] = [
            ("plugin.toml", bundle_toml_bytes),
            ("main.wasm", wasm_bytes),
        ]
        extra_v1_files: list[tuple[str, bytes]] = []
        icon_url: str | None = None
        icon_path = plugin_dir / "icon.svg"
        if icon_path.is_file():
            icon_bytes = icon_path.read_bytes()
            payload_entries.append(("icon.svg", icon_bytes))
            extra_v1_files.append(("icon.svg", icon_bytes))
            icon_url = f"packages/plugin/{pkg_id}/{version}/icon.svg"

        compatibility = normalize_compatibility(None, default_abi=api_version)
        meta = {
            "runtime": runtime,
            "api_version": api_version,
            "default_enabled": default_enabled,
        }

        packages.append(
            emit_standard_zip_package(
                v1_dir=v1_dir,
                priv=priv,
                pkg_id=pkg_id,
                resource_type="plugin",
                name=name,
                version=version,
                author=author,
                license_id=license_id,
                summary=summary,
                usage_guide=usage_guide,
                homepage=HOMEPAGE,
                tags=derive_plugin_tags(pkg_id, hooks),
                changelog=changelog,
                published_at=now_iso,
                compatibility=compatibility,
                meta=meta,
                archive_filename=f"{pkg_id}-{version}.omniplugin",
                payload_entries=payload_entries,
                kept_dirs=kept_dirs,
                icon_url=icon_url,
                extra_v1_files=extra_v1_files,
            )
        )
    return packages


def reuse_published_plugin(v1_dir: Path, priv: Ed25519PrivateKey, pkg_id: str, version: str,
                           raw_toml: str) -> dict[str, Any] | None:
    """Preserve signed plugin bytes when publishing unrelated resource updates.

    Compiler changes must not silently replace an existing plugin version. Plugin
    source updates must bump the package version when this CI mode is enabled.
    """
    path = v1_dir / "index.v1.json"
    if not path.is_file():
        return None
    payload = path.read_bytes()
    verify_repo_signature(priv.public_key(), payload, path.with_suffix(path.suffix + ".sig").read_text().strip())
    for package in json.loads(payload)["packages"]:
        if package["resource_type"] != "plugin" or package["id"] != pkg_id:
            continue
        if package["latest_version"] != version:
            return None
        for release in package["releases"]:
            validate_version_str(release["version"])
            folder = v1_dir / "packages/plugin" / pkg_id / release["version"]
            archive = folder / f"{pkg_id}-{release['version']}.omniplugin"
            if sha256_file(archive) != (release["sha256"], release["size_bytes"]):
                raise ValueError(f"Published plugin integrity mismatch: {pkg_id}")
            verify_repo_signature(priv.public_key(), archive.read_bytes(), release["signature"])
            with zipfile.ZipFile(archive) as zf:
                if zf.read("manifest.json") != (folder / "manifest.json").read_bytes():
                    raise ValueError(f"Published plugin manifest mismatch: {pkg_id}")
                if release["version"] == version:
                    bundled = zf.read("plugin.toml")
                    sig = tomllib.loads(bundled.decode())["package"]["signature"]
                    if rewrite_plugin_toml(raw_toml, sig).encode() != bundled:
                        raise ValueError(f"Bump plugin version after source metadata changes: {pkg_id}")
        print(f"Reusing published plugin {pkg_id}@{version}")
        return package
    return None


def validate_odict_header(path: Path) -> None:
    with path.open("rb") as fh:
        header = fh.read(12)
    if len(header) < 12 or header[:8] != ODICT_MAGIC:
        raise ValueError(f"Invalid OMNIODIC magic header in {path}")
    version = struct.unpack("<I", header[8:12])[0]
    if version != ODICT_VERSION:
        raise ValueError(f"Unsupported .odict version {version} in {path} (expected {ODICT_VERSION})")


def read_package_json(pkg_dir: Path) -> dict[str, Any]:
    pkg_json = pkg_dir / "package.json"
    if not pkg_json.is_file():
        raise FileNotFoundError(f"Missing package.json in {pkg_dir}")
    data = json.loads(pkg_json.read_text(encoding="utf-8"))
    validate_package_id(str(data["id"]))
    validate_version_str(str(data["version"]))
    if not str(data.get("name", "")).strip():
        raise ValueError(f"Empty name in {pkg_json}")
    return data


def build_lexicons(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    now_iso: str,
    kept_dirs: set[Path],
) -> list[dict[str, Any]]:
    sources_dir = repo_root / "sources" / "lexicons"
    if not sources_dir.is_dir():
        return []

    packages: list[dict[str, Any]] = []
    for pkg_dir in sorted(p for p in sources_dir.iterdir() if p.is_dir()):
        if not (pkg_dir / "package.json").is_file():
            continue
        pkg = read_package_json(pkg_dir)
        meta = dict(pkg.get("meta") or {})
        subtype = str(meta.get("subtype", "odict_l1"))
        pack_id = meta.get("pack_id")
        entry_file = meta.get("entry_file") or (f"{pack_id}.odict" if pack_id else None)
        if not entry_file:
            raise ValueError(f"Lexicon {pkg_dir} must define meta.entry_file or meta.pack_id")

        rel_entry = validate_safe_rel_path(str(entry_file), "meta.entry_file")
        entry_path = pkg_dir / rel_entry
        if not entry_path.is_file():
            raise FileNotFoundError(f"Lexicon entry file missing: {entry_path}")
        if subtype.startswith("odict") or rel_entry.lower().endswith(".odict"):
            validate_odict_header(entry_path)

        payload_entries: list[tuple[str, bytes | Path]] = [(rel_entry, entry_path)]
        for extra in pkg.get("extra_files") or []:
            rel_extra = validate_safe_rel_path(str(extra), "extra_files")
            extra_path = pkg_dir / rel_extra
            if not extra_path.is_file():
                raise FileNotFoundError(f"Lexicon extra file missing: {extra_path}")
            if rel_extra != rel_entry:
                payload_entries.append((rel_extra, extra_path))

        pkg_id = str(pkg["id"])
        version = str(pkg["version"])
        packages.append(
            emit_standard_zip_package(
                v1_dir=v1_dir,
                priv=priv,
                pkg_id=pkg_id,
                resource_type="lexicon",
                name=str(pkg["name"]),
                version=version,
                author=str(pkg.get("author", "OmniIME Team")),
                license_id=str(pkg.get("license", "Apache-2.0 OR MIT")),
                summary=str(pkg.get("summary", "")),
                usage_guide=str(pkg.get("usage_guide", "")),
                homepage=pkg.get("homepage", HOMEPAGE),
                tags=list(pkg.get("tags") or ["official", "lexicon"]),
                changelog=str(pkg.get("changelog", "Official lexicon package release.")),
                published_at=now_iso,
                compatibility=normalize_compatibility(pkg.get("compatibility")),
                meta=meta,
                archive_filename=f"{pkg_id}-{version}.zip",
                payload_entries=payload_entries,
                kept_dirs=kept_dirs,
            )
        )
    return packages


def validate_skin_package(pkg_dir: Path, theme: dict[str, Any]) -> list[tuple[str, bytes | Path]]:
    for path in pkg_dir.rglob("*"):
        if path.is_file():
            ext = path.suffix.lstrip(".").lower()
            if ext in FORBIDDEN_SKIN_EXTENSIONS:
                raise ValueError(f"Forbidden executable file in skin package: {path}")

    modes = theme.get("modes") or {}
    colors = theme.get("colors") or {}
    has_mode_colors = any(isinstance(m, dict) and len(m) > 0 for m in modes.values())
    if not has_mode_colors and not colors:
        raise ValueError(f"Skin theme.json in {pkg_dir} must define colors in `modes` or `colors`")

    for mode_name, tokens in modes.items():
        if not isinstance(tokens, dict):
            raise ValueError(f"theme.json modes.{mode_name} in {pkg_dir} must be an object")
        for token, hex_val in tokens.items():
            if not isinstance(hex_val, str) or not HEX_COLOR_RE.match(hex_val):
                raise ValueError(
                    f"Invalid hex color {hex_val!r} at modes.{mode_name}.{token} in {pkg_dir}"
                )

    for token, hex_val in colors.items():
        if not isinstance(hex_val, str) or not HEX_COLOR_RE.match(hex_val):
            raise ValueError(f"Invalid hex color {hex_val!r} at colors.{token} in {pkg_dir}")

    payload: list[tuple[str, bytes | Path]] = [("theme.json", pkg_dir / "theme.json")]
    bg_img = (theme.get("assets") or {}).get("background_image")
    if bg_img:
        rel_bg = validate_safe_rel_path(str(bg_img), "assets.background_image")
        bg_path = pkg_dir / rel_bg
        if not bg_path.is_file():
            raise FileNotFoundError(f"Missing skin background_image: {bg_path}")
        payload.append((rel_bg, bg_path))
    return payload


def build_skins(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    now_iso: str,
    kept_dirs: set[Path],
) -> list[dict[str, Any]]:
    sources_dir = repo_root / "sources" / "skins"
    if not sources_dir.is_dir():
        return []

    packages: list[dict[str, Any]] = []
    for pkg_dir in sorted(p for p in sources_dir.iterdir() if p.is_dir()):
        if not (pkg_dir / "package.json").is_file():
            continue
        pkg = read_package_json(pkg_dir)
        theme_path = pkg_dir / "theme.json"
        if not theme_path.is_file():
            raise FileNotFoundError(f"Missing theme.json in {pkg_dir}")
        theme = json.loads(theme_path.read_text(encoding="utf-8"))
        payload_entries = validate_skin_package(pkg_dir, theme)

        pkg_id = str(pkg["id"])
        version = str(pkg["version"])
        meta = dict(pkg.get("meta") or {})
        meta.setdefault("skin_id", theme.get("skin_id", pkg_id))

        packages.append(
            emit_standard_zip_package(
                v1_dir=v1_dir,
                priv=priv,
                pkg_id=pkg_id,
                resource_type="skin",
                name=str(pkg["name"]),
                version=version,
                author=str(pkg.get("author", "OmniIME Team")),
                license_id=str(pkg.get("license", "Apache-2.0 OR MIT")),
                summary=str(pkg.get("summary", "")),
                usage_guide=str(pkg.get("usage_guide", "")),
                homepage=pkg.get("homepage", HOMEPAGE),
                tags=list(pkg.get("tags") or ["official", "skin"]),
                changelog=str(pkg.get("changelog", "Official skin theme package release.")),
                published_at=now_iso,
                compatibility=normalize_compatibility(pkg.get("compatibility")),
                meta=meta,
                archive_filename=f"{pkg_id}-{version}.omniskin",
                payload_entries=payload_entries,
                kept_dirs=kept_dirs,
            )
        )
    return packages


def validate_emoji_package(
    pkg_dir: Path, json_name: str, pack: dict[str, Any]
) -> list[tuple[str, bytes | Path]]:
    entries = pack.get("entries")
    if not isinstance(entries, list) or len(entries) == 0:
        raise ValueError(f"Emoji pack {pkg_dir / json_name} must contain non-empty `entries`")

    payload_map: dict[str, Path] = {json_name: pkg_dir / json_name}
    for idx, entry in enumerate(entries):
        symbol = str(entry.get("symbol") or "").strip()
        sticker = entry.get("sticker_asset")
        if not symbol and not sticker:
            raise ValueError(f"Emoji entry #{idx} in {pkg_dir} lacks symbol and sticker_asset")
        if sticker:
            rel_asset = validate_safe_rel_path(str(sticker), "sticker_asset")
            asset_path = pkg_dir / rel_asset
            if not asset_path.is_file():
                raise FileNotFoundError(f"Missing emoji sticker_asset: {asset_path}")
            payload_map[rel_asset] = asset_path

    return [(k, v) for k, v in sorted(payload_map.items())]


def build_emojis(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    now_iso: str,
    kept_dirs: set[Path],
) -> list[dict[str, Any]]:
    sources_dir = repo_root / "sources" / "emojis"
    if not sources_dir.is_dir():
        return []

    packages: list[dict[str, Any]] = []
    for pkg_dir in sorted(p for p in sources_dir.iterdir() if p.is_dir()):
        if not (pkg_dir / "package.json").is_file():
            continue
        pkg = read_package_json(pkg_dir)
        if (pkg_dir / "emojis.json").is_file():
            json_name = "emojis.json"
        elif (pkg_dir / "pack.json").is_file():
            json_name = "pack.json"
        else:
            raise FileNotFoundError(f"Emoji package {pkg_dir} missing emojis.json or pack.json")

        pack = json.loads((pkg_dir / json_name).read_text(encoding="utf-8"))
        payload_entries = validate_emoji_package(pkg_dir, json_name, pack)

        pkg_id = str(pkg["id"])
        version = str(pkg["version"])
        meta = dict(pkg.get("meta") or {})
        meta.setdefault("pack_id", pack.get("pack_id", pkg_id))
        meta.setdefault("kind", pack.get("kind", "emoji"))
        meta.setdefault("entry_count", len(pack["entries"]))

        packages.append(
            emit_standard_zip_package(
                v1_dir=v1_dir,
                priv=priv,
                pkg_id=pkg_id,
                resource_type="emoji",
                name=str(pkg["name"]),
                version=version,
                author=str(pkg.get("author", "OmniIME Team")),
                license_id=str(pkg.get("license", "Apache-2.0 OR MIT")),
                summary=str(pkg.get("summary", "")),
                usage_guide=str(pkg.get("usage_guide", "")),
                homepage=pkg.get("homepage", HOMEPAGE),
                tags=list(pkg.get("tags") or ["official", "emoji"]),
                changelog=str(pkg.get("changelog", "Official emoji/symbol pack release.")),
                published_at=now_iso,
                compatibility=normalize_compatibility(pkg.get("compatibility")),
                meta=meta,
                archive_filename=f"{pkg_id}-{version}.omniemoji",
                payload_entries=payload_entries,
                kept_dirs=kept_dirs,
            )
        )
    return packages


def validate_keyboard_layout(pkg_dir: Path, layout: dict[str, Any]) -> None:
    android_grid = layout.get("android_grid") or {}
    rows = android_grid.get("rows") or layout.get("rows") or []
    dk = layout.get("desktop_keymap") or {}
    has_desktop = bool(dk.get("double_pinyin_hint_map")) or bool(dk.get("punctuation_overrides"))
    if not rows and not has_desktop:
        raise ValueError(f"layout.json in {pkg_dir} must define rows or desktop_keymap")

    for r_idx, row in enumerate(rows):
        if not isinstance(row, list) or len(row) == 0:
            raise ValueError(f"layout.json in {pkg_dir} row #{r_idx} must not be empty")
        for key in row:
            weight = key.get("weight", 1.0)
            if (
                isinstance(weight, bool)
                or not isinstance(weight, (int, float))
                or not math.isfinite(float(weight))
                or float(weight) <= 0.0
            ):
                raise ValueError(
                    f"layout.json in {pkg_dir} key {key.get('id')!r} has invalid weight {weight!r}"
                )


def build_keyboard_layouts(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    now_iso: str,
    kept_dirs: set[Path],
) -> list[dict[str, Any]]:
    sources_dir = repo_root / "sources" / "keyboard_layouts"
    if not sources_dir.is_dir():
        return []

    packages: list[dict[str, Any]] = []
    for pkg_dir in sorted(p for p in sources_dir.iterdir() if p.is_dir()):
        if not (pkg_dir / "package.json").is_file():
            continue
        pkg = read_package_json(pkg_dir)
        layout_path = pkg_dir / "layout.json"
        if not layout_path.is_file():
            raise FileNotFoundError(f"Missing layout.json in {pkg_dir}")
        layout = json.loads(layout_path.read_text(encoding="utf-8"))
        validate_keyboard_layout(pkg_dir, layout)

        pkg_id = str(pkg["id"])
        version = str(pkg["version"])
        meta = dict(pkg.get("meta") or {})
        meta.setdefault("layout_id", layout.get("layout_id", pkg_id))
        if layout.get("target_panel"):
            meta.setdefault("target_panel", layout["target_panel"])

        packages.append(
            emit_standard_zip_package(
                v1_dir=v1_dir,
                priv=priv,
                pkg_id=pkg_id,
                resource_type="keyboard_layout",
                name=str(pkg["name"]),
                version=version,
                author=str(pkg.get("author", "OmniIME Team")),
                license_id=str(pkg.get("license", "Apache-2.0 OR MIT")),
                summary=str(pkg.get("summary", "")),
                usage_guide=str(pkg.get("usage_guide", "")),
                homepage=pkg.get("homepage", HOMEPAGE),
                tags=list(pkg.get("tags") or ["official", "keyboard_layout"]),
                changelog=str(pkg.get("changelog", "Official keyboard layout package release.")),
                published_at=now_iso,
                compatibility=normalize_compatibility(pkg.get("compatibility")),
                meta=meta,
                archive_filename=f"{pkg_id}-{version}.omnilayout",
                payload_entries=[("layout.json", layout_path)],
                kept_dirs=kept_dirs,
            )
        )
    return packages


def model_dependencies(meta: dict[str, Any], task: str, package_id: str | None = None) -> dict[str, Any]:
    def validate_requirement(requirement: dict[str, Any]) -> None:
        version = requirement["version"]
        if not isinstance(version, str) or not version.strip() or len(version) > 128:
            raise ValueError("Use a nonempty SemVer version requirement (max 128 characters)")

    result = {}
    if "required_l1_packs" in meta:
        packs = meta["required_l1_packs"]
        if not isinstance(packs, list) or len(packs) > 32:
            raise ValueError("required_l1_packs must contain at most 32 dictionaries")
        seen = set()
        for group in packs:
            if isinstance(group, dict) and "any_of" in group:
                options = group["any_of"]
                if set(group) != {"any_of"} or not isinstance(options, list) or len(options) < 2:
                    raise ValueError("L1 any_of must contain at least two alternatives")
            else:
                options = [group]
            if len(options) + len(seen) > 32:
                raise ValueError("At most 32 L1 dictionaries including alternatives")
            for pack in options:
                if not isinstance(pack, dict) or set(pack) != {"id", "version"}:
                    raise ValueError("Each L1 requirement must specify id and version")
                validate_package_id(pack["id"])
                validate_requirement(pack)
                if pack["id"] in seen:
                    raise ValueError(f"Duplicate L1 requirement: {pack['id']}")
                seen.add(pack["id"])
        result["required_l1_packs"] = packs
    if "required_runtime" in meta:
        runtime = meta["required_runtime"]
        allowed = {f"org.omniime.runtime.{task}.cpu"}
        if task == "asr" and package_id == "org.omniime.asr.zipformer-zh-en-streaming-int8":
            allowed.add("org.omniime.runtime.asr.zipformer.cuda")
        if (not isinstance(runtime, dict) or set(runtime) != {"id", "version"}
                or runtime["id"] not in allowed):
            raise ValueError(f"Invalid {task} runtime requirement")
        validate_requirement(runtime)
        result["required_runtime"] = runtime
    return result


def build_text_models(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    now_iso: str,
    kept_dirs: set[Path],
) -> list[dict[str, Any]]:
    packages = []
    for spec in sorted((repo_root / "sources/text_models").glob("*/package.json")):
        pkg = read_package_json(spec.parent)
        data = (spec.parent / "model.json").read_bytes()
        if len(data) > 4 * 1024 * 1024:
            raise ValueError(f"Text model too large: {spec}")
        model = json.loads(data)
        transitions = model.get("transitions", [])
        homophones = model.get("homophones", [])
        if model.get("format") not in {"omni-transition-v1", "omni-trigram-v2"} or not 0 < len(transitions) <= 65536 or len(homophones) > 4096:
            raise ValueError(f"Unsupported text model: {spec}")
        payload = [("model.json", data)]
        if model["format"] == "omni-trigram-v2":
            weights = (spec.parent / "zh.olm").read_bytes()
            magic, count, phonetics = struct.unpack_from(">4sII", weights)
            if (magic != b"OLM1" or not 1000 <= count <= 480000 or not 1 <= phonetics <= 22000
                    or len(weights) != 12 + count * 8 + phonetics * 4
                    or len(weights) + len(data) > 5 * 1024 * 1024 - 8192):
                raise ValueError(f"Invalid language model: {spec}")
            last = 0
            for (record,) in struct.iter_unpack(">Q", weights[12:12 + count * 8]):
                if record >> 16 <= last or not 1 <= record & 65535 <= 8192:
                    raise ValueError(f"Invalid n-gram table: {spec}")
                last = record >> 16
            payload.extend([("zh.olm", weights), ("NOTICE.txt", (spec.parent / "NOTICE.txt").read_bytes())])
        for left, right, weight in transitions:
            if not 0 < len(left) <= 8 or not 0 < len(right) <= 8 or not isinstance(weight, int) or not 1 <= weight <= 1000:
                raise ValueError(f"Invalid transition: {spec}")
        for source, target in homophones:
            if not 0 < len(source) == len(target) <= 8 or source == target:
                raise ValueError(f"Invalid confusion pair: {spec}")
        packages.append(emit_standard_zip_package(
            v1_dir=v1_dir, priv=priv, pkg_id=pkg["id"], resource_type="text_model",
            name=pkg["name"], version=pkg["version"], author=pkg.get("author", "OmniIME Team"),
            license_id=pkg.get("license", "Apache-2.0 OR MIT"), summary=pkg["summary"],
            usage_guide=pkg["usage_guide"], homepage=pkg.get("homepage", HOMEPAGE),
            tags=["official", "text_model", *pkg.get("tags", [])],
            changelog=pkg["changelog"], published_at=now_iso,
            compatibility=normalize_compatibility(pkg.get("compatibility")),
            meta={**model_dependencies(pkg.get("meta", {}), "text"), "format": model["format"], "transitions": len(transitions), "voice_correction": bool(homophones)},
            archive_filename=f"{pkg['id']}-{pkg['version']}.zip",
            payload_entries=payload, kept_dirs=kept_dirs,
        ))
    return packages


def validate_asr_model_spec(spec: dict[str, Any]) -> None:
    pkg_id = str(spec["id"])
    version = str(spec["version"])
    validate_package_id(pkg_id)
    validate_version_str(version)
    if not str(spec.get("name", "")).strip():
        raise ValueError(f"ASR model {pkg_id} missing name")

    upstream_url = str(spec.get("upstream_url", ""))
    vad_url = str(spec.get("vad_url", ""))
    if not upstream_url.startswith("https://"):
        raise ValueError(f"ASR model {pkg_id} upstream_url must be https://: {upstream_url!r}")
    if vad_url and not vad_url.startswith("https://"):
        raise ValueError(f"ASR model {pkg_id} vad_url must be https://: {vad_url!r}")

    meta = spec.get("meta") or {}
    family = str(meta.get("model_family", ""))
    decoding_mode = str(meta.get("decoding_mode", ""))
    if family not in {"sense_voice", "zipformer", "paraformer", "whisper", "firered_asr"}:
        raise ValueError(f"ASR model {pkg_id} invalid model_family: {family!r}")
    if decoding_mode not in {"vad_chunked_offline", "true_streaming"}:
        raise ValueError(f"ASR model {pkg_id} invalid decoding_mode: {decoding_mode!r}")

    files = meta.get("files") or {}
    if not str(files.get("tokens", "")).strip():
        raise ValueError(f"ASR model {pkg_id} meta.files.tokens must not be empty")
    has_single = bool(str(files.get("model") or "").strip())
    has_transducer = all(
        bool(str(files.get(k) or "").strip()) for k in ("encoder", "decoder", "joiner")
    )
    if not has_single and not has_transducer:
        raise ValueError(
            f"ASR model {pkg_id} meta.files must declare either `model` or `encoder`/`decoder`/`joiner`"
        )

    mappings = spec.get("file_mappings") or []
    mapped_targets = {validate_safe_rel_path(str(m["target"]), "file_mappings.target") for m in mappings}
    vad_target = spec.get("vad_target")
    if vad_target:
        mapped_targets.add(validate_safe_rel_path(str(vad_target), "vad_target"))

    for key, val in files.items():
        if val:
            rel_val = validate_safe_rel_path(str(val), f"meta.files.{key}")
            if rel_val not in mapped_targets:
                raise ValueError(
                    f"ASR model {pkg_id} declares meta.files.{key}={rel_val!r} which is not in file_mappings/vad_target"
                )


def load_existing_asr_releases(v1_dir: Path) -> dict[tuple[str, str], dict[str, Any]]:
    index_path = v1_dir / "index.v1.json"
    if not index_path.is_file():
        return {}
    try:
        data = json.loads(index_path.read_text(encoding="utf-8"))
    except Exception:
        return {}
    existing: dict[tuple[str, str], dict[str, Any]] = {}
    for pkg in data.get("packages") or []:
        if pkg.get("resource_type") != "asr_model":
            continue
        pkg_id = str(pkg.get("id", ""))
        for rel in pkg.get("releases") or []:
            ver = str(rel.get("version", ""))
            if pkg_id and ver:
                existing[(pkg_id, ver)] = rel
    return existing


def can_reuse_asr_release(
    v1_dir: Path,
    existing_releases: dict[tuple[str, str], dict[str, Any]],
    pkg_id: str,
    version: str,
) -> dict[str, Any] | None:
    rel = existing_releases.get((pkg_id, version))
    if rel is None:
        return None
    dl_url = str(rel.get("download_url", ""))
    sha256 = str(rel.get("sha256", ""))
    sig = str(rel.get("signature") or "")
    size_bytes = int(rel.get("size_bytes") or 0)
    manifest_path = v1_dir / "packages" / "asr_model" / pkg_id / version / "manifest.json"
    if (
        dl_url.startswith("https://")
        and size_bytes > 0
        and len(sha256) == 64
        and bool(sig)
        and manifest_path.is_file()
    ):
        return rel
    return None


def download_file(url: str, dest: Path) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        ["curl", "-fL", "--retry", "3", "--retry-delay", "2", "-o", str(dest), url],
        check=True,
    )


def safe_extract_tar(archive_path: Path, dest_dir: Path) -> list[tuple[str, Path]]:
    dest_dir.mkdir(parents=True, exist_ok=True)
    extracted_files: list[tuple[str, Path]] = []
    dest_resolved = dest_dir.resolve()
    with tarfile.open(archive_path, "r:*") as tf:
        for member in tf.getmembers():
            if not member.isreg():
                continue
            rel = validate_safe_rel_path(member.name, "tar entry")
            target = (dest_dir / rel).resolve()
            if dest_resolved not in target.parents:
                raise ValueError(f"Unsafe tar extraction path: {member.name}")
            target.parent.mkdir(parents=True, exist_ok=True)
            src_obj = tf.extractfile(member)
            if src_obj is None:
                continue
            with src_obj, target.open("wb") as out_fh:
                shutil.copyfileobj(src_obj, out_fh, length=1024 * 1024)
            extracted_files.append((rel, target))
    return extracted_files


def match_extracted_asr_files(
    extracted_files: list[tuple[str, Path]],
    file_mappings: list[dict[str, Any]],
) -> list[tuple[str, Path]]:
    used_paths: set[Path] = set()
    matched: list[tuple[str, Path]] = []
    all_rel_names = [rel for rel, _ in extracted_files]

    for mapping in file_mappings:
        target_name = validate_safe_rel_path(str(mapping["target"]), "file_mappings.target")
        patterns = [str(p) for p in mapping["patterns"]]
        chosen: Path | None = None

        for pat in patterns:
            candidates = [
                (rel, path)
                for rel, path in extracted_files
                if path not in used_paths
                and (fnmatch.fnmatch(Path(rel).name, pat) or fnmatch.fnmatch(rel, pat))
            ]
            if not candidates:
                continue
            if len(candidates) == 1:
                chosen = candidates[0][1]
                break
            exact_basename = [c for c in candidates if Path(c[0]).name == pat]
            if len(exact_basename) == 1:
                chosen = exact_basename[0][1]
                break
            raise RuntimeError(
                f"Ambiguous pattern {pat!r} for {target_name!r}; matched {[c[0] for c in candidates]}. "
                f"All entries: {all_rel_names}"
            )

        if chosen is None:
            raise RuntimeError(
                f"Failed to match ASR file {target_name!r} with patterns {patterns}. "
                f"Available tar entries: {all_rel_names}"
            )
        used_paths.add(chosen)
        matched.append((target_name, chosen))

    return matched


def ensure_github_release(release_tag: str) -> None:
    view = subprocess.run(
        ["gh", "release", "view", release_tag, "--repo", GITHUB_REPO],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    if view.returncode != 0:
        subprocess.run(
            [
                "gh",
                "release",
                "create",
                release_tag,
                "--repo",
                GITHUB_REPO,
                "--title",
                f"OmniIME ASR Models ({release_tag})",
                "--notes",
                "Pre-packaged and Ed25519-signed Sherpa-ONNX + Silero VAD ASR models for OmniIME.",
            ],
            check=True,
        )


def upload_release_assets(release_tag: str, files: list[Path]) -> None:
    ensure_github_release(release_tag)
    subprocess.run(
        [
            "gh",
            "release",
            "upload",
            release_tag,
            "--repo",
            GITHUB_REPO,
            *[str(f) for f in files],
            "--clobber",
        ],
        check=True,
    )


def build_asr_models(
    repo_root: Path,
    v1_dir: Path,
    priv: Ed25519PrivateKey,
    now_iso: str,
    kept_dirs: set[Path],
    *,
    skip_asr_download: bool,
    force_rebuild_asr: bool,
    upload_asr_release: bool,
    release_tag: str,
) -> list[dict[str, Any]]:
    models_json = repo_root / "sources" / "asr_models" / "models.json"
    if not models_json.is_file():
        return []

    cfg = json.loads(models_json.read_text(encoding="utf-8"))
    model_specs = cfg.get("models") or []
    for spec in model_specs:
        validate_asr_model_spec(spec)

    existing_releases = load_existing_asr_releases(v1_dir)
    packages: list[dict[str, Any]] = []
    vad_cache: dict[str, Path] = {}

    with tempfile.TemporaryDirectory(prefix="omniime-asr-build-") as tmp_str:
        work_dir = Path(tmp_str)
        for spec in model_specs:
            pkg_id = str(spec["id"])
            version = str(spec["version"])
            name = str(spec["name"])
            summary = str(spec.get("summary", ""))
            usage_guide = str(spec.get("usage_guide", ""))
            author = str(spec.get("author", "OmniIME Team"))
            license_id = str(spec.get("license", "Apache-2.0"))
            homepage = spec.get("homepage", HOMEPAGE)
            tags = list(spec.get("tags") or ["official", "asr"])
            compatibility = normalize_compatibility(spec.get("compatibility"))
            meta = dict(spec["meta"])
            dependencies = model_dependencies(meta, "asr", pkg_id)

            rel_pkg_dir = f"packages/asr_model/{pkg_id}/{version}"
            out_pkg_dir = v1_dir / rel_pkg_dir

            if not force_rebuild_asr:
                reused_rel = can_reuse_asr_release(v1_dir, existing_releases, pkg_id, version)
                if reused_rel is not None:
                    existing = json.loads((out_pkg_dir / "manifest.json").read_bytes())
                    if model_dependencies(existing["meta"], "asr", pkg_id) != dependencies:
                        raise ValueError(f"Bump {pkg_id} version when changing model dependencies")
                    print(f"Reusing existing ASR release for {pkg_id}@{version}")
                    kept_dirs.add(out_pkg_dir.resolve())
                    packages.append(
                        {
                            "id": pkg_id,
                            "resource_type": "asr_model",
                            "name": name,
                            "summary": summary,
                            "author": author,
                            "license": license_id,
                            "homepage": homepage,
                            "icon_url": None,
                            "tags": tags,
                            "latest_version": version,
                            "releases": [reused_rel],
                        }
                    )
                    continue

            if skip_asr_download:
                print(
                    f"Skipping ASR model {pkg_id}@{version} (--skip-asr-download; no existing published release)"
                )
                continue

            model_work = work_dir / f"{pkg_id}-{version}"
            model_work.mkdir(parents=True, exist_ok=True)
            tar_path = model_work / "upstream.tar.bz2"
            extract_dir = model_work / "extracted"

            print(f"Downloading ASR model {pkg_id}@{version} from {spec['upstream_url']}...")
            download_file(str(spec["upstream_url"]), tar_path)
            extracted_files = safe_extract_tar(tar_path, extract_dir)
            payload_entries: list[tuple[str, bytes | Path]] = list(
                match_extracted_asr_files(extracted_files, list(spec["file_mappings"]))
            )

            vad_url = str(spec.get("vad_url") or "")
            vad_target = spec.get("vad_target")
            if vad_url and vad_target:
                if vad_url not in vad_cache:
                    vad_path = work_dir / "silero_vad.onnx"
                    print(f"Downloading Silero VAD from {vad_url}...")
                    download_file(vad_url, vad_path)
                    vad_cache[vad_url] = vad_path
                payload_entries.append(
                    (validate_safe_rel_path(str(vad_target), "vad_target"), vad_cache[vad_url])
                )

            manifest_bytes, _, _ = build_manifest_bytes(
                pkg_id=pkg_id,
                resource_type="asr_model",
                name=name,
                version=version,
                author=author,
                license_id=license_id,
                summary=summary,
                usage_guide=usage_guide,
                homepage=homepage,
                compatibility=compatibility,
                payload_entries=payload_entries,
                meta=meta,
            )

            archive_filename = f"{pkg_id}-{version}.zip"
            zip_path = model_work / archive_filename
            sig_path = model_work / f"{archive_filename}.sig"

            print(f"Building deterministic ASR archive {archive_filename}...")
            write_deterministic_zip(zip_path, [("manifest.json", manifest_bytes), *payload_entries])
            zip_sha256, zip_size = sha256_file(zip_path)
            zip_bytes = zip_path.read_bytes()
            zip_sig = sign_repo_bytes(priv, zip_bytes)
            del zip_bytes
            sig_path.write_text(zip_sig + "\n", encoding="utf-8")

            if upload_asr_release:
                print(f"Uploading {archive_filename} + .sig to GitHub release {release_tag}...")
                upload_release_assets(release_tag, [zip_path, sig_path])

            # Delete large temp files promptly so workspace / runner disk stays lean.
            zip_path.unlink(missing_ok=True)
            sig_path.unlink(missing_ok=True)
            tar_path.unlink(missing_ok=True)
            shutil.rmtree(extract_dir, ignore_errors=True)

            out_pkg_dir.mkdir(parents=True, exist_ok=True)
            kept_dirs.add(out_pkg_dir.resolve())
            (out_pkg_dir / "manifest.json").write_bytes(manifest_bytes)

            download_url = (
                f"https://github.com/{GITHUB_REPO}/releases/download/{release_tag}/{archive_filename}"
            )
            packages.append(
                {
                    "id": pkg_id,
                    "resource_type": "asr_model",
                    "name": name,
                    "summary": summary,
                    "author": author,
                    "license": license_id,
                    "homepage": homepage,
                    "icon_url": None,
                    "tags": tags,
                    "latest_version": version,
                    "releases": [
                        {
                            "version": version,
                            "published_at": now_iso,
                            "changelog": str(
                                spec.get("changelog", "Official Sherpa-ONNX ASR model release.")
                            ),
                            "manifest_url": f"{rel_pkg_dir}/manifest.json",
                            "download_url": download_url,
                            "archive_format": "zip",
                            "size_bytes": zip_size,
                            "sha256": zip_sha256,
                            "signature": zip_sig,
                            "compatibility": compatibility,
                            "meta_preview": meta,
                        }
                    ],
                }
            )

    return packages


RUNTIME_ID = "org.omniime.runtime.asr.zipformer.cuda"
RUNTIME_META = {"interface": "omniime.zipformer.encoder", "interface_version": 2,
                "provider": "cuda", "entrypoint": "omniime-cuda-encoder"}


def verify_repo_signature(public_key, payload: bytes, signature: str) -> None:
    algorithm, key_id, encoded = signature.split(":")
    if algorithm != "ed25519" or key_id != KEY_ID:
        raise ValueError("Unexpected runtime signing key")
    public_key.verify(base64.b64decode(encoded, validate=True), payload)


def validate_runtime_manifest(manifest: dict[str, Any]) -> None:
    validate_version_str(manifest["version"])
    compat = manifest["compatibility"]
    if (manifest.get("schema_version") != 1 or manifest.get("id") != RUNTIME_ID
            or manifest.get("resource_type") != "inference_runtime"
            or manifest.get("meta") != RUNTIME_META
            or compat.get("platforms") != ["linux"] or compat.get("arch") != ["x86_64"]
            or not manifest.get("license") or not manifest.get("name")):
        raise ValueError("Unsupported runtime identity, interface or compatibility")
    files = manifest["files"]
    names = set()
    for file in files:
        name = file["path"]
        if (validate_safe_rel_path(name) != name or name in names or name == "manifest.json"
                or not 0 < file["size_bytes"] <= 4096 * 1024**2
                or not re.fullmatch(r"[0-9a-f]{64}", file["sha256"])):
            raise ValueError(f"Invalid runtime file: {name}")
        if not (name == "omniime-cuda-encoder" or (name.startswith("lib") and ".so" in name)
                or name in {"encoder.fp32.onnx", "SHA256SUMS", "provenance.json"}
                or name.startswith(("licenses/", "LICENSE", "NOTICE"))):
            raise ValueError(f"Unsupported runtime payload: {name}")
        names.add(name)
    required = {"omniime-cuda-encoder", "libcudart.so.12", "encoder.fp32.onnx",
                "libonnxruntime.so.1", "libonnxruntime_providers_shared.so",
                "libonnxruntime_providers_cuda.so", "provenance.json", "NOTICE.txt",
                "LICENSE-APACHE-2.0", "licenses/Rust-dependencies.txt",
                "licenses/Rust-standard-library.html"}
    if not required <= names or not any(name.startswith("licenses/nvidia-") for name in names):
        raise ValueError("Runtime lacks required payloads, licenses or provenance")
    unpacked = manifest["unpacked_size_bytes"]
    if len(files) + 1 > 256 or not sum(f["size_bytes"] for f in files) < unpacked <= 4096 * 1024**2:
        raise ValueError("Runtime exceeds extraction limits or has invalid size")


def validate_runtime_archive(archive: Path, manifest_bytes: bytes) -> None:
    """Verify actual archive bytes before signing, without a second unpacked copy."""
    manifest = json.loads(manifest_bytes)
    validate_runtime_manifest(manifest)
    if not 0 < archive.stat().st_size <= 2560 * 1024**2:
        raise ValueError("Runtime exceeds download limit")
    files = {f["path"]: f for f in manifest["files"]}
    with zipfile.ZipFile(archive) as zf:
        if len(zf.infolist()) != len(files) + 1 or set(zf.namelist()) != {*files, "manifest.json"}:
            raise ValueError("Runtime archive has duplicate, missing or undeclared entries")
        if zf.read("manifest.json") != manifest_bytes:
            raise ValueError("Runtime archive manifest mismatch")
        if sum(i.file_size for i in zf.infolist()) != manifest["unpacked_size_bytes"]:
            raise ValueError("Runtime unpacked size mismatch")
        for name, file in files.items():
            info = zf.getinfo(name)
            if info.file_size != file["size_bytes"] or (info.external_attr >> 16) & 0o170000 not in (0, 0o100000):
                raise ValueError(f"Runtime entry is not a regular file of declared size: {name}")
            digest = hashlib.sha256()
            with zf.open(info) as stream:
                head = stream.read(20)
                digest.update(head)
                while chunk := stream.read(1024 * 1024):
                    digest.update(chunk)
            if digest.hexdigest() != file["sha256"]:
                raise ValueError(f"Runtime entry hash mismatch: {name}")
            if name == "omniime-cuda-encoder" or (name.startswith("lib") and ".so" in name):
                if (head[:7] != b"\x7fELF\x02\x01\x01" or len(head) < 20
                        or int.from_bytes(head[16:18], "little") not in (2, 3)
                        or int.from_bytes(head[18:20], "little") != 62):
                    raise ValueError(f"Runtime native payload is not Linux x86_64 ELF: {name}")


def build_inference_runtimes(repo_root: Path, v1_dir: Path, priv: Ed25519PrivateKey,
                             kept_dirs: set[Path]) -> list[dict[str, Any]]:
    """Reuse separately device-tested release assets during ordinary CI builds.

    Each checked-in manifest has its own official signature; metadata cannot drift
    from the tested archive when the large asset is not downloaded by CI.
    """
    packages = {}
    for source in sorted((repo_root / "sources/inference_runtimes").glob("*/*/release.json")):
        spec = json.loads(source.read_bytes())
        manifest_bytes = source.with_name("manifest.json").read_bytes()
        verify_repo_signature(priv.public_key(), manifest_bytes, spec["manifest_signature"])
        manifest = json.loads(manifest_bytes)
        validate_runtime_manifest(manifest)
        pkg_id, version = manifest["id"], manifest["version"]
        if source.parent.name != version or source.parent.parent.name != pkg_id:
            raise ValueError("Runtime source path does not match signed identity/version")
        if not re.fullmatch(r"\d+\.\d+\.\d+", version):
            raise ValueError("Published runtime versions must be stable SemVer")
        expected_path = f"/{GITHUB_REPO}/releases/download/"
        url = urlsplit(spec["download_url"])
        parts = url.path.removeprefix(expected_path).split("/")
        if (url.scheme != "https" or url.netloc != "github.com" or url.query or url.fragment
                or not url.path.startswith(expected_path) or len(parts) != 2
                or not re.fullmatch(r"[A-Za-z0-9_.-]{1,64}", parts[0])
                or parts[1] != f"{pkg_id}-{version}.zip"
                or not 0 < spec["size_bytes"] <= 2560 * 1024**2
                or not re.fullmatch(r"[0-9a-f]{64}", spec["sha256"])):
            raise ValueError(f"Invalid published runtime archive descriptor: {source}")
        algorithm, key_id, encoded = spec["signature"].split(":")
        if algorithm != "ed25519" or key_id != KEY_ID or len(base64.b64decode(encoded, validate=True)) != 64:
            raise ValueError("Invalid runtime archive signature envelope")
        rel_dir = f"packages/inference_runtime/{pkg_id}/{version}"
        out_dir = v1_dir / rel_dir
        out_dir.mkdir(parents=True, exist_ok=True)
        (out_dir / "manifest.json").write_bytes(manifest_bytes)
        kept_dirs.add(out_dir.resolve())
        package = packages.setdefault(pkg_id, {
            **{key: manifest.get(key) for key in ("id", "resource_type", "name", "summary", "author", "license", "homepage")},
            "icon_url": None, "tags": ["official", "runtime", "cuda", "zipformer", "gpu"],
            "latest_version": version, "releases": [],
        })
        package["releases"].append({
            **{key: spec[key] for key in ("published_at", "changelog", "download_url", "size_bytes", "sha256", "signature")},
            "version": version, "manifest_url": f"{rel_dir}/manifest.json", "archive_format": "zip",
            "compatibility": manifest["compatibility"],
            "meta_preview": {**manifest["meta"], "unpacked_size_bytes": manifest["unpacked_size_bytes"]},
        })
        if tuple(map(int, version.split("."))) > tuple(map(int, package["latest_version"].split("."))):
            for key in ("name", "summary", "author", "license", "homepage"):
                package[key] = manifest.get(key)
            package["latest_version"] = version
    for package in packages.values():
        # Runtime releases currently use stable major.minor.patch only. Reject
        # prereleases rather than selecting the wrong rollback/latest ordering.
        for release in package["releases"]:
            if not re.fullmatch(r"\d+\.\d+\.\d+", release["version"]):
                raise ValueError("Published runtime versions must be stable SemVer")
        package["releases"].sort(key=lambda r: tuple(map(int, r["version"].split("."))), reverse=True)
        package["latest_version"] = package["releases"][0]["version"]
    return list(packages.values())


def prune_orphaned_packages(v1_dir: Path, kept_dirs: set[Path]) -> None:
    packages_root = v1_dir / "packages"
    if not packages_root.is_dir():
        return

    for type_dir in list(packages_root.iterdir()):
        if not type_dir.is_dir():
            continue
        for pkg_dir in list(type_dir.iterdir()):
            if not pkg_dir.is_dir():
                continue
            for ver_dir in list(pkg_dir.iterdir()):
                if ver_dir.is_dir() and ver_dir.resolve() not in kept_dirs:
                    shutil.rmtree(ver_dir)
            if not any(pkg_dir.iterdir()):
                pkg_dir.rmdir()
        if not any(type_dir.iterdir()):
            type_dir.rmdir()


def build_repo(
    repo_root: Path,
    priv: Ed25519PrivateKey,
    prebuilt_root: Path | None,
    *,
    skip_asr_download: bool,
    force_rebuild_asr: bool,
    upload_asr_release: bool,
    release_tag: str,
    reuse_published_plugins: bool = False,
) -> None:
    v1_dir = repo_root / "v1"
    v1_dir.mkdir(parents=True, exist_ok=True)
    now_iso = (
        dt.datetime.now(dt.timezone.utc)
        .replace(microsecond=0)
        .isoformat()
        .replace("+00:00", "Z")
    )

    kept_dirs: set[Path] = set()
    packages: list[dict[str, Any]] = []
    packages.extend(build_plugins(repo_root, v1_dir, priv, prebuilt_root, now_iso, kept_dirs, reuse_published_plugins))
    packages.extend(build_lexicons(repo_root, v1_dir, priv, now_iso, kept_dirs))
    packages.extend(build_skins(repo_root, v1_dir, priv, now_iso, kept_dirs))
    packages.extend(build_emojis(repo_root, v1_dir, priv, now_iso, kept_dirs))
    packages.extend(build_text_models(repo_root, v1_dir, priv, now_iso, kept_dirs))
    packages.extend(build_keyboard_layouts(repo_root, v1_dir, priv, now_iso, kept_dirs))
    packages.extend(build_inference_runtimes(repo_root, v1_dir, priv, kept_dirs))
    packages.extend(
        build_asr_models(
            repo_root,
            v1_dir,
            priv,
            now_iso,
            kept_dirs,
            skip_asr_download=skip_asr_download,
            force_rebuild_asr=force_rebuild_asr,
            upload_asr_release=upload_asr_release,
            release_tag=release_tag,
        )
    )

    # Mirror metadata from the actual archive manifest, including reused ASR releases.
    lexicons = {p["id"] for p in packages if p["resource_type"] == "lexicon"}
    runtimes = {p["id"] for p in packages if p["resource_type"] == "inference_runtime"}
    for package in packages:
        if package["resource_type"] not in {"lexicon", "asr_model", "text_model"}:
            continue
        for release in package["releases"]:
            manifest = json.loads((v1_dir / release["manifest_url"]).read_bytes())
            runtime_id = manifest["meta"].get("required_runtime", {}).get("id")
            if runtime_id and runtime_id not in {"org.omniime.runtime.text.cpu", "org.omniime.runtime.asr.cpu"} and runtime_id not in runtimes:
                raise ValueError(f"Missing runtime dependency for {package['id']}: {runtime_id}")
            for group in manifest["meta"].get("required_l1_packs", []):
                options = group.get("any_of", [group])
                if not any(pack["id"] in lexicons for pack in options):
                    raise ValueError(f"Missing L1 dependency for {package['id']}: {group}")
            release["meta_preview"] = {**manifest["meta"], "unpacked_size_bytes": manifest["unpacked_size_bytes"]}

    prune_orphaned_packages(v1_dir, kept_dirs)
    packages.sort(key=lambda item: (str(item["resource_type"]), str(item["id"])))

    index_obj = {
        "schema_version": 1,
        "repo_id": REPO_ID,
        "generated_at": now_iso,
        "packages": packages,
    }
    index_bytes = (json.dumps(index_obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    index_sig = sign_repo_bytes(priv, index_bytes)
    (v1_dir / "index.v1.json").write_bytes(index_bytes)
    (v1_dir / "index.v1.json.sig").write_text(index_sig + "\n", encoding="utf-8")

    raw_pub = priv.public_key().public_bytes(
        encoding=serialization.Encoding.Raw,
        format=serialization.PublicFormat.Raw,
    )
    repo_obj = {
        "schema_version": 1,
        "repo_id": REPO_ID,
        "name": REPO_NAME,
        "description": REPO_DESC,
        "homepage": HOMEPAGE,
        "index_url": "index.v1.json",
        "index_sig_url": "index.v1.json.sig",
        "mirrors": [MIRROR_URL],
        "supported_types": [
            "plugin",
            "lexicon",
            "skin",
            "emoji",
            "keyboard_layout",
            "asr_model",
            "text_model",
            "inference_runtime",
        ],
        "signing_keys": [
            {
                "key_id": KEY_ID,
                "algorithm": "ed25519",
                "public_key_base64": base64.b64encode(raw_pub).decode("ascii"),
                "valid_from": KEY_VALID_FROM,
                "valid_until": None,
            }
        ],
        "updated_at": now_iso,
    }
    repo_bytes = (json.dumps(repo_obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    repo_sig = sign_repo_bytes(priv, repo_bytes)
    (v1_dir / "repo.json").write_bytes(repo_bytes)
    (v1_dir / "repo.json.sig").write_text(repo_sig + "\n", encoding="utf-8")
    print(f"Built {len(packages)} packages into {v1_dir}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo-root", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--key-file", type=Path, default=None)
    parser.add_argument("--prebuilt-root", type=Path, default=None)
    parser.add_argument("--reuse-published-plugins", action="store_true",
                        help="Verify and retain published plugin bytes; source changes require a version bump.")
    parser.add_argument(
        "--skip-asr-download",
        action="store_true",
        help="Skip downloading uncached ASR tarballs when no existing release is present.",
    )
    parser.add_argument(
        "--upload-asr-release",
        action="store_true",
        help="Create/update the GitHub Release and upload newly built ASR zip + .sig assets.",
    )
    parser.add_argument(
        "--force-rebuild-asr",
        action="store_true",
        help="Re-download and rebuild ASR model archives even if present in v1/index.v1.json.",
    )
    parser.add_argument(
        "--release-tag",
        default=DEFAULT_RELEASE_TAG,
        help=f"GitHub Release tag for ASR model archives (default: {DEFAULT_RELEASE_TAG}).",
    )
    args = parser.parse_args()

    priv = load_signing_key(args.key_file)
    build_repo(
        args.repo_root,
        priv,
        args.prebuilt_root,
        skip_asr_download=args.skip_asr_download,
        force_rebuild_asr=args.force_rebuild_asr,
        upload_asr_release=args.upload_asr_release,
        release_tag=args.release_tag,
        reuse_published_plugins=args.reuse_published_plugins,
    )


if __name__ == "__main__":
    main()
