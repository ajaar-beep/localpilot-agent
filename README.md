# LocalPilot 0.11.0

LocalPilot is an offline-first Rust TUI agent for local OpenAI-compatible model servers such as `llama-server`. It is designed for Windows 10 x64 and can also be built for other platforms, although PowerShell execution is Windows-only.

## Unreleased (0.14.0-dev)
`/calibrate` now runs published benchmarks on your model, in small or complete samples, and checks every answer by code.

| Part | Source | Sets or tells you |
|---|---|---|
| `ifeval` | Google IFEval: official prompts and checks (prompts needing another language left out) | how well instructions are followed, strict and loose |
| `input` | NVIDIA RULER needle tasks, 85.6% pass mark | tool output and chunk limits |
| `vars` | NVIDIA RULER variable tracking | whether it can trace values |
| `bfcl` | Berkeley function calling: simple, multiple, irrelevance | how far to trust tool calls |
| `rules` | our own, after ManyIFEval | the size at which a long list is split |
| `tools` | our own, with this app's tools | the same, for the tools you actually use |
| `rewrite` | our own: change one line, return the file | whether it may overwrite whole files (advice only) |

| Size | IFEval prompts | BFCL per category | RULER samples per size, up to |
|---|---|---|---|
| quick (default) | 20 | 10 | 1, 4k tokens |
| `full` | 100 | 50 | 3, 16k tokens |
| `official` | 510 | all (800 in total) | 10, 32k tokens |

`/calibrate` runs everything, `/calibrate bfcl full` one part. It shows a time estimate first and continues after Ctrl-C (`redo` asks again). Each score comes with its likely range, the report is added to `localpilot-data/`, and IFEval answers are saved so Google's scorer can check them. Scores are from samples under your settings, not leaderboard entries. The test data is in `benchmarks/` (in the download; from source run `sh scripts/get-benchmarks.sh`). `/calibrate basic` is the previous test.

### Decisions and the picker
LocalPilot keeps your yes/no answers (tool requests, split parts, skill suggestions) and each message with the tools it used in `localpilot-data/decisions.jsonl`, on your computer only; `/record off` stops it. They are the examples for training or judging small models.

`/pick on` uses a small embedding model, [all-MiniLM-L6-v2](https://huggingface.co/second-state/All-MiniLM-L6-v2-Embedding-GGUF) (25 MB `Q8_0.gguf`, Apache-2.0). Put the file in `models/picker/` and LocalPilot starts it with your llama-server on port 8081 (or run one yourself and set `picker_endpoint`). It suggests a skill, which you approve. For tools it only watches: `/pick report` compares its guesses with the keyword rules.

## What's new in 0.13.0
- The instruction step of `/calibrate` now uses one writing request with several rules that code checks (kinds taken from IFEval), and names the rules that were broken. Results are usually lower than with 0.12.0; run `/calibrate full` again. It still only approximates real work.

## What's new in 0.12.0
- `/calibrate` also measures how many instructions the model follows in one message (run it again once).
- A prompt with a longer list is split to that size. Text before and after the list goes with every part. You approve all parts at once or one by one. `/split off` disables it. Prose without a list is not split yet.
- Several models: keep only the main `.gguf` directly in `models/`; put helper models in `models/helpers/<role>/` (not used by the app yet).

## What's new in 0.11.0
- Fixed-rule gatekeeper strips terminal controls from tool results, omits binary output, validates tool arguments before approval, and redacts common secrets in messages sent to online profiles. Redaction applies only to outgoing requests; stored history and files are unchanged.

## What's new in 0.10.0
- **Managed engine:** put `llama-server` (with its DLLs) in `engine/` and one `.gguf` in `models/` next to LocalPilot; it starts the server itself. With several models set `server_model`. Server output goes to `localpilot-data/server.log`.
- **`/cpu quiet|balanced|full`:** threads, priority and polling of that server. The values are starting guesses, not measured.
- **`/calibrate`:** tries growing inputs and outputs and saves the sizes per model. The output test is counting, which is easier than real work.
- **Long tool output** keeps its start and end.
- Scrollback: mouse wheel and Ctrl+Up/Down; new output no longer moves a scrolled view. F2 turns the mouse off for text selection (or Shift-drag).

## What's new in 0.9.1
- Continued answers drop the empty `<think></think>` block some templates add.
- `/think` notes that models which ignore it need llama-server started with `--reasoning off`.

## What's new in 0.9.0
- **Tab completion** for commands, their options, skills, profiles and paths.
- **`/compact`:** the model writes a structured summary that replaces the old context; the summary is kept as a note and the full history stays searchable. `/compact auto on` does it when the context is nearly full (off by default: it costs one extra request).
- **`/continue`:** resume an answer that stopped early or was cancelled.

## What's new in 0.8.0
- **Memory levels:** `/memory global|project|session add <text>`; `AGENTS.md` in the working directory is read too.
- **Notes:** `/note add <summary>` keeps the last reply; only the summary is sent, the model expands it with the `recall` tool. `recall` can also search earlier messages that were compacted away. Common secret shapes are masked (not a full scanner).
- **Partial answers:** replies arrive in parts of 1500 tokens with a checkpoint and continue from the cut (`/partial`). This does not by itself reduce hallucination.
- **Rollback:** `/rollback [n]` restores files written by the agent's write tool (not by PowerShell).
- **Thinking:** `/think auto|on|off` (local servers, only if the model template supports it).
- **Benchmark:** `/bench` runs five fixed tasks and appends to `localpilot-data/bench.csv`; `/bench make <dir>` and `/bench check <dir>` grade other harnesses on the same tasks.

## What's new in 0.7.0

- Full scrollback; multi-line input (Alt+Enter, or paste); `/paste <file> [instruction]` and oversized messages are sent in parts.
- Token statistics after each reply and `/stats`.
- Loop control: repeated text is cut off, a third identical tool call is not run, optional `repeat_penalty` / `dry_multiplier`, `/task` pins the goal.

## What's new in 0.6.0

- **Skills:** `skills/<category>/<name>/SKILL.md` ([Agent Skills](https://agentskills.io/specification) format). `/skills [category]`, `/skill load|unload|default <name>`, `/use a,b <message>`. The bundled skills are original short texts; several topics follow [obra/superpowers](https://github.com/obra/superpowers).
- **Model profiles:** `[profiles.<name>]` in `localpilot.toml`, `/model <name>`. Online profiles need HTTPS, an API key in an environment variable, and a confirmation; there is no automatic fallback, and each start is local. Everything in the conversation is sent to the provider.

## What's new in 0.5.0

- Colors per message type (you, assistant, tools, output, errors, approvals, commands) and a READY / WORKING / YOUR APPROVAL badge with elapsed time.
- Line editing (arrows, Ctrl-arrows, Home/End, Delete), Up/Down history, Ctrl-End jumps to latest output.
- `/exit`, `/shutdown`, `/delete`, `/undo`, `/workdir`, `/allow`, `/disallow`, `/tools`, `/perm`, `/memory`, `/skill(s)`; `/help` lists all.
- `workspace_write` and PowerShell now ask by default.
- Files of any size are read in 8000-byte chunks; listings show sizes.
- PowerShell now starts in the working directory; the model is told its absolute path.
- Memory: `localpilot-data/memory.md`. Skills: `localpilot-data/skills/<name>.md`.

Build: GitHub Actions (`.github/workflows/build.yml`) tests and builds the Windows exe; download it from the run's artifacts.

## What's new in 0.4.0

- **Streaming:** SSE token streaming; the TUI keeps redrawing and accepts typing/scroll during generation and during command runs. Ctrl-C cancels a generation (partial text is kept). Transcript now follows the bottom; PgUp/PgDn/End scroll.
- **Context budgeting/compaction:** window size from `context_tokens` or llama-server `/props` (else 4096 with a warning). Each request is trimmed to fit: old tool output/args are shortened, then whole oldest turns are replaced by a lossy summary folded into the system message. Tool-call/result pairs are never split. Stored history is never modified. Token counts are estimates (3 chars/token, calibrated from server `usage` when reported).
- **Process-tree cancellation:** commands run in a Job Object (Windows) / process group (Unix) via `command-group`; Ctrl-C, timeout and command end terminate the whole tree. Background processes left attached to a command are terminated when it ends.
- **Sessions:** `/sessions`, `/resume <n|id>`, `/title`, `/export [md|json] [n|id]`, `/backup [path]`. Startup recovery: integrity check, runs interrupted by a crash marked `interrupted`, dangling tool calls repaired. 0.3.0 databases migrate automatically.
- **Dynamic tool exposure:** only relevant tool groups (read/write/shell) are sent, chosen by keywords in your message; the model can call `enable_tools` to add more. Sticky until `/clear`, `/new`, `/resume`. `tool_exposure = "all"` restores 0.3.0 behaviour.
- Control characters/ANSI in output are stripped before display. A broken `localpilot.toml` now produces a visible warning instead of silent defaults.

## User-visible command execution

A PowerShell tool call follows this sequence:

1. LocalPilot prints the exact command in a clearly marked block.
2. The user approves with `Y` or denies with `N`/Esc. Denied commands are never launched.
3. During execution, output is displayed with `[stdout]` and `[stderr]` prefixes.
4. On completion, LocalPilot displays the exit code and elapsed time, stores the execution record, and sends the captured result back to the model.
5. Ctrl-C during execution requests termination of the managed PowerShell child process.

Output capture is bounded (64 KiB combined per tool call) to avoid unbounded memory growth. Output beyond the cap is discarded after the cap is reached and a notice is shown. The UI transcript retains a bounded recent window; SQLite stores the captured output for tool executions.

## Build and run

1. Build using `LocalPilot-0.4.0-Windows-Build.ipynb` in Google Colab, or build natively with Rust on Windows.
2. Extract the release archive to a user-writable directory.
3. Edit `localpilot.toml`.
4. Either start `llama-server.exe` separately or configure `server_command` and `server_args` for on-demand startup.
5. Run `localpilot.exe` from Windows Terminal or Command Prompt.

Example external server command:

```powershell
llama-server.exe -m C:\models\your-model.gguf -c 4096 -t 4 --host 127.0.0.1 --port 8080
```

Example managed server configuration is included as comments in `localpilot.toml`. The API endpoint must be the base `/v1` URL; LocalPilot checks `/v1/models` for readiness.

## Keys and commands

- Enter: send message
- Esc: clear the input line (when not awaiting approval)
- Ctrl-C: quit; while a command is running, request child-process cancellation
- `/help` lists all commands; session commands are above
- `/new`: create a new persistent conversation session
- `/clear`: clear the current model context; prior messages remain in SQLite
- `Y`: approve the exact displayed PowerShell command
- `N` or Esc: deny the command

## Storage

Default database: `localpilot-data/localpilot.sqlite3` (relative to the working directory). SQLite is embedded in the executable; there is no database server. The database uses WAL mode. Back up the database after exiting LocalPilot, and preserve any `-wal`/`-shm` files if copying while the program is running. The database may contain sensitive prompts, source snippets, commands, and command output; protect it accordingly.

## Important security limitations

- Approval is not a sandbox. An approved PowerShell command can do anything permitted to the Windows account running LocalPilot. Run as a standard, non-Administrator user.
- Keep the llama.cpp API bound to `127.0.0.1`; do not expose it to an untrusted network.
- Workspace path checks are defense-in-depth, not a hardened filesystem sandbox. Avoid concurrent untrusted processes modifying workspace paths or symlinks.
- A command can have side effects before it is cancelled or times out. Review it before approval.
- The managed server is launched with the current user's privileges. Do not configure it to run elevated.
- Tool calling depends on the model's chat template and tool-use training. Some GGUF models may ignore tool instructions or return malformed tool calls.

## Current limitations

- Estimated token counts can be off; if the server rejects a prompt, lower `context_tokens`.
- `/props` n_ctx may be the total (not per-slot) window when llama-server runs multiple slots; override with `context_tokens`.
- PowerShell runs non-interactively with stdin closed. Interactive terminal applications are not yet supported; ConPTY support is a future feature.
- Command output capture is capped at 64 KiB combined per invocation.
- Verified on Linux only (18 unit tests incl. process-tree kill, plus a mock-server TUI smoke test). The Windows Job Object path and PowerShell execution are NOT tested. The Colab notebook performs a cross-build; a real Windows smoke test is still required.
