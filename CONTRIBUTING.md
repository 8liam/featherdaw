# Contributing to FeatherDAW

Bug reports, plugin test results, docs fixes and code are all welcome. You do not need to know Rust to help: FeatherDAW has had little testing on Windows and Linux, so a clear bug report from either is worth a lot.

By taking part you agree to follow the [code of conduct](CODE_OF_CONDUCT.md).

## Where to start

| You want to | Go to |
| --- | --- |
| Ask a question | [Discussions](https://github.com/8liam/featherdaw/discussions) |
| Report a bug | [Bug report form](https://github.com/8liam/featherdaw/issues/new?template=bug_report.yml) |
| Report a CLAP, VST3 or AU problem | [Plugin problem form](https://github.com/8liam/featherdaw/issues/new?template=plugin_problem.yml) |
| Suggest a feature | [Feature request form](https://github.com/8liam/featherdaw/issues/new?template=feature_request.yml) |
| Report a security hole | [SECURITY.md](SECURITY.md). Do not open a public issue |
| Find something to work on | Issues labelled [good first issue](https://github.com/8liam/featherdaw/labels/good%20first%20issue) or [help wanted](https://github.com/8liam/featherdaw/labels/help%20wanted), and the [known limitations](README.md#known-limitations) |

Small fixes can go straight to a pull request. For a new feature, a new dependency, a file format change or a large refactor, open an issue first and agree on the approach before you write code. That saves you from building something that cannot be merged.

## What happens to an issue

| Label | Meaning | Closes when |
| --- | --- | --- |
| `needs triage` | New. A maintainer has not read it yet | |
| `needs info` | Waiting for the reporter. Your reply removes the label | No reply for 14 days, then 7 more after a reminder |
| `good first issue`, `help wanted` | Checked and free to pick up | |
| any other, or none | | Nothing happens for 60 days, then 14 more after a reminder |

Pull requests get a reminder after 30 quiet days and close 14 days later. A comment or a commit restarts the clock, and a closed issue can be reopened if it still applies. The limits are in [stale.yml](.github/workflows/stale.yml).

To claim an issue, comment on it and a maintainer assigns you. If you go quiet for 14 days, someone else may take it over.

Every issue ends in one of two ways: a merged pull request that says `Fixes #123`, which closes it, or a comment that says why it was closed.

## Set up

You need [rustup](https://rustup.rs). It installs the toolchain pinned in `rust-toolchain.toml` on its own. Then, for your platform:

- macOS: Xcode, with Metal support.
- Windows: the MSVC C++ build tools and a Windows SDK with `rc.exe` and `fxc.exe`.
- Ubuntu 24.04: `sudo bash scripts/install-linux-build-deps.sh`.

Fork the repository, then:

```sh
git clone https://github.com/<you>/featherdaw.git
cd featherdaw
git switch -c fix/short-description
cargo run -p featherdaw --release
```

The first build takes a while and the `target` folder grows to several GB. While you work, build and test only the crate you are changing, for example `cargo test -p studio-engine`.

To keep your own settings and recent files out of it, set `FEATHERDAW_CONFIG_DIR` and `FEATHERDAW_CACHE_DIR` to scratch folders. [docs/development.md](docs/development.md) covers launch flags, benchmarks and the standalone demos of single panels.

## Find your way around

The app is a Cargo workspace. These are the crates most changes touch:

| Crate | What it holds |
| --- | --- |
| `crates/core` | Project model and every edit. No IO, no UI |
| `crates/engine` | Audio thread: renderer, sampler voices, mixer, export |
| `crates/plugin` | Built-in instruments and effects |
| `crates/hosting`, `crates/host-*` | CLAP, VST3 and AU hosting |
| `crates/project` | Undo, `.osp` files, settings, `.flp` import |
| `crates/ui`, `crates/panels`, `crates/editors` | Widgets, then the browser, rack and mixer, then the piano roll and playlist |
| `crates/app` | The `featherdaw` binary: menus, shortcuts, wiring |
| `crates/control`, `crates/mcp` | Control protocol and the MCP server |
| `site` | The website, built with Astro |

[docs/architecture.md](docs/architecture.md#6-architecture) has the dependency graph and the design, and [docs/plugins.md](docs/plugins.md#adding-a-processor) shows how to add an instrument or effect.

## Rules for code

The full list is in [docs/architecture.md](docs/architecture.md#8-code-conventions). Reviews come back to these most:

- Nothing on the audio thread may allocate, lock or block. Read the [real-time rules](docs/plugins.md#real-time-rules) before you change `process`, `reset` or `set_param`.
- Old projects must open and sound the same. Never reuse or renumber a parameter id, change an existing parameter's range, or rename an `openstudio.*` id. Add a parameter with the next free id and a default that keeps the old sound.
- A change to what a user can do in a project needs matching MCP support in the same pull request. [AGENTS.md](AGENTS.md) lists the steps.
- No `unwrap`, `expect` or `panic!` outside tests. `unsafe` is denied except in the plugin hosting crates.
- Strings, sizes and limits go in a `config.rs`, and types in a `types.rs`.
- Fix one thing per pull request. Leave unrelated refactors and formatting out.

Add a test for a bug you fix or a behaviour you add. If you cannot test it, say why in the pull request.

A performance change needs numbers: measure before and after in the same way, and put both in the pull request.

## Assets and dependencies

- Only add sounds, presets, icons and images you made or that are free to redistribute under MIT or CC0. Name the source in the pull request.
- Do not add samples, artwork, presets or code from FL Studio or any other commercial product. FeatherDAW follows FL Studio's workflow with its own art and sound.
- Do not commit audio files over 100 KB. Tests generate their audio.
- Pin new crates to an exact version in the root `Cargo.toml`. `deny.toml` lists the licences CI accepts. GPL, LGPL and AGPL crates are refused.

## Before you open a pull request

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

If the whole workspace is too heavy for your machine, run clippy and tests with `-p <crate>` for what you changed and let CI do the rest. For a change in `site`, run `pnpm install`, `pnpm check` and `pnpm build` in that folder.

## Pull requests

- Write the title as a [conventional commit](https://www.conventionalcommits.org), 72 characters at most: `fix(mixer): keep solo state after undo`. Common types are `feat`, `fix`, `perf`, `refactor`, `test`, `docs` and `chore`.
- Fill in the template. Write `Fixes #123` for every issue the pull request finishes, so they close when it merges. For part of an issue, write `Part of #123`. Add a screenshot or a short recording for anything visible, and a rendered WAV or a description for anything audible.
- Open a draft if you want early feedback.
- Tick "Allow edits by maintainers" so small fixes do not need another round.
- CI runs clippy and the tests on Linux, macOS and Windows and takes about 25 minutes. On your first pull request a maintainer has to approve the run.
- `main` only takes pull requests with a passing "CI passed" check and no open review threads. Nobody can push to it directly or force-push it.

Reviews are done by volunteers, so allow some time. If a pull request has gone quiet, leave a comment on it.

### AI tools

You may use AI tools. You are the author of what you submit: read every line, run it, and be able to explain it in review. Pull requests and issues that nobody has read or tested get closed.

## Licence

FeatherDAW is under the [MIT license](LICENSE), and the sample packs are under [CC0 1.0](assets/packs/LICENSE.txt). By contributing you agree that your work is released under the same terms, and you confirm that you have the right to submit it. There is no CLA to sign.
