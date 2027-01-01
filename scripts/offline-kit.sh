#!/bin/sh
# Adds what LocalPilot needs to work without internet: llama.cpp and the small picker model.
# Usage: sh scripts/offline-kit.sh <folder> <llama.cpp asset pattern>
set -eu
dir=$1
LLAMA=b13865
MODEL=all-MiniLM-L6-v2-Q8_0.gguf
SHA=263215c3cadd6e16740741a7624ab4cbb6c8e777688bd5331ecfbf5681c2f8ed
mkdir -p "$dir/engine" "$dir/models/picker" kit
gh release download "$LLAMA" -R ggml-org/llama.cpp -p "$2" -D kit
# Git Bash on Windows has no unzip; 7z is there instead.
for f in kit/*.zip; do [ -f "$f" ] || continue; if command -v unzip >/dev/null; then unzip -q "$f" -d kit; else 7z x -y -okit "$f" >/dev/null; fi; done
for f in kit/*.tar.gz; do [ -f "$f" ] && tar -xzf "$f" -C kit; done
server=$(find kit -type f \( -name llama-server -o -name llama-server.exe \) | head -n 1)
cp -a "$(dirname "$server")"/. "$dir/engine/"
curl -fsSL --retry 3 -o "$dir/models/picker/$MODEL" "https://huggingface.co/second-state/All-MiniLM-L6-v2-Embedding-GGUF/resolve/main/$MODEL"
echo "$SHA  $dir/models/picker/$MODEL" | sha256sum -c -
curl -fsSL --retry 3 -o "$dir/engine/LICENSE-llama.cpp.txt" "https://raw.githubusercontent.com/ggml-org/llama.cpp/$LLAMA/LICENSE"
curl -fsSL --retry 3 -o "$dir/models/picker/LICENSE-Apache-2.0.txt" https://www.apache.org/licenses/LICENSE-2.0.txt
echo "all-MiniLM-L6-v2 (sentence-transformers), GGUF by second-state. Apache-2.0." > "$dir/models/picker/SOURCE.txt"
echo "Put your main chat model (.gguf) in this folder, not in picker/. LocalPilot then starts it by itself." > "$dir/models/PUT-YOUR-MODEL-HERE.txt"
# llama.cpp's Linux build needs OpenSSL 3, which Fedora 45 no longer ships.
if [ "$(uname -s)" = Linux ]; then
  command -v patchelf >/dev/null || sudo apt-get install -y -q patchelf >/dev/null
  cp -L /usr/lib/x86_64-linux-gnu/libssl.so.3 /usr/lib/x86_64-linux-gnu/libcrypto.so.3 "$dir/engine/"
  chmod 755 "$dir/engine/libssl.so.3" "$dir/engine/libcrypto.so.3"
  patchelf --set-rpath '$ORIGIN' "$dir/engine/libssl.so.3"
fi
rm -rf kit
