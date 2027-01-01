#!/bin/bash
# Fine-tune the picker, fully offline.  bash run-train.sh [folder with your route.jsonl / risk.jsonl]
set -e
mine=""; [ -n "$1" ] && mine=$(cd "$1" && pwd)
cd "$(dirname "$0")"
[ -d python ] || tar xzf cpython-*.tar.gz
[ -d venv ] || python/bin/python3 -m venv venv
venv/bin/python -m pip install -q --no-index --find-links wheels torch==2.16.0 transformers==4.57.6 gguf sentencepiece protobuf
export HF_HUB_OFFLINE=1
venv/bin/python finetune_picker.py --base base --source source --mine "$mine"
venv/bin/python llama.cpp-*/convert_hf_to_gguf.py tuned --outfile tuned-picker.gguf --outtype q8_0
echo "DONE: $(pwd)/tuned-picker.gguf"
