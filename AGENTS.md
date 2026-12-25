# Agent rules for FeatherDAW

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Its rules for code, assets, dependencies and pull requests apply to agents too. `main` only takes pull requests: never try to push to it.

## Keep issues in step with the code

- Before you start, search the open issues for the same work. If there is one, use its "Done when" list.
- Put `Fixes #N` in the pull request description for every open issue the change finishes, and `Part of #N` for one it only advances.
- If you find that an open issue is already solved, say so in your report with the file that solves it, so it can be closed.
- When you lift a limitation, remove it from "Known limitations" in `README.md` and from the limits sections in `docs/` in the same change.

## Start in a new worktree

Before the first cargo command in a new worktree, run `scripts/seed-target.sh`. It takes the compiled dependencies from the worktree built last, so you do not compile about 500 crates again. If it finds nothing to copy, carry on without it.

## Keep the MCP server in step with the app

The MCP server (`crates/mcp`, binary `featherdaw-mcp`) is a first-class way to use FeatherDAW. Maintain it alongside every new feature.

- A feature that adds or changes something a user can do in a project (channels, patterns, notes, playlist, mixer, effects, automation, plugins, settings, export) also gets matching MCP support in the same change: a `Command` in `crates/control`, live handling in `crates/app/src/control_server`, and a tool in `crates/mcp`.
- A change to an existing behaviour updates the MCP tools that use it, so they never act on stale assumptions.
- A change to the control wire format bumps `PROTOCOL_VERSION` in `crates/control`.
- Update `docs/mcp.md` (tool tables and design notes) whenever tools are added, removed or changed.
- Add or update MCP tests for every new or changed tool, in headless mode and against the fake live server.
- If a feature cannot be exposed over MCP, say why in the PR description.

## Time code with the quick profile

Use `cargo test --profile quick` instead of `--release` while you iterate on speed or run tests that need an optimised build. Use `--release` once, for the final numbers.
