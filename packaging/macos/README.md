# macOS bundles

Use `./dev.sh dmg` for native Apple Silicon, or the explicit Intel commands in
`docs/desktop-build.md` from the repository root. `package_desktop.py` generates Info.plist
from Cargo identity/version, installs both siblings in Contents/MacOS, embeds the approved
ICNS and signs from the inside out, the helper as `com.devsolux.huda.helper`. From this one finished
app it packs `Huda-<version>-macos-<aarch64|x86_64>.app.tar.gz` for SoluxHub and the `.dmg`.

Local packages have an ad-hoc signature and are **not Developer ID signed or notarized**. The release
signs with Developer ID and the hardened runtime when its `signing` environment holds the
certificate, and with an Apple ID or an API key too it has first the app and then the DMG notarized
and stapled (`docs/release.md`, Signing).
Move the bundle outside the DMG/App Translocation before enabling login launch. Deleting Huda.app
never authorizes deleting the profile in `~/.devsolux/huda`. `./dev.sh run` starts the debug build
from a development `target/aarch64-apple-darwin/debug/Huda.app`, so it carries the product's name
and identifier as the packaged app does. Native Keychain/tray/LaunchAgent/install tests remain open.
