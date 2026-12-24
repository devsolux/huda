# Huda native packaging

The implementation is `scripts/package_desktop.py`; it consumes already-built native binaries,
Cargo metadata and the approved icon. It refuses wrong architecture, missing helper, missing
lock or existing output. See `docs/desktop-build.md` (from the repository root).

macOS produces an ad-hoc local-test app, DMG and package for SoluxHub, Windows an unsigned
per-user Setup EXE and portable ZIP, Linux a candidate Ubuntu 24.04 DEB. These are build recipes;
**no binaries are included in the source tree**.

Release qualification is never inferred from packaging. Only `--sign-from-env`, which the release
workflow passes, reads signing credentials: with the certificate the macOS app and DMG are
Developer ID signed, with an Apple ID too each is notarized and stapled, and the Windows
executables and Setup are Authenticode signed; with empty ones the defaults above stay
(docs/desktop-build.md, Operating-system signing). Native tests and real install/upgrade/uninstall
qualification remain mandatory. Only a tag `v<version>` pushed on `main` publishes a release,
after a person approves it in the `release` environment.
