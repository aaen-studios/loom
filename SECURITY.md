# Security

## Reporting a problem

Report a security problem privately, not in an issue, a discussion or a pull request:

- **On GitHub:** [report a vulnerability](https://github.com/aaen-studios/loom/security/advisories/new) from the repository's Security tab. Only the maintainers see it.
- **By email,** if you can't use GitHub: [elliot@aaenz.no](mailto:elliot@aaenz.no).

Say what's affected and which version, how to reproduce it, and what someone could do with it. You'll get an answer, the fix is worked out with you in the private report, and you're credited in the advisory unless you'd rather not be.

## Versions that get fixes

Only the latest release. A fix ships as a new release, which the desktop apps offer as an update and `sudo loom update` installs on a server. A server set to update itself takes it once nothing is running.

## What it covers

The `loom` server and its install script, the Docker image, the desktop and iPhone apps, the core they share, the push relay, and [loom.rip](https://loom.rip).

The agent programs loom runs, such as Claude Code or Codex, and the MCP servers you connect are their makers' to fix. Report a problem in one of those to them. An agent doing something its permission mode and your rules allow isn't a vulnerability, but an agent getting past them is.
