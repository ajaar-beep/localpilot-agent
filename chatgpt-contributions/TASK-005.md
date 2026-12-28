# TASK-005: correct the plan, the model list and the scan code

Work on `gatekeeper` only. Edit only `DECISIONS.md`, `ROADMAP.md`, `OPEN-ISSUES.md`, `IMPLEMENTATION-REPORT.md`, `src/scan.rs`, `src/scan_tests.rs`. Do not merge. No personal details.

## Core idea (write it first in DECISIONS.md)
The main model is only the brain. The gatekeeper splits the user's prompt into chunks sized by enchantment (per-model calibration), so the main model gives more reliable output. Rules that apply to the whole prompt travel with every chunk, nothing is lost, and the user approves the chunks one by one or all at once. Tool use, sanitising and results also go through the gatekeeper.

## Order
1. Enchantment: extend `/calibrate` to measure the task size a model handles reliably, combined with publisher figures. Today it only tests recall and counting.
2. Prompt splitting by that size, with the approval screen.
3. Planner model. 4. Tool-calling model. 5. Files and retrieval; the deterministic-baseline benchmark gates this step only.
Mark the 200 MB corpus as proposed, not accepted.

## Models
Add planner and tool-calling candidates (at least FunctionGemma 270M, LFM2.5 230M and 1.2B) and EmbeddingGemma 2 for ranking, each with size, licence and source link.

## Scan code, with a test for each
1. Chunk size comes from calibration, not the fixed 600 bytes.
2. A failing chunk is retried a limited number of times and never blocks later chunks (`next_pending` picks it again first).
3. Redact only what goes to online profiles; local analysis sees the real text.
4. One scalar per token is not an upper bound: count with the server's `/tokenize`.

Update the outdated "build fails" and "0.11.0 includes scan" statements. Report CI and what is unverified in `chatgpt-contributions/REPORT-005.md` on `gatekeeper`, then tell the user "check".
