# TASK-006: two releases, README cleanup, training data, research

Read `BRIEFING.md` first (it describes v0.10.0; `main` is now 0.14.0-dev). For this task only, you are asked to push to `main`, edit the version line in `Cargo.toml`, edit `README.md` and merge PR #6. Change nothing else outside `chatgpt-contributions/`. Public repo: no keys, no personal data. If you cannot do a step, stop and say which.

## Part 1: releases (in this order)
A push to `main` builds. It releases when the version has no `-dev` and that tag does not exist yet. Keep both as pre-releases.
1. **v0.14.0** (benchmark `/calibrate`): set `version = "0.14.0"` on `main`. Wait for all builds and the release to succeed.
2. Merge PR #6 (`picker` branch, `/pick` and `/record`). Keep the merge commit message free of `[skip ci]`.
3. Clean `README.md` (part 2) with `[skip ci]`.
4. **v0.15.0**: set `version = "0.15.0"` on `main`. Wait for builds and release.

The picker has never run with the real MiniLM model. Do not write that it was tested.

## Part 2: README
For a new user, short and in this order: what it is, download, quick start with llama-server on Windows, commands (one table), optional picker, data and privacy, build from source.
- Check every command and setting against `src/`. Describe only what exists.
- Say that decisions are recorded locally in `localpilot-data/decisions.jsonl` by default (`/record off` stops it).
- Say that the Windows zip contains a `localpilot.toml`: unzip into a new folder.
- Remove history, repetition and marketing words. Keep licence and benchmark credits.

## Part 3: training data
Write `chatgpt-contributions/DATA.md`. For each job: public datasets with link, licence, size, how it was made and checked, and whether it fits. Open each page; write "not stated" instead of guessing. Never use anything in `benchmarks/` (test data).

Also write starter data in `chatgpt-contributions/data/`, one JSON object per line, varied, no duplicates, realistic coding and PC tasks, Windows and Linux:
| File | Format | Count |
|---|---|---|
| `route.jsonl` | `{"text": request, "label": "none"\|"read"\|"write"\|"shell"}` (strongest tool group needed) | 100 per label |
| `ask.jsonl` | `{"text": request, "label": "clear"\|"ask"}` | 150 per label |
| `risk-powershell.jsonl` | `{"command": ..., "label": "allow"\|"ask"\|"deny"}` | 100 per label |
| `tools.jsonl` | `{"text": request, "tool": name or "none", "arguments": {...}}` with the exact tool names and arguments from `src/` | 30 per tool, 60 "none" |
| `plans.jsonl` | `{"request": ..., "steps": [{"instruction": ..., "tool": name or "none"}]}` | 100 |

State in `DATA.md` that these files are synthetic and which model wrote them. They do not replace real user data for testing.

## Part 4: research, in `chatgpt-contributions/RESEARCH.md`
Only ideas we can implement. For each: source link, what it does, what LocalPilot already has, cost (RAM, code, dependencies), licence, keep or skip. Mark claims you could not verify.
1. Running all our tiny models inside the app: several llama-server instances, candle, tract, ONNX Runtime. Which builds on Windows, Linux and OpenBSD, and which model licences allow us to bundle the files.
2. For now the **main model plans**, the user approves, and the main model says what it needs so a tiny model can make the tool call. Propose the prompt and the exact plan and instruction format.
3. https://github.com/stablyai/orca (parallel agents in git worktrees, one coordinator) and https://github.com/DietrichGebert/ponytail (decision ladder before writing code; could ship as a skill).
4. Other current work on small-model agents: planning, tool calling, context trimming, verification.

## Report
`chatgpt-contributions/REPORT-006.md`: release links, CI results, what changed, what you did not run or verify. Commit parts 3, 4 and the report with `[skip ci]`. Then tell the user "check".
