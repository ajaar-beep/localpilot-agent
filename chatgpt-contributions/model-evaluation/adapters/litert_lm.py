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
        with engine.create_conversation() as conversation:
            if args.system:
                # LiteRT-LM conversations accept system messages through initial_messages.
                conversation = engine.create_conversation(
                    initial_messages=[litert_lm.Message.system(args.system)])
            def infer(row):
                prompt = row.get("prompt", row.get("text"))
                if prompt is None:
                    messages = row.get("messages")
                    if not messages:
                        raise ValueError("record requires 'prompt', 'text', or 'messages'")
                    prompt = "\\n".join("{}: {}".format(m.get("role", "user"), m.get("content", ""))
                                         for m in messages)
                response = conversation.send_message(str(prompt))
                content = response.get("content", [])
                text = "".join(part.get("text", "") for part in content if isinstance(part, dict))
                if not text:
                    raise ValueError("LiteRT-LM returned no text content")
                return {"prediction": text}
            serve(infer)


if __name__ == "__main__":
    main()
