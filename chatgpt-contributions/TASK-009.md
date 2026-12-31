# TASK-009: repair tools.jsonl

Edit only `chatgpt-contributions/data/tools.jsonl` and `REPORT-009.md`; commit with `[skip ci]`.

TASK-007 rewrote all 150 request texts that have arguments but left the old arguments, so they no longer match. Examples: "Show the process table" calls `df -h`; "Create data/review.md" writes `audit.md`.

- Fix every row so the arguments are exactly what the text asks for: same path, offset, query or command.
- `workspace_write` content must be given or clearly implied by the text. Remove text like "undefined Fixture 28".
- Read all 240 rows one by one. Structural checks do not catch this.

In the report, say how you checked, then tell the user "check".
