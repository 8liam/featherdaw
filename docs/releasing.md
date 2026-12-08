# Building and releasing openstudio

CI runs formatting and a locked workspace check on Ubuntu 24.04 for branch
pushes and pull requests. The release workflow builds on Ubuntu 24.04 x64,
Windows x64 and macOS arm64. It runs for `v*` tag pushes and manual dispatches.

A manual run uploads one Actions artifact per platform. Each artifact contains
the archive and its SHA-256 checksum. A tag push also publishes those files as
a GitHub prerelease after all three jobs succeed and the checksums verify.
For alpha 1, the tag must be `v0.1.0-alpha.1`. Update the workspace version in
`Cargo.toml` and refresh `Cargo.lock` before tagging a subsequent alpha.

All release builds require the icons in `assets/icons/`. The macOS bundle
uses `openstudio.icns`, Windows embeds `openstudio.ico` in the executable,
and the Linux archive installs `openstudio-256.png` and `openstudio-512.png`
into the matching icon theme directories. Local Cargo builds and Unix
packaging work with an incomplete icon checkout.

## Local builds

Rustup uses the version in `rust-toolchain.toml`. On the Predator build
machine, run the environment setup in [architecture.md](architecture.md)
and set `CARGO_TARGET_DIR=/Volumes/predator/openstudio/target/ci`.

- macOS requires Xcode with Metal support.
- Windows requires the MSVC C++ build tools and Windows SDK with `rc.exe`
  and `fxc.exe`. A Windows release build uses the GUI subsystem.
- Ubuntu 24.04 build dependencies include ALSA, Fontconfig, FreeType, X11/XCB,
  Wayland and XKB. Install them with
  `sudo bash scripts/install-linux-build-deps.sh`.

```sh
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --release -p openstudio
```

Cmd on macOS maps to Ctrl on Windows and Linux. Stop All Sound uses Ctrl+Shift+H
on Windows and Linux so Ctrl+H remains available for text replacement. The
Linux Browser shortcut uses F8 because desktop window managers can reserve
Alt+F8. F1 shows the shortcuts for the running platform.

Config and cache directories can be overridden with
`OPENSTUDIO_CONFIG_DIR` and `OPENSTUDIO_CACHE_DIR`. Default locations follow
the host conventions.

| Platform | Config | Cache |
| --- | --- | --- |
| macOS | `~/Library/Application Support/openstudio` | `~/Library/Caches/openstudio` |
| Windows | `%APPDATA%\openstudio` | `%LOCALAPPDATA%\openstudio` |
| Linux | `$XDG_CONFIG_HOME/openstudio` or `~/.config/openstudio` | `$XDG_CACHE_HOME/openstudio` or `~/.cache/openstudio` |

## Release archives

- **macOS**. Extract the ZIP and move `openstudio.app` to Applications. The
  bundle is ad-hoc signed. Gatekeeper may require approval on first launch.
- **Windows**. Extract the ZIP and start `openstudio.exe`.
- **Linux**. Extract the tarball on Ubuntu 24.04 or a compatible distribution,
  then run `bin/openstudio`. For a desktop launcher, copy the extracted
  `bin` and `share` trees into `~/.local`. Run
  `mkdir -p ~/.local && cp -r bin share ~/.local/` from the archive's
  top-level directory. The session needs `~/.local/bin` on its PATH.

Linux needs a Wayland or X11 session, a working GPU driver, ALSA and the
matching desktop libraries. On minimal Ubuntu installations, install
`libasound2t64 libfontconfig1 libfreetype6 libwayland-client0
libwayland-cursor0 libxcb1 libxkbcommon0 libxkbcommon-x11-0 libvulkan1
fonts-dejavu-core`. Install the XDG Desktop Portal backend for your desktop
for native file dialogs.

Verify an archive in the same directory as its checksum with
`sha256sum -c <archive>.sha256` on Linux or
`shasum -a 256 -c <archive>.sha256` on macOS. On Windows, compare
`Get-FileHash -Algorithm SHA256 <archive>` with the hash in the sidecar.
