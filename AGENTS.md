# Agent rules for FeatherDAW

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Its rules for code, assets, dependencies and pull requests apply to agents too. `main` only takes pull requests: never try to push to it.

## Keep the MCP server in step with the app

The MCP server (`crates/mcp`, binary `featherdaw-mcp`) is a first-class way to use FeatherDAW. Maintain it alongside every new feature.

- A feature that adds or changes something a user can do in a project (channels, patterns, notes, playlist, mixer, effects, automation, plugins, settings, export) also gets matching MCP support in the same change: a `Command` in `crates/control`, live handling in `crates/app/src/control_server`, and a tool in `crates/mcp`.
- A change to an existing behaviour updates the MCP tools that use it, so they never act on stale assumptions.
- A change to the control wire format bumps `PROTOCOL_VERSION` in `crates/control`.
- Update `docs/mcp.md` (tool tables and design notes) whenever tools are added, removed or changed.
- Add or update MCP tests for every new or changed tool, in headless mode and against the fake live server.
- If a feature cannot be exposed over MCP, say why in the PR description.
