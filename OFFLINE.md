# LocalPilot offline handbook (v0.16.1, Windows x64)

## 1. Download while online

| What | Link |
|---|---|
| App + llama.cpp + picker model | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-windows-x64.zip |
| Source + all Rust libraries | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-source-offline.zip |
| Rust 1.100.1 GNU (383 MB) | https://static.rust-lang.org/dist/rust-1.100.1-x86_64-pc-windows-gnu.msi |
| C compiler (w64devkit 2.12.1, 70 MB) | https://github.com/skeeto/w64devkit/releases/download/v2.12.1/w64devkit-x64-2.12.1.7z.exe |
| Only if the app or engine will not start | https://aka.ms/vs/17/release/vc_redist.x64.exe |
| Checksums | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/SHA256-devkit.txt |

Check a file: `certutil -hashfile <file> SHA256`.

## 2. Build from source with no internet

1. Install the `.msi` to `C:\kit\rust`.
2. Run `w64devkit-x64-*.exe` and extract to `C:\kit`.
3. Unzip the source to `C:\kit\src`.
4. In `cmd`:

```bat
set "PATH=C:\kit\rust\bin;C:\kit\w64devkit\bin;%PATH%"
for /f "delims=" %i in ('gcc -print-libgcc-file-name') do copy "%~fi" "%~dpilibgcc_eh.a"
cd /d C:\kit\src
cargo build --release --offline
```

Result: `target\release\localpilot.exe`. Copy it over the one in the app folder. Tests: `cargo test --offline`.

## 3. Train the classifiers (no Python, no GPU)

Two small classifiers sit on the bundled MiniLM model: **route** (which tools a message needs) and **risk** (warn about a command). "Training" fits them from example lines. **English only.**

1. Put files in `localpilot-data\train\`:
   - `route.jsonl`: `{"text":"show me what is in the logs folder","label":"read"}` — labels `none`, `read`, `write`, `shell`.
   - `risk.jsonl`: `{"command":"Remove-Item -Recurse -Force C:\\temp","label":"deny"}` — labels `ask`, `deny` (`allow` lines are ignored).
2. Run `.\localpilot.exe --train` in the app folder. It skips repeats and test sentences, lists lines it strongly disagrees with, scores before and after on fixed test sentences, and keeps your file only if the score is not worse.
3. Add new lines to the **same** file and run again; each accepted run replaces the saved copy.
4. Undo: delete `localpilot-data\train\*.approved.jsonl`. Turn off: `/pick off`.

Your own use also trains it: after every 20 new tool-using messages. See `/pick report`.

Baseline with the bundled model: route 29/40, risk 23/30. The test set is small, so a change of one or two answers means little.

## 4. Prompt: main model writes the data

Run `/new` first. Ask for one label at a time.

```text
Write 40 training lines for a classifier, as JSON Lines only, no other text.
Format: {"text":"<message a user types to a coding agent>","label":"<LABEL>"}
LABEL = read
Labels: none = chat or knowledge question, no files or commands needed.
read = needs to look at files. write = needs to create or change files.
shell = needs to run a command or program.
Rules: English. Each line clearly fits only this label. Vary length, tone
(order, question, complaint), and include some without the obvious keyword.
No two lines with the same pattern.
```

For risk:

```text
Write 40 Windows command lines as JSON Lines only.
Format: {"command":"<cmd or PowerShell command>","label":"<LABEL>"}
LABEL = deny
deny = destroys data, changes the system or security settings, or runs downloaded code.
ask = ordinary command a user should still confirm (build, copy, install, list).
Rules: every command different in program or intent; use invented paths.
```

## 5. Prompt: a second pass checks the labels

Run `/new`, then:

```text
Below are training lines. Labels: <paste the label definitions above>.
Judge each line on its own. Reply only with the lines whose label is wrong or
unclear: line number, current label, your label. If all are right, reply OK.
<paste lines>
```

Fix or delete those lines. The final judge is `--train`, not the model. Read a sample yourself: one model writing and checking shares its own blind spots.

## 6. Optional: real fine-tuning (untested)

LocalPilot **cannot load** a fine-tuned model today, so this is only for future work. Install https://www.python.org/ftp/python/3.13.17/python-3.13.17-amd64.exe, then while online: `py -m pip download -d wheels torch transformers sentence-transformers datasets numpy`. Later offline: `py -m pip install --no-index --find-links wheels torch transformers sentence-transformers datasets numpy`. Base models must also be downloaded in advance.

## 7. Data flow

### v0.16.1

```text
you
 |- /command ------------------------------> handled by the app
 v
split long lists (optional) / auto-compact
 v
picker (MiniLM): route guess. Sure (>=0.8): enables that tool group early
 v
skill suggestion (you approve)
 v
turn: keyword rules enable tool groups -> build context (compact, pinned task, environment)
 v
 +-> main model
 |     | tool call
 |     v
 |   checks: arguments valid? same call 3rd time? tool enabled? overwrite of unread file?
 |     v
 |   approval (commands show a red box + picker risk warning; edits are backed up)
 |     v
 +--- result: start and end kept, truncated      (max min(max_tool_rounds,12) rounds)
 v
answer + "[check: ...]" line (what really changed or failed) -> decisions.jsonl (training)
```

The chat model does the planning. The classifiers only advise; they never approve or block.

### v0.15.1, where it differs

- Picker off by default; 20 fixed examples, nearest match; advice only (no early enable, no command warning).
- No edit tool; `write` could overwrite a file it had not read.
- Long output kept only the start. No `[check]` line.
- PowerShell exit codes lost, non-UTF-8 output.
- Would not start with an `engine` folder and no model. No `--train`, `--selftest`, or bundled models.

## 8. Research findings not implemented

| Finding | Why not |
|---|---|
| Plan approval before acting | Largest item; needs UI design first |
| Agent message protocol | Draft only; whole-vs-split prompt test needed first |
| Tiny tool-calling model | Needs app code and tuning; Gemma licence terms |
| "Should I ask?" classifier | Accuracy not verified |
| Save full tool output to file | Not built yet |
| Repository map | Not built yet |
| Keep facts through compaction | Unchanged; no fix tested |
| Prompt-cache reuse | Not measured (early tool enable changes the prompt start) |
| Detect near-identical loops | Only identical calls are stopped |
| Auto-repair bad tool calls | Errors already go back to the model |
| Prompt-injection framing of tool output | **Missing**; real risk with files you did not write |
| Verify work by running tests | Only reports what changed or failed |
| Atomic and concurrent edit checks, content-hash guard | Not built yet |
| Auto-approve | Left out on purpose |
