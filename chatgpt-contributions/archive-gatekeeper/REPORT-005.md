# TASK-005 implementation report

**Branch:** `gatekeeper`  
**Source commit inspected:** `214d0f4f5a9bcc654372a19e4bc56669073b8ce2`  
**Date:** 2026-12-28  
**Scope:** TASK-005's six permitted files, plus this report. No changes to `main`.

## Completed

- Rewrote the architecture decision around the main task model as the reasoning engine and Gatekeeper as the chunking, policy, approval and tool/result control path. Marked chunk approval, rule propagation and orchestration as intended design, not shipped behavior.
- Reordered the roadmap: model enchantment/calibration, prompt splitting and approval, planner, tool-calling model, then files/retrieval behind the deterministic-baseline benchmark.
- Marked the proposed 200 MB corpus as **proposed, not accepted**.
- Added publisher-linked candidates with parameter counts and licence labels:
  - FunctionGemma 270M — Gemma Terms of Use; intended for task-specific fine-tuning.
  - LFM2.5-230M — 230M, LFM-1.0.
  - LFM2.5-1.2B-Instruct — 1.17B, LFM-1.0.
  - EmbeddingGemma 2 — 270M text/code or 740M multimodal, Apache-2.0.
- Replaced fixed 600-byte scan chunks and Unicode-scalar token estimates with tokenizer-counted chunking controlled by a calibrated token ceiling. Added the llama-server `POST /tokenize` helper and validates its returned token array.
- Changed scan persistence to retain original source text. Redaction is now applied only to online-profile prompts; local prompts retain the original text.
- Bounded each failed chunk to three attempts. Retryable failures are selected first; exhausted failures are skipped so later chunks can proceed.
- Added tests for calibrated chunk sizing, tokenizer response parsing, retry ordering/exhaustion, later-chunk progress, and local-versus-online redaction.
- Corrected the documentation's 0.11.0 scan claim and stale build-failure status.

## Scope limitation — calibration command

The existing `/calibrate` implementation is in `src/engine.rs`. TASK-005 explicitly prohibits editing that file. Therefore this task does **not** extend the command with task-class reliability probes or publisher-context comparison. The scan API now requires a calibrated token ceiling, but no live `/calibrate` caller supplies it yet. This is recorded as GK-021 in `OPEN-ISSUES.md`. A revised task must authorize `src/engine.rs` to complete that portion.

The scan core is still not connected to the TUI. The per-chunk/approve-all screen, repeated whole-prompt rule propagation, planner and tool-calling model integrations remain planned, not implemented. The `/tokenize` helper and callback path are not exercised against a running llama-server in this task.

## CI and verification

- Last confirmed green baseline: GitHub Actions run **#78**, commit `af42c4d404bf0428151a7a04447efde7362a7fed`; Windows, Linux musl and OpenBSD jobs all passed.
- TASK-005 changes triggered new Actions runs. At report time, the scan implementation/test runs were queued; no green result for commit `214d0f4f5a9bcc654372a19e4bc56669073b8ce2` was confirmed. Treat current CI as **pending/unverified**, not passed.
- No local `cargo fmt`, `cargo test`, `cargo clippy`, live-server test or Windows 10 smoke test was run.
- Model runtime compatibility, actual task reliability, approval UX, tokenizer/template parity and target-host resource use remain unverified.

## Files changed

- `DECISIONS.md`
- `ROADMAP.md`
- `OPEN-ISSUES.md`
- `IMPLEMENTATION-REPORT.md`
- `src/scan.rs`
- `src/scan_tests.rs`
- `chatgpt-contributions/REPORT-005.md` (this report)

No merge or changes to `main` were made.
