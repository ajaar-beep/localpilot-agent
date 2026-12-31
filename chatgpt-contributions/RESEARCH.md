# Research and design notes

## Scope and evidence standard

This is a source review, not a runtime comparison. Platform support below is based on upstream build workflows, official documentation, and package metadata. No Candle, tract, ONNX Runtime, or OpenBSD llama.cpp build was run for this task. A platform absent from upstream CI is marked **unverified**, not impossible.

## 1. In-process inference versus separate llama-server processes

### What LocalPilot already has

- The primary OpenAI-compatible endpoint and optional managed server are configured through `endpoint`, `model`, `server_command`, and `server_args` in [localpilot.toml](../localpilot.toml); [server.rs](../src/server.rs) starts the configured process only when the endpoint is not already healthy.
- The merged picker implementation in [picker.rs](../src/picker.rs) can start one auxiliary embedding server on demand. Its default endpoint is `http://127.0.0.1:8081/v1`; it looks for a GGUF model under `models/picker/` and starts `llama-server` with `--embeddings`. It can use the configured `server_command`, an executable in the engine directory, or one on `PATH`.
- This is **one primary server plus one optional picker process**, not a general multi-model registry, scheduler, or in-process runtime.
- The picker is an embedding-based skill recommender. It does not generate tool calls. The main model still generates tool calls; Static Gatekeeper validation and user approval remain authoritative.
- The picker code has unit-level logic for selection/reporting, but no real MiniLM GGUF + llama-server inference has been run. Do not treat model quality or end-to-end latency as verified.

### Platform evidence

| Runtime | Windows | Linux | OpenBSD | Upstream license |
|---|---|---|---|---|
| [llama.cpp / llama-server](https://github.com/ggml-org/llama.cpp) | CI/build workflow | CI/build workflow | **Unverified**; no OpenBSD job in the checked upstream workflow | MIT |
| [Candle](https://github.com/huggingface/candle) | Rust CI job | Rust CI job | **Unverified**; no OpenBSD job in the checked workflow | Apache-2.0 |
| [tract](https://github.com/sonos/tract) | Windows CI workflow | Cross-platform/Linux CI workflow | **Unverified**; no OpenBSD job in the checked workflows | MIT OR Apache-2.0 in the core crate manifest |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Official builds/docs | Official builds/docs | **Not listed** in the official supported-platform documentation; source build unverified | MIT |

Evidence: [llama.cpp CPU build workflow](https://github.com/ggml-org/llama.cpp/blob/master/.github/workflows/build-cpu.yml), [Candle Rust CI](https://github.com/huggingface/candle/blob/main/.github/workflows/rust-ci.yml), [tract Windows CI](https://github.com/sonos/tract/blob/main/.github/workflows/windows.yml), [tract cross-platform CI](https://github.com/sonos/tract/blob/main/.github/workflows/cross-platform.yml), and [ONNX Runtime build documentation](https://onnxruntime.ai/docs/build/).

LocalPilot itself has Windows, Linux, and OpenBSD CI. That does **not** establish that these four inference runtimes build or run on OpenBSD.

### Cost and fit

**Several llama-server instances**

- Process model: one process per loaded model, normally on a distinct localhost port. Each process loads its own weights and runtime state; model memory and CPU use are additive. Context/KV memory is also per server.
- Code cost: lowest incremental cost because LocalPilot already manages the primary server and the picker process. A general pool would still need model registry/config, port allocation, health checks, start/stop/restart, timeout handling, process-tree cleanup, concurrency limits, and clear failure reporting.
- Dependencies: no new Rust inference crate; the external llama.cpp binary and its own platform support remain required.
- Fit: **keep as the default for GGUF models**. Start auxiliary models lazily and run one at a time. Do not load every small model concurrently.

**Candle**

- Process model: Rust library linked into LocalPilot; no separate server process.
- Code cost: medium-to-high. Model loading, tokenizer, task head, generation loop, cache handling, and output conversion are model-family-specific. Candle does not make arbitrary model architectures interchangeable.
- Dependencies: Rust crates and their transitive dependencies; build times and binary size increase. Model weights still consume memory.
- Fit: **defer** until a specific model is unsupported by llama.cpp and tract. Useful if an in-process Rust implementation is a real requirement.

**tract**

- Process model: pure-Rust inference library, most attractive for conventional ONNX encoder models such as classifiers and embedding models.
- Code cost: medium. The model must be exported to ONNX and use supported operators; tokenization and task-specific output interpretation remain application work. Autoregressive generation and KV-cache behavior are not a generic drop-in.
- Dependencies: Rust crates; avoids shipping the ONNX Runtime native shared library.
- Fit: **first in-process candidate for a small ONNX encoder**, after checking the exact exported graph and operator coverage. Do not assume every BERT/ONNX model works without adaptation.

**ONNX Runtime**

- Process model: in-process native runtime through its Rust/C API.
- Code cost: medium. It provides broad ONNX operator coverage, but still requires tokenizer integration, output interpretation, and generation logic for generative models.
- Dependencies: platform-specific DLL/SO and versioned native runtime packaging; this adds release and troubleshooting work.
- Fit: **fallback when tract cannot execute the required graph or an ONNX provider is specifically needed**. Avoid adding it pre-emptively.

### Recommendation

Keep llama.cpp as the default backend. Keep the existing single on-demand embedding server. Add no general runtime abstraction until a concrete second model/task requires it. For a BERT-like ONNX classifier or embedder, test tract first; use ONNX Runtime only if tract lacks required operators. Use Candle when a supported architecture or in-process Rust requirement justifies the additional implementation. Treat OpenBSD support for all these runtimes as unverified until a real build and inference test pass there.

## 2. Model candidates and weight redistribution

| Model | Role and size | Runtime/RAM cost | Model licence | Bundling assessment |
|---|---|---|---|---|
| [FunctionGemma 270M](https://huggingface.co/google/functiongemma-270m-it) | 270M-parameter function-calling model; designed for a defined function/API surface and task-specific tuning, not as a general chat replacement | Smallest generative candidate here by parameter count; exact peak RAM is not stated. Fine-tuning on LocalPilot's schemas adds data and training work. | [Gemma Terms of Use](https://ai.google.dev/gemma/terms), not Apache-2.0 | **Conditional.** Redistribution requires the Section 3.1 terms: include the Terms for recipients, make the Section 3.2 use restrictions enforceable in the governing agreement, notify recipients, mark modified files, and include the required Notice file. |
| [LFM2.5-1.2B-Instruct](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct) | About 1.2B parameters; model card reports function/tool-use support | The model card claims less than 1 GB memory use; author-reported and not independently measured here. Quantization and context change peak RAM. One extra server process if run beside the main model. | [LFM Open License v1.0](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct/raw/main/LICENSE) | **Conditional.** Redistribution is allowed with a copy of the license, change notices, and retained attribution. Commercial-use rights do not apply to a legal entity exceeding the $10M annual-revenue threshold without a separate licence. |
| [EmbeddingGemma 2](https://huggingface.co/google/embeddinggemma-2) | 740M total parameters; the text tower is 270M. Embeddings/retrieval, not tool-call generation. | Exact peak RAM is not stated. Requires tokenizer/model integration and a compatible exported graph/runtime; larger than MiniLM. | Apache-2.0 | **Yes, with Apache notices and licence text.** Verify the exact exported format/runtime before choosing it. |
| [all-MiniLM-L6-v2 GGUF](https://huggingface.co/second-state/All-MiniLM-L6-v2-Embedding-GGUF) | About 22.7M parameters; the model page lists a Q4_K_M GGUF around 21 MB and Q8_0 around 25 MB. | Smallest retrieval candidate; file size is not peak RAM. Existing picker code path uses GGUF/llama-server; real inference memory and latency remain unmeasured. | Apache-2.0 on the cited GGUF repository | **Yes, with licence/attribution.** Best fit for the current optional skill picker by size and format. Real inference quality and latency remain unverified. |

The licence of a third-party conversion must be checked at that conversion repository as well as at the original model. Quantization does not remove the original model's licence. Do not bundle weights in the normal release until the exact file, checksum, upstream revision, licence, and notices are pinned.

**Practical selection:** keep MiniLM for lightweight embedding-based skill suggestions. If a generative Dynamic Gatekeeper is later justified, compare FunctionGemma and LFM2.5 on the exact LocalPilot tool schema. FunctionGemma is more directly targeted at function calling but carries the stricter Gemma distribution obligations. LFM2.5 has a more permissive redistribution grant but its $10M commercial threshold matters. EmbeddingGemma 2 is a retrieval candidate, not a tool caller, and is probably unnecessary while MiniLM is sufficient.

## 3. Parallel agents and Git worktrees

### Orca

- Source: [stablyai/orca](https://github.com/stablyai/orca), [worktree documentation](https://github.com/stablyai/orca/blob/main/docs/site/content/docs/model/worktrees.mdx), [orchestration CLI documentation](https://github.com/stablyai/orca/blob/main/docs/site/content/docs/cli/orchestration.mdx).
- Licence: MIT.
- Pattern: one coordinator owns the run, task graph, dispatches, messages, and decision gates. Each worker receives an isolated Git worktree/branch and an explicit task. Workers report completion; the coordinator reviews results and owns integration.
- LocalPilot already has GitHub branches/PRs and a clear rule that workers must not push to `main` without authorization. It does not have an internal multi-agent coordinator or worktree manager.
- Cost: worktrees consume disk and may duplicate build artifacts/dependency caches. Parallel local model workers also duplicate model memory and compete for CPU. Remote workers cost little local RAM but add network/account dependencies.
- Current-doc caveat: Orca's orchestration panel is marked unavailable/experimental, and its docs state that the `run` and `run-stop` commands have no effect. Treat the documented `run-create` / task / worker-start workflow as the current interface; do not copy stale commands.
- Recommendation: **keep the worktree/coordinator pattern, not the whole Orca dependency**. For LocalPilot development, one coordinator should own the integration branch; one worktree per independent worker task; workers commit only to their own branches; the coordinator reviews diffs, runs tests, and merges. Limit simultaneous local workers to what memory and CPU measurements support.

### Ponytail implementation skill

- Source: [Ponytail skill](https://github.com/DietrichGebert/ponytail/blob/main/skills/ponytail/SKILL.md) and [repository licence](https://github.com/DietrichGebert/ponytail/blob/main/LICENSE).
- Licence: MIT; retain the copyright and licence notice if copying or adapting it.
- Method: before writing code, check whether the change is needed, reuse existing helpers, prefer standard library/platform facilities, then already-installed dependencies, and only then add the smallest implementation. Do not remove validation, security checks, error handling, or requested behavior; test non-trivial logic.
- LocalPilot already has `/skills`, `/skill`, and `/use`; no new runtime dependency is needed.
- Cost: negligible RAM; a small prompt-token cost when loaded.
- Recommendation: **adapt and ship as an optional skill** after reviewing its text and attribution. It is a development discipline, not a substitute for code review or tests.

## 4. Recent agent research relevant to small models

### Planning — Agent Planning Benchmark (APB, 2026)

- Source: [paper](https://arxiv.org/abs/2606.04874).
- What it tests: 4,209 multimodal cases across 22 domains and five settings, including holistic plans, feedback-conditioned step-wise plans, extraneous/broken tools, and unsolvable tasks.
- LocalPilot already has: `/task` to pin a task and `/split` for sequential parts of long enumerated requests. It does not yet have a versioned dependency graph with expected results and stop conditions.
- Cost: no runtime dependency if used only as an external evaluation set; mapping its environments/tools to LocalPilot would require an adapter and evaluation harness. Multimodal cases add setup cost.
- Licence: the paper is public; a clear dataset redistribution licence was not verified. Do not vendor its data.
- Decision: **keep as an evaluation design reference**, not training data. Its key lesson is to score plan quality separately from execution success and include broken-tool and impossible-task cases.

### Verification — VerifierBench (2026)

- Source: [project page](https://verifierbench.github.io/).
- What it tests: verifier generation on 222 tasks and 4,993 hidden positive/negative cases. Its page reports that generated verifiers often reject valid solutions; false rejection is a major failure mode.
- LocalPilot already has: deterministic schema checks, path validation, output cleaning/redaction, user approval, and ordinary test suites. It has no independent verifier-generation benchmark or hidden positive/negative environment tests.
- Cost: high evaluation-harness cost because tasks need executable environments and hidden test cases; no new runtime model is required just to run a verifier.
- Licence: the page is marked under review and says paper/code/data are forthcoming; a dataset/code licence is **unverified**.
- Decision: **keep the verification principles, not the dataset/code yet**. Test both valid alternatives and genuine violations. A verifier that rejects everything is not safe.

### Context management — Context Rot (2026)

- Source: [paper](https://arxiv.org/abs/2606.29718).
- What it studies: long-horizon agent traces. The authors report premature give-up/uncertain answers as accumulated context grows, and compare compaction, trimming, isolation, and rejection sampling. Their results indicate the best method depends on the backbone model.
- LocalPilot already has: bounded context construction, tool-output trimming, removal of older turns from the request view, and `/compact`. The stored conversation remains available; context construction does not make the trimmed request view the authoritative record.
- Cost: deterministic trimming is low-cost; context isolation requires additional agent calls/processes; parallel sampling increases inference calls and memory.
- Licence: paper is public; code/data redistribution licence was not verified.
- Decision: **keep deterministic budgeted trimming and evidence preservation**. Do not add parallel sampling or a second summarizer until benchmarks show a benefit. Preserve exact source slices and provenance so a later step can retrieve them.

### Context compression — AttnCompress (2026)

- Source: [paper](https://arxiv.org/abs/2609.08318).
- What it proposes: structure-aware segmentation, proxy-model attention scoring, and a rolling context buffer that can re-evaluate older blocks. The paper reports 21.6% fewer tokens and 33.6% lower cost on its software-agent evaluations; these are author-reported results, not LocalPilot measurements.
- LocalPilot already has: deterministic trimming and bounded tool-output envelopes, but not attention-based ranking or recall.
- Cost: high code complexity; requires a proxy model that exposes useful attention/perplexity signals, additional inference, and a dynamic block store. The paper's gains cannot be assumed on small CPU models.
- Licence: no code/data redistribution licence was verified from the paper page.
- Decision: **skip implementation for now**. The additional model and attention instrumentation are disproportionate to the current need.

## 5. Proposed main-model plan → user approval → tiny-model tool-call flow

The plan is a short, human-readable numbered list. It describes work and expected evidence, not tool names, schemas, or arguments. The main model does not receive tool schemas and does not author tool-call JSON.

### 1. Plan and approval

The main model proposes a small sequence such as:

1. Find the configuration file that defines the picker endpoint.
2. Read the relevant setting and its surrounding lines.
3. Report the value and cite the file and line range; do not edit anything.

The UI displays the list and asks the user to approve, reject, or request changes. Approval authorizes only the plan's stated scope. It is not blanket permission to run tools or bypass per-operation approval. The plan is versioned and stored with status and evidence so it can be resumed; its human-readable step descriptions are the authoritative scope.

### 2. Plain-language request for one step

For each approved step, the main model receives the shared constraints and relevant validated evidence, then states in plain words what it needs done. It must not name a tool or provide a schema-shaped argument object. For example:

> Search the current workspace for the exact text 'picker_endpoint'. Return matching file paths and line numbers. Do not modify anything.

The request is limited to the current approved step. The Static Gatekeeper (SG) supplies the tiny model (Dynamic Gatekeeper, DG) with the available tool definitions that SG has already enabled for that step. These schemas come from the application, not from the main model.

### 3. Tiny model proposes one call

The DG translates the plain-language request into one candidate tool name and argument object. It may return a structured 'no_call' or 'uncertain' result instead of guessing. The DG cannot execute tools, alter the approved plan, grant permissions, or expand paths and command scope.

### 4. Deterministic validation and exact approval

SG parses the candidate strictly and validates:

- exact tool name against the application's current registry;
- required keys, types, bounds, and rejection of unexpected fields;
- the tool group and the current approved step's scope;
- path containment, command policy, and other existing static checks;
- output and token budgets, secret redaction, and result-envelope requirements.

Only after validation does SG show the exact operation and arguments to the user when policy requires approval. The user approves or rejects that operation. Plan approval never replaces this check. SG is the authority; DG output is untrusted input.

### 5. Wrong, malformed, or uncertain DG output

Fail closed. A malformed JSON object, unknown tool, invalid arguments, scope mismatch, or ambiguous request is not executed and is not silently repaired into a different operation.

- **Malformed or schema-invalid output:** SG rejects it and may give the DG one bounded format-correction attempt using the same request and same allowed schemas. The retry budget is fixed; exhaustion stops the step.
- **Unknown tool or scope mismatch:** reject without execution. Do not widen the allowed tools or rewrite the plan to fit the candidate.
- **DG says uncertain / no call:** return control to the main model with the reason. The main model may restate the plain-language need from existing evidence or ask the user for a missing material detail.
- **Material ambiguity or missing target:** ask the user. Never infer a destructive target, path, command, or permission.
- **Repeated failure:** stop the step and report the failure. Do not loop indefinitely or fall back to direct model-authored tool calls.

A corrected request must still be validated from the beginning. A user-approved change to the plan is required before expanding the work.

### 6. Evidence and continuation

After a validated, approved operation runs, SG cleans and bounds the result and returns a versioned evidence envelope with the exact tool identity, validated arguments, status, source/path provenance where applicable, truncation metadata, and output. The main model uses that evidence to complete the step or formulate the next step's plain-language request. A new scope or dependency not covered by the approved plan returns to the user.

### Implementation order

1. Define a versioned plan record containing numbered descriptions, dependencies, status, and evidence references; keep tool schemas and arguments out of the plan.
2. Add a review screen for approve/reject/edit and persist the approved scope.
3. Have the main model emit one plain-language step request at a time, without tool schemas.
4. Have DG return exactly one candidate call or an explicit uncertain/no-call result.
5. Validate through SG, apply a bounded correction policy, and require exact-operation approval before execution.
6. Store resumable step state and versioned evidence envelopes.
7. Evaluate plan adherence, call exact match, invalid-call rejection, false-allow rate, clarification quality, latency, and peak memory. DG remains optional and must demonstrate a measurable gain over SG-only behavior.

