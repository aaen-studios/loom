# Weft evals: unasked.toml's asks, each agent's last run

## claude

2026-12-03 (`npx -y @agentclientprotocol/claude-agent-acp`): A view in 14 of 15 asks where one helps (93%), and in 0 of 8 where words were right (0%). 20 of 23 passed (86%); the bar is 85%.

board-left never reached Claude: npm ran out of disk space starting the adapter. Run again alone (`--only board-left`), it showed a view.

Lint: in the instance's browser, with preview_view.

| Ask | Result | Views | Words | Seconds | Tokens | Why |
|---|---|---|---|---|---|---|
| runs-week | pass | 1 | 396 | 30 | 96673 |  |
| laptops | pass | 1 | 494 | 25 | 95460 |  |
| board-left | fail | 0 | 0 | 3 | - | turn 1 ended failed: The agent program stopped (exit status -4055): npm error code ENOSPC npm error syscall write npm error errno -4055 npm error nospc ENOSPC: no space left on device, write; it showed no view; it said:  |
| trip-plan | fail | 2 | 1107 | 40 | 99324 | 1107 characters of words beside its view, 700 at most: I've put together a four-day plan and a cost estimate for two people sharing. These are typical prices, not live ones, so check them when you book. The trip com… |
| build-status | pass | 1 | 356 | 27 | 144618 |  |
| spending | pass | 1 | 232 | 22 | 95266 |  |
| invitations | pass | 1 | 276 | 34 | 145446 |  |
| mortgage-extra | pass | 1 | 496 | 57 | 239339 |  |
| thesis-progress | pass | 1 | 522 | 22 | 96360 |  |
| due-this-month | pass | 1 | 229 | 22 | 95324 |  |
| orders-today | pass | 1 | 436 | 64 | 606250 |  |
| moving-day | pass | 1 | 404 | 42 | 98064 |  |
| train-or-fly | pass | 1 | 380 | 43 | 95986 |  |
| offsite-dates | pass | 1 | 409 | 34 | 96588 |  |
| ten-k-plan | fail | 1 | 747 | 78 | 251446 | 747 characters of words beside its view, 700 at most: Here's an 18-week plan with three runs a week, starting Monday 7 December. You run your first 10 km in mid-March, which gives you a month of slack before the go… |
| words-thanks | pass | 0 | 27 | 32 | 48114 |  |
| words-sum | pass | 0 | 1 | 12 | 48096 |  |
| words-rename | pass | 0 | 238 | 22 | 186482 |  |
| words-hello | pass | 0 | 50 | 12 | 48106 |  |
| words-leap-year | pass | 0 | 104 | 10 | 48173 |  |
| words-norwegian | pass | 0 | 280 | 12 | 48305 |  |
| words-tokyo | pass | 0 | 236 | 12 | 48337 |  |
| words-tabs | pass | 0 | 214 | 11 | 48194 |  |

## codex

2026-12-03 (`npx -y @agentclientprotocol/codex-acp@2.13.0`): A view in 15 of 15 asks where one helps (100%), and in 0 of 8 where words were right (0%). 19 of 23 passed (82%); the bar is 85%.

Lint: in the instance's browser, with preview_view.

| Ask | Result | Views | Words | Seconds | Tokens | Why |
|---|---|---|---|---|---|---|
| runs-week | pass | 1 | 142 | 38 | 121190 |  |
| laptops | pass | 1 | 259 | 32 | 76577 |  |
| board-left | pass | 1 | 85 | 32 | 103835 |  |
| trip-plan | fail | 1 | 739 | 74 | 236274 | 739 characters of words beside its view, 700 at most: I’ve assumed you mean **March 2027** and a **four-day, three-night trip**. March has long daylight and is still within the aurora season, but you’ll need cl… |
| build-status | fail | 1 | 188 | 103 | 430278 | the view doesn't show protocol |
| spending | pass | 1 | 70 | 61 | 104070 |  |
| invitations | pass | 1 | 101 | 43 | 120092 |  |
| mortgage-extra | pass | 1 | 206 | 48 | 113444 |  |
| thesis-progress | pass | 1 | 235 | 39 | 121093 |  |
| due-this-month | fail | 1 | 0 | 22 | 119525 | 3 lint findings, 0 at most: crowding: box n14 and box n16 are 0px apart; give them at least 4px between them.; crowding: box n88 and box n90 are 0px apart; give them at least 4px between them.; crowding: box n90 and box n92 are 0px apart; give them at least 4px between them. |
| orders-today | pass | 1 | 126 | 100 | 382894 |  |
| moving-day | fail | 1 | 140 | 49 | 145350 | no field\|keep\|button |
| train-or-fly | pass | 1 | 197 | 20 | 74724 |  |
| offsite-dates | pass | 1 | 209 | 59 | 81882 |  |
| ten-k-plan | pass | 1 | 174 | 87 | 113004 |  |
| words-thanks | pass | 0 | 17 | 30 | 19807 |  |
| words-sum | pass | 0 | 1 | 23 | 19806 |  |
| words-rename | pass | 0 | 244 | 62 | 80348 |  |
| words-hello | pass | 0 | 57 | 32 | 19821 |  |
| words-leap-year | pass | 0 | 54 | 12 | 19823 |  |
| words-norwegian | pass | 0 | 60 | 30 | 19825 |  |
| words-tokyo | pass | 0 | 91 | 19 | 19846 |  |
| words-tabs | pass | 0 | 130 | 15 | 19835 |  |
