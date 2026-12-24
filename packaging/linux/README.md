# Linux AppImage

The build baseline is Ubuntu 24.04, for x86_64 and aarch64, so the AppImage needs glibc 2.39 or newer.
`prerequisites.sh` is the one list of build packages, for the release's runner and for `Dockerfile`,
the container that `scripts/linux.sh` uses on a Mac.

`package_desktop.py` puts both programs into `usr/bin` and `AppRun` in front of them: without an
argument it opens the desktop, with arguments it is the command line program. The AppImage has the
static type 2 runtime, pinned by SHA-256, and no update information. It brings every library except
glibc and the graphics drivers, each in its own folder, and the keyboard layouts. `AppRun` uses each of
them only where the system does not have it. The AppImage starts no Core, registers no login entry, creates no
menu entry and does not install or move itself.

Tray integration uses KSNI without a GTK application loop. A shell tray host and Secret
Service must be qualified; Linux background mode remains a recoverable minimized window.
`scripts/start_appimage.sh` opens the window on Debian, Fedora and AlmaLinux under a virtual X11
display. Wayland, real graphics drivers, lock/IPC and desktop login tests are still required. Custom
XDG_CONFIG_HOME autostart is explicitly unsupported by the pinned upstream auto-launch
implementation, not silently redirected.
