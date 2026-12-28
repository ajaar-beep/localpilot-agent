# LocalPilot roadmap

Status snapshot: gatekeeper branch, 2026-12-27. Detailed architecture decisions: DECISIONS.md. Tracked work and acceptance criteria: OPEN-ISSUES.md.

## Done (existing product capabilities; not a claim of Gatekeeper completion)
- 0.3.0: command approval, live output, SQLite sessions, managed server.
- 0.4.0: streaming, context compaction, process-tree kill, session export/backup/recovery, dynamic tool exposure.
- 0.5.0: UI colors/status, editing and history, session/turn deletion, workdir/permissions, memory/skills, chunked reads.
- 0.11.0 code includes deterministic tool-call argument validation, terminal-output sanitation, common-secret redaction for non-local requests, and a reusable resumable scan core. See IMPLEMENTATION-REPORT.md for exact scope and limitations.

## P0 — Build and security blockers
- [ ] Fix Rust compilation: scan.rs is included into main.rs but contains module-level doc comments/imports that conflict in the shared namespace. CI run #58 fails on Windows and Linux.
- [ ] Audit path validation for symlink/TOCTOU races.
- [ ] Bind approvals to exact structured operation + canonical arguments + working directory + expiry/nonce.
- [ ] Enforce real hard request token budgets, not only character/token estimates.

## P1 — Gatekeeper and deterministic retrieval
- [ ] Wire resumable scan core to a TUI command; add progress, cancel, pause/resume and result inspection.
- [ ] Replace byte-only scan chunks with structural/context-aware chunking and cross-file provenance.
- [ ] Implement versioned, loss-aware evidence envelopes.
- [ ] Build Tier 0: file/binary checks, ripgrep, SQLite FTS5, structural chunking, redaction, path validation and resumable ledger.
- [ ] Add ledger atomic claims/leases, crash/concurrency tests and bounded retries.
- [ ] Implement DG orchestration: tiny model inside DG, tool routing/dispatch and retrieval coordination; enforce SG authorization before every tool execution.
- [ ] Complete Windows 10 smoke tests for PowerShell, permissions, process-tree cancellation and /shutdown.
- [ ] Replace include! source composition with real Rust modules.
- [ ] Add session import, model-written compaction summaries and atomic file replacement.

## P2 — Measure before adding ML
- [ ] Benchmark Tier 0 against the real 200 MB+ multilingual corpus: recall@5/@10, end-to-end latency, peak RSS, language-stratified results, cross-file dependency accuracy, and task-model-loaded condition.
- [ ] Evaluate one optional DG ML capability at a time behind a Cargo feature and single-slot resource lease.
- [ ] Verify target instruction-set/runtime compatibility and no-swap performance on the documented reference host. Keep a sidecar only if it clearly beats Tier 0.

Candidate ML roles and previously discussed model families are recorded in DECISIONS.md. None is selected or benchmarked yet.

## Later / deferred
- ConPTY, Git-aware tools, PDF/OCR and broader format-aware extraction.
- Semantic embeddings, reranking, NER and injection classifiers, only after Tier 0 has a measured baseline.

## Non-goals
- No automatic cloud fallback or telemetry.
- Approval is not a sandbox.
- DG/ML output never grants permissions or changes SG decisions.
