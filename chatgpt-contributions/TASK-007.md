# TASK-007: fix the starter data

Edit only `chatgpt-contributions/data/`, `DATA.md` and `REPORT-007.md`. Commit to `main` with `[skip ci]`. Public repo: no keys, no personal data. Rewrite by hand, not by filling templates.

1. `tools.jsonl`: 150 rows end in "(case N)". All 60 `none` rows are 10 sentences repeated and start with "Answer without calling tools", which gives away the label. Remove both patterns. Every text must be a different, natural request, 240 in total.
2. `ask.jsonl`: 15 `clear` rows point at content that is not there ("with the exact content supplied in the request"). Put the content in the text, or label them `ask`. Keep 150 per label.
3. `risk-powershell.jsonl`: the first word gives the label in 297 of 300 rows. Add 150 rows where the same command gets different labels depending on its arguments (for example `Remove-Item` on one temp file, on a project folder, on `C:\`), covering at least 15 commands and all three labels. Include pipelines, aliases (`rm`, `iwr`, `iex`) and chained commands. Never run them.
4. In `DATA.md`, say what your checks cannot show: unique rows are not varied rows.

Report counts per file in `REPORT-007.md`, then tell the user "check".
