#!/usr/bin/env python3
"""Tests of the release scripts and of the release workflow. Standard library only.

Nothing here signs, uploads or asks a service. Small programs stand in for git's remote, gh,
cosign, Inno Setup and Apple's tools, and invented values for the secrets. The shell steps of the
workflow are taken out of release.yml and run as they are. Those need GNU tools and run on Linux
(scripts/linux.sh check); the ones for Apple's tools run on macOS.
"""

import base64
import contextlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from unittest import mock

import check_package
import package_desktop as package
import release
import release_files
from test_desktop_assets import binary_fixture

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
VERSION = package.metadata()["version"]
NEXT = "9.8.7"


def job(name: str) -> str:
    return re.split(r"\n  (?=\S)", WORKFLOW.split(f"\n  {name}:", 1)[1], maxsplit=1)[0]


def steps(name: str) -> list[str]:
    return re.split(r"\n      - ", job(name).split("\n    steps:", 1)[1])[1:]


def step(job_name: str, title: str) -> str:
    [found] = [text for text in steps(job_name) if text.startswith(f"name: {title}\n")]
    return found


def shell(text: str) -> str:
    """The script of a step, as GitHub gives it to bash."""
    block = text.split("\n        run: ", 1)[1]
    return textwrap.dedent(block.removeprefix("|\n")) if block.startswith("|\n") else block


class Sandbox(unittest.TestCase):
    """A temporary folder, and a folder for stand-ins that comes first on PATH."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="huda-release-test-")
        self.addCleanup(temporary.cleanup)
        self.base = Path(temporary.name).resolve()
        self.bin = self.base / "bin"
        self.bin.mkdir()
        self.log = self.base / "calls.jsonl"
        self.log.touch()
        self.environment = {"PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}", "FAKE_LOG": str(self.log)}
        patch = mock.patch.dict(os.environ, self.environment)
        patch.start()
        self.addCleanup(patch.stop)

    def stand_in(self, name: str, code: str) -> None:
        """A program that records how it is called and then runs `code`."""
        path = self.bin / name
        path.write_text(f"#!{sys.executable} -IS\n" + textwrap.dedent("""\
            import json, os, pathlib, sys
            args = sys.argv[1:]
            given = sys.stdin.read() if args[:1] == ["-i"] else ""
            with open(os.environ["FAKE_LOG"], "a", encoding="utf-8") as log:
                log.write(json.dumps([pathlib.Path(sys.argv[0]).name, *args, *([given] if given else [])]) + "\\n")
            """) + textwrap.dedent(code), encoding="utf-8")
        path.chmod(0o755)

    def calls(self) -> list[list[str]]:
        return [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]


class FileSetTests(Sandbox):
    def folder(self, names) -> Path:
        folder = Path(tempfile.mkdtemp(dir=self.base))
        for name in names:
            (folder / name).write_text(name, encoding="utf-8")
        return folder

    def test_the_names_are_those_soluxhub_asks_for(self):
        self.assertEqual(release_files.all_packages("1.0.0"), [
            "Huda-1.0.0-linux-aarch64.AppImage", "Huda-1.0.0-linux-x86_64.AppImage",
            "Huda-1.0.0-macos-aarch64.app.tar.gz", "Huda-1.0.0-macos-aarch64.dmg",
            "Huda-1.0.0-macos-x86_64.app.tar.gz", "Huda-1.0.0-macos-x86_64.dmg",
            "Huda-1.0.0-windows-arm64.exe", "Huda-1.0.0-windows-x64.exe"])
        self.assertEqual(len(release_files.release_names("1.0.0")), 18)
        self.assertEqual(set(release_files.TARGET_FILES), set(package.TARGETS))

    def test_only_a_complete_folder_is_accepted(self):
        packages = release_files.all_packages(NEXT)
        release_files.require_exactly(self.folder(packages), packages)
        wrong = {
            "missing": packages[1:],
            "additional": [*packages, f"Huda-{NEXT}-linux-x86_64.deb"],
            "updater file": [*packages, "latest.json"],
            "wrong name": [*packages[1:], f"huda-{NEXT}-linux-aarch64.AppImage"],
            "other version": [*packages[1:], "Huda-9.8.6-linux-aarch64.AppImage"],
        }
        for reason, names in wrong.items():
            with self.subTest(reason), self.assertRaises(ValueError):
                release_files.require_exactly(self.folder(names), packages)
        empty = self.folder(packages)
        (empty / packages[0]).write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "empty"):
            release_files.require_exactly(empty, packages)
        nested = self.folder(packages[1:])
        (nested / packages[0]).mkdir()
        with self.assertRaisesRegex(ValueError, "not a regular file"):
            release_files.require_exactly(nested, packages)

    def test_the_command_the_workflow_uses_writes_the_checksums(self):
        folder = self.folder(release_files.all_packages(NEXT))
        command = [sys.executable, str(ROOT / "scripts/release_files.py")]
        subprocess.run([*command, "list", NEXT, str(folder)], check=True, capture_output=True, timeout=60)
        lines = (folder / "SHA256SUMS").read_bytes().decode().splitlines()
        self.assertEqual([line[66:] for line in lines], release_files.all_packages(NEXT))
        self.assertRegex(lines[0], r"^[0-9a-f]{64}  Huda-")
        # The list itself is now an additional file, and a published release also needs the bundles.
        for mode in ("list", "signed"):
            refused = subprocess.run([*command, mode, NEXT, str(folder)], check=False, capture_output=True, timeout=60)
            self.assertEqual(refused.returncode, 1)
        for name in release_files.release_names(NEXT):
            if name.endswith(".sigstore.json"):
                (folder / name).write_text("{}", encoding="utf-8")
        subprocess.run([*command, "signed", NEXT, str(folder)], check=True, timeout=60)


class RepositoryTests(Sandbox):
    """The version, the changelog and the tag, in a small repository with a remote of its own."""

    def setUp(self):
        super().setUp()
        self.root = self.base / "huda"
        for name in ("Cargo.toml", "Cargo.lock", "packaging/windows/app.manifest", "assets/models/MANIFEST.json"):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, self.root / name)
        self.set_version(NEXT)
        (self.root / "CHANGELOG.md").write_text(
            f"# Changelog\n\n## [Unreleased]\n\n- Later.\n\n## [{NEXT}] - 2026-12-24\n\n### Added\n\n- News.\n\n"
            "## [9.8.6] - 2026-12-01\n\n- Old.\n",
            encoding="utf-8")
        self.origin = self.base / "origin.git"
        subprocess.run(["git", "init", "--quiet", "--bare", str(self.origin)], check=True, timeout=60)
        self.git("init", "--quiet", "--initial-branch", "main")
        self.git("remote", "add", "origin", str(self.origin))
        self.commit("release: next")
        self.git("push", "--quiet", "origin", "main")

    def set_version(self, version: str) -> None:
        for name in release.versions(self.root):
            path = self.root / name
            text = path.read_text(encoding="utf-8")
            old = release.versions(self.root)[name]
            for before in (f'name = "huda"\nversion = "{old}"', f'assemblyIdentity version="{old}.0"',
                           f'"product_version": "{old}"'):
                text = text.replace(before, before.replace(old, version))
            path.write_text(text, encoding="utf-8")

    def git(self, *args: str) -> str:
        identity = ("-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgSign=false",
                    "-c", "core.hooksPath=/dev/null")
        return subprocess.run(["git", "-C", str(self.root), *identity, *args], check=True, capture_output=True,
                              text=True, timeout=60).stdout.strip()

    def commit(self, message: str) -> str:
        self.git("add", "--all")
        self.git("commit", "--quiet", "--allow-empty", "-m", message)
        return self.git("rev-parse", "HEAD")

    def quietly(self, call, *args):
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            call(self.root, *args)
        return printed.getvalue()

    def test_every_file_that_repeats_the_version_has_to_agree(self):
        self.assertEqual(release.one_version(self.root), NEXT)
        for name in ("Cargo.lock", "packaging/windows/app.manifest", "assets/models/MANIFEST.json"):
            path = self.root / name
            text = path.read_text(encoding="utf-8")
            path.write_text(text.replace(NEXT, "9.8.6"), encoding="utf-8")
            with self.subTest(name), self.assertRaisesRegex(release.Refused, f"{name} has 9.8.6"):
                release.one_version(self.root)
            path.write_text(text, encoding="utf-8")
        # The repository itself.
        self.assertEqual(release.one_version(), VERSION)

    def test_only_a_plain_version_is_released(self):
        for version in ("1.0", "1.0.0-rc.1", "01.0.0", "1.0.0.0", "1.0.0+1", "next"):
            with self.subTest(version), self.assertRaises(release.Refused):
                release.number(version)

    def test_the_changelog_section(self):
        self.assertEqual(release.changelog_section(NEXT, self.root), "### Added\n\n- News.")
        for version in ("Unreleased", "9.8", "7.7.7"):
            with self.subTest(version), self.assertRaisesRegex(release.Refused, "no section"):
                release.changelog_section(version, self.root)
        changelog = self.root / "CHANGELOG.md"
        text = changelog.read_text(encoding="utf-8")
        for reason, wrong in {
            "twice": text + f"\n## [{NEXT}] - 2026-12-25\n\n- Again.\n",
            "no brackets": text.replace(f"[{NEXT}]", NEXT),
            "no date": text.replace(f"[{NEXT}] - 2026-12-24", f"[{NEXT}]"),
            "empty": text.replace("### Added\n\n- News.\n\n", ""),
        }.items():
            changelog.write_text(wrong, encoding="utf-8")
            with self.subTest(reason), self.assertRaisesRegex(release.Refused, "no section"):
                release.changelog_section(NEXT, self.root)

    def test_a_tag_needs_a_passed_check_of_exactly_this_commit(self):
        with self.assertRaisesRegex(release.Refused, "has not passed"):
            release.tag(self.root)
        commit = release.git("rev-parse", "HEAD", root=self.root)
        self.quietly(release.start)
        with self.assertRaisesRegex(release.Refused, "has not passed"):
            release.tag(self.root)
        self.quietly(release.passed, commit)
        self.assertEqual(release.git("status", "--porcelain", root=self.root), "")  # never committed

        (self.root / "new.txt").write_text("not committed", encoding="utf-8")
        with self.assertRaisesRegex(release.Refused, "uncommitted"):
            release.tag(self.root)
        self.commit("fix: later")
        with self.assertRaisesRegex(release.Refused, "not for this commit"):
            release.tag(self.root)

        commit = release.git("rev-parse", "HEAD", root=self.root)
        self.quietly(release.start)
        self.quietly(release.passed, commit)
        printed = self.quietly(release.tag)
        self.assertEqual(self.git("rev-parse", f"v{NEXT}^{{commit}}"), commit)
        self.assertEqual(self.git("ls-remote", "--tags", "origin"), "")  # nothing was pushed
        self.assertIn(f"git push origin v{NEXT}\n", printed)
        self.assertNotIn("--tags", printed)

    def test_the_check_starts_only_for_a_commit_that_can_be_released(self):
        (self.root / "new.txt").write_text("not committed", encoding="utf-8")
        with self.assertRaisesRegex(release.Refused, "uncommitted"):
            release.start(self.root)
        self.commit("docs: news [skip ci]")
        with self.assertRaisesRegex(release.Refused, "skip the run"):
            release.start(self.root)
        self.commit("docs: news\n\nskip-checks: true")
        with self.assertRaisesRegex(release.Refused, "skip the run"):
            release.start(self.root)
        self.commit("docs: news")
        self.git("tag", "v10.0.0")
        with self.assertRaisesRegex(release.Refused, "not higher than v10.0.0"):
            release.start(self.root)
        self.git("tag", f"v{NEXT}")
        with self.assertRaisesRegex(release.Refused, "never moved or used again"):
            release.start(self.root)

    def test_a_new_commit_or_file_during_the_check_does_not_pass(self):
        commit = release.git("rev-parse", "HEAD", root=self.root)
        self.quietly(release.start)
        self.commit("fix: in the meantime")
        with self.assertRaisesRegex(release.Refused, "Another commit"):
            release.passed(self.root, commit)
        self.assertFalse(release.stamp(self.root).exists())

    def test_a_tag_that_github_already_has_is_refused(self):
        commit = release.git("rev-parse", "HEAD", root=self.root)
        self.quietly(release.start)
        self.quietly(release.passed, commit)
        self.git("push", "--quiet", "origin", f"HEAD:refs/tags/v{NEXT}")
        with self.assertRaisesRegex(release.Refused, "GitHub already has"):
            release.tag(self.root)

    # The first job of the workflow

    def prepare(self, event: str, ref: str, published=("v9.8.6",), present=(), **more: str) -> tuple[str, str, str]:
        self.stand_in("gh", "print(os.environ['FAKE_PUBLISHED'])\nsys.exit(int(os.environ.get('FAKE_GH', '0')))")
        output, summary = self.base / "output", self.base / "summary"
        output.unlink(missing_ok=True)
        summary.unlink(missing_ok=True)
        environment = {
            "GITHUB_EVENT_NAME": event, "GITHUB_REF_NAME": ref, "GITHUB_REF_TYPE": "tag" if ref != "main" else "branch",
            "GITHUB_SHA": self.git("rev-parse", "HEAD"), "GITHUB_REPOSITORY": "devsolux/huda", "DEFAULT_BRANCH": "main",
            "GITHUB_OUTPUT": str(output), "GITHUB_STEP_SUMMARY": str(summary),
            "FAKE_PUBLISHED": "\n".join(published), **{f"HAS_{name}": "true" for name in present}, **more}
        self.git("fetch", "--quiet", "origin")
        with mock.patch.dict(os.environ, environment), contextlib.redirect_stdout(io.StringIO()) as printed:
            release.prepare(os.environ, self.root)
        return printed.getvalue(), output.read_text(encoding="utf-8"), summary.read_text(encoding="utf-8")

    def test_a_good_tag_is_prepared(self):
        printed, output, summary = self.prepare("push", f"v{NEXT}")
        self.assertEqual(output, f"version={NEXT}\nmacos-signing=ad-hoc\nwindows-signing=none\n")
        self.assertIn(f"## Huda {NEXT}: release", summary)
        self.assertIn("::warning::APPLE_CERTIFICATE is not set", printed)
        self.assertIn("::notice::The Windows installers get no Authenticode signature", printed)
        self.assertNotIn("Dry run", printed)
        notes = (self.root / "dist/release-notes.md").read_text(encoding="utf-8")
        for expected in ("- News.", "SoluxHub", "ad-hoc signature", "Open Anyway", "Run anyway", "cosign verify-blob",
                         f"devsolux/huda/.github/workflows/release.yml@refs/tags/v{NEXT}"):
            self.assertIn(expected, notes)
        # People outside cannot get SoluxHub yet, and its repository is private.
        self.assertLess(notes.index("Download the `.dmg`"), notes.index("SoluxHub"))
        self.assertNotIn("devsolux/soluxhub", notes.lower())

    def test_the_first_release_is_prepared_while_there_is_no_other(self):
        self.assertEqual(self.git("tag", "--list"), "")
        for event, ref in (("push", f"v{NEXT}"), ("workflow_dispatch", "main")):
            printed, output, _ = self.prepare(event, ref, published=())
            self.assertIn(f"version={NEXT}\n", output)
            self.assertNotIn("not higher", printed)

    def test_a_bad_tag_stops_before_anything_is_built(self):
        cases = [
            ("not a tag v followed by", "v9.8", {}), ("not a tag v followed by", f"v{NEXT}-rc.1", {}),
            ("not a tag v followed by", "v09.8.7", {}), ("not a tag v followed by", NEXT, {}),
            ("is not the version", "v9.8.8", {}),
            ("not higher than v9.8.7", f"v{NEXT}", {"published": ("v9.8.6", f"v{NEXT}")}),
            ("not higher than v9.10.0", f"v{NEXT}", {"published": ("v9.10.0", "v9.9.0", "desktop-v11.0.0")}),
            ("could not be read", f"v{NEXT}", {"FAKE_GH": "1"}),
        ]
        for reason, name, more in cases:
            with self.subTest(reason, tag=name), self.assertRaisesRegex(release.Refused, reason):
                self.prepare("push", name, **more)
        changelog = self.root / "CHANGELOG.md"
        changelog.write_text(changelog.read_text(encoding="utf-8").replace(f"## [{NEXT}]", "## [9.9.9]"), encoding="utf-8")
        with self.assertRaisesRegex(release.Refused, "no section"):
            self.prepare("push", f"v{NEXT}")

    def test_a_tag_on_another_branch_stops(self):
        self.commit("fix: only here")
        with self.assertRaisesRegex(release.Refused, "is not on main"):
            self.prepare("push", f"v{NEXT}")

    def test_a_dry_run_stops_only_for_versions_that_disagree(self):
        printed, output, summary = self.prepare("workflow_dispatch", "main", published=(f"v{NEXT}",))
        self.assertIn("::notice::Dry run, not a release: 'main' is not a tag", printed)
        self.assertIn("::notice::Dry run, not a release: 9.8.7 is not higher", printed)
        self.assertIn(f"version={NEXT}\n", output)
        self.assertIn("dry run", summary)
        manifest = self.root / "assets/models/MANIFEST.json"
        manifest.write_text(manifest.read_text(encoding="utf-8").replace(NEXT, "9.8.6"), encoding="utf-8")
        with self.assertRaisesRegex(release.Refused, "MANIFEST.json has 9.8.6"):
            self.prepare("workflow_dispatch", "main")

    def test_half_a_set_of_apple_values_stops_a_dry_run_too(self):
        with self.assertRaisesRegex(release.Refused, "APPLE_CERTIFICATE_PASSWORD"):
            self.prepare("workflow_dispatch", "main", present=("APPLE_CERTIFICATE",))


class SigningPlanTests(unittest.TestCase):
    CERTIFICATE, APPLE_ID, API_KEY = package.MAC_CERTIFICATE, package.MAC_APPLE_ID, package.MAC_API_KEY

    def plan(self, *names: str) -> tuple[str, str, list[str]]:
        return release.signing_plan({name: True for name in names})

    def test_every_case_for_macos(self):
        cases = {
            "apple-id": (*self.CERTIFICATE, *self.APPLE_ID),
            "api-key": (*self.CERTIFICATE, *self.API_KEY),
            "developer-id": self.CERTIFICATE,
            "ad-hoc": (),
        }
        for expected, names in cases.items():
            macos, _, messages = self.plan(*names)
            self.assertEqual(macos, expected)
            warnings = [message for message in messages if message.startswith("::warning::")]
            self.assertEqual(bool(warnings), expected in {"developer-id", "ad-hoc"}, expected)
        # With both logins the Apple ID comes first. Without a certificate a login has no use.
        self.assertEqual(self.plan(*self.CERTIFICATE, *self.APPLE_ID, *self.API_KEY)[0], "apple-id")
        macos, _, messages = self.plan(*self.APPLE_ID)
        self.assertEqual((macos, sum("is not used" in message for message in messages)), ("ad-hoc", 1))

    def test_half_a_set_of_apple_values_stops_and_names_what_is_missing(self):
        for names in (self.CERTIFICATE, self.APPLE_ID, self.API_KEY):
            for missing in names:
                present = [name for name in names if name != missing]
                with self.subTest(missing), self.assertRaisesRegex(release.Refused, f"not {missing}"):
                    self.plan(*present)

    def test_windows_is_signed_only_with_all_six_values(self):
        self.assertEqual(self.plan(*release.AZURE)[1], "authenticode")
        for missing in release.AZURE:
            _, windows, messages = self.plan(*(name for name in release.AZURE if name != missing))
            self.assertEqual(windows, "none")
            [notice] = [message for message in messages if message.startswith("::notice::")]
            self.assertIn(f"not set: {missing}.", notice)

    def test_the_notes_explain_the_first_start_only_where_it_needs_an_explanation(self):
        signed = release.release_notes("- News.", NEXT, "apple-id", "authenticode", "devsolux/huda")
        self.assertIn("notarized by Apple", signed)
        self.assertNotIn("Open Anyway", signed)
        self.assertNotIn("Run anyway", signed)


@unittest.skipUnless(sys.platform == "darwin", "Apple's tools are stood in for on macOS only")
class AppleSigningTests(Sandbox):
    SHA1 = "0123456789ABCDEF0123456789ABCDEF01234567"
    SECRETS = {
        "APPLE_CERTIFICATE": base64.b64encode(b"a certificate").decode() + "\n",
        "APPLE_CERTIFICATE_PASSWORD": 'pass "word\\ ', "APPLE_ID": "someone@example.com",
        "APPLE_PASSWORD": "abcd-efgh-ijkl-mnop", "APPLE_TEAM_ID": package.MAC_TEAM, "APPLE_API_KEY": "KEYID12345",
        "APPLE_API_ISSUER": "00000000-0000-0000-0000-000000000000", "APPLE_API_PRIVATE_KEY": "PRIVATE KEY TEXT"}

    def setUp(self):
        super().setUp()
        self.binaries, self.output = self.base / "binaries", self.base / "output"
        self.binaries.mkdir()
        self.output.mkdir()
        for name in package.program_names("macos-aarch64"):
            (self.binaries / name).write_bytes(binary_fixture("macos-aarch64"))
        self.stand_in("security", """\
            command = given.replace('"', "").split() if given else args
            if command[0] == os.environ.get("FAKE_FAIL"):
                sys.exit(51)
            if command[0] == "create-keychain":
                pathlib.Path(command[-1]).touch()
            elif command[0] == "delete-keychain":
                pathlib.Path(command[-1]).unlink()
            elif command[0] == "find-identity":
                print(os.environ["FAKE_IDENTITIES"])
            elif command[0] == "list-keychains" and "-s" not in command:
                print('    "/Users/someone/Library/Keychains/login.keychain-db"')
            """)
        self.stand_in("codesign", "")
        self.stand_in("hdiutil", 'pathlib.Path(args[-1]).write_bytes(b"image")')
        self.stand_in("xcrun", """\
            if args[:2] == ["notarytool", "submit"]:
                print(json.dumps({"id": "00000000-0000-0000-0000-000000000000", "status": os.environ["FAKE_NOTARY"]}))
            elif args[:2] == ["notarytool", "log"]:
                print("Apple's log: the signature is not valid")
            """)
        self.identity = f'  1) {self.SHA1} "Developer ID Application: DevSolux ({package.MAC_TEAM})"'

    def sign(self, signing: str, **more: str) -> list[list[str]]:
        values = {name: value for name, value in self.SECRETS.items() if name in package.MAC_SIGNING[signing]}
        environment = {**values, "RUNNER_TEMP": str(self.base), "FAKE_IDENTITIES": self.identity,
                       "FAKE_NOTARY": "Accepted", **more}
        with mock.patch.dict(os.environ, environment):
            try:
                package.package_mac("macos-aarch64", self.binaries, self.output, signing)
            finally:
                # Whatever happened, no keychain, certificate or key is left.
                self.assertFalse((self.base / "huda-signing").exists())
        return self.calls()

    def tools(self, calls) -> list[str]:
        return [" ".join(call[:3]) if call[0] == "xcrun" else call[0] for call in calls
                if call[0] in {"codesign", "xcrun", "hdiutil"}]

    def test_without_a_certificate_the_signature_is_ad_hoc(self):
        calls = self.sign("ad-hoc")
        signed = [call for call in calls if call[0] == "codesign" and "--sign" in call]
        self.assertEqual([call[call.index("--sign") + 1] for call in signed], ["-", "-", "-"])
        self.assertFalse([call for call in signed if "--timestamp" in call or "runtime" in call])
        self.assertFalse([call for call in calls if call[0] in {"security", "xcrun"}])
        self.assertEqual(sorted(path.name for path in self.output.iterdir()),
                         release_files.package_names(VERSION, "macos-aarch64"))

    def test_from_the_inside_out_with_an_identifier_for_each_program(self):
        for signing in ("ad-hoc", "developer-id"):
            self.log.write_text("", encoding="utf-8")
            for path in self.output.iterdir():
                path.unlink()
            signed = [call for call in self.sign(signing) if call[0] == "codesign" and "--sign" in call]
            self.assertEqual([(call[call.index("--identifier") + 1], Path(call[-1]).name) for call in signed[:2]],
                             [("com.devsolux.huda.helper", "huda"), ("com.devsolux.huda", "Huda.app")])
            self.assertNotIn("--deep", [word for call in signed for word in call])
        self.assertEqual({call[call.index("--sign") + 1] for call in signed}, {self.SHA1})
        self.assertTrue(all("--timestamp" in call for call in signed))
        self.assertTrue(all("runtime" in call for call in signed[:2]))

    def test_only_a_login_for_the_notary_service_notarizes_the_app_and_then_the_image(self):
        self.assertFalse([name for name in self.tools(self.sign("developer-id")) if name.startswith("xcrun")])
        for signing in ("apple-id", "api-key"):
            self.log.write_text("", encoding="utf-8")
            for path in self.output.iterdir():
                path.unlink()
            self.assertEqual(self.tools(self.sign(signing)), [
                "codesign", "codesign", "xcrun notarytool submit", "xcrun stapler staple", "codesign",
                "hdiutil", "codesign", "xcrun notarytool submit", "xcrun stapler staple"], signing)

    def test_no_secret_is_an_argument_except_where_notarytool_offers_nothing_else(self):
        for signing in ("developer-id", "apple-id", "api-key"):
            self.log.write_text("", encoding="utf-8")
            for path in self.output.iterdir():
                path.unlink()
            for call in self.sign(signing):
                arguments = call[:-1] if call[:2] == ["security", "-i"] else call
                for name in ("APPLE_CERTIFICATE", "APPLE_CERTIFICATE_PASSWORD", "APPLE_PASSWORD",
                             "APPLE_API_PRIVATE_KEY"):
                    if self.SECRETS[name].strip() in " ".join(arguments):
                        self.assertEqual((signing, name, call[1]), ("apple-id", "APPLE_PASSWORD", "notarytool"))

    def test_a_value_that_does_not_work_never_leads_to_a_weaker_signature(self):
        other_team = self.identity.replace(package.MAC_TEAM, "ABCDE12345")
        cases = [
            ("security import failed", {"FAKE_FAIL": "import"}),  # a wrong password
            ("0 valid Developer ID", {"FAKE_IDENTITIES": "     0 valid identities found"}),  # expired
            ("exactly one", {"FAKE_IDENTITIES": f"{self.identity}\n{self.identity.replace('1)', '2)')}"}),
            ("exactly one", {"FAKE_IDENTITIES": self.identity.replace("Developer ID Application", "Apple Development")}),
            ("another team", {"FAKE_IDENTITIES": other_team}),
            ("ended Invalid", {"FAKE_NOTARY": "Invalid"}),  # refused by Apple
            ("not the team", {"APPLE_TEAM_ID": "ABCDE12345"}),
            ("not base64", {"APPLE_CERTIFICATE": "not base64!"}),
            ("needs APPLE_ID", {"APPLE_ID": " "}),
        ]
        for reason, environment in cases:
            with self.subTest(reason), contextlib.redirect_stderr(io.StringIO()) as printed, \
                    self.assertRaisesRegex(ValueError, reason) as refused:
                self.sign("apple-id", **environment)
            self.assertEqual(list(self.output.iterdir()), [])
            self.assertNotIn(self.SECRETS["APPLE_PASSWORD"], f"{refused.exception}{printed.getvalue()}")
            self.assertEqual("Apple's log" in printed.getvalue(), reason == "ended Invalid")

    def test_a_failed_command_is_reported_without_its_arguments(self):
        secret = "s3cret-value"
        with self.assertRaises(ValueError) as failed, mock.patch.dict(os.environ, {"FAKE_FAIL": "unlock-keychain"}):
            package.security("unlock-keychain", "-p", secret, "keychain")
        self.assertNotIn(secret, str(failed.exception))
        with self.assertRaises(ValueError) as failed:
            package.security("unlock-keychain", "-p", f"{secret}\nimport", "keychain")
        self.assertNotIn(secret, str(failed.exception))


class SignatureStrengthTests(Sandbox):
    """The finished files are compared with the plan, and with the release before."""

    DEVELOPER_ID = {"Identifier": "com.devsolux.huda", "TeamIdentifier": package.MAC_TEAM, "Timestamp": "today",
                    "authorities": ["Developer ID Application: DevSolux", "Apple Root CA"], "flags": ["runtime"]}
    AD_HOC = {"Identifier": "com.devsolux.huda", "Signature": "adhoc", "authorities": [], "flags": ["adhoc"]}

    def check(self, found: dict, signing: str) -> None:
        with mock.patch.object(check_package, "signature", return_value=found):
            check_package.check_signature(Path("Huda.app"), "com.devsolux.huda", signing)

    def test_a_signature_that_does_not_match_the_plan_is_refused(self):
        self.check(self.AD_HOC, "ad-hoc")
        self.check(self.DEVELOPER_ID, "developer-id")
        wrong = [
            ("ad-hoc", {}, "no signature"), ("ad-hoc", self.DEVELOPER_ID, "no ad-hoc signature"),
            ("ad-hoc", {**self.AD_HOC, "flags": ["adhoc", "runtime"]}, "hardened runtime"),
            ("ad-hoc", {**self.AD_HOC, "Identifier": "huda-desktop-5555"}, "signed as"),
            ("developer-id", self.AD_HOC, "not signed with a Developer ID"),
            ("apple-id", {**self.DEVELOPER_ID, "TeamIdentifier": "ABCDE12345"}, "not signed by the team"),
            ("api-key", {**self.DEVELOPER_ID, "Timestamp": ""}, "no secure timestamp"),
            ("developer-id", {**self.DEVELOPER_ID, "flags": []}, "does not have the hardened runtime"),
        ]
        for signing, found, reason in wrong:
            with self.subTest(reason), self.assertRaisesRegex(ValueError, reason):
                self.check(found, signing)

    def test_a_release_never_has_a_weaker_signature_than_the_one_before(self):
        order = [("ad-hoc", 1), ("developer-id", 2), ("apple-id", 3), ("api-key", 3)]
        for planned, strength in order:
            for before in range(4):
                with self.subTest(planned=planned, before=before), \
                        mock.patch.object(check_package, "published_app", return_value=("v1.0.0", "Huda.dmg")), \
                        mock.patch.object(check_package, "strength_of", return_value=before), \
                        contextlib.redirect_stdout(io.StringIO()):
                    if strength < before:
                        with self.assertRaisesRegex(ValueError, "SoluxHub would refuse it"):
                            check_package.check_previous("macos-aarch64", planned, "devsolux/huda")
                    else:
                        check_package.check_previous("macos-aarch64", planned, "devsolux/huda")

    @unittest.skipIf(sys.platform == "win32", "the stand-in for gh is a script")
    def test_the_published_app_is_found_under_its_old_name_too(self):
        self.stand_in("gh", "print(os.environ['FAKE_RELEASES'] if args[0] == 'api' else '')")

        def published(tag: str, *names: str, **more: bool) -> dict:
            return {"tag_name": tag, "draft": False, "prerelease": False, "assets": [{"name": name} for name in names],
                    **more}
        old = published("v1.4.0", "Huda-1.4.0-aarch64-apple-darwin.dmg", "Huda-1.4.0-x86_64-apple-darwin.dmg",
                        "Huda-1.4.0-x86_64-pc-windows-msvc-setup.exe", "SHA256SUMS")
        new = published("v1.10.0", "Huda-1.10.0-macos-aarch64.app.tar.gz", "Huda-1.10.0-macos-aarch64.dmg")
        cases = [
            ("macos-aarch64", [old], ("v1.4.0", "Huda-1.4.0-aarch64-apple-darwin.dmg")),
            ("macos-x86_64", [old], ("v1.4.0", "Huda-1.4.0-x86_64-apple-darwin.dmg")),
            ("macos-aarch64", [old, new], ("v1.10.0", "Huda-1.10.0-macos-aarch64.app.tar.gz")),
            ("macos-aarch64", [published("v2.0.0", *("Huda-2.0.0-macos-aarch64.dmg",), draft=True), old],
             ("v1.4.0", "Huda-1.4.0-aarch64-apple-darwin.dmg")),
            ("macos-aarch64", [published("v2.0.0", "SHA256SUMS")], None),
            ("macos-aarch64", [], None),
        ]
        for target, releases, expected in cases:
            with mock.patch.dict(os.environ, {"FAKE_RELEASES": json.dumps(releases)}):
                self.assertEqual(check_package.published_app(target, "devsolux/huda", self.base), expected)


@unittest.skipIf(sys.platform == "win32", "the stand-in for Inno Setup is a script")
class WindowsPackageTests(Sandbox):
    def setUp(self):
        super().setUp()
        self.root = self.base / "source"
        for name in ("Cargo.toml", "Cargo.lock", "LICENSE", "NOTICE.md", "assets/icons/huda.ico"):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, self.root / name)
        self.binaries, self.output = self.base / "binaries", self.base / "output"
        self.binaries.mkdir()
        self.output.mkdir()
        # Like Inno Setup: with SignedUninstaller it first writes the uninstaller and stops.
        self.stand_in("ISCC.exe", """\
            defined = dict(word[2:].split("=", 1) for word in args if word.startswith("/D"))
            if "UninstallerDir" in defined:
                uninstaller = pathlib.Path(defined["UninstallerDir"]) / "uninst-7.1.1-0123456789.e32"
                if not uninstaller.exists():
                    uninstaller.write_text("unsigned")
                    sys.exit(2)
                if uninstaller.read_text() != "signed":
                    sys.exit(2)
            pathlib.Path(defined["OutputDir"], defined["OutputName"] + ".exe").write_text("installer")
            """)

    def package(self, target: str, step_name: str | None) -> None:
        for name in package.program_names(target):
            (self.binaries / name).write_bytes(binary_fixture(target))
        package.package_windows(target, self.binaries, self.output, step_name, self.root)

    def test_without_authenticode_one_run_builds_the_installer(self):
        for target, architecture in (("windows-x64", "x64compatible"), ("windows-arm64", "arm64")):
            self.package(target, None)
            self.assertTrue((self.output / f"Huda-{VERSION}-{target}.exe").is_file())
            self.assertFalse((self.root / "dist/stage" / target).exists())
            self.assertIn(f"/DArchitecture={architecture}", self.calls()[-1])
        self.assertFalse([word for call in self.calls() for word in call if "UninstallerDir" in word])

    def test_with_authenticode_the_uninstaller_is_signed_between_two_runs(self):
        self.package("windows-x64", "programs")
        stage = self.root / "dist/stage/windows-x64"
        workflow = step("build", "Sign the programs and the uninstaller")
        listed = re.findall(r"\\dist\\stage\\\$\{\{ matrix.target \}\}\\(\S+)", workflow)
        self.assertEqual(listed, [r"Huda\huda.exe", r"Huda\huda-desktop.exe", "uninstaller.exe"])
        for name in listed:
            self.assertTrue((stage / name.replace("\\", "/")).is_file(), name)
        self.assertEqual(list(self.output.iterdir()), [])
        (stage / "uninstaller.exe").write_text("signed", encoding="utf-8")
        self.package("windows-x64", "installer")
        self.assertTrue((self.output / f"Huda-{VERSION}-windows-x64.exe").is_file())
        self.assertFalse(stage.exists())

    def test_an_uninstaller_that_nobody_signed_stops_the_release(self):
        self.package("windows-x64", "programs")
        with self.assertRaisesRegex(ValueError, "did not build the installer"):
            self.package("windows-x64", "installer")

    def test_the_installer_follows_soluxhub(self):
        source = (ROOT / "packaging/windows/Huda.iss").read_text(encoding="utf-8")
        for line in ("PrivilegesRequired=lowest", r"DefaultDirName={localappdata}\Programs\Huda",
                     r'Root: HKCU; Subkey: "Software\SoluxHub\Apps\{#AppIdentifier}"; Flags: uninsdeletekey'):
            self.assertIn(line + "\n", source)
        self.assertRegex(source, r'ValueType: string; ValueName: "Version"; ValueData: "\{#AppVersion\}"\n')
        self.assertRegex(source, r'ValueType: string; ValueName: "Program"; ValueData: "\{app\}\\huda-desktop\.exe"\n')
        self.assertNotRegex(source, r"(?m)^\[Run\]")


class WorkflowTests(unittest.TestCase):
    """What the workflow may do. actionlint and zizmor check its syntax and its security."""

    JOBS = ("prepare", "build", "start-linux", "start-windows-arm64", "collect", "sign", "publish")

    def test_it_is_the_only_workflow_and_starts_only_for_a_tag_or_by_hand(self):
        self.assertEqual([path.name for path in (ROOT / ".github/workflows").iterdir()], ["release.yml"])
        self.assertFalse(list((ROOT / ".github").glob("dependabot.y*ml")))
        triggers = WORKFLOW.split("\non:\n", 1)[1].split("\n\n", 1)[0]
        self.assertEqual(triggers, '  push:\n    tags: ["v*"]\n  workflow_dispatch:')
        self.assertIn("\n  group: release-${{ github.ref }}\n  cancel-in-progress: false\n", WORKFLOW)
        self.assertEqual(tuple(re.findall(r"\n  ([\w-]+):\n", WORKFLOW.split("\njobs:", 1)[1])), self.JOBS)

    def test_the_jobs_follow_each_other(self):
        needs = {name: re.findall(r"[\w-]+", match[1]) if (match := re.search(r"\n    needs: (.+)", job(name))) else []
                 for name in self.JOBS}
        self.assertEqual(needs, {
            "prepare": [], "build": ["prepare"], "start-linux": ["prepare", "build"],
            "start-windows-arm64": ["prepare", "build"], "collect": ["prepare", "build", "start-linux", "start-windows-arm64"],
            "sign": ["collect"], "publish": ["prepare", "sign"]})

    def test_six_targets_on_fixed_runners(self):
        found = re.findall(r"- \{ target: ([\w-]+), triple: ([\w-]+), runner: ([\w.-]+), checks: (\w+) \}", job("build"))
        self.assertEqual({target: triple for target, triple, _, _ in found},
                         {name: target.triple for name, target in package.TARGETS.items()})
        self.assertEqual({target: runner for target, _, runner, _ in found}, {
            "linux-x86_64": "ubuntu-24.04", "linux-aarch64": "ubuntu-24.04-arm", "macos-aarch64": "macos-26",
            "macos-x86_64": "macos-26-intel", "windows-x64": "windows-2025", "windows-arm64": "windows-2025"})
        self.assertEqual({target for target, _, _, checks in found if checks == "true"}, {"macos-x86_64", "windows-x64"})
        self.assertIn("fail-fast: false", job("build"))
        self.assertNotIn("-latest", WORKFLOW)

    def test_every_job_and_every_artifact_has_a_limit(self):
        for name in self.JOBS:
            self.assertRegex(job(name), r"\n    timeout-minutes: \d+\n", name)
        uploads = WORKFLOW.count("actions/upload-artifact@")
        self.assertEqual(WORKFLOW.count("if-no-files-found: error"), uploads)
        self.assertEqual(WORKFLOW.count("retention-days: 5"), uploads)
        self.assertEqual(WORKFLOW.count("digest-mismatch: error"), WORKFLOW.count("actions/download-artifact@"))

    def test_actions_are_pinned_and_known(self):
        actions = re.findall(r"uses: (\S+)( # v\d+\.\d+\.\d+)?", WORKFLOW)
        makefile = (ROOT / "Makefile").read_text(encoding="utf-8")
        allowed = re.search(r"\nALLOWED_ACTIONS := (.+)\n", makefile)[1].replace("@*", "").split()
        for action, version in actions:
            name, _, commit = action.partition("@")
            self.assertTrue(name.startswith("actions/") or name in allowed, name)
            self.assertRegex(commit, r"^[0-9a-f]{40}$")
            self.assertTrue(version, action)

    def test_only_two_jobs_may_do_more_than_read(self):
        self.assertIn("\npermissions:\n  contents: read\n\n", WORKFLOW)
        granted = {name: re.findall(r"\n      ([\w-]+): write", job(name)) for name in self.JOBS}
        self.assertEqual({name: rights for name, rights in granted.items() if rights},
                         {"sign": ["id-token", "attestations"], "publish": ["contents"]})
        for name in ("sign", "publish"):
            self.assertNotIn("actions/checkout", job(name))
            self.assertNotIn("scripts/", job(name))
        self.assertEqual(WORKFLOW.count("persist-credentials: false"), WORKFLOW.count("actions/checkout@"))

    def test_only_a_pushed_tag_publishes(self):
        self.assertTrue(job("publish").startswith("\n    if: github.event_name == 'push' && github.ref_type == 'tag'\n"))
        self.assertEqual(re.findall(r"\n    environment: (\w+)", WORKFLOW), ["signing", "signing", "release"])
        self.assertIn("\n    environment: release", job("publish"))
        for name in self.JOBS[:-1]:
            self.assertNotRegex(job(name), r"gh release|releases/", name)

    def test_each_secret_reaches_only_the_step_that_uses_it(self):
        code = re.sub(r"(?m)(^|\s)#.*$", "", WORKFLOW)
        flags = re.findall(r"HAS_(\w+): \$\{\{ (?:secrets|vars)\.(\w+) != '' \}\}", job("prepare"))
        names = (*package.MAC_CERTIFICATE, *package.MAC_APPLE_ID, *package.MAC_API_KEY, *release.AZURE)
        self.assertEqual(sorted(flags), sorted((name, name) for name in names))
        self.assertEqual(len(re.findall(r"(?:secrets|vars)\.", job("prepare"))), len(flags))
        readers = {}
        for name in self.JOBS[1:]:
            self.assertNotIn("secrets.", job(name).split("\n    steps:", 1)[0])
            for text in steps(name):
                if found := re.findall(r"secrets\.(\w+)", text):
                    readers[text.split("\n", 1)[0]] = sorted(found)
        azure = ["AZURE_CLIENT_ID", "AZURE_CLIENT_SECRET", "AZURE_TENANT_ID"]
        self.assertEqual(readers, {
            "name: macOS app (Developer ID, not notarized)": sorted(package.MAC_SIGNING["developer-id"]),
            "name: macOS app (Developer ID, notarized with the Apple ID)": sorted(package.MAC_SIGNING["apple-id"]),
            "name: macOS app (Developer ID, notarized with the API key)": sorted(package.MAC_SIGNING["api-key"]),
            "name: Sign the programs and the uninstaller": azure, "name: Sign the installer": azure,
            "name: Sign with the fork's own key": ["COSIGN_PASSWORD", "COSIGN_PRIVATE_KEY"]})
        makefile = (ROOT / "Makefile").read_text(encoding="utf-8")
        listed = re.search(r"\nSIGNING_SECRETS := ((?:.*\\\n)*.*)\n", makefile)[1].replace("\\\n", " ").split()
        self.assertEqual(set(re.findall(r"secrets\.(\w+)", code)), set(listed))

    def test_the_plan_chooses_exactly_one_way_to_sign(self):
        for signing in package.MAC_SIGNING:
            chosen = [text for text in steps("build") if f"env.SIGNING == '{signing}'" in text]
            self.assertEqual(len(chosen), 1, signing)
            self.assertIn(f'--signing {signing}\n', chosen[0] + "\n")
        self.assertIn("if: always() && runner.os == 'macOS'", step("build", "Delete the temporary keychain and the key files"))

    def test_no_value_is_written_into_a_script(self):
        for name in self.JOBS:
            for text in steps(name):
                if "\n        run: " in text:
                    self.assertNotIn("${{", shell(text), text.split("\n", 1)[0])

    def test_the_cache_is_saved_only_by_a_dry_run_and_before_anything_is_signed(self):
        titles = [text.split("\n", 1)[0] for text in steps("build")]
        save = step("build", "Save the crates and the build output")
        self.assertIn("if: github.event_name == 'workflow_dispatch' && github.ref == format('refs/heads/{0}'", save)
        self.assertLess(titles.index("name: Save the crates and the build output"), titles.index("name: AppImage"))
        self.assertEqual(WORKFLOW.count("actions/cache/"), 2)
        self.assertNotIn("dist", save)

    def test_what_only_windows_and_an_intel_mac_can_check_runs_there(self):
        checked = "".join(text for text in steps("build") if "if: matrix.checks" in text)
        for command in ("cargo clippy --locked", "--no-default-features", "cargo test --locked --target \"$TRIPLE\" --all-features",
                        "scripts/check_sqlite.py", "scripts/test_desktop_assets.py", "scripts/test_release.py"):
            self.assertIn(command, checked)


@unittest.skipUnless(sys.platform == "linux", "the steps use the GNU tools of GitHub's Linux runner")
class ShellStepTests(Sandbox):
    """The scripts of the jobs `sign` and `publish`, as they are in the workflow."""

    TAG = f"v{NEXT}"

    def setUp(self):
        super().setUp()
        self.files = self.base / "files"
        self.files.mkdir()
        for name in release_files.all_packages(NEXT):
            (self.files / name).write_text(name, encoding="utf-8")
        release_files.write_checksums(self.files, release_files.all_packages(NEXT))
        self.stand_in("sleep", "")

    def bash(self, script: str, cwd: Path, **environment: str) -> subprocess.CompletedProcess:
        path = self.base / "step.sh"
        path.write_text(script, encoding="utf-8")
        return subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", str(path)], cwd=cwd, text=True,
                              capture_output=True, check=False, timeout=120, env={**os.environ, **environment})

    # sign

    def sign(self, fork: str = "false", fail: str = "", times: int = 9) -> tuple[subprocess.CompletedProcess, str]:
        bundle = {"mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
                  "verificationMaterial": {"certificate": {"rawBytes": "AA=="}, "tlogEntries": [{}]}}
        self.stand_in("cosign", f"""\
            state = pathlib.Path(os.environ["FAKE_LOG"]).with_name("failures")
            failures = int(state.read_text()) if state.exists() else 0
            if args[0] == "sign-blob" and "--key" not in args and args[-1] == {fail!r} and failures < {times}:
                state.write_text(str(failures + 1))
                sys.exit(1)
            if args[0] == "sign-blob":
                pathlib.Path(args[args.index("--bundle") + 1]).write_text({json.dumps(bundle)!r})
            elif "--certificate-identity" not in args:
                sys.exit(1)
            """)
        output = self.base / "output"
        output.write_text("", encoding="utf-8")
        result = self.bash(shell(step("sign", "Sign every file with Sigstore and check each bundle")), self.files,
                           FORK=fork, IDENTITY=f"https://github.com/devsolux/huda/.github/workflows/release.yml@refs/tags/{self.TAG}",
                           ISSUER="https://token.actions.githubusercontent.com", GITHUB_SHA="0" * 40,
                           GITHUB_OUTPUT=str(output))
        return result, output.read_text(encoding="utf-8")

    def test_every_file_and_the_list_are_signed_and_checked(self):
        result, output = self.sign()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        release_files.require_exactly(self.files, release_files.release_names(NEXT))
        self.assertEqual(output, "keyless=true\n")
        verified = [call[-1] for call in self.calls() if call[:2] == ["cosign", "verify-blob"]]
        self.assertEqual(sorted(verified), sorted([*release_files.all_packages(NEXT), "SHA256SUMS"]))

    def test_a_file_that_changed_or_was_added_is_not_signed(self):
        name = release_files.all_packages(NEXT)[0]
        (self.files / name).write_text("changed", encoding="utf-8")
        self.assertNotEqual(self.sign()[0].returncode, 0)
        (self.files / name).write_text(name, encoding="utf-8")
        (self.files / "extra.txt").write_text("extra", encoding="utf-8")
        result, _ = self.sign()
        self.assertIn("::error::SHA256SUMS does not name exactly", result.stdout)
        self.assertEqual(self.calls(), [])

    def test_sigstore_gets_four_tries(self):
        result, _ = self.sign(fail="SHA256SUMS", times=3)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual([call[1] for call in self.calls() if call[0] == "sleep"], ["20", "40", "60"])
        self.setUp()
        result, output = self.sign(fail="SHA256SUMS")
        self.assertEqual(result.returncode, 1)
        self.assertIn("::error::Sigstore did not sign SHA256SUMS", result.stdout)
        self.assertEqual(output, "")

    def test_only_a_fork_may_sign_with_a_key(self):
        result, output = self.sign(fork="true", fail="SHA256SUMS")
        self.assertEqual((result.returncode, output), (0, "keyless=false\n"))
        self.assertFalse(list(self.files.glob("*.sigstore.json")))
        text = step("sign", "Sign with the fork's own key")
        self.assertIn("if: steps.sigstore.outputs.keyless == 'false'\n", text)
        nothing = self.bash(shell(text), self.files, COSIGN_PRIVATE_KEY="", COSIGN_PASSWORD="")
        self.assertIn("::warning::COSIGN_PRIVATE_KEY is not set", nothing.stdout)
        self.assertEqual((nothing.returncode, len(list(self.files.iterdir()))), (0, 9))
        signed = self.bash(shell(text), self.files, COSIGN_PRIVATE_KEY="a key", COSIGN_PASSWORD="a password")
        self.assertEqual(signed.returncode, 0, signed.stderr)
        self.assertEqual(len(list(self.files.glob("*.cosign.bundle"))), 9)
        self.assertFalse([call for call in self.calls() if "a key" in call or "a password" in call])

    # publish

    def publish(self, releases: list[dict], **more: str) -> tuple[subprocess.CompletedProcess, list[dict]]:
        """`releases` is what GitHub has before the step. Returns what it has afterwards."""
        state = self.base / "releases.json"
        state.write_text(json.dumps(releases), encoding="utf-8")
        self.stand_in("gh", """\
            import hashlib, subprocess
            path = pathlib.Path(os.environ["FAKE_STATE"])
            releases = json.loads(path.read_text())
            fail = os.environ.get("FAKE_FAIL", "")
            method = args[args.index("--method") + 1] if "--method" in args else "GET"
            words = [word for word in args[1:] if word.startswith("repos/")]
            fields = dict(args[i + 1].split("=", 1) for i, word in enumerate(args) if word in ("-f", "-F"))
            answer = None
            if args[:2] == ["release", "upload"]:
                [draft] = [one for one in releases if one["tag_name"] == args[2] and one["draft"]]
                for name in args[3:args.index("--repo")]:
                    data = pathlib.Path(name).read_bytes()
                    if fail == "upload" and name.endswith(".exe"):
                        sys.exit(1)
                    if fail == "changed" and name.endswith("SHA256SUMS"):
                        data += b"?"
                    draft["assets"].append({"name": pathlib.Path(name).name, "size": len(data),
                                            "digest": "sha256:" + hashlib.sha256(data).hexdigest()})
                if fail == "missing":
                    draft["assets"].pop()
                if fail == "overtaken":
                    releases.append({"id": 77, "tag_name": "v10.0.0", "draft": False, "prerelease": False, "assets": []})
            elif "/commits/" in words[0]:
                answer = {"sha": os.environ["FAKE_COMMIT"]}
            elif method == "DELETE":
                releases = [one for one in releases if one["id"] != int(words[0].rsplit("/", 1)[1])]
            elif method == "POST":
                answer = {"id": 99, "tag_name": fields["tag_name"], "draft": fields["draft"] == "true",
                          "prerelease": fields["prerelease"] == "true", "assets": [],
                          "body": pathlib.Path(fields["body"][1:]).read_text(), "name": fields["name"]}
                releases.append(answer)
            elif method == "PATCH":
                [answer] = [one for one in releases if one["id"] == int(words[0].rsplit("/", 1)[1])]
                answer.update(draft=fields["draft"] == "true", latest=fields["make_latest"], html_url="https://example")
            elif "/assets" in words[0]:
                [one] = [one for one in releases if f"/{one['id']}/assets" in words[0]]
                answer = one["assets"]
            else:
                answer = releases
            path.write_text(json.dumps(releases))
            if answer is not None:
                query = args[args.index("--jq") + 1]
                printed = subprocess.run(["jq", "-r", query], input=json.dumps(answer), text=True, check=True,
                                         stdout=subprocess.PIPE).stdout
                sys.stdout.write(printed)
            """)
        self.sign()
        (self.base / "notes").mkdir(exist_ok=True)
        (self.base / "notes/release-notes.md").write_text("- News.", encoding="utf-8")
        result = self.bash(shell(step("publish", "Upload to a draft, compare, publish")), self.base, **{
            "GITHUB_REPOSITORY": "devsolux/huda", "GITHUB_REF_NAME": self.TAG, "GITHUB_SHA": "a" * 40, "VERSION": NEXT,
            "GH_TOKEN": "none", "FAKE_COMMIT": "a" * 40, "FAKE_STATE": str(state), **more})
        return result, json.loads(state.read_text(encoding="utf-8"))

    OLD = {"id": 1, "tag_name": "v9.8.6", "draft": False, "prerelease": False, "assets": []}

    def test_a_complete_release_is_published_in_one_step(self):
        left = {"id": 2, "tag_name": self.TAG, "draft": True, "prerelease": False, "assets": [{"name": "half"}]}
        other = {"id": 3, "tag_name": "v9.9.0", "draft": True, "prerelease": False, "assets": []}
        test = {"id": 4, "tag_name": "v11.0.0", "draft": False, "prerelease": True, "assets": []}
        result, releases = self.publish([self.OLD, left, other, test])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        # Only the leftover draft of this tag was replaced.
        self.assertEqual([one["id"] for one in releases], [1, 3, 4, 99])
        new = releases[-1]
        self.assertEqual((new["draft"], new["prerelease"], new["latest"], new["name"], new["body"]),
                         (False, False, "true", f"Huda {NEXT}", "- News."))
        self.assertEqual(sorted(asset["name"] for asset in new["assets"]), release_files.release_names(NEXT))
        self.assertEqual([call[1:4] for call in self.calls() if "PATCH" in call],
                         [["api", "--method", "PATCH"]])

    def test_the_first_release_is_published_while_there_is_no_other(self):
        result, releases = self.publish([])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual([(one["tag_name"], one["draft"], one["latest"]) for one in releases],
                         [(self.TAG, False, "true")])

    def test_nothing_is_published_when_something_is_wrong(self):
        same = {**self.OLD, "id": 5, "tag_name": self.TAG}
        higher = {**self.OLD, "id": 6, "tag_name": "v9.10.0"}
        cases = [
            ("is already published", [same], {}, 0), ("v9.10.0 was published in the meantime", [higher], {}, 0),
            ("points to another commit", [self.OLD], {"FAKE_COMMIT": "b" * 40}, 0),
            ("An upload failed", [self.OLD], {"FAKE_FAIL": "upload"}, 1),
            ("differ from the built ones", [self.OLD], {"FAKE_FAIL": "changed"}, 1),
            ("differ from the built ones", [self.OLD], {"FAKE_FAIL": "missing"}, 1),
            ("v10.0.0 was published in the meantime", [self.OLD], {"FAKE_FAIL": "overtaken"}, 1),
        ]
        for reason, before, more, drafts in cases:
            with self.subTest(reason, **more):
                result, releases = self.publish(before, **more)
                self.assertEqual(result.returncode, 1)
                self.assertRegex(result.stdout, f"::error::.*{reason}")
                self.assertEqual([one for one in releases if one["id"] == before[0]["id"]], before)
                self.assertEqual(len([one for one in releases if one["draft"]]), drafts)
                self.assertFalse([one for one in releases if one["id"] == 99 and not one["draft"]])


if __name__ == "__main__":
    unittest.main(verbosity=1)
