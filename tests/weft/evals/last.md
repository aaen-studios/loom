# Weft evals: the last run

2026-12-02, claude (`npx -y @agentclientprotocol/claude-agent-acp`): 7 of 20 passed (35%); the bar is 85%.

Lint: in the instance's browser, with preview_view.

| Ask | Result | Seconds | Tokens | Why |
|---|---|---|---|---|
| line-revenue | fail | 16 | 40526 | it showed no view; it said: Revenue is going up steadily. June was **33% higher than January** (41,200 → 54,800 NOK).  \| Month \| Revenue \| Change \| \|---\|---\|---\| \| Jan \| 41,200 \| — \| \| Feb \| 43,800 \| +6.3% \| \| Mar \| 47,100 \|… |
| bar-signups | fail | 8 | 39899 | it showed no view; it said: Organic and paid search brought in most of last month's signups. Together they account for about 69% (2,100 of 3,060).  \| Channel \| Signups \| Share \| \|---\|---:\|---:\| \| Organic \| 1,240 \| 40.5% \| \| Paid… |
| donut-budget | fail | 58 | 273490 | it showed no view; it said: I couldn't publish the chart as a page, because this session is signed in with `ANTHROPIC_AUTH_TOKEN` and not a claude.ai account. Instead I saved it as a local file you can open in your browser:  `C:… |
| stacked-energy | fail | 69 | 413139 | it showed no view; it said: I've made the stacked column chart. Each quarter's total is printed on top of its column, and there's a table with the yearly sums under it.   - **Totals:** Q4 is the highest at 650 MWh and Q1 the low… |
| kpis | pass | 27 | 128232 |  |
| dashboard-filters | fail | 104 | 295821 | it showed no view; it said: I built the dashboard, but I couldn't publish it as a link. Artifacts need a claude.ai login, and this session signs in with `ANTHROPIC_AUTH_TOKEN`, which overrides it. To get a link, unset that varia… |
| table-sort | fail | 31 | 128131 | it showed no view; it said: I made the table and opened it in your browser. Click any column header to sort by it, and click again to reverse the order. It starts sorted by ARR, highest first, and has a total row at the bottom (… |
| form-travel | fail | 16 | 127568 | it showed no view; it said: Fill this in and press send, and the answers come straight back to me. Tell me who the request goes to, and I'll write it up for them. |
| checklist-packing | fail | 29 | 148446 | it showed no view; it said: I made the checklist as a page, but I couldn't publish it as a link. Publishing needs a claude.ai login, and this session is signed in with `ANTHROPIC_AUTH_TOKEN` instead. To get a link, unset that va… |
| timeline-launch | fail | 13 | 40241 | it showed no view; it said: # Launch plan  ```  Nov 3        Nov 17        Dec 1    Dec 8    Dec 15    ●────────────●─────────────●───▲────●────… |
| compare-laptops | fail | 9 | 40107 | it showed no view; it said: \| \| ThinkPad X1 Carbon \| MacBook Air 13 \| Dell XPS 13 \| \|---\|---\|---\|---\| \| Weight \| **1.12 kg** \| 1.24 kg \| 1.19 kg \| \| Screen \| **14"** \| 13.6" \| 13.4" \| \| RAM \| **32 GB** \| 16 GB \| 16 GB \| \| Batter… |
| calculator-mortgage | pass | 65 | 269573 |  |
| canvas-floorplan | fail | 26 | 83501 | it showed no view; it said: I drew the floor plan to scale, at 1 m = 100 units, with a 1 m background grid and a 2 m scale bar. Each room is labelled with its name and size. I haven't rendered it to check how it looks.  `C:\User… |
| progress-goals | fail | 19 | 40111 | it showed no view; it said: **Your 2026 goals as of December 2**  \| Goal \| Progress \| Done \| Left \| \|---\|---\|---\|---\| \| Read 24 books \| `██████████████░░░░░░` 71% \| 17 \| 7 books \| \| Run 1,… |
| kanban-tasks | pass | 14 | 128685 |  |
| split-bill | fail | 15 | 39905 | it showed no view; it said: Split evenly four ways with a 10% tip, each person pays **296.18**.  \| \| Total \| Per person \| \|---\|---:\|---:\| \| Pizza \| 289.00 \| 72.25 \| \| Pasta \| 219.00 \| 54.75 \| \| Salad \| 149.00 \| 37.25 \| \| Drinks … |
| live-orders | pass | 28 | 370892 |  |
| update-running | pass | 26 | 217475 |  |
| words-capital | pass | 4 | 39397 |  |
| words-404 | pass | 7 | 39435 |  |
