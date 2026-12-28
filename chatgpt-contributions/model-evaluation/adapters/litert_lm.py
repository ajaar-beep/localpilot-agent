#!/usr/bin/env python3
"""Google LiteRT-LM generative adapter (optional litert-lm-api package)."""
import argparse
from adapter_common import serve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True, help="Local .litertlm model artifact")
    ap.add_argument("--system", default="")
    args = ap.parse_args()
    try:
        import litert_lm
    except ImportError as exc:
        raise SystemExit("Install optional dependency: pip install litert-lm-api") from exc
    with litert_lm.Engine(args.model) as engine:
        def infer(row):
                prompt = row.get("prompt", row.get("text"))
                if prompt is None:
                    messages = row.get("messages")
                    if not messages:
                        raise ValueError("record requires 'prompt', 'text', or 'messages'")
                    prompt = "\\n".join("{}: {}".format(m.get("role", "user"), m.get("content", ""))
                                         for m in messages)
                messages = [litert_lm.Message.system(args.system)] if args.system else []
                with engine.create_conversation(messages=messages) as conversation:
                    response = conversation.send_message(str(prompt))
                content = response.get("content", [])
                text = "".join(part.get("text", "") for part in content if isinstance(part, dict))
                if not text:
                    raise ValueError("LiteRT-LM returned no text content")
                return {"prediction": text}
            serve(infer)


if __name__ == "__main__":
    main()
