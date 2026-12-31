# Research 4 — dataflow, retrieval, memory and small-model adaptation

**Scope.** Technical research for LocalPilot's Rust local-agent architecture. This review expands the LoopLM/Engram discussion into six research tracks: replayable dataflow; hybrid retrieval; evidence-preserving context compression; evidence verification; recurrent/state-space/low-bit models and learned memory; and continual adaptation. It distinguishes published results from hypotheses requiring LocalPilot experiments. No application code was changed and no LocalPilot performance measurements were produced.

**Executive recommendation.** Establish replay and provenance with SQLite, FTS5 and one pinned quantized model before adding learned components. The first comparisons should be lexical versus hybrid retrieval, full passages versus source-preserving selection, and deterministic citation checks versus those checks plus a small advisory verifier. Defer differential dataflow, replacement model architectures and weight updates until a measured bottleneck justifies them.

## Authority and data-flow contract

The proposed flow is:

`versioned inputs → Tier-0 ledger and transactions → rebuildable read models → DG retrieval/context selection/generation/verification → typed proposal with source references → SG validation and disposition`

SG remains the sole authority for actions, permissions, approved decisions and authoritative state transitions. DG produces advice only. Retrieved text, learned scores, memories and model outputs cannot grant permissions, turn a proposal into a decision, or reinterpret a denial. Advisory outputs may be durably logged, but must remain in a distinct namespace from approved state.

For replay, recorded model and tool outputs are inputs to the replay, not invitations to call those systems again. A fresh model invocation is a new attempt, even when the same prompt and seed are used. Deterministic reducers can reproduce application state from recorded inputs; they cannot guarantee bitwise-identical inference across hardware, runtimes or model versions.

## 1. Replayable dataflow, incremental views and crash recovery

### Mechanism and placement

Use an append-only logical ledger with monotonic commit order, stable input and attempt IDs, event/schema versions, and references to immutable evidence versions. Record clocks, external responses and other nondeterministic inputs at system boundaries. Apply deterministic reducers to produce current execution state, approved decisions and indexes.

For the simplest design, append the event, advance the projection cursor and update affected rows and FTS indexes in one transaction. A deferred projection needs a durable applied-through sequence, idempotent application and visible lag; every query must identify the revision it reads. Logical snapshots should carry the reducer version and cursor and be checked against a full replay. A SQLite WAL checkpoint moves committed pages; it is not a logical replay snapshot.

For external effects, commit an SG-authorized intent and stable operation key before dispatch, then record the receipt. A crash after the effect but before receipt leaves an **unknown outcome**, not permission to retry blindly. Retry only under a verified sink-deduplication or transactional contract; otherwise reconcile or require review. An outbox alone does not provide exactly-once delivery.

### Evidence and limitations

- [MillWheel, VLDB 2013](https://www.vldb.org/pvldb/vol6/p1033-akidau.pdf) records unique message IDs in the same atomic write as per-key state. This is a useful idempotency pattern, not a guarantee that arbitrary external side effects are exactly once.
- [Flink, VLDB 2017](https://www.vldb.org/pvldb/vol10/p1718-carbone.pdf) separates consistent asynchronous snapshots from sink commit and idempotency. Its distributed checkpoint design is not a drop-in SQLite design.
- [Naiad, SOSP 2013](https://sigops.org/s/conferences/sosp/2013/papers/p439-murray.pdf) tracks progress through logical timestamps and cyclic operators.
- [Differential Dataflow, CIDR 2013](https://www.cidrdb.org/cidr2013/Papers/CIDR13_Paper111.pdf) uses weighted changes, including retractions, and retains indexed differences across partially ordered times so changed inputs can update iterative results. Its Twitter mention-graph connected-components experiment reports one second of changes processed in 24.4 ms on eight cores and a 64 GB Opteron host. This is a particular graph workload, not a like-for-like SQLite speedup or a crash-recovery result.
- [Rust Differential Dataflow](https://github.com/TimelyDataflow/differential-dataflow) is an available engine, not a substitute for a durable ledger.

Differential dataflow is most relevant to rebuildable recursive views, such as dependency reachability with deletions. It is probably unnecessary for simple counters, ordinary session state or SG transitions. Arrangements, compaction and stalled progress frontiers can retain history and consume memory.

### Practical baseline and experiment

SQLite and [rusqlite](https://github.com/rusqlite/rusqlite) are the practical baseline. Pin and verify the actual SQLite build and FTS5 availability. Use a build containing the [March 2026 WAL-reset fix](https://sqlite.org/releaselog/3_51_3.html). On a supported local filesystem, use [WAL](https://sqlite.org/wal.html) with [synchronous=FULL](https://sqlite.org/pragma.html#pragma_synchronous) where acknowledged commits must survive power loss; NORMAL can lose acknowledged commits in that failure model. Measure sync latency, writer queueing, WAL growth under long readers and restore from a proper backup—not a copy of the live database file alone.

Compare:
1. Full projection rebuild.
2. Transactional incremental SQL updates.
3. Snapshot plus tail replay.

Use a fixed trace containing insert, replace, delete, duplicate, late and reordered arrivals. Interrupt before and after commit, dispatch, receipt and snapshot installation. Test process kills separately from storage/VM power-loss simulation.

**Metrics:** missing or duplicated transitions, canonical SG-state parity at equal cursors, projection parity, recovery time, p95 commit latency, WAL bytes and peak RSS.

**Pilot gate:** zero missing acknowledged transitions in the explicitly tested failure model; no duplicate fixture effects or unknown outcomes treated as success; identical canonical SG state and projections at equal cursors. Trial Differential Dataflow only if recursive SQL misses the target, and require identical results under retractions plus a material update-latency gain without exceeding memory/recovery budgets.

## 2. Hybrid retrieval

### Mechanisms and placement

Retrieval belongs after scope and revision selection and before prompt assembly.

- **Lexical baseline:** [SQLite FTS5](https://sqlite.org/fts5.html). Preserve exact identifiers, choose tokenization deliberately, use ascending BM25 scores and stable tie-breaking.
- **Controlled expansion:** aliases and domain terms in a separate lexical branch. Keep the exact-match branch so expansion cannot silently displace exact identifiers.
- **Dense retrieval:** compact bi-encoder; encode documents offline and queries at request time.
- **Fusion:** combine ranked lists rather than adding raw scores that are not calibrated to the same scale.
- **Reranking:** apply a small cross-encoder to a bounded candidate union. A reranker cannot recover a source absent from the candidate pool.
- **Late interaction:** ColBERT-style token-vector matching offers more detailed matching than one pooled embedding but increases storage and query cost.
- **Sparse learned retrieval:** SPLADE learns weighted vocabulary expansions for an inverted index. Adding synonyms to FTS5 is a control, not a SPLADE reproduction.

[QMD](https://github.com/tobi/qmd) is a local FTS/vector/fusion reference, not a dependency recommendation; its documented design uses three local models.

### Evidence and limitations

- [BEIR, NeurIPS 2021](https://arxiv.org/abs/2104.08663) compares ten systems across 18 retrieval datasets. BM25 is a robust zero-shot baseline; late interaction and reranking perform strongly on average at greater cost.
- [SPLADE's TOIS study, 2024](https://dl.acm.org/doi/full/10.1145/3634912), Table 8's 13-dataset BEIR subset reports mean nDCG@10 of 43.7 for BM25, 49.7 for ColBERTv2 and 50.7 for one SPLADE++ variant. Table 9 reports 52.1 for SPLADE++ plus BM25.
- [DPR, EMNLP 2020](https://aclanthology.org/2020.emnlp-main.550/) reports 9–19 absolute points over Lucene BM25 in top-20 passage retrieval accuracy on open-domain QA.
- An [ACL 2023 efficiency study](https://aclanthology.org/2023.findings-acl.738.pdf), on MS MARCO with a CPU-only one-vCPU/32-GiB instance, reports average query latency of 10 ms BM25, 146 ms DPR, 206 ms ColBERTv2-S and 46 ms BT-SPLADE-L. On XOR-TyDi, its DPR variant's Success@10 was 32.4 versus BM25's 44.5. These are different corpora, models and metrics—not laptop p95 estimates.
- [ColBERTv2, NAACL 2022](https://aclanthology.org/2022.naacl-main.272/) and its [repository](https://github.com/stanford-futuredata/ColBERT) provide compressed multi-vector references, not evidence that the full stack is appropriate as an embedded dependency.
- [Modern Hopfield layers](https://arxiv.org/abs/2008.02217) use an attention-like update over stored patterns. Pattern-separation capacity does not establish reliable recall of contradictory project decisions.
- [GraphRAG, 2024 preprint](https://arxiv.org/html/2404.16130) extracts entities, clusters communities and summarizes at index and query time. Its reported global-question results include judged comprehensiveness preference over vector RAG, but those results are not proof of source-span correctness. The comparison also includes non-graph global summarization.

### Practical experiment

Hold chunking, scope, snapshot, generator and token budget fixed. Compare FTS5; FTS5 plus aliases; exact dense search; rank fusion; then top-20 reranking. Add graph and associative-memory arms only on diagnosed multi-hop or near-match slices.

Start with flat vector search. For scale, 100,000 × 384 float32 dimensions require approximately 146 MiB of raw vectors before metadata and index overhead. Add ANN only after measuring flat-search latency and recall loss.

**Metrics:** index build/update/delete cost, bytes, cold/warm p95, CPU contention, peak RSS, gold-span Recall@20, complete-evidence recall for multi-hop queries and nDCG@10.

**Pilot gate:** a paired improvement of at least five points on paraphrase or multi-hop gold-span recall, with no more than one point regression on exact identifiers, and no stale, revoked or wrong-scope source presented as current. If a side index is stale or absent, fall back to FTS5. Enforce tombstones and access scope before exposing candidates to DG.

## 3. Evidence-preserving context compression and selection

### Mechanism and placement

Place compression between retrieval and generation. First deduplicate overlap and select complete source sentences or blocks under the primary model's actual tokenizer budget. Retain document/revision IDs, byte ranges into immutable sources, and an ordered manifest of exactly what the generator received.

Preserve exceptions, headings, table headers, units, negation and linked support for multi-hop claims; reserve space for counterevidence. If support cannot fit, expand original spans or abstain. Token pruning may join words from noncontiguous spans; never present the result as a continuous quotation. Abstractive summaries may guide navigation but must point to originals and are not evidence.

### Evidence and limitations

- [Lost in the Middle, TACL 2024](https://direct.mit.edu/tacl/article/doi/10.1162/tacl_a_00638/119630/Lost-in-the-Middle-How-Language-Models-Use-Long) shows that supporting-evidence position can substantially affect multi-document QA. It is a placement warning, not a universal ordering rule.
- [RECOMP, ICLR 2024](https://proceedings.iclr.cc/paper_files/paper/2024/file/bda88ed2892f5e61c9a9bf215c566913-Paper-Conference.pdf) trains extractive and abstractive compressors against downstream utility. On Natural Questions, extractive selection averages 37 evidence tokens and 36.57 EM versus 660 tokens and 39.39 EM for five whole documents.
- [R2C, EMNLP Findings 2024](https://aclanthology.org/2024.findings-emnlp.864.pdf) uses a QA-trained FiD reader's cross-attention to select text. On NQ test with 20 DPR passages, GPT-3.5 span EM was 66.5 at 482 prompt tokens versus 66.7 at 3,018; with LLaMA2-7B it was 59.7 versus 52.8.
- [LLMLingua-2, ACL Findings 2024](https://aclanthology.org/2024.findings-acl.57.pdf) provides a token-classification reference. At a nominal 2,000-token constraint, its task-agnostic model scored 39.1 on LongBench versus 44.0 for the original prompt, using 1,954 versus 10,295 tokens.

These benchmarks do not measure retention of LocalPilot policy exceptions or establish that learned compression is worth its CPU cost.

### Practical experiment

Freeze retriever and generator. Compare full retrieved passages, naive truncation, deterministic block selection at 1×/2×/4× budgets, and an optional learned selector at matched token counts. Include gold spans as an oracle and permute their position.

**Metrics:** complete-support recall (especially negation, conflicting versions, units and multi-hop links), verified answer accuracy, citation precision/recall, prefill and total p95, RSS.

**Pilot gate:** at least 30% fewer prompt tokens and lower total p95, with no more than one point loss in complete-support recall or supported-answer accuracy, no critical exception lost, and exact source reconstruction for every citation. SG checks original evidence, not compressed renderings.

## 4. Evidence verifiers, calibration and abstention

### Mechanism and placement

After DG drafts and before SG disposition, separate:
1. Deterministic identity, revision, scope, range and byte-match checks, including whether a cited span was actually supplied.
2. Claim-to-evidence support classification: supported, contradicted, partial or insufficient, potentially across multiple spans.
3. SG authority and freshness checks.

A real quote can support the wrong claim; an entailed claim may still come from stale or untrusted material. Missing spans, unresolved contradictions and unsupported joint inferences should trigger evidence expansion or review. Process supervision should label observable transitions—evidence selection, attribution, inference and policy applicability—not require prose chain-of-thought.

### Evidence and limitations

- [ALCE, EMNLP 2023](https://aclanthology.org/2023.emnlp-main.398.pdf) separates answer correctness, citation coverage and citation precision. In its ASQA experiment, ChatGPT with five passages had automatic citation recall/precision of 73.6/72.5, versus 84.8/81.6 with reranking. Summarization with ten passages raised correctness EM recall from 40.4 to 43.3 but lowered citation recall/precision to 68.9/61.8.
- [ALiiCE, NAACL 2025](https://aclanthology.org/2025.naacl-long.23.pdf) supplies a positional citation benchmark.
- [SummaC, TACL 2022](https://direct.mit.edu/tacl/article/doi/10.1162/tacl_a_00453/109470/SummaC-Re-Visiting-NLI-based-Models-for) aggregates sentence-level NLI; its Conv method averaged 74.4% balanced accuracy across six inconsistency datasets with BERT Large trained using VitaminC and MNLI, versus 69.5% for the paper's BERT Base variant.
- [Let's Verify Step by Step, ICLR 2024](https://proceedings.iclr.cc/paper_files/paper/2024/file/aca97732e30bcf1303bc22ac3924fd16-Paper-Conference.pdf) reports 78.2% versus 72.4% for process versus outcome supervision in best-of-1,860 MATH solution selection, using PRM800K step labels. This is not single-pass citation verification.
- [Guo et al., ICML 2017](https://proceedings.mlr.press/v70/guo17a.html) found temperature scaling useful across many classification datasets. Calibration does not automatically transfer after model/domain changes.

### Practical experiment

Compare deterministic checks only; overlap/rule checks; primary-model self-judgment; and one compact int8 NLI cross-encoder on identical claim/span pairs. Cap pair count and input length. Include wrong revision, adjacent-but-irrelevant spans, negation, entity/date/number swaps, partial support, conflicting sources and multi-span proofs. Double-label a test slice with adjudication; fit calibration and abstention thresholds on a separate slice.

**Metrics:** Brier score, reliability by slice, false acceptance among non-abstentions, risk–coverage curves at matched coverage, cold load, p95 and RSS.

**Shadow pilot gate:** at least 70% coverage and a one-sided 95% upper bound no greater than 2% false acceptance among non-abstentions, with zero structural escapes and no critical contradiction accepted. Roughly 150 independent accepted cases with zero errors would only just bound 2%; correlated cases require more. If the specialist misses the bound or CPU budget, retain deterministic checks and use review. Verifier output never authorizes an action.

## 5. Recurrent, state-space and low-bit models; distinct memory systems

### Runtime and model mechanisms

Use one supported GGUF Transformer through [llama.cpp](https://github.com/ggml-org/llama.cpp) as the control. Post-training weight quantization reduces weight storage and bandwidth, not necessarily activation or KV-cache size.

- [RWKV, EMNLP Findings 2023](https://aclanthology.org/2023.findings-emnlp.936/) uses parallelizable training and recurrent inference.
- [Mamba, December 2023 preprint](https://arxiv.org/abs/2312.00752) uses input-dependent state updates to retain or forget information. Recurrence can keep decode state fixed with respect to prefix length, but lossy state cannot reconstruct citeable evidence. Its reported throughput is hardware-specific, not a CPU prediction.
- A [Bi-Mamba research implementation](https://arxiv.org/html/2411.11843) reports 24.59→77.81 tokens/s generating 128 tokens on an M4 Pro CPU with its llama.cpp implementation. This is not an agent-workload or portable-kernel result.
- [BitNet b1.58 2B4T, 2025 technical report](https://arxiv.org/html/2504.12285v2) trains ternary weights and uses specialized CPU kernels in [bitnet.cpp](https://github.com/microsoft/BitNet). Against Qwen2.5-1.5B AWQ-int4, Table 1 reports 0.4 versus 0.7 GB non-embedding memory; BitNet scores 53.17 versus 57.43 on 5-shot MMLU and 58.38 versus 50.64 on 4-shot GSM8K exact match. This is not a matched-backbone or total-process-RSS comparison. Kernel support, ISA, packaging, licenses and maintenance must be checked on target systems.

### Three different meanings of memory

1. **Agent/application memory:** [Gentleman-Programming Engram](https://github.com/Gentleman-Programming/engram/blob/main/docs/ARCHITECTURE.md) is a Go agent-memory service using SQLite/FTS5, agent-selected saves, scoped topic revisions and search→timeline→full-observation retrieval. Progressive disclosure is a useful design reference; a suggested save is not a reviewed decision. In [Etch's author-run comparison](https://github.com/francogalfre/etch/blob/main/benchmark/README.md), Engram 3.9.0 retrieved 32/36 seeded questions under a top-five keyword criterion (42 saved memories), while a separate hook-only replay reported 0/36 because hooks stored prompts not returned by its search. This does not measure every Engram integration.
2. **Learned model memory:** [DeepSeek Engram, January 2026 preprint](https://arxiv.org/html/2601.07372) gates static learned n-gram table lookups into a model. Its iso-parameter/compute comparison trains 26.7B-total-parameter models on 262B tokens and reports 60.4 versus 57.4 on 5-shot MMLU. Its less-than-3% host-offload overhead measured a 100B-parameter table with an H800 and 512 sequences—not CPU-only memory cost.
3. **Learned associative memory:** [Product-key memory, NeurIPS 2019](https://arxiv.org/abs/1907.05242) combines two learned subkeys to look up a large value table with sparse access. A learned table or [associative recurrent memory](https://arxiv.org/html/2407.04841) recalls latent features, not ledger facts. ARMT reports 80% on BABILong single-fact QA at 50M tokens after training at 16k; synthetic long-distance retrieval does not establish reliable revisions, deletion or citeable recall.

Do not conflate these systems. External application memory can retain source records; learned model memory stores parameters or latent representations and cannot independently establish provenance or current authority.

### Practical experiment

On the weakest supported CPU, compare the deployed Q4 baseline with one available recurrent or ternary checkpoint at a time. Fix tasks, evidence and output budgets; test short, medium and long contexts at batch size one and equal thread limits.

**Metrics:** cold load, first-token latency, decode rate, full p95, peak RSS, supported-answer accuracy, structured proposal validity, recall under distractors and discard/resume behavior using ledger inputs.

For memory, compare no memory, scoped current-decision FTS5 and a learned candidate on changed/near-duplicate decisions, conflicts and deletion.

**Pilot gate:** replace the baseline only if the candidate saves at least 25% peak RSS or p95 with no more than one point loss in supported-answer accuracy, no critical regression and reproducible ledger behavior. A memory candidate must beat explicit storage on difficult slices without surfacing stale decisions as current. Cache state remains a versioned disposable accelerator.

## 6. Continual adaptation from reviewed decisions

### Mechanism and placement

Adapt records before weights. Preserve approved, rejected and superseded items with provenance, scope, effective times and review status. Prefer retrieval of current approved precedents plus explicit exceptions.

Log each shadow prediction and evaluated model/index version before revealing the later review; score at label arrival against the original prediction, then allow the reviewed example into a training pool. This is test-before-update (prequential evaluation), not evaluation on data that just tuned the model. Reviewer disagreement and an unlabeled category must be preserved; no response or no approval is not a negative training label.

### Evidence and limitations

- [Gama et al., KDD 2009](https://dl.acm.org/doi/10.1145/1557019.1557060) describe fading prequential error estimates for stream comparison and change detection.
- [DER, NeurIPS 2020](https://proceedings.neurips.cc/paper_files/paper/2020/file/b704ea2c39778f07c617f6b7ce480e9e-Paper.pdf) replays archived examples with past logits in sequential image-classification experiments, including gradually rotated MNIST-360.
- An [online continual-learning comparison](https://arxiv.org/html/2308.10328), using 20-task Split-CIFAR100 and Split-TinyImageNet, buffers of 2,000 and 4,000 examples and five seeds, found many methods close to ordinary replay on final Split-CIFAR100 performance; stability and underfitting remained relevant.
- [GEM, NeurIPS 2017](https://proceedings.neurips.cc/paper_files/paper/2017/file/f87522788a2be2d171666752f97ddebb-Paper.pdf) motivates backward-transfer metrics, but its past-task gradient method is not a natural first choice on a CPU.
- [LoRA, 2021 preprint](https://arxiv.org/abs/2106.09685) freezes base weights and learns low-rank updates; fewer trainable parameters do not eliminate forward/backward or activation costs.
- [Self-Instruct, ACL 2023](https://aclanthology.org/2023.acl-long.754/) reports a 33-point absolute improvement for GPT-3 on Super-NaturalInstructions after tuning on filtered synthetic instruction examples, with a five-point gap to InstructGPT-001 on the authors' expert-written human evaluation. This motivates a synthetic-data ablation, not self-labeling real policy. Teacher targets can propagate mistakes and obsolete policy.

### Practical experiment

Start with a frozen generator, current reviewed-decision retrieval and a small CPU ranker or verifier trained offline only if justified. Compare:
1. Frozen model/no new examples.
2. Retrieval-only updates.
3. Fresh reviewed-label training.
4. Training with a fixed-size stratified replay buffer.

Add soft-target distillation or synthetic counterexamples only as separate later arms. Use time-ordered splits grouped by project and decision lineage, plus a held-out policy-change set. Include durable revocations and exclude withdrawn data from training and rehearsal; removing a record does not remove its influence from an existing adapter. Version datasets, model lineage and rollback.

[Mammoth](https://github.com/aimagelab/mammoth) and [Avalanche](https://github.com/ContinualAI/avalanche) are offline research harnesses, not production runtime dependencies.

**Metrics:** prequential error and coverage, new-task utility, backward transfer on old cohorts, calibration drift, worst-slice unsupported advice, training CPU-hours/RSS and serving cost.

**Pilot gate:** require improvement over retrieval-only (e.g. at least five points on reviewed new cases with a positive paired interval), no more than one point old-suite regression, no critical regression and tested rollback. Promotion is explicit and versioned; no automatic policy, ledger or permission updates from training. Avoid primary-model fine-tuning until smaller adaptation demonstrably leaves value on the table.

## Cross-track dependencies and research questions

1. **Can a resumed run reconstruct the same eligible evidence and authoritative state?** Track 1 establishes durable inputs, cursors, reducer versions and replay.
2. **Does a more complex retriever improve the evidence actually needed?** Track 2 must use stable snapshots and gold spans; evaluate exact identifiers, paraphrases, no-answer, conflict and multi-hop slices separately.
3. **Does compression preserve all required support?** Track 3 needs a frozen candidate pool; use gold candidates to separate retrieval loss from selection loss.
4. **Can a verifier reject unsupported claims without excessive abstention or CPU cost?** Track 4 must be tested both on independently labeled pairs and on actual Track 3 outputs.
5. **Which model architecture improves the real bottleneck?** Track 5 follows profiling; changes to generator, tokenizer or quantization require renewed compression and verifier calibration.
6. **Does reviewed feedback improve future outcomes without forgetting?** Track 6 comes last, after sufficient reviewed outcomes and tested rollback.

### Baseline and reporting protocol

Freeze corpus and benchmark revisions, model/runtime versions, tokenizer, CPU/thread settings, memory budget and task fixtures. Keep tuning and calibration data separate from held-out tests. Include exact symbols, paraphrases, unanswerable questions, conflicting and superseded records, denied operations, negation, numeric units and multi-hop dependencies. Report paired intervals by query or decision lineage, per-slice counts, cold/warm costs, peak resident memory and all resident components.

The numerical pilot thresholds in this document are proposed engineering gates, not published guarantees. Inconclusive results remain shadow-only. No average benchmark gain offsets an authority violation, stale approval or invalid source reference.

### What the literature cannot establish

Published benchmarks cannot establish LocalPilot's power-loss behavior, external sink semantics, target-device resource use, source-span fidelity, safe abstention under project-specific drift or legality of a proposed SG action. These require local tests and enforceable interfaces. None of the cited research demonstrates that a learned memory table can replace a provenance-bearing ledger.

## References by track

- **Replay/dataflow:** MillWheel (2013); Naiad (2013); Differential Dataflow (2013); Flink (2017); SQLite WAL, synchronous and FTS5 documentation; rusqlite; Rust Differential Dataflow.
- **Retrieval:** BEIR (2021); DPR (2020); SPLADE (2024); ColBERTv2 (2022); ACL retrieval-efficiency study (2023); Modern Hopfield Networks (2020/2021); GraphRAG (2024); QMD.
- **Compression:** Lost in the Middle (2024); RECOMP (2024); R2C (2024); LLMLingua-2 (2024).
- **Verification:** ALCE (2023); ALiiCE (2025); SummaC (2022); Let's Verify Step by Step / PRM800K (2024); Guo et al. calibration (2017).
- **Model/memory:** RWKV (2023); Mamba (2023); Bi-Mamba (2024); BitNet b1.58 2B4T (2025); DeepSeek Engram (2026); Product-Key Memory (2019); ARMT (2024); Engram application-memory architecture and Etch's author-run evaluation.
- **Adaptation:** Gama et al. prequential evaluation (2009); GEM (2017); DER (2020); LoRA (2021); Self-Instruct (2023); online continual-learning comparison (2023); Mammoth and Avalanche.

**Source qualification.** Paper-reported benchmark figures are attributed to their authors and are not independent LocalPilot replications. Repository documentation describes implementation intent and may change. The Engram/Etch comparison is explicitly author-run and limited to its stated integration and test. Preprints and research repositories are not treated as production guarantees.
