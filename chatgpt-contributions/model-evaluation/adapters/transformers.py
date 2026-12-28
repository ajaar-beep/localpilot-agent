#!/usr/bin/env python3
"""Hugging Face Transformers pipeline adapter (optional dependency)."""
import argparse
from adapter_common import serve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--task", required=True, choices=[
        "text-classification", "zero-shot-classification", "question-answering",
        "summarization", "translation", "automatic-speech-recognition",
        "text-generation", "text2text-generation", "feature-extraction"])
    ap.add_argument("--device", default="cpu", help="cpu, cuda:0, or an integer device index")
    ap.add_argument("--max-new-tokens", type=int, default=128)
    args = ap.parse_args()
    try:
        from transformers import pipeline
    except ImportError as exc:
        raise SystemExit("Install optional dependency: pip install transformers") from exc
    if args.device == "cpu":
        device = -1
    elif args.device.startswith("cuda:"):
        device = int(args.device.split(":", 1)[1])
    else:
        device = int(args.device) if args.device.lstrip("-").isdigit() else args.device
    pipe = pipeline(args.task, model=args.model, device=device)

    def infer(row):
        if args.task == "question-answering":
            output = pipe(question=row["question"], context=row["context"])
        elif args.task == "automatic-speech-recognition":
            output = pipe(row.get("audio", row.get("path")))
        else:
            source = row.get("text", row.get("prompt"))
            if source is None:
                raise ValueError("record requires 'text' or 'prompt'")
            kwargs = {}
            if args.task in ("text-generation", "text2text-generation"):
                kwargs["max_new_tokens"] = args.max_new_tokens
            if args.task == "zero-shot-classification":
                kwargs["candidate_labels"] = row["candidate_labels"]
            output = pipe(source, **kwargs)
        if isinstance(output, list) and len(output) == 1:
            output = output[0]
        if args.task == "text-classification":
            return {"prediction": output["label"], "confidence": float(output["score"])}
        if args.task == "zero-shot-classification":
            return {"prediction": output["labels"][0], "scores": output["scores"]}
        if args.task == "question-answering":
            return {"prediction": output["answer"], "confidence": float(output["score"])}
        if args.task in ("summarization", "translation", "text2text-generation"):
            return {"prediction": output["summary_text"] if "summary_text" in output else output["translation_text"] if "translation_text" in output else output["generated_text"]}
        if args.task == "automatic-speech-recognition":
            return {"prediction": output["text"]}
        if args.task == "text-generation":
            return {"prediction": output["generated_text"]}
        return {"embedding": output}
    serve(infer)


if __name__ == "__main__":
    main()
