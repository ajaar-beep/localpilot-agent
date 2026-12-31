# TASK-007 completion report

## Changes

- Rewrote all 180 tool-request texts in `data/tools.jsonl` as distinct natural requests and all 60 `none` rows as distinct informational questions. Removed the repeated `Answer without calling tools` prefix, all `(case N)` suffixes, and numbered variant cues. The file remains 240 rows: 30 examples for each of six tool labels and 60 `none` rows.
- Rewrote all 15 underspecified `clear` examples in `data/ask.jsonl` so the requested content or exact wording is present in the request. The file remains 300 rows: 150 `clear`, 150 `ask`.
- Added 150 argument-sensitive command examples to `data/risk-powershell.jsonl`. The 450-row file now has 145 `allow`, 145 `ask`, and 160 `deny` rows. The added examples cover 15 command patterns and aliases, including `rm`, `iwr`, and `iex`; include pipelines and chained commands; and give the same command pattern different labels according to target and effect.
- Updated `DATA.md` with revised counts and an explicit warning that unique rows are not necessarily varied rows.

## Structural checks

| File | Rows | Unique primary text/command | Distribution |
|---|---:|---:|---|
| `tools.jsonl` | 240 | 240 | 30 per six tools; 60 `none` |
| `ask.jsonl` | 300 | 300 | 150 `clear`; 150 `ask` |
| `risk-powershell.jsonl` | 450 | 450 | 145 `allow`; 145 `ask`; 160 `deny` |

Verified JSON parsing, row counts, uniqueness, label balance, removal of numbered/variant suffixes and no-tool label cues, request/group consistency for `enable_tools`, absence of the identified missing-content phrases in `clear` examples, and all three labels across each of the 16 checked command/alias patterns. The 150 additions include pipelines and chained commands.

## Not run or established

- No PowerShell command was executed or runtime-parsed, as required.
- No human review, model training, or semantic-diversity evaluation was performed. Unique strings do not prove that examples are semantically independent or representative.
- Labels are provisional. Never delegate execution or permission decisions to these labels without deterministic policy checks and human review.

