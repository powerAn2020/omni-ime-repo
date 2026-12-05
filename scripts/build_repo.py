#!/usr/bin/env python3
"""Build, sign (Ed25519), and publish OmniIME official online resource repository v1."""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import hashlib
import io
import json
import os
import re
import subprocess
import tomllib
import zipfile
from pathlib import Path
from typing import Any

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

REPO_ID = "official"
REPO_NAME = "OmniIME 官方资源仓库"
REPO_DESC = "OmniIME 官方插件、领域词库、皮肤主题、表情包、键盘布局与本地语音模型静态仓库"
HOMEPAGE = "https://github.com/powerAn2020/omni-ime-repo"
MIRROR_URL = "https://raw.githubusercontent.com/powerAn2020/omni-ime-repo/main/v1"
KEY_ID = "omniime-official-2026"
KEY_VALID_FROM = "2026-12-05T00:00:00Z"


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


def make_deterministic_zip(entries: list[tuple[str, bytes]]) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for arcname, data in sorted(entries, key=lambda item: item[0]):
            info = zipfile.ZipInfo(arcname, date_time=(2026, 12, 5, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            zf.writestr(info, data)
    return buf.getvalue()


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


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


def derive_tags(pkg_id: str, hooks: dict[str, Any]) -> list[str]:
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


def build_repo(repo_root: Path, priv: Ed25519PrivateKey, prebuilt_root: Path | None) -> None:
    v1_dir = repo_root / "v1"
    v1_dir.mkdir(parents=True, exist_ok=True)
    now_iso = dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")

    sources_plugins_dir = repo_root / "sources" / "plugins"
    packages: list[dict[str, Any]] = []

    for plugin_dir in sorted(p for p in sources_plugins_dir.iterdir() if p.is_dir()):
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

        wasm_path = ensure_wasm_built(plugin_dir, entry_rel, prebuilt_root)
        wasm_bytes = wasm_path.read_bytes()
        wasm_sig = sign_plugin_wasm(priv, wasm_bytes)
        bundle_toml_bytes = rewrite_plugin_toml(raw_toml, wasm_sig).encode("utf-8")

        compatibility = {
            "min_app_version": "0.1.0",
            "max_app_version": None,
            "plugin_abi_version": api_version,
            "platforms": ["linux", "windows", "android"],
            "arch": ["x86_64", "aarch64"],
            "min_ram_mb": 0,
        }

        files_meta = [
            {
                "path": "plugin.toml",
                "sha256": sha256_hex(bundle_toml_bytes),
                "size_bytes": len(bundle_toml_bytes),
            },
            {
                "path": "main.wasm",
                "sha256": sha256_hex(wasm_bytes),
                "size_bytes": len(wasm_bytes),
            },
        ]

        meta = {
            "runtime": runtime,
            "api_version": api_version,
            "default_enabled": default_enabled,
        }

        manifest_obj: dict[str, Any] = {
            "schema_version": 1,
            "id": pkg_id,
            "resource_type": "plugin",
            "name": name,
            "version": version,
            "author": author,
            "license": license_id,
            "summary": summary,
            "usage_guide": usage_guide,
            "homepage": HOMEPAGE,
            "unpacked_size_bytes": 0,
            "compatibility": compatibility,
            "files": files_meta,
            "meta": meta,
        }
        # Compute accurate total unpacked bytes (fixed-point iteration for digit length of unpacked_size_bytes)
        for _ in range(3):
            tentative = json.dumps(manifest_obj, ensure_ascii=False, indent=2).encode("utf-8")
            manifest_obj["unpacked_size_bytes"] = (
                len(tentative) + len(bundle_toml_bytes) + len(wasm_bytes)
            )
        manifest_bytes = json.dumps(manifest_obj, ensure_ascii=False, indent=2).encode("utf-8")

        rel_pkg_dir = f"packages/plugin/{pkg_id}/{version}"
        archive_filename = f"{pkg_id}-{version}.omniplugin"
        rel_archive = f"{rel_pkg_dir}/{archive_filename}"
        rel_manifest = f"{rel_pkg_dir}/manifest.json"

        archive_bytes = make_deterministic_zip(
            [
                ("manifest.json", manifest_bytes),
                ("plugin.toml", bundle_toml_bytes),
                ("main.wasm", wasm_bytes),
            ]
        )
        archive_sha256 = sha256_hex(archive_bytes)
        archive_sig = sign_repo_bytes(priv, archive_bytes)

        out_pkg_dir = v1_dir / rel_pkg_dir
        out_pkg_dir.mkdir(parents=True, exist_ok=True)
        (out_pkg_dir / "manifest.json").write_bytes(manifest_bytes)
        (out_pkg_dir / archive_filename).write_bytes(archive_bytes)
        (out_pkg_dir / f"{archive_filename}.sig").write_text(archive_sig + "\n", encoding="utf-8")

        packages.append(
            {
                "id": pkg_id,
                "resource_type": "plugin",
                "name": name,
                "summary": summary,
                "author": author,
                "license": license_id,
                "homepage": HOMEPAGE,
                "icon_url": None,
                "tags": derive_tags(pkg_id, hooks),
                "latest_version": version,
                "releases": [
                    {
                        "version": version,
                        "published_at": now_iso,
                        "changelog": "Initial release migrated to OmniIME official online repository.",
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
        )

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
    args = parser.parse_args()

    priv = load_signing_key(args.key_file)
    build_repo(args.repo_root, priv, args.prebuilt_root)


if __name__ == "__main__":
    main()
