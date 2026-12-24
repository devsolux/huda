#!/usr/bin/env python3
"""Installs, updates and uninstalls a finished Windows installer the way SoluxHub does.

    check_installer.py INSTALLER VERSION SIGNING

Only for a runner of the release workflow: it installs Huda for the current user and removes it
again. VERSION is the version of the release. SIGNING is "authenticode" or "none". It needs
Windows on the installer's own architecture and only the standard library.
"""

import os
from pathlib import Path
import subprocess
import sys
import time

from check_package import check_authenticode, check_version, require
from package_desktop import check_binary, metadata

SWITCHES = ("/S", "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER")


def values(key: str) -> dict[str, tuple[object, int]] | None:
    """Every value of a key of the current user with its type, or None without the key."""
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as opened:
            found = [winreg.EnumValue(opened, index) for index in range(winreg.QueryInfoKey(opened)[1])]
    except FileNotFoundError:
        return None
    return {name: (value, kind) for name, value, kind in found}


def install(installer: Path, *switches: str) -> None:
    # Longer than any installation takes; a window that waits for an answer ends here.
    result = subprocess.run([str(installer), *SWITCHES, *switches], check=False, timeout=600)
    require(result.returncode == 0, f"{installer.name} {' '.join(switches)} ended with {result.returncode}")


def running() -> list[str]:
    listing = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, check=True, timeout=120)
    return [line for line in listing.stdout.splitlines() if line.lower().startswith('"huda')]


def check_installed(folder: Path, key: str, target: str, version: str, signing: str) -> None:
    import winreg
    program = folder / "huda-desktop.exe"
    found = values(key)
    require(found == {"Version": (version, winreg.REG_SZ), "Program": (str(program), winreg.REG_SZ)},
            f"HKEY_CURRENT_USER\\{key} holds {found}")
    require(not running(), "The installer started Huda")
    programs = [folder / "huda.exe", program]
    for path in programs:
        check_binary(path, target)
        check_version(path, home=folder.parent)
    check_authenticode([*programs, folder / "unins000.exe"], signing)


def main(arguments: list[str]) -> int:
    if len(arguments) != 3 or sys.platform != "win32" or os.environ.get("GITHUB_ACTIONS") != "true":
        print(__doc__, file=sys.stderr)
        return 2
    installer, version, signing = Path(arguments[0]).resolve(), arguments[1], arguments[2]
    target = "windows-arm64" if installer.stem.endswith("-windows-arm64") else "windows-x64"
    folder = Path(os.environ["LOCALAPPDATA"]) / "Programs/Huda"
    key = f"Software\\SoluxHub\\Apps\\{metadata()['id']}"
    require(not folder.exists() and values(key) is None, "Huda is already installed here")

    install(installer)
    check_installed(folder, key, target, version, signing)
    print("installed")
    # An update finds the older version and keeps the folder.
    install(installer, "/UPDATE")
    check_installed(folder, key, target, version, signing)
    print("updated")

    subprocess.run([str(folder / "unins000.exe"), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"], check=True,
                   timeout=600)
    # The uninstaller continues from a copy of itself after this process has ended.
    deadline = time.monotonic() + 120
    while (folder.exists() or values(key) is not None) and time.monotonic() < deadline:
        time.sleep(1)
    require(values(key) is None, "The uninstaller left the registry key")
    require(not folder.exists(), "The uninstaller left files")
    print(f"{installer.name}: installed, updated and uninstalled")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"::error::{error}")
        raise SystemExit(1) from None
