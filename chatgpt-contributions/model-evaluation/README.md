# Capability-based model evaluation

Runtime-neutral evaluation across model architectures, formats, and execution runtimes. This is a reproducible harness and adapter contract, **not** an official implementation of MTEB, BEIR, GLUE, IFEval, etc.

## Keep dimensions separate

- Architecture/family: BERT, X-BERT, encoder-decoder, decoder-only, vision encoder.
- Runtime: Transformers, ONNX Runtime, LiteRT, LiteRT-LM, llama.cpp, custom.
- Format: PyTorch, Safetensors, ONNX, TFLite/LiteRT, GGUF, `.litertlm`.
- Task/capability: classification, retrieval, semantic similarity, QA, translation, ASR, summarization.

The harness does not infer capability from names, extensions, or runtime. Undeclared capabilities are N/A. A runtime adapter's supported task is not proof that a particular model supports that task.

## Runtime adapters

All adapters use one persistent process per evaluation run. Input is JSONL on stdin; output must be exactly one JSON object per nonblank input record on stdout. Diagnostics belong on stderr. Model loading happens once per run, not once per record.

| Adapter | Runtime / supported scope | Optional dependencies |
|---|---|---|
| `adapters/llama_cpp.py` | llama.cpp server `/v1/chat/completions`; generative text tasks | Python standard library only |
| `adapters/transformers.py` | Transformers pipelines: classification, zero-shot classification, QA, summarization, translation, ASR, text generation, feature extraction | `pip install transformers` plus the selected backend (normally PyTorch) |
| `adapters/onnx_runtime.py` | Generic ONNX text classification or token/sequence embedding graphs with conventional tokenizer inputs | `pip install onnxruntime transformers numpy` |
| `adapters/litert.py` | Legacy LiteRT/TFLite Interpreter text classification or embedding graphs with conventional tokenizer inputs | `pip install ai-edge-litert transformers numpy` (or compatible `tflite-runtime`) |
| `adapters/litert_lm.py` | LiteRT-LM text generation using a local `.litertlm` artifact | `pip install litert-lm-api` |

ONNX and LiteRT generic adapters are intentionally narrow: arbitrary exported graphs can have custom input names, tensor layouts, tokenizers, quantization, and output semantics. Such models need a model-specific adapter or graph mapping. The LiteRT adapter currently uses the Interpreter compatibility API, not the newer CompiledModel API. LiteRT-LM is a distinct generative runtime and is not interchangeable with the LiteRT tensor interpreter.

Transformers task pipeline output schemas differ by task; the adapter normalizes common outputs to `prediction` or `embedding`. Verify model/task compatibility before evaluation.

## Run the current llama.cpp model

Start `llama-server` with its usual OpenAI-compatible server enabled. The default URL below is `http://127.0.0.1:8080/v1`; change it if your server uses another host or port. The server exposes `POST /v1/chat/completions`. [llama.cpp server documentation](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md)

From the repository root, run in Windows PowerShell:

```powershell
python chatgpt-contributions/model-evaluation/evaluate.py `
  --profile chatgpt-contributions/model-evaluation/examples/profile-llama-cpp.json `
  --dataset chatgpt-contributions/model-evaluation/examples/llama-smoke.jsonl `
  --output llama-smoke-results.json `
  --adapter python chatgpt-contributions/model-evaluation/adapters/llama_cpp.py --base-url http://127.0.0.1:8080/v1 --model local-model
```

The smoke fixture contains three simple QA prompts. It is only a connectivity and output-shape check, not a meaningful model benchmark. The reference answers are intentionally short; exact match and token F1 are reported. The profile contains placeholder metadata: replace it with verified model/runtime details before keeping or comparing results.

If the command reports a connection error, verify the server address and port first. If your server requires an API key, pass `--api-key YOUR_KEY` to the adapter. For a real evaluation, replace the synthetic fixture with a legally obtained, documented dataset and use its official split and normalization/scorer.

## Other runtime examples

Run each from the repository root; use a local model/tokenizer path for offline operation.

```sh
# Transformers
python chatgpt-contributions/model-evaluation/evaluate.py --profile PROFILE.json --dataset DATA.jsonl --adapter python chatgpt-contributions/model-evaluation/adapters/transformers.py --model MODEL_PATH --task question-answering

# ONNX Runtime (classification)
python chatgpt-contributions/model-evaluation/evaluate.py --profile PROFILE.json --dataset DATA.jsonl --adapter python chatgpt-contributions/model-evaluation/adapters/onnx_runtime.py --model MODEL.onnx --tokenizer TOKENIZER_PATH --task classification

# LiteRT / TFLite Interpreter
python chatgpt-contributions/model-evaluation/evaluate.py --profile PROFILE.json --dataset DATA.jsonl --adapter python chatgpt-contributions/model-evaluation/adapters/litert.py --model MODEL.tflite --tokenizer TOKENIZER_PATH --task classification

# LiteRT-LM
python chatgpt-contributions/model-evaluation/evaluate.py --profile PROFILE.json --dataset DATA.jsonl --adapter python chatgpt-contributions/model-evaluation/adapters/litert_lm.py --model MODEL.litertlm
```

The ONNX and LiteRT adapters expect a conventional text encoder graph with `input_ids`, optional `attention_mask` / `token_type_ids`, and either classification logits or sequence/token embeddings. Validate graph input/output names and tensor dtypes before using them. They are not universal wrappers for arbitrary ONNX/TFLite models.

## Input and output contract

Each JSONL record requires `id` and `task`. Runtime adapter input should additionally include:
- Generative text: `prompt` or `text`, or `messages` for llama.cpp.
- Question answering (Transformers): `question` and `context`.
- ASR (Transformers): `audio` or `path`.
- Zero-shot classification: `text` and `candidate_labels`.

Adapter output is merged into the original record. The evaluator expects:
- Classification, QA, translation, ASR, summarization: `prediction` and `reference`.
- Retrieval: ordered `ranking` and `relevant` ID arrays.
- Semantic similarity: numeric `score` and `reference_score`.

A generative adapter only returns text. It does not automatically create retrieval rankings, embedding similarity scores, or ground-truth labels.

## Metrics currently implemented

Accuracy, macro-F1, Recall@1/5, MRR, Spearman rank correlation, exact match, token F1, WER, CER, and ROUGE-L. These are generic metric primitives. Tokenization, normalization, aggregation, truncation, and edge-case conventions may differ from official benchmark scorers.

## Benchmark protocols and dataset provenance

Use established suites rather than inventing substitutes:
- Embeddings, retrieval, reranking, STS: [MTEB](https://docs.mteb.org/), [BEIR](https://github.com/beir-cellar/beir).
- Sentence understanding: [GLUE](https://gluebenchmark.com/), [SuperGLUE](https://super.gluebenchmark.com/), [XNLI](https://github.com/facebookresearch/XNLI).
- Extractive QA: [SQuAD](https://rajpurkar.github.io/SQuAD-explorer/).
- Instruction following: [IFEval](https://github.com/google-research/google-research/tree/master/instruction_following_eval).
- Long-context retrieval: [RULER](https://github.com/NVIDIA/RULER).
- Code generation: [HumanEval](https://github.com/openai/human-eval), [MBPP](https://github.com/google-research/google-research/tree/master/mbpp).
- Speech: [Common Voice](https://commonvoice.mozilla.org/), [Open ASR Leaderboard](https://huggingface.co/spaces/open-asr-leaderboard).
- Vision-language: [MMMU](https://mmmu-benchmark.github.io/), [MME](https://github.com/BradyFU/Awesome-Multimodal-Large-Language-Models).

No third-party benchmark datasets are bundled. Dataset terms, license, version, split, preprocessing, candidate pool, truncation, prompt template, and official scorer must be checked for each selected suite. Do not compare this harness's generic scores directly with published leaderboard results. This version does not claim official BLEU/chrF, code-execution, object-detection, image-classification, or multimodal benchmark scoring. For those, run the benchmark's official evaluator in an isolated environment and preserve its output/provenance.

For reproducibility, record model hash, runtime/version, adapter revision, hardware, precision/quantization, dataset provenance/license/split, preprocessing, and seed. The harness cannot independently verify those claims.

## Tests

Python 3.9+, standard library for the evaluator and llama.cpp adapter:

```sh
python chatgpt-contributions/model-evaluation/evaluate.py --self-test
python -m unittest discover -s chatgpt-contributions/model-evaluation/tests
```

The runtime-specific adapters require their optional dependencies and compatible model artifacts. The included examples are synthetic fixtures, not benchmark scores.
