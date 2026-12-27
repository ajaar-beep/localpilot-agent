# LocalPilot: briefing for contributors

## Goal
Get more reliable answers from small local models (about 7-8 GB, quantized) on limited hardware.
A **gatekeeper** stands between the user and the main model. The main model only thinks.
The gatekeeper (fixed rules plus optional tiny models) owns cleaning, splitting, planning and tool use.

## Target flow (not built)
1. The prompt is cleaned by fixed rules.
2. A planner splits it into parts, sized by calibration ("enchantment"). The user approves them one by one or all at once.
3. Each part goes to the main model with the shared rules, without tool schemas.
4. The main model says what it needs in plain words; a tiny tool model turns that into a call; rules validate it; the user approves where needed; it runs.
5. Files and command output are cleaned, chunked, ranked and returned in one standard format.
6. The answer is checked before it is shown and saved.

## What exists (v0.10.0)
Rust TUI (ratatui, tokio, reqwest, rusqlite) for OpenAI-compatible local servers, mainly llama-server.
One crate; `src/main.rs` joins the other files with `include!`.
Streaming, sessions, memory and notes, skills, online profiles, token statistics, loop guard, partial answers,
rollback, `/bench`, `/compact`, bundled engine (`engine/`, `models/`), `/cpu`, `/calibrate`, head/tail trimming.

## Tensions to respect
- Smaller parts are easier for the model but lose context. Splitting one instruction over several turns hurts (https://arxiv.org/abs/2505.06120), so shared constraints travel with every part.
- Tiny models add ability but cost RAM, CPU and time on the same machine.
- The gatekeeper has authority, but the user approves the plan and risky actions.
- Cleaning must not change meaning: keep the user's words and file contents exact.
- Use existing tools first; build only what is missing.

## Approach
Order: (1) gatekeeper module with fixed rules, approval screen, standard result format; (2) tool model; (3) file chunking and ranking.
Tool model candidates: FunctionGemma 270M (needs fine-tuning), LFM2.5. Ranking: EmbeddingGemma 2. Licences not verified.
Every tiny model is optional: if missing or slow, rules only. It is kept only if a test shows a gain.

## Open issues
- Planner model not chosen; how the main model states a need is not defined.
- Terminal escape codes are removed for the screen but not from what the model reads.
- Secrets are redacted in saved notes, not before sending to online profiles.
- Missing tool arguments are detected only after user approval.
- Command output capture keeps only the first 64 KB, so the end is lost.
- Nothing tested on Windows with a real model since v0.9.1; CPU mode values are unmeasured; the output calibration (counting) is easier than real work.

## Rules for contributions
- Put work in `chatgpt-contributions/`; do not edit `src/`, `Cargo.toml` or `.github/` (a push to main can release).
- Rust 2021, `std` and `serde_json` only unless the task says otherwise, no unsafe, with tests.
- State what you did not run or verify. Put `[skip ci]` in commit messages.
- The repository is public: no keys, no personal data.
