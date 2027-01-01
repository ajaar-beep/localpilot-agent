"""Fine-tune the picker's encoder on LocalPilot's examples plus yours (CPU, offline).
Writes a Hugging Face folder; llama.cpp's convert_hf_to_gguf.py turns it into a GGUF."""
import argparse, json, random, shutil
from pathlib import Path
import torch
from transformers import AutoModel, AutoTokenizer

TASKS = {"route": ("text", ["none", "read", "write", "shell"], "route.jsonl"),
         "risk": ("command", ["allow", "ask", "deny"], "risk-powershell.jsonl")}

def load(path, field, labels, seen):
    rows = []
    if not path.is_file():
        return rows
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        try:
            r = json.loads(line)
            text, y = r[field].strip(), labels.index(r["label"])
        except Exception:
            continue
        if text.lower() not in seen:
            seen.add(text.lower())
            rows.append((text, y))
    return rows

def main():
    a = argparse.ArgumentParser()
    a.add_argument("--base", required=True, help="folder with all-MiniLM-L6-v2 files")
    a.add_argument("--source", required=True, help="LocalPilot source folder")
    a.add_argument("--mine", default="", help="folder with your route.jsonl / risk.jsonl")
    a.add_argument("--out", default="tuned")
    a.add_argument("--epochs", type=int, default=4)
    a.add_argument("--lr", type=float, default=2e-5)
    a.add_argument("--tasks", default="route,risk")
    o = a.parse_args()
    random.seed(1); torch.manual_seed(1)
    base, source = Path(o.base), Path(o.source)
    # The 70 check sentences measure the result, so they are never trained on.
    check = json.loads((source / "src/pick_check.json").read_text(encoding="utf-8"))
    test = {t.strip().lower() for part in ("route", "risk") for lst in check[part].values() for t in lst}
    data = {}
    for task, (field, labels, builtin) in ((t, TASKS[t]) for t in o.tasks.split(",")):
        seen = set(test)
        rows = load(source / "chatgpt-contributions/data" / builtin, field, labels, seen)
        if o.mine:
            # Your "allow" lines are ignored, as in `localpilot --train`.
            rows += [r for r in load(Path(o.mine) / f"{task}.jsonl", field, labels, seen) if not (task == "risk" and r[1] == 0)]
        data[task] = rows
        print(task, len(rows), "examples")

    tok = AutoTokenizer.from_pretrained(base)
    model = AutoModel.from_pretrained(base)
    heads = torch.nn.ModuleDict({t: torch.nn.Linear(model.config.hidden_size, len(v[1])) for t, v in TASKS.items()})
    opt = torch.optim.AdamW([{"params": model.parameters(), "lr": o.lr}, {"params": heads.parameters(), "lr": 1e-3}])
    batches = [(t, i) for t, rows in data.items() for i in range(0, len(rows), 16)]
    model.train()
    for epoch in range(o.epochs):
        for rows in data.values():
            random.shuffle(rows)
        random.shuffle(batches)
        total = 0.0
        for task, i in batches:
            part = data[task][i:i + 16]
            enc = tok([t for t, _ in part], padding=True, truncation=True, max_length=256, return_tensors="pt")
            mask = enc["attention_mask"].unsqueeze(-1)
            pooled = (model(**enc).last_hidden_state * mask).sum(1) / mask.sum(1)
            logits = heads[task](torch.nn.functional.normalize(pooled) * 10)
            loss = torch.nn.functional.cross_entropy(logits, torch.tensor([y for _, y in part]))
            loss.backward(); opt.step(); opt.zero_grad()
            total += loss.item()
        print(f"epoch {epoch + 1}/{o.epochs}: loss {total / len(batches):.3f}", flush=True)

    out = Path(o.out)
    model.save_pretrained(out)
    tok.save_pretrained(out)
    # These tell the converter to use mean pooling, which the picker needs.
    for name in ("modules.json", "sentence_bert_config.json", "config_sentence_transformers.json", "1_Pooling/config.json"):
        if (base / name).is_file():
            (out / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(base / name, out / name)
    print("saved to", out)

if __name__ == "__main__":
    main()
