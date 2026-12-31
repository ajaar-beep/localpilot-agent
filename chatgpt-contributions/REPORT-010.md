# TASK-010 completion report

## Scope
Read chatgpt-contributions/BRIEFING.md and TASK-010.md first. Created only:
- chatgpt-contributions/RESEARCH-3.md
- chatgpt-contributions/REPORT-010.md

No application code, configuration, workflow, or dataset files changed. Commits use [skip ci].

## Research performed
- Compared Spool, A2A, MCP, actor/message passing, blackboard, FIPA Contract Net and FIPA-ACL.
- Reviewed multi-agent protocol benchmarks and contrary evidence where collaboration reduced quality or increased reasoning cost.
- Examined MAKER, decomposition/fact-checking evidence, error accumulation, retry/voting trade-offs and the lack of a universal chunk size.
- Compared llama.cpp GBNF/JSON Schema, native tool calling, prompt-only validation and constrained-decoding alternatives.
- Tested all six task hypotheses: token-probability abstention, prefix cache reuse, concurrent CPU contention, approved-step logs, tool-log completion checks and workflow memory.
- Added speculative decoding and context management as related leads, with explicit reasons to defer or constrain them.

## Evidence handling
- Quantitative results are attributed to the study/author or independent evaluator and include the relevant model, hardware, workload/sample and baseline where the source supplied them.
- Protocol specifications are not presented as performance evidence.
- Results from different workloads are not compared as if they were a common benchmark.
- The one-million-step MAKER result is described as one author-reported execution with a supplied strategy, not a general reliability guarantee.
- The Spool protocol source was inspected through a relevant excerpt, not all 505 lines. The classic BB1 Stanford record could not be opened successfully and is not used for performance claims.
- Agent Workflow Memory was available as an abstract in this review; its numeric claims are attributed to the paper, while the later budget-matched comparison was read in full.
- No LocalPilot runtime experiment, llama.cpp inference, Windows benchmark, or hardware contention test was run. All proposed experiments are plans, not measured outcomes.

## Verification and limits
- Research document is under 250 lines.
- Each cited source in the research document is labelled read in full, abstract only, or not opened / partially inspected.
- No benchmark dataset or third-party code was downloaded or added to the repository.
- No tests or CI were run; the task changed documentation only and commits are marked [skip ci].
- No claims are made that any proposed architecture or model has been validated on LocalPilot.

## Main conclusion
Keep one coordinator and a bounded, typed task/evidence ledger. Decompose only at independently verifiable boundaries. Use deterministic SG validation and postcondition checks regardless of model output format. Start serialized; add a tiny model, memory retrieval, protocol adapter or speculative decoding only after a paired experiment shows a net gain under the actual Windows/llama.cpp resource budget.


## Follow-up: when multi-agent systems can outperform
Added an evidence-backed section to RESEARCH-3.md after the initial TASK-010 completion, addressing the user's follow-up question. It covers:
- Breadth-first research with distinct source assignments (Anthropic internal evaluation; caveats on matched budget and missing absolute scores).
- Tasks with genuinely different local observations (MAC Bench; independent attempts versus communication ablation).
- Inputs beyond one context window (Chain of Agents; chained evidence versus naive parallel summaries).
- Heterogeneous planner/executor/verifier roles (AgentCARD; role-order sensitivity and hardware caveats).
- Independent candidate diversity versus debate (Beyond Symmetric Agents; voting, cost and correlation caveats).
- Worker failure tolerance (ScaleMAS; injected failures, with limits on corrupt plausible outputs).
- Competing hypotheses for software debugging (SWE-Debate; ablation, token/cost and contamination caveats).

The added section explicitly distinguishes parallelism from communication, Pass@N from selectable deployed accuracy, and equal-cost from equal-deadline comparisons. It recommends a bounded first LocalPilot experiment using independent read-only evidence tasks or isolated hypotheses, while preserving one SG-owned coordinator.

No application code or runtime behavior changed. No LocalPilot benchmark was run. The added results are literature/benchmark findings, not claims about performance on the user's hardware.
