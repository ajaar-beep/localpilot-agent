#!/usr/bin/env python3
"""Runtime-neutral evaluator for task-labelled JSONL predictions."""
import argparse
import json
import math
import subprocess
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

REGISTRY = {
    "classification": "text_classification", "retrieval": "retrieval",
    "semantic_similarity": "semantic_similarity", "question_answering": "question_answering",
    "translation": "translation", "asr": "speech_recognition", "summarization": "summarization"
}
SIZE_LIMITS = {"small": 100, "medium": 1000, "large": 10000}


def read_jsonl(path):
    result = []
    for n, line in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError as exc:
            raise ValueError(f"{path}:{n}: {exc}") from exc
        if not isinstance(row, dict):
            raise ValueError(f"{path}:{n}: expected object")
        result.append(row)
    return result


def exact_match(p, r):
    return float(" ".join(str(p).casefold().split()) == " ".join(str(r).casefold().split()))


def token_f1(p, r):
    p, r = str(p).casefold().split(), str(r).casefold().split()
    common = sum((Counter(p) & Counter(r)).values())
    if not p or not r:
        return float(p == r)
    if not common:
        return 0.0
    precision, recall = common / len(p), common / len(r)
    return 2 * precision * recall / (precision + recall)


def macro_f1(pred, ref):
    labels = set(pred) | set(ref)
    scores = []
    for label in labels:
        tp = sum(p == label and r == label for p, r in zip(pred, ref))
        fp = sum(p == label and r != label for p, r in zip(pred, ref))
        fn = sum(p != label and r == label for p, r in zip(pred, ref))
        scores.append(2 * tp / (2 * tp + fp + fn) if 2 * tp + fp + fn else 0.0)
    return sum(scores) / len(scores) if scores else None


def retrieval(rows, k):
    recalls, reciprocal = [], []
    for row in rows:
        relevant = set(row["relevant"])
        ranking = row["ranking"]
        if not relevant:
            raise ValueError("retrieval requires non-empty relevant IDs")
        hits = [i + 1 for i, item in enumerate(ranking) if item in relevant]
        recalls.append(len(set(ranking[:k]) & relevant) / len(relevant))
        reciprocal.append(1 / hits[0] if hits else 0.0)
    return sum(recalls) / len(recalls), sum(reciprocal) / len(reciprocal)


def rank(values):
    order = sorted(range(len(values)), key=lambda i: values[i])
    out, i = [0.0] * len(values), 0
    while i < len(order):
        j = i + 1
        while j < len(order) and values[order[j]] == values[order[i]]:
            j += 1
        value = (i + 1 + j) / 2
        for k in order[i:j]:
            out[k] = value
        i = j
    return out


def spearman(x, y):
    if len(x) < 2:
        return None
    a, b = rank(x), rank(y)
    ma, mb = sum(a)/len(a), sum(b)/len(b)
    cov = sum((u-ma)*(v-mb) for u, v in zip(a, b))
    da, db = sum((u-ma)**2 for u in a), sum((v-mb)**2 for v in b)
    return cov / math.sqrt(da*db) if da and db else None


def edit_distance(a, b):
    prev = list(range(len(b)+1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cur.append(min(cur[-1]+1, prev[j]+1, prev[j-1]+(ca != cb)))
        prev = cur
    return prev[-1]


def error_rate(p, r, unit):
    p = str(p).casefold().split() if unit == "word" else list(str(p).casefold())
    r = str(r).casefold().split() if unit == "word" else list(str(r).casefold())
    return edit_distance(p, r) / max(1, len(r))


def rouge_l(p, r):
    p, r = str(p).casefold().split(), str(r).casefold().split()
    prev = [0] * (len(r)+1)
    for word in p:
        cur = [0]
        for j, other in enumerate(r, 1):
            cur.append(prev[j-1]+1 if word == other else max(prev[j], cur[-1]))
        prev = cur
    lcs = prev[-1]
    if not p or not r:
        return float(p == r)
    precision, recall = lcs/len(p), lcs/len(r)
    return 2*precision*recall/(precision+recall) if precision+recall else 0.0


def mean(values):
    return {"count": len(values), "mean": sum(values)/len(values) if values else None}


def evaluate(task, rows):
    if task == "classification":
        p = [str(x["prediction"]) for x in rows]
        r = [str(x.get("reference", x.get("label"))) for x in rows]
        return {"accuracy": mean([float(a == b) for a, b in zip(p, r)]), "macro_f1": macro_f1(p, r)}
    if task == "retrieval":
        r1, mrr = retrieval(rows, 1)
        r5, _ = retrieval(rows, 5)
        return {"recall_at_1": r1, "recall_at_5": r5, "mrr": mrr, "count": len(rows)}
    if task == "semantic_similarity":
        return {"spearman": spearman([float(x["score"]) for x in rows],
                                     [float(x["reference_score"]) for x in rows]), "count": len(rows)}
    if task in ("question_answering", "translation"):
        return {"exact_match": mean([exact_match(x["prediction"], x["reference"]) for x in rows]),
                "token_f1": mean([token_f1(x["prediction"], x["reference"]) for x in rows])}
    if task == "asr":
        return {"wer": mean([error_rate(x["prediction"], x["reference"], "word") for x in rows]),
                "cer": mean([error_rate(x["prediction"], x["reference"], "char") for x in rows])}
    if task == "summarization":
        return {"rouge_l": mean([rouge_l(x["prediction"], x["reference"]) for x in rows])}
    raise ValueError(f"unknown task: {task}")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--profile", type=Path)
    ap.add_argument("--predictions", type=Path)
    ap.add_argument("--dataset", type=Path)
    ap.add_argument("--adapter", nargs=argparse.REMAINDER)
    ap.add_argument("--timeout", type=int, default=3600)
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--size", choices=SIZE_LIMITS, default="large")
    ap.add_argument("--output", type=Path, default=Path("model-evaluation-results.json"))
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        assert exact_match(" A  B ", "a b") == 1
        assert token_f1("a b", "b c") == .5
        assert abs(macro_f1(["a","a","b"], ["a","b","b"]) - 2/3) < 1e-9
        assert retrieval([{"ranking":["x","y"],"relevant":["y"]}], 2) == (1.0, .5)
        assert abs(spearman([1,2,3], [1,2,3]) - 1) < 1e-9
        assert error_rate("hello world", "hello word", "word") == .5
        assert abs(rouge_l("a b c", "a c") - .8) < 1e-9
        print("self-test: 7 metric groups passed")
        return 0
    if not args.profile or not (args.predictions or (args.dataset and args.adapter)):
        ap.error("provide --profile and --predictions, or --profile, --dataset and --adapter")
    if args.timeout < 1 or args.limit < 0:
        ap.error("timeout must be positive and limit non-negative")
    profile = json.loads(args.profile.read_text(encoding="utf-8"))
    caps = profile.get("capabilities")
    if not isinstance(caps, list) or not all(isinstance(x, str) for x in caps):
        ap.error("profile must contain a string array named capabilities")
    rows = read_jsonl(args.dataset if args.adapter else args.predictions)
    if args.limit:
        rows = rows[:args.limit]
    if len(rows) > SIZE_LIMITS[args.size]:
        ap.error(f"{args.size} profile limit is {SIZE_LIMITS[args.size]} records; use --limit")
    if args.adapter:
        # One adapter process per run: model loading happens once, not once per row.
        payload = "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows)
        proc = subprocess.run(args.adapter, input=payload, text=True,
                              capture_output=True, timeout=args.timeout)
        if proc.returncode:
            raise RuntimeError(f"adapter failed ({proc.returncode}): {proc.stderr.strip()}")
        lines = [x for x in proc.stdout.splitlines() if x.strip()]
        if len(lines) != len(rows):
            raise ValueError(f"adapter emitted {len(lines)} records for {len(rows)} inputs")
        enriched = []
        for number, line in enumerate(lines, 1):
            try:
                output = json.loads(line)
            except json.JSONDecodeError as exc:
                raise ValueError(f"adapter output line {number} is invalid JSON: {exc}") from exc
            if not isinstance(output, dict):
                raise ValueError(f"adapter output line {number} must be a JSON object")
            enriched.append({**rows[number - 1], **output})
        rows = enriched
    grouped = {}
    for row in rows:
        task = row.get("task")
        if task not in REGISTRY:
            raise ValueError(f"unsupported task: {task!r}")
        if "id" not in row:
            raise ValueError("every record requires id")
        grouped.setdefault(task, []).append(row)
    report = {"schema_version": 1, "created_utc": datetime.now(timezone.utc).isoformat(),
              "profile": profile, "size_profile": args.size, "input_records": len(rows), "tasks": {}}
    for task, capability in REGISTRY.items():
        if capability not in caps:
            report["tasks"][task] = {"status": "N/A", "reason": "capability not declared"}
        elif task not in grouped:
            report["tasks"][task] = {"status": "N/A", "reason": "no records supplied"}
        else:
            report["tasks"][task] = {"status": "evaluated", **evaluate(task, grouped[task])}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")
    print(json.dumps(report["tasks"], indent=2, ensure_ascii=False))
    print("Report:", args.output)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
