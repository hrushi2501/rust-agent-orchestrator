# Design

## Context

[Review example](review.toml) extends the README grammar. Bind astra and helium locally to one discovered OpenAI and one discovered Google profile respectively. Both reviewers share the same Helium profile and potentially every quota window. Neither alias establishes entitlement. The host supplies run.diff and separately approves each destination. No tools or repository mounts are needed.

## Goals / Non-Goals

**Goals** — give the user control over who can see a diff, what each reviewer checks and the maximum work. Keep all shipped orchestration, adapters, verification drivers and CLI logic in Rust 2024. Lean stays an offline model.

**Non-Goals** — no provider-specific routing logic in prompts, live parent process waiting for children, recursive calls, edits, or universal subscription support.

## Decisions

1. **One decision, two independent sessions for the lead.** Triage can request zero, one or both checks. Synthesis starts from declared artifacts in a fresh session. This costs an extra lead turn versus a solo review but frees the worker slot even at concurrency one. A native delegation tool could preserve conversation state but would require tool replay and cancellation support on each lead backend.
2. **Compile the maximum graph.** Require direct, uniquely owned optional children and a single explicit join. Only selected_inputs may name optional outputs. A skipped edge satisfies this join's ordering condition only. Store the selection once per run and triage task. Reject malformed or oversized output before any activation. Replay identical persisted inputs and decisions with stable declaration-order tie breaking. Model choices of checks and response text can vary.
3. **Admit independently.** Preview two lead and up to two reviewer task starts, zero retries in this example. Task counts do not bound provider-internal calls. Require enforceable caps for any strict limit. Recheck synthesized work too. Queue temporary CPU/RAM contention within the original deadline. Pause quota uncertainty for refresh or user cancellation. Fail closed on definitive denial. Persist attempt identity and reserve all local units before send. Settle known use once, release proven unsent work and quarantine ambiguous sends. No cross-provider percentage arithmetic.
4. **Verify outside the model.** Link each candidate finding to a diff location. Count it only after reproduction by a trusted fixture or human adjudication. Keep run metadata separate from sensitive artifacts. A successful join alone provides no quality evidence.

## Risks / Trade-offs

- S01–S04 still gate Astra. The A03 macOS observation and S05 Linux plan have different scopes. S06 Part A lacks a complete model-to-bucket mapping. S07 must establish isolation. Unsupported routes stay disabled. See [register](../../../docs/assumptions.md).
- Two calls to the same model can repeat the same mistake. Compare distinct checks against identical solo and fixed-pair fixtures. A slow quota refresh counts toward latency.
- formal/Bifrost/Scheduler.lean requires every listed dependency to succeed. Model skipped optional edges explicitly and test vectors before claiming coverage. Keep ordinary joins strict.
- **Owner review:** keep or revise the two-turn design, strict failure on a requested review and permission to export the same sanitized diff to both accounts. Default export is denied.
