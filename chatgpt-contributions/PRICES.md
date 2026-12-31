# PRICES.md — upstream evidence and implementation economics

## One-page decision summary

**Prioritize deterministic loss-prevention and verification before adding model tiers.** The strongest value-to-size candidates are #3 output integrity, #2 stale-write prevention, #1 exact edits, #8 bounded tool-call repair, #15 completion verification, and #9 stall detection. Treat #13 command authorization and #14 untrusted tool output as release gates wherever LocalPilot can perform mutations. A Plan mode (#4) is not a security boundary unless every effectful execution path enforces it.

The inventory contains **185 source-backed records across 60 projects**, covering the 18 original backlog items plus one additional recurring category (#19). There are **66 PRs with verified GitHub metadata**: 41 merged and 25 open or closed-unmerged. PR size statistics below include every PR with verified metadata, including failed/unmerged attempts; merge-time statistics include only merged PRs with both timestamps. This is an evidence sample, not a census of all upstream work or an estimate of LocalPilot implementation cost.

| Item | Projects | Records | PRs with metadata (merged / total) | Files changed: median [range] | Lines added: median [range] | Lines removed: median [range] | Days open→merge: median [range] (n) | Explicit follow-up refs |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 Exact edits | 8 | 10 | 1 / 3 | 5 [4–10] | 188 [87–320] | 24 [14–32] | 0.316 [0.316–0.316] (1) | 0 / 10 |
| 2 Read-before-overwrite | 10 | 14 | 3 / 4 | 5 [1–19] | 455 [73–1,759] | 33.5 [0–127] | 0.491 [0.007–19.515] (3) | 1 / 14 |
| 3 Command-output integrity | 5 | 8 | 0 / 1 | 3 [3–3] | 55 [55–55] | 1 [1–1] | — (0) | 1 / 8 |
| 4 Plan and approval | 3 | 7 | 2 / 2 | 18.5 [7–30] | 701.5 [81–1,322] | 1,501 [11–2,991] | 1.089 [0.612–1.566] (2) | 2 / 7 |
| 5 Inter-part message protocol | 9 | 14 | 2 / 4 | 8.5 [3–17] | 725 [252–1,541] | 66 [4–372] | 1.242 [1.128–1.356] (2) | 1 / 14 |
| 6 Tiny tool-calling model | 7 | 11 | 1 / 2 | 14 [2–26] | 692.5 [70–1,315] | 204.5 [0–409] | 10.612 [10.612–10.612] (1) | 0 / 11 |
| 7 Small trained classifiers | 7 | 9 | 3 / 4 | 28 [4–184] | 1,998 [175–29,017] | 63.5 [15–3,138] | 2.115 [0.679–5.166] (3) | 3 / 9 |
| 8 Tool-call repair/retry | 8 | 14 | 0 / 3 | 5 [2–8] | 184 [103–353] | 8 [0–61] | — (0) | 1 / 14 |
| 9 Loop/stall detection | 5 | 7 | 1 / 2 | 6 [5–7] | 437 [312–562] | 22.5 [2–43] | 0.939 [0.939–0.939] (1) | 0 / 7 |
| 10 Repository map/search | 4 | 5 | 1 / 2 | 7 [1–13] | 222 [1–443] | 87 [1–173] | 0.766 [0.766–0.766] (1) | 0 / 5 |
| 11 Context compaction fidelity | 8 | 10 | 2 / 2 | 8.5 [7–10] | 346 [20–672] | 37 [14–60] | 0.285 [0.217–0.353] (2) | 1 / 10 |
| 12 Prompt-cache reuse | 5 | 9 | 4 / 5 | 17 [4–141] | 356 [150–9,522] | 42 [2–530] | 0.347 [0.055–2.129] (4) | 0 / 9 |
| 13 Command risk/approval fatigue | 7 | 10 | 3 / 4 | 7.5 [2–34] | 596 [55–3,778] | 31.5 [0–281] | 0.023 [0.021–1.064] (3) | 0 / 10 |
| 14 Prompt injection from tool output | 5 | 5 | 1 / 4 | 7 [2–11] | 550.5 [71–2,259] | 17.5 [9–33] | 0.444 [0.444–0.444] (1) | 0 / 5 |
| 15 Verify completion claims | 10 | 11 | 4 / 4 | 10.5 [4–27] | 1,512 [64–2,649] | 25 [8–163] | 0.091 [0.071–1.304] (4) | 1 / 11 |
| 16 Multiple models on weak hardware | 4 | 7 | 2 / 2 | 17 [14–20] | 434.5 [315–554] | 150.5 [94–207] | 62.183 [0.100–124.266] (2) | 0 / 7 |
| 17 Windows shell/path behavior | 11 | 15 | 8 / 12 | 3 [1–17] | 162.5 [33–944] | 6.5 [0–93] | 1.676 [0.022–24.682] (8) | 3 / 15 |
| 18 Session resume/recovery | 8 | 12 | 3 / 5 | 10 [2–34] | 236 [44–1,290] | 51 [2–416] | 0.791 [0.311–0.932] (3) | 0 / 12 |
| 19 Async lifecycle/delivery (added) | 4 | 7 | 0 / 1 | 5 [5–5] | 429 [429–429] | 42 [42–42] | — (0) | 0 / 7 |

**Interpretation.** “Explicit follow-up refs” counts rows with a populated follow-up field. It is a lower-bound documentation signal, **not** a measured share of fixes that required follow-up patches: issue histories do not consistently identify follow-up PRs, and a referenced follow-up is not necessarily merged. The actual follow-up-fix share is therefore **unverified**.

## Measurement method and limitations

- Project counts are distinct project names represented under each item in `findings.csv`; they do not estimate prevalence across the ecosystem.
- A record is a source-backed issue, PR, release/changelog entry or postmortem finding. Multiple records can concern one incident when they document different failure modes or distinct repair attempts. The 185 rows are not 185 statistically independent incidents.
- PR files/additions/deletions come from GitHub pull-request metadata. The CSV leaves numeric cells blank when no corresponding PR metadata was verified. A PR can be open or closed-unmerged and still have a verifiable diff size.
- Days open-to-merge is calculated as `merged_at - created_at` from the PR timestamps. It is blank for open or closed-unmerged PRs. It measures elapsed calendar time, not engineering effort.
- The item medians and ranges are based only on the PRs shown in the denominator. They are not representative estimates of typical upstream work. Some samples are very small; item #7 includes a 184-file tuning PR, and item #16 contains only two PRs with widely different merge intervals.
- A blank status means the source material did not establish one of the requested lifecycle states. “Fixed” means a merged/released change or upstream-confirmed resolution; it does not prove the issue cannot recur. “Abandoned” means the linked PR closed without merge. Follow-up IDs are retained as references, not interpreted as proof of successful remediation.

## Item-by-item failure modes and LocalPilot comparison

### 1. Exact-text edit tool — 8 projects

Failures include zero-byte deletion rejection, whitespace/line-ending mismatches, ambiguous matches, formatter changes between read and write, no-op writes reported as success, and fuzzy fallbacks that modify the wrong occurrence. LocalPilot's exact-text direction is aligned with upstream lessons. The important boundary is to reject ambiguity and stale preconditions rather than silently fall back to whole-file replacement. Include no-op, CRLF, indentation-only, duplicate-anchor and concurrent-edit tests.

### 2. Refuse overwriting an unread file — 10 projects

Prior-read guards fail when partial reads are confused with binary files, paths differ only in normalization, timestamps are unreliable, editors lag behind disk, or two writers pass a check concurrently. LocalPilot's read-before-overwrite rule is directionally correct. A robust version needs a content/version receipt and a serialized check-plus-write operation; timestamp-only checks and path-string identity are insufficient. New-file creation must remain distinct from overwriting an existing file.

### 3. Long command output loses its end — 5 projects

Several systems bound what the model sees but not what the process captures; others truncate the tail, lose spill-file paths during compaction, or mark output complete before the stream consumer drains. LocalPilot should bound capture and storage, preserve both a useful head and tail, retain exit status and byte/line counts, and expose a durable artifact pointer. A preview limit alone is not a memory or integrity limit.

### 4. Main model plans; user approves — 3 projects

Plan-mode indicators and model-written reminders do not enforce read-only execution. Shell, MCP and external effects can bypass an edit-only restriction; mode transitions can also happen without user consent. LocalPilot's intended separation is aligned only if SG enforces the approved mode at every mutation boundary. Plan approval must be a state transition owned by the user, not an inference from model output.

### 5. Message protocol between parts — 9 projects

Provider adapters and agent loops lose tool results, reorder events, replay approvals, or serialize orphaned tool calls into invalid history. LocalPilot's versioned evidence envelopes and SG validation provide a useful base, but the runtime protocol still needs stable call IDs, typed terminal outcomes, explicit denial/cancellation, idempotent event application and validation before provider serialization. Do not claim exactly-once external effects; persist an “outcome unknown” state when a process may have acted before a crash.

### 6. Tiny tool-calling model — 7 projects

Small models and local backends often emit call-shaped prose, empty turns, or incompatible templates; parser detection can be wrong even when the checkpoint supports calls. A dedicated small caller is not automatically a win. LocalPilot should first benchmark the primary model plus its harness, then compare a tiny caller on valid-call rate, false dispatches, retries, latency and total resident memory. A sequential single-resident design is safer than assuming two models can coexist.

### 7. Load small trained classifiers — 7 projects

Guardrail classifiers can block benign commands, miss risky actions, or change behavior after prompt/tuning changes. llama.cpp's dedicated decision-model path shows that a typed interface is possible, but the large tuning PR in this sample also shows that model loading is not the whole task. Use a fixed test set, measure false positives and false negatives, run shadow-only first, and never grant a classifier permission authority. SG remains authoritative.

### 8. Repair or retry bad tool calls — 8 projects

Failures include truncated streaming arguments, stringified batches, wrong parser/template selection, misleading error messages and retrying the same malformed payload until a loop guard stops the turn. LocalPilot should distinguish transport truncation, parse errors, schema errors and unknown tool names. Repair must be deterministic where possible, retry budgets small, and retry context must not contain malformed protocol history. Never automatically replay a write whose external outcome is uncertain.

### 9. Loop and stall detection — 5 projects

Identical tool calls, alternating failure cycles, duplicate queued prompts and successful but unproductive reads all consume context without progress. A repeated-string detector is too narrow. Track tool/argument/result fingerprints, short cycles, state changes and no-progress intervals; retain hard time/token/tool budgets as independent limits. Reset per-turn guard state only at a real lifecycle boundary.

### 10. Repository map and text search — 4 projects

Search fails through path-separator parsing, missing packaged binaries, clipped matches and confusion between literal search and semantic relevance. LocalPilot's deterministic Tier 0 search-first plan is the safer starting point. Normalize paths at one boundary, make results pageable and recoverable, and preserve literal search. Add a bounded repository map only after recall, latency and memory measurements show a gain.

### 11. Context compaction loses facts or rules — 8 projects

Compaction can omit the active task, completed tool results, user constraints, earlier errors or artifact references; repeated compaction can remove more than the first pass. LocalPilot should pin rules, current task/step, pending approvals and evidence pointers as structured state outside prose summaries. Preserve searchable source history and validate the exact projected context before sending it.

### 12. Prompt-cache reuse — 5 projects

Cache misses arise from timestamped or reordered prefixes, compaction replay differences, unstable system context and RAM accounting that ignores cache residency. LocalPilot should keep stable prefixes byte-identical where practical, but measure actual cache hits, prefill time, memory peaks and eviction. A cache that pages out model weights is a net loss on constrained hardware.

### 13. Command risk and approval fatigue — 7 projects

Evidence shows repeated prompts, overbroad standing grants, approval dialogs stealing focus, incorrect command classification and project-supplied executor definitions launching before confirmation. It does **not** quantify a general approval-fatigue rate. LocalPilot should make approvals exact-operation and scope-bound, distinguish read-only/write/unknown, and require explicit consent for irreversible effects. Approval reuse must be visible, narrow and revocable.

### 14. Prompt injection from tool output — 5 projects

Tool text, remote tool descriptions and workspace content can be mistaken for trusted instructions. Prompt wrappers help only if applied consistently; a prompt-level scanner that never merged is not a deployed defense. LocalPilot's SG-owned trust boundary is the right direction: preserve provenance, treat all tool output as data, and enforce permissions outside the model. DG must never turn suspicious text into authorization.

### 15. Verifying “done” claims — 10 projects

Agents can report success when no file changed, a test was stubbed or approval-gated, a baseline check was already green, or deployment metadata is still missing. LocalPilot should verify the requested artifact and relevant test results against the final working tree after the last mutation. Distinguish attempted, executed, passed and independently verified; say “unverified” when no appropriate check ran.

### 16. Several models on a weak PC — 4 projects

Runtime reports show paging, double buffering, cache growth and slowdowns when memory headroom is misjudged. File size alone does not predict resident working set. LocalPilot should begin with one resident model and measure model weights, KV/cache, transient buffers, host page cache and swap under sustained load. Only add concurrent residency if measured benefit exceeds the memory and latency penalty.

### 17. Windows shell and path problems — 11 projects

Failures include PowerShell 5.1 versus 7 quoting differences, nested interpolation, WSL/host shell selection, native exit-code handling, stderr redirection, PTY launch errors and path normalization. LocalPilot needs native Windows tests for each supported execution host and shell. Select the shell from the execution environment, pass argument vectors without unnecessary shell re-parsing, and test actual destructive targets.

### 18. Session resume and recovery — 8 projects

Recovery can replay oversized transcripts, omit the current task or completed tool results, duplicate side effects, lose transcript links, or resume in a different working directory. LocalPilot's resumable ledger is aligned with the evidence. Persist per-call receipts and distinguish succeeded, failed, cancelled and unknown outcomes; restore working-directory identity and bound replay independently of native session support.

### 19. Async lifecycle, cancellation and delivery integrity — 4 projects (added)

Several projects report stale callbacks after session disposal, background work completing into a replacement session, partial tool output disappearing on interruption, and recovery prompts growing past process-argument limits. This category is not in the original 18-item backlog. Give every background job and tool execution an owning session/generation ID; cancel or quarantine late events, persist partial output with a terminal state, and bound cross-process/transport payloads. Keep process exit, UI disposal and durable result commit as separate states.

## Value-versus-size ranking

This is a qualitative engineering order based on risk reduction and the likely scope of a first useful implementation. **Upstream PR size is not LocalPilot implementation cost.** Different languages, architecture, existing abstractions, tests, compatibility targets and security requirements make direct conversion invalid. No hours or effort estimates are inferred from line counts.

| Rank | Item | Value/size rationale | First bounded deliverable |
|---:|---|---|---|
| 1 | #3 Output integrity | Prevents false conclusions from missing diagnostics; narrow deterministic fix. | Bounded capture; head/tail preview; durable spill file; exit/truncation metadata. |
| 2 | #2 Read-before-overwrite | Prevents silent user-data loss; can be enforced deterministically. | Fresh read receipt plus serialized version check and write. |
| 3 | #1 Exact edits | Prevents broad accidental replacement; small interface and test surface. | Unique literal match; explicit no-op; no overwrite fallback. |
| 4 | #8 Tool-call repair | Prevents malformed-call loops; bounded validation and retry. | Typed parse/schema errors and a small retry budget. |
| 5 | #15 Completion verification | Stops false success reports; can start with filesystem/test evidence. | Verify artifact and last relevant test against final tree. |
| 6 | #17 Windows behavior | High compatibility value; requires platform-specific fixtures and CI. | Native shell/path/argv/exit-code test matrix. |
| 7 | #9 Stall detection | Avoids wasted turns and context exhaustion. | Repeated-outcome and no-progress guard with resumable reason. |
| 8 | #13 Command review | High security value; must be exact and low-friction. | Read-only/write/unknown classification; exact-operation consent. |
| 9 | #14 Untrusted output | High security value; needs provenance across the whole pipeline. | Preserve untrusted-source labels and enforce policy outside the model. |
| 10 | #4 Plan approval | Important when mutation tools exist; policy must cover all effectful paths. | Read-only phase and user-approved transition enforced by SG. |
| 11 | #18 Recovery | Prevents duplicate or lost work; depends on durable call receipts. | Resume from ledger without replaying unknown side effects. |
| 12 | #11 Compaction | Important for long tasks; needs structured pinned state and replay tests. | Pin rules/current task and retain retrievable evidence pointers. |
| 13 | #5 Protocol | Foundational but broader; do not build a multi-agent protocol prematurely. | Versioned call/result records with stable IDs and idempotent handling. |
| 14 | #10 Search/map | Deterministic search is cheap; repository map needs measured value. | Reliable literal search and pagination before map generation. |
| 15 | #12 Cache reuse | Performance benefit depends on backend and memory pressure. | Measure prefix hits, prefill, eviction and peak resident memory. |
| 16 | #16 Weak-PC routing | Avoids paging but multi-model orchestration adds complexity. | Single-resident switching benchmark before parallel residency. |
| 17 | #7 Classifiers | Potentially useful but calibration and maintenance are substantial. | Existing typed endpoint in shadow mode; no action authority. |
| 18 | #6 Tiny caller | Tool-call reliability is model/template-specific and may add switching cost. | Compare against primary-model baseline on representative local tasks. |
| 19 | #19 Lifecycle/delivery | Broad reliability category; start with ownership and durable partial results. | Session generation IDs and cancellation-safe result receipts. |

## Source and scope notes

The row-level issue/PR/release/postmortem links and all available PR measurements are in `findings.csv`. The inventory prioritizes the named agent and runtime projects and includes additional projects where directly relevant evidence was found. README-only material was excluded. Claims from issue reporters are treated as reported observations unless the linked PR, release or postmortem independently establishes a change. No repository-wide prevalence claim is made.
