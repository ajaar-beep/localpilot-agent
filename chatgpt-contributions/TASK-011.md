# TASK-011: what others hit on our backlog, and what it cost them

Goal: see whether other open-source agents meet the same problems we do, and use their history to price our work. Earlier reports gave too few findings. Breadth matters now.

Write `chatgpt-contributions/findings.csv`, `PRICES.md` and `REPORT-011.md`. Change nothing else; commit with `[skip ci]`. No app code. Public repo: no keys, no personal data.

## Our backlog
1 edit-by-exact-text tool; 2 refuse overwriting an unread file; 3 long command output loses its end; 4 main model plans, user approves; 5 message protocol between parts; 6 tiny tool-calling model; 7 load small trained classifiers; 8 repairing or retrying bad tool calls; 9 loop and stall detection; 10 repository map and text search; 11 context compaction losing facts or rules; 12 prompt-cache reuse; 13 command risk and approval fatigue; 14 prompt injection from tool output; 15 verifying "done" claims; 16 running several models on a weak PC; 17 Windows shell and path problems; 18 session resume and recovery.
Add items that several projects struggle with and we have not listed.

## Where to look
Issues, pull requests, changelogs and postmortems of at least 15 projects (aider, goose, opencode, cline, openhands, continue, llama.cpp, little-coder, SmallCode, mini-swe-agent, pi, gptme, crush, qwen-code, Spool, and others you find). READMEs do not count.

## findings.csv
At least 150 rows, at least 5 per backlog item where they exist:
`item, project, problem_link, fix_link, status (fixed/open/abandoned), files_changed, lines_added, lines_removed, days_open_to_merge, followup_bugs, what_failed, lesson`
Take numbers from the pull request page itself. Leave a cell empty rather than guess. Include failed and reverted attempts.

## PRICES.md (one page first, details after)
For each item: how many projects hit it; median and range of files and lines changed, with the number of fixes behind it; share that needed follow-up fixes; what usually goes wrong; whether we are doing the same as others or something different, and if different, why that may be a mistake.
Then rank our items by value against size. Their size is not our cost: different language and design. Say so, and do not invent hours.

## Report
How many pages you opened, what you could not access, where the data is thin. Then tell the user "check".
