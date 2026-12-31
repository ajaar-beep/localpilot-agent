# TASK-008 completion report

## Completed

- Read `BRIEFING.md` and `TASK-008.md` before making the Task-008 changes.
- Rewrote section 5 of `RESEARCH.md`: user-approved numbered plan, plain-language main-model step request, one candidate tool call from DG, SG validation, exact-operation approval, fail-closed handling of malformed/uncertain DG output, and resumable evidence.
- Created `RESEARCH-2.md` after source review of 10 projects: little-coder, SmallCode, coding-guardrails, Forge, mini-swe-agent, Aider, Goose, smolagents, bobbin, and smolcode. It compares source mechanisms with the current `src/` implementation, records measured effects and their provenance, costs and licences, and ranks five implementation ideas with files to change. No application code was written.
- Updated `DATA.md` with source schemas, licences, upstream sizes/splits, label provenance, limitations, data-fit assessment, and importer instructions.
- Added `data/fetch_public.py`. It uses the standard library plus optional Hugging Face `datasets`, streams pinned revisions, records declared licence/revision/label method/row counts/SHA-256 in a manifest, validates mapped calls against LocalPilot's current tool schema, and writes outside the repository. It refuses repository and `benchmarks/` output/cache paths.
- Confirmed NoisyToolBench is released: 200 modified test instructions and evaluation outputs are present in its public repository. It is evaluation-only and was not imported.
- Found no clean public dataset matching LocalPilot's exact route labels, `clear/ask` policy, or tool schemas. This is recorded rather than inventing a mapping.
- Documented additional PowerShell candidates and their limits: Shell Safety v1.1 is synthetic; PSStrikes has no reviewed risk labels; MPSD lacks a located licence; ShellRisk-Bench is binary/context-free and has mixed upstream licensing.

## Public-data import policy

The importer requests only `train` splits. KRLabs rows are further filtered to `metadata.source == "synthetic"`, excluding SWE-derived records. No benchmark test split is loaded. xLAM remains opt-in because Hugging Face gates access; its single-call records require an explicit tool/argument map. Unmapped or multi-call records are skipped, not guessed.

Upstream sizes documented in `DATA.md` are source-card counts, not actual converted counts from this run. No downloaded dataset or converted public data was committed.

## Verification and limitations

- TASK-007 datasets were revalidated: `tools.jsonl` 240/240 unique with 30 per six tools and 60 distinct `none` rows; `ask.jsonl` 300/300 unique with 150/150 labels and no remaining identified underspecified clear rows; `risk-powershell.jsonl` 450/450 unique with 150 new argument-sensitive examples. All 16 checked command/alias patterns cover `allow`, `ask`, and `deny`.
- No PowerShell command or imported dataset was executed.
- `fetch_public.py` was not run. The available Python environment lacks the optional `datasets` package; the committed script could not be staged into the available container for execution. Its dependency-free `--self-test` therefore remains unrun, as do all downloads and actual converted-row counts.
- All external performance numbers are explicitly labelled author-reported or independent in `RESEARCH-2.md`; no external project was executed and no benchmark result is claimed as independently reproduced.
- No files outside `chatgpt-contributions/` were changed. Commits use `[skip ci]`.

