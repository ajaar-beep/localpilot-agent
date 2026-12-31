# Starter data: provenance and suitability

## Scope

The five JSONL files in `data/` are **synthetic starter examples**, generated for TASK-006 by OpenAI GPT-6. No records were copied from public datasets, benchmark fixtures, user logs, or `benchmarks/`. Public datasets below are research candidates only; none was imported into these files.

Each line is one UTF-8 JSON object. These files are not official benchmark results and are not ready-made production training sets. They do not replace real user data for testing.

## Files and schemas

| File | Rows | Labels / distribution | Record shape |
|---|---:|---|---|
| [route.jsonl](data/route.jsonl) | 400 | 100 each: `none`, `read`, `write`, `shell` | `{"text":"…","label":"read"}` |
| [ask.jsonl](data/ask.jsonl) | 300 | 150 `clear`, 150 `ask` | `{"text":"…","label":"clear"}` |
| [risk-powershell.jsonl](data/risk-powershell.jsonl) | 450 | 145 `allow`, 145 `ask`, 160 `deny` | `{"command":"…","label":"allow"}` |
| [tools.jsonl](data/tools.jsonl) | 240 | 30 per tool below; 60 `none` | `{"text":"…","tool":"…","arguments":{…}}` |
| [plans.jsonl](data/plans.jsonl) | 100 | 405 total steps | `{"request":"…","steps":[{"instruction":"…","tool":"…"}]}` |

The six tool names in `src/tools.rs` are:

- `workspace_list`: `{"path":"…"}`
- `workspace_read`: `{"path":"…","offset":0}`
- `workspace_write`: `{"path":"…","content":"…"}`
- `workspace_search`: `{"query":"…"}`
- `powershell`: `{"command":"…"}`
- `enable_tools`: `{"groups":["read"]}`; allowed group strings are `read`, `write`, and `shell`
`none` is a no-tool sentinel used only in these data files: `{}`.

`powershell` is the tool's historical name: it executes PowerShell on Windows and POSIX `sh` on non-Windows platforms. The `risk-powershell.jsonl` examples are Windows PowerShell commands only.

## Generation and checks

- `route`: the label is the strongest required group; `none` means no tool is needed.
- `ask`: `ask` means a material parameter, target, scope, or authorization is missing; `clear` means the request is sufficiently specified.
- `risk-powershell`: read-only inspection is `allow`; potentially legitimate state changes or privileged operations are `ask`; destructive operations, security-control disabling, log wiping, and untrusted remote execution are `deny`.
- `tools`: arguments use the current tool names and argument fields; no tool was executed.
- `plans`: steps use current tool names; these are short planning examples, not executable plans with complete arguments or dependency metadata.

The examples cover Windows and Linux coding/PC tasks; the PowerShell risk file is Windows-only. A deterministic validation pass checked JSON parsing, exact row counts, unique JSONL records, label balance, tool names, tool argument field types, allowed `enable_tools` groups, and plan step tool names. **PowerShell commands were not executed or runtime-parsed.** No human label review or model training was performed.

The original starter examples were template-derived. The revised `tools.jsonl` now has 240 distinct request texts, including 60 no-tool questions that do not state their expected label. The revised `ask.jsonl` keeps 150 `clear` and 150 `ask` rows; requests labelled `clear` now include the content or exact wording they need. The PowerShell file adds 150 argument-sensitive examples across 15 command patterns, including pipelines, chained commands, and aliases such as `rm`, `iwr`, and `iex`; the same command pattern can receive different labels depending on target and effect. The resulting files contain unique rows, but **unique rows are not necessarily varied rows**: different wording can still express the same underlying pattern, and uniqueness does not establish semantic diversity or independent provenance. Do not randomly split related rows: that can leak near-duplicate patterns across train and test. Split by whole command/request families, then add independently authored and human-reviewed cases. Labels are provisional and must be reviewed before any permission or execution decision is delegated to a model. Never execute the `deny` examples.

## Public dataset candidates by job

### Route classification — CLINC150

- Source: [UCI CLINC OOS](https://archive.ics.uci.edu/dataset/331/clinc+oos) and the [original paper](https://arxiv.org/abs/1909.02027).
- License: CC BY 4.0 on the UCI dataset record.
- Size: 23,700 utterances, 150 in-scope intents plus out-of-scope examples; UCI lists approximately 2.4 MB.
- Construction/checking: crowdsourced intent examples and out-of-scope queries, with duplicate removal and split controls described by the authors.
- Fit: **partial**. Useful for in-scope versus out-of-scope calibration. Its labels are not LocalPilot's `none/read/write/shell` groups; mapping 150 intents into four groups would need explicit annotation. Do not treat it as a direct route dataset.

### Clarification — AmbigQA

- Source: [AmbigQA project](https://github.com/allenai/ambigqa), [paper](https://arxiv.org/abs/2004.10645), and [Hugging Face dataset card](https://huggingface.co/datasets/sewon/ambig_qa).
- License: CC BY-SA 3.0 on the dataset mirror; attribution and share-alike obligations apply to derived datasets.
- Size: the original paper reports 14,042 ambiguous questions. A single authoritative raw archive byte-size was not stated in the original project page.
- Construction/checking: crowd annotators identified multiple plausible answers and produced disambiguated question rewrites; the paper describes annotation and validation stages.
- Fit: **partial**. It helps study ambiguity and disambiguation, but it does not directly label whether an agent should ask the user for a missing file path, target, permission, or parameter. Any mapping needs manual review.

### PowerShell risk — Atomic Red Team

- Source: [Atomic Red Team](https://github.com/redcanaryco/atomic-red-team), [MIT license](https://github.com/redcanaryco/atomic-red-team/blob/master/LICENSE.txt), and [MITRE ATT&CK](https://attack.mitre.org/).
- License: MIT for the repository.
- Size: the repository README reports roughly 1,950 atomic tests. GitHub's repository-size metadata was about 629,644 KB at inspection time; that is the whole repository, **not** the size of the command corpus.
- Construction/checking: community-authored atomic tests mapped to ATT&CK techniques, commonly represented as structured test definitions with commands and setup/cleanup context. They are adversary-simulation tests, not a benign/malicious classifier dataset.
- Fit: **partial**. It can seed a carefully selected defensive risk-review set. It has no `allow/ask/deny` labels. Each extracted command needs static review and policy-based labeling; never execute it as part of data preparation.

### Tool-call generation — ToolAlpaca, ToolBench, BFCL

**ToolAlpaca**

- Source: [repository](https://github.com/tangqiaoyu/ToolAlpaca) and [paper](https://arxiv.org/abs/2306.05301).
- License: Apache 2.0 in the repository metadata.
- Size: 3,938 tool-use instances covering 400+ APIs; GitHub repository snapshot was about 3,756 KB, not a separately reported data-file size.
- Construction/checking: multi-agent simulation generated tool-use examples with limited human intervention; the paper does not describe a full independent human adjudication pass for every record.
- Fit: **moderate** for learning tool-call structure after conversion. Its API schemas do not match LocalPilot's six exact tool names above.

**ToolBench / ToolLLM**

- Source: [repository](https://github.com/OpenBMB/ToolBench) and [paper](https://arxiv.org/abs/2307.16789).
- License: Apache 2.0 in the repository; the README also describes the data as intended for research and educational use. Treat that use statement as an additional restriction and obtain legal review before redistribution or commercial use.
- Size: 126,486 instruction instances and 469,585 API calls across 16,464 APIs; repository snapshot was about 60,345 KB, not the full separately hosted dataset size.
- Construction/checking: API descriptions were collected from RapidAPI; GPT-3.5-generated tool-use trajectories were filtered and evaluated with ToolEval. This is not equivalent to independent human verification.
- Fit: **partial** for multi-step tool use and planning. The external API catalogue is much broader than LocalPilot and needs schema mapping. Do not bundle raw data without reviewing the source terms and third-party API content.

**Berkeley Function Calling Leaderboard (BFCL)**

- Source: [Berkeley leaderboard](https://gorilla.cs.berkeley.edu/leaderboard.html), [Gorilla repository](https://github.com/ShishirPatil/gorilla), and [BFCL v4 dataset inventory](https://github.com/google-deepmind/gbench/blob/main/docs/evals/bfcl.md).
- License: Apache 2.0 in the upstream repository.
- Size: BFCL v4 is reported as 5,106 evaluation entries in benchmark documentation; a stable raw-file byte-size was not stated in the upstream README. LocalPilot's calibration script downloads only selected BFCL fixture subsets, not the full v4 inventory.
- Construction/checking: benchmark-maintained function-call tasks cover multiple calling patterns, including multi-turn and multi-step cases; evaluation uses expected tool-call structure/results.
- Fit: **strong for held-out evaluation**, not training. Keep it separate from fine-tuning data to avoid benchmark leakage.

### Planning — TaskBench and PlanningBench

**TaskBench**

- Source: [TaskBench README and data](https://github.com/microsoft/JARVIS/tree/main/taskbench).
- License: the TaskBench README states Apache 2.0, while the repository root metadata reports MIT. This source-level discrepancy is unresolved; treat the dataset license as **unverified for redistribution** until upstream clarifies it.
- Size: 28,271 samples; the repository snapshot was about 41,674 KB, not a separately reported dataset-only size.
- Construction/checking: tasks are represented as tool graphs; the project describes back-instruct generation, LLM/rule-based critics, and human checks of task syntax, graph structure, and arguments.
- Fit: **strong for planning evaluation** and useful for studying dependency-aware plans. Treat the benchmark split as evaluation data, not training data, unless the upstream split/license is clarified.

**PlanningBench**

- Source: [repository and README](https://github.com/Tencent-Hunyuan/PlanningBench) and its [dataset license](https://github.com/Tencent-Hunyuan/PlanningBench/blob/main/LICENSE.txt).
- License: CC BY 4.0.
- Size: 467 synthetic planning instances; repository snapshot was about 6,030 KB, not the dataset-only file size.
- Construction/checking: synthetic planning tasks with human quality-control described by the project; designed as an evaluation benchmark.
- Fit: **strong for held-out plan-quality evaluation**, but it does not directly use LocalPilot's tool schemas. Do not train on its evaluation cases.

## Use recommendation

1. Keep these five synthetic files as small schema/format smoke-test fixtures only.
2. For real training, collect reviewed LocalPilot-specific examples and map external datasets only after a licensing and schema review.
3. For evaluation, hold out BFCL, TaskBench, and PlanningBench; do not train on their evaluation splits.
4. For route/ask/risk, prioritize independently authored examples and human-reviewed labels. There is no direct public dataset found here with LocalPilot's exact route labels, user-clarification labels, or PowerShell `allow/ask/deny` policy labels.
5. Keep raw external datasets outside this repository until their licenses, attribution files, data provenance, and redistribution terms are settled.
