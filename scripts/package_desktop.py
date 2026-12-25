#!/usr/bin/env python3
"""Packs built programs into the files of a release (scripts/release_files.py lists the names).

    package_desktop.py TARGET                    every file of TARGET, in dist/TARGET
    package_desktop.py TARGET --signing KIND     the same on macOS, signed as the plan says
    package_desktop.py TARGET --step STEP        one part of a Windows installer that gets
                                                 Authenticode signatures between the parts
    package_desktop.py TARGET --app              only Huda.app, in dist/TARGET
    package_desktop.py TARGET --dev-app          the debug build as Huda.app, below target/
    package_desktop.py --delete-signing-files    removes a temporary keychain that was left

It compiles nothing, installs nothing and touches no user data. It needs Python 3.13 or newer and
the system's own tools: codesign, hdiutil and xcrun on macOS; mksquashfs, ldd and dpkg-query on
Ubuntu; Inno Setup 7.1 (HUDA_ISCC) on Windows.

--signing is a case of docs/release.md, Signing: ad-hoc (the default), developer-id, apple-id or
api-key. The last two are also notarized. Each case reads only its own variables, and a value that
is missing or does not work ends the run: it never falls back to a weaker signature.
"""

import argparse
import base64
import binascii
from collections.abc import Iterator, Mapping, Sequence
import contextlib
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import secrets
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
import urllib.request

import release_files

ROOT = Path(__file__).resolve().parents[1]
AMD64 = frozenset({"x86_64", "amd64"})
ARM64 = frozenset({"arm64", "aarch64"})


@dataclass(frozen=True)
class Target:
    triple: str
    system: str
    machines: frozenset[str]  # the computers that pack it


TARGETS = {
    "linux-x86_64": Target("x86_64-unknown-linux-gnu", "Linux", AMD64),
    "linux-aarch64": Target("aarch64-unknown-linux-gnu", "Linux", ARM64),
    "macos-aarch64": Target("aarch64-apple-darwin", "Darwin", ARM64),
    "macos-x86_64": Target("x86_64-apple-darwin", "Darwin", AMD64),
    "windows-x64": Target("x86_64-pc-windows-msvc", "Windows", AMD64),
    # Cross-compiled: Azure's signing action does not run on an ARM runner.
    "windows-arm64": Target("aarch64-pc-windows-msvc", "Windows", AMD64),
}

# The names of the signing secrets are the same in every project.
MAC_CERTIFICATE = ("APPLE_CERTIFICATE", "APPLE_CERTIFICATE_PASSWORD")
MAC_APPLE_ID = ("APPLE_ID", "APPLE_PASSWORD", "APPLE_TEAM_ID")
MAC_API_KEY = ("APPLE_API_KEY", "APPLE_API_ISSUER", "APPLE_API_PRIVATE_KEY")
MAC_SIGNING = {
    "ad-hoc": (),
    "developer-id": MAC_CERTIFICATE,
    "apple-id": (*MAC_CERTIFICATE, *MAC_APPLE_ID),
    "api-key": (*MAC_CERTIFICATE, *MAC_API_KEY),
}
# Kept byte for byte; every other value loses surrounding whitespace, such as a final newline.
PASSWORDS = frozenset({"APPLE_CERTIFICATE_PASSWORD", "APPLE_PASSWORD"})
# The team of the owner's Developer ID. SoluxHub accepts no other.
MAC_TEAM = "BJN7MCFNM8"
MINIMUM_MACOS = "13.0"
# Apple usually answers within minutes. The job's own limit is longer than two of these.
NOTARIZATION_TIMEOUT = "45m"

# The static start program of an AppImage (type 2). It needs no libfuse2 on the user's computer.
APPIMAGE_RUNTIME = "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-"
APPIMAGE_RUNTIME_SHA256 = {
    "x86_64": "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
    "aarch64": "00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444",
}
# What the window library opens while it runs; ldd does not see these. The names are those that
# winit, x11-dl, xkbcommon-dl and wayland-sys ask for.
OPENED_LIBRARIES = (
    "libX11.so.6", "libX11-xcb.so.1", "libxcb.so.1", "libXcursor.so.1", "libXi.so.6",
    "libXrandr.so.2", "libxkbcommon.so.0", "libxkbcommon-x11.so.0",
    "libwayland-client.so.0", "libwayland-cursor.so.0", "libwayland-egl.so.1")
KEYBOARD_LAYOUTS = "/usr/share/X11/xkb"
FONT_LICENSE = "assets/fonts/NotoSansArabic-OFL.txt"
# glibc belongs to the system. So do the graphics drivers, which nothing here links.
GLIBC = re.compile(r"(ld-linux.*|linux-vdso|lib(c|m|dl|rt|pthread|resolv|util))\.so\.\d+")


def metadata(root: Path = ROOT) -> dict[str, str]:
    data = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    app = data["package"]["metadata"]["huda"]
    return {"name": app["product-name"], "id": app["identifier"],
            "version": data["package"]["version"]}


def run(*args: str | Path, timeout: int = 600, env: Mapping[str, str] | None = None) -> None:
    subprocess.run([str(arg) for arg in args], check=True, timeout=timeout, env=env)


def output_of(*args: str | Path, timeout: int = 120) -> str:
    """Standard output and error of a command that has to succeed. codesign prints to the second."""
    result = subprocess.run([str(arg) for arg in args], text=True, timeout=timeout, check=False,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode != 0:
        raise ValueError(f"{Path(str(args[0])).name} {args[1]} failed: {result.stdout.strip()}")
    return result.stdout


def target_directory(root: Path = ROOT) -> Path:
    """Cargo's target directory as `cargo metadata` reports it, so CARGO_TARGET_DIR and
    build.target-dir are honoured. Built binaries are read from <target dir>/<triple>/<profile>/,
    Cargo's artifact layout; nothing below it is assumed."""
    result = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps",
         "--manifest-path", str(root / "Cargo.toml")],
        capture_output=True, text=True, check=True, timeout=120)
    return Path(json.loads(result.stdout)["target_directory"])


def native_host(target: str) -> None:
    wanted = TARGETS[target]
    if platform.system() != wanted.system or platform.machine().lower() not in wanted.machines:
        raise ValueError(f"{target} is not packed on {platform.system()} {platform.machine()}")
    if wanted.system == "Darwin":
        check = subprocess.run(["sysctl", "-in", "sysctl.proc_translated"], text=True,
                               capture_output=True, check=False)
        if check.stdout.strip() == "1":
            raise ValueError("This process runs under Rosetta, not on an Intel Mac")


def check_binary(path: Path, target: str) -> None:
    """Refuses a missing or linked file and a program of another system or architecture. A
    universal macOS program is refused too: every target has its own native one."""
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Expected a regular compiled binary: {path}")
    arm = TARGETS[target].triple.startswith("aarch64")
    with path.open("rb") as source:
        header = source.read(4096)
        valid = False
        if TARGETS[target].system == "Darwin":
            valid = len(header) >= 32 and header[:4] == b"\xcf\xfa\xed\xfe" and \
                struct.unpack_from("<I", header, 4)[0] == (0x0100000C if arm else 0x01000007)
        elif TARGETS[target].system == "Linux":
            valid = len(header) >= 64 and header[:6] == b"\x7fELF\x02\x01" and \
                struct.unpack_from("<H", header, 18)[0] == (183 if arm else 62)
        elif len(header) >= 64 and header[:2] == b"MZ":
            offset = struct.unpack_from("<I", header, 0x3C)[0]
            if 64 <= offset <= 1024 * 1024:
                source.seek(offset)
                valid = source.read(6) == b"PE\0\0" + struct.pack("<H", 0xAA64 if arm else 0x8664)
    if not valid:
        raise ValueError(f"Wrong executable format or architecture for {target}: {path}")


def copy_file(source: Path, destination: Path, executable: bool = False) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    destination.chmod(0o755 if executable else 0o644)


def program_names(target: str) -> tuple[str, str]:
    """The helper (command line, Core and MCP) and the desktop."""
    suffix = ".exe" if TARGETS[target].system == "Windows" else ""
    return f"huda{suffix}", f"huda-desktop{suffix}"


def languages(root: Path = ROOT) -> list[str]:
    """The languages of the desktop: English, which is in the source, and each catalog."""
    return ["en", *sorted(path.stem for path in (root / "desktop/i18n").glob("*.json"))]


def legal_and_build_info(destination: Path, target: str, root: Path = ROOT, *,
                         signing: str = "none") -> None:
    """`signing` is the signature of the operating system: a case of MAC_SIGNING, "authenticode"
    or "none"."""
    destination.mkdir(parents=True, exist_ok=True)
    for name in ("LICENSE", "NOTICE.md"):
        copy_file(root / name, destination / name)
    lock = root / "Cargo.lock"
    if not lock.is_file():
        raise ValueError("A real Cargo.lock is required to identify the packaged dependency resolution")
    copy_file(lock, destination / "Cargo.lock")
    data = {**metadata(root), "target": target,
            "cargo_lock_sha256": hashlib.sha256(lock.read_bytes()).hexdigest(),
            "source_revision": os.environ.get("GITHUB_SHA", "local-unverified"),
            "signed_release": signing not in {"none", "ad-hoc"},
            "notarized": signing in {"apple-id", "api-key"}}
    (destination / "build-info.json").write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


# macOS


def copyright_line(root: Path = ROOT) -> str:
    """The holder exactly as LICENSE names it, for the About panel and Finder."""
    for line in (root / "LICENSE").read_text(encoding="utf-8").splitlines():
        if line.startswith("Copyright"):
            return line.strip()
    raise ValueError("LICENSE names no copyright holder")


def stage_mac(stage: Path, binaries: Path, target: str, root: Path = ROOT, *,
              signing: str = "ad-hoc") -> Path:
    info = metadata(root)
    app = stage / f"{info['name']}.app"
    contents = app / "Contents"
    for name in program_names(target):
        check_binary(binaries / name, target)
        copy_file(binaries / name, contents / "MacOS" / name, executable=True)
    copy_file(root / "assets/icons/huda.icns", contents / "Resources/huda.icns")
    legal_and_build_info(contents / "Resources", target, root, signing=signing)
    plist = {"CFBundleName": info["name"], "CFBundleDisplayName": info["name"],
             "CFBundleIdentifier": info["id"], "CFBundleExecutable": "huda-desktop",
             "CFBundleIconFile": "huda.icns", "CFBundlePackageType": "APPL",
             "CFBundleDevelopmentRegion": "en", "CFBundleLocalizations": languages(root),
             "CFBundleShortVersionString": info["version"], "CFBundleVersion": info["version"],
             "LSMinimumSystemVersion": MINIMUM_MACOS, "NSHighResolutionCapable": True,
             "NSHumanReadableCopyright": copyright_line(root),
             "LSApplicationCategoryType": "public.app-category.productivity"}
    (contents / "Info.plist").write_bytes(plistlib.dumps(plist, sort_keys=True))
    return app


def signing_values(signing: str, environ: Mapping[str, str]) -> dict[str, str]:
    """The variables of this signing case and no others. An empty one is refused."""
    values = {name: environ.get(name, "") if name in PASSWORDS else environ.get(name, "").strip()
              for name in MAC_SIGNING[signing]}
    if missing := [name for name, value in values.items() if not value.strip()]:
        raise ValueError(f"Signing as {signing} needs {', '.join(missing)}")
    if values.get("APPLE_TEAM_ID", MAC_TEAM) != MAC_TEAM:
        raise ValueError(f"APPLE_TEAM_ID is not the team {MAC_TEAM}")
    return values


def decode_base64(name: str, value: str) -> bytes:
    try:
        return base64.b64decode("".join(value.split()), validate=True)
    except binascii.Error:
        raise ValueError(f"{name} is not base64") from None


def signing_files() -> Path:
    """The folder of the temporary keychain and key files. Its path is fixed, so that the release
    can delete it in a step of its own even if this script was ended before it did."""
    return Path(os.environ.get("RUNNER_TEMP") or tempfile.gettempdir()) / "huda-signing"


def security(*args: str | Path) -> None:
    """One command of `security`, given on standard input, so that a password in it is not in the
    list of running programs. A failure names the command and nothing else of it."""
    quoted = []
    for arg in map(str, args):
        if any(character in arg for character in "\n\r\0"):
            raise ValueError(f"security {args[0]}: a value contains a line break")
        escaped = arg.replace("\\", "\\\\").replace('"', '\\"')
        quoted.append(f'"{escaped}"')
    result = subprocess.run(["security", "-i"], input=" ".join(quoted) + "\n", text=True,
                            capture_output=True, check=False, timeout=120)
    if result.returncode != 0:
        raise ValueError(f"security {args[0]} failed with exit status {result.returncode}")


def keychain_search_list() -> list[str]:
    return [line.strip().strip('"')
            for line in output_of("security", "list-keychains", "-d", "user").splitlines() if line.strip()]


def delete_signing_files() -> None:
    """Deleting a keychain also takes it out of the user's search list."""
    folder = signing_files()
    keychain = folder / "huda.keychain-db"
    if keychain.exists():
        run("security", "delete-keychain", keychain, timeout=60)
    shutil.rmtree(folder, ignore_errors=True)
    if folder.exists():
        raise ValueError(f"Could not delete {folder}")


def developer_id_identity(listing: str) -> str:
    """The SHA-1 of the one valid Developer ID Application identity in `security find-identity`
    output, which must belong to MAC_TEAM."""
    identities = re.findall(r'^\s*\d+\) ([0-9A-F]{40}) "Developer ID Application: [^"]*\(([A-Z0-9]{10})\)"$',
                            listing, re.MULTILINE)
    if len(identities) != 1:
        raise ValueError(f"APPLE_CERTIFICATE holds {len(identities)} valid Developer ID Application "
                         "identities; exactly one is required")
    sha1, team = identities[0]
    if team != MAC_TEAM:
        raise ValueError(f"APPLE_CERTIFICATE belongs to another team than {MAC_TEAM}")
    return sha1


@contextlib.contextmanager
def mac_signing_identity(values: Mapping[str, str]) -> Iterator[tuple[str, Path]]:
    """A temporary keychain with a random password that holds only the certificate. It is in the
    user's search list while it is in use, because codesign builds the certificate chain from
    there. Yields the identity's SHA-1 and the keychain."""
    folder = signing_files()
    delete_signing_files()
    folder.mkdir(mode=0o700, parents=True)
    keychain, certificate = folder / "huda.keychain-db", folder / "certificate.p12"
    try:
        certificate.touch(mode=0o600)
        certificate.write_bytes(decode_base64("APPLE_CERTIFICATE", values["APPLE_CERTIFICATE"]))
        password = secrets.token_urlsafe(32)
        security("create-keychain", "-p", password, keychain)
        security("set-keychain-settings", "-lut", "21600", keychain)
        security("unlock-keychain", "-p", password, keychain)
        security("import", certificate, "-k", keychain, "-f", "pkcs12",
                 "-P", values["APPLE_CERTIFICATE_PASSWORD"], "-T", "/usr/bin/codesign")
        certificate.unlink()
        security("set-key-partition-list", "-S", "apple-tool:,apple:,codesign:", "-s",
                 "-k", password, keychain)
        run("security", "list-keychains", "-d", "user", "-s", keychain, *keychain_search_list())
        yield developer_id_identity(
            output_of("security", "find-identity", "-v", "-p", "codesigning", keychain)), keychain
    finally:
        delete_signing_files()


def sign_mac(app: Path, identity: str = "-", keychain: Path | None = None) -> None:
    """From the inside out: the helper, then the app, which seals it and whose own program is the
    desktop. The hardened runtime and the timestamp belong to a Developer ID signature only."""
    bundle_id = plistlib.loads((app / "Contents/Info.plist").read_bytes())["CFBundleIdentifier"]
    command: list[str | Path] = ["codesign", "--force", "--sign", identity]
    if keychain:
        command += ["--keychain", keychain, "--timestamp", "--options", "runtime"]
    run(*command, "--identifier", f"{bundle_id}.helper", app / "Contents/MacOS/huda")
    run(*command, "--identifier", bundle_id, app)


def notary_submission(output: str) -> dict[str, str]:
    """notarytool's JSON answer (id, status, message), or nothing when it printed none."""
    try:
        answer = json.loads(output)
    except ValueError:
        return {}
    return {key: str(answer[key]) for key in ("id", "status", "message") if key in answer} \
        if isinstance(answer, dict) else {}


def notarize(upload: Path, values: Mapping[str, str]) -> None:
    """Apple's notary service checks the archive or disk image and everything inside it. If it
    refuses, its log is printed. notarytool takes the password of an Apple ID only as an argument
    or from a terminal, so nothing here prints the command line."""
    if "APPLE_API_KEY" in values:
        key = signing_files() / "notary.p8"
        key.touch(mode=0o600)
        key.write_text(values["APPLE_API_PRIVATE_KEY"] + "\n", encoding="utf-8")
        login = ["--key", str(key), "--key-id", values["APPLE_API_KEY"], "--issuer", values["APPLE_API_ISSUER"]]
    else:
        login = ["--apple-id", values["APPLE_ID"], "--password", values["APPLE_PASSWORD"],
                 "--team-id", values["APPLE_TEAM_ID"]]
    try:
        result = subprocess.run(
            ["xcrun", "notarytool", "submit", str(upload), *login, "--wait",
             "--timeout", NOTARIZATION_TIMEOUT, "--output-format", "json"],
            capture_output=True, text=True, check=False, timeout=3000)
        answer = notary_submission(result.stdout)
        if answer.get("status") == "Accepted" and result.returncode == 0:
            return
        if re.fullmatch(r"[0-9a-f-]{36}", answer.get("id", "")):
            log = subprocess.run(["xcrun", "notarytool", "log", answer["id"], *login],
                                 capture_output=True, text=True, check=False, timeout=300)
            print(log.stdout, file=sys.stderr)
        elif not answer:
            print(result.stderr, file=sys.stderr)
    except subprocess.TimeoutExpired:
        raise ValueError(f"Notarization of {upload.name} timed out") from None
    raise ValueError(f"Notarization of {upload.name} ended {answer.get('status', 'without a result')}: "
                     f"{answer.get('message', '')}")


def notarize_app(app: Path, values: Mapping[str, str]) -> None:
    """Apple takes an app only inside an archive. The ticket is attached to the app itself, so
    both files packed from it afterwards carry it."""
    with tempfile.TemporaryDirectory(prefix="huda-notary-") as temporary:
        upload = Path(temporary) / f"{app.stem}.zip"
        run("ditto", "-c", "-k", "--keepParent", app, upload)
        notarize(upload, values)
    run("xcrun", "stapler", "staple", app)


def mac_archive(app: Path, output: Path) -> None:
    """The file SoluxHub installs: the finished app and nothing else. Without COPYFILE_DISABLE
    macOS may add hidden ._ files, which SoluxHub refuses."""
    run("tar", "-czf", output, "-C", app.parent, app.name, env={**os.environ, "COPYFILE_DISABLE": "1"})


def mac_disk_image(app: Path, output: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="huda-image-", dir=app.parent) as temporary:
        content = Path(temporary)
        # Copied with its signature, ticket and links as they are.
        run("ditto", app, content / app.name)
        (content / "Applications").symlink_to("/Applications")
        command = ("hdiutil", "create", "-volname", app.stem, "-srcfolder", content, "-format", "UDZO",
                   "-ov", output)
        try:
            run(*command)
        except subprocess.CalledProcessError:
            # Another process, such as a virus scan of the new files, can hold the image briefly.
            run("sleep", "10")
            run(*command)


def package_mac(target: str, binaries: Path, output: Path, signing: str, root: Path = ROOT) -> None:
    values = signing_values(signing, os.environ)
    archive, image = (output / name for name in release_files.package_names(metadata(root)["version"], target))
    with tempfile.TemporaryDirectory(prefix="huda-stage-") as temporary, contextlib.ExitStack() as cleanup:
        app = stage_mac(Path(temporary), binaries, target, root, signing=signing)
        if signing == "ad-hoc":
            sign_mac(app)
        else:
            identity, keychain = cleanup.enter_context(mac_signing_identity(values))
            sign_mac(app, identity, keychain)
        notarized = signing in {"apple-id", "api-key"}
        if notarized:
            notarize_app(app, values)
        run("codesign", "--verify", "--deep", "--strict", app)
        # Nothing inside the app changes from here on: both files hold this same app.
        mac_archive(app, archive)
        mac_disk_image(app, image)
        if signing == "ad-hoc":
            run("codesign", "--force", "--sign", "-", image)
        else:
            run("codesign", "--force", "--sign", identity, "--keychain", keychain, "--timestamp", image)
        if notarized:
            notarize(image, values)
            run("xcrun", "stapler", "staple", image)


def local_app(target: str, root: Path = ROOT, sign: bool = True, target_dir: Path | None = None,
              profile: str = "debug", destination: Path | None = None) -> Path:
    """Huda.app for this computer, signed ad hoc. Started from a bare file, a desktop is named
    after that file and has no identifier on macOS; inside the bundle it is Huda with the product's
    identifier, as the released app is. Only the previous Huda.app of the same place is replaced."""
    binaries = (target_dir or target_directory(root)) / TARGETS[target].triple / profile
    destination = destination or binaries
    destination.mkdir(parents=True, exist_ok=True)
    app = destination / "Huda.app"
    with tempfile.TemporaryDirectory(prefix=".huda-dev-", dir=destination) as temporary:
        staged = stage_mac(Path(temporary), binaries, target, root)
        if sign:
            sign_mac(staged)
        if app.exists():
            shutil.rmtree(app)
        staged.rename(app)
    return app


# Linux


def linux_libraries(programs: Sequence[Path]) -> dict[str, Path]:
    """Name and file of every library the programs link or open, and of what those need in turn."""
    cache = {}
    for line in output_of("/sbin/ldconfig", "-p").splitlines():
        if match := re.fullmatch(r"\s+(\S+) \(.*\) => (\S+)", line):
            cache.setdefault(match[1], Path(match[2]))
    if absent := [name for name in OPENED_LIBRARIES if name not in cache]:
        raise ValueError(f"Missing on this computer: {', '.join(absent)} (packaging/linux/prerequisites.sh)")
    found = {name: cache[name] for name in OPENED_LIBRARIES}
    for file in (*programs, *found.values()):
        for line in output_of("ldd", file).splitlines():
            if "not found" in line:
                raise ValueError(f"{file.name} needs a missing library: {line.strip()}")
            if match := re.fullmatch(r"\s+(\S+) => (/\S+) \(0x[0-9a-f]+\)", line):
                found.setdefault(match[1], Path(match[2]))
    return {name: path for name, path in sorted(found.items()) if not GLIBC.fullmatch(name)}


def stage_linux(stage: Path, binaries: Path, target: str, root: Path = ROOT,
                libraries: Mapping[str, Path] | None = None) -> Path:
    """The content of the AppImage. Each library has a folder of its own: AppRun uses only those
    that the system does not have, because its graphics drivers need its own, newer ones."""
    info = metadata(root)
    for name in program_names(target):
        check_binary(binaries / name, target)
        copy_file(binaries / name, stage / "usr/bin" / name, executable=True)
    if libraries is None:
        libraries = linux_libraries([binaries / name for name in program_names(target)])
    for name, source in libraries.items():
        copy_file(source.resolve(), stage / "usr/lib" / name / name)
        package = output_of("dpkg-query", "--search", f"*/{source.resolve().name}").split(":")[0]
        copy_file(Path("/usr/share/doc") / package / "copyright", stage / "usr/share/doc" / package / "copyright")
    if libraries:
        # libxkbcommon does not start without the keyboard layouts.
        for line in output_of("dpkg-query", "--listfiles", "xkb-data").splitlines():
            if (file := Path(line)).is_file() and line.startswith((f"{KEYBOARD_LAYOUTS}/", "/usr/share/doc/xkb-data/c")):
                copy_file(file, stage / line.lstrip("/"))
    legal_and_build_info(stage / "usr/share/doc/huda", target, root)
    # Only the Linux desktop carries this font, so only the AppImage carries its license.
    copy_file(root / FONT_LICENSE, stage / "usr/share/doc/huda" / Path(FONT_LICENSE).name)
    copy_file(root / "packaging/linux/AppRun", stage / "AppRun", executable=True)
    copy_file(root / f"packaging/linux/{info['id']}.desktop", stage / f"{info['id']}.desktop")
    # The window icon is compiled in. This one is for the file itself and its menu entry.
    copy_file(root / "assets/icons/huda-256.png", stage / f"{info['id']}.png")
    (stage / ".DirIcon").symlink_to(f"{info['id']}.png")
    return stage


def appimage_runtime(target: str) -> bytes:
    machine = target.removeprefix("linux-")
    with urllib.request.urlopen(APPIMAGE_RUNTIME + machine, timeout=60) as answer:
        runtime = answer.read()
    if hashlib.sha256(runtime).hexdigest() != APPIMAGE_RUNTIME_SHA256[machine]:
        raise ValueError(f"runtime-{machine} does not have the expected SHA-256")
    return runtime


def package_linux(target: str, binaries: Path, output: Path, root: Path = ROOT) -> None:
    """An AppImage is its runtime followed by a squashfs image. It gets no update information:
    SoluxHub is the only updater."""
    [name] = release_files.package_names(metadata(root)["version"], target)
    runtime = appimage_runtime(target)
    with tempfile.TemporaryDirectory(prefix="huda-stage-") as temporary:
        content = stage_linux(Path(temporary) / "AppDir", binaries, target, root)
        image = Path(temporary) / "content.squashfs"
        run("mksquashfs", content, image, "-root-owned", "-noappend", "-no-xattrs", "-quiet", "-no-progress",
            "-comp", "zstd", "-Xcompression-level", "19")
        (output / name).write_bytes(runtime + image.read_bytes())
    (output / name).chmod(0o755)


# Windows


def windows_stage(target: str, root: Path = ROOT) -> Path:
    return root / "dist/stage" / target


def stage_windows(stage: Path, binaries: Path, target: str, root: Path = ROOT, *, signed: bool = False) -> Path:
    app = stage / "Huda"
    for name in program_names(target):
        check_binary(binaries / name, target)
        copy_file(binaries / name, app / name, executable=True)
    copy_file(root / "assets/icons/huda.ico", app / "huda.ico")
    legal_and_build_info(app, target, root, signing="authenticode" if signed else "none")
    return app


def inno_setup(target: str, output: Path, root: Path = ROOT, *, uninstaller: Path | None = None) -> int:
    """`uninstaller` is the folder in which Inno Setup looks for its signed uninstaller. Returns
    the compiler's exit status."""
    compiler = os.environ.get("HUDA_ISCC") or shutil.which("ISCC.exe")
    if not compiler:
        raise ValueError("Inno Setup 7.1 is required; set HUDA_ISCC to the full path of ISCC.exe")
    info = metadata(root)
    [name] = release_files.package_names(info["version"], target)
    command = [compiler, f"/DAppVersion={info['version']}", f"/DAppIdentifier={info['id']}",
               f"/DStageDir={windows_stage(target, root) / 'Huda'}", f"/DOutputDir={output}",
               f"/DOutputName={name.removesuffix('.exe')}",
               f"/DArchitecture={'arm64' if target == 'windows-arm64' else 'x64compatible'}"]
    if uninstaller:
        command.append(f"/DUninstallerDir={uninstaller}")
    return subprocess.run([*command, str(root / "packaging/windows/Huda.iss")], check=False, timeout=900).returncode


def package_windows(target: str, binaries: Path, output: Path, step: str | None, root: Path = ROOT) -> None:
    """Without a step: the installer, unsigned. With Authenticode the release signs what each step
    leaves:

    programs     dist/stage/TARGET/Huda/{huda,huda-desktop}.exe and dist/stage/TARGET/uninstaller.exe
    installer    the installer around the signed programs and the signed uninstaller
    """
    stage = windows_stage(target, root)
    folder, copy = stage / "uninstaller", stage / "uninstaller.exe"
    if step in {None, "programs"}:
        if stage.exists():
            raise ValueError(f"{stage} exists; move it away first, nothing was overwritten")
        stage_windows(stage, binaries, target, root, signed=step is not None)
    if step:
        if step == "programs":
            # Without a signed uninstaller Inno Setup writes the one to sign, and ends with an error.
            folder.mkdir()
            inno_setup(target, output, root, uninstaller=folder)
        written = list(folder.glob("uninst-*.e32"))
        if len(written) != 1:
            raise ValueError(f"Inno Setup wrote {len(written)} uninstallers to sign; exactly one is expected")
        copy_file(*((written[0], copy) if step == "programs" else (copy, written[0])))
    if step in {None, "installer"}:
        if inno_setup(target, output, root, uninstaller=folder if step else None) != 0:
            raise ValueError("Inno Setup did not build the installer")
        shutil.rmtree(stage)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("target", nargs="?", choices=TARGETS)
    parser.add_argument("--signing", choices=MAC_SIGNING, default="ad-hoc")
    parser.add_argument("--step", choices=("programs", "installer"))
    parser.add_argument("--app", action="store_true")
    parser.add_argument("--dev-app", action="store_true")
    parser.add_argument("--delete-signing-files", action="store_true")
    args = parser.parse_args()
    if args.delete_signing_files:
        delete_signing_files()
        return 0
    if not args.target:
        parser.error("name a target")
    system = TARGETS[args.target].system
    if system != "Darwin" and (args.signing != "ad-hoc" or args.app or args.dev_app):
        parser.error("--signing, --app and --dev-app are for macOS")
    if system != "Windows" and args.step:
        parser.error("--step is for Windows")
    native_host(args.target)
    output = ROOT / "dist" / args.target
    if args.dev_app:
        print(local_app(args.target))
        return 0
    if args.app:
        print(local_app(args.target, profile="release", destination=output))
        return 0
    names = release_files.package_names(metadata()["version"], args.target)
    if existing := [name for name in names if (output / name).exists()]:
        raise ValueError(f"{', '.join(existing)} exists in {output}; move it away first, nothing was overwritten")
    output.mkdir(parents=True, exist_ok=True)
    binaries = target_directory() / TARGETS[args.target].triple / "release"
    if system == "Darwin":
        package_mac(args.target, binaries, output, args.signing)
    elif system == "Linux":
        package_linux(args.target, binaries, output)
    else:
        package_windows(args.target, binaries, output, args.step)
    if args.step in {None, "installer"}:
        for name in names:
            print(output / name)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        # A command line can hold a password, so a failed command is named without its arguments.
        reason = f"{Path(error.cmd[0]).name} {error.cmd[1]} failed" \
            if isinstance(error, (subprocess.CalledProcessError, subprocess.TimeoutExpired)) else error
        print(f"error: {reason}", file=sys.stderr)
        raise SystemExit(2) from None
