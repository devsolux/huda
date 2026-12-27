#!/usr/bin/env python3
"""Offline icon/packaging/script regressions; stdlib only. NOT a Rust/native build test.

Package tests deliberately use minimal synthetic executable HEADER fixtures in a
new temporary directory. They test layout/identity/architecture rejection, never
claim these fixtures are compiled programs or real installable release artifacts.
scripts/test_release.py tests the release scripts and the workflow.
"""

import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import unittest

import package_desktop as package

ROOT = Path(__file__).resolve().parents[1]


def binary_fixture(target: str) -> bytes:
    data = bytearray(256)
    arm = package.TARGETS[target].triple.startswith("aarch64")
    if target.startswith("macos"):
        data[:4] = b"\xcf\xfa\xed\xfe"
        struct.pack_into("<I", data, 4, 0x0100000C if arm else 0x01000007)
    elif target.startswith("linux"):
        data[:6] = b"\x7fELF\x02\x01"
        struct.pack_into("<H", data, 18, 183 if arm else 62)
    else:
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 0x3C, 128)
        data[128:134] = b"PE\0\0" + struct.pack("<H", 0xAA64 if arm else 0x8664)
    return bytes(data)


class DesktopSourceTests(unittest.TestCase):
    def test_product_identity(self):
        info = package.metadata()
        self.assertEqual((info["name"], info["id"]), ("Huda", "com.devsolux.huda"))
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

    def test_headless_feature_does_not_require_desktop(self):
        import tomllib
        data = tomllib.loads((ROOT / "Cargo.toml").read_text())
        self.assertNotIn("desktop", data["features"]["default"])
        self.assertTrue(data["dependencies"]["auto-launch"]["optional"])
        self.assertTrue(data["dependencies"]["tray-icon"]["optional"])
        self.assertEqual(data["dependencies"]["auto-launch"]["version"], "=0.6.1")
        self.assertEqual(data["dependencies"]["tray-icon"]["version"], "=0.29.0")
        for name, version in {"sys-locale": "0.3.2", "icu_locale_core": "2.4.0", "icu_plurals": "2.4.0",
                              "icu_decimal": "2.4.0", "unicode-bidi": "0.3.18"}.items():
            self.assertTrue(data["dependencies"][name]["optional"], name)
            self.assertEqual(data["dependencies"][name]["version"], f"={version}")
            self.assertIn(f"dep:{name}", data["features"]["desktop"])
        # Only the build and the tests read Markdown, never the app.
        parser = data["build-dependencies"]["pulldown-cmark"]
        self.assertTrue(parser["optional"])
        self.assertEqual(parser["version"], "=0.13.6")
        self.assertEqual(data["dev-dependencies"]["pulldown-cmark"]["version"], parser["version"])
        self.assertIn("dep:pulldown-cmark", data["features"]["desktop"])
        self.assertNotIn("pulldown-cmark", data["dependencies"])

    def test_the_arabic_font_is_the_one_the_notice_names(self):
        digest = hashlib.sha256((ROOT / "assets/fonts/NotoSansArabic.ttf").read_bytes()).hexdigest()
        notice = (ROOT / "NOTICE.md").read_text(encoding="utf-8")
        self.assertIn(digest, notice)
        self.assertIn("SIL OPEN FONT LICENSE", (ROOT / package.FONT_LICENSE).read_text(encoding="utf-8"))

    def test_the_menu_entry_speaks_every_language_of_the_desktop(self):
        entry = (ROOT / "packaging/linux/com.devsolux.huda.desktop").read_text(encoding="utf-8")
        self.assertEqual(package.languages(), ["en", "ar", "de", "es", "fr", "tr"])
        for language in package.languages()[1:]:
            self.assertIn(f"\nComment[{language}]=", entry)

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
        shutil.copytree(ROOT / "assets/fonts", self.root / "assets/fonts")
        shutil.copytree(ROOT / "desktop/i18n", self.root / "desktop/i18n")
        self.binaries = self.base / "binaries"
        self.binaries.mkdir()

    def tearDown(self):
        self.temp.cleanup()

    def binaries_for(self, target):
        for name in package.program_names(target):
            (self.binaries / name).write_bytes(binary_fixture(target))

    def test_mac_bundle_identity_and_sibling_helper(self):
        target = "macos-aarch64"
        self.binaries_for(target)
        app = package.stage_mac(self.base / "stage", self.binaries, target, self.root)
        with (app / "Contents/Info.plist").open("rb") as stream:
            info = plistlib.load(stream)
        self.assertEqual(info["CFBundleIdentifier"], "com.devsolux.huda")
        self.assertEqual(info["CFBundleShortVersionString"], package.metadata()["version"])
        self.assertEqual(info["CFBundleExecutable"], "huda-desktop")
        self.assertEqual(info["CFBundleDevelopmentRegion"], "en")
        self.assertEqual(info["CFBundleLocalizations"], ["en", "ar", "de", "es", "fr", "tr"])
        self.assertTrue((app / "Contents/MacOS/huda").is_file())
        self.assertTrue((app / "Contents/Resources/huda.icns").is_file())
        self.assertNotIn("LSUIElement", info)  # ordinary recoverable desktop, not hidden-only agent
        self.assertEqual(info["NSHumanReadableCopyright"], "Copyright (c) DevSolux (www.devsolux.com)")

    @unittest.skipIf(sys.platform == "win32", "made on macOS; tar and its links need Unix")
    def test_the_package_for_soluxhub_holds_only_the_app(self):
        target = "macos-aarch64"
        self.binaries_for(target)
        app = package.stage_mac(self.base / "stage", self.binaries, target, self.root)
        (self.base / "stage" / "neighbour").write_text("not part of the package", encoding="utf-8")
        if sys.platform == "darwin":  # an attribute that tar would keep in a hidden ._ file
            subprocess.run(["xattr", "-w", "com.devsolux.test", "value", str(app / "Contents/Info.plist")], check=True)
        output = self.base / "Huda.app.tar.gz"
        package.mac_archive(app, output)
        with tarfile.open(output) as archive:
            names = archive.getnames()
        self.assertEqual({name.split("/")[0] for name in names}, {"Huda.app"})
        self.assertIn("Huda.app/Contents/MacOS/huda", names)
        self.assertFalse([name for name in names if Path(name).name.startswith("._")])

    def test_every_copy_of_the_copyright_names_the_holder_in_license(self):
        line = package.copyright_line(ROOT)
        self.assertIn(f'COPYRIGHT: &str = "{line}"', (ROOT / "src/lib.rs").read_text(encoding="utf-8"))
        # rustfmt may wrap the call, so line breaks and indentation don't count.
        build = " ".join((ROOT / "build.rs").read_text(encoding="utf-8").split())
        self.assertIn(f'"LegalCopyright", "{line}"', build)

    def test_development_bundle_has_the_product_identity_and_replaces_only_itself(self):
        target = "macos-aarch64"
        debug = self.root / "target/aarch64-apple-darwin/debug"
        debug.mkdir(parents=True)
        for name in ("huda", "huda-desktop"):
            (debug / name).write_bytes(binary_fixture(target))
        sibling = debug / "keep-me"
        sibling.write_text("other build output", encoding="utf-8")
        first = package.local_app(target, self.root, sign=False, target_dir=self.root / "target")
        (first / "Contents/stale").write_text("from an earlier run", encoding="utf-8")
        app = package.local_app(target, self.root, sign=False, target_dir=self.root / "target")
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
        target = "macos-x86_64"
        self.binaries_for(target)
        app = package.stage_mac(self.base / "intel", self.binaries, target, self.root)
        package.check_binary(app / "Contents/MacOS/huda", target)

    def test_windows_layout(self):
        for target in ("windows-x64", "windows-arm64"):
            self.binaries_for(target)
            app = package.stage_windows(self.base / target, self.binaries, target, self.root)
            self.assertEqual(sorted(path.name for path in app.iterdir()), [
                "Cargo.lock", "LICENSE", "NOTICE.md", "build-info.json", "huda-desktop.exe", "huda.exe", "huda.ico"])
            info = json.loads((app / "build-info.json").read_text(encoding="utf-8"))
            self.assertEqual((info["target"], info["signed_release"], info["notarized"]), (target, False, False))

    def test_build_info_records_the_operating_system_signature(self):
        target = "macos-aarch64"
        self.binaries_for(target)
        for signing, expected in (("ad-hoc", (False, False)), ("developer-id", (True, False)),
                                  ("apple-id", (True, True)), ("api-key", (True, True))):
            app = package.stage_mac(self.base / signing, self.binaries, target, self.root, signing=signing)
            info = json.loads((app / "Contents/Resources/build-info.json").read_text(encoding="utf-8"))
            self.assertEqual((info["signed_release"], info["notarized"]), expected)
        self.binaries_for("windows-x64")
        app = package.stage_windows(self.base / "authenticode", self.binaries, "windows-x64", self.root, signed=True)
        info = json.loads((app / "build-info.json").read_text(encoding="utf-8"))
        self.assertEqual((info["signed_release"], info["notarized"]), (True, False))

    def test_appimage_layout_has_no_profile_autostart_or_update_information(self):
        target = "linux-x86_64"
        self.binaries_for(target)
        stage = package.stage_linux(self.base / "linux", self.binaries, target, self.root, libraries={})
        files = sorted(path.relative_to(stage).as_posix() for path in stage.rglob("*") if not path.is_dir())
        self.assertEqual(files, [
            ".DirIcon", "AppRun", "com.devsolux.huda.desktop", "com.devsolux.huda.png",
            "usr/bin/huda", "usr/bin/huda-desktop", "usr/share/doc/huda/Cargo.lock",
            "usr/share/doc/huda/LICENSE", "usr/share/doc/huda/NOTICE.md",
            "usr/share/doc/huda/NotoSansArabic-OFL.txt", "usr/share/doc/huda/build-info.json"])
        self.assertTrue(os.access(stage / "AppRun", os.X_OK))
        entry = (stage / "com.devsolux.huda.desktop").read_text(encoding="utf-8")
        self.assertIn("\nStartupWMClass=com.devsolux.huda\n", entry)
        self.assertNotIn("UpdateInformation", entry)

    def test_glibc_and_drivers_stay_with_the_system(self):
        for name in ("libc.so.6", "libm.so.6", "libpthread.so.0", "ld-linux-aarch64.so.1", "linux-vdso.so.1"):
            self.assertTrue(package.GLIBC.fullmatch(name), name)
        for name in ("libcap.so.2", "libxcb.so.1", "libgcc_s.so.1"):
            self.assertFalse(package.GLIBC.fullmatch(name), name)
        self.assertFalse([name for name in package.OPENED_LIBRARIES if name.startswith(("libGL", "libEGL"))])

    @unittest.skipIf(sys.platform == "win32", "AppRun is a shell script")
    def test_the_appimage_starts_the_desktop_or_the_command_line_program(self):
        root = self.base / "AppDir"
        (root / "usr/bin").mkdir(parents=True)
        (root / "usr/lib/libhuda-test.so.0").mkdir(parents=True)
        shutil.copy(ROOT / "packaging/linux/AppRun", root / "AppRun")
        for name in ("huda", "huda-desktop"):
            program = root / "usr/bin" / name
            program.write_text(f'#!/bin/sh\necho "{name}|$*|${{LD_LIBRARY_PATH-unset}}|${{XKB_CONFIG_ROOT-unset}}"\n', encoding="utf-8")
            program.chmod(0o755)
        environment = {name: value for name, value in os.environ.items()
                       if name not in {"LD_LIBRARY_PATH", "XKB_CONFIG_ROOT"}}
        for arguments, name in (([], "huda-desktop"), (["--background"], "huda-desktop"), (["--version"], "huda"),
                                (["mcp", "stdio"], "huda")):
            printed = subprocess.run([str(root / "AppRun"), *arguments], capture_output=True, text=True, check=True,
                                     env=environment, timeout=20).stdout.strip()
            # Only Linux's loader names a library that the system does not have.
            libraries = str(root.resolve() / "usr/lib/libhuda-test.so.0") if sys.platform == "linux" else "unset"
            layouts = "unset" if Path("/usr/share/X11/xkb").is_dir() else str(root.resolve() / "usr/share/X11/xkb")
            self.assertEqual(printed, f"{name}|{' '.join(arguments)}|{libraries}|{layouts}")

    def test_wrong_architecture_is_rejected(self):
        target = "macos-aarch64"
        self.binaries_for(target)
        with self.assertRaises(ValueError):
            package.check_binary(self.binaries / "huda", "macos-x86_64")
        with self.assertRaises(ValueError):
            package.check_binary(self.binaries / "huda", "linux-x86_64")

    def test_missing_helper_is_rejected(self):
        target = "macos-aarch64"
        self.binaries_for(target)
        (self.binaries / "huda").unlink()
        with self.assertRaises(ValueError):
            package.stage_mac(self.base / "missing", self.binaries, target, self.root)

    def test_missing_real_lock_cannot_be_ignored_by_packager(self):
        (self.root / "Cargo.lock").unlink()
        with self.assertRaisesRegex(ValueError, "Cargo.lock"):
            package.legal_and_build_info(self.base / "info", "macos-aarch64", self.root)

    def test_a_universal_program_is_rejected(self):
        universal = self.base / "huda"
        universal.write_bytes(b"\xca\xfe\xba\xbe" + bytes(252))
        with self.assertRaisesRegex(ValueError, "Wrong executable format"):
            package.check_binary(universal, "macos-aarch64")


if __name__ == "__main__":
    unittest.main(verbosity=2)
