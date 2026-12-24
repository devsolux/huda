#!/usr/bin/env python3
"""The files of a release: their names, and whether a folder holds exactly them.

    release_files.py names VERSION           print every file of a published release
    release_files.py packages VERSION DIR    DIR holds the packages and nothing else
    release_files.py list VERSION DIR        the same, then write SHA256SUMS
    release_files.py signed VERSION DIR      DIR holds the packages, SHA256SUMS and every bundle

A missing, an additional and a wrongly named file are all refused. The release workflow's collect
job, scripts/package_desktop.py and the tests use this one list. SoluxHub finds a package only by
its exact name, so a name here never changes.
"""

import hashlib
from pathlib import Path
import re
import sys

APP_NAME = "Huda"
CHECKSUMS = "SHA256SUMS"
BUNDLE = ".sigstore.json"
# SoluxHub reads neither a bundle nor a checksum list that is larger.
MAX_PROOF_BYTES = 64 * 1024
# What each target publishes. A Windows program is always the installer.
TARGET_FILES = {
    "linux-x86_64": (".AppImage",),
    "linux-aarch64": (".AppImage",),
    "macos-aarch64": (".app.tar.gz", ".dmg"),
    "macos-x86_64": (".app.tar.gz", ".dmg"),
    "windows-x64": (".exe",),
    "windows-arm64": (".exe",),
}


def package_names(version: str, target: str) -> list[str]:
    if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", version):
        raise ValueError(f"'{version}' is not MAJOR.MINOR.PATCH")
    return [f"{APP_NAME}-{version}-{target}{ending}" for ending in TARGET_FILES[target]]


def all_packages(version: str) -> list[str]:
    return sorted(name for target in TARGET_FILES for name in package_names(version, target))


def release_names(version: str) -> list[str]:
    """Every file of a published release."""
    listed = [*all_packages(version), CHECKSUMS]
    return sorted([*listed, *(name + BUNDLE for name in listed)])


def require_exactly(folder: Path, expected: list[str]) -> None:
    """Refuses a folder with a missing, an additional or an empty file, or with a folder in it."""
    present = {path.name for path in folder.iterdir()}
    problems = [f"missing: {name}" for name in sorted(set(expected) - present)]
    problems += [f"not part of a release: {name}" for name in sorted(present - set(expected))]
    for name in sorted(present & set(expected)):
        path = folder / name
        if path.is_symlink() or not path.is_file():
            problems.append(f"not a regular file: {name}")
        elif path.stat().st_size == 0:
            problems.append(f"empty: {name}")
        elif name.endswith((BUNDLE, CHECKSUMS)) and path.stat().st_size > MAX_PROOF_BYTES:
            problems.append(f"larger than 64 KiB: {name}")
    if problems:
        raise ValueError(f"{folder} does not hold the files of a release\n  " + "\n  ".join(problems))


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def write_checksums(folder: Path, names: list[str]) -> Path:
    """The list in the format of sha256sum, with LF on every system."""
    output = folder / CHECKSUMS
    lines = [f"{digest(folder / name)}  {name}\n" for name in sorted(names)]
    output.write_text("".join(lines), encoding="utf-8", newline="\n")
    return output


def main(arguments: list[str]) -> int:
    match arguments:
        case ["names", version]:
            print("\n".join(release_names(version)))
        case ["packages", version, folder]:
            require_exactly(Path(folder), all_packages(version))
        case ["list", version, folder]:
            require_exactly(Path(folder), all_packages(version))
            print(write_checksums(Path(folder), all_packages(version)).read_text(encoding="utf-8"), end="")
        case ["signed", version, folder]:
            require_exactly(Path(folder), release_names(version))
        case _:
            print(__doc__, file=sys.stderr)
            return 2
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (ValueError, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        raise SystemExit(1) from None
