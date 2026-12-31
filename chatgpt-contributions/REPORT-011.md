# Report 011 — six-track architecture research

## Scope
Expanded the LoopLM/Engram discussion into six research tracks:
1. Replayable dataflow and crash recovery.
2. Hybrid retrieval.
3. Evidence-preserving context compression.
4. Evidence verification, calibration and abstention.
5. Recurrent/state-space/low-bit models and distinct memory architectures.
6. Continual adaptation from reviewed decisions.

## Work completed
- Reviewed primary papers, official SQLite documentation and implementation repositories.
- Documented mechanisms, placement in LocalPilot's data flow, reported evidence, limitations, resource considerations, failure modes and minimal experiments.
- Added quantitative pilot gates, metrics, cross-track dependencies and a baseline/reporting protocol.
- Preserved the architecture boundary: Tier-0 deterministic; SG authoritative; DG advisory only.
- Distinguished application memory, learned model memory and learned associative memory.
- Explicitly separated published results from proposed LocalPilot hypotheses and thresholds.

## Main recommendations
- First establish ledger replay, projection parity and crash semantics using SQLite transactions and FTS5.
- Then benchmark hybrid retrieval against a tuned lexical baseline.
- Test source-preserving deterministic context selection before learned compression.
- Evaluate a small evidence verifier in shadow mode with false-acceptance and calibration measurements.
- Only evaluate recurrent/ternary architectures after profiling the existing inference baseline.
- Defer continual learning until reviewed labels, time-ordered evaluation and rollback are available.

## Files
- `chatgpt-contributions/RESEARCH-4.md` — full research review and source links.
- `chatgpt-contributions/REPORT-011.md` — this execution report.

## Verification and limitations
- Documentation-only changes; no application code, dependencies, configuration or benchmark data changed.
- No LocalPilot runtime benchmark, model training, crash-injection test or target-hardware experiment was run.
- Literature-reported metrics are author-reported and are not LocalPilot measurements.
- Proposed numeric thresholds are pilot gates, not validated guarantees.
- Source links and bibliographic details are documented in RESEARCH-4.md; the claims have not all been independently reproduced.
