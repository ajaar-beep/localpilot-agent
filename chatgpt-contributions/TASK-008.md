# TASK-008: wider research and standard data

Do after TASK-007. Edit only files in `chatgpt-contributions/`; commit with `[skip ci]`. Public repo: no keys, no personal data. Open every page you cite; write "not stated" instead of guessing.

## 1. Fix RESEARCH.md section 5
There the main model writes the exact tool name and arguments, so the tiny model only copies them. Redesign: the plan is a short numbered list the user approves; for each step the main model says what it needs in plain words, without tool schemas; the tiny model produces the call; rules validate; the user approves. Say what happens when the tiny model is wrong or unsure.

## 2. More projects (`RESEARCH-2.md`)
Read the source, not only the README, of at least 8 agent projects, including https://github.com/itayinbarr/little-coder, https://github.com/Doorman11991/smallcode, https://github.com/stawils/coding-guardrails (and the Forge project it uses), mini-swe-agent, aider and goose. Add others you find, especially ones built for small local models.
For each useful idea: project and file link, what it does, whether LocalPilot already has it (check `src/`), effect measured by whom, cost, licence. End with the 5 ideas worth building first, in order, each with the files to change. Do not write app code.

## 3. Standard public data
Write `data/fetch_public.py` (standard library, plus `datasets` for Hugging Face) that downloads and converts public data to our formats in `DATA.md`, without committing the downloaded data. Record licence, row count and how labels were made. Never use `benchmarks/` or any benchmark test split.

| For | Start from |
|---|---|
| command risk | `tomngdev/shell-safety-v2`; look for more, especially real PowerShell |
| tool calls (FunctionGemma) | `Salesforce/xlam-function-calling-60k` (needs login), Glaive and Hermes function-calling sets |
| output trimming | `KRLabsOrg/tool-output-extraction-swebench` |
| ask first | NoisyToolBench (arXiv 2409.00557): find out whether data was released; look for others |
| tool routing, planning | look for sets that map cleanly; say so if none do |

Report what each set cannot teach about our tools. Run the script if you can and give real counts; if you cannot, say so.

## Report
`REPORT-008.md`, then tell the user "check".
