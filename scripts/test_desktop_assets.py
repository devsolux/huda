#!/usr/bin/env python3
"""Offline icon/packaging/script regressions; stdlib only. NOT a Rust/native build test.

Package tests deliberately use minimal synthetic executable HEADER fixtures in a
new temporary directory. They test layout/identity/architecture rejection, never
claim these fixtures are compiled programs or real installable release artifacts.
"""

import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest import mock
import zipfile

import package_desktop as package

ROOT = Path(__file__).resolve().parents[1]


def binary_fixture(target: str) -> bytes:
    data = bytearray(256)
    if "apple" in target:
        data[:4] = b"\xcf\xfa\xed\xfe"
        struct.pack_into("<I", data, 4, 0x0100000C if target.startswith("aarch64") else 0x01000007)
    elif "linux" in target:
        data[:6] = b"\x7fELF\x02\x01"
        struct.pack_into("<H", data, 18, 62)
    else:
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 0x3C, 128)
        data[128:134] = b"PE\0\0\x64\x86"
    return bytes(data)


class DesktopSourceTests(unittest.TestCase):
    def test_hand_maintained_versions_follow_cargo(self):
        # These files are not generated from Cargo.toml, so a release bump must not miss them.
        version = package.metadata()["version"]
        manifest = (ROOT / "packaging/windows/app.manifest").read_text(encoding="utf-8")
        self.assertIn(f'<assemblyIdentity version="{version}.0"', manifest)
        models = json.loads((ROOT / "assets/models/MANIFEST.json").read_text(encoding="utf-8"))
        self.assertEqual(models["product_version"], version)

    def test_product_identity(self):
        self.assertEqual(package.metadata(), {"name": "Huda", "id": "com.devsolux.huda", "version": "1.4.0"})
        rust = (ROOT / "src/lib.rs").read_text()
        self.assertIn('APP_NAME: &str = "Huda"', rust)
        self.assertIn('APP_ID: &str = "com.devsolux.huda"', rust)

    def test_all_png_sizes_and_source_hash(self):
        for size in (16, 24, 32, 48, 64, 128, 256, 512, 1024):
            data = (ROOT / f"assets/icons/huda-{size}.png").read_bytes()
            self.assertEqual(data[:8], b"\x89PNG\r\n\x1a\n")
            self.assertEqual(struct.unpack_from(">II", data, 16), (size, size))
        manifest = json.loads((ROOT / "assets/icons/manifest.json").read_text())
        for name, expected in manifest["sha256"].items():
            self.assertEqual(hashlib.sha256((ROOT / "assets/icons" / name).read_bytes()).hexdigest(), expected)

    def test_windows_ico_directory_contains_all_sizes(self):
        data = (ROOT / "assets/icons/huda.ico").read_bytes()
        reserved, kind, count = struct.unpack_from("<HHH", data)
        self.assertEqual((reserved, kind), (0, 1))
        sizes = set()
        for i in range(count):
            width, height, _, _, _, _, length, offset = struct.unpack_from("<BBBBHHII", data, 6 + i * 16)
            self.assertEqual(width, height)
            self.assertLessEqual(offset + length, len(data))
            sizes.add(width or 256)
        self.assertTrue({16, 24, 32, 48, 64, 128, 256}.issubset(sizes))

    def test_macos_icns_container_is_complete(self):
        data = (ROOT / "assets/icons/huda.icns").read_bytes()
        self.assertEqual(data[:4], b"icns")
        self.assertEqual(struct.unpack_from(">I", data, 4)[0], len(data))
        offset, types = 8, set()
        while offset < len(data):
            kind, length = struct.unpack_from(">4sI", data, offset)
            self.assertGreaterEqual(length, 8)
            types.add(kind)
            offset += length
        self.assertEqual(offset, len(data))
        self.assertIn(b"ic10", types)  # 1024px/512@2x

    def test_workflows_have_four_native_targets_and_sha_actions(self):
        # The release is the only workflow. CI, secret scanning and dependency audits run on the
        # developer's machine (make ci, make security, .pre-commit-config.yaml), never on GitHub.
        workflows = ROOT / ".github/workflows"
        self.assertEqual(sorted(p.name for p in workflows.iterdir()), ["release.yml"])
        self.assertFalse((ROOT / ".github/dependabot.yml").exists())
        self.assertFalse((ROOT / ".github/dependabot.yaml").exists())
        release = (workflows / "release.yml").read_text()
        setup = (ROOT / ".github/actions/setup/action.yml").read_text()
        self.assertEqual(set(re.findall(r"- target: ([\w-]+)", release)), set(package.TARGETS))
        self.assertIn("\npermissions:\n  contents: read\n", release)
        self.assertIn("\nconcurrency:\n", release)
        self.assertIn("--locked", release)
        # Only a tag v* or a start by hand: no branch push, pull request or schedule.
        triggers = release.split("\non:\n", 1)[1].split("\n\n", 1)[0]
        self.assertEqual(triggers, '  push:\n    tags: ["v*"]\n  workflow_dispatch:')
        for source in (release, setup):
            for line in re.findall(r"uses: (\S+)", source):
                if line.startswith("./"):
                    continue  # this repository's own setup action
                action, _, revision = line.partition("@")
                # GitHub's own actions plus the Sigstore installer; nothing else
                # (ALLOWED_ACTIONS in the Makefile is the same list for the repository setting).
                self.assertRegex(action, r"^(actions/[\w-]+|sigstore/cosign-installer)$")
                self.assertRegex(revision, r"^[0-9a-f]{40}$")
            self.assertNotIn("pull_request", source)
            self.assertNotIn("schedule:", source)
            self.assertNotIn("workflow_call", source)
            self.assertNotIn("continue-on-error", source)
        self.assertNotIn("secrets", setup)
        self.assertEqual(release.count("download-artifact@"), release.count("digest-mismatch: error"))

        def job(name: str) -> str:
            return re.split(r"\n  [\w-]+:\n", release.split(f"\n  {name}:\n", 1)[1], maxsplit=1)[0]

        # The only stored secrets are the operating-system signing credentials, each read once by
        # name (SIGNING_SECRETS in the Makefile, which `make check-workflows` enforces too).
        makefile = (ROOT / "Makefile").read_text()
        listed = re.search(r"\nSIGNING_SECRETS := ((?:.*\\\n)*.*)\n", makefile)[1]
        self.assertEqual(listed.replace("\\\n", " ").split(), list(package.SIGNING_VARIABLES))
        code = re.sub(r"(?m)(^|\s)#.*$", "", release)
        self.assertNotRegex(code, r"secrets(?![.\w])")
        # The first job sees whether each of Apple's is set, never a value.
        preflight = job("preflight")
        flags = re.findall(r"HAS_(\w+): \$\{\{ secrets\.(\w+) != '' && 1 \|\| 0 \}\}\n", preflight)
        apple_names = sorted((*package.MAC_CERTIFICATE, *package.MAC_APPLE_ID))
        self.assertEqual(sorted(flags), [(name, name) for name in apple_names])
        self.assertEqual(len(re.findall(r"secrets\.", preflight)), len(flags))
        read = re.findall(r"secrets\.(\w+)", code.replace(re.sub(r"(?m)(^|\s)#.*$", "", preflight), ""))
        self.assertEqual(sorted(read), sorted(package.SIGNING_VARIABLES))
        # They reach only the package job's macOS and Windows packaging steps, never a job's
        # environment, the build job where dependencies' build scripts run, or another platform.
        packaging = job("package")
        self.assertEqual(len(re.findall(r"secrets\.", packaging)), len(read))
        self.assertNotIn("secrets.", packaging.split("\n    steps:\n", 1)[0])
        self.assertIn("environment: signing", packaging)
        self.assertEqual(re.findall(r"\n    environment: (\w+)", release), ["signing", "signing", "release"])
        self.assertIn("needs: [preflight, checks, build]", packaging)
        self.assertNotIn("permissions", packaging)
        self.assertNotIn("./.github/actions", packaging)
        self.assertNotIn("cargo ", packaging)
        apple = {name for name in package.SIGNING_VARIABLES if name.startswith("APPLE_")}
        windows = set(package.SIGNING_VARIABLES) - apple
        signing_steps = {}
        for step in packaging.split("\n      - ")[1:]:
            names = set(re.findall(r"secrets\.(\w+)", step))
            system = re.search(r"if: runner\.os == '(\w+)'", step)
            if names:
                self.assertIn("scripts/package_desktop.py", step)
                self.assertIn("--sign-from-env", step)
                signing_steps[system[1]] = names
            elif "scripts/package_desktop.py" in step:
                self.assertEqual(system[1], "Linux")
                self.assertNotIn("--sign-from-env", step)
        self.assertEqual(signing_steps, {"macOS": apple, "Windows": windows})
        # The build job hands only its two checked binaries to the package job.
        build = job("build")
        self.assertIn("--collect-binaries", build)
        self.assertIn("-binaries\n", build)
        self.assertNotIn("dist/", build)
        self.assertNotIn("environment:", build)
        self.assertIn("-binaries\n", packaging)
        self.assertIn("-unqualified\n", packaging)
        self.assertIn("*.app.tar.gz\n", packaging)

        # The release runs the checks of `make ci` on each native target, on the same commit,
        # before anything is signed, with nothing more than read access.
        checks = job("checks")
        for step in (
            "scripts/check_native_host.py",
            "cargo fetch --locked",
            "cargo fmt --all -- --check",
            "cargo clippy --locked",
            "scripts/check_sqlite.py",
            "scripts/test_desktop_assets.py",
            "--no-default-features",
            "--all-features",
            "desktop-file-validate",
            "git diff --exit-code",
        ):
            self.assertIn(step, checks)
        self.assertNotIn("permissions", checks)
        # Only the keyless signing job may mint an OIDC identity token, after every gate and
        # without checking out code, and it verifies each signature against this workflow.
        self.assertEqual(release.count("id-token: write"), 1)
        sign = job("sign")
        self.assertIn("id-token: write", sign)
        self.assertIn("needs: [preflight, checks, build, package]", sign)
        self.assertNotIn("secrets", sign)
        self.assertNotIn("actions/checkout", sign)
        self.assertNotIn("./.github/actions", sign)
        self.assertNotIn("contents: write", sign)
        self.assertRegex(sign, r"cosign-release: v\d+\.\d+\.\d+\n")
        self.assertIn("cosign verify-blob", sign)
        self.assertIn("--certificate-identity", sign)
        self.assertIn("--certificate-oidc-issuer", sign)
        self.assertIn("packages=(*/*.app.tar.gz ", sign)
        # Only the final publish job may write, only for a pushed tag, without checking out
        # code and without deleting or replacing a release or an asset.
        self.assertEqual(release.count("contents: write"), 1)
        publish = job("publish")
        self.assertEqual(release.split("\n  publish:\n", 1)[1], publish)
        self.assertIn("contents: write", publish)
        self.assertIn("if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')", publish)
        self.assertIn("needs: [preflight, checks, build, package, sign]", publish)
        self.assertNotIn("secrets", publish)
        self.assertIn("environment: release", publish)
        self.assertIn(".sigstore.json", publish)
        self.assertIn("packages=(*.app.tar.gz ", publish)
        self.assertNotIn("actions/checkout", publish)
        self.assertNotIn("./.github/actions", publish)
        self.assertNotIn("--clobber", release)
        self.assertNotIn("release delete", release)

    def test_headless_feature_does_not_require_desktop(self):
        import tomllib
        data = tomllib.loads((ROOT / "Cargo.toml").read_text())
        self.assertNotIn("desktop", data["features"]["default"])
        self.assertTrue(data["dependencies"]["auto-launch"]["optional"])
        self.assertTrue(data["dependencies"]["tray-icon"]["optional"])
        self.assertEqual(data["dependencies"]["auto-launch"]["version"], "=0.6.1")
        self.assertEqual(data["dependencies"]["tray-icon"]["version"], "=0.28.0")

    def test_dev_help_has_no_native_prerequisite_side_effect(self):
        bash = shutil.which("bash")
        if not bash:
            self.skipTest("bash unavailable; native workflow validates on macOS")
        result = subprocess.run([bash, str(ROOT / "dev.sh"), "--help"], capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("aarch64-apple-darwin", (ROOT / "dev.sh").read_text())
        self.assertIn("No sudo", result.stdout)

    @unittest.skipIf(sys.platform == "darwin", "Wrong-OS rejection exercised on Linux/Windows")
    def test_dev_rejects_wrong_os_before_build(self):
        bash = shutil.which("bash")
        if not bash:
            self.skipTest("bash unavailable")
        result = subprocess.run([bash, str(ROOT / "dev.sh"), "build"], capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 2)
        self.assertIn("native macOS arm64", result.stderr)


class SigningTests(unittest.TestCase):
    """The operating-system signing credentials and the fallback when they are empty. Nothing here
    signs: the native tools and real credentials exist only on the release's runners."""

    CERTIFICATE = {"APPLE_CERTIFICATE": "cert", "APPLE_CERTIFICATE_PASSWORD": "password"}
    APPLE_ID = {"APPLE_ID": "someone@example.com", "APPLE_PASSWORD": "abcd-efgh-ijkl-mnop",
                "APPLE_TEAM_ID": package.MAC_TEAM}
    IDENTITY = f"Developer ID Application: DevSolux ({package.MAC_TEAM})"
    SHA1 = "0123456789ABCDEF0123456789ABCDEF01234567"

    def test_empty_credentials_fall_back(self):
        for system in ("Darwin", "Windows", "Linux"):
            self.assertIsNone(package.signing_credentials(system, {}))
            for empty in ("", " \n"):
                environ = {name: empty for name in package.SIGNING_VARIABLES}
                self.assertIsNone(package.signing_credentials(system, environ))
        # Apple notarizes only an app signed with the certificate: the Apple ID alone goes unused.
        self.assertIsNone(package.signing_credentials("Darwin", self.APPLE_ID))
        # Linux packages have no operating-system signature, whatever is set.
        self.assertIsNone(package.signing_credentials("Linux", {**self.CERTIFICATE, **self.APPLE_ID}))

    def test_partly_set_credentials_are_refused(self):
        for system, environ, missing in (
            ("Darwin", {"APPLE_CERTIFICATE": "cert"}, "APPLE_CERTIFICATE_PASSWORD"),
            ("Darwin", {"APPLE_CERTIFICATE_PASSWORD": "password", **self.APPLE_ID}, "APPLE_CERTIFICATE"),
            ("Darwin", {**self.CERTIFICATE, **self.APPLE_ID, "APPLE_PASSWORD": " "}, "APPLE_PASSWORD"),
            ("Darwin", {**self.CERTIFICATE, "APPLE_ID": "someone@example.com"}, "APPLE_TEAM_ID"),
            ("Darwin", {"APPLE_ID": "someone@example.com"}, "APPLE_TEAM_ID"),
            ("Windows", {"WINDOWS_CERTIFICATE_PASSWORD": "password"}, "WINDOWS_CERTIFICATE"),
        ):
            with self.subTest(environ=sorted(environ)), self.assertRaisesRegex(ValueError, missing):
                package.signing_credentials(system, environ)

    def test_complete_credentials_are_this_platforms_only(self):
        # The certificate signs on its own; the Apple ID is there only when it can notarize.
        certificate = package.signing_credentials("Darwin", {
            "APPLE_CERTIFICATE": "cert\n", "APPLE_CERTIFICATE_PASSWORD": " pass word ", "WINDOWS_CERTIFICATE": "pfx"})
        self.assertEqual(certificate, {"APPLE_CERTIFICATE": "cert",
                                       "APPLE_CERTIFICATE_PASSWORD": " pass word "})  # byte for byte
        self.assertEqual(package.signing_credentials("Darwin", {**self.CERTIFICATE, **self.APPLE_ID}),
                         {**self.CERTIFICATE, **self.APPLE_ID})
        windows = package.signing_credentials("Windows", {
            **self.CERTIFICATE, "WINDOWS_CERTIFICATE": "pfx\n", "WINDOWS_CERTIFICATE_PASSWORD": "password"})
        self.assertEqual(windows, {"WINDOWS_CERTIFICATE": "pfx", "WINDOWS_CERTIFICATE_PASSWORD": "password"})

    def test_the_developer_id_identity_is_found_in_the_keychain(self):
        listing = (f'  1) {self.SHA1} "{self.IDENTITY}"\n'
                   '     1 valid identities found\n')
        self.assertEqual(package.developer_id_identity(listing), self.SHA1)
        two = listing.replace("     1 valid identities found",
                              f'  2) FEDCBA9876543210FEDCBA9876543210FEDCBA98 "{self.IDENTITY}"\n'
                              "     2 valid identities found")
        for refused, reason in ((two, "exactly one"), ("     0 valid identities found\n", "exactly one"),
                                (f'  1) {self.SHA1} "Apple Development: DevSolux ({package.MAC_TEAM})"\n', "exactly one"),
                                (listing.replace(package.MAC_TEAM, "ABCDE12345"), "another team")):
            with self.subTest(listing=refused), self.assertRaisesRegex(ValueError, reason):
                package.developer_id_identity(refused)

    @unittest.skipUnless(sys.platform == "darwin", "macOS packaging")
    def test_app_and_disk_image_are_each_notarized_and_stapled_only_with_an_apple_id(self):
        # Stand-ins for Apple's tools: they show the order and refuse nothing.
        commands = []

        def record(*args, **options):
            commands.append(" ".join([Path(str(args[0])).name, *(Path(str(arg)).name for arg in args[1:])]))
            return '{"id": "2efe2717-52ef-43a5-96dc-0797e4ca1041", "status": "Accepted"}' if options.get("capture") else ""

        with tempfile.TemporaryDirectory(prefix="huda-notary-fixture-") as temporary, \
                mock.patch.multiple(package, run=record, run_private=record):
            app, dmg = Path(temporary) / "Huda.app", Path(temporary) / "Huda.dmg"
            package.notarize_app(app, self.APPLE_ID)
            package.sign_dmg(dmg, self.SHA1, Path("keychain"), self.APPLE_ID)
            notarized = [command.split()[:4] for command in commands]
            commands.clear()
            package.sign_dmg(dmg, self.SHA1, Path("keychain"), self.CERTIFICATE)
        self.assertEqual(notarized, [
            ["ditto", "-c", "-k", "--keepParent"], ["xcrun", "notarytool", "submit", "Huda.zip"],
            ["xcrun", "stapler", "staple", "Huda.app"], ["xcrun", "stapler", "validate", "Huda.app"],
            ["spctl", "--assess", "--type", "execute"],
            ["codesign", "--force", "--timestamp", "--sign"], ["codesign", "--verify", "--strict", "Huda.dmg"],
            ["xcrun", "notarytool", "submit", "Huda.dmg"],
            ["xcrun", "stapler", "staple", "Huda.dmg"], ["xcrun", "stapler", "validate", "Huda.dmg"]])
        self.assertFalse([command for command in commands if command.startswith("xcrun")])

    def test_a_failing_command_with_a_credential_does_not_show_it(self):
        secret = "s3cret-value"
        with self.assertRaises(ValueError) as failed:
            package.run_private(sys.executable, "-c", "import sys; sys.exit(3)", secret)
        self.assertIn("exit status 3", str(failed.exception))
        self.assertNotIn(secret, str(failed.exception))
        with self.assertRaises(ValueError) as slow:
            package.run_private(sys.executable, "-c", "import time; time.sleep(10)", secret, timeout=1)
        self.assertIn("timed out", str(slow.exception))
        self.assertNotIn(secret, str(slow.exception))
        self.assertIsNone(slow.exception.__cause__)
        self.assertTrue(slow.exception.__suppress_context__)

    def test_notarization_answer(self):
        answer = '{"id": "2efe2717-52ef-43a5-96dc-0797e4ca1041", "status": "Invalid", "message": "Processing complete"}'
        self.assertEqual(package.notary_submission(answer)["status"], "Invalid")
        self.assertEqual(package.notary_submission("Error: HTTP status code: 401"), {})
        self.assertEqual(package.notary_submission("[]"), {})

    def test_windows_certificate_import_and_inno_sign_tool(self):
        self.assertEqual(package.imported_certificates(f"{self.SHA1} True\r\nFEDCBA9876543210FEDCBA9876543210FEDCBA98 False\r\n"),
                         [(self.SHA1, True), ("FEDCBA9876543210FEDCBA9876543210FEDCBA98", False)])
        with self.assertRaises(ValueError):
            package.imported_certificates("Cert:\\CurrentUser\\My; Remove-Item True\n")
        signtool = Path(r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\signtool.exe")
        tool = package.inno_sign_tool(signtool, self.SHA1)
        self.assertEqual(tool, f"$q{signtool}$q sign /sha1 {self.SHA1} /s My /fd SHA256 "
                               f"/tr {package.WINDOWS_TIMESTAMP_URL} /td SHA256 /d Huda $f")
        iss = (ROOT / "packaging/windows/Huda.iss").read_text(encoding="utf-8")
        self.assertIn("\n#ifdef SignTool\nSignTool={#SignTool}\n#endif\n", iss)


class PackageLayoutTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="huda-package-fixture-")
        self.base = Path(self.temp.name)
        self.root = self.base / "source"
        self.root.mkdir()
        shutil.copyfile(ROOT / "Cargo.toml", self.root / "Cargo.toml")
        shutil.copyfile(ROOT / "LICENSE", self.root / "LICENSE")
        shutil.copyfile(ROOT / "NOTICE.md", self.root / "NOTICE.md")
        # Isolated fixture only: not a Rust dependency resolution, never included in delivery.
        (self.root / "Cargo.lock").write_text("# SYNTHETIC PACKAGE-LAYOUT TEST FIXTURE ONLY\n")
        shutil.copytree(ROOT / "assets/icons", self.root / "assets/icons")
        shutil.copytree(ROOT / "packaging/linux", self.root / "packaging/linux")
        self.binaries = self.base / "binaries"
        self.binaries.mkdir()

    def tearDown(self):
        self.temp.cleanup()

    def binaries_for(self, target):
        suffix = ".exe" if "windows" in target else ""
        for name in ("huda", "huda-desktop"):
            (self.binaries / (name + suffix)).write_bytes(binary_fixture(target))

    def test_mac_bundle_identity_and_sibling_helper(self):
        target = "aarch64-apple-darwin"
        self.binaries_for(target)
        app = package.stage_mac(self.base / "stage", self.binaries, target, self.root)
        with (app / "Contents/Info.plist").open("rb") as stream:
            info = plistlib.load(stream)
        self.assertEqual(info["CFBundleIdentifier"], "com.devsolux.huda")
        self.assertEqual(info["CFBundleShortVersionString"], "1.4.0")
        self.assertEqual(info["CFBundleExecutable"], "huda-desktop")
        self.assertTrue((app / "Contents/MacOS/huda").is_file())
        self.assertTrue((app / "Contents/Resources/huda.icns").is_file())
        self.assertNotIn("LSUIElement", info)  # ordinary recoverable desktop, not hidden-only agent
        self.assertEqual(info["NSHumanReadableCopyright"], "Copyright (c) DevSolux (www.devsolux.com)")

    @unittest.skipIf(sys.platform == "win32", "made on macOS; tar and its links need Unix")
    def test_the_package_for_soluxhub_holds_only_the_app(self):
        target = "aarch64-apple-darwin"
        self.binaries_for(target)
        app = package.stage_mac(self.base / "stage", self.binaries, target, self.root)
        (self.base / "stage" / "neighbour").write_text("not part of the package", encoding="utf-8")
        if sys.platform == "darwin":  # an attribute that tar would keep in a hidden ._ file
            subprocess.run(["xattr", "-w", "com.devsolux.test", "value", str(app / "Contents/Info.plist")], check=True)
        output = self.base / "Huda.app.tar.gz"
        package.mac_package(app, output)
        with tarfile.open(output) as archive:
            names = archive.getnames()
        self.assertEqual({name.split("/")[0] for name in names}, {"Huda.app"})
        self.assertIn("Huda.app/Contents/MacOS/huda", names)
        self.assertFalse([name for name in names if Path(name).name.startswith("._")])
        self.assertEqual(set(package.MAC_PACKAGE_ARCH), {name for name in package.TARGETS if "apple" in name})

    def test_every_copy_of_the_copyright_names_the_holder_in_license(self):
        line = package.copyright_line(ROOT)
        self.assertIn(f'COPYRIGHT: &str = "{line}"', (ROOT / "src/lib.rs").read_text(encoding="utf-8"))
        # rustfmt may wrap the call, so line breaks and indentation don't count.
        build = " ".join((ROOT / "build.rs").read_text(encoding="utf-8").split())
        self.assertIn(f'"LegalCopyright", "{line}"', build)

    def test_development_bundle_has_the_product_identity_and_replaces_only_itself(self):
        target = "aarch64-apple-darwin"
        debug = self.root / "target" / target / "debug"
        debug.mkdir(parents=True)
        for name in ("huda", "huda-desktop"):
            (debug / name).write_bytes(binary_fixture(target))
        sibling = debug / "keep-me"
        sibling.write_text("other build output", encoding="utf-8")
        first = package.dev_app(target, self.root, sign=False, target_dir=self.root / "target")
        (first / "Contents/stale").write_text("from an earlier run", encoding="utf-8")
        app = package.dev_app(target, self.root, sign=False, target_dir=self.root / "target")
        self.assertEqual(app, debug / "Huda.app")
        with (app / "Contents/Info.plist").open("rb") as stream:
            info = plistlib.load(stream)
        self.assertEqual((info["CFBundleName"], info["CFBundleIdentifier"]), ("Huda", "com.devsolux.huda"))
        self.assertTrue((app / "Contents/MacOS/huda").is_file())
        self.assertFalse((app / "Contents/stale").exists())
        self.assertTrue(sibling.is_file())
        self.assertFalse(any(path.name.startswith(".huda-dev-") for path in debug.iterdir()))
        self.assertFalse((self.root / "dist").exists())

    def test_intel_bundle_uses_intel_inputs(self):
        target = "x86_64-apple-darwin"
        self.binaries_for(target)
        app = package.stage_mac(self.base / "intel", self.binaries, target, self.root)
        package.check_binary(app / "Contents/MacOS/huda", target)

    def test_windows_portable_layout(self):
        target = "x86_64-pc-windows-msvc"
        self.binaries_for(target)
        app = package.stage_windows(self.base / "windows", self.binaries, target, self.root)
        archive = self.base / "portable.zip"
        package.windows_zip(app, archive)
        with zipfile.ZipFile(archive) as contents:
            self.assertIsNone(contents.testzip())
            self.assertIn("Huda/huda.exe", contents.namelist())
            self.assertIn("Huda/huda-desktop.exe", contents.namelist())
            self.assertIn("Huda/huda.ico", contents.namelist())
            info = json.loads(contents.read("Huda/build-info.json"))
            self.assertFalse(info["signed_release"])
            self.assertFalse(info["notarized"])

    def test_build_info_records_the_operating_system_signature(self):
        target = "aarch64-apple-darwin"
        self.binaries_for(target)
        for kind, signed, notarized in (("ad-hoc", False, False), ("developer-id", True, True)):
            app = package.stage_mac(self.base / kind, self.binaries, target, self.root,
                                    signed=signed, notarized=notarized)
            info = json.loads((app / "Contents/Resources/build-info.json").read_text(encoding="utf-8"))
            self.assertEqual((info["signed_release"], info["notarized"]), (signed, notarized))
            self.assertEqual(info["qualification"], "unqualified-source-candidate")
        target = "x86_64-pc-windows-msvc"
        self.binaries_for(target)
        app = package.stage_windows(self.base / "authenticode", self.binaries, target, self.root, signed=True)
        info = json.loads((app / "build-info.json").read_text(encoding="utf-8"))
        self.assertEqual((info["signed_release"], info["notarized"]), (True, False))

    def test_collected_binaries_are_the_checked_release_pair(self):
        target = "x86_64-pc-windows-msvc"
        release = self.root / "target" / target / "release"
        release.mkdir(parents=True)
        for name in ("huda.exe", "huda-desktop.exe"):
            (release / name).write_bytes(binary_fixture(target))
        (release / "huda.pdb").write_text("debug information", encoding="utf-8")
        collected = self.base / "collected"
        copied = package.collect_binaries(target, collected, self.root, target_dir=self.root / "target")
        self.assertEqual([path.name for path in copied], ["huda.exe", "huda-desktop.exe"])
        self.assertEqual(sorted(path.name for path in collected.iterdir()), ["huda-desktop.exe", "huda.exe"])
        with self.assertRaisesRegex(ValueError, "nothing was overwritten"):
            package.collect_binaries(target, collected, self.root, target_dir=self.root / "target")
        (release / "huda.exe").write_bytes(binary_fixture("x86_64-unknown-linux-gnu"))
        with self.assertRaisesRegex(ValueError, "Wrong executable format"):
            package.collect_binaries(target, self.base / "other", self.root, target_dir=self.root / "target")
        self.assertFalse((self.base / "other").exists())

    @unittest.skipIf(sys.platform == "win32", "Linux package symlinks require native Unix")
    def test_linux_layout_has_no_profile_or_autostart_hooks(self):
        target = "x86_64-unknown-linux-gnu"
        self.binaries_for(target)
        stage = package.stage_linux(self.base / "linux", self.binaries, target, self.root)
        self.assertTrue((stage / "usr/bin/huda").is_symlink())
        self.assertEqual(os.readlink(stage / "usr/bin/huda"), "../lib/huda/huda")
        self.assertEqual((stage / "usr/bin/huda").resolve(), (stage / "usr/lib/huda/huda").resolve())
        self.assertTrue((stage / "usr/share/applications/com.devsolux.huda.desktop").is_file())
        self.assertFalse((stage / "DEBIAN/postinst").exists())
        self.assertFalse((stage / "DEBIAN/postrm").exists())
        self.assertFalse(list(stage.rglob("*.db")))
        self.assertNotIn("autostart", " ".join(str(p.relative_to(stage)) for p in stage.rglob("*")))

    def test_wrong_architecture_is_rejected(self):
        target = "aarch64-apple-darwin"
        self.binaries_for(target)
        with self.assertRaises(ValueError):
            package.check_binary(self.binaries / "huda", "x86_64-apple-darwin")
        with self.assertRaises(ValueError):
            package.check_binary(self.binaries / "huda", "x86_64-unknown-linux-gnu")

    def test_missing_helper_is_rejected(self):
        target = "aarch64-apple-darwin"
        self.binaries_for(target)
        (self.binaries / "huda").unlink()
        with self.assertRaises(ValueError):
            package.stage_mac(self.base / "missing", self.binaries, target, self.root)

    def test_missing_real_lock_cannot_be_ignored_by_packager(self):
        (self.root / "Cargo.lock").unlink()
        with self.assertRaisesRegex(ValueError, "Cargo.lock"):
            package.legal_and_build_info(self.base / "info", "aarch64-apple-darwin", self.root)


if __name__ == "__main__":
    unittest.main(verbosity=2)
