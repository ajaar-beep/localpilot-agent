# Implementation report — Gatekeeper, scan and retrieval

**Inspected branch:** gatekeeper  
**Inspected commit:** af42c4d404bf0428151a7a04447efde7362a7fed  
**Package version:** 0.11.0  
**Inspection date:** 2026-12-28  
**Verification:** GitHub source inspection and Actions run #78 inspection. No local cargo fmt/test/clippy or real target-machine smoke test was run.

## Executive status

**Gatekeeper remains partially implemented and is not release-ready.** The current branch CI passes Windows, Linux musl and OpenBSD; this is not evidence of target-machine runtime behavior. The scan core is not connected to the TUI. Tier 0 retrieval, structural/cross-file evidence, hard tokenizer budgets, exact-operation approval binding, DG orchestration/tool integration and Windows 10 smoke tests remain outstanding.

## 1. What exists in code

### Static Gatekeeper (SG)
- Tool-call argument parsing and a strict supported JSON-schema subset: required properties, known properties, supported types, integer coercion and nested array-item checks.
- Limits tool argument JSON to 64 KiB and nesting depth 32.
- Terminal output sanitation removes ANSI/OSC and control/hidden-format characters, normalizes line endings, and supports binary-output detection.
- Untrusted tool output can be framed and bounded before returning to the model.
- Common-secret redaction is applied to messages sent to non-local/online profiles. This is not a complete scanner and does not rewrite stored history/files.
- Existing path resolver canonicalizes paths, rejects parent traversal and restricts paths to workspace/allowed directories; recursive search skips symlinks.
- Existing permissions are allow/ask/deny. Shell command text is shown for approval; some workspace writes display a resolved target.

### Resumable scan core (src/scan.rs)
- UTF-8-safe chunking is now driven by a per-model calibrated task-token ceiling and an injected tokenizer counter; fixed 600-byte chunk sizing and Unicode-scalar-as-token assumptions are removed.
- A llama-server `/tokenize` counter helper uses the server's token array length. It must be called by the scan integration; the current TUI has no scan command or live caller.
- SQLite retains original source text for local analysis. Only online-profile prompts are redacted; local prompts preserve source text. Model-bound content remains framed as untrusted.
- Failed chunks are retried at most three attempts and remain first in the queue while retryable; exhausted failures no longer block later pending chunks.
- Work remains bounded to at most 32 chunks per invocation.
- Fingerprint remains non-cryptographic and suitable only for cache invalidation, not identity or integrity.
- Tests cover token-count-driven chunking, retry exhaustion/ordering, local-vs-online redaction and prompt budget enforcement.

### Dynamic Gatekeeper (DG)
- Optional Cargo feature dynamic-gatekeeper exposes advisory DgAdvice and a trait plus no-op implementation.
- Static decision helper returns the SG decision regardless of DG advice.
- No concrete adapter or live caller integration was found.

## 2. What is not complete

- No TUI /scan command, progress/cancel UI, pause/resume UX, source selection or final synthesis flow.
- Scan chunking is byte-oriented, not language/syntax-aware; no import/call-graph/cross-file dependency preservation.
- No shared versioned evidence envelope with explicit truncation and omitted byte/line metadata.
- No ripgrep integration or SQLite FTS5 retrieval index was found. Existing workspace_search is a simple bounded recursive line scan.
- Main model prompt budgeting remains estimate-based; scan's Unicode-scalar estimate is also not a true tokenizer guarantee.
- No atomic pending-chunk claim/lease was observed for concurrent scan workers.
- Approval is not yet bound to a canonical structured operation, full args, working directory and expiry/nonce. Persistent allow mode bypasses per-call confirmation by design.
- Path validation is not a hardened filesystem sandbox; TOCTOU race resistance is not established.
- Source files remain composed with include! rather than proper Rust modules.
- Session import, model-written compaction summaries and atomic file replacement remain on roadmap.
- Windows 10 PowerShell/Job Object behavior and /shutdown are not smoke-tested.

## 3. CI status — release blocker

GitHub Actions run #58 for commit 623ec81927f742412d8a642ffafd0d2e463c7f54 completed with **failure**:
- Windows: cargo test --release failed.
- Linux musl: cargo test --release failed.
- Both logs show E0753 for inner doc comments at the start of src/scan.rs and E0252 duplicate imports (anyhow, params, Connection, Path, Result) because scan.rs is included into main.rs shared namespace.
- OpenBSD job failed too; its independent root cause was not confirmed in this inspection.
- Release job was skipped because required jobs failed.

This report must not be interpreted as a passing build or successful target-machine test.

## 4. Corrected Gatekeeper placement and workflow

The intended order is **User → SG → DG**, not User → model → SG.

- **User:** ultimate authority and final veto.
- **SG:** first LocalPilot control component after the user; deterministic authority for policy, schema/argument validation, path checks, permissions, approval, output bounds/sanitation and audit.
- **DG:** dynamic orchestration layer containing the tiny model. It is planned to route tasks, select and coordinate tools, prepare structured calls, manage the tool loop and coordinate retrieval/evidence.
- **Task model:** the user's configured main local LLM for substantive reasoning and answer synthesis. This is distinct from DG's tiny model. The earlier label "primary LLM" was ambiguous and is retired.

Tool workflow: DG proposes/prepares an operation → SG validates and authorizes it → DG's dispatcher invokes it → result returns through SG sanitation/bounds → DG coordinates the next step. SG denial is final. Neither DG nor either model can grant permissions or overrule SG.

The tiny model belongs inside DG. Tool orchestration belongs to DG; deterministic enforcement remains SG's responsibility. This is the intended architecture, not a claim that all these components are implemented in the inspected code.

## 5. ML placement and candidates

Planner/tool-calling candidates added from publisher sources:
- FunctionGemma (270M; Gemma Terms of Use; https://ai.google.dev/gemma/docs/functiongemma). Publisher describes it as a fine-tuning base for task-specific function calling; zero-shot production reliability is unverified.
- LFM2.5-230M (230M; LFM-1.0; https://huggingface.co/LiquidAI/LFM2.5-230M).
- LFM2.5-1.2B-Instruct (1.17B; LFM-1.0; https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct). Publisher recommends agentic/extraction use but not programming.
- EmbeddingGemma 2 (270M text/code; 740M multimodal; Apache-2.0; https://gemma.ai/models/embeddinggemma/). Candidate for embedding-based ranking/retrieval, not a cross-encoder reranker.

All are proposed only; no integration or benchmark winner is claimed.

The accepted strategy is deterministic Tier 0 first: file/binary checks, ripgrep, SQLite FTS5, structural chunking, redaction, path validation, resumable ledger and versioned evidence envelopes. Benchmark it on a representative corpus before evaluating learned sidecars. A 200 MB corpus is proposed, not accepted; no corpus or relevance labels are currently committed.

Previously discussed candidates (none selected/integrated/benchmarked):
- Embeddings: all-MiniLM-L6-v2 (22.7M, 384-d; English), bge-small-en-v1.5 (English), EmbeddingGemma-300M (reported multilingual/100+ languages).
- Reranking: ms-marco-MiniLM-L6-v2 (22.7M cross-encoder; English-oriented).
- Injection advisory: Llama Prompt Guard 2 22M and 86M (22M noted as weaker multilingual).
- Entity extraction: GLiNER-small-v2.1 (166M; English) and GLiNER-multi-v2.1 (209M).
- DeBERTa-v3-xsmall was mentioned, but exact checkpoint/task was not established in retrieved record.

Proposed roles: embedding for semantic candidate retrieval; reranker for second-stage ordering; injection classifier for warnings/triage; NER for entity/symbol linking. All remain DG advisory. Exact model URLs, checkpoints, quantization, license, runtime compatibility, memory and latency are unverified and must be checked before adoption.

Evaluation gate: one challenger at a time, optional Cargo feature, single-slot resource lease; measure recall@5/@10, end-to-end latency, peak RSS, stratified retrieval scores, cross-file dependency retrieval and performance while the task model is loaded. Record the tested host's CPU features and memory conditions. Any sidecar causing swap fails; retain only if clearly better than ripgrep + FTS5 + structural chunking.

## 6. Release criteria

1. Resolve compile errors and all P0 issues in OPEN-ISSUES.md.
2. Complete declared Gatekeeper/evidence/Tier 0 release scope.
3. Pass Windows, Linux and OpenBSD CI.
4. Run actual Windows 10 smoke tests.
5. Benchmark target-host RAM/latency and verify no swap for selected configuration.
6. Align README, roadmap, version and release notes with verified behavior.
7. Obtain explicit user approval before merging to main or publishing stable.

See DECISIONS.md for durable architecture decisions and OPEN-ISSUES.md for issue-level acceptance criteria.
