# LocalPilot roadmap

## Done
- 0.3.0: command approval, live output, SQLite sessions, managed server.
- 0.4.0: streaming, context compaction, process-tree kill, session export/backup/recovery, dynamic tools.
- 0.5.0: UI colors/status, editing and history, session/turn deletion, workdir/permissions, memory/skills, chunked reads.

## Next
- Wire the resumable scan core to a TUI command and add progress/cancel controls.
- Implement a concrete optional DG adapter; current feature exposes only an advisory interface and no-op implementation.
- Windows smoke test of /shutdown and permissions.
- Real Rust modules instead of include!.
- Session import, model-written compaction summaries, atomic file replacement.

## Later
- ConPTY, Git-aware tools, PDF/OCR, local FTS indexing.

## Non-goals
- No cloud fallback or telemetry. Approval is not a sandbox.
