# Capability-based model evaluation

This supplements `prompt-benchmark/` with task-oriented evaluation across architectures, formats, and runtimes. It is a metric harness and adapter contract, **not** an official implementation of MTEB, BEIR, GLUE, IFEval, etc.

## Keep dimensions separate

- Architecture/family: BERT, X-BERT, encoder-decoder, decoder-only, vision encoder.
- Runtime: Transformers, ONNX Runtime, LiteRT, LiteRT-LM, llama.cpp, custom.
- Format: PyTorch, Safetensors, ONNX, TFLite/LiteRT, GGUF.
- Task/capability: classification, retrieval, semantic similarity, QA, translation, ASR, summarization.

BERT/X-BERT are model families/architectural approaches; LiteRT and LiteRT-LM are runtime/deployment technologies; ONNX and GGUF are formats. The harness does not infer capability from names or file extensions. Undeclared capabilities are N/A, not failures.

## Run

Python 3.9+, standard library only:

```sh
python evaluate.py --self-test
python evaluate.py --profile examples/profile-bert.json --predictions examples/predictions-classification.jsonl
python evaluate.py --profile examples/profile-embeddings.json --predictions examples/predictions-retrieval.jsonl
python -m unittest discover -s tests
```

Optional runtime adapter: `--dataset input.jsonl --adapter ./my-adapter`. The adapter is invoked once per record, receives one JSON object on stdin, and must emit exactly one JSON object line on stdout. It loads and invokes the model; this harness stays runtime-neutral. Keep adapter logs on stderr.

Each record has `id` and `task`. Classification/QA/translation/ASR/summarization use `prediction` and `reference`; retrieval uses ordered `ranking` and `relevant` ID arrays; semantic similarity uses numeric `score` and `reference_score`.

## Metrics currently implemented

Accuracy, macro-F1, Recall@1/5, MRR, Spearman rank correlation, exact match, token F1, WER, CER, and ROUGE-L. These are generic metric primitives. Preprocessing, tokenization, normalization, aggregation, and edge-case conventions may differ from official benchmark scorers.

## Established benchmark protocols to use

- Embeddings, retrieval, reranking, STS: [MTEB](https://docs.mteb.org/), [BEIR](https://github.com/beir-cellar/beir).
- Sentence understanding: [GLUE](https://gluebenchmark.com/), [SuperGLUE](https://super.gluebenchmark.com/), [XNLI](https://github.com/facebookresearch/XNLI).
- Extractive QA: [SQuAD](https://rajpurkar.github.io/SQuAD-explorer/).
- Instruction following: [IFEval](https://github.com/google-research/google-research/tree/master/instruction_following_eval).
- Long-context retrieval: [RULER](https://github.com/NVIDIA/RULER).
- Code generation: [HumanEval](https://github.com/openai/human-eval), [MBPP](https://github.com/google-research/google-research/tree/master/mbpp).
- Speech: [Common Voice](https://commonvoice.mozilla.org/), [Open ASR Leaderboard](https://huggingface.co/spaces/huggingface.co/spaces/open-asr-leaderboard).
- Vision-language: [MMMU](https://mmmu-benchmark.github.io/), [MME](https://github.com/BradyFU/Awesome-Multimodal-Large-Language-Models).

For official comparisons, use the exact dataset/version/split, prompts, preprocessing, candidate pool, truncation, normalization, and official scorer. Do not compare this harness's scores directly with published leaderboards. This first version deliberately does not approximate BLEU/chrF, code-execution scoring, object detection, image classification, or multimodal benchmark scoring; use the official tools and import their results.

No benchmark datasets are bundled. Included fixtures are synthetic tests, not benchmark scores. Record model hash, runtime/version, adapter revision, hardware, precision/quantization, dataset provenance/license/split, preprocessing, and seed externally; this tool cannot verify those claims.
