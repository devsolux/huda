#!/usr/bin/env python3
"""Package already-built native binaries. No build, install, login change or data mutation.

Requires Python >=3.13 (.python-version names the one the release uses). Native tools:
codesign/hdiutil (macOS), dpkg-deb (Linux), ISCC 7.1 (Windows installer).

Packages are ad-hoc signed on macOS and unsigned on Windows. Only with --sign-from-env, and only
when the environment holds complete credentials, do they get an operating-system signature:
Developer ID with the hardened runtime and, with an Apple ID, notarization and a stapled ticket
(codesign, xcrun notarytool and stapler), or Authenticode (signtool). Empty credentials fall back
to the default signature; partly set ones are refused. Credentials are never read without the
flag, never printed, and kept only in a temporary keychain, certificate store entry or file that
is removed afterwards. docs/desktop-build.md, Operating-system signing, lists the variables.
"""

import argparse
import base64
import binascii
from collections.abc import Iterator, Mapping
import contextlib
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
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TARGETS = {
    "aarch64-apple-darwin": ("Darwin", {"arm64", "aarch64"}),
    "x86_64-apple-darwin": ("Darwin", {"x86_64", "amd64"}),
    "x86_64-pc-windows-msvc": ("Windows", {"amd64", "x86_64"}),
    "x86_64-unknown-linux-gnu": ("Linux", {"x86_64", "amd64"}),
}

# Operating-system signing credentials, read only with --sign-from-env. SIGNING_SECRETS in the
# Makefile lists the same names: the only stored secrets the release workflow may read.
MAC_CERTIFICATE = ("APPLE_CERTIFICATE", "APPLE_CERTIFICATE_PASSWORD")
MAC_APPLE_ID = ("APPLE_ID", "APPLE_PASSWORD", "APPLE_TEAM_ID")
WINDOWS_CERTIFICATE = ("WINDOWS_CERTIFICATE", "WINDOWS_CERTIFICATE_PASSWORD")
SIGNING_VARIABLES = (*MAC_CERTIFICATE, *MAC_APPLE_ID, *WINDOWS_CERTIFICATE)
# Kept byte for byte; every other value loses surrounding whitespace, such as a final newline.
PASSWORDS = frozenset({"APPLE_CERTIFICATE_PASSWORD", "APPLE_PASSWORD",
                       "WINDOWS_CERTIFICATE_PASSWORD"})
# The team of the owner's Developer ID. SoluxHub accepts no other.
MAC_TEAM = "BJN7MCFNM8"
# The architecture in the name of the package SoluxHub installs, Huda-<version>-macos-<arch>.app.tar.gz.
MAC_PACKAGE_ARCH = {"aarch64-apple-darwin": "arm64", "x86_64-apple-darwin": "x64"}
# An RFC 3161 timestamp keeps an Authenticode signature valid after its certificate expires.
WINDOWS_TIMESTAMP_URL = "http://timestamp.digicert.com"
NOTARIZATION_TIMEOUT = "45m"
# Imports the PFX named by HUDA_PFX with the password in HUDA_PFX_PASSWORD, so neither is on a
# command line, and prints each imported certificate's thumbprint and whether it has its key.
IMPORT_PFX = (
    "$ErrorActionPreference = 'Stop'; "
    "$password = ConvertTo-SecureString -String $env:HUDA_PFX_PASSWORD -AsPlainText -Force; "
    "Import-PfxCertificate -FilePath $env:HUDA_PFX -CertStoreLocation Cert:\\CurrentUser\\My "
    "-Password $password | ForEach-Object { '{0} {1}' -f $_.Thumbprint, $_.HasPrivateKey }")


def metadata(root: Path = ROOT) -> dict[str, str]:
    data = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    app = data["package"]["metadata"]["huda"]
    return {"name": app["product-name"], "id": app["identifier"],
            "version": data["package"]["version"]}


def run(*args: str | Path, timeout: int = 600) -> None:
    subprocess.run([str(arg) for arg in args], check=True, timeout=timeout)


def run_private(*args: str | Path, timeout: int = 600, capture: bool = False, check: bool = True,
                env: Mapping[str, str] | None = None) -> str:
    """run() for a command line that carries a credential. A failure names only the program and
    its subcommand, so the credential reaches neither an error message nor the log. Returns the
    standard output when `capture` is set."""
    program = f"{Path(str(args[0])).name} {args[1]}"
    try:
        result = subprocess.run([str(arg) for arg in args], timeout=timeout, text=True,
                                capture_output=capture, env=env, check=False)
    except subprocess.TimeoutExpired:
        raise ValueError(f"{program} timed out") from None
    if check and result.returncode != 0:
        if capture and result.stderr:
            print(result.stderr, file=sys.stderr)
        raise ValueError(f"{program} failed with exit status {result.returncode}")
    return result.stdout if capture else ""


def signing_credentials(system: str, environ: Mapping[str, str]) -> dict[str, str] | None:
    """The complete operating-system signing credentials for `system` in `environ`, or None
    without a certificate: the fallback to an ad-hoc signature (macOS) or none (Windows, Linux).
    On macOS they include the Apple ID that notarizes only when it is set. Each set is all or
    nothing, and a partial one is refused: a release left unsigned because one secret was missing
    is the failure this guards against."""
    def value(name: str) -> str:
        raw = environ.get(name, "")
        return raw if name in PASSWORDS else raw.strip()

    def complete(names: tuple[str, ...]) -> bool:
        present = [name for name in names if value(name).strip()]
        if present and len(present) < len(names):
            missing = ", ".join(name for name in names if name not in present)
            raise ValueError(f"Incomplete signing credentials: {missing} empty while "
                             f"{', '.join(present)} set")
        return bool(present)

    if system == "Darwin":
        apple_id = complete(MAC_APPLE_ID)
        # Apple notarizes only an app signed with the certificate, so an Apple ID alone goes unused.
        if not complete(MAC_CERTIFICATE):
            return None
        names = (*MAC_CERTIFICATE, *(MAC_APPLE_ID if apple_id else ()))
    elif system == "Windows":
        if not complete(WINDOWS_CERTIFICATE):
            return None
        names = WINDOWS_CERTIFICATE
    else:
        return None
    return {name: value(name) for name in names}


def decode_base64(name: str, value: str) -> bytes:
    try:
        return base64.b64decode("".join(value.split()), validate=True)
    except binascii.Error:
        raise ValueError(f"{name} is not base64") from None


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
    system, machines = TARGETS[target]
    if platform.system() != system or platform.machine().lower() not in machines:
        raise ValueError(f"Packaging {target} requires its native OS/architecture; cross-packaging is not qualified")
    if system == "Darwin":
        check = subprocess.run(["sysctl", "-in", "sysctl.proc_translated"], text=True,
                               capture_output=True, check=False)
        if check.stdout.strip() == "1":
            raise ValueError("Rosetta packaging is not a native Intel qualification run")


def check_binary(path: Path, target: str) -> None:
    """Reject missing, symlinked or wrong-architecture inputs before making any package."""
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Expected a regular compiled binary: {path}")
    with path.open("rb") as source:
        header = source.read(4096)
        if "apple" in target:
            expected = 0x0100000C if target.startswith("aarch64") else 0x01000007
            valid = len(header) >= 32 and header[:4] == b"\xcf\xfa\xed\xfe" and struct.unpack_from("<I", header, 4)[0] == expected
        elif "linux" in target:
            valid = len(header) >= 64 and header[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", header, 18)[0] == 62
        else:
            valid = False
            if len(header) >= 64 and header[:2] == b"MZ":
                offset = struct.unpack_from("<I", header, 0x3C)[0]
                if 64 <= offset <= 1024 * 1024:
                    source.seek(offset)
                    signature = source.read(6)
                    valid = signature == b"PE\0\0\x64\x86"
    if not valid:
        raise ValueError(f"Wrong executable format or architecture for {target}: {path}")


def copy_file(source: Path, destination: Path, executable: bool = False) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    destination.chmod(0o755 if executable else 0o644)


def binary_names(target: str) -> tuple[str, str]:
    suffix = ".exe" if "windows" in target else ""
    return f"huda{suffix}", f"huda-desktop{suffix}"


def collect_binaries(target: str, destination: Path, root: Path = ROOT,
                     target_dir: Path | None = None) -> list[Path]:
    """Copies the two checked release binaries of a native build to `destination`, so another
    runner packages them: the release's build job hands them to its package job. Nothing in
    `destination` is overwritten."""
    source = (target_dir or target_directory(root)) / target / "release"
    copied = []
    for name in binary_names(target):
        check_binary(source / name, target)
        if (destination / name).exists():
            raise ValueError(f"{destination / name} exists; nothing was overwritten")
        copy_file(source / name, destination / name, executable=True)
        copied.append(destination / name)
    return copied


def legal_and_build_info(destination: Path, target: str, root: Path = ROOT, *,
                         signed: bool = False, notarized: bool = False) -> None:
    """`signed` is an operating-system signature with a publisher identity (Developer ID or
    Authenticode), not an ad-hoc one; `notarized` is Apple's notarization."""
    destination.mkdir(parents=True, exist_ok=True)
    for name in ("LICENSE", "NOTICE.md"):
        copy_file(root / name, destination / name)
    lock = root / "Cargo.lock"
    if not lock.is_file():
        raise ValueError("A real Cargo.lock is required to identify the packaged dependency resolution")
    copy_file(lock, destination / "Cargo.lock")
    # The complete transitive license obligations still need release review, not just MIT copying.
    data = {**metadata(root), "target": target, "qualification": "unqualified-source-candidate",
            "cargo_lock_sha256": hashlib.sha256(lock.read_bytes()).hexdigest(),
            "source_revision": os.environ.get("GITHUB_SHA", "local-unverified"),
            "signed_release": signed, "notarized": notarized}
    (destination / "build-info.json").write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def copyright_line(root: Path = ROOT) -> str:
    """The holder exactly as LICENSE names it, for the About panel and Finder."""
    for line in (root / "LICENSE").read_text(encoding="utf-8").splitlines():
        if line.startswith("Copyright"):
            return line.strip()
    raise ValueError("LICENSE names no copyright holder")


def stage_mac(stage: Path, binaries: Path, target: str, root: Path = ROOT, *,
              signed: bool = False, notarized: bool = False) -> Path:
    info = metadata(root)
    app = stage / f"{info['name']}.app"
    contents = app / "Contents"
    for name in ("huda", "huda-desktop"):
        check_binary(binaries / name, target)
        copy_file(binaries / name, contents / "MacOS" / name, executable=True)
    copy_file(root / "assets/icons/huda.icns", contents / "Resources/huda.icns")
    legal_and_build_info(contents / "Resources", target, root, signed=signed, notarized=notarized)
    plist = {"CFBundleName": info["name"], "CFBundleDisplayName": info["name"],
             "CFBundleIdentifier": info["id"], "CFBundleExecutable": "huda-desktop",
             "CFBundleIconFile": "huda.icns", "CFBundlePackageType": "APPL",
             "CFBundleShortVersionString": info["version"], "CFBundleVersion": info["version"],
             "LSMinimumSystemVersion": "13.0", "NSHighResolutionCapable": True,
             "NSHumanReadableCopyright": copyright_line(root),
             "LSApplicationCategoryType": "public.app-category.productivity"}
    (contents / "Info.plist").write_bytes(plistlib.dumps(plist, sort_keys=True))
    return app


def sign_mac(app: Path, identity: str | None = None, keychain: Path | None = None) -> None:
    """Without an identity, an ad-hoc signature: it permits local testing and is NOT Developer
    ID or notarization. With one, Developer ID with the hardened runtime and a secure timestamp,
    as notarization requires. The helper and the desktop first, then the bundle that seals them.
    Refuses a Developer ID signature of another team."""
    if identity is None:
        command: tuple[str | Path, ...] = ("codesign", "--force", "--sign", "-")
    else:
        if keychain is None:
            raise ValueError("A Developer ID signature needs the keychain that holds the identity")
        command = ("codesign", "--force", "--timestamp", "--options", "runtime",
                   "--sign", identity, "--keychain", keychain)
    for name in ("huda", "huda-desktop"):
        run(*command, app / "Contents/MacOS" / name)
    run(*command, app)
    run("codesign", "--verify", "--deep", "--strict", app)
    if identity is not None:
        for signed in (app / "Contents/MacOS/huda", app):
            details = subprocess.run(["codesign", "--display", "--verbose=2", str(signed)],
                                     capture_output=True, text=True, check=True, timeout=60).stderr
            if f"TeamIdentifier={MAC_TEAM}" not in details.splitlines():
                raise ValueError(f"{signed.name} is not signed by the team {MAC_TEAM}")


def keychain_search_list() -> list[str]:
    output = subprocess.run(["security", "list-keychains", "-d", "user"], capture_output=True,
                            text=True, check=True, timeout=60).stdout
    return [line.strip().strip('"') for line in output.splitlines() if line.strip()]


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
def mac_signing_identity(credentials: Mapping[str, str]) -> Iterator[tuple[str, Path]]:
    """A temporary keychain holding only the Developer ID certificate, first in the user's search
    list while it is in use; afterwards the list is restored and the keychain deleted. Yields the
    identity's SHA-1 and the keychain."""
    with tempfile.TemporaryDirectory(prefix="huda-signing-") as temporary:
        directory = Path(temporary)
        keychain = directory / "huda-signing.keychain-db"
        certificate = directory / "developer-id.p12"
        certificate.write_bytes(decode_base64("APPLE_CERTIFICATE", credentials["APPLE_CERTIFICATE"]))
        certificate.chmod(0o600)
        password = secrets.token_urlsafe(32)
        searched = keychain_search_list()
        run_private("security", "create-keychain", "-p", password, keychain)
        try:
            run("security", "set-keychain-settings", "-lut", "21600", keychain)
            run_private("security", "unlock-keychain", "-p", password, keychain)
            run_private("security", "import", certificate, "-k", keychain, "-f", "pkcs12",
                        "-P", credentials["APPLE_CERTIFICATE_PASSWORD"], "-T", "/usr/bin/codesign")
            certificate.unlink()
            run_private("security", "set-key-partition-list", "-S", "apple-tool:,apple:,codesign:",
                        "-s", "-k", password, keychain, capture=True)
            run("security", "list-keychains", "-d", "user", "-s", keychain, *searched)
            listing = run_private("security", "find-identity", "-v", "-p", "codesigning", keychain,
                                  capture=True)
            yield developer_id_identity(listing), keychain
        finally:
            subprocess.run(["security", "list-keychains", "-d", "user", "-s", *searched],
                           check=False, timeout=60)
            subprocess.run(["security", "delete-keychain", str(keychain)], check=False, timeout=60)


def notarize(upload: Path, credentials: Mapping[str, str]) -> None:
    """Has Apple's notary service check the archive or disk image and everything inside it."""
    auth = ("--apple-id", credentials["APPLE_ID"], "--password", credentials["APPLE_PASSWORD"],
            "--team-id", credentials["APPLE_TEAM_ID"])
    output = run_private("xcrun", "notarytool", "submit", upload, *auth, "--wait",
                         "--timeout", NOTARIZATION_TIMEOUT, "--output-format", "json",
                         timeout=3600, capture=True, check=False)
    submission = notary_submission(output)
    if submission.get("status") != "Accepted":
        if re.fullmatch(r"[0-9a-f-]{36}", submission.get("id", "")):
            # The notary log names each problem; it holds no credential.
            run_private("xcrun", "notarytool", "log", submission["id"], *auth, check=False)
        raise ValueError(f"Notarization of {upload.name} ended {submission.get('status', 'without a result')}: "
                         f"{submission.get('message', '')}")


def notarize_app(app: Path, credentials: Mapping[str, str]) -> None:
    """Notarizes the app and staples the ticket to it, so every package made from it afterwards
    carries the ticket. Apple takes an app only inside an archive."""
    with tempfile.TemporaryDirectory(prefix="huda-notary-") as temporary:
        upload = Path(temporary) / f"{app.stem}.zip"
        run("ditto", "-c", "-k", "--keepParent", app, upload)
        notarize(upload, credentials)
    run("xcrun", "stapler", "staple", app)
    run("xcrun", "stapler", "validate", app)
    run("spctl", "--assess", "--type", "execute", "--verbose=4", app)


def sign_dmg(dmg: Path, identity: str, keychain: Path, credentials: Mapping[str, str]) -> None:
    """Signs the disk image and, with an Apple ID, has it notarized and staples the ticket, so
    Gatekeeper accepts it offline too."""
    run("codesign", "--force", "--timestamp", "--sign", identity, "--keychain", keychain, dmg)
    run("codesign", "--verify", "--strict", dmg)
    if "APPLE_ID" in credentials:
        notarize(dmg, credentials)
        run("xcrun", "stapler", "staple", dmg)
        run("xcrun", "stapler", "validate", dmg)


def mac_package(app: Path, output: Path) -> None:
    """The package SoluxHub installs: the finished app and nothing else. Without COPYFILE_DISABLE
    macOS may add hidden ._ files, which SoluxHub refuses."""
    subprocess.run(["tar", "-czf", str(output), "-C", str(app.parent), app.name], check=True,
                   timeout=600, env={**os.environ, "COPYFILE_DISABLE": "1"})


def notary_submission(output: str) -> dict[str, str]:
    """notarytool's JSON answer (id, status, message), or nothing when it printed none."""
    try:
        answer = json.loads(output)
    except ValueError:
        return {}
    return {key: str(answer[key]) for key in ("id", "status", "message") if key in answer} \
        if isinstance(answer, dict) else {}


def dev_app(target: str, root: Path = ROOT, sign: bool = True, target_dir: Path | None = None) -> Path:
    """The debug build as Huda.app. Started from a bare file, a desktop is named after that file
    and has no identifier on macOS; inside the bundle it is Huda with the product's identifier, as
    the packaged app is. Only the previous development bundle is replaced; dist/ is never touched."""
    binaries = (target_dir or target_directory(root)) / target / "debug"
    app = binaries / "Huda.app"
    with tempfile.TemporaryDirectory(prefix=".huda-dev-", dir=binaries) as temporary:
        staged = stage_mac(Path(temporary), binaries, target, root)
        if sign:
            sign_mac(staged)
        if app.exists():
            shutil.rmtree(app)
        staged.rename(app)
    return app


def stage_linux(stage: Path, binaries: Path, target: str, root: Path = ROOT) -> Path:
    info = metadata(root)
    for name in ("huda", "huda-desktop"):
        check_binary(binaries / name, target)
        copy_file(binaries / name, stage / "usr/lib/huda" / name, executable=True)
        link = stage / "usr/bin" / name
        link.parent.mkdir(parents=True, exist_ok=True)
        link.symlink_to(f"../lib/huda/{name}")
    legal_and_build_info(stage / "usr/share/doc/huda", target, root)
    desktop = (root / "packaging/linux/com.devsolux.huda.desktop").read_text(encoding="utf-8")
    desktop_path = stage / f"usr/share/applications/{info['id']}.desktop"
    desktop_path.parent.mkdir(parents=True, exist_ok=True)
    desktop_path.write_text(desktop, encoding="utf-8")
    for size in (16, 24, 32, 48, 64, 128, 256, 512, 1024):
        copy_file(root / f"assets/icons/huda-{size}.png",
                  stage / f"usr/share/icons/hicolor/{size}x{size}/apps/{info['id']}.png")
    control = stage / "DEBIAN/control"
    control.parent.mkdir(parents=True, exist_ok=True)
    # Fixed Ubuntu 24.04/glibc baseline; private core still does not require a running display.
    control.write_text(
        f"Package: huda\nVersion: {info['version']}\nArchitecture: amd64\n"
        "Section: utils\nPriority: optional\nMaintainer: DevSolux\n"
        "Depends: libc6 (>= 2.39), libgcc-s1, libstdc++6, libx11-6, libx11-xcb1, "
        "libxcb1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libegl1, libgl1, dbus-user-session\n"
        "Recommends: gnome-keyring | kwalletmanager\n"
        "Description: Huda local relation-first knowledge space\n"
        " Native desktop and private shared Core. Offline by default.\n"
        " Login launch is opt-in; removal preserves all profile data.\n", encoding="utf-8")
    return stage


def stage_windows(stage: Path, binaries: Path, target: str, root: Path = ROOT, *,
                  signed: bool = False) -> Path:
    app = stage / "Huda"
    for name in ("huda.exe", "huda-desktop.exe"):
        check_binary(binaries / name, target)
        copy_file(binaries / name, app / name, executable=True)
    copy_file(root / "assets/icons/huda.ico", app / "huda.ico")
    legal_and_build_info(app, target, root, signed=signed)
    return app


def windows_signtool() -> Path:
    """signtool.exe of the newest installed Windows SDK, or the one HUDA_SIGNTOOL names."""
    configured = os.environ.get("HUDA_SIGNTOOL") or shutil.which("signtool.exe")
    if configured:
        return Path(configured)
    kits = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Windows Kits/10/bin"

    def version(tool: Path) -> tuple[int, ...]:
        try:
            return tuple(int(part) for part in tool.parents[1].name.split("."))
        except ValueError:
            return ()

    tools = sorted(kits.glob("*/x64/signtool.exe"), key=version)
    if not tools:
        raise ValueError("signtool.exe of the Windows SDK is required to sign; set HUDA_SIGNTOOL to its full path")
    return tools[-1]


def imported_certificates(listing: str) -> list[tuple[str, bool]]:
    """IMPORT_PFX's output: each imported certificate's thumbprint and whether it has its key."""
    imported = []
    for line in listing.splitlines():
        if line.strip():
            match = re.fullmatch(r"([0-9A-F]{40}) (True|False)", line.strip())
            if not match:
                raise ValueError("Unexpected output while importing WINDOWS_CERTIFICATE")
            imported.append((match[1], match[2] == "True"))
    return imported


@contextlib.contextmanager
def windows_signing_certificate(credentials: Mapping[str, str]) -> Iterator[str]:
    """Imports WINDOWS_CERTIFICATE into the current user's certificate store for this run and
    yields the thumbprint signtool signs with, so no password is on a command line. Everything it
    imported is removed afterwards."""
    with tempfile.TemporaryDirectory(prefix="huda-signing-") as temporary:
        pfx = Path(temporary) / "authenticode.pfx"
        pfx.write_bytes(decode_base64("WINDOWS_CERTIFICATE", credentials["WINDOWS_CERTIFICATE"]))
        environment = {**os.environ, "HUDA_PFX": str(pfx),
                       "HUDA_PFX_PASSWORD": credentials["WINDOWS_CERTIFICATE_PASSWORD"]}
        listing = run_private("powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                              IMPORT_PFX, capture=True, env=environment)
    imported = imported_certificates(listing)
    try:
        signers = [thumbprint for thumbprint, has_key in imported if has_key]
        if len(signers) != 1:
            raise ValueError(f"WINDOWS_CERTIFICATE holds {len(signers)} certificates with a private "
                             "key; exactly one is required")
        yield signers[0]
    finally:
        for thumbprint, _ in imported:
            subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                            f"Remove-Item -LiteralPath Cert:\\CurrentUser\\My\\{thumbprint} -DeleteKey"],
                           check=False, timeout=60)


def signtool_sign(signtool: Path, thumbprint: str) -> tuple[str, ...]:
    """signtool's signing command for the certificate store entry: SHA-256 file and timestamp
    digests, and an RFC 3161 timestamp."""
    return (str(signtool), "sign", "/sha1", thumbprint, "/s", "My", "/fd", "SHA256",
            "/tr", WINDOWS_TIMESTAMP_URL, "/td", "SHA256", "/d", "Huda")


def inno_sign_tool(signtool: Path, thumbprint: str) -> str:
    """ISCC's /S value that signs Setup and its uninstaller: $q is a quote, $f the signed file."""
    program, *arguments = signtool_sign(signtool, thumbprint)
    return " ".join([f"$q{program}$q", *arguments, "$f"])


def verify_windows(signtool: Path, *files: Path) -> None:
    run(signtool, "verify", "/pa", *files)


def windows_zip(app: Path, output: Path) -> None:
    with zipfile.ZipFile(output, "x", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in sorted(app.rglob("*")):
            if path.is_file():
                archive.write(path, path.relative_to(app.parent).as_posix())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--target", choices=TARGETS, required=True)
    parser.add_argument("--format", choices=("all", "app", "dmg", "deb", "zip", "installer", "dev-app"),
                        default="all")
    parser.add_argument("--binaries", type=Path, metavar="DIR",
                        help="the built release binaries (default: Cargo's <target dir>/<target>/release)")
    parser.add_argument("--collect-binaries", type=Path, metavar="DIR",
                        help="copy the checked release binaries to DIR for packaging elsewhere, and package nothing")
    parser.add_argument("--sign-from-env", action="store_true",
                        help="sign for the operating system with the credentials in the environment; "
                             "when they are empty, keep the default signature")
    args = parser.parse_args()
    if args.collect_binaries and (args.binaries or args.sign_from_env or args.format != "all"):
        parser.error("--collect-binaries only copies the binaries; it takes no other option")
    native_host(args.target)
    if args.collect_binaries:
        for path in collect_binaries(args.target, args.collect_binaries):
            print(path)
        return 0
    if args.format == "dev-app":
        if platform.system() != "Darwin":
            raise ValueError("A development bundle exists only for macOS")
        print(dev_app(args.target))
        return 0
    info = metadata()
    system = platform.system()
    allowed = {"Darwin": {"all", "app", "dmg"}, "Linux": {"all", "deb"},
               "Windows": {"all", "zip", "installer"}}[system]
    if args.format not in allowed:
        raise ValueError("The requested format does not belong to this native target")
    # Refused before anything is built when only some credentials are set.
    credentials = signing_credentials(system, os.environ) if args.sign_from_env else None
    binaries = args.binaries or target_directory() / args.target / "release"
    if not (ROOT / "Cargo.lock").is_file():
        raise ValueError("Cargo.lock missing: resolve, review and build with the same real lock first")
    dist = ROOT / "dist" / args.target
    dist.mkdir(parents=True, exist_ok=True)
    base = f"Huda-{info['version']}-{args.target}"
    outputs = {"Darwin": [f"{base}.app", f"{base}.dmg"], "Linux": [f"{base}.deb"],
               "Windows": [f"{base}-portable.zip", f"{base}-setup.exe"]}[system]
    if system == "Darwin":
        outputs.append(f"Huda-{info['version']}-macos-{MAC_PACKAGE_ARCH[args.target]}.app.tar.gz")
    if any((dist / name).exists() for name in outputs):
        raise ValueError(f"Output exists in {dist}. Move previous build artifacts explicitly; nothing was overwritten")
    # The keychain or certificate store entry goes before the staging directory does.
    with tempfile.TemporaryDirectory(prefix=".huda-stage-", dir=dist) as temporary, \
            contextlib.ExitStack() as signing:
        stage = Path(temporary)
        if system == "Darwin":
            dmg = dist / f"{base}.dmg"
            notarized = credentials is not None and "APPLE_ID" in credentials
            identity = keychain = None
            if credentials:
                identity, keychain = signing.enter_context(mac_signing_identity(credentials))
            app = stage_mac(stage, binaries, args.target, signed=credentials is not None, notarized=notarized)
            sign_mac(app, identity, keychain)
            if credentials and notarized:
                notarize_app(app, credentials)
            if args.format in {"all", "dmg"}:
                image_source = stage / "image"
                image_source.mkdir()
                shutil.copytree(app, image_source / "Huda.app")
                (image_source / "Applications").symlink_to("/Applications")
                run("hdiutil", "create", "-volname", "Huda", "-srcfolder", image_source,
                    "-format", "UDZO", dmg)
                run("hdiutil", "verify", dmg)
                if credentials and identity and keychain:
                    sign_dmg(dmg, identity, keychain, credentials)
            if args.format == "all":
                mac_package(app, dist / outputs[-1])
            if args.format in {"all", "app"}:
                shutil.copytree(app, dist / f"{base}.app")
            signature = ("Developer ID signed with the hardened runtime"
                         + (", notarized and stapled" if notarized else ", not notarized")
                         if credentials else "ad-hoc signed, not notarized")
        elif system == "Linux":
            stage_linux(stage / "root", binaries, args.target)
            run("dpkg-deb", "--root-owner-group", "--build", stage / "root", dist / f"{base}.deb")
            run("dpkg-deb", "--info", dist / f"{base}.deb")
            signature = "no operating-system signature"
        else:
            app = stage_windows(stage, binaries, args.target, signed=credentials is not None)
            signtool = thumbprint = None
            if credentials:
                signtool = windows_signtool()
                thumbprint = signing.enter_context(windows_signing_certificate(credentials))
                executables = [app / "huda.exe", app / "huda-desktop.exe"]
                run(*signtool_sign(signtool, thumbprint), *executables)
                verify_windows(signtool, *executables)
            if args.format in {"all", "zip"}:
                windows_zip(app, dist / f"{base}-portable.zip")
            if args.format in {"all", "installer"}:
                iscc = os.environ.get("HUDA_ISCC") or shutil.which("ISCC.exe")
                if not iscc:
                    raise ValueError("Inno Setup 7.1 ISCC.exe is required; set HUDA_ISCC to its full path")
                command: list[str | Path] = [
                    iscc, f"/DAppVersion={info['version']}", f"/DAppIdentifier={info['id']}",
                    f"/DStageDir={app}", f"/DOutputDir={dist}", f"/DOutputName={base}-setup"]
                if signtool and thumbprint:
                    # Inno Setup signs Setup and the uninstaller it carries (Huda.iss, SignTool).
                    command += [f"/Shuda={inno_sign_tool(signtool, thumbprint)}", "/DSignTool=huda"]
                run(*command, ROOT / "packaging/windows/Huda.iss")
                if signtool:
                    verify_windows(signtool, dist / f"{base}-setup.exe")
            signature = "Authenticode signed" if credentials else "unsigned"
    if args.sign_from_env and credentials is None and system != "Linux":
        signature += " (no certificate is set)"
    # File packages only; each .app includes its own lock and build metadata.
    lines = [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}" for p in sorted(dist.iterdir())
             if p.is_file() and p.suffix in {".dmg", ".gz", ".deb", ".zip", ".exe"}]
    # LF on every host so `sha256sum -c` works on files produced by Windows runners.
    (dist / "SHA256SUMS").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"Created native test packages in {dist}: {signature}. "
          "Sigstore signatures and install qualification remain separate")
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as stream:
            stream.write(f"- `{args.target}`: {signature}\n")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"Packaging failed: {error}", file=sys.stderr)
        raise SystemExit(2) from error
