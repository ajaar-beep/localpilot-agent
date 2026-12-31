# TASK-010: research experiments and ideas, not only projects

Write `chatgpt-contributions/RESEARCH-3.md` and `REPORT-010.md`. Change nothing else; commit with `[skip ci]`. No app code. Public repo: no keys, no personal data.

**Our setup:** one local main model (about 30B, quantized) and tiny CPU models on a weak PC, llama.cpp, Rust app on Windows. Code is the gatekeeper between user, models and tools.

Look beyond repositories: papers, engineering blogs, experiment write-ups, forum and social posts with numbers, and failure reports. Results that argue **against** our ideas matter as much as support.

## Topics
1. **Message protocols between agents.** https://github.com/matt-quant-heads-io/spool (`src/protocol.rs`), A2A, MCP, blackboard and actor designs, contract net, FIPA-ACL, https://arxiv.org/abs/2612.31265. What measurably improved speed or reliability, compared with what?
2. **Our core claim, unproven:** small chunks make the main model more reliable. When does splitting help, when do errors pile up across steps, what chunk size, and what about voting or retries (start with "Solving a million-step LLM task with zero errors")?
3. **Forced output formats** in llama.cpp (GBNF, JSON schema) and alternatives: do they cost accuracy, especially for tiny models?

## Our guesses: test them against evidence
- A tiny model can report "unsure" from token probabilities and hand over.
- Splitting into many steps wastes time unless llama-server reuses the cached prompt. How to keep it reused?
- Running tiny models while the main model generates slows the main model on a weak PC.
- Logs of approved steps can become training data and replay tests.
- Checking "done" claims against the tool log catches false success.
- Successful past plans, retrieved and reused, beat planning from scratch.

## Then go further on your own
Follow related leads you find, for example swarm experiments, memory, model routing or speculative decoding. Say why each matters to us.

## Format
- First page: the 10 most useful findings, ranked, each with link, who measured it, on what hardware and models, and the **smallest experiment** we could run to check it.
- Then details. At most 250 lines in total.
- Open every page you cite. Mark "read in full", "abstract only" or "not opened". Never invent a number.
- List what you rejected, in one line each.

Finish by telling the user "check".
