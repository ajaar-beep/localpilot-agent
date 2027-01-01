import json, subprocess, sys, time, urllib.request as u, hashlib, os
def get(url):
    return u.urlopen(u.Request(url, headers={"User-Agent": "localpilot-check"}), timeout=60)
def files(repo):
    return [(f["path"], f.get("size", 0)) for f in json.load(get(f"https://huggingface.co/api/models/{repo}/tree/main?recursive=true")) if f["type"] == "file"]
# name: (repo candidates, wanted substrings in the file name, best first)
EMB = {
    "minilm": (["second-state/All-MiniLM-L6-v2-Embedding-GGUF"], ["q8_0"]),
    "bge-small-en": (["CompendiumLabs/bge-small-en-v1.5-gguf", "ChristianAzinn/bge-small-en-v1.5-gguf"], ["q8_0", "f16"]),
    "arctic-s": (["ChristianAzinn/snowflake-arctic-embed-s-gguf"], ["q8_0", "f16"]),
    "gte-small": (["ChristianAzinn/gte-small-gguf"], ["q8_0", "f16"]),
    "embeddinggemma": (["ggml-org/embeddinggemma-300m-qat-q8_0-GGUF", "unsloth/embeddinggemma-300m-GGUF"], ["q8_0"]),
    "qwen3-emb-0.6b": (["Qwen/Qwen3-Embedding-0.6B-GGUF"], ["q8_0"]),
    "granite-multi": (["bartowski/granite-embedding-107m-multilingual-GGUF"], ["f16", "q8_0"]),
}
for name, (repos, wants) in EMB.items():
    for repo in repos:
        try:
            fl = files(repo)
            pick = next(f for w in wants for f in fl if f[0].lower().endswith(".gguf") and w in f[0].lower())
            url = f"https://huggingface.co/{repo}/resolve/main/{pick[0]}"
            data = get(url).read()
            os.makedirs("m", exist_ok=True)
            path = f"m/{name}.gguf"
            open(path, "wb").write(data)
            print(f"## {name}\nurl {url}\nbytes {len(data)} sha256 {hashlib.sha256(data).hexdigest()}", flush=True)
            t = time.time()
            r = subprocess.run(["bash", "eval.sh", path], capture_output=True, text=True)
            print(r.stdout.strip(), f"\nseconds {time.time() - t:.0f}", flush=True)
            os.remove(path)
            break
        except Exception as e:
            print(f"## {name} {repo} FAILED {type(e).__name__} {e}", flush=True)
print("## later")
for repo in ["sentence-transformers/all-MiniLM-L6-v2", "unsloth/functiongemma-270m-it", "unsloth/functiongemma-270m-it-GGUF",
             "Qwen/Qwen3-0.6B", "KRLabsOrg/verbatim-rag-modern-bert-v2", "answerdotai/ModernBERT-base",
             "marklkelly/bert-tiny-injection-detector", "segment-any-text/sat-3l-sm"]:
    try:
        fl = files(repo)
        print(repo, json.dumps([(p, s) for p, s in fl if s > 1000 or p.endswith(".json")]))
        probe = next((p for p, s in sorted(fl, key=lambda x: -x[1])), None)
        get(f"https://huggingface.co/{repo}/resolve/main/{probe}").read(16)
        print("anonymous-download ok", repo)
    except Exception as e:
        print("FAILED", repo, type(e).__name__, e)
