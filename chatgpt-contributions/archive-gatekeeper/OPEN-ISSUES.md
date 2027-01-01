# Open issues and completion register

**Snapshot:** gatekeeper at af42c4d404bf0428151a7a04447efde7362a7fed (2026-12-28).  
**Important:** CI run #78 passes Windows, Linux musl and OpenBSD. This does not establish target-machine runtime behavior.

Statuses: **Done (code visible)**, **Partial**, **Not done**, **Unverified**.

## P0 — Build correctness and security

### GK-001 — Restore compilable Rust module boundaries
- **Status:** Not done; release blocker.
- main.rs uses include!("scan.rs"); scan.rs starts with inner module doc comments and imports names already imported by main.rs. CI #58 fails on Windows and Linux with E0753 and E0252.
- OpenBSD job also failed; exact independent cause was not established from inspected log excerpt.
- **Done when:** replace include! with real modules or make included files valid in shared namespace; all target CI tests/builds pass.

### GK-002 — Harden path validation against symlink/TOCTOU races
- **Status:** Partial.
- Resolver canonicalizes nearest existing base and rejects ..; search skips symlinks. Workspace writes resolve then create/write, leaving a race if another process changes path components between validation and use.
- **Done when:** use handle-relative/no-follow operations where supported or document narrower threat model; add adversarial symlink/race tests for Windows and Unix.

### GK-003 — Bind approvals to exact structured operations
- **Status:** Partial.
- Current flow displays a command string for shell calls and a resolved target for some workspace writes. This is not a durable binding to tool name + canonical complete arguments + working directory + expiry/nonce. Persistent allow permissions intentionally bypass per-call prompting.
- **Done when:** canonical approval envelope generated, displayed, stored and compared at execution; any argument/context change invalidates approval; tests cover replay and mutation.

### GK-004 — Define and enforce hard model request budgets
- **Status:** Not done.
- Main request path uses estimated character/token ratios and context trimming; /props/usage calibration is opportunistic. Scan core uses Unicode-scalar count plus fixed overhead. Neither is tokenizer-backed guarantee.
- **Done when:** tokenizer selected per model/template where possible; fallback margin validated; input/output hard caps enforced immediately before request; overflow rejected/recorded; tests compare actual tokenizer counts.

## P1 — Complete Gatekeeper and evidence pipeline

### GK-005 — Integrate scan into TUI
- **Status:** Not done.
- scan.rs has UTF-8-safe tokenizer-counted chunking, SQLite run/chunk ledger, content/config/model invalidation, bounded retry/resume, bounded work (max 32 chunks/call), original persisted source text and profile-specific prompt redaction/framing. Core API only; no TUI integration.
- **Missing:** user command (e.g. /scan), file selection, progress display, cancellation, pause/resume controls, error inspection, report synthesis and end-to-end tests.
- **Done when:** scan is reachable from TUI; progress/cancel reliable; interrupted scans resume; users can inspect source ranges and findings.

### GK-006 — Replace byte-only chunking with calibrated/token-aware chunking and structural retrieval
- **Status:** Partial.
- Scan chunks must use the per-model calibrated task limit and server tokenizer counts, not a fixed 600-byte size or Unicode-scalar token estimate. This is still not syntax-aware and does not preserve imports, symbols, call graph, shared invariants or cross-file dependencies.
- **Done when:** structural metadata, parent-file provenance, symbol/import references and configurable neighbour slices exist; direct unchunked/wider-budget route exists.

### GK-007 — Implement versioned evidence envelopes
- **Status:** Not done.
- Scan records chunk offsets/results, but no shared versioned evidence schema with explicit status, source, excerpt, truncation and omitted byte/line metadata.
- **Done when:** required fields from DECISIONS.md are emitted and validated; multi-chunk results preserve chunk IDs and byte ranges; consumers cannot mistake partial evidence for complete evidence.

### GK-008 — Add deterministic Tier 0 retrieval
- **Status:** Not done.
- workspace_search is a simple case-insensitive recursive line scan (bounded to 2,000 files/100 hits). No ripgrep integration or SQLite FTS5 index was found in inspected implementation/dependencies.
- **Done when:** file/binary inventory, ripgrep, FTS5, structural chunking, redaction, path checks, resumable ledger and evidence envelopes work together; benchmark baseline reproducible.

### GK-009 — Make scan ledger safe under concurrency and crashes
- **Status:** Partial / unverified.
- SQLite persistence and retry/resume exist. No exclusive claim/lease around selecting/processing a pending chunk was observed; two concurrent workers may process same pending row. Retry count is bounded and exhausted failures are skipped, but crash/concurrency safety remains unverified.
- **Done when:** atomic claim/lease, retry limits/backoff, stale-lease recovery, transaction invariants, crash injection and concurrent-worker tests exist.

### GK-010 — Review redaction and untrusted-content handling
- **Status:** Partial.
- Common-secret redaction and terminal cleanup exist. Scan persists sanitized chunk text and wraps model-bound content as untrusted. README says redaction is not full scanner and outbound redaction applies only to non-local profiles.
- **Done when:** threat model and false-negative/positive tests cover Unicode obfuscation, nested JSON, tool output, local-vs-online paths and stored-data handling. Do not call this DLP or complete prompt-injection prevention.

### GK-011 — Add progress, cancellation and bounded resource controls
- **Status:** Not done for scan UI.
- Per-invocation chunk cap exists; no TUI cancellation/progress integration. Define wall-clock, file-size, total-chunk, DB-growth and model-call budgets.
- **Done when:** cancellation is cooperative and persisted; partial completion cannot be misreported; UI remains responsive.

## P1 — DG and ML roles

### GK-012 — Implement DG orchestration and tiny-model integration
- **Status:** Not done.
- Optional feature exposes an advisory enum/trait and no-op implementation. No production adapter, tiny-model integration or live caller/tool-dispatch wiring was found.
- **Required architecture:** DG contains the tiny model and owns dynamic routing/tool selection, structured tool-call preparation, retrieval coordination and the tool loop. DG may dispatch a tool only after SG validation/authorization. SG remains first after the user and authoritative.
- **Done when:** DG orchestration is wired; tiny-model requests/results are bounded and treated as untrusted; every tool operation passes SG; tests prove DG/model output cannot bypass SG, mutate approved arguments or execute after denial.

### GK-013 — Establish Tier 0 retrieval benchmark
- **Status:** Not done; proposed corpus size not approved.
- No benchmark dataset, query set, recall results or target-machine measurements found.
- **Done when:** obtain explicit acceptance of a representative corpus and relevance-labelled queries; measure recall@5/@10, end-to-end latency, peak RSS, per-language scores, cross-file dependency accuracy and performance with task model loaded; record swap and CPU conditions.

### GK-014 — Evaluate ML sidecars one at a time
- **Status:** Not started; intentionally deferred.
- Candidate list and roles are in DECISIONS.md. No model selected, integrated or benchmarked on the documented target host.
- **Done when:** exact checkpoint/runtime/license/hash recorded; target instruction-set compatibility established; feature-flagged single-slot lease works; candidate clearly beats FTS5 baseline without swap; otherwise remove it.

### GK-015 — Verify target-host runtime feasibility
- **Status:** Unverified.
- Runtime/provider compatibility on the target host is not established. Do not assume binaries support the host's instruction set.
- **Done when:** inspect actual binaries/build flags and run minimal inference smoke test on target hardware; record RSS, latency and instruction requirements.

## P2 — Architecture and maintainability

### GK-016 — Replace include! with real Rust modules
- **Status:** Not done.
- main.rs includes many source files into one module; this caused current scan module doc/import collision.
- **Done when:** use mod declarations, explicit visibility and module-local imports; test cross-platform.

### GK-017 — Add atomic file replacement and session import
- **Status:** Not done; listed in current roadmap.
- **Done when:** safe temp-write/fsync/rename semantics per platform, import validation and rollback tests.

### GK-018 — Improve compaction and session lifecycle
- **Status:** Partial / roadmap item.
- Session export/backup/recovery exist; import and model-written compaction summary remain listed as work.
- **Done when:** import validates schema/version and summaries preserve key facts, decisions and provenance.

### GK-019 — Windows 10 smoke tests
- **Status:** Not done / unverified.
- CI Windows compilation/test is not equivalent to running on Windows 10. README explicitly says PowerShell and Windows Job Object paths are not tested.
- **Done when:** real Windows 10 tests cover server start/stop, /shutdown, PowerShell, stdout/stderr, approval, permissions, cancellation/process tree, path handling and SQLite recovery.

### GK-020 — Split monolithic TUI/turn implementation
- **Status:** Partial.
- Multiple source files are included into main.rs; roadmap acknowledges real modules are pending.
- **Done when:** separate UI, orchestration, policy, storage and retrieval APIs with tests/contracts.

### GK-021 — Extend /calibrate with task-size reliability measurement
- **Status:** Not done; scope-blocked in TASK-005.
- Existing /calibrate still measures recall and counting. It does not yet benchmark a range of real task classes, combine measured reliable task limits with publisher-reported context figures, or persist separate evidence/provenance for those values.
- The implementation lives in `src/engine.rs`, which TASK-005 explicitly excludes from its allowed edit list. Do not modify that file without revised authorization.
- **Done when:** user authorizes the engine file; /calibrate reports model fingerprint, publisher-reported context, measured task-class reliability, repeat count and tokenizer-derived input counts separately; tests cover persistence and model invalidation.

## P3 — Deferred features (not Gatekeeper release blockers)
- The proposed 200 MB corpus is not accepted as a project requirement; no corpus, relevance-labelled query set or benchmark results have been supplied.

- ConPTY / interactive terminal support.
- Git-aware tools.
- PDF/OCR ingestion.
- Broader document parsers and format-aware extraction.
- Optional semantic retrieval, reranking, NER and injection classifiers, only after Tier 0 benchmarks.
- Model-assisted memory/summarization must preserve source provenance and remain non-authoritative for security.

## Release gates

1. P0 compile and security issues resolved.
2. P1 Gatekeeper/evidence/Tier 0 core complete for declared release scope.
3. Unit, integration, adversarial and crash-recovery tests pass on Windows, Linux and OpenBSD CI.
4. Real Windows 10 smoke test passes.
5. Reference-host benchmark demonstrates no swap and acceptable latency/RSS for the selected configuration.
6. Documentation, version and changelog match shipped behavior.
7. Explicit user approval before merge to main or stable release.
