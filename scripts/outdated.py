#!/usr/bin/env python3
"""Reports newer versions of the actions and tools that the repository pins (`make audit`).

It only reports: an old version alone is no failure. Not being able to ask is one. Needs the
GitHub CLI and a network. `cargo update --dry-run` reports the crates.
"""

import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
# File, the pinned version in it, its repository, and how that spells the version as a tag.
TOOLS = (
    (".github/workflows/release.yml", r"cosign-release: (v[\d.]+)", "sigstore/cosign", "{}"),
    ("scripts/install_inno.ps1", r"\$Version = '([\d.]+)'", "jrsoftware/issrc", "is-{}"),
    ("scripts/package_desktop.py", r"type2-runtime/releases/download/(\d+)/", "AppImage/type2-runtime", "{}"),
    ("packaging/linux/Dockerfile", r"rustup/archive/([\d.]+)/", "rust-lang/rustup", "{}"),
    ("rust-toolchain.toml", r'channel = "([\d.]+)"', "rust-lang/rust", "{}"),
)


def newest(repository: str) -> str:
    """The highest version among the tags. Not every project publishes releases on GitHub."""
    result = subprocess.run(["gh", "api", f"repos/{repository}/tags?per_page=100"], capture_output=True, text=True,
                            check=False, timeout=60)
    if result.returncode != 0:
        raise SystemExit(f"error: the versions of {repository} could not be read: {result.stderr.strip()}")
    # A preview is no newer version. Inno Setup marks one by a fourth number, the others by a word.
    versions = [tag["name"] for tag in json.loads(result.stdout)
                if re.fullmatch(r"(v|is-)?\d+([._]\d+){0,2}", tag["name"])]
    return max(versions, key=lambda name: tuple(map(int, re.findall(r"\d+", name))))


def main() -> None:
    workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
    pinned = {("/".join(name.split("/")[:2]), version)
              for name, version in re.findall(r"uses: ([\w./-]+)@[0-9a-f]{40} # (v[\d.]+)", workflow)}
    for file, pattern, repository, spelling in TOOLS:
        match = re.search(pattern, (ROOT / file).read_text(encoding="utf-8"))
        if not match:
            raise SystemExit(f"error: {file} does not name a version of {repository}")
        version = match[1].replace(".", "_") if repository == "jrsoftware/issrc" else match[1]
        pinned.add((repository, spelling.format(version)))
    old = 0
    for repository, version in sorted(pinned):
        if (latest := newest(repository)) != version:
            old += 1
            print(f"outdated: {repository} {version}, newest {latest}")
    print(f"{len(pinned)} pinned actions and tools, {old} outdated")


if __name__ == "__main__":
    main()
