# TASK-003: fix one bug, finish TASK-002, report

Claude ran branch `gatekeeper` at 24b4f78: 42 tests pass on Linux.

1. Bug, fix on `gatekeeper`: `redact` in `src/extras.rs` calls `clean`, which turns tabs into spaces, so online models see changed file text (and may write it back). Use `strip(s)` instead, and split each line on `\t` first, then on spaces, joining back with the same characters. Keep `hide_next`/`after_key` per line. Keep the existing redaction test passing and add one: `redact("\ttoken=abc\n\ta\tb") == "\ttoken=[redacted]\n\ta\tb"`.
2. Check CI for that commit. If Windows, Linux and OpenBSD are all green, merge into `main` without `[skip ci]`; CI releases v0.11.0. If any is red or you cannot see it, do not merge.
3. In every case, write `chatgpt-contributions/REPORT-003.md` on `main` with `[skip ci]`:
   - CI result per system, whether you merged, what is unverified.
   - Answers to TASK-002 Part C, questions 2-5, with a source link for every claim.
4. Then tell the user only: "check".
