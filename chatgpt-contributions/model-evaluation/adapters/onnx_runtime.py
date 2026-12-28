#!/usr/bin/env python3
"""ONNX Runtime text classifier / feature-vector adapter (optional dependencies)."""
import argparse
import json
import numpy as np
from adapter_common import serve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True, help="ONNX model path")
    ap.add_argument("--tokenizer", required=True, help="Transformers-compatible tokenizer ID/path")
    ap.add_argument("--task", choices=["classification", "embedding"], default="classification")
    ap.add_argument("--labels", help="Comma-separated labels in logits order")
    ap.add_argument("--max-length", type=int, default=256)
    ap.add_argument("--provider", default="CPUExecutionProvider")
    args = ap.parse_args()
    try:
        import onnxruntime as ort
        from transformers import AutoTokenizer
    except ImportError as exc:
        raise SystemExit("Install optional dependencies: pip install onnxruntime transformers") from exc
    tokenizer = AutoTokenizer.from_pretrained(args.tokenizer, local_files_only=True)
    session = ort.InferenceSession(args.model, providers=[args.provider])
    inputs = {item.name for item in session.get_inputs()}
    outputs = session.get_outputs()
    if not outputs:
        raise SystemExit("ONNX graph exposes no outputs")
    labels = args.labels.split(",") if args.labels else None

    def infer(row):
        text = row.get("text", row.get("prompt"))
        if text is None:
            raise ValueError("record requires 'text' or 'prompt'")
        encoded = tokenizer(str(text), return_tensors="np", truncation=True,
                            max_length=args.max_length)
        feed = {key: value for key, value in encoded.items() if key in inputs}
        if "input_ids" not in feed:
            raise ValueError("ONNX graph has no compatible input_ids input")
        result = session.run([outputs[0].name], feed)[0]
        if args.task == "embedding":
            vector = np.asarray(result, dtype=np.float32)
            if vector.ndim == 3:
                mask = feed.get("attention_mask")
                if mask is None:
                    vector = vector.mean(axis=1)
                else:
                    weights = mask.astype(np.float32)[..., None]
                    vector = (vector * weights).sum(axis=1) / np.maximum(weights.sum(axis=1), 1.0)
            return {"embedding": vector.reshape(-1).tolist()}
        scores = np.asarray(result).reshape(-1)
        index = int(scores.argmax())
        label = labels[index] if labels and index < len(labels) else str(index)
        return {"prediction": label, "scores": scores.astype(float).tolist()}
    serve(infer)


if __name__ == "__main__":
    main()
