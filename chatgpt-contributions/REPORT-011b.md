# REPORT-011b — TASK-011 completion report

## Deliverables

Created and committed exactly the requested deliverables:

1. `chatgpt-contributions/findings.csv` — **185 data rows**, 12 required columns, covering all 18 original backlog items plus one added recurring category (#19). Every original item has at least five records. The inventory represents **60 projects**.
2. `chatgpt-contributions/PRICES.md` — one-page summary first, then per-item evidence, PR-size statistics, failure patterns, LocalPilot comparison and a value-versus-size implementation ranking.
3. `chatgpt-contributions/REPORT-011b.md` — this report.

## Evidence and measurements

- Verified **66 GitHub pull-request metadata records** for changed-file count, additions, deletions, state and timestamps.
- **41 merged PRs** had both creation and merge timestamps; elapsed days were calculated from those timestamps. Open and closed-unmerged PRs have blank merge-time cells.
- Numeric CSV fields are populated only when the relevant PR metadata was verified. Non-PR issue, release, changelog and postmortem records retain blank numeric cells.
- The inventory includes fixed, open and abandoned attempts. Status is blank where the source did not establish one of those states.
- Project counts are distinct project names represented in the inventory, not estimates of ecosystem prevalence.
- **14 of 185 records** contain an explicit follow-up reference. This is not a measured follow-up-fix rate: references do not consistently prove that a follow-up PR merged or that a fix was required.

## Page access and evidence limits

The research service returned excerpts and citations but did not expose a reliable count of individual page-open actions. **Exact pages opened: unverified.** The 185 rows are evidence records, not a claim that exactly 185 unique pages were opened. The 66 PR metadata lookups are directly countable.

A small number of full page bodies were unavailable through the research fetch. The most material example was Nanocoder issue #2167; its linked PR #2394 metadata was available. Some PR bodies (including OpenCode #64137, SGLang #48342 and LiteLLM #33236) were not fully available through the research fetch, although GitHub PR metadata was retrievable. These records are labelled according to the evidence actually available; missing bodies were not replaced with invented details.

Evidence is thinner for:
- **#6:** dedicated small tool-calling models are difficult to separate from provider/template/parser failures. The findings support model-plus-harness testing, not a general claim that a tiny caller is better.
- **#7:** classifier evidence is heterogeneous; one large tuning PR materially widens the size range. The data does not establish classifier accuracy for LocalPilot.
- **#13:** sources document repeated prompts, overbroad grants and approval UX failures, but do not measure a general approval-fatigue rate.
- **#14:** the evidence documents trust-boundary weaknesses and proposed mitigations, not a prevalence estimate of successful prompt-injection compromises.
- **#19:** the added category is recurring but still smaller than the original backlog categories.

The medians and ranges are descriptive statistics over the PRs with verified metadata only. They are not representative ecosystem estimates, and upstream diff size is not LocalPilot implementation cost. The CSV includes multiple records for distinct failure modes or separate repair attempts; rows are not assumed to be statistically independent incidents.

## Scope and repository hygiene

- No application code, dependencies, runtime configuration or existing research files were changed.
- Only `findings.csv`, `PRICES.md` and `REPORT-011b.md` were created or updated.
- All commits used `[skip ci]` in their messages.
- No PR, merge, release or tag was created.
