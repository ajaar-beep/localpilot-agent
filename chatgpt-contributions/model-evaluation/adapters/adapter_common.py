"""Shared JSONL adapter protocol helpers (stdlib only)."""
import json
import sys


def serve(handler):
    """Read many records, emit exactly one JSON object per record; load models before calling."""
    for number, line in enumerate(sys.stdin, 1):
        if not line.strip():
            continue
        try:
            record = json.loads(line)
            if not isinstance(record, dict):
                raise ValueError("input record must be a JSON object")
            result = handler(record)
            if not isinstance(result, dict):
                raise ValueError("handler must return a JSON object")
            sys.stdout.write(json.dumps(result, ensure_ascii=False) + "\\n")
            sys.stdout.flush()
        except Exception as exc:
            print("record {}: {}".format(number, exc), file=sys.stderr)
            raise


def required(record, key):
    value = record.get(key)
    if value is None:
        raise ValueError("record requires '{}'".format(key))
    return value
