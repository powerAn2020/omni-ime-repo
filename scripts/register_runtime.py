#!/usr/bin/env python3
"""Verify and sign a device-tested CUDA archive, then register its release metadata.

This does not upload or publish. Upload the emitted zip + .sig as immutable GitHub
Release assets, then commit sources/inference_runtimes and rebuild the signed index.
"""
import argparse
import datetime as dt
import hashlib
import json
from pathlib import Path
import build_repo as build
from cryptography.hazmat.primitives import serialization


def register(args):
    manifest_bytes = (args.artifacts / 'manifest.json').read_bytes()
    manifest = json.loads(manifest_bytes)
    build.validate_runtime_manifest(manifest)
    name = f'{manifest["id"]}-{manifest["version"]}.zip'
    archive = args.artifacts / name
    build.validate_runtime_archive(archive, manifest_bytes)
    report = json.loads((args.artifacts / 'build.json').read_bytes())
    sha, size = build.sha256_file(archive)
    if report.get('probe') != 'OMP2' or report.get('sha256') != sha or report.get('size_bytes') != size:
        raise ValueError('Build/probe report does not match runtime archive')
    key = build.load_signing_key(args.key_file)
    public = key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
    if hashlib.sha256(public).hexdigest() != '96217a94457d38926a4943eb41404f7f2fb21567b717d1fc402a46ab2b219ed9':
        raise ValueError('Runtime release requires the pinned official signing key')
    signature = build.sign_repo_bytes(key, archive.read_bytes())
    descriptor = {
        'download_url': f'https://github.com/{build.GITHUB_REPO}/releases/download/{args.release_tag}/{name}',
        'size_bytes': size, 'sha256': sha, 'signature': signature,
        'manifest_signature': build.sign_repo_bytes(key, manifest_bytes),
        'published_at': dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat().replace('+00:00', 'Z'),
        'changelog': args.changelog,
    }
    dest = args.repo_root / 'sources/inference_runtimes' / manifest['id'] / manifest['version']
    # Never silently replace bytes of an already registered version.
    if (dest / 'release.json').exists():
        previous = json.loads((dest / 'release.json').read_bytes())
        if previous['sha256'] != sha or (dest / 'manifest.json').read_bytes() != manifest_bytes:
            raise ValueError('Version already registered with different bytes; bump the version')
        descriptor = previous
    else:
        dest.mkdir(parents=True, exist_ok=True)
        (dest / 'manifest.json').write_bytes(manifest_bytes)
        (dest / 'release.json').write_text(json.dumps(descriptor, ensure_ascii=False, indent=2) + '\n')
    (args.artifacts / f'{name}.sig').write_text(descriptor['signature'] + '\n')
    print(json.dumps({'archive': str(archive), 'sha256': sha, 'size_bytes': size, 'registered': str(dest)}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--key-file', type=Path, required=True)
    parser.add_argument('--repo-root', type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument('--release-tag', default='inference-runtimes-v1')
    parser.add_argument('--changelog', default='首个 Linux x86_64 Zipformer CUDA 运行时；实际 GPU 自检及 CPU 故障回退。')
    args = parser.parse_args()
    if not build.re.fullmatch(r'[A-Za-z0-9_.-]{1,64}', args.release_tag):
        parser.error('invalid release tag')
    register(args)
