# Architecture and decision record

**Status:** living decision record. **Scope:** LocalPilot Agent, Static Gatekeeper (SG), Dynamic Gatekeeper (DG), resumable analysis, retrieval and optional ML sidecars.

Evidence labels: **Accepted** = explicit project decision; **Implemented** = visible in inspected branch; **Proposed** = candidate not selected; **Unverified** = not demonstrated by code, CI or target-machine tests.

## 1. Product and operating constraints

1. **Offline-first local agent — Accepted.** Rust TUI for OpenAI-compatible local model servers such as llama-server. No cloud fallback or telemetry. Online profiles are explicit opt-in, never automatic fallback.
2. **Primary target — Accepted.** Windows 10 x64, with cross-platform builds retained. PowerShell is Windows-only; Unix shell execution is not equivalent.
3. **User observability — Accepted.** Show exact command, live stdout/stderr, exit status, duration and model-returned result. Never claim success without an actual result.
4. **User authority — Accepted.** Side effects follow configured user approval policy. Approval is not a sandbox; approved commands inherit OS-account privileges.
5. **Persistence — Accepted/Implemented.** SQLite stores sessions and tool records. Treat it as sensitive: prompts, source snippets, commands and output may be present.
6. **Resource profile — Accepted.** Primary benchmark host: Lenovo IdeaPad Z570, Core i7-2670QM (Sandy Bridge, 4C/8T, AVX1 only; no AVX2/FMA), 12 GB RAM, integrated GPU and dual-channel DDR3. Do not assume AVX2 support or infer performance from model size.
7. **Corpus — Accepted.** Evaluate the real corpus of at least 200 MB. Wider document workload includes Russian, English, Arabic, Kurdish and Farsi. Explicit retrieval benchmark language set: Russian, Farsi, Arabic, German and English. Report per-language results; do not conflate the sets.

## 2. Gatekeeper authority model

8. **SG is the security authority — Accepted.** SG owns deterministic validation/enforcement: tool schema and argument validation, path and operation checks, output sanitation/bounds, permission policy and approval gating. Model output is untrusted input.
9. **DG is advisory only — Accepted.** DG may advise retrieval, ranking, triage or escalation. It must never grant permission, validate a path/command, bypass approval or reverse an SG denial.
10. **Main model owns synthesis — Accepted.** The primary model interprets context, reasons over evidence, plans and synthesizes the user-facing answer. It is not the security authority.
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

DG is an optional, replaceable advisory layer. Permitted jobs:

- Rank candidate files/chunks and suggest relevant evidence.
- Expand retrieval with semantic neighbours, related symbols, entities or cross-file references.
- Triage likely prompt-injection content for warnings or review priority.
- Suggest when a scan needs broader context, a second pass or human review.
- Attach advisory confidence/relevance metadata with model/version provenance.

Forbidden jobs:

- Authorize, deny or silently execute operations.
- Relax SG path, schema, command, permission or approval decisions.
- Convert classifier output into trusted instructions.
- Treat similarity/confidence as proof of correctness or provenance.

DG failure, timeout, missing model, malformed output or feature disablement must fall back to deterministic Tier 0 retrieval and SG enforcement.

## 4. Tier 0 before ML

14. **Deterministic retrieval baseline — Accepted.** Build and benchmark file/binary checks, ripgrep, SQLite FTS5, structural chunking, redaction, path validation, resumable ledger and versioned evidence envelopes before learned retrieval.
15. **Baseline before challenger — Accepted.** Record recall@5/@10, end-to-end latency, peak resident RAM, per-language results, cross-file dependency retrieval accuracy and performance with primary model loaded.
16. **One ML challenger at a time — Accepted.** Each optional sidecar is behind a Cargo feature and single-slot resource lease. Benchmark one at a time. Retain only if it clearly beats Tier 0 without swap pressure; otherwise remove/disable it.
17. **Target-host proof — Accepted.** AVX1 compatibility, inference provider, RAM, latency and coexistence with primary model must be measured on Z570. ONNX Runtime/ORT AVX2 assumptions are unverified; pure-Rust or llama.cpp-compatible implementations require feasibility checks.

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

**No candidate above is integrated or accepted as a dependency.** Do not invent model URLs, quantizations, benchmark scores or target-machine speed. Record exact repository/model-card URLs and hashes only after fresh verification.

## 7. ML placement and lifecycle

- **Embedding model:** optional DG retrieval adapter; embed query/chunks, retrieve semantic candidates, merge with lexical/FTS results. Never determines access.
- **Reranker:** optional DG second-stage ordering of retrieved candidates. Cannot remove provenance or hide retrieval gaps.
- **Injection classifier:** optional DG warning/triage signal on untrusted content. Cannot declare content safe or trusted.
- **NER/entity model:** optional DG extraction of entities/symbols for cross-document links. Extracted entities remain hypotheses with source spans.
- **Primary LLM:** task planning, tool-call proposals, code/research reasoning and synthesis. Every tool proposal passes SG.
- **Resource lease:** one optional sidecar active at a time; release it before primary-model work if memory pressure requires. Sidecars must not trigger swap on benchmark host.

## 8. Release and verification policy

- GitHub Actions build is not a target-machine smoke test.
- Windows 10 execution, PowerShell process management, permissions, cancellation and /shutdown require real Windows validation.
- Do not call a branch complete/stable while required CI targets fail.
- Current workflow publishes releases only from main; feature-branch builds do not publish.
- Do not merge to main, mark stable or publish without explicit user approval.

## 9. Decision history and confidence

This record separates explicit user decisions from assistant-proposed candidates. Historical discussions not recoverable from repository or retrieved conversation context are not reconstructed by guesswork. Amend when decisions change; retain superseded decisions with dates and rationale.
