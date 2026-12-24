# Huda native packaging

`scripts/package_desktop.py TARGET` packs already-built native programs with Cargo's metadata and the
approved icon. It refuses a wrong architecture, a missing helper, a missing lock and an existing
output. `scripts/check_package.py` checks the finished files. How to build each target is in
`docs/desktop-build.md`; the file names, signing and the release are in `docs/release.md` (both from
the repository root).

macOS gets an app, packed as `.app.tar.gz` for SoluxHub and as a disk image. Windows gets one per-user
installer, and Linux one AppImage. These are build recipes; **no binaries are included in the source
tree**.

Release qualification is never inferred from packaging. Native tests and real
install/upgrade/uninstall qualification remain mandatory. A signing credential is read only when
`--signing` names a way to sign that needs one, as the release workflow does.
