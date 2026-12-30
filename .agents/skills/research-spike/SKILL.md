---
name: research-spike
description: Log technical research spikes, official documentation evidence, confirmed vs. unconfirmed assumptions, and outcomes for R01/R02 (and future research tracks). Use whenever running an experiment, validating an assumption, or recording provider evidence.
---

# Research Spike Workflow

Use this skill to record evidence cleanly under `research/` without leaking speculative claims into `openspec/specs/` or `docs/adr/`.

## Rules

- Separate **observed facts** from **hypotheses** and **open questions**.
- Never fabricate quota values, API schemas, or undocumented behavior.
- Cite primary sources (official docs URL + date checked) or local spike output.
- Redact tokens, account emails, session IDs, and other secrets before writing anything to the repo.
- Keep spike code throwaway and self-contained inside `research/spikes/`; do not introduce workspace dependencies.

## Where Things Go

| Artifact | Location | Purpose |
|---|---|---|
| Spike log & artifacts | `research/spikes/<track>-<short-slug>.md` (optional subfolder if code/data is needed) | Reproducible steps, raw (redacted) outputs, outcome |
| Track summary | `research/R01-*.md`, `research/R02-*.md`, etc. | Living summary of Confirmed / Unconfirmed / Spike Plan / Status |
| Assumptions register | `docs/assumptions.md` | Status table (`Unverified` / `Confirmed` / `Refuted` / `Scoped`) linked to evidence |

## Spike Log Template

```markdown
# Spike: <track>-<short-slug>

- **Date:** YYYY-MM-DD
- **Track:** R01 | R02 | ...
- **Assumption(s):** A01, ...
- **Outcome:** Confirmed | Refuted | Scoped | Blocked

## Hypothesis

One or two sentences stating what this spike tests.

## Method & Environment

- OS / runtime / CLI versions (redacted paths if needed)
- Exact commands or minimal steps run (no secrets)

## Official Doc Evidence

- <Title> — <URL> (checked YYYY-MM-DD): concise excerpt or fact

## Observed Output (Redacted)

Brief verbatim or structured output proving the result.

## Confirmed vs. Unconfirmed

- **Confirmed:** ...
- **Still unconfirmed:** ...

## Follow-Up

- Update `research/<track>-*.md`
- Update `docs/assumptions.md`
- Note any implication for future ADR or OpenSpec proposal (do not write the spec yet if still in validation phase)
```

## Completion Checklist

1. Spike log saved under `research/spikes/` with secrets redacted.
2. Relevant track file (`research/R01-*.md` or `research/R02-*.md`) updated under Confirmed / Unconfirmed / Status.
3. Matching row(s) in `docs/assumptions.md` updated with status and relative evidence link.
4. No unverified assumption promoted to `openspec/specs/` or `docs/adr/`.
