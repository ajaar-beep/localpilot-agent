# TASK-006 completion report

## Release and merge

- **v0.14.0:** already present when this task began. Verified as a pre-release; its Windows, Linux, and OpenBSD build/test jobs passed before PR #6 was merged. [Release](https://github.com/ajaar-beep/localpilot-agent/releases/tag/v0.14.0).
- **PR #6:** merged from `picker` into `main` with a normal merge commit (no `[skip ci]`): `aafe9eaf6d47d73523ad742bb789e3d67624d5dd`. Its Windows, Linux, and OpenBSD jobs passed. [PR #6](https://github.com/ajaar-beep/localpilot-agent/pull/6).
- **Version bump:** `Cargo.toml` package version changed from `0.14.0` to `0.15.0` in commit `05d146fa61643d07f5c74ee00c788d8070dc7dee`.
- **v0.15.0:** release workflow completed successfully. Windows, Linux, and OpenBSD build/test jobs and the release job all passed. Published as a pre-release: [v0.15.0](https://github.com/ajaar-beep/localpilot-agent/releases/tag/v0.15.0).
  - `LocalPilot-windows-x64.zip`
  - `LocalPilot-linux-x64.tar.gz`
  - `LocalPilot-openbsd-x64.tar.gz`

Workflow runs: v0.14.0 `52758139207`; PR #6 merge `52759624305`; v0.15.0 `52762005646`.

## Repository changes

- `README.md`: replaced the historical/repetitive text with a new-user guide, Windows llama-server quick start, one command table, optional embedding picker setup, data/privacy notes, source-build steps, and licence/benchmark credits.
- `chatgpt-contributions/data/`: five synthetic JSONL starter files.
- `chatgpt-contributions/DATA.md`: schemas, provenance, validation, public dataset links, sizes, licences, construction/quality notes, and suitability by task.
- `chatgpt-contributions/RESEARCH.md`: runtime/platform comparison, model redistribution terms, Orca worktrees, Ponytail skill, current agent research, and a versioned plan/DG prompt proposal.
- This report is `chatgpt-contributions/REPORT-006.md`.

No files under `benchmarks/` were used to create the starter JSONL. The benchmark download script was inspected only to preserve accurate source credits; CI continues to use its existing benchmark fixtures for testing.

## Starter data and structural validation

| File | Rows | Distribution |
|---|---:|---|
| `route.jsonl` | 400 | 100 each: `none`, `read`, `write`, `shell` |
| `ask.jsonl` | 300 | 150 `clear`, 150 `ask` |
| `risk-powershell.jsonl` | 300 | 100 each: `allow`, `ask`, `deny` |
| `tools.jsonl` | 240 | 30 per current tool; 60 no-tool sentinels |
| `plans.jsonl` | 100 | 405 plan steps |

The examples were generated with **OpenAI GPT-6**. They are synthetic Windows/Linux coding and PC-task examples; the PowerShell risk file is Windows-only. They contain no copied public-dataset records or user logs.

A deterministic validation pass checked JSON parsing, exact row counts, record uniqueness, label balance, risk-command uniqueness, current tool names, tool argument field types, allowed `enable_tools` groups, and plan step tool names. All checks passed.

## Not run or not established

- No model training or human label review was performed. The synthetic labels are provisional and do not replace real user data for testing.
- No PowerShell command was executed or runtime-parsed. Never execute the `deny` examples.
- No real MiniLM GGUF + llama-server inference was run. The picker must not be described as quality- or latency-validated.
- No FunctionGemma, LFM2.5, or EmbeddingGemma 2 inference was run.
- No Candle, tract, ONNX Runtime, or OpenBSD llama.cpp build was run. Platform statements in `RESEARCH.md` are based on upstream CI/documentation; OpenBSD support for those runtimes remains unverified.
- The Windows quick-start command was checked against repository configuration and llama.cpp usage, but was not executed in this task.
- Dataset/model licence notes are source summaries, not legal review. ToolBench carries a research/education-use statement; TaskBench has conflicting licence indicators; APB/VerifierBench/Context Rot/AttnCompress code or data licences were not verified. Do not bundle their raw data/code without resolving the terms.

## Scope and remaining issues

- Outside `chatgpt-contributions/`, only `Cargo.toml` and `README.md` were edited, in addition to the explicitly requested PR #6 merge.
- The package manifest declares MIT, but the repository has no root `LICENSE` file. The README records this gap; a separate authorized change is needed to add the licence text to the source/release archive.
- `src/main.rs` still contains the literal version string `0.14.0-dev`. Only the Cargo package version was authorized for this task, so the application banner may not match the `0.15.0` package/release version. Correcting it requires a separate source-file change.
- The v0.15.0 tag targets the version-bump commit. Eleven later commits on `main` are documentation/data-only `[skip ci]` updates; no code changed after the tag. Consequently, the release archives contain the README as it stood at the tag, while the current `main` README has subsequent accuracy/order corrections. The current source README is authoritative.

