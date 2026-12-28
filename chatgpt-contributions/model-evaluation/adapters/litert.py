#!/usr/bin/env python3
"""LiteRT / TensorFlow Lite text classifier or feature-vector adapter."""
import argparse
import numpy as np
from adapter_common import serve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True, help="LiteRT/TFLite model path")
    ap.add_argument("--tokenizer", required=True, help="Local Transformers-compatible tokenizer directory")
    ap.add_argument("--task", choices=["classification", "embedding"], default="classification")
    ap.add_argument("--labels", help="Comma-separated labels in logits order")
    ap.add_argument("--max-length", type=int, default=256)
    ap.add_argument("--threads", type=int, default=1)
    args = ap.parse_args()
    try:
        from transformers import AutoTokenizer
    except ImportError as exc:
        raise SystemExit("Install optional dependency: pip install transformers") from exc
    try:
        from ai_edge_litert.interpreter import Interpreter
    except ImportError:
        try:
            from tflite_runtime.interpreter import Interpreter
        except ImportError as exc:
            raise SystemExit("Install LiteRT (ai-edge-litert) or tflite-runtime") from exc
    tokenizer = AutoTokenizer.from_pretrained(args.tokenizer, local_files_only=True)
    interpreter = Interpreter(model_path=args.model, num_threads=args.threads)
    interpreter.allocate_tensors()
    input_details = interpreter.get_input_details()
    output_details = interpreter.get_output_details()
    labels = args.labels.split(",") if args.labels else None

    def infer(row):
        text = row.get("text", row.get("prompt"))
        if text is None:
            raise ValueError("record requires 'text' or 'prompt'")
        encoded = tokenizer(str(text), return_tensors="np", truncation=True,
                            padding="max_length", max_length=args.max_length)
        for detail in input_details:
            name = detail["name"].lower()
            key = next((k for k in encoded if k in name), None)
            if key is None:
                if "input_ids" in name:
                    key = "input_ids"
                elif "attention_mask" in name and "attention_mask" in encoded:
                    key = "attention_mask"
                elif "token_type_ids" in name and "token_type_ids" in encoded:
                    key = "token_type_ids"
                else:
                    continue
            value = encoded[key]
            dtype = detail["dtype"]
            interpreter.set_tensor(detail["index"], value.astype(dtype))
        interpreter.invoke()
        result = np.asarray(interpreter.get_tensor(output_details[0]["index"]))
        if args.task == "embedding":
            if result.ndim == 3:
                result = result.mean(axis=1)
            return {"embedding": result.reshape(-1).astype(float).tolist()}
        scores = result.reshape(-1)
        index = int(scores.argmax())
        label = labels[index] if labels and index < len(labels) else str(index)
        return {"prediction": label, "scores": scores.astype(float).tolist()}
    serve(infer)


if __name__ == "__main__":
    main()
