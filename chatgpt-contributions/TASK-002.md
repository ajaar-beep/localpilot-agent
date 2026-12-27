# TASK-002: wire in the gatekeeper's fixed rules, release 0.11.0, answer design questions

Read BRIEFING.md first. For this task only, you may edit `src/`, `Cargo.toml` and `README.md`.

## Part A: code
1. Move `gatekeeper.rs` to `src/gatekeeper.rs` and include it as `src/main.rs` includes the other files (adjust `//!`, `#!` and test module lines so `include!` compiles).
2. Tool and command output: apply `strip` before the model sees it; if `looks_binary`, send a short notice instead.
3. Run `check_call` against the tool's own schema **before** the approval prompt; on error return it to the model and do not ask the user. Check every tool schema works with it.
4. Online (non-local) profiles only: redact secrets in outgoing messages with the existing `redact` in `extras.rs`, keeping line breaks. Never change stored history or files.
5. Set version 0.11.0 and add a short README note. Add tests for 2-4.

## Part B: build and release
- Work on branch `gatekeeper` (no `[skip ci]`); CI builds and tests all three systems there without releasing.
- Only when all three are green, merge into `main` without `[skip ci]`. CI then releases v0.11.0 as a pre-release.
- If you cannot see CI results, stop after pushing the branch and say so.

## Part C: write `REPLY-002.md` (commit to `main` with `[skip ci]`)
1. What you changed, the CI result, what is unverified.
2. What is wrong or missing in the gatekeeper design?
3. Which tiny model for the planner and which for tool calling, on a CPU without a GPU? Give licence, size and a source link for every claim.
4. How should the main model ask for a tool without seeing tool schemas?
5. Which existing project already does this middle-man job, and what should we reuse?
