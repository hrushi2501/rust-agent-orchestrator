# Harness

> A programmable, subscription-first, heterogeneous agentic coding harness planned in Rust 2024, with a separate Lean 4 control-plane model.

**Status:** Pre-implementation research & architecture plan (V1)<br>
**Primary targets:** Subscription utilization efficiency · Workflow execution efficiency

> **Note:** Everything below describes the **proposed V1 architecture and research plan**, not implemented or validated integrations. Reliable subscription authentication and quota observability across providers remain the highest-risk assumptions and are validated first before freezing the architecture.

---

## Vision

Program a team once. Choose which model fills each role for each run. Harness keeps the assignments, permissions and progress in sync. Agents work from role briefs and return results through Harness.

### Four basic tabs

Proposed terminal interface for the headless laptop. The tabs edit the same configuration used by the CLI.

| Tab | What you choose | What Harness handles |
|---|---|---|
| Connections | Provider, supported login, API key or local endpoint | Store secrets separately, discover accessible models, show billing mode, quota confidence and unsupported features |
| Team | Roles, model profile per role, instructions, effort, tools and delegation rights | Validate bindings and preview effective permissions. One model can fill several roles in separate sessions |
| Workflow | Goal, lead if needed, allowed handoffs, parallelism, limits and acceptance checks | Compile the finite graph, show data destinations and reject incompatible assignments before spending |
| Run | Start, approve, pause, cancel or inspect | Track assignments, blockers, results, verification and per-account usage |

### What the models see

For a request like “fix duplicate imports”, the lead can give the investigator a focused question and the tester a reproduction target. Both work against the same revision. The implementer receives approved findings and returns a patch. A verifier checks that exact patch. A workflow can also run independent peers without a lead.

- **You control structure.** [Example team configuration](docs/team.toml) separates role bindings from the work. Swap the lead profile before a run without editing any task. Bindings stay fixed during execution.
- **Models divide the work.** Within user-defined slots, a lead supplies a bounded brief and acceptance criteria. Text cannot create roles, change permissions, pick routes or add graph edges.
- **Harness coordinates.** Each assignment carries a run-scoped task ID, revision, role, approved inputs, deliverable and deadline. Return completed work with evidence or a blocker. Reject stale or duplicate results. A blocked required result prevents a successful join.
- **Peer identities stay private by design.** Keep provider names, model IDs, account labels, raw errors and routing metadata out of peer messages. Exchange validated role outputs only. User-supplied content or model prose can still reveal identity. Operators retain a private audit trail.

The [original review proposal](openspec/changes/allow-bounded-delegation/proposal.md) illustrates one narrower workflow. Its named models are examples. The broader role design above is pending spec review.

### How we decide whether delegation helps

Compare a solo lead, two mandatory peer reviews and optional reviews on the same pinned diffs, including clean controls. Hold profiles, verification rubric, host and time limits fixed. Repeat cases and include failures and quota refresh time.

1. Reject any design that violates access or budget rules. Track missed seeded defects and false positives on clean changes.
2. At equal or better recall and precision, compare unique confirmed findings per hour, median and tail completion time, peak memory and usage by account and window.
3. Prefer delegation when it improves throughput or saves scarce subscription capacity without exceeding the user's other limits. Report trade-offs when neither wins. Leave uncertain usage unknown. Explain idle accounts and let the user revise assignments.

## V1 Scope

### Requirements

| Capability | V1 requirement |
|---|---|
| Authentication | Connect multiple supported provider accounts |
| Model discovery | Discover models available to each connected account |
| Model profiles | Define personal preferences, roles, and reasoning configurations |
| Agent definitions | Configure system instructions, models, tools, and permissions |
| Workflow programming | Define sequential and parallel tasks declaratively |
| Execution | Run workflows through a dependency-aware scheduler |
| Limit management | Enforce account, model, workflow, and task-level policies |
| User control | Inspect, approve, cancel, and override permitted decisions |
| Persistence | Store workflows, execution state, logs, and artifacts |
| Local inference | Support at least one local inference backend |
| Formal verification | Verify selected scheduling and authorization invariants |
| Benchmarking | Measure quality, execution speed, and resource consumption |

### Explicit Non-Goals (V1)

The architecture leaves room for these later, but V1 will **not** include:

- LLM-generated workflows
- Autonomous model selection through additional LLM inference
- Unlimited recursive delegation
- Multi-machine distributed execution
- Training our own model
- Implementing our own transformer inference engine
- A full web dashboard
- Concurrent, uncontrolled editing of a shared workspace
- Supporting every AI provider on the market

---

## Optimization Objectives

V1 targets two primary parameters rather than raw microbenchmark speed:

| Objective | Measurement |
|---|---|
| **Subscription utilization efficiency** | Useful, verified work accomplished under authorized subscription constraints |
| **Workflow execution efficiency** | End-to-end completion latency and useful throughput at comparable quality |

Supporting metrics:

- P50 / P95 workflow latency
- Task completion rate
- Scheduler dispatch overhead
- Peak memory consumption
- Provider consumption, separated by accounting unit
- Number of unnecessary inference calls
- Policy violations and denied operations
- Failed and abandoned task costs
- Time spent waiting for available resources
- Context transferred between agents

Comparisons will benchmark against sequential execution, manual multi-provider workflows, and existing heterogeneous orchestration tools.

---

## System Architecture

V1 is designed as a **modular monolith**: a single Rust application (aside from external provider runtimes and inference processes that inherently run separately) with clear boundaries enforced via the Cargo workspace.

```mermaid
flowchart TD
    U["Terminal interface"] --> A["Application service"]
    A --> B["Account and model management"]
    A --> C["Workflow compiler"]
    B --> D["Policy and quota engine"]
    C --> E["Execution scheduler"]
    D <--> E
    E --> F["Worker runtime"]
    F --> G["Native agents"]
    F --> H["External agents"]
    G --> I["Model providers"]
    H --> J["Agent backends"]
    F --> K["Tools and workspaces"]
    E <--> L["Persistence and events"]
    F --> L
```

### Control Plane vs. Execution Plane

| Control plane | Execution plane |
|---|---|
| Authentication | Model inference |
| Model registry | Agent loops |
| Model profiles | Context construction |
| Workflow compilation | Tool execution |
| Scheduling | External agent processes |
| Policies and quotas | Artifact generation |
| User approvals | Verification |

The control plane decides **what is allowed and what should execute**. The execution plane **performs the work**.

### Component Registry

| Component | Responsibility | Main dependency |
|---|---|---|
| Protocol | Typed requests, events, IDs, and errors | None beyond serialization |
| Identity | Accounts, owners, and workspaces | Protocol |
| Authentication | OAuth, credentials, and token renewal | Identity |
| Providers | Native model and external agent integration | Authentication |
| Registry | Available models and their capabilities | Providers |
| Profiles | User-defined model preferences | Registry |
| Workflow compiler | Parse and validate workflow definitions | Protocol |
| Policy engine | Permissions and deterministic admission rules | Protocol |
| Quota engine | Track usage, reservations, and limits | Providers, policy |
| Scheduler | Dependency-aware resource allocation | Workflow, quota |
| Native agent runtime | Model–tool–observation loop | Providers, tools |
| Context engine | Construct and bound agent context | Protocol |
| Tool engine | Repository and command operations | Policy, workspace |
| Workspace manager | Repository snapshots and isolation | Policy |
| Storage | Durable state and artifact metadata | Protocol |
| Observability | Traces, performance metrics, and events | Protocol |
| Application service | Coordinate all subsystems | Core components |
| CLI | User interaction | Application service |
| Evaluation | Benchmarks, simulations, and correctness testing | Application service |

Components stay isolated from unrelated internals: the scheduler never handles OAuth, and provider adapters never decide workflow execution order.

---

## Multi-Account & Multi-Tenancy Model

| Entity | Meaning |
|---|---|
| User | Owner of the harness installation |
| Tenant | Logical ownership and isolation boundary |
| Workspace | A repository or project belonging to a tenant |
| Provider | OpenAI, Google, Anthropic, or local inference |
| Account | An authenticated provider identity |
| Model | A model available through an account |
| Profile | User-defined configuration for a model |
| Agent | Model profile combined with instructions and permissions |
| Task | Work assigned to an agent |
| Run | An execution instance of a workflow |

```mermaid
erDiagram
    TENANT ||--o{ ACCOUNT : owns
    TENANT ||--o{ WORKSPACE : owns
    TENANT ||--o{ PROFILE : defines
    ACCOUNT ||--o{ MODEL_ENTITLEMENT : provides
    MODEL_ENTITLEMENT ||--o{ PROFILE : configures
    PROFILE ||--o{ AGENT : powers
    WORKSPACE ||--o{ WORKFLOW : contains
    WORKFLOW ||--o{ RUN : executes
    RUN ||--o{ TASK : contains
    AGENT ||--o{ TASK : performs
```

The same underlying model can have multiple entitlements and profiles with distinct credentials, authorization, quotas, and data policies:

```text
openai/personal/sol
openai/work/sol
google/personal/helium
google/college/hydrogen
local/default/qwen
```

| Level | V1 support |
|---|---|
| Multiple providers for one user | Yes |
| Multiple authorized accounts of the same provider | Where the integration supports safe account isolation |
| Multiple mutually untrusted users on one server | No (data model ready, implemented later) |

V1 is **single-user, multi-account**, not a multi-tenant SaaS. Ownership boundaries are still modeled from day one, credentials are never shared implicitly across tenants/workspaces/processes, and multiple accounts must never be used to bypass provider limits.

---

## Authentication & Provider Strategy

Authentication and provider entitlements are the largest feasibility risk in V1.

### Candidate Integration Matrix

| Provider | Authentication | Execution strategy | Quota visibility |
|---|---|---|---|
| ChatGPT | Official OAuth | Native Responses API | Requires validation |
| Codex | Official account authentication | App-server adapter | Documented rate-limit RPC |
| Antigravity | Existing account authentication | ACP | Documented quota commands |
| Claude | Supported Claude Code/SDK integration or API credentials | External adapter or native API | Usage events, subject to support |
| OpenRouter / compatible gateways | Explicit API key candidate | Validate endpoint, model routing and billing before use | Unknown until validated |
| Local models | Local endpoint | Native runtime | Locally measurable resources |

Key findings to date:

- **OpenAI:** Official subscription OAuth integration shares applicable Plus usage limits across applications; a separate client does not imply a separate quota ([OpenAI token sharing docs](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions)).
- **Codex:** The app-server exposes `account/rateLimits/read` with usage percentages, metered bucket identifiers, and reset info ([Codex app-server docs](https://learn.chatgpt.com/docs/app-server)). Whether those values cover a separate native OAuth integration requires testing.
- **Antigravity:** Supports machine-readable quota discovery (`agy usage --json`) and quota refresh in its ACP integration ([Antigravity usage CLI docs](https://antigravity.google/docs/cli/commands/usage/)).
- **Anthropic:** Documents subscription usage for certain Claude Code / Agent SDK workflows, with restrictions on third-party subscription integrations ([Claude account login docs](https://support.claude.com/en/articles/13189465-log-in-to-your-claude-account)). Permitted distribution models must be validated before advertising Claude subscription support.

### Provider Capabilities

Rather than hiding differences behind a lowest-common-denominator interface, providers declare explicit capabilities (preliminary shape):

```rust
pub struct ProviderCapabilities {
    pub model_discovery: bool,
    pub native_inference: bool,
    pub external_agent_execution: bool,
    pub quota_discovery: bool,
    pub token_accounting: bool,
    pub session_resume: bool,
    pub cancellation: bool,
    pub custom_system_prompt: bool,
    pub enforceable_tool_limits: bool,
}
```

Workflows requiring guarantees a backend cannot enforce (such as custom system prompts or enforceable tool limits) must reject that backend or explicitly opt into its limitations.

---

## Quota & Limit Management

### Limit Categories

| Limit | Examples |
|---|---|
| Provider consumption | Requests, subscription allowances |
| Account consumption | Five-hour or weekly quota |
| Shared model-group consumption | Multiple models consuming the same quota bucket |
| Model restrictions | Reserve flagship models for important tasks |
| Rate limits | Requests or tokens per minute |
| Workflow budget | Maximum tokens, duration, or expenditure |
| Task budget | Maximum agent turns and tool calls |
| Concurrency | Maximum simultaneous executions |
| Hardware | Memory and CPU constraints |

### Quota Buckets

Quotas are **not** modeled as a single percentage per model because multiple models may draw from shared account- or group-level buckets (diagram is illustrative):

```mermaid
flowchart TD
    A["Google account"] --> B["Five-hour allowance"]
    A --> C["Weekly allowance"]
    A --> D["Model-group allowance"]
    E["Helium task"] --> B
    E --> C
    E --> D
    F["Hydrogen task"] --> B
    F --> C
```

Each normalized bucket records: `account_id`, `bucket_id`, `scope` (account / model group / model), `used`, `remaining`, `unit` (percent / tokens / requests / credits / currency), `resets_at`, `observed_at`, `source` (provider / local ledger / manual declaration), and `confidence` (known / estimated / stale / unknown). Quota values are never fabricated.

### Programmable Policies

Proposed TOML policy syntax (where "below 40%" means **remaining allowance below 40%**):

```toml
[policy]
allow_paid_api = false
allow_overage_credits = false
max_parallel_agents = 4
unknown_quota = "block"

[[rules]]
name = "preserve-astra"
account = "openai/personal"
model = "astra"
min_remaining_percent = 40
on_violation = "block"

[[rules]]
name = "conserve-opus"
account = "anthropic/personal"
model = "opus"
min_remaining_percent = 50
on_violation = "require_approval"

[[rules]]
name = "google-concurrency"
account = "google/personal"
max_concurrent_agents = 2

[[rules]]
name = "local-memory"
provider = "local"
max_memory_mb = 10000
max_concurrent_agents = 1
```

| Remaining quota | Threshold | Runtime decision |
|---:|---:|---|
| 80% | 40% | Allow, subject to other limits |
| 45% | 40% | Allow |
| 40% | 40% | Allow |
| 35% | 40% | Block |
| Unknown | 40% | Apply `unknown_quota` policy |
| Exhausted | 40% | Reject until available |

### Atomic Reservations

To prevent concurrent workers from oversubscribing the same observed quota, admission uses reservations:

```mermaid
sequenceDiagram
    participant S as Scheduler
    participant Q as Quota engine
    participant W as Worker
    S->>Q: Request reservation
    Q->>Q: Atomic admission check
    Q-->>S: Reservation granted
    S->>W: Start task
    W-->>Q: Report consumption
    W-->>S: Complete task
    S->>Q: Reconcile reservation
```

**Important boundary:** Locally controlled budgets can be enforced strictly. Provider-reported thresholds reflect the latest observation, and predicted subscription consumption is an estimate because external usage and proprietary metering can change quota out-of-band. Formal proofs preserve this distinction.

---

## Programmable Workflows

Workflows use a declarative **TOML** format — readable, well-supported in Rust, and free of arbitrary executable expressions in V1.

```toml
version = 1
name = "repository-review"

[agents.explorer]
profile = "luna"
system = "Explore the affected repository components."
permissions = ["read", "search"]

[agents.reviewer]
profile = "helium"
system = "Find correctness issues and regressions."
permissions = ["read", "search"]

[agents.security]
profile = "sol"
system = "Identify security issues with supporting evidence."
permissions = ["read", "search"]

[agents.supervisor]
profile = "astra"
system = "Consolidate and prioritize validated findings."

[tasks.explore]
agent = "explorer"
prompt = "Analyze the current Git diff."

[tasks.review]
agent = "reviewer"
depends_on = ["explore"]
inputs = ["explore.output"]
prompt = "Review affected components."

[tasks.audit]
agent = "security"
depends_on = ["explore"]
inputs = ["explore.output"]
prompt = "Audit the changes."

[tasks.summarize]
agent = "supervisor"
depends_on = ["review", "audit"]
inputs = ["review.output", "audit.output"]
prompt = "Produce the final report."

[workflow]
output = "summarize"
max_parallel = 3
timeout_seconds = 900
```

```mermaid
flowchart TD
    A["Luna: Explore"] --> B["Helium: Review"]
    A --> C["Sol: Audit"]
    B --> D["Astra: Summarize"]
    C --> D
```

`depends_on` defines **execution ordering**, while `inputs` explicitly declares **which predecessor artifacts are passed downstream**. Upstream transcripts are never injected implicitly.

### Compilation & Primitives

The compiler validates workflows without any model calls:

1. Syntax validation
2. Schema validation
3. Agent and profile resolution
4. Capability checking
5. Dependency resolution
6. Cycle detection
7. Artifact-reference validation
8. Static policy checks
9. Execution-plan construction

Runtime quota and availability checks run again immediately before task dispatch.

| Primitive | V1 |
|---|---|
| Sequential / parallel execution & join | Yes |
| Explicit artifact passing | Yes |
| Timeout & cancellation | Yes |
| Bounded retry | Yes |
| Manual approval & user-authorized fallback | Yes |
| Dynamic graph modification | No |
| Arbitrary expressions | No |
| Unbounded loops | No |

---

## Autonomy, Policy Hierarchy & CLI

Workflow autonomy is separate from agent autonomy. The user chooses the maximum authorized level; neither workflows, agents, nor models can escalate themselves.

| Autonomy level | Behavior |
|---|---|
| **A0** | Inference only; no tools |
| **A1** | Read-only repository operations |
| **A2** | Workspace-scoped modifications |
| **A3** | Authorized command execution and testing |
| **A4** | Approved external side effects |

```mermaid
flowchart TD
    A["Installation hard limits"] --> B["User policy"]
    B --> C["Workspace policy"]
    C --> D["Workflow policy"]
    D --> E["Agent capabilities"]
    E --> F["Task permissions"]
```

Effective permissions are the **intersection** of applicable grants, with explicit denies taking precedence. Provider inference network access is treated separately from tool network access.

### Planned CLI Commands

| Command | Purpose |
|---|---|
| `harness account login` / `list` / `logout` | Manage connected accounts |
| `harness models sync` | Refresh model availability |
| `harness quota refresh` / `status` | Refresh and inspect observable provider limits |
| `harness profile create` | Create reusable model configuration |
| `harness workflow validate` / `plan` | Validate DAG and preview tasks, models, and dependencies before spending quota |
| `harness run` | Start execution (foreground in V1; daemon planned next) |
| `harness status` / `logs` | Inspect progress and execution history |
| `harness pause` / `cancel` | Stop new dispatches or cancel running execution |
| `harness approve` | Authorize a pending action |
| `harness policy explain` | Explain why execution was allowed or blocked |

---

## Repository Structure & Tech Stack

This is the **target** layout; crates will be created incrementally as their responsibilities become necessary (no empty layers).

```text
harness/
├── Cargo.toml
├── rust-toolchain.toml
├── rustfmt.toml
├── clippy.toml
├── deny.toml
├── AGENTS.md
├── .cargo/config.toml
├── .agents/skills/            # OpenSpec + project-specific Agent Skills
├── crates/
│   ├── harness-protocol/      # IDs, accounts, models, tasks, events, artifacts, errors
│   ├── harness-workflow/      # Schema, parser, compiler, validation, graph, expressions
│   ├── harness-providers/     # Capabilities, inference, external agents, auth, provider adapters
│   ├── harness-policy/        # Permissions, capabilities, quota, budgets, admission, approvals
│   ├── harness-core/          # App service, accounts, registry, profiles, scheduler, execution, sessions, recovery, telemetry
│   ├── harness-agent/         # Runtime, state, context, prompts, inference, verification
│   ├── harness-tools/         # Registry, filesystem, search, git, shell, workspace
│   ├── harness-storage/       # SQLite migrations and persistence
│   ├── harness-cli/           # CLI entrypoint, commands, output
│   └── harness-eval/          # Benchmarks and evaluation suites
├── formal/                    # Lean 4 + Lake project (Workflow, Scheduler, Authorization, Quota, Invariants)
├── openspec/                  # config.yaml, canonical specs/, changes/, archive/
├── research/                  # R01–R08 research tracks
├── docs/                      # architecture/, adr/, threat-model.md, assumptions.md
├── examples/                  # profiles/, agents/, policies/, workflows/
├── tests/                     # fixtures/, contract/, integration/
├── benchmarks/                # datasets/, workloads/, results/
└── .github/workflows/         # ci.yml, release.yml
```

### Crate Dependency Graph

```mermaid
flowchart TD
    A["harness-cli"] --> B["harness-core"]
    C["harness-eval"] --> B
    B --> D["harness-workflow"]
    B --> E["harness-agent"]
    B --> F["harness-storage"]
    B --> G["harness-policy"]
    E --> H["harness-providers"]
    E --> I["harness-tools"]
    I --> G
    D --> J["harness-protocol"]
    F --> J
    G --> J
    H --> J
```

### Technology Shortlist

- **Language & Cargo:** Rust 2024 edition with explicit Cargo resolver 3 ([Rust Edition Guide](https://doc.rust-lang.org/beta/edition-guide/rust-2024/cargo-resolver.html))
- **Async & networking:** `tokio`, `tokio-util`, `reqwest`, `rustls`, `eventsource-stream`
- **Config & serialization:** `serde`, `serde_json`, `toml`
- **Auth & secrets:** `oauth2`, OIDC/JWT validation, OS keyring or protected headless secret storage
- **Persistence & CLI:** SQLite (`rusqlite`), `clap`, `thiserror`, `anyhow` (at app boundaries)
- **Search & graphs:** `grep`, `ignore`, small custom DAG or `petgraph` (Tree-sitter later)
- **Observability & testing:** `tracing`, Criterion, `proptest`, Loom, `cargo-audit`, `cargo-deny`
- **Verification & spec:** Lean 4 / Lake, [OpenSpec](https://github.com/Fission-AI/OpenSpec), GitHub Actions

**Explicitly avoided in V1:** Redis, PostgreSQL, Kubernetes, microservices, large agent frameworks, custom protocols where standards exist, and premature allocator/unsafe optimizations.

---

## OpenSpec & Agent Skills

[OpenSpec](https://github.com/Fission-AI/OpenSpec) serves as the source of truth for behavior ([getting started](https://github.com/Fission-AI/OpenSpec/blob/main/docs/getting-started.md), [supported tools](https://github.com/Fission-AI/OpenSpec/blob/main/docs/supported-tools.md)). Each change flows through:

```mermaid
flowchart LR
    A["Research"] --> B["Proposal"]
    B --> C["Specifications and design"]
    C --> D["Implementation tasks"]
    D --> E["Code and verification"]
    E --> F["Archive"]
```

Planned canonical capabilities for the currently empty directory `openspec/specs/` (`provider-authentication`, `account-isolation`, `model-discovery`, `model-profiles`, `quota-accounting`, `policy-engine`, `workflow-language`, `workflow-validation`, `task-scheduling`, `agent-execution`, `context-management`, `workspace-isolation`, `artifact-management`, `execution-persistence`, `observability`, `user-control`).

Planned OpenSpec change sequence:

| Order | Change | Deliverable |
|---:|---|---|
| 00 | `validate-provider-assumptions` | Research prototypes |
| 01 | `bootstrap-workspace` | Cargo workspace, CI, and conventions |
| 02 | `define-domain-protocol` | Shared IDs, events, and types |
| 03 | `add-account-authentication` | Secure account lifecycle |
| 04 | `add-model-discovery` | Account-specific model registry |
| 05 | `add-model-profiles` | User-defined configurations |
| 06 | `add-provider-adapters` | Uniform execution interfaces |
| 07 | `add-quota-observability` | Provider quota normalization |
| 08 | `add-policy-engine` | Deterministic authorization |
| 09 | `add-workflow-language` | Declarative workflow format |
| 10 | `add-workflow-compiler` | DAG validation |
| 11 | `add-execution-scheduler` | Dependency-aware concurrency |
| 12 | `add-native-agent-runtime` | Direct model–tool loop |
| 13 | `add-tool-and-workspace-engine` | Controlled repository operations |
| 14 | `add-artifacts-and-persistence` | State and result storage |
| 15 | `add-user-execution-controls` | Approvals, cancellation, and inspection |
| 16 | `add-formal-invariants` | Lean proofs and conformance tests |
| 17 | `add-evaluation-suite` | Reproducible benchmarks |

Deferred project-specific skills (following the [Agent Skills](https://agentskills.io/) format) are planned after evidence review: `rust-architecture`, `provider-integration`, `async-runtime`, `quota-engineering`, `workflow-engineering`, `security-review`, `lean-verification`, and `benchmark-engineering`.

---

## Formal Verification (Lean 4)

`formal/Harness/` will model five critical state-machine invariants alongside the Rust implementation, linked via shared test vectors and conformance tests:

| Invariant | Proposed theorem | Desired guarantee |
|---|---|---|
| Dependency safety | `dependencies_satisfied_before_dispatch` | A task cannot start before required predecessors succeed |
| Capability monotonicity | `child_capabilities_subset` | A task cannot acquire unauthorized permissions |
| Budget conservation | `reservations_preserve_budget` | Local reservations cannot exceed authorized local budgets |
| Tenant isolation | `cross_tenant_access_denied` | Formal authorization rejects cross-owner resource access |
| Terminal-state safety | `terminal_state_cannot_dispatch` | A cancelled or completed task cannot initiate new work |

Lean verifies the **formal model** — it does not automatically prove the correctness of SQLite, third-party CLIs, provider quota reporting, or OS sandboxing.

---

## Research Roadmap

| ID | Track | Core question | Priority |
|---|---|---|---|
| **R01** | Authentication & entitlements | How can we legitimately consume existing subscriptions? | P0 |
| **R02** | Model discovery & quota management | What account and model information is actually observable? | P0 |
| **R03** | Workflow languages & execution | How should users program composable workflows? | P0 |
| **R04** | Native agent runtime | How do we implement inference, tools, context, and termination? | P0 |
| **R05** | Scheduling & concurrency | How do we maximize throughput under constraints? | P0 |
| **R06** | Security & tenant isolation | How do we protect credentials, repositories, and execution environments? | P0 |
| **R07** | Formal methods | Which invariants should be proven using Lean? | P1 |
| **R08** | Performance & evaluation | How do we demonstrate meaningful improvements? | P1 |

Each track produces documented findings, confirmed vs. unconfirmed assumptions, small technical experiments where docs are insufficient, an ADR, and derived OpenSpec specifications.

### Systems Worth Studying

| System | Focus |
|---|---|
| [Codex](https://github.com/openai/codex) | Rust agent architecture, provider integration, sessions, and permissions |
| [OpenCode](https://github.com/anomalyco/opencode) | Multi-provider agent configurations and model discovery |
| [Pi](https://pi.dev/) | Minimal agent loops and context efficiency |
| [Tutti](https://github.com/nutthouse/tutti) | Declarative coding-agent workflows and worktree management |
| [Agent Pool MCP](https://github.com/rnd-pro/agent-pool-mcp) | Cross-provider execution and delegation |
| [Antigravity Dynamic Workflows](https://antigravity.google/docs/dynamic-workflows/) | Programmable sequential and parallel agent execution |
| [Temporal](https://temporal.io/) | Durable execution, retries, and workflow lifecycle design |
| [OpenSpec](https://github.com/Fission-AI/OpenSpec) | Specification-driven development |

---

## Assumption Register

| Assumption | Status | Validation method |
|---|---|---|
| ChatGPT OAuth supports native inference | Documented | Complete an authorized inference request |
| All desired ChatGPT models are accessible | Unverified | Account-specific model discovery |
| OAuth integration supports required native tools | Partially documented | Execute function-calling tests |
| Exact subscription quota is observable | Not universally true | Inspect supported provider interfaces |
| Antigravity ACP supports required model selection | Documented in principle | Multi-session prototype |
| Multiple Google accounts run concurrently with isolated credentials | Unverified | Account-isolation experiment |
| Third-party Claude subscription integration is permitted | Restricted | Confirm supported integration policy |
| Models in one provider have independent quotas | False as a general assumption | Discover shared metering buckets |
| Agent cancellation stops all associated processes | Unverified | Adversarial cancellation tests |
| Git worktrees provide security isolation | False | Separate OS-level controls required |
| Deterministic scheduling means deterministic responses | False | Models remain nondeterministic |
| More workers increase useful throughput | Unverified | Controlled concurrency benchmarks |
| Rust makes inference faster | False as a general assumption | Profile orchestration vs. inference |
| Arbitrary external system prompts are enforceable | Backend-dependent | Provider capability tests |
| Provider-side budget overshoot can always be prevented | False | Best-effort admission plus provider enforcement |

---

## Immediate Next Steps

Use the [assumptions register](docs/assumptions.md) and [ordered checklist](openspec/changes/allow-bounded-delegation/tasks.md) for the R01/R02 review. OpenSpec is initialized. The [Lean model](formal/README.md) exists independently. Rust conformance and live cross-provider orchestration remain unverified.

| Stage | Skills needed | Evidence of readiness |
|---|---|---|
| Now | Existing research-spike and OpenSpec skills, OAuth, protocol tracing, Linux process isolation | Redacted per-account capability matrix with blocked routes and host limits |
| After review | Rust ownership, typed state machines, TOML validation, async cancellation, transactional accounting | Offline replay of every review selection and failure case |
| Before live use | Provider integration, sandbox testing, Lean correspondence, benchmark design | Denial tests, vector agreement and approved comparison runs |

The owner decides the workflow semantics and acceptable trade-offs. The coding agent implements reviewed slices in Rust and returns tests, measured results and unresolved risks. Treat the component and crate lists above as candidates until review.
