# Prompt calibration benchmark

A local, benchmark-inspired experiment for comparing prompt templates. It is NOT an official IFEval, RULER, BFCL, or WorkBench implementation. Do not compare these scores directly with published leaderboard scores.

## Coverage

- instruction: deterministic constraint-following checks inspired by IFEval.
- retrieval: synthetic long-context fact retrieval inspired by RULER task patterns.
- reasoning: small deterministic reasoning checks.
- structured: machine-checked JSON value compliance.
- tool: tool selection and argument correctness using OpenAI-compatible tool calls; no tool is executed.

Included cases are original smoke/calibration tasks, not official datasets. Official adapters should be added separately under their licenses and exact evaluation protocols.

## Run

Requires Python 3.9+ and the standard library only. Start a local OpenAI-compatible server first. For llama.cpp tool-call cases, start the server with --jinja; the upstream server documents that requirement for OpenAI-style function calling.

    python benchmark.py --self-test
    python benchmark.py --endpoint http://127.0.0.1:8080/v1 --model local-model --repeats 1
    python benchmark.py --repeats 3 --temperature 0
    python benchmark.py --suite retrieval --repeats 2
    python benchmark.py --variants baseline,structured,verify --repeats 2

Endpoint must be loopback (127.0.0.1, localhost, or ::1). If authentication is required, set LOCALPILOT_API_KEY. Results are JSON files in the current directory and are not committed automatically.

## Experimental design

Every case is sent unchanged under each selected system-prompt variant. Temperature, output-token limit, model, endpoint, and dataset stay constant within a run. Variant order rotates across cases and repeats to reduce fixed-order bias. Grading is deterministic. Latency and server-reported token usage are recorded when available.

Variants:
- baseline: generic assistant instruction.
- concise: explicit compliance and brevity.
- structured: task, constraints, and output-format emphasis.
- verify: structured execution with a silent final constraint check.

Use at least three repeats for an initial comparison. Wilson intervals describe binomial pass-rate uncertainty only; they do not correct for dataset composition, correlated cases, nondeterminism, thermal throttling, or runtime changes. This small suite is not a substitute for full benchmark evaluation.

## Interpretation

1. Compare variants on identical cases and repeats; inspect per-suite scores, not only aggregate scores.
2. Review failures and raw answers; graders can be wrong or too strict.
3. Adopt a variant only when gains repeat across runs and relevant suites without unacceptable latency/token cost.
4. Do not infer general context capacity from this retrieval subset.
5. Record model file/hash, quantization, llama.cpp version, server flags, context size, OS, and hardware alongside results. The harness records requested model label, not a verified file hash.
6. Server errors count as failures; inspect error fields.

## Limitations

- Retrieval passages are synthetic, not canonical RULER tasks.
- Instruction checks are IFEval-inspired, not the official IFEval prompt set or scorer.
- Tool cases test call selection/arguments only, not multi-turn execution or agent outcomes.
- Reasoning cases do not represent broad reasoning ability.
- Prompt gains may be task- and model-specific.
