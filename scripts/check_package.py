#!/usr/bin/env python3
"""Checks finished files instead of trusting the exit code of the build.

    check_package.py TARGET --signing KIND             the files in dist/TARGET, on their own system
    check_package.py TARGET --signing KIND --desktop   macOS: also opens the desktop and quits it
    check_package.py TARGET --signing KIND --previous  macOS: the newest published release must not
                                                       have a stronger signature than KIND

KIND is what `scripts/release.py prepare` planned: a case of package_desktop.py for macOS,
"authenticode" or "none" for Windows, "none" for Linux. Every file is unpacked into a temporary
folder. The desktop starts from there with a temporary home folder, so no installed app, no user
data and no keychain is touched. scripts/check_installer.py checks an installation on Windows.
"""

import argparse
import json
import os
from pathlib import Path
import plistlib
import re
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import time

from package_desktop import (GLIBC, MAC_TEAM, ROOT, TARGETS, check_binary, metadata, native_host, output_of,
                             program_names)
from release_files import package_names

# SoluxHub's limits for an unpacked macOS app.
MAX_ENTRIES = 100_000
MAX_BYTES = 2_000_000_000
MAX_RATIO = 10
# The strength of a macOS signature. A release never has a weaker one than the release before.
STRENGTH = {"none": 0, "ad-hoc": 1, "developer-id": 2, "apple-id": 3, "api-key": 3}
STRENGTH_NAMES = ("no signature", "an ad-hoc signature", "a Developer ID signature",
                  "a Developer ID signature with notarization")


def require(condition: object, message: str) -> None:
    if not condition:
        raise ValueError(message)


def succeeds(*args: str | Path) -> bool:
    return subprocess.run([str(arg) for arg in args], capture_output=True, check=False, timeout=300).returncode == 0


def check_version(program: Path, *before: str, home: Path) -> None:
    """Starts a finished program once. It only prints its version, so it opens no profile."""
    printed = subprocess.run([str(program), *before, "--version"], capture_output=True, text=True, check=False,
                             timeout=120, env={**os.environ, "HOME": str(home), "USERPROFILE": str(home)})
    version = metadata()["version"]
    require(printed.returncode == 0 and version in printed.stdout.split(),
            f"{program.name} does not start or is not version {version}: {printed.stdout}{printed.stderr}")
    print(f"started: {program.name} {version}")


# macOS


def check_archive(archive: Path) -> None:
    """What SoluxHub accepts: only the app, only folders, files and links that stay inside it."""
    with tarfile.open(archive) as content:
        members = content.getmembers()
    names = [member.name.rstrip("/") for member in members]
    require(len(names) <= MAX_ENTRIES, f"{archive.name} has {len(names)} entries")
    require({name.split("/")[0] for name in names} == {"Huda.app"}, f"{archive.name} holds more than Huda.app")
    require(len({name.casefold() for name in names}) == len(names), "Two names differ only in upper and lower case")
    for member in members:
        path = Path(member.name)
        require(member.isdir() or member.isreg() or member.issym(), f"{path} is no folder, file or link")
        require(not path.is_absolute() and ".." not in path.parts and not path.name.startswith("._"),
                f"{path} does not belong into the archive")
        if member.issym():
            target = Path(os.path.normpath(path.parent / member.linkname))
            require(not Path(member.linkname).is_absolute() and target.parts[0] == "Huda.app",
                    f"The link {path} leaves the app")
    size = sum(member.size for member in members)
    require(size <= min(MAX_BYTES, MAX_RATIO * archive.stat().st_size), f"{archive.name} unpacks to {size} bytes")


def signature(path: Path) -> dict[str, object]:
    """What codesign says about a signature. Empty for a file without one."""
    result = subprocess.run(["codesign", "--display", "--verbose=4", str(path)], capture_output=True, text=True,
                            check=False, timeout=120)
    if result.returncode != 0:
        return {}
    lines = [line.partition("=") for line in result.stderr.splitlines() if "=" in line]
    fields: dict[str, object] = {name: value for name, _, value in lines}
    fields["authorities"] = [value for name, _, value in lines if name == "Authority"]
    flags = re.search(r"flags=0x[0-9a-f]+\(([^)]*)\)", result.stderr)
    fields["flags"] = flags[1].split(",") if flags else []
    return fields


def check_signature(path: Path, identifier: str | None, signing: str, *, runtime: bool = True) -> None:
    found = signature(path)
    require(found, f"{path.name} has no signature")
    if identifier:
        require(found.get("Identifier") == identifier, f"{path.name} is signed as {found.get('Identifier')}")
    if signing == "ad-hoc":
        require(found.get("Signature") == "adhoc", f"{path.name} has no ad-hoc signature")
        require("runtime" not in found["flags"], f"{path.name} has the hardened runtime with an ad-hoc signature")
        return
    authorities = found["authorities"]
    require(authorities and str(authorities[0]).startswith("Developer ID Application: "),
            f"{path.name} is not signed with a Developer ID certificate")
    require(found.get("TeamIdentifier") == MAC_TEAM, f"{path.name} is not signed by the team {MAC_TEAM}")
    require(found.get("Timestamp"), f"{path.name} has no secure timestamp")
    require(not runtime or "runtime" in found["flags"], f"{path.name} does not have the hardened runtime")


def check_app(app: Path, target: str, signing: str, home: Path) -> None:
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    product = metadata()
    require(info["CFBundleIdentifier"] == product["id"], f"The bundle ID is {info['CFBundleIdentifier']}")
    require(info["CFBundleShortVersionString"] == product["version"],
            f"The app has version {info['CFBundleShortVersionString']}")
    minimum = tuple(map(int, info["LSMinimumSystemVersion"].split(".")))
    require(minimum <= (14, 4), "The app needs a newer macOS than SoluxHub")
    executables = [path for path in app.rglob("*") if path.is_file() and not path.is_symlink()
                   and path.stat().st_mode & stat.S_IXUSR]
    require({path.name for path in executables} == set(program_names(target)),
            f"Unexpected programs in the app: {sorted(path.name for path in executables)}")
    for path in executables:
        check_binary(path, target)
    require(succeeds("codesign", "--verify", "--deep", "--strict", app), "The signature of the app is not valid")
    check_signature(app, product["id"], signing)
    check_signature(app / "Contents/MacOS/huda", f"{product['id']}.helper", signing)
    if STRENGTH[signing] == 3:
        output_of("xcrun", "stapler", "validate", app)
        output_of("spctl", "--assess", "--type", "execute", "--verbose=4", app)
    for name in program_names(target):
        check_version(app / "Contents/MacOS" / name, home=home)


def check_mac(folder: Path, target: str, signing: str, desktop: bool) -> None:
    archive, image = (folder / name for name in package_names(metadata()["version"], target))
    check_archive(archive)
    with tempfile.TemporaryDirectory(prefix="huda-check-") as temporary:
        # Without links, so that a path compares equal to the one macOS reports for a process.
        work = Path(temporary).resolve()
        home = work / "home"
        home.mkdir()
        output_of("tar", "-xzf", archive, "-C", work)
        app = work / "Huda.app"
        check_app(app, target, signing, home)
        require(succeeds("codesign", "--verify", "--strict", image), f"The signature of {image.name} is not valid")
        check_signature(image, None, signing, runtime=False)
        if STRENGTH[signing] == 3:
            output_of("xcrun", "stapler", "validate", image)
            output_of("spctl", "--assess", "--type", "open", "--context", "context:primary-signature",
                      "--verbose=4", image)
        volume = work / "image"
        output_of("hdiutil", "attach", image, "-nobrowse", "-readonly", "-mountpoint", volume)
        try:
            output_of("diff", "-r", app, volume / "Huda.app")
        finally:
            output_of("hdiutil", "detach", volume, "-force")
        if desktop:
            open_desktop(app, home)


QUIT = """ObjC.import('AppKit');
function run(argv) {
  const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(parseInt(argv[0]));
  return app.isNil() ? 'not an app yet' : String(app.terminate);
}"""


def open_desktop(app: Path, home: Path) -> None:
    """Opens the desktop from the unpacked app and asks it to quit the way macOS does."""
    process = subprocess.Popen([str(app / "Contents/MacOS/huda-desktop")], cwd=home,
                               env={"HOME": str(home), "PATH": "/usr/bin:/bin", "TMPDIR": str(home)},
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        time.sleep(8)
        require(process.poll() is None, "The desktop ended by itself")
        answer = output_of("osascript", "-l", "JavaScript", "-e", QUIT, process.pid).strip()
        require(answer == "true", f"macOS could not ask the desktop to quit: {answer}")
        printed, _ = process.communicate(timeout=20)
        require(process.returncode == 0, f"The desktop ended with {process.returncode}: {printed}")
    finally:
        if process.poll() is None:
            process.send_signal(signal.SIGKILL)
            process.wait()
    left = [line for line in output_of("ps", "-Ao", "command=").splitlines() if line.startswith(str(app))]
    require(not left, f"Still running after the desktop quit: {left}")
    require((home / ".devsolux/huda").is_dir(), "The desktop did not use the temporary home folder")
    print("started and quit: the desktop")


def published_app(target: str, repository: str, folder: Path) -> tuple[str, str] | None:
    """Tag and file name of the macOS app of this architecture in the newest published stable
    release that has one, also under an older name."""
    arm = r"aarch64|arm64" if target == "macos-aarch64" else r"x86_64|x64|amd64|intel"
    releases = json.loads(output_of("gh", "api", f"repos/{repository}/releases?per_page=100"))
    stable = [release for release in releases if not release["draft"] and not release["prerelease"]
              and re.fullmatch(r"v\d+\.\d+\.\d+", release["tag_name"])]
    stable.sort(key=lambda release: tuple(map(int, release["tag_name"][1:].split("."))), reverse=True)
    for release in stable:
        for ending in (".app.tar.gz", ".dmg"):
            for asset in release["assets"]:
                name = asset["name"]
                if name.endswith(ending) and re.search(rf"[-_.]({arm})[-_.]", name) \
                        and re.search(r"macos|darwin|apple", name):
                    output_of("gh", "release", "download", release["tag_name"], "--repo", repository,
                              "--pattern", name, "--dir", folder, timeout=600)
                    return release["tag_name"], name
    return None


def strength_of(download: Path, work: Path) -> int:
    """How the app inside a downloaded archive or disk image is signed."""
    volume = work / "volume"
    volume.mkdir()
    image = download.suffix == ".dmg"
    if image:
        output_of("hdiutil", "attach", download, "-nobrowse", "-readonly", "-mountpoint", volume)
    else:
        output_of("tar", "-xzf", download, "-C", volume)
    try:
        [app] = volume.glob("*.app")
        found = signature(app)
        if not found:
            return 0
        if not any(str(name).startswith("Developer ID Application") for name in found["authorities"]):
            return 1
        stapled = succeeds("xcrun", "stapler", "validate", app) or \
            (image and succeeds("xcrun", "stapler", "validate", download))
        return 3 if stapled else 2
    finally:
        if image:
            output_of("hdiutil", "detach", volume, "-force")


def check_previous(target: str, signing: str, repository: str) -> None:
    """SoluxHub refuses an update whose signature is weaker than that of the installed app."""
    with tempfile.TemporaryDirectory(prefix="huda-previous-") as temporary:
        work = Path(temporary)
        published = published_app(target, repository, work)
        if published is None:
            print(f"No published stable release has a macOS app for {target}: nothing to compare")
            return
        tag, name = published
        before = strength_of(work / name, work)
    planned = STRENGTH[signing]
    require(planned >= before, f"{name} of {tag} has {STRENGTH_NAMES[before]}. This release would only have "
                               f"{STRENGTH_NAMES[planned]}, and SoluxHub would refuse it")
    print(f"{tag} has {STRENGTH_NAMES[before]}, this release gets {STRENGTH_NAMES[planned]}")


# Linux


def check_linux(folder: Path, target: str) -> None:
    [name] = package_names(metadata()["version"], target)
    image = folder / name
    check_binary(image, target)
    with image.open("rb") as stream:
        require(stream.read(11)[8:] == b"AI\x02", f"{name} is not an AppImage of type 2")
    require(output_of(image, "--appimage-updateinformation").strip() == "", f"{name} contains update information")
    needed = subprocess.run(["readelf", "--dynamic", "--wide", str(image)], capture_output=True, text=True, check=True)
    require("NEEDED" not in needed.stdout, f"The runtime of {name} is not static")
    with tempfile.TemporaryDirectory(prefix="huda-check-") as temporary:
        work = Path(temporary)
        subprocess.run([str(image), "--appimage-extract"], cwd=work, check=True, timeout=300, stdout=subprocess.DEVNULL)
        content = work / "squashfs-root"
        library_names = {path.name for path in (content / "usr/lib").iterdir()}
        require((content / "usr/share/X11/xkb/rules/evdev").is_file(), f"{name} has no keyboard layouts")
        for path in (*(content / "usr/bin").iterdir(), *(content / "usr/lib").glob("*/*")):
            check_binary(path, target)
            linked = re.findall(r"\(NEEDED\).*\[(.+)\]", output_of("readelf", "--dynamic", "--wide", path))
            if missing := [one for one in linked if one not in library_names and not GLIBC.fullmatch(one)]:
                raise ValueError(f"{path.name} needs {', '.join(missing)}, which the AppImage does not contain")
        output_of("desktop-file-validate", content / f"{metadata()['id']}.desktop")
        # Through the AppImage itself. Containers have no FUSE, and this way none is needed.
        check_version(image, "--appimage-extract-and-run", home=work)
        for program in program_names(target):
            check_version(content / "usr/bin" / program, home=work)


# Windows


def check_authenticode(files: list[Path], signing: str) -> None:
    """Every file has a valid signature with a timestamp, or, without Authenticode, none at all."""
    script = ("$input | ForEach-Object { $s = Get-AuthenticodeSignature -LiteralPath $_; "
              "'{0} {1}' -f $s.Status, ($null -ne $s.TimeStamperCertificate) }")
    printed = subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script],
                             input="\n".join(map(str, files)), capture_output=True, text=True, check=True, timeout=300)
    expected = "Valid True" if signing == "authenticode" else "NotSigned False"
    states = printed.stdout.split("\n")[:len(files)]
    require(len(states) == len(files), "Get-AuthenticodeSignature did not answer for every file")
    for path, state in zip(files, states, strict=True):
        require(state.strip() == expected, f"{path.name}: signature and timestamp are '{state.strip()}', "
                                           f"the plan is '{expected}'")
        print(f"checked: {path.name}, {signing}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("--signing", choices=[*STRENGTH, "authenticode"], required=True)
    parser.add_argument("--desktop", action="store_true")
    parser.add_argument("--previous", action="store_true")
    args = parser.parse_args()
    native_host(args.target)
    system = TARGETS[args.target].system
    if args.previous:
        check_previous(args.target, args.signing, os.environ["GITHUB_REPOSITORY"])
        return 0
    folder = ROOT / "dist" / args.target
    names = package_names(metadata()["version"], args.target)
    require(sorted(path.name for path in folder.iterdir()) == sorted(names), f"{folder} does not hold exactly {names}")
    if system == "Darwin":
        check_mac(folder, args.target, args.signing, args.desktop)
    elif system == "Linux":
        check_linux(folder, args.target)
    else:
        check_authenticode([folder / name for name in names], args.signing)
    print(f"{args.target}: the finished files match the plan ({args.signing})")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
        prefix = "::error::" if os.environ.get("GITHUB_ACTIONS") == "true" else "error: "
        print(f"{prefix}{error}")
        raise SystemExit(1) from None
