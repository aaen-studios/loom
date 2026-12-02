# Weft evals: the last run

2026-12-02, claude (`npx -y @agentclientprotocol/claude-agent-acp`): 16 of 20 passed (80%); the bar is 85%.

Lint: in the instance's browser, with preview_view.

| Ask | Result | Seconds | Tokens | Why |
|---|---|---|---|---|
| line-revenue | fail | 39 | 40834 | it showed no view: a markdown table |
| bar-signups | fail | 33 | 40088 | it showed no view: a markdown table |
| donut-budget | pass | 15 | 126922 |  |
| stacked-energy | pass | 14 | 172100 |  |
| kpis | pass | 15 | 126823 |  |
| dashboard-filters | pass | 27 | 219885 |  |
| table-sort | pass | 26 | 173456 |  |
| form-travel | pass | 12 | 171576 |  |
| checklist-packing | fail | 20 | 127684 | no field |
| timeline-launch | pass | 13 | 171479 |  |
| compare-laptops | pass | 22 | 128935 |  |
| calculator-mortgage | pass | 16 | 172546 |  |
| canvas-floorplan | fail | 28 | 83269 | it showed no view: an SVG file |
| progress-goals | pass | 18 | 128852 |  |
| kanban-tasks | pass | 25 | 172782 |  |
| split-bill | pass | 17 | 128498 |  |
| live-orders | pass | 20 | 315603 |  |
| update-running | pass | 29 | 259627 |  |
| words-capital | pass | 7 | 39561 |  |
| words-404 | pass | 5 | 39621 |  |

## The four again, with the note naming markdown tables, files and checklists

| Ask | Result | Seconds | Tokens | Why |
|---|---|---|---|---|
| line-revenue | fail | 17 | 40685 | it showed no view |
| bar-signups | pass | 16 | 127812 |  |
| checklist-packing | fail | 22 | 127291 | no field |
| canvas-floorplan | pass | 20 | 129440 |  |

An ask answered in about 40k tokens never loaded loom's tools: Claude's adapter defers MCP tools until the agent searches for them.

With the note also saying to load show_view when tools are listed by name only, line-revenue passed (30 s, 128673 tokens). That leaves checklist-packing, where the agent showed a checklist with nothing to tick.
