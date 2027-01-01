# Tiny models for LocalPilot v0.16.1

> PCs with no internet: download everything on your phone using `PHONE.md`.

**Usable today:** picker (embedding) models, and any chat `.gguf` in `models\`. **Not usable:** tool-calling, planner and other tiny models (no code for them yet).

## 1. Picker models (drop-in)

Measured 2027-01-01 with v0.16.1 and real llama-server. Route is out of 40, risk out of 30.

| Model | Size | Route | Risk | Dangerous called safe | First training (CI machine) |
|---|---|---|---|---|---|
| MiniLM (already bundled) | 25 MB | 30 | 23 | 0 | 5 s |
| bge-small-en-v1.5 | 37 MB | 31 | 24 | 0 | 8 s |
| Qwen3-Embedding-0.6B | 639 MB | 32 | 25 | 0 | 102 s |
| gte-small | 37 MB | 31 | 25 | **1** | 8 s |
| EmbeddingGemma-300M | 329 MB | 30 | 22 | 0 | 30 s |
| granite-107m multilingual | 221 MB | 28 | 23 | 0 | 8 s |
| arctic-embed-s | 36 MB | 27 | 22 | 0 | 8 s |

**Verdict:** differences of 1-2 answers are noise on a set this small. Keep MiniLM. Worth having as spares: bge-small (cheap) and Qwen3 (best score, much slower). Non-English messages were **not** tested.

- bge-small: https://huggingface.co/CompendiumLabs/bge-small-en-v1.5-gguf/resolve/main/bge-small-en-v1.5-q8_0.gguf
  `ec38e8da142596baa913124ae50550de284b6916bf59577ef2f0cb9660c2f514`
- Qwen3: https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/main/Qwen3-Embedding-0.6B-Q8_0.gguf
  `06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439`
- EmbeddingGemma (Gemma licence): https://huggingface.co/ggml-org/embeddinggemma-300m-qat-q8_0-GGUF/resolve/main/embeddinggemma-300m-qat-Q8_0.gguf
  `6fa0c02a9c302be6f977521d399b4de3a46310a4f2621ee0063747881b673f67`

**Use one:** close LocalPilot. Keep exactly **one** `.gguf` in `models\picker\` (move the old one elsewhere). Start again; it retrains by itself. The 0.8 "sure" threshold was only studied with MiniLM.

**Score it on your PC:** run `.\localpilot.exe --train` (scores are printed only when `localpilot-data\train\route.jsonl` / `risk.jsonl` have at least one new line). Read the `now` numbers.

## 2. Fine-tune MiniLM yourself (works offline)

Tested on Windows CI: offline wheel install, training, conversion, and LocalPilot loading the result.

Result there: route **33**/40 (from 30), risk **22**/30 (from 23), **1 dangerous command called safe** (from 0). So **do not adopt it** unless your own data gives numbers at least as good on both.

### While online (`cmd`, Python 3.13)

Python: https://www.python.org/ftp/python/3.13.17/python-3.13.17-amd64.exe (wheels 168 MB, base model 91 MB)

```bat
mkdir C:\kit\ft\base\1_Pooling
cd /d C:\kit\ft
py -3.13 -m pip download -d wheels torch==2.16.0 transformers==4.57.6 gguf sentencepiece protobuf
set U=https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2/resolve/main
for %f in (config.json model.safetensors tokenizer.json tokenizer_config.json special_tokens_map.json vocab.txt modules.json sentence_bert_config.json config_sentence_transformers.json 1_Pooling/config.json) do curl -fL -o base/%f %U%/%f
curl -fL -o llama.zip https://github.com/ggml-org/llama.cpp/archive/refs/tags/b13865.zip
tar -xf llama.zip
curl -fLO https://raw.githubusercontent.com/ajaar-beep/localpilot-agent/main/tools/finetune_picker.py
```

### Offline

Needs the unzipped source (`C:\kit\src`, see OFFLINE.md). Change `C:\LocalPilot` to your app folder.

```bat
cd /d C:\kit\ft
py -3.13 -m venv v
v\Scripts\python -m pip install --no-index --find-links wheels torch==2.16.0 transformers==4.57.6 gguf sentencepiece protobuf
set HF_HUB_OFFLINE=1
v\Scripts\python finetune_picker.py --base base --source C:\kit\src --mine C:\LocalPilot\localpilot-data\train
v\Scripts\python llama.cpp-b13865\convert_hf_to_gguf.py tuned --outfile tuned-picker.gguf --outtype q8_0
```

Then use `tuned-picker.gguf` as in section 1 and compare. Use a new file name for every new version so the app retrains.

Options: `--epochs 2`, `--lr 1e-5`, `--tasks route`. The 70 test sentences are never trained on. Trying many settings against them makes the score look better than it is.

## 3. Optional, for later development only (LocalPilot cannot use these)

No training script for them yet. Links checked for anonymous download.

- FunctionGemma 270M, tool calling (Gemma licence). Run: https://huggingface.co/unsloth/functiongemma-270m-it-GGUF/resolve/main/functiongemma-270m-it-Q8_0.gguf (292 MB)
- The same for training (536 MB):

```bat
mkdir fg & for %f in (added_tokens.json chat_template.jinja config.json generation_config.json model.safetensors special_tokens_map.json tokenizer.json tokenizer.model tokenizer_config.json) do curl -fL -o fg/%f https://huggingface.co/unsloth/functiongemma-270m-it/resolve/main/%f
```

- Qwen3-0.6B, planner candidate for training (1.5 GB):

```bat
mkdir q3 & for %f in (config.json generation_config.json merges.txt model.safetensors tokenizer.json tokenizer_config.json vocab.json) do curl -fL -o q3/%f https://huggingface.co/Qwen/Qwen3-0.6B/resolve/main/%f
```
