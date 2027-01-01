@echo off
rem Fine-tune the picker, fully offline.  run-train.cmd [folder with your route.jsonl / risk.jsonl]
rem Install python-3.13.17-amd64.exe first.
set "MINE=%~f1"
cd /d "%~dp0"
if not exist venv py -3.13 -m venv venv || exit /b 1
venv\Scripts\python -m pip install -q --no-index --find-links wheels torch==2.16.0 transformers==4.57.6 gguf sentencepiece protobuf || exit /b 1
set HF_HUB_OFFLINE=1
venv\Scripts\python finetune_picker.py --base base --source source --mine "%MINE%" || exit /b 1
venv\Scripts\python llama.cpp-b13865\convert_hf_to_gguf.py tuned --outfile tuned-picker.gguf --outtype q8_0 || exit /b 1
echo DONE: %CD%\tuned-picker.gguf
