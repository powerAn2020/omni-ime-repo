import json
from pathlib import Path
import tempfile
import unittest
import zipfile
import build_repo as build
from cryptography.exceptions import InvalidSignature


class RuntimePackagesTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.key = build.Ed25519PrivateKey.generate()
        elf = b'\x7fELF\x02\x01\x01' + bytes(9) + b'\x03\x00\x3e\x00' + bytes(40)
        self.payload = [(name, elf) for name in [
            'omniime-cuda-encoder', 'libcudart.so.12', 'libonnxruntime.so.1',
            'libonnxruntime_providers_shared.so', 'libonnxruntime_providers_cuda.so']]
        self.payload += [(name, b'license or test data\n') for name in [
            'encoder.fp32.onnx', 'provenance.json', 'NOTICE.txt', 'LICENSE-APACHE-2.0',
            'licenses/Rust-dependencies.txt', 'licenses/Rust-standard-library.html',
            'licenses/nvidia-cuda-runtime-cu12/License.txt']]

    def fixture(self, version='1.0.0', compat=None):
        manifest, _, _ = build.build_manifest_bytes(
            pkg_id=build.RUNTIME_ID, resource_type='inference_runtime', name='CUDA test', version=version,
            author='test', license_id='MIT', summary='test', usage_guide='test', homepage=None,
            compatibility=compat or {'platforms': ['linux'], 'arch': ['x86_64']},
            payload_entries=self.payload, meta=build.RUNTIME_META)
        source = self.root / 'sources/inference_runtimes' / build.RUNTIME_ID / version
        source.mkdir(parents=True)
        (source / 'manifest.json').write_bytes(manifest)
        archive = self.root / f'{build.RUNTIME_ID}-{version}.zip'
        build.write_deterministic_zip(archive, [('manifest.json', manifest), *self.payload])
        sha, size = build.sha256_file(archive)
        desc = {'download_url': f'https://github.com/{build.GITHUB_REPO}/releases/download/test/{archive.name}',
                'sha256': sha, 'size_bytes': size, 'signature': build.sign_repo_bytes(self.key, archive.read_bytes()),
                'manifest_signature': build.sign_repo_bytes(self.key, manifest),
                'published_at': '2026-12-29T00:00:00Z', 'changelog': 'test'}
        (source / 'release.json').write_text(json.dumps(desc))
        return archive, source

    def build(self):
        build.build_repo(self.root, self.key, None, skip_asr_download=True, force_rebuild_asr=False,
                         upload_asr_release=False, release_tag='test')
        return json.loads((self.root / 'v1/index.v1.json').read_bytes())

    def test_rebuild_preserves_published_versions_and_category(self):
        archive, source = self.fixture('1.9.0')
        build.validate_runtime_archive(archive, (source / 'manifest.json').read_bytes())
        self.fixture('1.10.0')
        self.build()
        result = self.build()
        self.assertEqual(result['packages'][0]['latest_version'], '1.10.0')
        self.assertEqual(len(result['packages'][0]['releases']), 2)
        repo = json.loads((self.root / 'v1/repo.json').read_bytes())
        self.assertIn('inference_runtime', repo['supported_types'])
        self.assertTrue((self.root / 'v1/packages/inference_runtime' / build.RUNTIME_ID / '1.9.0/manifest.json').is_file())
        build.verify_repo_signature(self.key.public_key(), (self.root / 'v1/index.v1.json').read_bytes(),
                                    (self.root / 'v1/index.v1.json.sig').read_text().strip())

    def test_modified_manifest_rejected_without_archive_download(self):
        _, source = self.fixture()
        path = source / 'manifest.json'
        path.write_bytes(path.read_bytes().replace(b'CUDA test', b'evil test'))
        with self.assertRaises(InvalidSignature):
            self.build()

    def test_source_version_identity_cannot_drift(self):
        _, source = self.fixture()
        source.rename(source.with_name('2.0.0'))
        with self.assertRaisesRegex(ValueError, 'identity/version'):
            self.build()

    def test_android_platform_rejected(self):
        _, source = self.fixture(compat={'platforms': ['android'], 'arch': ['x86_64']})
        with self.assertRaisesRegex(ValueError, 'compatibility'):
            self.build()

    def test_missing_license_rejected(self):
        self.payload = [(n, b) for n, b in self.payload if not n.startswith('licenses/nvidia-')]
        archive, source = self.fixture()
        with self.assertRaisesRegex(ValueError, 'licenses'):
            build.validate_runtime_archive(archive, (source / 'manifest.json').read_bytes())

    def test_undeclared_entry_rejected(self):
        archive, source = self.fixture()
        with zipfile.ZipFile(archive, 'a') as zf:
            zf.writestr('unexpected.so', b'bad')
        with self.assertRaisesRegex(ValueError, 'undeclared'):
            build.validate_runtime_archive(archive, (source / 'manifest.json').read_bytes())

    def test_wrong_elf_architecture_rejected(self):
        self.payload[0] = (self.payload[0][0], b'wrong ELF architecture')
        archive, source = self.fixture()
        with self.assertRaisesRegex(ValueError, 'ELF'):
            build.validate_runtime_archive(archive, (source / 'manifest.json').read_bytes())

    def test_nonofficial_asset_origin_rejected(self):
        _, source = self.fixture()
        path = source / 'release.json'
        desc = json.loads(path.read_bytes())
        desc['download_url'] = desc['download_url'].replace('github.com', 'example.com')
        path.write_text(json.dumps(desc))
        with self.assertRaisesRegex(ValueError, 'descriptor'):
            self.build()

    def test_corrupt_payload_rejected(self):
        archive, source = self.fixture()
        modified = [(n, b'x' * len(b) if n == 'encoder.fp32.onnx' else b) for n, b in self.payload]
        build.write_deterministic_zip(archive, [('manifest.json', (source / 'manifest.json').read_bytes()), *modified])
        with self.assertRaisesRegex(ValueError, 'hash mismatch'):
            build.validate_runtime_archive(archive, (source / 'manifest.json').read_bytes())

    def test_cuda_requirement_only_allowed_for_supported_asr(self):
        meta = {'required_runtime': {'id': build.RUNTIME_ID, 'version': '^1'}}
        self.assertEqual(build.model_dependencies(meta, 'asr', 'org.omniime.asr.zipformer-zh-en-streaming-int8'), meta)
        for task, package in [('text', 'org.omniime.lm.daily-zh'), ('asr', 'org.omniime.asr.paraformer-zh-small-int8')]:
            with self.assertRaisesRegex(ValueError, 'runtime requirement'):
                build.model_dependencies(meta, task, package)

    def plugin_fixture(self):
        source = self.root / 'sources/plugins/test'
        source.mkdir(parents=True)
        (source / 'plugin.toml').write_text('[package]\nid="org.example.test"\nversion="1.0.0"\nname="Test"\nentry="main.wasm"\n')
        (source / 'main.wasm').write_bytes(b'\x00asm\x01\x00\x00\x00')
        self.plugin_build()
        archive = self.root / 'v1/packages/plugin/org.example.test/1.0.0/org.example.test-1.0.0.omniplugin'
        return source, archive

    def plugin_build(self, reuse=False):
        build.build_repo(self.root, self.key, self.root / 'sources/plugins', skip_asr_download=True,
                         force_rebuild_asr=False, upload_asr_release=False, release_tag='test',
                         reuse_published_plugins=reuse)

    def test_resource_publication_preserves_plugin_bytes(self):
        source, archive = self.plugin_fixture()
        original = archive.read_bytes()
        (source / 'main.wasm').write_bytes(b'different compiler output')
        self.plugin_build(reuse=True)
        self.assertEqual(original, archive.read_bytes())

    def test_reuse_rejects_corrupt_published_plugin(self):
        _, archive = self.plugin_fixture()
        archive.write_bytes(b'bad')
        with self.assertRaisesRegex(ValueError, 'integrity mismatch'):
            self.plugin_build(reuse=True)

    def test_reuse_requires_version_bump_for_metadata(self):
        source, _ = self.plugin_fixture()
        path = source / 'plugin.toml'
        path.write_text(path.read_text().replace('name="Test"', 'name="Changed"'))
        with self.assertRaisesRegex(ValueError, 'Bump plugin version'):
            self.plugin_build(reuse=True)


if __name__ == '__main__':
    unittest.main()
