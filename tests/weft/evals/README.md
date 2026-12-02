# Weft's evals

A real agent answers each ask in [`asks.toml`](asks.toml), each in a chat of its own on a scratch instance with `LOOM_WEFT=1`, two at once, up to 3 minutes a turn. [`run.calx`](run.calx) scores each reply against what its ask expects, and the run passes with 85% of the asks.

```sh
calx tests/weft/evals/run.calx                         # Claude, through its ACP adapter
calx tests/weft/evals/run.calx --only donut-budget     # one ask
calx tests/weft/evals/run.calx --agent codex --command "npx -y @agentclientprotocol/codex-acp"
calx tests/weft/evals/run.calx --agent fake            # the fake agent, to check the runner
```

Claude's command line is `LOOM_TEST_CLAUDE` where it's set, as for `tests/protocol/phase1.calx`, else `npx -y @agentclientprotocol/claude-agent-acp`, signed in as Claude Code is on the computer, or with `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN`. Each agent runs with `permission: allow`, and the runner says yes to anything that still asks.

## What's scored

- **A view, or none.** An ask with `view = false` passes only with words and no view.
- **Kinds**, found in each view's tree as the apps get it: a chart and its type, a table, a sortable head, a filter, a form, a field, a button, a drawing, logic, a bound table, and a template by name in the source (`uses:Stat`).
- **Words** that must show in the views' trees, or in the reply's words.
- **Build warnings**, from building each view's source again with `shared/weft/tree.calx`, as `show_view` tells the agent.
- **Lint findings**: once the asks are done, the fake agent calls `preview_view` with each view's source, data and state in a chat of its own, so the instance's browser draws it with Weft's web renderer and runs `weft.lint`. Without a browser the lint isn't scored, and the summary says so.
- **Two turns**: the later turn must call `update_view`.
- **Live data**: once the reply is done, the runner adds `live_row` to the table the view binds with `table.write`, and the view must change by itself (`view.changed`) within 20 seconds and show `live_word`.

Each ask's seconds and tokens (from `run.finished`'s usage) are printed, the run is written to `results/<date>.json` (not kept in git), and its summary to [`last.md`](last.md). The fake agent's run writes `results/<date>-fake.json` and leaves `last.md` alone; it plays [`fake.toml`](fake.toml)'s turns for seven of the asks, two of them failing on purpose.

[`.github/workflows/weft-evals.yml`](../../../.github/workflows/weft-evals.yml) runs it every Monday and by hand, with the `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN` secret, and skips without one. Run it before a release that changes Weft.
