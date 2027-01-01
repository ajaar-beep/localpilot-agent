#!/usr/bin/env python3
"""llama.cpp OpenAI-compatible chat-completions adapter; stdlib only."""
import argparse
import json
import os
import urllib.error
import urllib.request
from adapter_common import serve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base-url", default=os.environ.get("LLAMA_CPP_BASE_URL", "http://127.0.0.1:8080/v1"))
    ap.add_argument("--model", default=os.environ.get("LLAMA_CPP_MODEL", "local-model"))
    ap.add_argument("--api-key", default=os.environ.get("LLAMA_CPP_API_KEY", "no-key"))
    ap.add_argument("--timeout", type=int, default=180)
    ap.add_argument("--max-tokens", type=int, default=256)
    ap.add_argument("--temperature", type=float, default=0.0)
    args = ap.parse_args()
    endpoint = args.base_url.rstrip("/") + "/chat/completions"

    def infer(row):
        messages = row.get("messages")
        if messages is None:
            prompt = row.get("prompt", row.get("text"))
            if prompt is None:
                raise ValueError("provide 'prompt', 'text', or 'messages'")
            messages = [{"role": "user", "content": str(prompt)}]
        body = {"model": args.model, "messages": messages,
                "temperature": args.temperature, "max_tokens": args.max_tokens,
                "stream": False}
        request = urllib.request.Request(endpoint, data=json.dumps(body).encode(),
            headers={"Content-Type": "application/json", "Authorization": "Bearer " + args.api_key})
        try:
            with urllib.request.urlopen(request, timeout=args.timeout) as response:
                payload = json.loads(response.read().decode("utf-8"))
        except (urllib.error.URLError, TimeoutError) as exc:
            raise RuntimeError("llama.cpp request failed: {}".format(exc)) from exc
        try:
            text = payload["choices"][0]["message"]["content"]
        except (KeyError, IndexError, TypeError) as exc:
            raise ValueError("unexpected chat-completions response schema") from exc
        return {"prediction": text}
    serve(infer)


if __name__ == "__main__":
    main()
