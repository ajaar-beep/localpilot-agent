# RESEARCH-2: agent architecture and implementation review

**Snapshot:** 2026-12-31. Source files and project licences were opened, not just README pages. Performance figures below are labelled by source: maintainer-reported, independent, or not stated. External projects were inspected, not executed.

## 1. LocalPilot baseline from `src/`

The current implementation already has more than the older contributor briefing describes:

| Capability | Current implementation | Assessment |
|---|---|---|
| Strict tool schema checks | `src/gatekeeper.rs::check_call`; unknown properties and invalid types rejected before approval | Present |
| User approval | `src/turn.rs` shows exact command/file operation before execution; `src/commands.rs` confirms destructive session actions | Present |
| Dynamic tool exposure | `src/tools.rs` initially exposes selected groups and provides `enable_tools` | Partial routing already exists |
| File reads | `src/tools.rs` reads bounded byte chunks, preserves UTF-8 boundaries, and returns the next offset | Present |
| Output cleaning | `src/gatekeeper.rs` removes terminal control sequences and detects binary output | Present |
| Secret redaction | `src/turn.rs::outgoing_message` redacts remote-profile messages and tool-call arguments | Present; local-model traffic is not redacted by this path |
| Context management | `src/context.rs` elides old tool output, drops old turns, and inserts a lossy summary; SQLite stores sessions | Present |
| Loop control | `src/turn.rs` stops repeated text and blocks identical tool+argument calls after repeated attempts | Present, but exact-repeat focused |
| Command lifecycle | `src/proc.rs` caps captured output and kills process trees on timeout/cancel | Present; excess output is discarded |
| Part approval | `src/plan.rs` splits sufficiently long Markdown lists and asks approval for all parts or each part | Present; this is not semantic task planning |
| Evidence envelope | `src/gatekeeper.rs::envelope` adds source/status/part markers | Present; not a versioned provenance envelope |
| Rollback | `src/commands.rs` exposes rollback | Present |

**Not found in the inspected source:** a read-before-write invariant; a structural symbol/repository map or SQLite FTS5 corpus index; safe caching of repeated read-only calls; output offload to a temporary file; a versioned evidence envelope with omitted-byte/line metadata; a semantic plan with dependencies and completion criteria; or a tiny-model Dynamic Gatekeeper (DG). The main-model request currently includes tool schemas and the main model emits the calls directly.

Relevant files opened: [main.rs](../src/main.rs), [tools.rs](../src/tools.rs), [turn.rs](../src/turn.rs), [gatekeeper.rs](../src/gatekeeper.rs), [context.rs](../src/context.rs), [plan.rs](../src/plan.rs), [proc.rs](../src/proc.rs), [commands.rs](../src/commands.rs).

## 2. Source-reviewed projects

### 2.1 little-coder

**Source:** [context-watchdog](https://github.com/itayinbarr/little-coder/blob/main/.pi/extensions/context-watchdog/index.ts), [read-guard-edit](https://github.com/itayinbarr/little-coder/blob/main/.pi/extensions/read-guard-edit/index.ts), [benchmark reproduction](https://github.com/itayinbarr/little-coder/blob/main/docs/benchmark-reproduction.md), [licence](https://github.com/itayinbarr/little-coder/blob/main/LICENSE).

- **Useful mechanisms:** token/context watchdog; adapts compaction to provider usage reporting; blocks an edit unless that file was successfully read in the current session. The read guard is enforced at the tool-result/event layer rather than trusting model instructions.
- **LocalPilot:** context budgeting and compaction already exist, but the current write path has no equivalent per-session read-before-edit check.
- **Measured effect:** project-author report: Qwen3.5-9B Q4_K_M via Ollama scored 45.56% mean over two Aider Polyglot runs (225 exercises); the author's matched vanilla-Aider baseline was 19.11%. The reproduction used an i9-14900HX, RTX 5070 8 GB and 31 GiB RAM. This is a small-model result, but only two runs on a different hardware setup; do not infer the same score or speed on another machine.
- **Cost:** Pi/Node runtime and extension state; read-before-edit costs an extra read when the model guesses.
- **Licence:** Apache-2.0.

### 2.2 SmallCode — Doorman11991

**Source:** [tool executor](https://github.com/Doorman11991/smallcode/blob/master/marrow/src/tools/executor.ms), [validator](https://github.com/Doorman11991/smallcode/blob/master/marrow/src/tools/validator.ms), [context budget](https://github.com/Doorman11991/smallcode/blob/master/marrow/src/context/budget.ms), [read tracker](https://github.com/Doorman11991/smallcode/blob/master/src/tools/read_tracker.js), [read-only deduplication](https://github.com/Doorman11991/smallcode/blob/master/src/tools/dedup.js), [two-stage router](https://github.com/Doorman11991/smallcode/blob/master/src/tools/two_stage_router.js), [Qwen message normalizer](https://github.com/Doorman11991/smallcode/blob/master/src/session/message_normalizer.js), [benchmark protocol](https://github.com/Doorman11991/smallcode/blob/master/bench/README.md), [licence](https://github.com/Doorman11991/smallcode/blob/master/LICENSE).

- **Useful mechanisms:** tool lifecycle with schema validation, bounded JSON/argument repair, timeouts, output caps and approval; a context budget with result eviction; read-before-write; sliding-window deduplication restricted to pure read-only tools; two-stage category selection followed by the relevant schemas. Its message normalizer folds later system messages into the first system message to satisfy strict Qwen3/3.5 `--jinja` templates.
- **LocalPilot:** strict schema validation, bounded outputs, context compaction and dynamic tool exposure already exist. The current `enable_tools` path is partial routing, not the model-selected category → reduced-schema second stage. Read-before-write and read-only result caching were not found. The current message construction already keeps the system prompt first, so the normalizer is not currently needed.
- **Measured effect:** **not stated** as a published pass-rate in the inspected README or benchmark README. The project includes smoke (5 tasks), polyglot-mini (19 tasks) and tool-use (10 tasks) suites. Its README recommends 8B–35B models and says models at or below 4B struggle; that is the author's guidance, not a comparative benchmark result.
- **Cost:** prebuilt Node binaries plus native addons, MarrowScript-generated code, BoneScript, budget-aware-mcp and SQLite. More moving parts than LocalPilot's Rust/std+serde_json gatekeeper.
- **Licence:** MIT.

### 2.3 coding-guardrails

**Source:** [middleware composition](https://github.com/stawils/coding-guardrails/blob/main/src/coding_guardrails/middleware.py), [path safety](https://github.com/stawils/coding-guardrails/blob/main/src/coding_guardrails/rules/path_safety.py), [secret masking](https://github.com/stawils/coding-guardrails/blob/main/src/coding_guardrails/rules/secrets.py), [loop detection](https://github.com/stawils/coding-guardrails/blob/main/src/coding_guardrails/rules/loop_detection.py), [model evaluation report](https://github.com/stawils/coding-guardrails/blob/main/docs/models.md), [dependency manifest](https://github.com/stawils/coding-guardrails/blob/main/pyproject.toml), [licence](https://github.com/stawils/coding-guardrails/blob/main/LICENSE).

- **Useful mechanisms:** a proxy that composes 15 rules, including path and command safety, secrets, read prerequisites, repeated calls, duplicate writes, network policy, session budgets, lint, sequencing, thoroughness, tool-result resolution and canary detection. Its loop rule checks both exact call fingerprints and low tool diversity/stagnation.
- **LocalPilot:** strict schemas, path/command checks, remote secret redaction and exact-repeat blocking already exist. The inspected LocalPilot loop guard is narrower; read-before-write, duplicate-write detection, configurable session operation budgets, lint/sequencing and canary rules were not found.
- **Measured effect:** project-maintainer Forge evaluation: 30 scenarios × 5 runs = 150 runs. Reported Qwen3.5-9B: 150/150 completion, 138/150 accuracy (92%); MiniCPM5-2B: 150/150 completion, 128/150 accuracy (85%); LFM3-1.7B: 144/150 completion (96%), 129/150 accuracy (86%). Qwen4-35B-A3B scored 150/150 on both. The authors define completion as reaching the terminal tool without exhausting retries and accuracy as passing their scenario validator. These are maintainer-run results on their own scenarios, not independent replication.
- **Cost:** Python 3.12+, a separate HTTP proxy, PyYAML, Click and Forge. The proxy and corrective retries add runtime and context cost. Its `pyproject.toml` pins `forge-guardrails>=0.8.1,<0.10`.
- **Licence:** MIT.

### 2.4 Forge — dependency used by coding-guardrails

**Source:** [response validator](https://github.com/antoinezambelli/forge/blob/main/src/forge/guardrails/response_validator.py), [tool-call prompt/parser](https://github.com/antoinezambelli/forge/blob/main/src/forge/prompts/templates.py), [package manifest](https://github.com/antoinezambelli/forge/blob/main/pyproject.toml).

- **Useful mechanisms:** validates native tool calls, attempts to recover supported tool-call syntax from assistant text, checks tool names/arguments, and returns bounded corrective nudges for retry. The prompt builder supplies tool schemas to the model.
- **LocalPilot:** strict argument validation already exists, but malformed JSON/text rescue and bounded format-only retry do not. Forge is a parser/reliability layer, not a permission authority.
- **Measured effect:** **not stated separately**. The coding-guardrails 150-run results combine Forge and its 15 rules; they do not isolate Forge's contribution.
- **Cost:** another Python dependency and potentially another model inference for a retry. Repairs must not silently change semantic arguments.
- **Licence:** MIT. Current Forge main reports version 0.11.5, while coding-guardrails pins below 0.10 because its comments describe API changes in 0.10/0.11. The current main source is therefore not necessarily the exact Forge version used in the reported integration; compatibility with that older pin is not inferred.

### 2.5 mini-swe-agent

**Source:** [default agent loop](https://github.com/SWE-agent/mini-swe-agent/blob/main/src/minisweagent/agents/default.py), [local process environment](https://github.com/SWE-agent/mini-swe-agent/blob/main/src/minisweagent/environments/local.py), [README](https://github.com/SWE-agent/mini-swe-agent/blob/main/README.md), [licence](https://github.com/SWE-agent/mini-swe-agent/blob/main/LICENSE.md), [official SWE-bench leaderboard](https://www.swebench.com/).

- **Useful mechanisms:** deliberately small agent loop; explicit step, cost, wall-time and consecutive-format-error limits; configurable context manager; local environment kills the process group on timeout. The environment can be replaced with a container executor.
- **LocalPilot:** process-tree timeout/cancellation, context compaction and loop checks already exist. A task-wide wall-clock/step budget is not equivalent to the current per-process timeout and was not found as a single task budget.
- **Measured effect:** the official SWE-bench leaderboard reports 74.4% for mini-SWE-agent with Claude 4.5 Opus (one attempt). This is a hosted frontier-model result, not evidence of performance with a 7–9B local model.
- **Cost:** Python, Pydantic, Jinja2, model adapter dependencies and a deliberately minimal bash environment; sandboxing remains the operator's responsibility.
- **Licence:** MIT.

### 2.6 Aider

**Source:** [coder loop](https://github.com/Aider-AI/aider/blob/main/aider/coders/base_coder.py), [tree-sitter repository map](https://github.com/Aider-AI/aider/blob/main/aider/repomap.py), [benchmark harness](https://github.com/Aider-AI/aider/blob/main/benchmark/README.md), [licence](https://github.com/Aider-AI/aider/blob/main/LICENSE.txt), [SWE-bench report](https://aider.chat/2024/06/02/main-swe-bench.html).

- **Useful mechanisms:** tree-sitter symbol extraction and cached repository maps; structured edit formats; git integration, lint/test hooks and context-aware file selection. The repository map gives the model a compact structural overview instead of relying only on literal search.
- **LocalPilot:** literal workspace search, chunked reads and SQLite session storage exist. A tree-sitter symbol index/repo map and cached cross-file graph were not found.
- **Measured effect:** Aider's authors reported 18.9% on the 2024 SWE-bench run using GPT-4o and Opus attempts; suggestions were automatically accepted by the benchmark harness. Aider's Polyglot harness is an end-to-end Exercism/unit-test benchmark and is intended to run in Docker because generated code executes without review. These results are model- and harness-specific.
- **Cost:** substantial Python dependency surface (including tree-sitter/grep_ast, SQLite cache, LiteLLM and Rich); repository-map tokens also consume context.
- **Licence:** Apache-2.0.

### 2.7 Goose

**Source:** [repetition monitor](https://github.com/aaif-goose/goose/blob/main/crates/goose/src/tool_monitor.rs), [large-response handler](https://github.com/aaif-goose/goose/blob/main/crates/goose/src/agents/large_response_handler.rs), [agent module index](https://github.com/aaif-goose/goose/blob/main/crates/goose/src/agents/mod.rs), [licence](https://github.com/aaif-goose/goose/blob/main/LICENSE), [independent local-model comparison](https://sovgrid.org/blog/goose-aider-pi-opencode-local-qwen-192-runs).

- **Useful mechanisms:** MCP tool-inspection pipeline with a repetition inspector; tool output above a configurable 200,000-character default is written to a temporary file and replaced by a reference the agent can inspect.
- **LocalPilot:** exact repeated tool+argument calls are already blocked, so the repetition feature is partly duplicated. LocalPilot currently caps captured process output and discards the remainder; it does not offload the full result to a bounded, addressable file.
- **Measured effect:** independent SovGrid test on Qwen3.6-35B: Goose 38/48 tasks and Aider 39/48, with 1.6 versus 3.0 minutes per correct result. The author notes synthetic fixtures, one model, three repetitions, shared-server interference and harness-specific settings. It is not a 7–9B result and does not isolate the response handler or repetition monitor.
- **Cost:** large Rust application with MCP/provider integration and desktop components; temporary-file lifecycle and access controls must be designed carefully.
- **Licence:** Apache-2.0.

### 2.8 smolagents

**Source:** [agent implementations](https://github.com/huggingface/smolagents/blob/main/src/smolagents/agents.py), [local Python executor](https://github.com/huggingface/smolagents/blob/main/src/smolagents/local_python_executor.py), [licence](https://github.com/huggingface/smolagents/blob/main/LICENSE).

- **Useful mechanisms:** both a JSON ToolCallingAgent and a CodeAgent that expresses actions as Python; supports local AST-based execution and external Docker/E2B/Modal/Blaxel executors.
- **LocalPilot:** fixed, schema-validated tools are already implemented. Arbitrary model-authored code execution is deliberately absent.
- **Measured effect:** **not stated** as a comparable, controlled result for the inspected agent implementation.
- **Cost/risk:** Python and Hugging Face dependencies; code execution expands the attack surface. The local executor restricts syntax/imports, but its timeout wrapper cannot forcibly kill a worker thread. Use a real process/container boundary for untrusted code.
- **Licence:** Apache-2.0.

### 2.9 bobbin

**Source:** [agent loop](https://github.com/daniele110199/bobbin/blob/main/agent/loop.py), [workspace sandbox](https://github.com/daniele110199/bobbin/blob/main/agent/sandbox.py), [read/edit session and diff approval](https://github.com/daniele110199/bobbin/blob/main/agent/edits.py), [evaluation runner](https://github.com/daniele110199/bobbin/blob/main/evals/run.py), [README and comparison](https://github.com/daniele110199/bobbin), [licence](https://github.com/daniele110199/bobbin/blob/main/LICENSE).

- **Useful mechanisms:** workspace-root path enforcement; edit session records paths actually read; edits to unread files are refused; the user sees a diff approval; dynamic step budget and explicit checks against claiming success when the workspace does not support it. The eval runner gives each case a fresh fixture copy.
- **LocalPilot:** workspace path containment, per-operation approval, rollback and loop blocking already exist. A read-before-write invariant and explicit diff-based approval were not found.
- **Measured effect:** author-run 19-case × 2-model × 3-repetition fixture test: 107/114 versus Aider-told 56/114 and Aider-find 52/114. The report identifies Qwen3-Coder 30B and Nemotron 32.9B in the comparison, so this is not a 7–9B result. The authors disclose benchmark and real-repo limitations; the result is not independent.
- **Cost:** Python standard library plus Ollama; low dependency overhead. Read-before-edit adds a read step. The eval harness auto-approves actions, unlike the interactive REPL.
- **Licence:** MIT.

### 2.10 smolcode

**Source:** [agent engine](https://github.com/seanpoyner/smolcode/blob/main/src/engine.rs), [workspace tools and timeouts](https://github.com/seanpoyner/smolcode/blob/main/src/tools.rs), [permission set](https://github.com/seanpoyner/smolcode/blob/main/src/permission.rs), [subagent execution](https://github.com/seanpoyner/smolcode/blob/main/src/delegate.rs), [optional ONNX router](https://github.com/seanpoyner/smolcode/blob/main/src/route_clf.rs), [manifest](https://github.com/seanpoyner/smolcode/blob/main/Cargo.toml), [licence](https://github.com/seanpoyner/smolcode/blob/main/LICENSE).

- **Useful mechanisms:** Rust terminal agent aimed at local models around 4B–15B; workspace-confined tools, per-capability read/edit/shell allow/ask/deny, command timeouts, optional learned ONNX routing with regex fallback.
- **LocalPilot:** workspace confinement, approvals, command timeouts and fixed tool groups already exist. A learned in-process router and subagent delegation do not.
- **Important safety caveat:** its subagent implementation says subagents run with auto-approval and without hooks; its permission layer also returns Allow for unknown names so dispatch can return a correction. Do not copy either behavior into SG. Subagents must not bypass SG or user approval.
- **Measured effect:** **not stated** as a public benchmark score in the inspected README.
- **Cost:** Rust/Tokio plus LiteForge and MCP; optional ONNX Runtime/tokenizer/model files. The learned router falls back when model files are absent.
- **Licence:** MIT.

## 3. Research papers and evaluation lessons

- **[Learning to Ask / NoisyToolBench](https://arxiv.org/abs/2409.00557):** proposes Ask-when-Needed and ToolEvaluator for unclear instructions. The public repository contains 200 modified test instructions and outputs; this is evaluation data, not a clean training split. The paper acknowledges false positives/negatives in automatic evaluation.
- **[Agent Planning Benchmark (APB)](https://aclanthology.org/2026.findings-emnlp.1041.pdf):** 4,209 multimodal cases across 22 domains and five settings, including feedback-conditioned plans, broken/extraneous tools and unsolvable tasks. Useful for plan correctness and refusal tests; the paper warns about benchmark overfitting and LLM-judge bias.
- **[VerifierBench](https://arxiv.org/abs/2610.28679):** 222 tasks and 4,993 hidden cases test executable verifiers against valid alternatives, ordinary errors and attacks. Useful for testing SG validators; do not train on hidden test cases.
- **[Diagnosing and Mitigating Context Rot](https://arxiv.org/abs/2606.29718):** studies long-horizon search, where models can give up or return uncertain incorrect answers before exhausting context. It evaluates open models and search tasks; software-engineering generalization is not established.
- **[Beyond Token Savings](https://arxiv.org/abs/2609.32961):** nearly 35,000 agent runs show that token reduction is not equivalent to lower latency or better success. Some Terminal-Bench compression policies use roughly one-third the tokens yet take 20–80% longer. Measure success, latency, calls and memory together.
- **[ACON](https://proceedings.mlr.press/v306/kang26b.html):** optimizes natural-language compression guidance through failure analysis and distils the compressor into smaller models. Research direction; no LocalPilot-specific reproduction.
- **[AttnCompress](https://dl.acm.org/doi/10.1145/3832149):** proposes structure-aware segmentation, relevance scoring and a rolling window; reports 53.17% pass rate with 21.6% fewer tokens and 33.6% lower cost on its evaluated benchmarks. These are paper-reported results, not a LocalPilot result.
- **[Context Folding](https://proceedings.mlr.press/v306/sun26x.html):** lets an agent branch into a subtrajectory and fold the result into a concise state; authors report up to 10× smaller active context while matching baselines. More complex than deterministic Tier 0.
- **[ARCBench](https://arxiv.org/abs/2611.03223):** tests rule compliance after compaction. Its 17 English cases and limited adversarial setup do not generalize to every domain, but the finding matters: violations can occur even when a rule remains in compacted history. Keep permissions and approval state in SG, not in a lossy model summary.

## 4. Five ideas worth building first

Ordered by safety, deterministic value and fit with the existing architecture. No application code was changed for this research task.

1. **Read-before-write invariant.** Track successful reads by canonical workspace path and session. Refuse a write to an existing unread file; permit new-file creation; preserve the existing exact-operation approval. Do not use a second silent write attempt as an override. Add tests for symlinks, case normalization, path aliases, renamed files and session reset.  
   **Files:** new `src/read_guard.rs`; `src/tools.rs`; `src/turn.rs`; `src/gatekeeper.rs`; `src/main.rs`; `src/tests10.rs`.

2. **Deterministic structural retrieval before embeddings.** Add symbol-aware file maps and SQLite FTS5 over bounded, redacted text; retain ripgrep/literal search and exact offset reads as fallbacks. Cache by file metadata/hash and invalidate on writes. Benchmark recall, latency and peak RAM before adding an ONNX/embedding sidecar.  
   **Files:** new `src/repo_map.rs`; `src/tools.rs`; `src/context.rs`; `src/store.rs`; `src/main.rs`; `src/tests10.rs`.

3. **Lossless large-output offload and evidence envelopes.** When a process exceeds the capture budget, store the complete cleaned output in a workspace-scoped temporary artifact; return a bounded preview plus opaque evidence ID, byte/line ranges, `truncated`, `omitted_bytes` and `omitted_lines`. Retrieve exact slices on demand. Do not silently discard the tail.  
   **Files:** `src/proc.rs`; `src/tools.rs`; `src/gatekeeper.rs`; `src/turn.rs`; `src/store.rs`; `src/tests10.rs`.

4. **Improve the existing loop guard, not replace it.** Keep exact duplicate-call blocking; add a bounded stagnation window for repeated low-diversity tool cycles and a cache for pure read-only calls only. Never deduplicate writes, shell commands or network calls. Return the cached result with provenance and invalidate it after writes.  
   **Files:** new `src/loop_guard.rs`; `src/turn.rs`; `src/tools.rs`; `src/store.rs`; `src/main.rs`; `src/tests10.rs`.

5. **Implement the approved-plan → plain-language step → tiny DG flow.** The main model writes a short numbered plan; the user approves scope. For each step, the main model states the need in plain language without schemas. DG proposes one call; SG validates it and shows the exact operation for user approval. Wrong/uncertain DG output fails closed and returns to the main model or user. Keep the plan and evidence resumable. DG must remain optional and demonstrate a measured gain over SG-only.  
   **Files:** `src/plan.rs`; `src/turn.rs`; `src/gatekeeper.rs`; `src/ui.rs`; `src/store.rs`; `src/main.rs`; `src/tests10.rs`; new `src/dg.rs`.

**Defer:** broad automatic code execution, autonomous write-capable subagents, unbounded parser repair, and an ONNX router until deterministic guards and benchmark baselines are in place. Any DG/parser correction must be bounded, schema-checked and unable to grant permissions.
