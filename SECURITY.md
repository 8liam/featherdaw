# Security policy

## Supported versions

FeatherDAW is alpha software. Fixes go into `main` and the next release. Only the [newest release](https://github.com/8liam/featherdaw/releases) is supported, so check that the problem still happens there.

## Report a vulnerability

Do not open a public issue, discussion or pull request. Use GitHub's private form:

[Report a vulnerability](https://github.com/8liam/featherdaw/security/advisories/new)

Include the version, your operating system, the steps to reproduce it and what an attacker gains. Attach the project, sample or plugin that triggers it if you can. You and the maintainers discuss the fix in the advisory, and it is published with credit to you once a fixed release is out, unless you ask to stay anonymous.

## What counts

- A project, preset, sample, MIDI, `.flp`, SFZ, SF2 or package file that runs code, writes outside the folder it should, or corrupts memory when opened.
- Another user or a web page reaching the control socket, or the MCP server going past the path rules in [docs/mcp.md](docs/mcp.md#7-security).
- `install.sh`, `install.ps1` or the release workflow delivering something other than the published build.

These are normal bugs, so use the [issue forms](https://github.com/8liam/featherdaw/issues/new/choose):

- A crash or hang that does nothing worse than close the app.
- A third-party plugin that misbehaves. CLAP, VST3 and AU plugins are native code with the same rights as FeatherDAW, even when they run in their own process. Install only plugins you trust.
