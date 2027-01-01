# Model Evaluation Harness — Implementation Record

**Repository:** `ajaar-beep/localpilot-agent`  
**Branch:** `capability-benchmark-suite`  
**Last verified branch commit before this document:** `6074bfd1bf6adc5c62aa116031d14deb582c4032`  
**Status:** Runtime-neutral evaluation framework implemented; CI passed on Python 3.11 and 3.13. Real-model inference and non-llama runtime integrations remain unverified.

This record explains the decisions, implementation actions, reasons, verification, limitations, and reproduction steps. It distinguishes code that exists from functionality that has only been proposed or documented.

---

## 1. Objective and boundaries

The goal was to extend the existing capability-evaluation work so models can be evaluated through different execution runtimes without coupling the evaluator to one runtime.

The user currently runs llama.cpp but expects the runtime to change. Therefore llama.cpp is the first practical integration, not the architecture around which the evaluator is permanently designed.

### Explicit boundaries

- Keep this work on `capability-benchmark-suite`.
- Do not merge or push implementation changes to `main` without explicit authorization.
- Do not infer a model's capabilities from its name, architecture, file extension, or runtime.
- Do not present synthetic fixtures as benchmark results.
- Do not claim official benchmark compatibility merely because a similarly named metric is calculated.
- Keep optional runtime dependencies out of the standard-library evaluator.
- Do not bundle third-party datasets without checking licensing and provenance.

---

## 2. Design decisions and reasoning

### 2.1 Separate model, format, runtime, and task

**Decision:** Treat these as separate metadata dimensions.

**Reason:** BERT/X-BERT describe model families or approaches; GGUF, ONNX, and TFLite/LiteRT describe formats; llama.cpp, ONNX Runtime, Transformers, and LiteRT are execution environments; classification, retrieval, QA, and ASR are tasks. These categories are related but not interchangeable.

A model being loadable by a runtime does not prove that it supports every task exposed by that runtime. The profile therefore declares capabilities explicitly. A task not declared in the profile is reported as `N/A`, not assigned a guessed score.

### 2.2 Keep the evaluator runtime-neutral

**Decision:** The evaluator consumes task-labelled JSONL records and normalized adapter outputs. Runtime-specific loading and inference live in separate adapter programs.

**Reason:** Changing runtime should require changing the adapter invocation and, where necessary, its dependencies—not rewriting metric code or report generation.

### 2.3 Use a persistent adapter process

**Decision:** The evaluator starts one adapter process for an evaluation run and streams all records to it.

**Reason:** Starting a model runtime separately for every record would repeatedly load model weights and make evaluation prohibitively slow. A persistent process can load the model once and process multiple records.

**Protocol:**
- Input: one JSON object per nonblank stdin line.
- Output: exactly one JSON object per input record, on stdout.
- Diagnostics: stderr only.
- Adapter process exit: nonzero on a fatal inference or protocol error.
- Output fields are merged into the original dataset records before scoring.

### 2.4 Make runtime dependencies optional

**Decision:** The llama.cpp adapter uses Python's standard library. Transformers, ONNX Runtime, LiteRT, and LiteRT-LM dependencies are imported only by their respective adapters.

**Reason:** A user who only runs llama.cpp should not need to install PyTorch, ONNX Runtime, TensorFlow/LiteRT, or other unrelated packages. This also permits testing and deploying only the runtime currently in use.

### 2.5 Do not replace established benchmark protocols with approximations

**Decision:** The harness provides general metric primitives and points to established benchmark suites, but does not claim to implement their complete protocols.

**Reason:** Dataset version, split, prompt template, normalization, truncation, candidate pool, aggregation, and official scorer can materially change results. A metric with the same name is not necessarily a comparable benchmark score.

---

## 3. Implementation actions

### Action 1 — Preserve a runtime-neutral evaluator

**File:** `chatgpt-contributions/model-evaluation/evaluate.py`

**Implemented:**
- Task registry and capability-to-task mapping.
- JSONL input parsing.
- Profile capability declarations.
- Generic metrics:
  - Classification: accuracy and macro-F1.
  - Retrieval: Recall@1, Recall@5, and MRR.
  - Semantic similarity: Spearman rank correlation.
  - QA and translation: exact match and token F1.
  - ASR: WER and CER.
  - Summarization: ROUGE-L.
- N/A reporting for undeclared capabilities and tasks without supplied records.
- JSON report output with profile and run metadata.
- Small/medium/large record limits and optional record limit.
- Adapter subprocess invocation and output validation.
- Built-in metric self-test.

**Reason:** Metrics and reporting should be reusable across runtimes. Capability declarations prevent the evaluator from silently assuming that a model can perform a task.

**Important limitation:** These are generic metric implementations. Their tokenization and normalization are not guaranteed to match official benchmark scorers.

### Action 2 — Define the common adapter protocol

**File:** `chatgpt-contributions/model-evaluation/adapters/adapter_common.py`

**Implemented:**
- Read JSONL records from stdin.
- Reject non-object input records.
- Call a runtime-specific inference handler.
- Require each handler result to be a JSON object.
- Emit one JSON object per record.
- Send errors to stderr.

**Reason:** Every adapter should have the same process boundary and output shape. This isolates runtime-specific details and makes the evaluator's integration predictable.

### Action 3 — Implement the llama.cpp adapter

**File:** `chatgpt-contributions/model-evaluation/adapters/llama_cpp.py`

**Implemented:**
- Calls an OpenAI-compatible llama.cpp `/v1/chat/completions` endpoint.
- Accepts prompt/text or chat messages.
- Supports configurable base URL, model identifier, API key, request timeout, maximum output tokens, and temperature.
- Normalizes returned assistant text to `{"prediction": "..."}`.
- Uses only the Python standard library.

**Reason:** This is the user's current runtime and therefore the first useful end-to-end integration. Using the OpenAI-compatible HTTP interface avoids binding the evaluator to llama.cpp internals or a specific GGUF model.

**Limitation:** This adapter evaluates generative text responses. It does not automatically produce embeddings, retrieval rankings, classification labels, or other structured task outputs.

### Action 4 — Implement the Transformers adapter

**File:** `chatgpt-contributions/model-evaluation/adapters/transformers.py`

**Implemented scope:**
- Text classification and zero-shot classification.
- Question answering.
- Summarization and translation pipeline tasks.
- Automatic speech recognition.
- Text generation and text-to-text generation.
- Feature extraction.

**Reason:** Transformers supports many model families and task pipelines. It is a useful adapter for models that are not served through llama.cpp.

**Limitations:** The selected model must actually support the requested pipeline task. Output normalization covers common pipeline schemas, not every custom pipeline. Optional dependencies and a compatible model/backend are required. The adapter has not been verified against a matrix of real models.

### Action 5 — Implement the ONNX Runtime adapter

**File:** `chatgpt-contributions/model-evaluation/adapters/onnx_runtime.py`

**Implemented scope:**
- Loads an ONNX graph and a local Transformers-compatible tokenizer.
- Supports conventional text encoder inputs such as `input_ids`, with optional attention and token-type masks.
- Normalizes classification output to a predicted label and scores.
- Can return a feature vector for embedding-style models.

**Reason:** ONNX is a deployment format that can be executed by multiple runtimes. Keeping it separate from Transformers allows evaluation of exported models without requiring the original training framework.

**Limitations:** This is not a universal ONNX adapter. Arbitrary graphs can use different input names, tensor layouts, dtypes, tokenizers, and output semantics. The current implementation expects a conventional graph and needs model-specific mapping for other cases. Optional dependencies: ONNX Runtime, Transformers tokenizer support, and NumPy. Real ONNX artifacts have not been tested here.

### Action 6 — Implement the LiteRT Interpreter adapter

**File:** `chatgpt-contributions/model-evaluation/adapters/litert.py`

**Implemented scope:**
- Loads a LiteRT/TFLite model through the Interpreter API.
- Uses a local Transformers-compatible tokenizer.
- Maps conventional token inputs to interpreter inputs.
- Returns classification labels/scores or an embedding-style feature vector.

**Reason:** LiteRT model execution is distinct from llama.cpp and ONNX Runtime. It needs its own adapter and dependency boundary.

**Limitations:** This implementation uses the Interpreter compatibility API, not the newer CompiledModel API. It assumes conventional input naming and output semantics. Custom graphs require explicit mapping. Real LiteRT artifacts have not been tested here.

### Action 7 — Implement the LiteRT-LM adapter

**File:** `chatgpt-contributions/model-evaluation/adapters/litert_lm.py`

**Implemented scope:**
- Loads a local `.litertlm` artifact through the LiteRT-LM Python API.
- Accepts prompt/text or converts supplied messages into a prompt.
- Returns generated text in the common prediction field.

**Reason:** LiteRT-LM is a generative runtime and is not interchangeable with the LiteRT tensor Interpreter. It therefore has a separate adapter.

**Limitation:** The adapter's assumptions about the installed LiteRT-LM Python API and conversation lifecycle have not been validated against an actual installed package and model artifact. Treat this integration as unverified until that test is completed.

### Action 8 — Add example profiles and fixtures

**Files:**
- `examples/profile-llama-cpp.json`
- `examples/llama-smoke.jsonl`
- Existing classification and retrieval example profiles/records.

**Implemented:**
- A llama.cpp profile with explicit placeholder metadata and a declared QA capability.
- Three simple QA prompts with short reference answers.
- Synthetic classification and retrieval fixtures for exercising the generic evaluator.

**Reason:** Small fixtures allow repeatable protocol and metric checks without downloading a benchmark corpus or model.

**Limitation:** The llama.cpp fixture is a smoke test. It checks server connectivity, inference response handling, and report generation. Three elementary questions do not constitute a meaningful model-quality benchmark.

Replace placeholder model/runtime metadata with verified values before retaining or comparing a report.

### Action 9 — Add tests

**Files:**
- `tests/test_evaluate.py`
- `tests/test_adapter_common.py`

**Implemented coverage:**
- Exact match and token F1.
- Macro-F1.
- Retrieval metrics.
- Spearman correlation.
- Word and character error rates.
- ROUGE-L.
- Multiple JSONL records handled by one adapter process.

**Reason:** Metric correctness and adapter protocol behavior should be tested without requiring heavyweight model runtimes or network downloads.

**Limitation:** Unit tests do not prove that every runtime adapter works with every model. Runtime-specific integration tests still require compatible local artifacts and installed runtimes.

### Action 10 — Add CI

**File:** `.github/workflows/model-evaluation.yml`

**Implemented:**
- Runs on relevant pushes and pull requests.
- Python matrix: 3.11 and 3.13.
- Compiles evaluator and adapter modules.
- Runs unit tests and metric self-tests.
- Runs classification and retrieval fixtures.

**Reason:** A lightweight CI job catches syntax errors and regressions in the standard-library harness without installing all optional model runtimes.

**Correction made:** The initial matrix used Python 3.9 and failed at environment setup because that version was unavailable on the then-current Ubuntu 26.04 runner image. The matrix was changed to Python 3.11 and 3.13. This was a runner availability issue; the test steps had not started in the failed run.

---

## 4. Test and verification record

### CI result

The corrected workflow run completed successfully:

- Python 3.11: compile, unit tests, metric self-test, classification fixture, retrieval fixture — passed.
- Python 3.13: same steps — passed.

This verifies the checked-in harness and fixtures on those Python versions. It does **not** verify live llama.cpp inference, nor the Transformers, ONNX Runtime, LiteRT, or LiteRT-LM adapters against real model artifacts.

### What remains unverified

1. The user's running llama.cpp server and actual model have not been called by this CI.
2. No real ONNX model/tokenizer pair has been tested.
3. No real LiteRT/TFLite model/tokenizer pair has been tested.
4. No real LiteRT-LM package/artifact pair has been tested.
5. Transformers adapter task coverage has not been validated across model-specific pipeline output variants.
6. Generic metric scores are not official benchmark scores.

---

## 5. Run the evaluator against a live llama.cpp server

### Prerequisites

1. Check out this branch:
   `capability-benchmark-suite`.
2. Use Python 3.11 or 3.13.
3. Start `llama-server` with its OpenAI-compatible API enabled.
4. Confirm the server's base URL. The example assumes `http://127.0.0.1:8080/v1`.
5. Keep the server running while the evaluation command executes.

The adapter uses the `/chat/completions` endpoint. If the server is on another port, change the URL below. If API authentication is enabled, provide the key to the adapter.

### Step 1 — Check the harness without a model

From the repository root, run:

```powershell
python chatgpt-contributions/model-evaluation/evaluate.py --self-test
python -m unittest discover -s chatgpt-contributions/model-evaluation/tests -v
```

**Why:** This separates evaluator/test problems from server connectivity or model inference problems.

### Step 2 — Run the three-question llama.cpp smoke test

From the repository root, in Windows PowerShell:

```powershell
python chatgpt-contributions/model-evaluation/evaluate.py `
  --profile chatgpt-contributions/model-evaluation/examples/profile-llama-cpp.json `
  --dataset chatgpt-contributions/model-evaluation/examples/llama-smoke.jsonl `
  --output llama-smoke-results.json `
  --adapter python chatgpt-contributions/model-evaluation/adapters/llama_cpp.py --base-url http://127.0.0.1:8080/v1 --model local-model
```

Change `8080` to the actual server port. The `--model` value is the model identifier accepted by your server; it is not necessarily the GGUF filename. If the server requires a key, add `--api-key YOUR_KEY` after the adapter script arguments.

**Why:** This tests the full path: dataset read → adapter process → HTTP request → model response → normalized prediction → metric calculation → JSON report.

### Step 3 — Inspect the report

The command writes `llama-smoke-results.json` in the repository root.

Check:
- `input_records` should be 3.
- `tasks.question_answering.status` should be `evaluated`.
- The report should contain exact-match and token-F1 results.
- Other undeclared tasks should show `N/A`.

Do not interpret a high score on three elementary questions as evidence of general model quality.

### Step 4 — Record actual model metadata

Before keeping results, edit `examples/profile-llama-cpp.json` or make a separate profile containing verified values for:
- Exact model identifier and model artifact hash.
- Architecture/family, only if verified from reliable model metadata.
- GGUF quantization/format details.
- llama.cpp version/build.
- Relevant server configuration.
- Hardware and execution settings.
- Dataset identity, version, split, license, and preprocessing.

Do not leave placeholder strings in a report intended for comparison.

### Step 5 — Build a real evaluation

Replace the smoke fixture with a licensed dataset appropriate to the capability being evaluated. Preserve its official split, prompt format, preprocessing, and scorer. For reliable comparisons, use enough examples to represent the task and report the exact dataset/protocol version.

The current llama.cpp adapter returns generated text. For retrieval, embedding, or classification benchmarks, a task-specific adapter/output contract is needed; do not treat generated prose as an embedding or ranking.

---

## 6. Next work, in dependency order

1. **Validate llama.cpp end-to-end on the user's actual server/model.** Capture server version, model identity, configuration, response behavior, and report. Fix any incompatibilities discovered.
2. **Add adapter protocol integration tests.** Test malformed input, missing output records, invalid JSON, nonzero adapter exit, timeout, and stderr handling.
3. **Validate each optional runtime with one known small model.** Do not claim generic compatibility based only on imports or compilation.
4. **Add model-specific graph mappings where needed.** ONNX and LiteRT graph conventions are not universal.
5. **Select official datasets and scorers by task.** Record licensing, version, split, preprocessing, and reproducibility metadata.
6. **Add code evaluation only with a secure execution sandbox.** Never execute untrusted model-generated code directly on the host.
7. **Add specialized audio/vision/multimodal evaluation through their official task-specific pipelines and scorers.** Do not approximate these with text metrics.

---

## 7. Scope and branch status

At the time this document was prepared, GitHub comparison showed `capability-benchmark-suite` ahead of `main` and not behind it. The implementation was kept on that branch. No merge to `main` or release was performed as part of this work.

This document records the implementation state and known limitations; it is not a claim that every listed runtime has been validated in production.
