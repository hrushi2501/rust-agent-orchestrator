# Build a coding agent or coordinate existing ones?

- **Date checked** 2026-12-29
- **Tracks** R01 and R02, A05, A06, A09, A12, A14, A21
- **Outcome** Scoped documentation review. No provider calls, new runtime measurements or architecture decision.

## Hypothesis and method

A Rust coordinator can deliver useful cross-provider work before we own a model loop. Compare the unit of work, authority over tools, access path and observable limits in the linked first-party docs. Compare the public feature descriptions of alternatives against the same user story. These are claims about documented interfaces, not independent product tests or proof of novelty.

## What already exists

| Project | Overlap | What to compare in a trial |
|---|---|---|
| [Weave Router](https://github.com/weave-os/router) | Classifier chooses an enabled model for an inference request through a compatible endpoint | Can a single agent backed by routing solve the task more cheaply? Routing alone does not establish independent sessions or verified handoffs. |
| [OpenCode providers](https://opencode.ai/docs/providers/) and [agents](https://opencode.ai/docs/agents/) | Multiple access paths, named roles, model preferences, child sessions and delegation permissions | Can one configurable client already deliver the desired workflow? |
| [Agent Orchestrator](https://github.com/OrchestratorInc/agent-orchestrator/blob/main/frontend/src/docs/content/guides/per-role-agents.mdx) | Different agents and effort per role, workspaces and review | Can its review loop already satisfy the acceptance criteria? |
| [CLI Subagents](https://github.com/lunati228/CLI-Subagents) | Cross-CLI jobs with account, model, access, caps and review rules | Closest substitute. Test whether it can enforce the same artifact lineage, stale-result rejection and shared-budget rules without custom work. |
| [Pitboss](https://github.com/elicpeter/pitboss) | Rust CLI driving phased coding and audits | Language and a terminal interface alone offer little differentiation. |

## Feasibility by boundary

- [Codex app-server](https://developers.openai.com/blog/codex-as-a-platform) exposes sessions, events, interruptions and approvals. [Direct ChatGPT plan inference](https://developers.openai.com/cookbook/articles/sign-in-with-chatgpt) is also a credible option for eligible apps. [SIWC section 3.1](https://openai.com/policies/sign-in-with-chatgpt-terms/) disallows pooling, splitting and rotation. Explicit selection cannot authorize prohibited use.
- [Antigravity ACP](https://antigravity.google/docs/ide/extensions/acp/) exposes a subprocess protocol, model configuration and permission requests. An [official Rust SDK](https://github.com/agentclientprotocol/rust-sdk) exists. [S06](google/S06-part-a-findings.md) recorded 11–17 seconds for usage queries and no machine-readable mapping of models to quota groups on one Mac. Neither exact admission cost nor Linux performance follows.
- [Claude Code terms and authentication](https://code.claude.com/docs/en/legal-and-compliance) distinguish running the published binary under applicable conditions from offering Claude.ai login or handling user tokens. Keep A05 scoped. Validate the distribution and billing path separately before promising subscription access.
- [OpenRouter API keys](https://www.openrouter.ai/docs/api_reference/authentication) authorize inference. To execute coding tasks, bind an existing compatible agent or later supply a Rust model loop. Make charges and allowed destinations explicit. Never silently substitute paid API usage.

A native loop buys control over each tool invocation, context and request. A connector buys existing coding behavior, at the price of external installs, protocol drift, opaque internal turns and additional process memory. Rust can own all project runtime code while the installed agents remain external dependencies. If every executable must be Rust, that changes the choice.

## Proposed experiment for A21

1. Try the closest substitute first on a disposable Rust fixture. Require two swappable role bindings, a pinned revision, explicit artifact inputs and an independent test result tied to the patch. Record gaps. If it satisfies the requirements, prefer using it or contributing the missing checks.
2. Probe Codex and Antigravity separately on the target Linux host. Start sequentially. Record version, account scope, effective model, cancellation, offline behavior, cold startup, peak memory of the entire process tree and swap. Test denied writes and credential separation. Disable any role requiring an unenforceable capability.
3. For a duplicate-import bug, one agent reproduces the failure, another returns a patch. An isolated local runner must observe the regression test fail before and pass after and run existing tests. Swap the bindings without editing the graph. Inject stale patches, duplicate completions, cancellation, unknown quota and two contenders for the final local reservation. Require zero unauthorized dispatches or false successes. A reservation limits local admissions only.
4. Compare solo A, solo B and both role orders on the same small set of pinned bugs and clean controls. Repeat with fresh sessions under equal time and per-account limits. Record correct fixes, regressions, false positives, elapsed time including quota refresh, manual interventions, peak memory and usage by account. Keep unknown consumption unknown. Compare against the stronger solo baseline. Expand only if quality holds and time or scarce usage improves reproducibly. If only verification helps, ship the verifier alone.

[Scaling study](https://arxiv.org/abs/2512.08296) found task-dependent coordination costs across 180 configurations. A [coding study](https://arxiv.org/abs/2608.16801) measured 1,902 runs and found that file-mediated coordination helped some workloads and added overhead on others. These motivate the controls. Neither evaluates this product.

## Recommendation pending review

Start with a coordinator for verifiable handoffs. Keep a direct model adapter as an option when a real workflow needs tighter control. Local scheduling and acceptance rules can be deterministic given recorded inputs. Neither generated patches nor third-party agent internals inherit the Lean proofs. Keep R01/R02 open.
