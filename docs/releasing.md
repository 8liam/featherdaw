# Building and releasing FeatherDAW

CI runs on pushes to `main` and on pull requests. It checks formatting, then
runs clippy with warnings denied and the whole test suite on Ubuntu 24.04,
macOS 15 (arm64) and Windows Server 2025. A few tests that assert wall-clock
CPU budgets are skipped there, because shared runners vary too much. They
still run with a plain `cargo test`. A pull request that only touches docs or
the site skips the Rust jobs. The ruleset on `main` requires the "CI passed"
job, which fails if any other job does.

Releases are manual. Nothing is published by pushing a tag.

1. Bump `version` under `[workspace.package]` in `Cargo.toml`, run
   `cargo check` to refresh `Cargo.lock`, and merge that to `main`.
2. Open Actions > Release > Run workflow on `main`. Leave "prerelease" on
   for alpha and beta builds.
3. The run refuses a version whose `v<version>` tag already exists. It builds
   macOS arm64, Windows x64 and Linux x64 archives with SHA-256 sidecars,
   checks the checksums, then creates the `v<version>` tag on the commit it
   built and publishes a GitHub release with generated notes. The notes are
   grouped by pull request label, as set in `.github/release.yml`.

A published release is final. Its tag cannot be moved or deleted and its files
cannot be replaced, so fix a bad release by bumping the version.

Turn "publish" off to build the archives as Actions artifacts without making
a release. `install.sh` and `install.ps1` pick the newest release that has a
build for the machine, prereleases included.

All release builds require the icons in `assets/icons/`. The macOS bundle
uses `featherdaw.icns`, Windows embeds `featherdaw.ico` in the executable,
and the Linux archive installs `featherdaw-256.png` and `featherdaw-512.png`
into the matching icon theme directories. Local Cargo builds and Unix
packaging work with an incomplete icon checkout.

## Local builds

Rustup uses the version in `rust-toolchain.toml`.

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
cargo build --locked --release -p featherdaw
```

Cmd on macOS maps to Ctrl on Windows and Linux. Stop All Sound uses Ctrl+Shift+H
on Windows and Linux so Ctrl+H remains available for text replacement. The
Linux Browser shortcut uses F8 because desktop window managers can reserve
Alt+F8. F1 shows the shortcuts for the running platform.

Config and cache directories can be overridden with
`FEATHERDAW_CONFIG_DIR` and `FEATHERDAW_CACHE_DIR`. Default locations follow
the host conventions.

| Platform | Config | Cache |
| --- | --- | --- |
| macOS | `~/Library/Application Support/featherdaw` | `~/Library/Caches/featherdaw` |
| Windows | `%APPDATA%\featherdaw` | `%LOCALAPPDATA%\featherdaw` |
| Linux | `$XDG_CONFIG_HOME/featherdaw` or `~/.config/featherdaw` | `$XDG_CACHE_HOME/featherdaw` or `~/.cache/featherdaw` |

On first launch without a `featherdaw` settings folder, the app and the MCP
server copy the one named `openstudio`, the name up to 0.1.0-alpha.7. The old
folder stays, and the cache is rebuilt.

## Release archives

- **macOS**. Extract the ZIP and move `FeatherDAW.app` to Applications. The
  bundle is ad-hoc signed. Gatekeeper may require approval on first launch.
- **Windows**. Extract the ZIP and start `featherdaw.exe`.
- **Linux**. Extract the tarball on Ubuntu 24.04 or a compatible distribution,
  then run `bin/featherdaw`. For a desktop launcher, copy the extracted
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
