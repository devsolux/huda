#!/usr/bin/env python3
"""The decisions of a release: version, changelog, signing plan, notes and tag (docs/release.md).

    release.py version    prints the version if every file that contains it agrees
    release.py start      before `make release-check`: may this commit be released?
    release.py passed     after it: remembers the commit, if nothing changed in the meantime
    release.py tag        creates the tag, only for a commit that `make release-check` passed on
    release.py prepare    the release workflow's first job, on GitHub

Nothing here pushes, publishes or reads the value of a secret. Standard library only.
"""

from collections.abc import Mapping
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

from package_desktop import MAC_API_KEY, MAC_APPLE_ID, MAC_CERTIFICATE, metadata
from release_files import APP_NAME, BUNDLE, CHECKSUMS

ROOT = Path(__file__).resolve().parents[1]
STABLE = re.compile(r"v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
AZURE = ("AZURE_TENANT_ID", "AZURE_CLIENT_ID", "AZURE_CLIENT_SECRET",
         "AZURE_SIGNING_ENDPOINT", "AZURE_SIGNING_ACCOUNT", "AZURE_SIGNING_PROFILE")
# GitHub starts no workflow for a commit with one of these in its message, not even for its tag.
SKIP_MARK = re.compile(r"\[(skip ci|ci skip|no ci|skip actions|actions skip)\]|^skip-checks: *true", re.I | re.M)


class Refused(Exception):
    """A release that must not go on. The message says why."""


def git(*args: str, root: Path = ROOT) -> str:
    result = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise Refused(f"git {args[0]} failed: {result.stderr.strip()}")
    return result.stdout.strip()


def number(version: str) -> tuple[int, ...]:
    match = STABLE.fullmatch(version)
    if not match:
        raise Refused(f"'{version}' is not MAJOR.MINOR.PATCH")
    return tuple(map(int, match.groups()))


# Version and changelog


def versions(root: Path = ROOT) -> dict[str, str]:
    """Every file that contains the version. Cargo.toml is the source, the others repeat it."""
    lock = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
    manifest = (root / "packaging/windows/app.manifest").read_text(encoding="utf-8")
    windows = re.search(r'<assemblyIdentity version="([\d.]+)\.0"', manifest)
    models = json.loads((root / "assets/models/MANIFEST.json").read_text(encoding="utf-8"))
    return {
        "Cargo.toml": metadata(root)["version"],
        "Cargo.lock": next(entry["version"] for entry in lock["package"] if entry["name"] == "huda"),
        "packaging/windows/app.manifest": windows[1] if windows else "none",
        "assets/models/MANIFEST.json": models["product_version"],
    }


def one_version(root: Path = ROOT) -> str:
    found = versions(root)
    version = found["Cargo.toml"]
    if wrong := [f"{name} has {value}" for name, value in found.items() if value != version]:
        raise Refused(f"Cargo.toml has version {version}, but {', '.join(wrong)}")
    number(version)
    return version


def changelog_section(version: str, root: Path = ROOT) -> str:
    """The notes of this version. The About window takes them by the same heading (desktop/changelog.rs)."""
    text = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    sections = re.findall(rf"^## \[{re.escape(version)}\] - \d{{4}}-\d\d-\d\d\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if len(sections) != 1 or not sections[0].strip():
        raise Refused(f"CHANGELOG.md has no section '## [{version}] - YYYY-MM-DD' with content, or more than one")
    return sections[0].strip()


def refuse_not_higher(version: str, published: list[str]) -> None:
    """`published` are the tags of the published stable releases. SoluxHub offers only higher ones."""
    stable = [tag for tag in published if STABLE.fullmatch(tag)]
    if stable and number(version) <= number(newest := max(stable, key=number)):
        raise Refused(f"{version} is not higher than {newest}, which is published")


# The local side: make release-check and make release-tag


def stamp(root: Path) -> Path:
    """Inside the Git folder, so it is never committed."""
    return root / git("rev-parse", "--git-path", "release-check", root=root)


def committed(root: Path) -> str:
    if git("status", "--porcelain", root=root):
        raise Refused("There are uncommitted files. A release is checked and tagged as committed")
    return git("rev-parse", "HEAD", root=root)


def start(root: Path = ROOT) -> str:
    """The refusals that need no build come first. Forgets the last result."""
    stamp(root).unlink(missing_ok=True)
    commit = committed(root)
    version = one_version(root)
    changelog_section(version, root)
    if SKIP_MARK.search(git("log", "-1", "--format=%B", root=root)):
        raise Refused("The commit message tells GitHub to skip the run, so the tag would start nothing")
    if git("tag", "--list", f"v{version}", root=root):
        raise Refused(f"The tag v{version} exists. A tag is never moved or used again: raise the version")
    refuse_not_higher(version, git("tag", "--list", "v*", root=root).split())
    print(f"Checking {APP_NAME} {version} at {commit}")
    return commit


def passed(root: Path = ROOT, commit: str = "") -> None:
    if committed(root) != commit:
        raise Refused("Another commit was made while the checks ran. Run make release-check again")
    stamp(root).write_text(commit + "\n", encoding="utf-8")
    print(f"make release-check passed for {commit}. Next: make release-tag")


def tag(root: Path = ROOT) -> None:
    commit = committed(root)
    record = stamp(root)
    if not record.is_file():
        raise Refused("make release-check has not passed. Run it first")
    if (checked := record.read_text(encoding="utf-8").strip()) != commit:
        raise Refused(f"make release-check passed for {checked}, not for this commit {commit}. Run it again")
    version = one_version(root)
    if git("ls-remote", "--tags", "origin", f"refs/tags/v{version}", root=root):
        raise Refused(f"GitHub already has the tag v{version}. Raise the version")
    git("tag", "--no-sign", f"v{version}", commit, root=root)
    print(f"Created the tag v{version}. Push the branch, then only this tag:\n"
          f"  git push origin main\n  git push origin v{version}")


# The signing plan


def signing_plan(present: Mapping[str, bool]) -> tuple[str, str, list[str]]:
    """How macOS and Windows are signed, and what to say about it. It knows only which values are
    set. Half a set of Apple's stops the release; half of Azure's counts as none."""
    def complete(names: tuple[str, ...]) -> bool:
        have = [name for name in names if present.get(name)]
        if have and len(have) < len(names):
            missing = ", ".join(name for name in names if name not in have)
            raise Refused(f"{', '.join(have)} set, but not {missing}. Set all of them or none")
        return bool(have)

    apple_id, api_key, certificate = (complete(names) for names in (MAC_APPLE_ID, MAC_API_KEY, MAC_CERTIFICATE))
    messages = []
    if not certificate:
        macos = "ad-hoc"
        messages.append("::warning::APPLE_CERTIFICATE is not set: the macOS app gets an ad-hoc signature, "
                        "and Gatekeeper asks before its first start")
        if apple_id or api_key:
            messages.append("::warning::Apple notarizes only apps signed with a Developer ID certificate, "
                            "so the login for the notary service is not used")
    elif apple_id:
        macos = "apple-id"
    elif api_key:
        macos = "api-key"
    else:
        macos = "developer-id"
        messages.append("::warning::No login for Apple's notary service is set: the macOS app is signed with "
                        "the Developer ID certificate, but not notarized")
    if missing := [name for name in AZURE if not present.get(name)]:
        windows = "none"
        messages.append("::notice::The Windows installers get no Authenticode signature, because these are "
                        f"not set: {', '.join(missing)}. Their Sigstore bundles prove where they come from")
    else:
        windows = "authenticode"
    return macos, windows, messages


# Release notes

SIGNATURES = {
    "ad-hoc": "an ad-hoc signature, not notarized by Apple",
    "developer-id": "signed with DevSolux's Developer ID certificate, not notarized by Apple",
    "apple-id": "signed with DevSolux's Developer ID certificate and notarized by Apple",
    "api-key": "signed with DevSolux's Developer ID certificate and notarized by Apple",
    "none": "no Authenticode signature",
    "authenticode": "Authenticode signature by DevSolux with a timestamp",
}


def release_notes(changes: str, version: str, macos: str, windows: str, repository: str) -> str:
    example = f"{APP_NAME}-{version}-linux-x86_64.AppImage"
    first_start = []
    if macos in {"ad-hoc", "developer-id"}:
        first_start.append(
            "- **macOS** blocks the downloaded app. Move it to Applications and open it once. Then open "
            "System Settings, Privacy & Security, and choose Open Anyway.")
    if windows == "none":
        first_start.append(
            "- **Windows** may show \"Windows protected your PC\". Choose More info, then Run anyway.")
    first_start.append("- **Linux**: make the AppImage executable, for example with "
                       f"`chmod +x {example}`, and start it.")
    return "\n".join([
        changes, "",
        "## Install and update", "",
        "Download the `.dmg`, `.exe` or `.AppImage` for your computer below. To update, install it over the "
        "version you have, or replace the AppImage, unless the notes above say otherwise. Your knowledge and "
        "settings stay. Quit Huda first with \"Quit Huda and Core\", and quit the AI clients that use it.", "",
        "SoluxHub, the DevSolux launcher, installs and updates Huda on macOS, Linux and Windows. It is not "
        "publicly available yet. Huda itself never looks for a new version.", "",
        "The first start of a downloaded copy:", "", *first_start, "",
        "## Signatures", "",
        f"- **macOS**: {SIGNATURES[macos]}",
        f"- **Windows**: {SIGNATURES[windows]}",
        "- **Linux**: no signature of the operating system",
        f"- **Every file**: a Sigstore bundle, `<file>{BUNDLE}`. `{CHECKSUMS}` lists the checksums.", "",
        "Check a file with [cosign](https://docs.sigstore.dev/cosign/system_config/installation/):", "",
        "```sh",
        f"cosign verify-blob --bundle {example}{BUNDLE} \\",
        f"  --certificate-identity https://github.com/{repository}/.github/workflows/release.yml@refs/tags/v{version} \\",
        "  --certificate-oidc-issuer https://token.actions.githubusercontent.com \\",
        f"  {example}",
        "```", ""])


# The first job of the workflow


def published_releases(repository: str) -> list[str]:
    try:
        result = subprocess.run(
            ["gh", "api", "--paginate", f"repos/{repository}/releases?per_page=100",
             "--jq", ".[] | select((.draft or .prerelease) | not) | .tag_name"],
            capture_output=True, text=True, check=False, timeout=120)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise Refused(f"The published releases could not be read: {error}") from None
    if result.returncode != 0:
        raise Refused(f"The published releases could not be read: {result.stderr.strip()}")
    return result.stdout.split()


def prepare(environ: Mapping[str, str], root: Path = ROOT) -> None:
    """Stops a release that must not be built. A dry run stops only for versions that disagree or
    a signing set that is not complete; everything else is a notice, because there is no tag and
    the version may already be published."""
    version = one_version(root)
    pushed_tag = environ["GITHUB_EVENT_NAME"] == "push"
    changes = "No changelog section."

    def the_tag() -> None:
        name = environ["GITHUB_REF_NAME"]
        if environ["GITHUB_REF_TYPE"] != "tag" or not re.fullmatch("v" + STABLE.pattern.removeprefix("v?"), name):
            raise Refused(f"'{name}' is not a tag v followed by MAJOR.MINOR.PATCH")
        if name != f"v{version}":
            raise Refused(f"The tag {name} is not the version {version} of Cargo.toml")

    def on_the_default_branch() -> None:
        branch, commit = environ["DEFAULT_BRANCH"], environ["GITHUB_SHA"]
        if git("rev-list", "--max-count=1", commit, f"^refs/remotes/origin/{branch}", root=root):
            raise Refused(f"{commit} is not on {branch}")

    def in_the_changelog() -> None:
        nonlocal changes
        changes = changelog_section(version, root)

    def higher() -> None:
        refuse_not_higher(version, published_releases(environ["GITHUB_REPOSITORY"]))

    for check in (the_tag, on_the_default_branch, higher, in_the_changelog):
        try:
            check()
        except Refused as reason:
            if pushed_tag:
                raise
            print(f"::notice::Dry run, not a release: {reason}")

    macos, windows, messages = signing_plan(
        {name: environ.get(f"HAS_{name}") == "true"
         for name in (*MAC_CERTIFICATE, *MAC_APPLE_ID, *MAC_API_KEY, *AZURE)})
    print("\n".join(messages))
    with open(environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
        stream.write(f"version={version}\nmacos-signing={macos}\nwindows-signing={windows}\n")
    with open(environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as stream:
        stream.write(f"## {APP_NAME} {version}: {'release' if pushed_tag else 'dry run'}\n\n"
                     f"| Files | Signature |\n| --- | --- |\n| macOS | {SIGNATURES[macos]} |\n"
                     f"| Windows | {SIGNATURES[windows]} |\n| Linux | none of the operating system |\n"
                     "| all | Sigstore, without a stored key |\n")
    notes = release_notes(changes, version, macos, windows, environ["GITHUB_REPOSITORY"])
    (root / "dist").mkdir(exist_ok=True)
    (root / "dist/release-notes.md").write_text(notes, encoding="utf-8")


def main(arguments: list[str]) -> int:
    match arguments:
        case ["version"]:
            print(one_version())
        case ["start"]:
            start()
        case ["passed", commit]:
            passed(commit=commit)
        case ["tag"]:
            tag()
        case ["prepare"]:
            prepare(os.environ)
        case _:
            print(__doc__, file=sys.stderr)
            return 2
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except Refused as error:
        prefix = "::error::" if os.environ.get("GITHUB_ACTIONS") == "true" else "error: "
        print(f"{prefix}{error}", file=sys.stderr if prefix == "error: " else sys.stdout)
        raise SystemExit(1) from None
