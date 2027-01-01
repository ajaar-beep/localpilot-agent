# LocalPilot

LocalPilot is a Rust terminal agent for OpenAI-compatible chat-completions endpoints. It can inspect and edit a workspace, run approved commands, manage sessions and notes, and load optional skills.

## Download

Get a release from [GitHub Releases](https://github.com/ajaar-beep/localpilot-agent/releases):

- Windows x64: `LocalPilot-windows-x64.zip`
- Linux x64: `LocalPilot-linux-x64.tar.gz`
- OpenBSD x64: `LocalPilot-openbsd-x64.tar.gz`

Extract the archive into a new folder. It includes `localpilot.toml`.

## Quick start — Windows

1. Install a compatible [llama.cpp](https://github.com/ggml-org/llama.cpp) build and keep your GGUF model file locally.
2. In a PowerShell window, start the OpenAI-compatible server:

   ```powershell
   llama-server.exe -m "C:\models\your-model.gguf" -c 4096 -t 4 --host 127.0.0.1 --port 8080
   ```

3. In a second PowerShell window, change to the extracted LocalPilot folder and run:

   ```powershell
   .\localpilot.exe
   ```

The default configuration uses `http://127.0.0.1:8080/v1`, model name `local-model`, and workspace directory `workspace`. LocalPilot creates the workspace directory when needed. Use a model and chat template that support tool calls; tool-call quality depends on the model and server configuration.

### Optional managed server

To let LocalPilot start llama-server when the configured endpoint is not already healthy, set these values in `localpilot.toml`:

```toml
server_command = "C:\\llama.cpp\\llama-server.exe"
server_args = ["-m", "C:\\models\\your-model.gguf", "-c", "4096", "-t", "4", "--host", "127.0.0.1", "--port", "8080"]
```

Keep the server port consistent with `endpoint`. Leave `server_command` unset when starting the server yourself.

## Commands

| Command | Purpose |
|---|---|
| `/help` | Show command help. |
| `/paste <file> [instruction]` | Send a large file in parts. |
| `/stats` | Show request and token totals since launch. |
| `/task [text\|clear]` | Pin or clear the current task. |
| `/exit`, `/quit` | Leave LocalPilot. |
| `/shutdown` | Stop the managed server; on Windows, a local external server can also be stopped after confirmation. |
| `/new`, `/clear` | Start a new persistent session; clear the model context while retaining archived history. |
| `/sessions`, `/resume <n\|id>`, `/title <text>` | List, resume, or rename sessions. |
| `/delete <n\|id>` | Permanently delete a session after confirmation. |
| `/undo [n]` | Remove recent prompts/replies. It does not undo file or command changes. |
| `/export [md\|json] [n\|id]`, `/backup [path]` | Export a session or back up the SQLite database. |
| `/workdir [path]` | Show or change the workspace directory. |
| `/allow <dir>`, `/disallow <dir>` | Add or remove an extra directory available to file tools. |
| `/tools` | List tools and their permission settings. |
| `/perm <tool\|read\|write\|shell> <allow\|ask\|deny>` | Set a tool or group permission. Allowing shell execution without asking requires an additional confirmation. |
| `/memory [global\|project\|session] [add <text>\|del <n>]` | View or edit scoped memory. |
| `/note add [global\|project\|session] <summary>`, `/notes`, `/note show\|del <id>` | Save the last assistant reply as a note, list notes, show or delete one. |
| `/rollback [n]` | Restore recent files written by the agent. PowerShell changes are not covered. |
| `/partial [tokens\|off]`, `/think [auto\|on\|off]` | Set answer-part size or local-server thinking mode. |
| `/bench`, `/bench make <dir>`, `/bench check <dir>` | Create or check LocalPilot task fixtures. |
| `/cpu [quiet\|balanced\|full\|default]` | Set CPU use for a server LocalPilot starts. |
| `/calibrate [full\|official] [redo]`, `/calibrate <ifeval\|rules\|input\|vars\|bfcl\|tools\|rewrite\|basic>` | Calibrate the loaded model, or run one calibration part. |
| `/split on\|off` | Split long enumerated requests into calibrated parts. |
| `/pick on\|off\|report` | Enable, disable, or inspect embedding-picker suggestions. |
| `/record on\|off` | Enable or stop local yes/no decision recording; recording is on by default. |
| `/compact`, `/compact auto on\|off` | Compact old context or toggle automatic compaction. |
| `/continue` | Continue an answer that stopped early. |
| `/skills [category]` | List skill categories or skills in one category. |
| `/skill <load\|unload\|default> <name>` | Load, unload, or toggle a default skill. |
| `/use <name,name> <message>` | Use selected skills for one message. |
| `/model [name\|local]` | List or switch model profiles. |

Keyboard: **Alt+Enter** inserts a new line; **Tab** completes slash commands.

## Offline use

The Windows and Linux downloads contain LocalPilot, llama.cpp (`engine/`) and the small picker model (`models/picker/`). Put your chat model (`.gguf`) in `models/` and start LocalPilot; it starts the server itself. If you already run your own server, keep using it. Run `localpilot --selftest` to check the setup without a chat model.

## Picker

A small embedding model (all-MiniLM-L6-v2) with classifiers that LocalPilot trains on your computer the first time they are used. It is on when a model is in `models/picker/`; `/pick off` turns it off.

- **Tool choice:** when it is confident, the matching tools are ready without the model asking for them. Approvals do not change.
- **Command warning:** commands that look destructive or sensitive get a warning at approval. It is a hint; it never marks a command as safe.
- **Skills:** it suggests a skill and you decide.
- **Your own data:** every 20 new messages where tools were used, it retrains with them. The data stays in `localpilot-data/`.

In the self-test (40 tool-choice and 30 command sentences not used for training) it got about 7 of 10 and 8 of 10 right, so treat it as a helper, not a judge.

## Data and privacy

- Sessions, messages, memory, and notes are stored in the local SQLite database at `localpilot-data/localpilot.sqlite3`.
- Decision records are stored locally in `localpilot-data/decisions.jsonl`; `/record off` stops this logging. Recorded text is redacted and clipped.
- The default endpoint is localhost. If you configure a remote endpoint, conversation and tool context is sent to that endpoint. Switching to a non-local named profile asks for confirmation and sends the whole conversation, memory, skills, file contents, and command output to that provider. API keys are read from environment variables.

## Build from source

Install a stable Rust toolchain. From the repository root:

```sh
sh scripts/get-benchmarks.sh benchmarks
cargo test --release
cargo build --release
```

On Windows, run the benchmark script from Git Bash, then run the Cargo commands from PowerShell or Git Bash. The script downloads pinned, unmodified benchmark fixtures; it does not create training data.

## Licence and benchmark credits

LocalPilot is released under the [MIT licence](LICENSE).

The calibration fixtures are sourced unmodified under Apache-2.0:

- [IFEval](https://github.com/google-research/google-research/tree/master/instruction_following_eval) — Google Research.
- [Berkeley Function Calling Leaderboard (BFCL) v4](https://github.com/ShishirPatil/gorilla) — Berkeley.

The script downloads IFEval and selected BFCL v4 fixture subsets (`simple_python`, `multiple`, and `irrelevance`) from pinned upstream commits; it does not download the full BFCL v4 inventory. Source credits are written to `benchmarks/SOURCES.txt`.
