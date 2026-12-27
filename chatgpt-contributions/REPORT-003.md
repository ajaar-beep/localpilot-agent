# REPORT-003

## CI and merge decision

- The earlier Part-A/Part-B commit `24b4f78b4f518a09f853ba2ba51bd07f98a8c43b` completed GitHub Actions successfully on **Windows, Linux and OpenBSD**: [run 52156119973](https://github.com/ajaar-beep/localpilot-agent/actions/runs/52156119973).
- The tab-preserving redaction fix and regression test are on `gatekeeper` at `560cba65555ed9aba76e22941f8f78a7a7dd1f02`.
- For that final commit, run [52157231935](https://github.com/ajaar-beep/localpilot-agent/actions/runs/52157231935) was **in progress on Windows, Linux and OpenBSD** when checked. No final result was available.
- **Not merged.** The rule requires all three systems green for the final commit; the earlier commit's green run does not validate the later redaction change.
- Unverified: final-commit CI; local inference speed and planner/tool-routing accuracy on CPU-only hardware; FunctionGemma fine-tuning and end-to-end multi-step tool execution. No claim is made that those model evaluations were run.

## Part C, question 2 — Gatekeeper design gaps

The current fixed-rule module is a useful first boundary, not the complete gatekeeper in the briefing:

1. The planner, calibrated task splitting, per-part approval, and shared constraints across parts are not implemented.
2. The main-model-to-tool-model request protocol and the separate tool model are not implemented.
3. File chunking/ranking, the standard result envelope, and final-answer checking are still absent.
4. `check_call` is intentionally a limited schema subset: top-level properties/required/type checks and array-item type checks. It is not full JSON Schema validation; nested object constraints, enums, numeric/string bounds, patterns, and combinators are not enforced.
5. `looks_binary` samples only the first 8192 bytes, so binary content beginning later in a stream can evade that heuristic.
6. `redact` masks common secret shapes, not every possible credential. It must not be treated as a complete secret scanner.

Sources: [project briefing and target flow](https://github.com/ajaar-beep/localpilot-agent/blob/main/chatgpt-contributions/BRIEFING.md), [gatekeeper implementation](https://github.com/ajaar-beep/localpilot-agent/blob/gatekeeper/src/gatekeeper.rs), [redaction implementation and its limitation comment](https://github.com/ajaar-beep/localpilot-agent/blob/gatekeeper/src/extras.rs).

## Part C, question 3 — Tiny CPU models

**Planner: LFM2.5-1.2B-Thinking**
- 1.2B parameters; the vendor describes it as reasoning-focused for math, logic and multi-step problem-solving.
- The vendor documents llama.cpp CLI/server use. A published GGUF Q4_K_M file is approximately **731 MB**.
- Licence: **LFM Open License**, based on Apache 2.0 but with a commercial-use threshold: free commercial use is limited to entities below USD 10 million annual revenue. It is not unmodified Apache 2.0.
- Sources: [official model specification and llama.cpp instructions](https://docs.liquid.ai/lfm/models/lfm25-1.2b-thinking), [Q4_K_M GGUF size](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Thinking-GGUF), [official licence guide](https://docs.liquid.ai/lfm/help/model-license).

**Tool caller: FunctionGemma-270M-it**
- 270M parameters; specialized for function calling. A community GGUF Q4_K_M build is approximately **253 MB**.
- Licence: Google's **Gemma licence/terms**, not Apache 2.0.
- Google says it is intended to be fine-tuned for a specific function-calling task. Its documented training scope covers single-turn and parallel calls; multi-turn and multi-step chaining are not trained workflows out of the box. Fine-tune it on LocalPilot's tool catalogue and keep conversation state/step control in Rust.
- Sources: [Google model card](https://huggingface.co/google/functiongemma-270m-it), [Google function-calling workflow limitations](https://ai.google.dev/gemma/docs/functiongemma/formatting-and-best-practices), [Gemma terms](https://ai.google.dev/gemma/terms), [community Q4_K_M GGUF file and size](https://huggingface.co/bartowski/google_functiongemma-270m-it-GGUF).

These are candidates, not measured winners. Benchmark latency, routing accuracy, invalid-call rate and RAM on the target CPU before enabling either model by default.

## Part C, question 4 — Tool requests without schemas

Give the main model one fixed text protocol, not the tool catalogue. For example:

```text
<tool_request>
Goal: inspect the workspace configuration and report the active server endpoint.
Constraints: read-only; do not modify files.
Missing information: none.
</tool_request>
```

The gatekeeper extracts the request and passes it, plus only the relevant schemas, to the tiny tool caller. That model proposes a tool name and JSON arguments. Rust then validates against the actual registered schema, checks policy/scope, obtains approval where required, and executes. If the intent is ambiguous or required information is missing, return a clarification request; do not guess or execute. The main model never receives the underlying tool schemas.

## Part C, question 5 — Existing middleware to reuse

**Hermes Agent** is the closest general-purpose reference for the middle-man layer: its progressive-disclosure design uses `tool_search`, `tool_describe` and `tool_call`, and its documented dispatch path applies per-call scope checks, schema validation, hooks and approval. Reuse that separation of discovery, description, validation and dispatch; implement the small required subset in Rust rather than importing its Python runtime. Source: [Hermes Agent Tool Search](https://hermes-agent.nousresearch.com/docs/user-guide/features/tool-search).

For a Qwen3-based router, also reuse **Qwen-Agent's** canonical Qwen3 function-calling templates/parsers and MCP integration patterns. Qwen's own documentation identifies Qwen-Agent as its canonical function-calling implementation. Source: [Qwen function-calling documentation](https://qwen.readthedocs.io/en/latest/framework/function_call.html) and [Qwen-Agent repository](https://github.com/QwenLM/Qwen-Agent).
