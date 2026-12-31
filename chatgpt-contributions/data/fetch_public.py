#!/usr/bin/env python3
"""Fetch selected public training splits and convert safe subsets to LocalPilot JSONL.

Optional dependency: `datasets` (Hugging Face). No downloaded raw data is written
into this repository. The default cache/output locations are outside the repo.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Iterable

VERSION = "1.0.0"

SOURCES = {
    "shell-safety": {
        "repo": "tomngdev/shell-safety-v1.1",
        "revision": "fee89770c315d525ef2ee42adee6ef9725a7621e",
        "config": None,
        "split": "train",
        "license": "MIT",
        "label_method": "upstream synthetic contextual allow/ask/deny labels; filter shell=powershell without relabeling",
    },
    "glaive": {
        "repo": "glaiveai/glaive-function-calling",
        "revision": "bc6fd5cee31a20a264fee2db140c31f85a7d1c4d",
        "config": None,
        "split": "train",
        "license": "Apache-2.0",
        "label_method": "upstream function-call/no-call markup; external tools require explicit user-supplied mapping",
    },
    "hermes": {
        "repo": "NousResearch/hermes-function-calling-v1",
        "revision": "dae3e1d28cfbcf4b915c04ea1e072030529b4bda",
        "config": "func_calling_singleturn",
        "split": "train",
        "license": "Apache-2.0",
        "label_method": "upstream structured tool-call markup; external tools require explicit user-supplied mapping",
    },
    "krlabs": {
        "repo": "KRLabsOrg/tool-output-extraction-swebench",
        "revision": "f7a861808a1bd40acb8c9e9ed858f5d3986568fe",
        "config": "default",
        "split": "train",
        "license": "Apache-2.0",
        "label_method": "upstream synthetic relevant-lines targets; retain synthetic source only and exclude SWE-derived records",
    },
    "xlam": {
        "repo": "Salesforce/xlam-function-calling-60k",
        "revision": "26d14ebfe18b1f7b524bd39b404b50af5dc97866",
        "config": "dataset",
        "split": "train",
        "license": "CC-BY-4.0; gated access requires accepting upstream conditions",
        "label_method": "upstream APIGen function-call records; explicit mapping only, no inferred local tool labels",
    },
}

LOCAL_TOOLS = {
    "workspace_list": (set(), {"path"}, {"path": str}),
    "workspace_read": ({"path"}, {"offset"}, {"path": str, "offset": int}),
    "workspace_write": ({"path", "content"}, set(), {"path": str, "content": str}),
    "workspace_search": ({"query"}, set(), {"query": str}),
    "powershell": ({"command"}, set(), {"command": str}),
    "enable_tools": ({"groups"}, set(), {"groups": list}),
}


def canonical_json(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def extract_tag(text: str, tag: str) -> str | None:
    match = re.search(
        rf"<{re.escape(tag)}>(.*?)</{re.escape(tag)}>",
        text,
        flags=re.DOTALL | re.IGNORECASE,
    )
    return match.group(1).strip() if match else None


def first_json_after(text: str, position: int) -> dict[str, Any] | None:
    decoder = json.JSONDecoder()
    start = position
    while start < len(text) and text[start].isspace():
        start += 1
    if start >= len(text) or text[start] != "{":
        return None
    try:
        value, _ = decoder.raw_decode(text, start)
    except json.JSONDecodeError:
        return None
    return value if isinstance(value, dict) else None


def parse_glaive(sample: str) -> tuple[str | None, dict[str, Any] | None]:
    user = re.search(r"\bUSER:\s*", sample)
    if not user:
        return None, None
    next_user = re.search(r"\nUSER:\s*", sample[user.end():])
    end = user.end() + next_user.start() if next_user else len(sample)
    turn = sample[user.end():end]
    next_role = re.search(r"\n(?:ASSISTANT|FUNCTION RESPONSE):", turn)
    text = turn[:next_role.start()] if next_role else turn
    markers = list(re.finditer(r"<functioncall>\s*", turn))
    if len(markers) > 1:
        return None, None
    if not markers:
        return text.strip(), None
    call = first_json_after(turn, markers[0].end())
    return (text.strip(), call) if call is not None else (None, None)


def parse_hermes(row: dict[str, Any]) -> tuple[str | None, dict[str, Any] | None]:
    conversations = row.get("conversations")
    if not isinstance(conversations, list):
        return None, None
    for index, item in enumerate(conversations):
        if not isinstance(item, dict):
            continue
        if str(item.get("from", "")).lower() not in {"human", "user"}:
            continue
        user_text = item.get("value")
        if not isinstance(user_text, str):
            continue
        for reply in conversations[index + 1:]:
            if not isinstance(reply, dict):
                continue
            role = str(reply.get("from", "")).lower()
            if role in {"human", "user"}:
                break
            if role not in {"gpt", "assistant"} or not isinstance(reply.get("value"), str):
                continue
            text = reply["value"]
            markers = list(re.finditer(r"<tool_call>\s*", text))
            if len(markers) > 1:
                return None, None
            if markers:
                call = first_json_after(text, markers[0].end())
                return (user_text, call) if call is not None else (None, None)
        return user_text, None
    return None, None


def find_call(value: Any) -> dict[str, Any] | None:
    if isinstance(value, str):
        try:
            return find_call(json.loads(value))
        except (json.JSONDecodeError, TypeError):
            return None
    if isinstance(value, dict):
        name = value.get("name") or value.get("tool")
        args = value.get("arguments", value.get("args"))
        if isinstance(name, str) and isinstance(args, dict):
            return {"name": name, "arguments": args}
        for child in value.values():
            found = find_call(child)
            if found:
                return found
    elif isinstance(value, list):
        for child in value:
            found = find_call(child)
            if found:
                return found
    return None


def map_tool_call(
    call: dict[str, Any], tool_map: dict[str, Any]
) -> dict[str, Any] | None:
    name = call.get("name") or call.get("tool")
    args = call.get("arguments", call.get("args", {}))
    if not isinstance(name, str) or not isinstance(args, dict):
        return None

    spec = tool_map.get(name, name)
    if isinstance(spec, str):
        target, renames = spec, {}
    elif isinstance(spec, dict):
        target = spec.get("tool")
        renames = spec.get("arguments", {})
        if not isinstance(renames, dict):
            return None
    else:
        return None
    if target not in LOCAL_TOOLS:
        return None

    mapped = {renames.get(key, key): value for key, value in args.items()}
    required, optional, types = LOCAL_TOOLS[target]
    if not required.issubset(mapped) or not set(mapped).issubset(required | optional):
        return None
    for key, value in mapped.items():
        expected = types[key]
        if expected is int:
            if isinstance(value, bool) or not isinstance(value, int):
                return None
        elif expected is list:
            if not isinstance(value, list) or not all(isinstance(x, str) for x in value):
                return None
        elif not isinstance(value, expected):
            return None
    if target == "enable_tools" and not set(mapped["groups"]).issubset({"read", "write", "shell"}):
        return None
    return {"tool": target, "arguments": mapped}


def tool_row(text: str, call: dict[str, Any] | None, tool_map: dict[str, Any]) -> dict[str, Any] | None:
    if not text.strip():
        return None
    if call is None:
        return {"text": text.strip(), "tool": "none", "arguments": {}}
    mapped = map_tool_call(call, tool_map)
    if mapped is None:
        return None
    return {"text": text.strip(), **mapped}


def add_unique(target: list[dict[str, Any]], seen: set[str], row: dict[str, Any]) -> bool:
    key = canonical_json(row)
    if key in seen:
        return False
    seen.add(key)
    target.append(row)
    return True


def load_stream(repo: str, revision: str, config: str | None, split: str) -> Iterable[dict[str, Any]]:
    try:
        from datasets import load_dataset
    except ImportError as exc:
        raise RuntimeError(
            "Missing optional dependency 'datasets'. Install with: python -m pip install datasets"
        ) from exc
    kwargs: dict[str, Any] = {
        "path": repo,
        "revision": revision,
        "split": split,
        "streaming": True,
    }
    if config:
        kwargs["name"] = config
    token = os.environ.get("HF_TOKEN")
    if token:
        kwargs["token"] = token
    return load_dataset(**kwargs)


def process_source(
    source: str,
    limit: int | None,
    tool_map: dict[str, Any],
) -> tuple[dict[str, list[dict[str, Any]]], dict[str, Any]]:
    meta = SOURCES[source]
    rows = {"risk-powershell.jsonl": [], "tools.jsonl": [], "trim.jsonl": []}
    seen = {name: set() for name in rows}
    raw = kept = skipped = 0

    for row in load_stream(meta["repo"], meta["revision"], meta["config"], meta["split"]):
        if limit is not None and raw >= limit:
            break
        raw += 1
        if source == "shell-safety":
            if str(row.get("shell", "")).lower() != "powershell":
                skipped += 1
                continue
            command, label = row.get("command"), row.get("label")
            if not isinstance(command, str) or label not in {"allow", "ask", "deny"}:
                skipped += 1
                continue
            out = {"command": command, "label": label}
            if isinstance(row.get("session_context"), dict):
                out["context"] = row["session_context"]
            if isinstance(row.get("reason"), str):
                out["reason"] = row["reason"]
            if add_unique(rows["risk-powershell.jsonl"], seen["risk-powershell.jsonl"], out):
                kept += 1
            else:
                skipped += 1

        elif source == "glaive":
            sample = row.get("sample")
            if not isinstance(sample, str):
                skipped += 1
                continue
            text, call = parse_glaive(sample)
            out = tool_row(text or "", call, tool_map)
            if out and add_unique(rows["tools.jsonl"], seen["tools.jsonl"], out):
                kept += 1
            else:
                skipped += 1

        elif source == "hermes":
            text, call = parse_hermes(row)
            out = tool_row(text or "", call, tool_map)
            if out and add_unique(rows["tools.jsonl"], seen["tools.jsonl"], out):
                kept += 1
            else:
                skipped += 1

        elif source == "xlam":
            text = row.get("query") or row.get("instruction") or row.get("prompt")
            answers = row.get("answers", row.get("answer", row.get("tool_calls")))
            if isinstance(answers, str):
                try:
                    answers = json.loads(answers)
                except json.JSONDecodeError:
                    answers = None
            # LocalPilot's tools.jsonl is single-call. Do not mislabel a
            # multi-call query as if its first call completed the request.
            if isinstance(answers, list) and len(answers) != 1:
                skipped += 1
                continue
            call = find_call(answers)
            out = None
            if isinstance(text, str) and call is not None:
                out = tool_row(text, call, tool_map)
            if out and add_unique(rows["tools.jsonl"], seen["tools.jsonl"], out):
                kept += 1
            else:
                skipped += 1

        elif source == "krlabs":
            metadata = row.get("metadata")
            if not isinstance(metadata, dict) or metadata.get("source") != "synthetic":
                skipped += 1
                continue
            prompt, response = row.get("prompt"), row.get("response")
            if not isinstance(prompt, str) or not isinstance(response, str):
                skipped += 1
                continue
            query = extract_tag(prompt, "query")
            output = extract_tag(prompt, "tool_output")
            relevant = extract_tag(response, "relevant_lines")
            if not query or output is None or relevant is None:
                skipped += 1
                continue
            out = {
                "query": query,
                "tool_output": output,
                "relevant_output": relevant,
                "source": "KRLabsOrg/tool-output-extraction-swebench",
                "source_kind": "synthetic",
                "tool_type": metadata.get("tool_type"),
            }
            if add_unique(rows["trim.jsonl"], seen["trim.jsonl"], out):
                kept += 1
            else:
                skipped += 1

    return rows, {
        "repo": meta["repo"],
        "revision": meta["revision"],
        "config": meta["config"],
        "split": meta["split"],
        "declared_license": meta["license"],
        "label_method": meta["label_method"],
        "raw_rows_seen": raw,
        "converted_rows": kept,
        "skipped_or_duplicate_rows": skipped,
    }


def self_test() -> None:
    sample = 'USER: Search for a symbol.\nASSISTANT: <functioncall> {"name":"workspace_search","arguments":{"query":"needle"}}'
    text, call = parse_glaive(sample)
    assert text == "Search for a symbol."
    assert map_tool_call(call or {}, {}) == {
        "tool": "workspace_search", "arguments": {"query": "needle"}
    }
    hermes = {
        "conversations": [
            {"from": "human", "value": "Read src/main.rs"},
            {"from": "gpt", "value": '<tool_call>{"name":"workspace_read","arguments":{"path":"src/main.rs"}}</tool_call>'},
        ]
    }
    text, call = parse_hermes(hermes)
    assert text == "Read src/main.rs"
    assert map_tool_call(call or {}, {}) == {
        "tool": "workspace_read", "arguments": {"path": "src/main.rs"}
    }
    assert extract_tag("<query>look here</query>", "query") == "look here"
    no_call_text, no_call = parse_glaive("USER: Explain this.\nASSISTANT: It is a concept.")
    assert tool_row(no_call_text or "", no_call, {}) == {
        "text": "Explain this.", "tool": "none", "arguments": {}
    }
    multi_text, multi_call = parse_glaive(
        'USER: Do two things.\nASSISTANT: <functioncall> {"name":"workspace_list","arguments":{}} '
        '<functioncall> {"name":"workspace_search","arguments":{"query":"x"}}'
    )
    assert multi_text is None and multi_call is None
    assert map_tool_call(
        {"name": "workspace_read", "arguments": {"path": "../escape", "unexpected": 1}}, {}
    ) is None
    assert map_tool_call(
        {"name": "enable_tools", "arguments": {"groups": ["root"]}}, {}
    ) is None
    xlam = find_call('[{"name":"workspace_search","arguments":{"query":"needle"}}]')
    assert xlam == {"name": "workspace_search", "arguments": {"query": "needle"}}
    print("self-test: PASS")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source",
        choices=["all", *SOURCES.keys()],
        default="all",
        help="all excludes gated xLAM; select xlam explicitly after accepting its upstream terms",
    )
    parser.add_argument("--output-dir", type=Path, default=Path.home() / ".cache" / "localpilot-agent" / "public-data")
    parser.add_argument("--tool-map", type=Path, help="JSON map from external function names to LocalPilot tools/argument names")
    parser.add_argument("--limit", type=int, help="maximum raw rows read per source")
    parser.add_argument("--force", action="store_true", help="overwrite converted output files")
    parser.add_argument("--self-test", action="store_true", help="run parser and mapping checks without downloading")
    args = parser.parse_args()

    if args.self_test:
        self_test()
        return 0
    if args.limit is not None and args.limit < 1:
        parser.error("--limit must be positive")
    tool_map: dict[str, Any] = {}
    if args.tool_map:
        tool_map = json.loads(args.tool_map.read_text(encoding="utf-8"))
        if not isinstance(tool_map, dict):
            parser.error("--tool-map must contain a JSON object")

    repo_root = Path(__file__).resolve().parents[2]
    for cache_var in ("HF_HOME", "HF_HUB_CACHE", "HF_DATASETS_CACHE"):
        cache_value = os.environ.get(cache_var)
        if cache_value:
            cache_path = Path(cache_value).expanduser().resolve()
            if cache_path == repo_root or repo_root in cache_path.parents:
                parser.error(f"{cache_var} must point outside the repository")
            if any(part.lower() == "benchmarks" for part in cache_path.parts):
                parser.error(f"{cache_var} must not point inside a benchmarks/ directory")

    output_dir = args.output_dir.expanduser().resolve()
    if output_dir == repo_root or repo_root in output_dir.parents:
        parser.error("output directory must be outside the repository; downloaded data are not committed")
    if any(part.lower() == "benchmarks" for part in output_dir.parts):
        parser.error("output directory must not be inside a benchmarks/ directory")
    output_dir.mkdir(parents=True, exist_ok=True)
    names = ["risk-powershell.jsonl", "tools.jsonl", "trim.jsonl"]
    existing = [name for name in names + ["manifest.json"] if (output_dir / name).exists()]
    if existing and not args.force:
        parser.error(f"output exists ({', '.join(existing)}); use --force to replace it")
    if args.force:
        for name in existing:
            (output_dir / name).unlink()

    selected = list(SOURCES) if args.source == "all" else [args.source]
    if args.source == "all":
        selected = [name for name in selected if name != "xlam"]

    combined = {name: [] for name in names}
    provenance: list[dict[str, Any]] = []
    errors: list[dict[str, str]] = []
    for source in selected:
        try:
            converted, info = process_source(source, args.limit, tool_map)
            provenance.append(info)
            for name in names:
                combined[name].extend(converted[name])
        except Exception as exc:
            errors.append({"source": source, "error": f"{type(exc).__name__}: {exc}"})
            print(f"[WARN] {source}: {errors[-1]['error']}", file=sys.stderr)

    files: dict[str, Any] = {}
    for name, rows in combined.items():
        if not rows:
            continue
        path = output_dir / name
        data = "".join(canonical_json(row) + "\n" for row in rows).encode("utf-8")
        path.write_bytes(data)
        file_info: dict[str, Any] = {
            "rows": len(rows),
            "sha256": hashlib.sha256(data).hexdigest(),
        }
        if name == "risk-powershell.jsonl":
            file_info["label_counts"] = {
                label: sum(1 for row in rows if row.get("label") == label)
                for label in ("allow", "ask", "deny")
            }
        elif name == "tools.jsonl":
            file_info["tool_counts"] = {
                tool: sum(1 for row in rows if row.get("tool") == tool)
                for tool in sorted({str(row.get("tool")) for row in rows})
            }
        elif name == "trim.jsonl":
            file_info["tool_type_counts"] = {
                tool_type: sum(1 for row in rows if row.get("tool_type") == tool_type)
                for tool_type in sorted({str(row.get("tool_type")) for row in rows})
            }
        files[name] = file_info

    manifest = {
        "script_version": VERSION,
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "files": files,
        "sources": provenance,
        "errors": errors,
        "not_imported": {
            "route": "No public source found with labels matching LocalPilot's none/read/write/shell groups.",
            "ask": "When2Call training rows do not expose a clean clear/ask label; NoisyToolBench is held-out benchmark data.",
            "plans": "TaskBench and PlanningBench use external tool graphs or benchmark evaluation cases, not LocalPilot tool schemas.",
            "krlabs_filter": "Only KRLabs rows whose metadata.source is synthetic are retained; SWE-derived rows are excluded.",
            "test_splits": "No benchmark test split is loaded.",
        },
    }
    (output_dir / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps({"output_dir": str(output_dir), "files": files, "errors": errors}, indent=2))
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
