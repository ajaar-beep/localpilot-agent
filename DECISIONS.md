# Architecture and decision record

**Status:** living decision record. **Scope:** LocalPilot Agent, Static Gatekeeper (SG), Dynamic Gatekeeper (DG), resumable analysis, retrieval and optional ML sidecars.

Evidence labels: **Accepted** = explicit project decision; **Implemented** = visible in inspected branch; **Proposed** = candidate not selected; **Unverified** = not demonstrated by code, CI or target-machine tests.

## Core interaction model — accepted direction

The configured main task model is the brain, not the control plane. Gatekeeper calibrates the reliable task size for each model and splits oversized user prompts into bounded chunks. Whole-prompt rules and instructions accompany every chunk; chunk boundaries and progress remain explicit so context is not silently lost. The user approves chunks individually or approves the complete sequence. Tool proposals, execution, sanitization and results also pass through Gatekeeper. No model can override deterministic SG policy.

This is the intended design. Chunk approval UX, rule propagation, orchestration and complete end-to-end behavior are not yet implemented; do not describe them as shipped.

## 1. Product and operating constraints

1. **Offline-first local agent — Accepted.** Rust TUI for OpenAI-compatible local model servers such as llama-server. No cloud fallback or telemetry. Online profiles are explicit opt-in, never automatic fallback.
2. **Primary target — Accepted.** Windows 10 x64, with cross-platform builds retained. PowerShell is Windows-only; Unix shell execution is not equivalent.
3. **User observability — Accepted.** Show exact command, live stdout/stderr, exit status, duration and model-returned result. Never claim success without an actual result.
4. **User authority — Accepted.** Side effects follow configured user approval policy. Approval is not a sandbox; approved commands inherit OS-account privileges.
5. **Persistence — Accepted/Implemented.** SQLite stores sessions and tool records. Treat it as sensitive: prompts, source snippets, commands and output may be present.
6. **Resource profile — Accepted.** Benchmark on a documented reference host; record CPU features, memory, accelerator availability, runtime configuration and memory pressure. Do not assume instruction-set support or infer performance from model size.
7. **Corpus — Proposed.** A representative corpus of at least 200 MB has been proposed for evaluation, but corpus size and acceptance are not approved. Once approved, record composition and stratified retrieval results without hard-coding personal language preferences or assuming language coverage.

## 2. Gatekeeper authority model

8. **User → SG → DG ordering — Accepted.** SG is the first LocalPilot control component after the user. The user is the ultimate authority; SG is the system's deterministic policy/enforcement authority beneath the user.
9. **SG is authoritative — Accepted.** SG owns deterministic validation/enforcement: tool schema and argument validation, path and operation checks, output sanitation/bounds, permission policy and approval gating. Model output and DG output are untrusted.
10. **DG is the dynamic orchestration layer — Accepted.** DG contains the tiny model and is planned to handle tool orchestration: interpret/route tool intents, select tools, prepare calls, coordinate retrieval and manage the tool loop. DG does not independently authorize actions. Every proposed operation must pass through SG before execution; DG cannot bypass or reverse an SG denial.
11. **Task model terminology — Clarified.** The earlier phrase "primary LLM" was ambiguous and is retired. "Task model" means the user's configured main local model for substantive task reasoning and answer synthesis; it is distinct from DG's tiny model. DG coordinates the task/tool workflow. The task model is not an authority and cannot bypass SG.
11. **Approval binds to operation — Accepted requirement; implementation incomplete.** Approval should cover exact operation, canonical arguments, working directory/context and bounded validity period/nonce. Material changes require fresh approval. Persistent allow permissions are explicit user configuration, not model discretion.
12. **No security by model confidence — Accepted.** DG scores, classifier labels, embedding similarity, reranker scores or LLM judgement cannot authorize execution or weaken deterministic denial.
13. **No sandbox claim — Accepted.** Approval is consent, not process isolation, least privilege, filesystem isolation or rollback of arbitrary shell side effects.

## 3. Gatekeeper responsibilities in LocalPilot

### Static Gatekeeper (SG)

SG is the trusted control plane around an untrusted model and untrusted workspace content.

- Validate tool-call JSON, argument shape, required fields, known properties and supported types before approval/execution.
- Enforce hard size/depth bounds on tool arguments and output.
- Sanitize terminal output (ANSI/OSC, control and hidden-format characters); omit binary-looking output and frame bounded tool output as untrusted data.
- Redact common secrets from requests sent to non-local/online profiles. This is not a complete secret scanner.
- Resolve workspace paths and extra allowed directories; reject traversal and prevent symlink escape. Harden against symlink/TOCTOU races before claiming filesystem containment.
- Apply configured allow/ask/deny policy and display the exact action before approval.
- Keep deterministic pacing, per-call budgets, cancellation/recovery state and evidence provenance outside model authority.
- Preserve auditable records of tool calls, approvals, results and failures.

### Dynamic Gatekeeper (DG)

DG is the dynamic orchestration layer and contains the tiny model. Its planned responsibilities include:

- Interpret and route incoming task/tool intents; select the appropriate tool or workflow.
- Prepare structured tool-call proposals and coordinate the tool loop.
- Coordinate retrieval, ranking, chunk selection and evidence gathering.
- Use the tiny model for bounded routing/classification/planning tasks where deterministic rules are insufficient.
- Optionally use embedding, reranking, injection-triage and entity-extraction components as DG sub-capabilities.
- Coordinate the user's configured task model for substantive reasoning and answer synthesis.
- Track tool-call state and return sanitized, provenance-bearing results into the task workflow.

**Enforcement boundary:** DG may prepare and dispatch an operation only after SG has validated and authorized it. SG is the first control component after the user and remains authoritative. DG cannot grant permission, relax policy, alter an SG decision or convert model confidence into authorization. Tool results pass through SG sanitation/bounds before being trusted as application data.

DG failure, timeout, missing tiny model, malformed output or feature disablement must fail safely: no unapproved side effect may execute. Deterministic SG enforcement remains active. Retrieval may fall back to the Tier 0 baseline.

The user's configured task model is distinct from DG's tiny model. The old term "primary LLM" is retired because it obscured that distinction.

### Task model

The task model is the user's configured main local LLM for substantive task reasoning and answer synthesis. It is not part of SG and is not the tiny DG model. DG coordinates its interaction with tools and evidence. Its tool proposals remain untrusted until SG validation/authorization.

### Tool execution sequence

1. User submits a task; SG receives it first and applies deterministic input/policy checks.
2. DG receives the permitted task context; its tiny model and deterministic orchestration select workflows/tools.
3. DG prepares a structured operation proposal.
4. SG validates arguments, canonical paths, policy and approval; denial is final.
5. After authorization, DG's tool dispatcher invokes the approved operation.
6. Tool output returns through SG for sanitation, bounds and provenance handling.
7. DG coordinates further tool/model steps; the task model synthesizes the answer.
8. SG applies final output/data-boundary checks before the response reaches the user.

## 4. Tier 0 before ML

14. **Deterministic retrieval baseline — Accepted.** Build and benchmark file/binary checks, ripgrep, SQLite FTS5, structural chunking, redaction, path validation, resumable ledger and versioned evidence envelopes before learned retrieval.
15. **Baseline before challenger — Accepted.** Record recall@5/@10, end-to-end latency, peak resident RAM, per-language results, cross-file dependency retrieval accuracy and performance with task model loaded.
16. **One ML challenger at a time — Accepted.** Each optional sidecar is behind a Cargo feature and single-slot resource lease. Benchmark one at a time. Retain only if it clearly beats Tier 0 without swap pressure; otherwise remove/disable it.
17. **Target-host proof — Accepted.** Instruction-set compatibility, inference provider, memory use, latency and coexistence with the task model must be measured on the documented target host. Runtime and accelerator assumptions remain unverified until tested.

## 5. Evidence and chunking

18. **Evidence is versioned and loss-aware — Accepted requirement; incomplete.** Minimum fields: schema_version, status, source, path, excerpt, truncated, omitted_bytes, omitted_lines and error. Multi-chunk synthesis also needs chunk_id, byte range and/or neighbour references.
19. **Preserve relationships — Accepted requirement; incomplete.** Chunking must retain parent-file provenance, imports, symbols/call relationships, shared invariants and relevant neighbour slices. Flat byte splits alone are insufficient for code understanding.
20. **Expose loss — Accepted.** Every truncation/omission must be explicit. Provide direct unchunked/wider-budget escape hatch where feasible; never present partial excerpts as complete.
21. **Hard token budgets — Accepted requirement; incomplete.** Use actual model tokenizer where available, otherwise a validated conservative estimate with margin. Enforce input/output ceilings at API boundary and validate returned output. Character-count estimates are not a hard guarantee.

## 6. ML candidates discussed (not selected)

These are previously discussed candidates, not approved dependencies or benchmark winners. Exact checkpoints, runtime variants, licenses and current compatibility must be verified before adoption.

| Candidate | Proposed role | Status / caveat |
|---|---|---|
| all-MiniLM-L6-v2 (22.7M, 384-d) | Lightweight embedding / semantic retrieval | English-oriented; not multilingual default without measured evidence. |
| bge-small-en-v1.5 | Lightweight embedding / semantic retrieval | English model; same caveat. |
| EmbeddingGemma-300M | Multilingual embedding retrieval (reported 100+ languages) | Main multilingual candidate discussed; target CPU, runtime and memory unverified. |
| ms-marco-MiniLM-L6-v2 (22.7M) | Cross-encoder reranking | English/MS MARCO-oriented; multilingual usefulness unverified. |
| Llama Prompt Guard 2 22M | Injection/prompt-attack advisory classification | 22M option noted as weaker multilingual; advisory only. |
| Llama Prompt Guard 2 86M | Injection/prompt-attack advisory classification | Larger option; latency, memory and multilingual accuracy unverified. |
| GLiNER-small-v2.1 (166M) | Entity extraction | English-oriented; not a security gate. |
| GLiNER-multi-v2.1 (209M) | Multilingual entity extraction | Candidate only; language coverage and target-host cost unverified. |
| DeBERTa-v3-xsmall | Small classifier/reranker family mentioned | Exact checkpoint and intended task were not established in retrieved record; unverified candidate. |

### Planner and tool-calling candidates (proposed)

| Candidate | Size | Publisher context figure | Proposed role | Licence | Source |
|---|---:|---|---|---|
| FunctionGemma | 270M | Not stated in cited overview | Tool-call proposal / routing; intended for task-specific fine-tuning, not assumed reliable zero-shot | Gemma Terms of Use (not an OSI licence) | https://ai.google.dev/gemma/docs/functiongemma |
| LFM2.5-230M | 230M | 32,768 tokens (publisher model card) | Low-cost planner/routing candidate | LFM-1.0 | https://huggingface.co/LiquidAI/LFM2.5-230M |
| LFM2.5-1.2B-Instruct | 1.17B | 32,768 tokens (publisher model card) | Planner candidate; publisher positions it for agentic tasks and extraction, not programming | LFM-1.0 | https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct |
| EmbeddingGemma 2 (text/code configuration) | 270M; 740M multimodal configuration | Not stated in cited overview | Embedding-based candidate ranking/retrieval, not generative planning | Apache-2.0 | https://gemma.ai/models/embeddinggemma/ |

These are candidates, not selected components. Parameter counts and licence labels are publisher/model-card claims. FunctionGemma requires task-specific tuning for dependable function calling. LFM2.5 is not a substitute for the task model's programming or knowledge work. EmbeddingGemma 2 ranking quality, supported runtime and target-host cost are unbenchmarked.

**No candidate above is integrated or accepted as a dependency.** Do not invent model URLs, quantizations, benchmark scores or target-machine speed. Record exact repository/model-card URLs and hashes only after fresh verification.

## 7. ML placement and lifecycle

- **Embedding model:** optional DG retrieval adapter; embed query/chunks, retrieve semantic candidates, merge with lexical/FTS results. Never determines access.
- **Reranker:** optional DG second-stage ordering of retrieved candidates. Cannot remove provenance or hide retrieval gaps.
- **Injection classifier:** optional DG warning/triage signal on untrusted content. Cannot declare content safe or trusted.
- **NER/entity model:** optional DG extraction of entities/symbols for cross-document links. Extracted entities remain hypotheses with source spans.
- **Task model:** substantive task reasoning and answer synthesis; DG coordinates its workflow. Tool proposals pass SG.
- **Resource lease:** one optional sidecar active at a time; release it before task-model work if memory pressure requires. Sidecars must not trigger swap on benchmark host.

## 8. Release and verification policy

- GitHub Actions build is not a target-machine smoke test.
- Windows 10 execution, PowerShell process management, permissions, cancellation and /shutdown require real Windows validation.
- Do not call a branch complete/stable while required CI targets fail.
- Current workflow publishes releases only from main; feature-branch builds do not publish.
- Do not merge to main, mark stable or publish without explicit user approval.

## 9. Decision history and confidence

This record separates explicit user decisions from assistant-proposed candidates. Historical discussions not recoverable from repository or retrieved conversation context are not reconstructed by guesswork. Amend when decisions change; retain superseded decisions with dates and rationale.
