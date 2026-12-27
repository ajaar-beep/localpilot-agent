# Implementation report — Gatekeeper and resumable analysis

## Existing architecture retained
The repository already contained a deterministic tool-call validator and terminal sanitization in src/gatekeeper.rs, outbound secret redaction in src/turn.rs, SQLite persistence in src/store.rs, context budgeting, and process-tree cleanup. These were retained; no tool routing or approval flow was replaced.

## Added
- src/scan.rs: deterministic UTF-8-safe chunking, content/config/model fingerprinting, SQLite run/chunk ledger, persisted results and failures, retry/resume, bounded per-invocation work.
- Input budget is conservatively estimated at one token per Unicode scalar plus prompt overhead, capped at 1,000. The analysis callback receives a 1,500-token output ceiling.
- Scan chunks are redacted and stripped before SQLite persistence; the model-bound copy is additionally framed as untrusted input. Raw source files are never rewritten. The ledger stores the sanitized chunk text and findings locally.
- Dynamic Gatekeeper advisory contract is optional behind the dynamic-gatekeeper Cargo feature. Its result cannot authorize a Static Gatekeeper denial; the default implementation is no-op.
- Tests cover UTF-8 chunking, resume/invalidation, retry, redaction/framing, and SG precedence.

## Deliberate limitation
The scan engine is a reusable core API, not yet wired to a TUI /scan command. The TUI command path is monolithic; adding an untested command without a local Rust toolchain would risk existing behavior. A later UI integration can call process_scan_chunks and render ScanProgress.

Fingerprints are non-cryptographic and used only for cache invalidation, not trust or identity. No local cargo fmt/test/clippy execution was available through this GitHub-only editing path; CI must validate the commits.
