# rust-harness

> A resource-aware, headless, heterogeneous multi-agent coding harness written in Rust — designed to coordinate cloud and local AI coding agents under unified scheduling, context budgeting, and formally specified delegation policies.

**Status:** Design & research specification (December 2026)  
**First workload:** Automated code review  
**Deployment target:** Headless consumer hardware (self-hosted autonomous coding workstation)

---

## Vision

Single-model harnesses try to extract maximum performance from one frontier model. `rust-harness` takes a different approach: it treats coding agents as heterogeneous workers with distinct strengths, latencies, costs, quotas, and privacy boundaries, and orchestrates them through a single Rust runtime.

Instead of manually choosing which model to invoke for each subtask, a strong supervisor decides **what** work needs to be done, while the harness decides **whether and how** to execute it — managing worker lifecycles, enforcing budgets, constructing compact contexts, and returning verified results.

> **The models supply the intelligence. The Rust runtime supplies the execution infrastructure.**

```mermaid
flowchart TD
    A["User task / PR event"] --> B["Supervisor (e.g. Astra)"]
    B <--> C["Rust orchestration engine"]
    C --> D["Codex workers"]
    C --> E["Antigravity workers"]
    C --> F["Local model workers"]
    D --> G["Sol / Terra / Luna"]
    E --> H["Helium / Hydrogen"]
    F --> I["Open-weight models"]
    G --> J["Results & verification"]
    H --> J
    I --> J
    J --> B
    B --> K["Final solution"]
```

---

## Why Heterogeneous Orchestration?

Recent empirical work strongly motivates task-aware delegation rather than uniform frontier-model execution:

- **Cost savings via read-only delegation:** [*Does Training-Free Delegation Improve Cost Efficiency in Multi-Agent Software Engineering Systems?*](https://arxiv.org/abs/2612.02273) (Dec 2026) found that delegating subtasks from frontier models to smaller, read-only agents reduced median cost by **13–13.6%** on software issue resolution and **44.8–82.6%** on code review, with no statistically significant performance degradation. Savings largely came from eliminating repeated commands and unnecessary frontier-model reasoning.
- **Heterogeneous vs. homogeneous teams:** [*Scaling Inference-Time Compute with Teams of Coding Agents*](https://arxiv.org/abs/2610.17471) (Oct 2026) showed a 17-agent heterogeneous team scoring within **1.4 points** of a strong 5-agent homogeneous team at **70% lower cost** — while cautioning that multi-agent teams generally consume more total resources than solo agents. The goal is *not* to spawn more agents; it is to allocate intelligence efficiently.
- **Orchestration architecture dominates:** A 2026 coordination study ([arXiv:2607.27877](https://arxiv.org/abs/2607.27877)) showed that varying coordination strategies on identical tasks and models shifted scores by **over 30 points** and **doubled execution time**.

---

## Landscape & Differentiation

Cross-model delegation already exists across several tools and community projects:

| Project | Existing Capabilities |
|---|---|
| [Codex](https://developers.openai.com/codex/subagents/) | Specialized subagents with configurable model selection |
| [Google Antigravity](https://antigravity.google/docs/models/) | Stronger planner paired with a faster executor (including [Gemini Helium](https://antigravity.google/docs/changelog/)) |
| [OpenCode](https://opencode.ai/docs/agents/) | Subagents using independently configured providers and models |
| [Pi](https://pi.dev/) | Extensible cross-model delegation through community extensions |
| [CLI-Subagents](https://github.com/lunati228/CLI-Subagents) | Delegation between Codex, Antigravity, Claude Code, and OpenCode |
| [Crew MCP](https://github.com/chasenstark/crew-mcp) | Cross-provider coding teams and isolated worktrees |
| [Agent Pool MCP](https://github.com/rnd-pro/agent-pool-mcp) | Background delegation, scheduling, and cross-model reviews |

`rust-harness` does **not** claim cross-model delegation itself is novel. Its differentiation lies in combining the following into a single cohesive runtime:

> A resource-aware orchestration runtime that dynamically selects and coordinates heterogeneous coding agents, optimizing verified task completion against execution time, model consumption, available quotas, and local hardware constraints.

| Conventional Multi-Agent System | `rust-harness` |
|---|---|
| Fixed model assignments | Task-aware dynamic routing |
| Spawn agents on request | Spawn only when expected benefit justifies overhead |
| Simple parallel execution | Resource- and dependency-aware scheduling |
| Unbounded, duplicated agent contexts | Compact, selectively constructed task contexts |
| Best-effort completion reporting | Verification and reproducible evaluations |
| Static permission configs | Capability-based delegation with formally specified invariants |

---

## Architecture

The runtime uses a common worker abstraction supporting two execution modes: **external coding-agent adapters** (for fast, subscription-compatible value) and a **native agent loop** (for local models and direct model APIs).

```mermaid
flowchart TD
    A["Rust orchestration core"] --> B["Unified worker interface"]
    B --> C["Native agents"]
    B --> D["External agents"]
    C --> E["Custom agent loop"]
    E --> F["Local models & model APIs"]
    D --> G["Codex adapter"]
    D --> H["Antigravity adapter"]
```

### Lightweight OS Analogy

| OS Concept | Harness Equivalent |
|---|---|
| Process | Agent session |
| Process scheduler | Dependency- and resource-aware execution scheduler |
| IPC | Structured inter-agent messaging |
| Process table | Active agent registry |
| Memory management | Context and inference resource budgeting |
| User permissions | Capability-based delegation policies |
| Exit status | Verified task completion state |
| Process isolation | Sandboxed workspaces / read-only modes |
| Resource limits | Time, token, quota, and concurrency budgets |

> **Note on performance:** Remote inference latency dominates Rust orchestration overhead. Real speedups come from eliminating unnecessary frontier inference, parallelizing independent subtasks, and avoiding duplicated context and repository reads.

### Core Layers

| Layer | Responsibility |
|---|---|
| Agent runtime | Owns the model–tool loop for native agents |
| Worker adapters | Integrates Codex CLI / app-server and Antigravity CLI |
| Model registry | Tracks discovered models, roles, and capabilities |
| Router | Scores and selects eligible workers for each task |
| Scheduler | Enforces parallelism, task dependencies, and budgets |
| Context engine | Builds compact, scoped contexts (e.g., targeted git diffs) |
| Policy engine | Validates delegation capabilities and data-boundary rules |
| Session store | Persists tasks, event streams, and results for recovery |
| MCP server | Exposes delegation tools directly to existing coding agents |
| HTTP server | Powers the remote dashboard and task submission API |
| Evaluation engine | Runs reproducible benchmarks against baseline configurations |

---

## Backend Integrations

All integrations target official, documented interfaces and respect account limits, terms, and separate API credential boundaries. (Exact model availability and subscription quotas are validated against live accounts during Phase 1.)

| Backend | Tool Loop Owner | Inference Host | Integration Path |
|---|---|---|---|
| **Codex CLI / app-server** | Codex | OpenAI | `codex exec --json` or JSON-RPC [app-server](https://learn.chatgpt.com/docs/app-server) with [subscription auth](https://learn.chatgpt.com/docs/auth) |
| **Antigravity CLI** | Antigravity | Google | `agy models` & `agy -p ... --output-format stream-json` ([headless docs](https://antigravity.google/docs/cli/headless/), [remote SSH auth](https://antigravity.google/docs/install/?tab=ide)) |
| **Native API adapter** | `rust-harness` | Remote provider | OpenAI-compatible API with explicit API credentials ([Antigravity SDK notes](https://antigravity.google/docs/install/?tab=cli)) |
| **Native local adapter** | `rust-harness` | Local hardware | OpenAI-compatible local inference server (bring-your-own backend) |

### Example CLI Invocations

```bash
# Codex non-interactive structured worker
codex exec --json \
  --model gpt-6-luna \
  --sandbox read-only \
  "Analyze this repository's authentication flow."

# Antigravity model discovery & headless streaming worker
agy models
agy -p "Review the database migration for correctness." \
  --model gemini-helium-medium \
  --output-format stream-json
```

---

## MCP Interface

Rather than forcing a new chat UI from day one, `rust-harness` exposes itself as an **MCP server** (using the official asynchronous Rust SDK `rmcp`), pluggable directly into existing coding agents such as [Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) over stdio or HTTP.

```mermaid
sequenceDiagram
    participant U as User
    participant A as Supervisor (Codex)
    participant H as rust-harness (MCP)
    participant W as Worker (e.g. Helium)

    U->>A: Review my pull request
    A->>H: list_models()
    H-->>A: Available workers & profiles
    A->>H: delegate(bounded subtask)
    H->>W: Execute with policy & budget
    W-->>H: Findings & evidence
    H-->>A: Structured result
    A-->>U: Consolidated review
```

### Initial Tool Surface

| Tool | Responsibility |
|---|---|
| `list_models` | Discover available workers, roles, and capabilities |
| `delegate` | Submit a bounded task to a selected or routed worker |
| `agent_status` | Inspect running task progress and resource usage |
| `collect_results` | Retrieve structured findings and evidence |
| `cancel_agent` | Terminate a worker cleanly and reclaim resources |

Example delegation request:

```json
{
  "task": "Inspect the payment module for transaction consistency bugs",
  "model": "agy/helium",
  "effort": "medium",
  "permissions": "read_only",
  "timeout_seconds": 180,
  "expected_output": "findings_with_evidence"
}
```

---

## Routing & Scheduling

Workers are registered with measured and declared profiles:

```toml
[[workers]]
id = "helium"
backend = "antigravity"
model = "gemini-helium-medium"
roles = ["exploration", "review", "implementation"]
max_parallel = 2

[[workers]]
id = "luna"
backend = "codex"
model = "gpt-6-luna"
roles = ["exploration", "triage"]
max_parallel = 2
```

Routing progresses in two stages:

1. **Deterministic heuristics (initial):** Route based on task type, required permissions, availability, concurrency limits, privacy constraints, and prior failure history. The supervisor may express a model preference, while the scheduler retains authority to accept, reject, or substitute an eligible worker.
2. **Utility-based dynamic routing (Phase 4):** Rank candidate workers using historical execution and benchmark data:

$$
m^* = \arg\max_{m} \frac{P(\text{successful completion} \mid m, t)}{\alpha T_m + \beta C_m + \gamma R_m}
$$

where:
- $m$ — candidate worker/model
- $t$ — task representation
- $T_m$ — estimated execution time
- $C_m$ — estimated model/quota consumption
- $R_m$ — estimated local resource consumption
- $\alpha, \beta, \gamma$ — normalized optimization weights

---

## Illustrative Workflow: Automated Code Review

For a pull request touching authentication, ingestion, and database operations:

```mermaid
flowchart TD
    A["Pull request received"] --> B["Diff analysis & supervisor decomposition"]
    B --> C["Worker A: map affected code"]
    B --> D["Worker B: inspect transaction logic"]
    B --> E["Worker C: inspect authentication"]
    C --> F["Collect, deduplicate & verify evidence"]
    D --> F
    E --> F
    F --> G["Supervisor final synthesis"]
    G --> H["Dashboard & PR comments"]
```

1. The Rust engine parses the Git diff and builds minimal, task-specific contexts.
2. The supervisor decomposes the review into independent read-only subtasks.
3. Eligible workers run concurrently under strict timeouts and budgets.
4. Findings are collected, deduplicated, verified against evidence, and accounted for.
5. The supervisor resolves disagreements and produces the consolidated review.

*(Specific model-to-category assignments are hypotheses to be measured, not hardcoded assumptions.)*

---

## Formal Safety Invariants (Lean 4)

Delegation introduces privilege-escalation and budget-overrun risks. `proofs/lean/` will formally specify and verify core delegation policy invariants, while Rust enforces them at runtime and OS sandboxing provides actual process/filesystem containment:

$$
\text{Capabilities}_{\text{child}} \subseteq \text{Capabilities}_{\text{parent}}
$$

Target invariants:

- Child workers cannot escalate permissions beyond their parent's capabilities.
- Delegation cannot exceed the authorized maximum depth.
- Allocated sub-budgets cannot exceed the parent's remaining budget.
- Cancelled tasks cannot spawn new workers.
- Restricted repository data cannot be routed to unauthorized remote providers.

---

## Planned Workspace Structure

```text
rust-harness/
├── Cargo.toml
├── crates/
│   ├── harness-protocol/    # Shared task, event, capability, and result types
│   ├── harness-core/        # Scheduler, router, task graph, and session manager
│   ├── harness-providers/   # Codex, Antigravity, native API, and local adapters
│   ├── harness-tools/       # Structured tools for the native agent loop
│   ├── harness-mcp/         # rmcp-based MCP server
│   ├── harness-server/      # HTTP API & remote dashboard backend
│   ├── harness-cli/         # CLI entrypoint and worker management
│   └── harness-eval/        # Reproducible benchmark runner & metrics
├── proofs/
│   └── lean/                # Lean 4 policy & delegation invariant proofs
└── dashboard/               # Minimal web dashboard for headless deployments
```

---

## Roadmap

| Phase | Deliverable |
|---|---|
| **1 — Cross-model delegation** | Rust MCP server, Codex and Antigravity adapters, structured results, cancellation, bounded concurrency |
| **2 — Automated code review** | Git diff analysis, concurrent read-only workers, supervisor synthesis, persistent tasks, minimal headless dashboard |
| **3 — Native harness** | Custom agent loop for local models, structured tools, context budgeting |
| **4 — Optimization & research** | Dynamic routing, reproducible benchmarking, resource-aware scheduling, Lean 4 proofs |

### Explicit Non-Goals (v1)

To keep scope focused on **one supervisor, two external backends, one local backend, and one production workload (automated code review)**, the initial release deliberately excludes:

- Unlimited recursive delegation
- Concurrent agents editing the same workspace
- Training a custom routing model
- Writing a custom LLM inference engine
- Multi-machine distributed execution
- A full-featured TUI
- Exhaustive support for every AI provider

---

## Evaluation & Benchmarking

Optimization targets two primary metrics along the **quality–latency–resource Pareto frontier**:

1. **Quality-adjusted execution time** — complete accurate, evidence-backed code reviews faster.
2. **Quality-adjusted model consumption** — minimize expensive supervisor inference while maintaining review quality.

Four configurations will be benchmarked on reproducible review datasets such as [c-CRAB](https://arxiv.org/abs/2603.23448) (historical human reviews + test-based validation):

| Configuration | Purpose |
|---|---|
| Supervisor alone | Strong single-agent baseline |
| Supervisor + homogeneous subagents | Native multi-agent baseline |
| Supervisor + fixed heterogeneous workers | Isolate model-diversity gains |
| Supervisor + dynamic scheduler | Measure orchestration & routing gains |

**Tracked metrics:** review accuracy, false-positive rate, wall-clock duration, task throughput, aggregate tokens (where reported), supervisor usage, failure rate, and host memory usage. Subscription usage and metered API spend are always reported separately rather than conflated.

---

## References

- [Does Training-Free Delegation Improve Cost Efficiency in Multi-Agent Software Engineering Systems?](https://arxiv.org/abs/2612.02273) (arXiv:2612.02273)
- [Scaling Inference-Time Compute with Teams of Coding Agents](https://arxiv.org/abs/2610.17471) (arXiv:2610.17471)
- [Coordination strategies in multi-agent coding systems](https://arxiv.org/abs/2607.27877) (arXiv:2607.27877)
- [c-CRAB: Code Review Agent Benchmark](https://arxiv.org/abs/2603.23448) (arXiv:2603.23448)
- [Google Antigravity Changelog](https://antigravity.google/docs/changelog/) · [Models](https://antigravity.google/docs/models/) · [Headless CLI](https://antigravity.google/docs/cli/headless/)
- [OpenAI Codex Auth](https://learn.chatgpt.com/docs/auth) · [App Server](https://learn.chatgpt.com/docs/app-server) · [MCP](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) · [Subagents](https://developers.openai.com/codex/subagents/)
