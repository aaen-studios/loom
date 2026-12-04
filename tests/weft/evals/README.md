# Weft's evals

A real agent answers each ask in [`asks.toml`](asks.toml), each in a chat of its own on a scratch instance with `LOOM_WEFT=1`, two at once, up to 3 minutes a turn. [`run.calx`](run.calx) scores each reply against what its ask expects, and the run passes with 85% of the asks.

```sh
calx tests/weft/evals/run.calx                         # Claude, through its ACP adapter
calx tests/weft/evals/run.calx --only donut-budget     # one ask, or several by commas
calx tests/weft/evals/run.calx --agent codex --command "npx -y @agentclientprotocol/codex-acp"
calx tests/weft/evals/run.calx --agent fake            # the fake agent, to check the runner
```

Claude's command line is `LOOM_TEST_CLAUDE` where it's set, as for `tests/protocol/phase1.calx`, else `npx -y @agentclientprotocol/claude-agent-acp`, signed in as Claude Code is on the computer, or with `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN`. Each agent runs with `permission: allow`, and the runner says yes to anything that still asks.

## What's scored

- **A view, or none.** An ask with `view = false` passes only with words and no view.
- **Kinds**, found in each view's tree as the apps get it: a chart and its type, a table, a sortable head, a filter, a form, a field, a button, a drawing, logic, a bound table, and a template by name in the source (`uses:Stat`); and for real apps, motion, 3D, pointers and keys, a field's kind, a drawing's ops, particles, sounds, a sequencer and its playhead, the weather, `keep`, copy and export, a view's own theme, and a saved app; and Weft 2's menus and sheets, sound and video, date ranges, radio and check-box selects, tables the person edits, a script that reads the person's clock or language, reminders, fetch and the agent's tools, paths that morph and strokes that draw in, sprites and tile maps, dragging to reorder and onto a drop, maps with markers and a route, a chart's pick and brush, and zoom. [`asks.toml`](asks.toml)'s head lists them. The asks named `scene-…` are the launch video's scenes ([weft-apps.md](../../../docs/weft-apps.md#the-scenes)).
- **Words** that must show in the views' trees, or in the reply's words.
- **Build warnings**, from building each view's source again with `shared/weft/tree.calx`, as `show_view` tells the agent.
- **Lint findings**: once the asks are done, the fake agent calls `preview_view` with each view's source, data and state in a chat of its own, so the instance's browser draws it with Weft's web renderer and runs `weft.lint`. Without a browser the lint isn't scored, and the summary says so.
- **Two turns**: the later turn must call `update_view`.
- **Live data**: once the reply is done, the runner adds `live_row` to the table the view binds with `table.write`, and the view must change by itself (`view.changed`) within 20 seconds and show `live_word`.

## Asks that don't ask for a view

[`unasked.toml`](unasked.toml) is what people say without naming a view, a chart or a form ("how did my runs go this week?", "what's left on the board?", "plan my trip"), where a view is the right answer, and asks where words are ("thanks", "what's 2+2?", "rename it to shopping.txt"). It measures whether an agent picks a view on its own (LOO-654):

```sh
calx tests/weft/evals/run.calx --set unasked
calx tests/weft/evals/run.calx --set unasked --agent codex --command "npx -y @agentclientprotocol/codex-acp"
OPENCODE_CONFIG=opencode.json calx tests/weft/evals/run.calx --set unasked --agent opencode --command "npx -y opencode-ai acp"
```

Besides what's above, a reply there may have at most `most_views` views (2), and at most `said` characters of words beside them (700), so a view isn't said again in words. An ask's `table` and `rows` are one of the person's shared tables, made before it's sent. The summary says how often a view came in each kind of ask, and [`last-unasked.md`](last-unasked.md) keeps each agent's last run in a section of its own. OpenCode answers on the model its own config names: `OPENCODE_CONFIG` points it at a file naming one that can call tools.

Each ask's views, seconds and tokens (from `run.finished`'s usage) are printed, the run is written to `results/<date>.json` (`<date>-<agent>-<set>.json` for another agent or set; not kept in git), and its summary to [`last.md`](last.md). The fake agent's run writes `results/<date>-fake.json` and leaves `last.md` alone; it plays [`fake.toml`](fake.toml)'s turns for seven of the asks, two of them failing on purpose.

[`.github/workflows/weft-evals.yml`](../../../.github/workflows/weft-evals.yml) runs it every Monday and by hand, with the `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN` secret, and skips without one. Run it before a release that changes Weft.
