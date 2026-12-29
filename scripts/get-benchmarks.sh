#!/bin/sh
# Downloads the official test data that /calibrate uses, pinned to fixed versions.
set -e
out="${1:-benchmarks}"
mkdir -p "$out"
ifeval=https://raw.githubusercontent.com/google-research/google-research/b58316bfe718ba898b4a6f332624186b17140061/instruction_following_eval/data
bfcl=https://raw.githubusercontent.com/ShishirPatil/gorilla/6ea57973c7a6097fd7c5915698c54c17c5b1b6c8/berkeley-function-call-leaderboard/bfcl_eval/data
get() { curl -fsSL --retry 3 --max-time 120 -o "$out/$1" "$2"; }
get ifeval.jsonl "$ifeval/input_data.jsonl"
get bfcl_simple.json "$bfcl/BFCL_v4_simple_python.json"
get bfcl_simple_answers.json "$bfcl/possible_answer/BFCL_v4_simple_python.json"
get bfcl_multiple.json "$bfcl/BFCL_v4_multiple.json"
get bfcl_multiple_answers.json "$bfcl/possible_answer/BFCL_v4_multiple.json"
get bfcl_irrelevance.json "$bfcl/BFCL_v4_irrelevance.json"
cat > "$out/SOURCES.txt" <<'TXT'
Unmodified test data, Apache License 2.0 (https://www.apache.org/licenses/LICENSE-2.0):
  IFEval: https://github.com/google-research/google-research/tree/master/instruction_following_eval
  BFCL:   https://github.com/ShishirPatil/gorilla/tree/main/berkeley-function-call-leaderboard
TXT
