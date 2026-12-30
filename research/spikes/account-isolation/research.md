# Spike: Account Isolation & Quota Architecture (Cross-Provider)

- **Date:** 2026-12-21
- **Track:** R01 / R02 (Cross-cutting architecture feasibility)
- **Worker:** Worker D (`isolation-architect`)
- **Assumptions Addressed:** **A04, A07, A09, A12, A13** (primary); cross-cutting references to **A01, A02, A03, A05, A06, A08, A10, A11**
- **Outcome:** **Scoped / Inconclusive pending live spikes** — Standards-backed isolation, storage, and SQLite reservation foundations are `DOCUMENTED` (`E1`), while provider-specific multi-account isolation, quota schemas, and cross-client bucket coupling remain `UNVERIFIED` / `CONDITIONAL` pending executable spikes (no `E2`/`E3` claims).
- **Status Boundary:** **Research only.** This document does **not** freeze the architecture, define canonical OpenSpec behavior, create ADRs, or scaffold the Cargo workspace. All design sketches below are **hypotheses** for post-R01/R02 review.

---

## Method, Epistemic Standards & Constraints

- **Date accessed:** `2026-12-21` (via web-grounded primary documentation lookups; no live provider OAuth logins, inference requests, credential extraction, or package installs were executed).
- **Evidence levels used (strictly capped at `E0`/`E1`):**
  - `E0` — Unverified assumption, hypothesis, or inference not yet backed by primary docs or runtime tests.
  - `E1` — Documented in official specifications, RFCs, OS/kernel/database manuals, official provider terms, or inspected open-source project documentation.
  - `E2` / `E3` — **Never claimed in this document** (requires live reproducible experiments / production telemetry).
- **Capability states:** `DOCUMENTED` | `CONDITIONAL` | `UNVERIFIED` | `UNSUPPORTED` | `INCONCLUSIVE` | `RESTRICTED`.
- **Fixed V1 constraints honored:** Rust 2024 modular monolith (Lean 4 formal verification later); single-user multi-account with explicit tenant/owner boundaries; resource-constrained headless Linux target (minimal dependencies/footprint); deterministic user-programmed TOML workflows with quota/policy enforcement; no autonomous LLM planning or model selection; original architecture (references below are for comparative lessons, not copying).
- **Model name note:** Initially treated as placeholder labels during isolated research; **cross-worker verification (#6, #7, #8)** confirms these map to real Dec 2026 provider models (OpenAI `gpt-6.3-astra`/`gpt-6.2-astra`/`gpt-6-astra`, Google `gemini-helium-{xhigh,high,medium,low}`, Anthropic `claude-opus-5-5` / Antigravity `claude-opus-5-5-*`). Keep policy bindings pinned to exact verified provider slugs, never fuzzy display names.
- **Note on direct source inspection:** Primary RFC/man/SQLite/provider URLs were corroborated through web-search-grounded summaries on `2026-12-21`. Before finalizing ADRs or security-critical implementations (e.g., exact SQLite VFS behavior on the target laptop's filesystem/kernel, exact RFC 9700 §4.14 grace-window wording, or exact provider ToS clause numbering), fetch and archive raw snapshots of the cited sections directly.

---

## Summary of Assumption Impact (`docs/assumptions.md`)

| ID | Track | Summary | Pre-spike State (E0/E1) | Key Architectural Finding |
|---|---|---|---|---|
| **A04** | R01 | Multiple Google accounts run concurrently with isolated credentials | **Unverified** (`E0`) | Possible **in principle** only if each subprocess/client gets isolated env/config dirs, cookies/TLS/HTTP pools, and non-overlapping lock/state paths; external CLI/ACP daemons may read shared home/keyring state. Requires live isolation spike (**S09**; Google `agy`-specific isolation check is **S06**). |
| **A07** | R01 | Headless Linux secret storage safely isolates per-account tokens | **Conditional** (`E1`) | Desktop Secret Service (`org.freedesktop.secrets`) frequently blocks/fails without PAM unlock or graphical prompt agent. Viable headless primitives exist (`systemd-creds`, encrypted vault file using `age`/AEAD with `0600`/`0700`, Linux kernel keyring with strict UID quota caveats), but **same-UID subprocesses share OS discretionary access unless sandboxed**. |
| **A09** | R02 | Exact subscription quota is observable across providers | **Unverified / Not universally true** (`E0`/`E1`) | No universal cross-provider quota API standard exists. Architecture must represent `Unknown`, `Stale`, `Estimated`, and `ProviderReported` distinctly rather than fabricating exact percentages. |
| **A12** | R02 | Models in one provider have independent quotas | **Refuted at `E1` (primary pools)** | Cross-worker `E1` docs (#6, #7, #8) refute independence for primary pools across all three providers (OpenAI 5h+weekly/Pro weekly, Google shared Gemini pool, Anthropic `five_hour`+`seven_day` + per-model weekly caps). Quota schemas must model shared hierarchical/DAG bucket-to-model relationships; live bucket schemas still pending **S04**/**S07**/**S08**. |
| **A13** | R02 | Provider-side budget overshoot can always be prevented locally | **Refuted as a hard guarantee / Scoped** (`E1` boundary) | Fundamentally impossible when out-of-band clients (web UI, IDE, mobile, other hosts) share the subscription or when token cost is only known post-completion. Lean 4 proofs must explicitly bound guarantees to the **local admission & ledger state machine**. |

Cross-cutting touchpoints: **A01/A02/A03** (auth & protocol capability variance), **A05** (Anthropic subscription terms / third-party integration `RESTRICTED`), **A06** (system prompt enforceability variance), **A08/A10/A11** (account-specific discovery & quota cross-visibility).

---

## Primary Standards & Reference Matrix (Structured Evidence Log)

> **Evidence Note:** Every row below records a documented standard, official manual, or repository fact (`E1`) distinct from `harness` design hypotheses (`E0`).

| # | Finding / Capability | Official Source URL | Relevant Section | Accessed | Version Req. | Evidence | State | Implications for `harness` | Remaining Unknowns |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Public clients must use PKCE (`S256`) for auth code flows; refresh tokens for public clients must be sender-constrained or rotated; reuse detection revokes token family | https://www.rfc-editor.org/rfc/rfc9700 | BCP 240; §2.1.1, §2.2.2, §4.14 | 2026-12-21 | Published Jan 2025 | `E1` | `DOCUMENTED` | Refresh token races across concurrent processes risk **entire session revocation**. Requires cross-process single-flight locking + atomic persist. | Whether each target provider implements a rotation grace window or immediate family revocation. |
| 2 | Native apps must use external user-agents + PKCE; loopback redirects must use IP literals (`127.0.0.1` / `[::1]`) and allow dynamic ephemeral ports | https://www.rfc-editor.org/rfc/rfc8252 | BCP 212; §7.3 (Loopback Interface Redirection) | 2026-12-21 | Published Oct 2017 | `E1` | `DOCUMENTED` | Headless SSH login can use SSH port forwarding to loopback literal (if provider allows dynamic port) or Device Flow; avoid `localhost` string. | Which providers accept arbitrary loopback ports vs fixed redirect URIs. |
| 3 | PKCE protects public clients from auth code interception using `code_verifier` / `code_challenge` (`S256`) | https://www.rfc-editor.org/rfc/rfc7636 | Standards Track (full spec) | 2026-12-21 | Published Sep 2015 | `E1` | `DOCUMENTED` | Store PKCE verifier strictly in-memory/ephemeral session tied to single login attempt; never log or persist after exchange. | None at protocol level. |
| 4 | Device Authorization Grant enables browserless/input-constrained devices to authorize via secondary device | https://www.rfc-editor.org/rfc/rfc8628 | Standards Track (full spec) | 2026-12-21 | Published Aug 2019 | `E1` | `DOCUMENTED` | Best UX for headless broken-display laptop **where provider supports it**; must fall back to documented loopback/SSH flow otherwise. | Exact Device Flow support per provider (OpenAI / Google / Anthropic). |
| 5 | OAuth 2.1 consolidates RFC 6749/6750/PKCE, drops Implicit & ROPC, mandates exact redirect URI matching | https://datatracker.ietf.org/doc/draft-ietf-oauth-v2-1/ | Active Internet-Draft (`draft-ietf-oauth-v2-1-18`) | 2026-12-21 | Draft Dec 2026 | `E1` | `CONDITIONAL` | Align client design with OAuth 2.1 direction (PKCE mandatory, no bearer tokens in query strings), but note it is still an Internet-Draft, not a final RFC. | Final RFC publication timeline and provider adoption. |
| 6 | OIDC `(iss, sub)` is the sole stable, non-reassigned user identifier; `email` is explicitly mutable and reusable | https://openid.net/specs/openid-connect-core-1_0.html | §5.7 (Claim Stability and Uniqueness) | 2026-12-21 | Core 1.0 | `E1` | `DOCUMENTED` | Never key accounts, DB rows, vaults, or ACLs by `email` or display name; key by `(provider_id, iss, sub)` (+ org/workspace ID). | Whether every provider exposes stable `iss`+`sub` and org/workspace IDs in tokens or CLI output. |
| 7 | `systemd-creds` encrypts credentials with AES-256-GCM bound to host secret (`/var/lib/systemd/credential.secret`), TPM2, or auto; supports `--user`/`--uid=` and `LoadCredentialEncrypted=` | https://www.freedesktop.org/software/systemd/man/latest/systemd-creds.html | `encrypt`, `decrypt`, `setup`, `list`/`cat`; see also `systemd.exec(5)` | 2026-12-21 | systemd >= 250 | `E1` | `CONDITIONAL` | Strong option for headless systemd-managed daemon secrets (especially with TPM2); **cannot** natively hold dynamically rotating per-account OAuth tokens without wrapper encryption/re-provisioning. | Whether target old laptop has TPM2, systemd version >= 250, and user-unit credential support. |
| 8 | Linux kernel keyrings (`_ses`, `_uid_ses.<UID>`, persistent keyring) have per-UID quotas (`maxkeys`=200, `maxbytes`=20,000 non-root default) and non-PAM daemon session caveats | https://man7.org/linux/man-pages/man7/keyrings.7.html | `session-keyring(7)`, `persistent-keyring(7)`, `/proc/sys/kernel/keys/` | 2026-12-21 | Linux kernel (varies) | `E1` | `CONDITIONAL` | Volatile (in-RAM, lost on reboot); small payload cap triggers `EDQUOT`; non-PAM daemons risk falling back to `_uid_ses.<UID>` unless `KeyringMode=private` is set. Poor fit as sole durable OAuth store. | Exact `maxbytes` on target laptop; token size (JWTs can exceed several KB each). |
| 9 | Secret Service API uses D-Bus (`org.freedesktop.secrets`); locked collections return `org.freedesktop.Secret.Prompt` object path | https://specifications.freedesktop.org/secret-service/latest/ | `Service.OpenSession`, `Service.Unlock`, `Prompt` | 2026-12-21 | Spec latest | `E1` | `CONDITIONAL` | Fails or hangs on headless Linux when no desktop keyring daemon is running or collection is locked without PAM unlock / TUI prompt handler. Optional backend only, never mandatory. | Whether user's headless laptop runs `gnome-keyring`/PAM unlock or no D-Bus session bus at all. |
| 10 | `age` file encryption format uses X25519 / scrypt, HKDF-SHA-256, and chunked ChaCha20-Poly1305 AEAD (`STREAM`) | https://c2sp.org/age | Core Format Spec (Recipients, `scrypt`, Payload) | 2026-12-21 | v1 | `E1` | `DOCUMENTED` | Simple, minimal-dependency encrypted-at-rest vault candidate for headless Linux (`0700` dir, `0600` file), though passphrase unlock vs unattended boot trade-off remains. (Note: `age` specifies 96-bit ChaCha20-Poly1305 in `STREAM`, distinct from standalone XChaCha20-Poly1305.) | Passphrase/key-unseal UX on reboot for headless deployment. |
| 11 | Rust `zeroize` uses volatile writes + optimization barriers, but cannot erase copies paged to **swap** or written to **core dumps**; Linux `prctl(PR_SET_DUMPABLE, 0)` disables core dumps | https://docs.rs/zeroize/latest/zeroize/ ; https://man7.org/linux/man-pages/man2/prctl.2.html | Crate docs; `PR_SET_DUMPABLE` | 2026-12-21 | Current Linux / Rust | `E1` | `DOCUMENTED` | Pair in-memory zeroization with `PR_SET_DUMPABLE=0` (and consider `mlock` for KEK/master key), while recognizing `swap`/hibernation/kernel memory remain OS-level assumptions. | Whether target laptop uses encrypted swap or no swap (`swapoff`). |
| 12 | SQLite WAL allows concurrent readers + single writer on **same host only** (uses `-shm`); incompatible with NFS/SMB; `synchronous=NORMAL` is crash-safe in WAL but can roll back last commits on OS power loss (`FULL` syncs every commit) | https://www.sqlite.org/wal.html ; https://www.sqlite.org/pragma.html | Overview, Same-Host/Shm, Checkpointing, `PRAGMA synchronous` | 2026-12-21 | SQLite 3.7+ | `E1` | `DOCUMENTED` | Viable for headless single-host `harness` ledger on local disk. Must monitor checkpoint starvation from long-lived readers. For hard durability of quota reservations across power loss, evaluate `synchronous=FULL` vs `NORMAL`. | Target laptop filesystem (ext4/btrfs/f2fs) fsync latency and power-loss requirements. |
| 13 | Default `BEGIN` (`DEFERRED`) upgrading read->write triggers immediate `SQLITE_BUSY` / `SQLITE_BUSY_SNAPSHOT`, **ignoring `busy_timeout`**; `BEGIN IMMEDIATE` acquires `RESERVED` lock upfront and **respects `busy_timeout`** | https://www.sqlite.org/lang_transaction.html ; https://www.sqlite.org/isolation.html | Deferred/Immediate/Exclusive; Snapshot Isolation | 2026-12-21 | SQLite 3.x | `E1` | `DOCUMENTED` | **Mandatory rule:** All reservation/ledger write transactions must use `BEGIN IMMEDIATE` (or single-statement atomic `UPDATE ... RETURNING`) with `PRAGMA busy_timeout`. | Expected write contention profile under parallel workflows/subagents on old CPU/SSD. |
| 14 | POSIX advisory locks are dropped process-wide on **any** `close()` of an FD referencing the same inode, and carrying open DB connections across `fork()` risks corruption | https://www.sqlite.org/howtocorrupt.html | §2.2 (POSIX advisory locking) & separate `fork()` section | 2026-12-21 | POSIX / Linux | `E1` | `DOCUMENTED` | Never share SQLite connections across `fork()`, and never let arbitrary code in the `harness` process open/close the DB file directly. Keep single-process daemon ownership. | None at SQLite level. |
| 15 | HTTP `429 Too Many Requests` signals rate limiting and may include `Retry-After`; `Retry-After` accepts delay-seconds (integer) or HTTP-date (GMT) | https://www.rfc-editor.org/rfc/rfc6585 ; https://www.rfc-editor.org/rfc/rfc9110 | RFC 6585 §4; RFC 9110 §10.2.3 | 2026-12-21 | RFC 6585 (2012), RFC 9110 (2022) | `E1` | `DOCUMENTED` | Parse both `Retry-After` syntaxes; normalize to monotonic deadline using local clock + optional HTTP `Date` skew check. RFC 6585 does not standardize bucket identity or quota scope. | Provider-specific non-standard headers (e.g., reset epoch/ISO formats). |
| 16 | Exponential backoff without jitter causes synchronized thundering herds; Full/Equal/Decorrelated Jitter break synchronization | https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/ | Marc Brooker (2015) — Full, Equal, Decorrelated Jitter | 2026-12-21 | Architecture pattern | `E1` | `DOCUMENTED` | Apply jitter to retryable transient failures (5xx / un-hinted 429); **do not** retry before a provider-reported `Retry-After` / reset deadline. | Optimal cap and max-retry bounds per provider. |
| 17 | `git worktree` shares `.git/objects`, refs, `.git/config`, and `.git/hooks` across linked worktrees | https://git-scm.com/docs/git-worktree | Description / Shared repository internals | 2026-12-21 | Git modern | `E1` | `DOCUMENTED` | **`git worktree` is NOT a security sandbox.** An agent with write access to the shared `.git/` dir can tamper with hooks/config and affect other worktrees or host git runs. | Whether full isolated clones or read-only/unmounted `.git/hooks` via `bwrap` are needed per threat model. |
| 18 | Git reads system config unless `GIT_CONFIG_NOSYSTEM=1`; `GIT_TERMINAL_PROMPT=0` disables terminal credential prompts; `git-credential` defines helper `fill`/`approve`/`reject` | https://git-scm.com/docs/git-credential ; https://git-scm.com/docs/git-config | Environment variables (`GIT_CONFIG_NOSYSTEM`, `GIT_TERMINAL_PROMPT`, `GIT_CONFIG_GLOBAL`) | 2026-12-21 | Git modern | `E1` | `DOCUMENTED` | Scrub/override git env when spawning external agents so ambient credentials or `/etc/gitconfig` helpers do not leak across accounts or hang headless processes. | Whether spawned CLI tools reset or inherit these vars internally. |
| 19 | Landlock LSM provides unprivileged, stackable filesystem/network access control (FS from Linux 5.13; truncation 6.2; TCP network rules ABI v4 in Linux 6.7) | https://docs.kernel.org/userspace-api/landlock.html | Userspace API / ABI history | 2026-12-21 | Linux >= 5.13 (net >= 6.7) | `E1` | `CONDITIONAL` | Low-footprint Rust-friendly Linux sandboxing option **without root**. Must probe kernel ABI at runtime; degrade explicitly (never silently) if unsupported. | Target old laptop's exact Linux kernel version & distro Landlock enablement. |
| 20 | Bubblewrap (`bwrap`) constructs unprivileged mount/user/PID/net namespaces; distro policies (e.g., Ubuntu AppArmor) may restrict unprivileged user namespaces | https://github.com/containers/bubblewrap | Project README / namespace design | 2026-12-21 | Linux with userns | `E1` | `CONDITIONAL` | Strong external-CLI isolation wrapper (hide `~/.codex`, `~/.pi`, host `$HOME`, bind only assigned workspace + scratch config dir). Verify distro userns policy on target host. | Whether target laptop permits unprivileged userns or requires `systemd-run` / Landlock fallback. |
| 21 | `systemd-run --user` spawns transient units inside dedicated cgroups for resource caps and clean process-tree teardown | https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html | Transient service/scope units | 2026-12-21 | systemd user mgr | `E1` | `CONDITIONAL` | Useful for orphan-proof subprocess tree termination (cgroup kill) and RAM/CPU caps on an old laptop. | User lingering (`loginctl enable-linger`) and cgroups v2 delegation on target laptop. |
| 22 | Temporal separates deterministic workflow state from non-deterministic Activities, uses heartbeats for liveness & cooperative cancellation, and provides declarative retry policies with `Start-To-Close`/`Heartbeat` timeouts | https://docs.temporal.io/ | Workflows, Activities, Heartbeats, Cancellation, Timeouts | 2026-12-21 | Conceptual reference | `E1` | `DOCUMENTED` | Borrow **concepts** (pure deterministic admission/state machine vs side-effecting provider Activities, heartbeat-driven lease expiry, cooperative cancellation) without adopting Temporal server overhead on headless laptop. | Exact heartbeat interval vs SQLite write load on old hardware. |
| 23 | OpenAI Terms prohibit circumventing rate limits/restrictions or credential sharing; no explicit numeric cap on separate accounts | https://openai.com/policies/terms-of-use/ | Usage restrictions / Prohibited conduct | 2026-12-21 | Accessed 2026-12-21 | `E1` | `RESTRICTED` | Automated multi-account rotation/pooling to evade subscription caps is policy-violating risk. Enforce explicit user-directed account selection; block auto-failover to another account. | Exact interplay with `siwc` open-source token sharing docs (Worker A owns deep dive). |
| 24 | Anthropic Consumer Terms prohibit credential sharing; commercial/API terms are separate; automated rotation of consumer plans to evade limits triggers enforcement risk | https://www.anthropic.com/legal/consumer-terms | Account & acceptable use | 2026-12-21 | Accessed 2026-12-21 | `E1` | `RESTRICTED` | Cross-check with **A05** (Worker C owns deep dive, #8). Do **not** assume consumer Claude subscription pooling or third-party proxying is permitted. | Exact official Claude Code / Agent SDK third-party terms status. |
| 25 | Google separates consumer Terms from Gemini API Additional Terms (developer API use, project/user quotas `RPM`/`TPM`/`RPD`); API evasion triggers `429 RESOURCE_EXHAUSTED` / enforcement | https://policies.google.com/terms ; https://ai.google.dev/gemini-api/terms | Use restrictions & quota enforcement | 2026-12-21 | Accessed 2026-12-21 | `E1` | `RESTRICTED` | Strictly separate consumer/Antigravity paths from paid Gemini API paths; never auto-rotate Google accounts on quota exhaustion. | Exact Antigravity consumer vs enterprise multi-account policy (Worker B owns deep dive, #6). |

### Comparative Open-Source Orchestration References (Do Not Copy — Lessons Only)

| System | Repo / Source | Verified Credential & Isolation Pattern (`E1`, 2026-12-21) | Key Architectural Lesson for `harness` |
|---|---|---|---|
| **OpenAI Codex** | https://github.com/openai/codex ; https://learn.chatgpt.com/docs/app-server | Centralizes state in `CODEX_HOME` (default `~/.codex/`: `config.toml`, `auth.json`); supports JSON-RPC/WebSocket `app-server` and `codex sandbox --permission-profile`. | External CLI backends store config+auth in a single root env var (`CODEX_HOME`); overriding it per account is essential to avoid colliding `auth.json` files. |
| **OpenCode** | https://github.com/anomalyco/opencode (formerly `sst/opencode`); https://opencode.ai/ | Multi-provider via `/connect` + API/OAuth config; separates `build` (full access) vs `plan` (read-only) agents and isolates subagent context windows. | Context/role isolation (`plan` vs `build`) is distinct from OS credential isolation; multi-auth profile switching needs explicit binding per task rather than ambient global active profile. |
| **Pi (`pi-mono` / `pi-coding-agent`)** | https://github.com/badlogic/pi-mono (also referenced as `earendil-works/pi`) | Stores global state in `~/.pi/agent/` (override: `PI_CODING_AGENT_DIR`), with `auth.json`, `settings.json`, `models.json`, `trust.json`; ignores repo-local `.pi/mcp.json` until project is explicitly trusted. | Explicit repository trust gating (`trust.json`) prevents malicious repos from silently activating MCP servers or tools; env-overridable state root enables per-account separation. |
| **Tutti** | https://github.com/tutti-os/tutti | CLI credentials in `~/.config/tutti-ops/config.json` (`0600`) or `TUTTI_ADMIN_TOKEN`; VPN keys in `700`/`600` dirs; daemon tracks `auth status`/`auth logout`; blocks credential forwarding on cross-origin HTTP redirects/downgrades. | Never forward `Authorization` headers across cross-origin redirects or TLS downgrades; explicit `0700`/`0600` checks + per-provider auth health status. |
| **Agent Pool MCP** | https://github.com/rnd-pro/agent-pool-mcp | Delegates to pre-authenticated local CLI workers (no unified vault); passes isolated runner config (`<settings>/model-pool/provider.json`) + scoped temp token for standalone worker tasks. | Relying on ambient pre-authenticated CLI state scales poorly to concurrent multi-account isolation and silently inherits host env keys; explicit per-spawn isolated config dir is cleaner. |

---

## Deep-Dive Analysis (Scopes 1–19)

### 1. Multi-Account vs. Multi-Tenancy
- **Fact (`E1`):** V1 constraint (`openspec/config.yaml`, `AGENTS.md`) is **single-user, multi-account** on a local headless Linux machine — **not** multi-tenant SaaS.
- **Hypothesis (`E0`):** Keep an explicit `owner_id` / `tenant_id` (defaulting to one local owner in V1) and `workspace_id` foreign key on **every** durable entity (accounts, vaults, quota observations, reservations, runs, artifacts, provenance edges, audit logs).
- **Why this matters:**
  - *Single-user multi-account threat model:* Primary risks are **accidental cross-contamination** (wrong account billed, work repo sent to personal account, concurrent CLI clobbering `~/.codex/auth.json`, silent fallback to ambient `OPENAI_API_KEY`) and **semi-trusted tool/subprocess bugs**. A single Linux UID controls the host.
  - *Future multi-tenant SaaS:* Requires hostile-tenant isolation (separate OS/VM/container boundaries, per-tenant KMS keys, cryptographic request authentication, network egress firewalls, distributed consensus instead of single-host SQLite). Modeling `tenant_id`/`owner_id` now avoids schema rewrites without pretending V1 SQLite/same-UID processes provide SaaS-grade hostile-tenant isolation.

### 2. Stable Provider Account & Workspace Identities
- **Fact (`E1`):** Under OIDC Core 1.0 §5.7, `(iss, sub)` is the sole stable, non-reassigned subject identifier; `email`, `name`, and `preferred_username` are mutable and may be reassigned.
- **Hypothesis (`E0`):** Separate internal stable ID from mutable display labels and external auth sessions:
  - `account_id` (internal opaque UUID/ULID generated on first enrollment)
  - `provider_kind` (enum: e.g., `openai_siwc`, `openai_codex`, `google_antigravity`, `anthropic_claude`, ...)
  - `external_identity`: `{ issuer, subject, workspace_or_org_id: Option<String>, identity_confidence: Exact | CliReported | Unverified }`
  - `display_label` / `email_snapshot` (mutable metadata, **never** used in lookup keys, vault paths, lock keys, or policy rules).
- **Collision & re-login handling:**
  - Enforce `UNIQUE(tenant_id, provider_kind, issuer, subject, COALESCE(workspace_or_org_id, ''))`.
  - On re-login: match by stable `(issuer, subject, workspace_id)` -> update credential generation (`auth_epoch += 1`) and preserve quota/audit history. If `(issuer, subject)` differs from the account being re-authenticated, **reject** with an identity-mismatch error rather than silently overwriting the slot (prevents cross-account confusion!).
  - When a provider (e.g., an external CLI) does not expose immutable `sub`/`org_id`, record `identity_confidence = CliReported | Unverified` and disallow automatic identity merging.

### 3. Credential Storage & Token Renewal Isolation on Headless Linux (**A07**)
- **Comparison of headless Linux options (`E1` facts + `E0` trade-offs):**

| Option | Headless Viability | Encryption / Binding | Dynamic OAuth Refresh Fit | Key Caveats / Failure Modes |
|---|---|---|---|---|
| **Freedesktop Secret Service (`org.freedesktop.secrets`)** | **Poor / Conditional** | Backend-dependent (AES-128-CBC / keyring DB) | Good *if* unlocked | Requires D-Bus session bus + unlocked collection; blocks on `org.freedesktop.Secret.Prompt` if locked without GUI/PAM. Optional backend only. |
| **Linux kernel keyring (`keyutils`)** | **Conditional** | In-kernel RAM only | Poor as primary store | Volatile (lost on reboot); non-root quota default `200` keys / `20,000` bytes (`EDQUOT`); non-PAM daemons risk `_uid_ses.<UID>` fallback without `KeyringMode=private`. Useful only for transient **master KEK** caching in RAM. |
| **`systemd-creds` (`LoadCredentialEncrypted=`)** | **Good (systemd >= 250)** | AES-256-GCM bound to host key and/or TPM2 | Poor for per-account *mutable* tokens directly | Designed for immutable service startup credentials delivered via `$CREDENTIALS_DIRECTORY`. Strong fit for protecting **the vault's master unlock key** (especially with TPM2), less suited to rewriting rotating OAuth tokens on every refresh. |
| **Encrypted local vault file (`age` / AEAD + `0700`/`0600`)** | **High** | X25519/scrypt + HKDF-SHA-256 + ChaCha20-Poly1305 (`age` spec) or AEAD blob | **Excellent** (atomic temp-write + `fsync` + `rename`) | Minimal deps, zero D-Bus requirement, works on headless old laptop. Needs clear KEK strategy on reboot (`systemd-creds`/TPM2 auto-unseal vs operator SSH passphrase unlock vs lower-security host-key-bound file). |
| **Plain `0600` files in `0700` dir** | **High (weakest at rest)** | OS DAC permissions only | Excellent | Acceptable only as explicit last-resort fallback (`insecure_plaintext_ack`), because backups/offline disk theft expose raw refresh tokens. |

- **In-memory hygiene (`E1`):** Use `zeroize` + `prctl(PR_SET_DUMPABLE, 0)` (no core dumps) + optionally `mlock` for KEKs; document explicitly that OS swap/hibernation, root access, and same-UID `ptrace` (unless Yama restricted) are outside `zeroize`'s guarantee.
- **OAuth Refresh-Token Single-Flight & Rotation Races (`E1` RFC 9700 §4.14):**
  - When a provider rotates refresh tokens, two concurrent refreshes with the same old token can trigger **token-family revocation** (instant logout of the entire account).
  - *Hypothesis (`E0`):* Per-`account_id` refresh coordination via **two layers**:
    1. In-process async single-flight mutex/broadcast keyed by `account_id`.
    2. Cross-process OS advisory lock (`flock(2)` on a dedicated lockfile inside `0700` runtime dir, never shared with SQLite inode) **plus** monotonic `token_generation` CAS check before issuing the HTTP refresh call.
  - Refresh protocol: acquire lock -> re-read vault -> if `expires_at` is already sufficiently in the future (another caller just refreshed), return new access token -> otherwise call token endpoint -> **durably persist** new `(access_token, refresh_token, token_generation+1)` via temp file + `fsync` + atomic `rename` + dir `fsync` -> release lock.
  - *Crash hazard between server rotation and local persist:* If the process dies after the provider rotated the refresh token but before local `rename` + `fsync`, the old token on disk is invalidated. Mark account `AuthState::NeedsReauth` immediately on `invalid_grant` (do **not** retry-loop!).

### 4. Concurrent Requests Using Different Accounts (**A04**)
- **Direct HTTP/native integrations (Hypothesis `E0`):**
  - Instantiate **one isolated HTTP client pool per `(account_id, origin_profile)`**: separate connection pools, TLS session ticket caches, HTTP/2 connection coalescing state, and cookie jars (in fact, **disable cookies entirely** for bearer-token APIs unless explicitly required).
  - Never attach ambient `Authorization` headers via global middleware; inject credentials per request inside the account-scoped adapter after validating exact target origin (follow Tutti's lesson: strip credentials on cross-origin redirect or scheme downgrade).
  - Never mutate process-global `std::env` in a multi-threaded Rust process (in Rust 2024, `std::env::set_var` / `remove_var` are `unsafe` due to data races!). Pass env strictly via `Command::env_clear()` + explicit allowlist per spawned child process.
- **Subprocess/CLI/ACP integrations:** Each concurrent account must receive its own dedicated runtime directory tree, IPC socket path, lockfile, and temp directory — never share a single `~/.config/...` or daemon socket unless the provider explicitly documents multi-account multiplexing in protocol messages.

### 5. External Runtime Configuration & Credential Isolation
- **Known hazard (`E1`):** External CLIs (e.g., Codex `CODEX_HOME`, Pi `PI_CODING_AGENT_DIR`, OpenCode config dir, Antigravity `agy` / ACP state) and helper tools (Git, curl, gcloud, gh) read ambient home, XDG, and env variables.
- **Hypothesis (`E0`) — Strict spawn contract for every external runtime:**
  1. Start from `env_clear()`.
  2. Re-inject only a minimal explicit allowlist (`PATH`, `LANG`/`LC_ALL`, `TERM=dumb`, `NO_COLOR=1`, minimal TLS CA bundle paths if custom).
  3. Redirect all config/state/cache roots to a **per-`(account_id, session_id)` ephemeral directory** (`0700`): `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, `TMPDIR`, plus provider-specific override (e.g., `CODEX_HOME`, `PI_CODING_AGENT_DIR`, etc., verified per adapter in spikes).
  4. Scrub Git ambient state: `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null` (or account-scoped read-only gitconfig without credential helpers), `GIT_TERMINAL_PROMPT=0`, unset `GIT_ASKPASS`, `SSH_AUTH_SOCK` (unless explicitly granted by policy), `GCM_*`, `GITHUB_TOKEN`, `GH_TOKEN`.
  5. Strip all paid-API and cloud ambient env keys (see Section 17).
  6. **Still required:** OS-level filesystem hiding (`bwrap` or Landlock, Section 18) because a subprocess given arbitrary bash execution can still read `/home/<user>/.codex/auth.json` or `/proc/*/environ` of sibling same-UID processes unless isolated by mount/PID namespaces or separate UID!
- **Known caveat (`E1`/`E0`):** `bwrap` / unprivileged user namespaces may be blocked by distro policies (e.g., AppArmor); external CLIs may also attempt to connect to D-Bus (`DBUS_SESSION_BUS_ADDRESS` must be unset unless intentionally provided) or write outside `XDG_*` into hardcoded `~/.<tool>` paths (caught by redirecting `HOME` and verified in **S09**, and **S06** for Google `agy`).

### 6. Provider-Specific Authentication Capability Taxonomy
- **Why universal traits mislead (`E0` hypothesis informed by `E1` provider differences):** Pretending OpenAI OAuth, Codex app-server, Antigravity ACP, and Anthropic Claude all share a single `AuthProvider { login(), refresh(), quota(), run() }` trait hides critical unsupported guarantees and encourages silent fallbacks or fabricated values.
- **Proposed capability matrix shape (do NOT freeze as Rust trait yet):**

| Capability Axis | Examples of Explicit Variant / Unsupported Representation |
|---|---|
| `AuthMechanism` | `NativeOAuthPkce` \| `NativeOAuthDeviceFlow` \| `ManagedSubprocessSession` \| `ApiKeyExplicit` \| `Restricted/Unsupported` |
| `TokenStorageOwner` | `HarnessVault` \| `ExternalCliOwnedDir` (cannot zeroize or inspect directly!) \| `ExternalDaemon` |
| `RefreshControl` | `HarnessSingleFlight` \| `DelegatedToRuntime` \| `InteractiveReauthOnly` |
| `IdentityStability` | `OidcSubAndIssuer` \| `ProviderAccountId` \| `CliLabelOnly` \| `Unknown` |
| `ConcurrencyIsolation` | `FullInProcessPool` \| `IsolatedEnvAndDir` \| `SingleAccountPerHost` \| `Unverified` |
| `HeadlessLoginSupport` | `DeviceFlow` \| `LoopbackViaSshForward` \| `ManualCodePaste` \| `RequiresGui` |
| `QuotaVisibility` | `ExactPreCall` \| `PostCallHeadersOnly` \| `CliSnapshotPolling` \| `OpaqueUnknown` |
| `BillingMode` | `Subscription` \| `PaidApiKey` \| `FreeTier` \| `EnterpriseSeat` \| `Unknown` |
| `PolicyPermitted` | `Permitted` \| `Conditional` \| `Restricted` (e.g., **A05**) \| `Prohibited` |

### 7. Shared Subscription Quota Buckets (**A12**)
- **Fact (`E0` / `E1`):** Assumption **A12** ("models in one provider have independent quotas") is expected to be false in general. Providers commonly meter models across **hierarchical or DAG relationships** (e.g., a model consuming from both a model-specific bucket, a shared "reasoning/flagship" model-group bucket, an account-wide rolling 5-hour bucket, AND an account-wide weekly bucket; or a local `harness` concurrency cap overlapping with a provider RPM/TPM limit).
- **Hypothesis (`E0`) — DAG model instead of flat map:**
  - `model_id` (within `provider_kind`, `account_id`) maps to a **set** of `bucket_id`s via `bucket_bindings(account_id, model_id, bucket_id, weight_kind)`.
  - `bucket_id` carries `{ scope: Account | Workspace | ModelGroup | Model | LocalHarness, window: Rolling(dur) | Fixed(start, end) | Concurrent | Rate(RPM/TPM) | Monetary, unit: Percent | Tokens | Requests | Credits | Slots | Unknown, source: ProviderReported | LocalLedger | HeuristicEstimate }`.
  - **Cross-client coupling (A10):** If native OAuth and Codex app-server draw from the same backend account bucket, both must bind to the **same canonical `bucket_id`**, otherwise concurrent tasks double-spend the bucket. Must be verified in **R02 / S01–S06** before hard-coding mappings.
  - **Do not assume linear mapping:** Never convert `N tokens -> P% subscription quota` unless officially documented and empirically verified for that exact bucket/plan.

### 8. Multiple Overlapping Quota Windows & Admission Semantics
- **Hypothesis (`E0`):** Admission for a candidate request `(account_id, model_id, requested_hold)` must evaluate the **conjunction (logical AND)** over **all** applicable buckets bound to `(account_id, model_id)`:
  - `admissible = ∀ b ∈ ApplicableBuckets(account_id, model_id): CheckPolicy(b, state(b), requested_hold) == Allow`
  - **Bottleneck identification:** Report the **strictest failing/constraining bucket** (e.g., `5h_rolling` at 32% remaining blocks even if `weekly` is at 90% remaining, or `local_concurrency` at 2/2 blocks even if percentage quota is 100%).
  - **No bucket cherry-picking:** Unknown or missing status for *any* mandatory policy-checked bucket blocks admission (fail-closed) when policy requires freshness (see Section 9).
  - **Approval scoping:** An explicit user override (e.g., Scenario B: "allow Opus < 50%") must bind to `{ workflow_id/task_id, account_id, model_id, bottleneck_bucket_id, floor_override, expires_at, single_use_or_budget }` — never a blanket disable of all overlapping windows.

### 9. Stale, Unknown, and Unavailable Quota Observations (**A09**)
- **Fact (`E1`):** No RFC or universal API forces providers to emit real-time remaining subscription quotas; RFC 6585 only notes `429` *may* include `Retry-After`.
- **Hypothesis (`E0`) — Explicit freshness & state lattice:**
  - Every `QuotaObservation` records `{ value, unit, observed_at_utc, observed_at_mono, source, ttl_policy, resets_at_utc, confidence }`.
  - Observation state is derived, never coerced to `0` or `100`:
    - `Fresh(v)` — `now - observed_at <= max_age` AND no invalidating `429` / newer reset conflict.
    - `Stale(v, age)` — `now - observed_at > max_age` (still useful for UI display, **not** sufficient for strict threshold gates).
    - `Unknown(reason)` — never observed, parser failed, schema drift, CLI timed out, or provider hides quota.
    - `Exhausted(resets_at)` — authoritative `429` / `remaining == 0` overrides an older cached `Fresh` observation **immediately**, even if TTL hasn't elapsed!
  - **Clock skew handling:** Use `CLOCK_MONOTONIC` within a single process lifetime for TTL age calculations (`observed_at_mono`), and persist UTC timestamps + optional HTTP `Date` server-offset estimate for cross-restart comparisons. If wall clock jumps backward relative to `last_seen_utc`, treat cached observations as `Stale` (fail-safe).
  - **Fail-closed vs fail-open policy:** Per-model-tier / per-rule configurable policy, with **fail-closed default for premium/threshold-gated rules** (Scenario E) and optional explicit user opt-in for fail-open on low-cost/non-gated tasks.

### 10. Observable Quota vs. Estimated Consumption
- **Strict data-layer separation (Hypothesis `E0`):** Never overwrite or blend these three provenance tiers in a single mutable integer column:
  1. **Provider-Reported Fact (`provider_observations`):** Immutable append-only observations with raw redacted payload hash, source (`codex_rpc`, `agy_usage_json`, `http_429_header`, etc.), timestamp, and unit.
  2. **Local Accounting Ledger (`local_ledger_events`):** Exact records of what *this `harness` instance* submitted, held, settled, or released (counts, local tokens reported by provider response, wall-clock duration, active slots).
  3. **Heuristic Estimate (`estimated_impact`):** Optional speculative pre-call estimate (e.g., worst-case token upper bound from prompt byte size) tagged `confidence = Heuristic`, **never** persisted as a provider fact or mixed into `remaining_percent`.
- **Reconciliation rule:** Effective admission view computes both `provider_view` (e.g., `observed_remaining - sum(in_flight_holds_since_observed_at)`) and `local_view` (hard local budget caps), exposing uncertainty transparently whenever `provider_view` mixes incompatible units (e.g., percent bucket vs local token hold).

### 11. Locally Enforceable Budgets vs. Provider-Side Limits (**A13** — Exact Lean 4 Boundary)
- **Fundamental impossibility (`E1` boundary for A13):** A local harness **cannot** prove globally that a provider account will never overshoot a subscription limit, because:
  1. Out-of-band actors (browser UI, mobile app, IDE plugin, another laptop) can consume the same account concurrently without notifying `harness`.
  2. Provider metering is opaque, asynchronous/eventually consistent, or hidden.
  3. Inference token consumption is only known *after* streaming finishes (and provider abort may lag billing).
  4. External agentic CLIs (Codex, ACP, etc.) may execute multi-turn internal tool loops consuming unknown extra calls after a single admission check.
- **Exact Formal Verification Boundary (Candidate Lean 4 Scope vs. Trusted Computing Base):**

| Provable in Lean 4 (Closed Model of `harness` Core) | Outside Lean 4 (Assumed / Trusted / Best-Effort Boundary) |
|---|---|
| Monotonicity & non-oversubscription of **local** ledger budgets (`Σ active_holds + Σ settled ≤ cap`). | Actual provider-side billing/quota accounting & out-of-band usage. |
| Admission guard soundness: `Transition(Dispatch)` **cannot** fire unless conjunctive check over current state snapshot passes (`Fresh ∧ ≥ threshold`, `active_slots < max`, `billing_mode == Allowed`, `approval_token` valid). | Faithfulness/freshness of provider's reported quota snapshot & clock accuracy. |
| State-machine invariants for reservation lifecycle (`Held -> Settled \| Released \| Unknown`, no double-release, no negative balance). | Subprocess crash cleanup / OS `SIGKILL` delivery to grandchildren. |
| Policy intersection & explicit-deny-wins monotonicity (no delegation expands effective permission set; denied provider/billing mode never becomes allowed). | External CLI respecting tool/permission boundaries inside its own binary. |
| Confidentiality data-flow guard over **explicit** `inputs` manifest (no edge from disallowed `(tenant, workspace, artifact)` to provider request payload in the model). | Covert reads by unsandboxed subprocesses, symlinks, or OS compromise. |
| Account-switch prohibition: no automatic state transition changes `request.account_id` on `RateLimited`/`Exhausted` without an `ExplicitAuthGrant`. | Human operator manually switching accounts or running multiple hosts. |

### 12. Atomic Resource Reservation Under Concurrent Execution (SQLite Semantics)
- **Documented SQLite guarantees (`E1`):**
  - `PRAGMA journal_mode = WAL;` (`wal.html`): Multiple readers + **single writer** concurrently on the **same host** (via `-shm` shared memory). **Do NOT place DB on NFS/SMB/network FS.**
  - `BEGIN IMMEDIATE;` (`lang_transaction.html`): Acquires `RESERVED` write lock **at transaction start** and respects `PRAGMA busy_timeout`. Avoid `BEGIN DEFERRED` for read-modify-write, because upgrading a `SHARED` read lock to write triggers instant `SQLITE_BUSY` / `SQLITE_BUSY_SNAPSHOT`, bypassing `busy_timeout`.
  - `PRAGMA synchronous = FULL;` vs `NORMAL;` (`pragma.html`, `wal.html`): In WAL mode, `NORMAL` avoids `fsync` per commit (safe against app crash, **may lose last committed transactions on sudden OS/hardware power loss** without corrupting the DB). For a quota/reservation ledger where losing a committed hold on power cut could permit post-reboot double-admission, `FULL` (or accepting explicit recovery reconciliation to `Unknown`) is a deliberate trade-off to benchmark in **S10**.
  - `PRAGMA foreign_keys = ON;` (per-connection!) and `CHECK` / `UNIQUE` constraints enforce relational invariants even against app bugs.
  - `fork()` safety (`howtocorrupt.html`, §2.2 & separate `fork()` section): Never fork across an open SQLite FD; POSIX advisory locks are cleared process-wide on any `close()` of that inode.
  - Checkpoint starvation (`wal.html`): Long-lived read transactions prevent passive WAL checkpointing from resetting `-wal`, causing unbounded disk growth — keep read snapshots short (never hold a DB read transaction open across an LLM HTTP call or subprocess execution!).
- **Recommended Hypothesis (`E0`) — Reservation Transaction Pattern (sketch only, no prod code):**
  - All admissions execute a **short** `BEGIN IMMEDIATE` transaction (target < a few ms, **zero network/IPC I/O inside txn**):
    1. Re-expire stale leases (or fence via `expires_at > now`).
    2. Evaluate current active holds + settled local usage + fresh provider observations.
    3. Verify `UNIQUE` idempotency key `(workflow_run_id, step_id, attempt_id)` (prevents duplicate holds on retry).
    4. Insert `reservations` row (`state = 'held'`, `lease_expires_at`, `owner_pid_epoch`, `amount`, `bucket_id`, `account_id`, `auth_epoch`).
    5. Commit. Only **after** `COMMIT` succeeds may the worker spawn the HTTP request or subprocess.
  - **Single-writer contention & lease expiry:**
    - Prefer a **single owner daemon process** (modular monolith) routing SQLite writes through a dedicated writer thread/actor (eliminates most cross-process `SQLITE_BUSY` retries on an old CPU/disk while keeping WAL + `BEGIN IMMEDIATE` + `busy_timeout` as defense-in-depth if a separate CLI tool inspects/writes).
    - **Crash recovery & zombie leases:** Attach `lease_expires_at` + `boot_id` + `heartbeat_at` (inspired by Temporal heartbeats). A background reaper moves expired `held` rows:
      - For **local concurrency slots** (Scenario C): only release after confirming the subprocess cgroup/PID tree is actually dead (otherwise risk spawning a 3rd Helium agent while the hung 2nd one still runs!).
      - For **consumable budgets** (tokens/requests/credits): transition expired `held` rows to **`unknown_in_flight`** (conservative: continues counting against budget until manually reconciled or confirmed aborted) — **never silently release to `0`** after an ambiguous crash!

### 13. Rate-Limit Handling & Reset Timestamps
- **Documented standards (`E1`):**
  - RFC 6585 §4 (`429 Too Many Requests`) + RFC 9110 §10.2.3 (`Retry-After`: integer delay-seconds or GMT HTTP-date).
  - AWS Exponential Backoff & Jitter: randomize backoff for transient errors to prevent synchronized retry storms.
- **Hypothesis (`E0`) — Normalization & scheduling semantics:**
  - Normalize all provider reset hints (`Retry-After` seconds, HTTP-date, ISO-8601 RFC 3339, Unix epoch seconds/ms) to `{ reset_at_utc, precision, source_header, server_date_offset_ms }`.
  - **`429 Retry-After` precedence:** An explicit `Retry-After` or authoritative reset timestamp **always overrides** shorter local exponential backoff AND overrides older cached `Fresh` quota observations. Add a small positive safety cushion (e.g., few seconds + bounded jitter) after `reset_at` to absorb minor clock skew and server rounding — **never** retry before `reset_at`.
  - **Distinguish pause-until-reset vs. circuit breaker:**
    - *Quota/Rate pause-until-reset:* Deterministic persisted deadline (`paused_until_utc`) on the `(account_id, bucket_id)`; survives daemon restart; zero pointless polling before deadline.
    - *Circuit breaker:* For repeated 5xx / transport timeouts / malformed responses (NOT quota depletion) — trips after N consecutive failures, half-open single probe with jittered backoff.
  - **Clock skew defense:** If HTTP `Date` header differs materially from local UTC (e.g., > 5s), record skew and log a warning (headless old laptops frequently lose RTC/NTP sync after power loss!). Prefer `Retry-After: <delay-seconds>` + `CLOCK_MONOTONIC` when available.

### 14. Cancellation & Partially Consumed Reservations
- **Lifecycle hypothesis (`E0`):** Explicit 5-state machine per reservation row:
  - `Held` -> (pre-dispatch cancel before network/spawn) -> `Released` (`consumed = 0`)
  - `Held` -> (completed with exact usage) -> `Settled` (`consumed = actual`)
  - `Held` -> (cancelled mid-flight, provider returns partial usage) -> `SettledPartial` (`consumed = partial_reported`)
  - `Held` -> (cancelled/crashed/network-dropped, usage unconfirmed) -> `Unknown` (`reserved_kept = hold_amount` for conservative accounting until reconciled)
  - `Held` -> (no-op / confirmed 4xx rejection before execution, e.g., auth failure) -> `Released` (only if provider confirms non-billable rejection; e.g., `401`/`403`/`429` before execution).
- **Subprocess termination & orphan prevention (`E1` mechanism):**
  - Sending `SIGTERM` only to a parent CLI PID risks orphaned grandchildren continuing to call models and edit files.
  - On Linux, spawn each external runtime in its own **process group (`setpgid`)** AND ideally a transient **cgroup via `systemd-run --user`** (so cleanup kills the entire cgroup tree: graceful `SIGTERM` -> grace timeout -> `SIGKILL` -> verify empty cgroup before releasing concurrency slots!).
- **Reconciliation:** Expose a durable "pending `Unknown` reservations" queue so operators can reconcile against provider usage dashboards/logs or let a future authoritative `provider_observation` (recorded *after* the run finished) supersede the pre-run hold estimate.

### 15. Account Logout / Token Revocation During Active Workflow Execution
- **Hypothesis (`E0`) — Monotonic `auth_epoch` fencing:**
  - Every credential mutation (login, logout, revoke, re-login) increments `accounts.auth_epoch` in SQLite (`BEGIN IMMEDIATE`).
  - Every `Held` reservation and spawned task captures `auth_epoch`.
  - **On logout / revocation (`auth_epoch` bump or `401`/`invalid_grant`):**
    1. Immediately mark account `AuthState::LoggedOut | Revoked` (fails all queued tasks targeting that account at dispatch time — **fail-safe stop**, NO silent account/model switch).
    2. Delete/tombstone credential entry in vault (`zeroize` in-memory caches; optionally call provider OAuth revocation endpoint if supported — RFC 7009 where applicable; note: best-effort if network fails).
    3. Signal cooperative cancellation to **all in-flight tasks** carrying the old `auth_epoch` (cancel HTTP streams; `SIGTERM`->`SIGKILL` subprocess cgroups).
    4. Transition affected in-flight reservations to `SettledPartial` (if usage returned) or `Unknown` (do not blindly refund mid-flight calls).
    5. Prevent stale refresh responses: if an in-flight token refresh returns *after* `auth_epoch` bumped, **discard** the tokens rather than re-persisting them (CAS check on `auth_epoch` inside refresh commit!).

### 16. Repository Confidentiality Across Providers
- **Threat model:** Single-user multi-account still mixes **trust domains** (e.g., proprietary employer repo on Work Account A vs. personal open-source repo on Personal Account B; or sensitive repo disallowed from specific providers).
- **Hypothesis (`E0`) — Explicit data-flow & allowlist policy:**
  - Each `workspace` declares: `allowed_providers`, `allowed_account_ids`, `allowed_billing_modes`, `sensitivity_class`, `allowed_egress_roots`.
  - TOML workflows declare **explicit `inputs`** (paths/artifacts/globs); disallow implicit ingestion of parent directories, sibling workspaces, or cached outputs from other workflows/accounts.
  - **Cross-account artifact provenance:** Tag every generated artifact/summary/diff/log with `{ tenant_id, workspace_id, source_account_id, source_provider_id, sensitivity_class, created_by_run_id }`. Feeding an artifact into a subsequent step targeting a *different* account/provider requires passing the destination workspace's provenance policy (or explicit user approval).
  - **Prompt/context leakage trap:** External CLIs may automatically read git history, `~/.config` global instruction files, or neighboring workspace files (`AGENTS.md`, `CLAUDE.md`, `.env`). Combine explicit `inputs` staging (clean isolated workspace view or bind-mount via `bwrap`) with scrubbed env/config dirs.
  - **Observability redaction:** Redact secrets, tokens, emails, and prompt bodies from SQLite metadata/logs by default (matching `research-spike` rules).

### 17. Prevention of Silent Paid API Fallback
- **High-risk failure mode:** A user believes they are using a flat-rate subscription, but an ambient `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `GOOGLE_API_KEY`, or `GOOGLE_APPLICATION_CREDENTIALS` in the shell/service env causes an SDK or CLI subprocess to silently route requests to pay-as-you-go API billing!
- **Hypothesis (`E0`) — Hard defense-in-depth:**
  1. **Explicit `BillingMode` enum (no default fallback):** Every account and workflow step explicitly declares `Subscription` | `PaidApiKey` | `FreeTier` | `EnterpriseSeat`. `BillingMode::Unknown` is **blocked**.
  2. **Mandatory env denylist + allowlist-only spawn:** Because `harness` uses `env_clear()`, ambient API keys are **never inherited**. Additionally assert at runtime before dispatch that none of `OPENAI_API_KEY`, `OPENAI_BASE_URL`, `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `GEMINI_API_KEY`, `GOOGLE_API_KEY`, `GOOGLE_APPLICATION_CREDENTIALS`, `GOOGLE_CLOUD_PROJECT`, `VERTEX_*`, `AWS_*`, `AZURE_OPENAI_*` (and provider-specific equivalents discovered in R01) are present unless the step explicitly declares `PaidApiKey` with matching account binding.
  3. **Hard endpoint & auth-header binding:** Adapter checks destination base URL against an explicit allowlist for the selected `BillingMode` (prevents `*_BASE_URL` or proxy hijacking).
  4. **No fallback edges:** Paid API accounts are excluded from subscription retry/fallback candidate sets completely; crossing `Subscription -> PaidApiKey` requires explicit human authorization (Scenario H).
- **External CLI caveat:** An external binary (e.g., Codex/Claude/agy) with its own saved config file could still hold an API key inside *its* config — hence the isolated per-account config dir requirement (Section 5).

### 18. Prevention of Permission Escalation (A0–A4, Intersection, OS Limits)
- **Autonomy levels (context):** Reference ladder `A0` (read/analyze only) -> `A1` (propose patches) -> `A2` (edit workspace files) -> `A3` (run scoped commands/tests) -> `A4` (broad/network/external side effects). *(Exact canonical names belong in future OpenSpec, not frozen here.)*
- **Hypothesis (`E0`) — Intersection semantics & explicit-deny-wins:**
  - `EffectivePermissions = WorkspaceCeiling ∩ WorkflowPolicy ∩ StepPolicy ∩ AccountScope ∩ RuntimeSupportedCap`
  - **Explicit-deny-wins:** Any `deny` rule at any layer overrides any `allow` rule at any other layer (even more specific layers — no silent re-escalation).
  - **Delegation monotonicity:** A parent step cannot grant a child subagent/tool higher autonomy or broader filesystem/provider rights than the parent holds.
  - **Unenforced capability downgrade:** If an external runtime cannot enforce a requested restriction (e.g., cannot disable shell tool inside an ACP/CLI agent requested at `A0`), **fail closed** (block dispatch) rather than "asking nicely in the system prompt" (note **A06**!).
- **OS Isolation Limits (`E1` facts):**
  - **`git worktree` != sandbox** (`git-scm.com/docs/git-worktree`): Shares `.git/objects`, refs, `.git/config`, `.git/hooks`. Write access to shared `.git` allows hook injection affecting host/other worktrees.
  - **Minimum viable Linux hardening stack for external CLIs (to probe on target laptop):** `env_clear()` + isolated dir -> `systemd-run --user` (cgroup limits & kill) -> `bwrap` (mount/PID/net namespaces, read-only root, bind only target worktree, hide host `$HOME` & `.git/hooks`) and/or **Landlock** (FS >= Linux 5.13, TCP net >= 6.7).
  - **Honest limit:** Within the same Linux UID without namespaces/Landlock/separate UIDs, a subprocess running arbitrary shell commands can bypass `harness`'s application-layer policy completely.

### 19. Restrictions on Switching Accounts to Avoid Provider Limits
- **Official policy reality (`E1`):** OpenAI, Anthropic, and Google terms do not state a single universal numeric cap on owning separate accounts (e.g., work vs. personal), **but all prohibit circumventing rate limits/restrictions or credential sharing**, and Anthropic/Google community/term enforcement flags automated subscription rotation/pooling for limit evasion (Table rows 23–25).
- **Clear policy distinction (`E0` hypothesis):**
  - **Legitimate multi-account use:** User explicitly binds Account A to Work Repo (`workspace_work`) and Account B to Personal Repo (`workspace_personal`), or explicitly selects a specific account in a deterministic TOML step / approves a one-time switch.
  - **Prohibited limit-evasion pattern:** Automatic round-robin pooling across consumer subscriptions, "on `429` automatically retry with next account," splitting one workflow silently across accounts to bypass 5-hour/weekly caps, or auto-routing via unapproved proxy pools.
- **Architectural enforcement:**
  - Every workflow step binds to an **explicit** `account_id` (or named role mapped deterministically to one account — **never** an unordered pool rotated on failure).
  - On `429` / `Exhausted` / `QuotaBelowThreshold`, default action is **pause-until-reset or fail-and-prompt** — **never** automatic failover to another account, model, or billing mode.
  - Any switch requires an explicit user authorization record (Scenario H) and must still satisfy workspace confidentiality allowlists (Section 16) and provider ToS (`account_switch_policy = explicit_only`).

---

## Critical Quota Scenarios Analysis (A–I)

### Classification Matrix

| Scenario | Short Description | Classification | Primary Enforcement Point |
|---|---|---|---|
| **A** | Do not use Astra when applicable remaining quota < 40% | **ENFORCEABLE AT ADMISSION TIME** *(conditional on `E1`/`E2` observability)* | `harness` admission gate (`BEGIN IMMEDIATE`) before dispatch |
| **B** | Do not use Opus when applicable remaining quota < 50%, unless explicitly approved | **ENFORCEABLE AT ADMISSION TIME** *(conditional on observability + **A05** policy)* | Admission gate + signed/durable scoped approval record |
| **C** | Allow at most two concurrent Helium agents | **STRICTLY ENFORCEABLE** *(locally by `harness`; OS-verified teardown)* | SQLite `BEGIN IMMEDIATE` lease/slot table + cgroup death check |
| **D** | Never silently consume paid API credits | **STRICTLY ENFORCEABLE** *(for native adapters w/o server-side overage)* / **BEST-EFFORT** *(external CLIs & server-side overage toggles — see Cross-Worker Integration Notes)* | Typed `BillingMode`, `env_clear()`, denylist, endpoint allowlist, isolated config dir |
| **E** | Block premium-model execution when required quota is unknown or stale | **STRICTLY ENFORCEABLE** | Admission gate checking observation state lattice (`Fresh` only) |
| **F** | Pause execution until a provider-reported reset time | **ENFORCEABLE AT ADMISSION TIME** *(depends on provider returning reset time; clock skew caveats)* | Persisted `paused_until_utc` + monotonic deadline scheduler |
| **G** | Prevent concurrent workflows from oversubscribing locally controlled budgets | **STRICTLY ENFORCEABLE** *(local ledger; not external spend)* | SQLite WAL + `BEGIN IMMEDIATE` atomic hold/settle/release + `Unknown` conservative hold |
| **H** | Require explicit authorization before switching models, accounts, or billing modes when unavailable | **STRICTLY ENFORCEABLE** *(inside `harness` state machine)* | Transition guard requiring `ExplicitAuthGrant` bound to transition tuple |
| **I** | Prevent one account/workspace from accessing another's credentials, artifacts, or unauthorized data | **BEST-EFFORT** *(same-UID without OS sandbox)* / **CONDITIONAL** *(with `bwrap`/Landlock + strict staging)* / **NOT SUPPORTED** *(e.g., Anthropic keyless Console profiles under `CLAUDE_CONFIG_DIR` alone, #8)* | Policy provenance guard + isolated dirs/pools + OS namespaces/Landlock |

---

### Detailed Scenario Breakdown

#### Scenario A: Do not use Astra when applicable remaining quota < 40%
- **Classification:** `ENFORCEABLE AT ADMISSION TIME` *(and `REQUIRES EXPERIMENT` for actual Astra bucket observability & DAG mapping)*
- **1. Enforcement point:** Pre-dispatch admission check inside SQLite `BEGIN IMMEDIATE` transaction, evaluating the conjunction of **all** applicable buckets bound to `(account_id, astra_model_id)`.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* If `dispatch(astra)` occurs, then in the state snapshot *at admission*, every applicable bucket had `remaining_pct >= 40` and `status == Fresh`.
  - *External/Provider:* Cannot guarantee quota stays >= 40% *during* the call, nor prevent out-of-band ChatGPT/IDE usage from draining the bucket between observation and completion, nor prevent an external agent loop from making extra sub-calls. Also depends on provider reporting accurate percentages (**A09**, **A12**).
- **3. Edge cases / failure modes:** Shared bucket drained by another model (`Sol`/`Luna`) concurrently; stale observation just above 40% (e.g., 41%) while in-flight requests drain it below 40%; unit mismatch (provider reports tokens/requests instead of %); `429` overrides cached 55% immediately; Astra maps to multiple overlapping windows (5h at 80%, weekly at 35% -> must block!).
- **4. Remaining unknowns:** Exact bucket schema and refresh latency for OpenAI/Codex/Antigravity (**A09**, **A10**, **A11**, **A12**); whether Astra even exposes a percent quota on native OAuth.

#### Scenario B: Do not use Opus when applicable remaining quota < 50%, unless explicitly approved
- **Classification:** `ENFORCEABLE AT ADMISSION TIME` *(additionally `RESTRICTED` / `REQUIRES EXPERIMENT` due to **A05** Anthropic subscription terms!)*
- **1. Enforcement point:** Pre-dispatch admission gate checking either `(all applicable buckets Fresh && remaining >= 50%)` **OR** a valid, unexpired, non-consumed `ApprovalGrant` matching `(tenant_id, workspace_id, workflow_run_id, step_id, account_id, opus_model_id, bottleneck_bucket_id, min_floor_or_override)`.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves `dispatch(opus)` requires either `quota_ok` or a well-typed matching `ApprovalGrant` (and consumes single-use grants atomically so replay fails).
  - *External/Provider:* Cannot verify human authenticity beyond the CLI/operator channel; cannot guarantee provider terms permit third-party Opus subscription execution (**A05**); cannot observe Opus quota if Anthropic exposes none in permitted paths (**A09**).
- **3. Edge cases / failure modes:** Reusing an old approval from a different workflow/account; approving a 45% dip when quota actually drops to 5% (grant should optionally specify a floor like `>= 20%` or `single_call`); **non-TTY headless execution** must pause in `AwaitingApproval` state rather than auto-approving or hanging; approval revoked while queued.
- **4. Remaining unknowns:** Permitted Anthropic integration path & quota visibility (**A05**, **A09**); approval UX on headless SSH (CLI command / signal vs IPC).

#### Scenario C: Allow at most two concurrent Helium agents
- **Classification:** `STRICTLY ENFORCEABLE` *(for `harness`-launched Helium agents on one host; **not** against external manual launches outside `harness`)*
- **1. Enforcement point:** SQLite `BEGIN IMMEDIATE` slot acquisition on `(scope = LocalHarness, bucket_id = "helium_concurrency", cap = 2)` using atomic count or slot rows (`slot_idx IN (0, 1)` with `UNIQUE(bucket_id, slot_idx)`).
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves `count(active_leases("helium")) <= 2` is an invariant of every valid ledger transition, and no lease is acquired without a free slot.
  - *OS/External:* Guarantee that a *released* slot truly corresponds to a **terminated** process depends on OS cgroup/PID-tree termination (`systemd-run` / `setpgid` + `SIGKILL` verification). If `harness` crashes and restarts, orphan detection must confirm process death before freeing the slot!
- **3. Edge cases / failure modes:** Hung subprocess ignores `SIGTERM`; releasing slot on HTTP timeout while CLI subprocess is still running (3rd agent spawns!); SQLite WAL power-loss rollback if `synchronous=NORMAL` (prefer `FULL` or boot-time reconciliation scan of active cgroups); cross-host launches are out of scope (single-host V1).
- **4. Remaining unknowns:** How Antigravity ACP maps "agents" vs "sessions" vs background sub-calls (**A03**); whether the provider enforces its own hidden lower concurrency cap.

#### Scenario D: Never silently consume paid API credits
- **Classification:** `STRICTLY ENFORCEABLE` *(for native `harness` HTTP adapters w/o server-side overage)* | `BEST-EFFORT` *(for opaque external CLI binaries & server-side overage toggles — see Cross-Worker Integration Notes)*
- **1. Enforcement point:** Multi-layer gate: (a) explicit `BillingMode` enum on account & workflow step (`Subscription` only by default; `Unknown` rejected); (b) `env_clear()` + explicit paid-API env var denylist assertion; (c) hard base-URL/endpoint allowlist per `BillingMode`; (d) isolated per-account config dir so external CLI cannot read host `~/.config` API keys; (e) zero automatic fallback edges to `PaidApiKey` accounts.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves no transition dispatches a step with `step.allowed_billing_modes` disjoint from `account.billing_mode`, and no fallback transition widens `billing_mode`.
  - *External/Provider:* Cannot stop a provider backend from **silently changing** a subscription account's billing semantics (e.g., auto-enabling "overage/extra usage credits" server-side when subscription hits 100%) or stop an external CLI from reading an embedded/system-wide API key if unsandboxed.
- **3. Edge cases / failure modes:** **OpenAI (#7):** personal ChatGPT plans can draw **purchased ChatGPT credits** via a web-side global toggle with no client API to inspect it. **Anthropic (#8):** `ANTHROPIC_API_KEY` overrides subscription OAuth in `-p`; **Fable in `-p`/SDK silently bills usage credits without asking**; no CLI flag disables web-side overage credits. **Google (#6):** `useG1Credits` defaults `false` for consumer only and does **not** govern Workspace/GCP Prepay Cloud credits. Also: ambient `OPENAI_API_KEY`/`ANTHROPIC_API_KEY`/`GEMINI_API_KEY`/`GOOGLE_APPLICATION_CREDENTIALS` in systemd unit env; `OPENAI_BASE_URL` pointing to a metered proxy; external CLI storing mixed OAuth + API key in same `auth.json`.
- **4. Remaining unknowns:** Whether any target provider exposes an account-level `overage_enabled` boolean via official RPC/CLI; complete list of env vars honored by each external CLI; live verification of `--settings '{"useG1Credits":false}'` (**S05**).

#### Scenario E: Block premium-model execution when required quota is unknown or stale
- **Classification:** `STRICTLY ENFORCEABLE` *(assuming configured `max_age` TTL and `model_tier` classification)*
- **1. Enforcement point:** Pre-dispatch admission check requiring `observation_state(b) == Fresh` for every mandatory bucket of any model marked `requires_fresh_quota = true` (default `true` for premium tiers).
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves `dispatch(m)` is unreachable when `m.requires_fresh_quota ∧ (∃ b ∈ required(m), state(b, now) ∈ {Unknown, Stale, Exhausted})`.
  - *External/Clock:* Relies on local `CLOCK_MONOTONIC` / UTC clock sanity (backward jump forces `Stale`) and honest parsing of provider payloads (schema drift must produce `Unknown`, **never** default to `100%` or `0%`!).
- **3. Edge cases / failure modes:** Provider CLI changes JSON format -> parser failure **must** transition to `Unknown` (fail-closed); provider stops reporting a bucket during outage; headless laptop wakes from suspend with drifted RTC before NTP sync; stale-while-revalidating race if TTL expires between check and actual HTTP send (re-check/bound max queue-to-send lag!).
- **4. Remaining unknowns:** Appropriate TTL values per provider (too short causes excessive polling/rate-limits; too long masks rapid drain).

#### Scenario F: Pause execution until a provider-reported reset time
- **Classification:** `ENFORCEABLE AT ADMISSION TIME` *(conditional on provider actually reporting a reset timestamp)*
- **1. Enforcement point:** Durable `paused_until_utc` persisted in SQLite (`BEGIN IMMEDIATE`) on receipt of `429 Retry-After` or authoritative `resets_at` with `remaining == 0`; admission gate blocks all tasks bound to that `(account_id, bucket_id)` while `now < paused_until_utc + skew_margin`.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves no task bound to a paused bucket is dispatched while `logical_now < paused_until`.
  - *External/Provider:* Depends on provider supplying a valid reset timestamp (RFC 6585 makes `Retry-After` optional — absent header -> `REQUIRES` fallback backoff or manual pause), clock sync (skewed RTC on old laptop can resume early or wait hours too long), and provider honoring its own advertised reset time (sliding windows shift!).
- **3. Edge cases / failure modes:** Process restarts during pause (persisted UTC timestamp handles this; detect huge clock jumps!); `Retry-After` HTTP-date with wrong local timezone or clock skew (compute offset from HTTP `Date` response header); rolling 5-hour window where only a fraction frees at `resets_at`; in-flight tasks already dispatched before `429` arrives (let finish or cancel per policy, do not launch new ones).
- **4. Remaining unknowns:** Which providers expose exact reset timestamps in both direct inference and CLI/RPC outputs (**A09**, **A10**, **A11**).

#### Scenario G: Prevent concurrent workflows from oversubscribing locally controlled budgets
- **Classification:** `STRICTLY ENFORCEABLE` *(for budgets solely controlled by this `harness` SQLite ledger on one host)*
- **1. Enforcement point:** Atomic `BEGIN IMMEDIATE` reservation (`hold -> settle / settle_partial / release / unknown`) with `UNIQUE` idempotency key and conservative `Unknown` accounting on crash/ambiguity.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves the core invariant `∀ budget b: Σ(held) + Σ(settled) + Σ(unknown_kept) <= b.limit` across all interleaved concurrency schedules (serializable via `BEGIN IMMEDIATE`).
  - *OS/SQLite:* Relies on local POSIX filesystem semantics (NOT NFS/SMB), SQLite ACID commit (`synchronous=FULL` for power-loss durability, `wal.html`), single-host lock integrity (no `fork()` sharing DB FDs), and non-bypass of the ledger by workers.
- **3. Edge cases / failure modes:** Variable-cost requests where actual tokens exceed pre-call hold estimate (cannot un-spend retroactively — hold pessimistic upper bound or treat post-call overrun as debt against future budget); crash after provider call but before `settle` (must remain `Unknown`, not auto-refunded!); `SQLITE_BUSY` under bursts (use `BEGIN IMMEDIATE` + `busy_timeout` + retry with jitter); `BEGIN DEFERRED` bug silently ignoring `busy_timeout` (strictly forbidden!).
- **4. Remaining unknowns:** Latency/throughput of `synchronous=FULL` vs `NORMAL` under parallel workflows on the target old laptop's SSD/HDD (**S10** benchmark).

#### Scenario H: Require explicit authorization before switching models, accounts, or billing modes when a requested resource becomes unavailable
- **Classification:** `STRICTLY ENFORCEABLE` *(inside `harness` deterministic scheduler/state machine)*
- **1. Enforcement point:** Orchestrator transition guard on fallback/retry edges: changing any of `(model_id, account_id, billing_mode)` from the step's pinned binding is **prohibited** unless a valid `ExplicitAuthGrant` matches the exact `(from_binding, to_binding, reason, scope, expiry)`.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves no transition mutates `(model_id, account_id, billing_mode)` without an `ExplicitAuthGrant` witness, and no automatic retry loop targets a different account or model (also enforces Section 19 anti-evasion rule!).
  - *External:* Cannot prevent an external provider backend from transparently routing/downgrading a model alias server-side (e.g., silent fallback from flagship to smaller model) unless response metadata exposes the actually served model ID and `harness` audits it post-call!
- **3. Edge cases / failure modes:** Provider model alias silently redirects to a different model; user approves switching model A->B for *this* step, must not leak to subsequent steps; switching account A->B must re-run workspace confidentiality allowlist (Section 16) — approval alone shouldn't bypass an explicit workspace `deny`!
- **4. Remaining unknowns:** Whether providers report the exact resolved `served_model_id` in OAuth/Codex/ACP responses.

#### Scenario I: Prevent one account or workspace from accessing another account's credentials, artifacts, or unauthorized data
- **Classification:** `BEST-EFFORT` *(same-UID host without OS sandboxing)* | `CONDITIONAL` *(with `bwrap` mount/PID/net namespaces and/or Landlock + strict staging — `REQUIRES EXPERIMENT` for **S09** / **S06**)* | `NOT SUPPORTED` *(e.g., Anthropic keyless Console profiles under `CLAUDE_CONFIG_DIR` alone, #8)*
- **1. Enforcement point:** Defense-in-depth: (a) explicit `inputs` + artifact provenance check in `harness` policy engine; (b) isolated per-account HTTP pools, `env_clear()`, isolated config/temp dirs (`0700`/`0600`), scrubbed Git env; (c) OS-level sandboxing (`bwrap` / Landlock) hiding host `$HOME`, other accounts' vaults/runtime dirs, `/proc` sibling envs, and `.git/hooks`.
- **2. Lean 4 vs. External/OS/Provider guarantees:**
  - *Lean 4:* Proves the **orchestrator** never passes an artifact/credential handle whose `(tenant_id, workspace_id, account_id)` violates policy into a request/spawn command descriptor.
  - *OS/Kernel:* Actual isolation of arbitrary shell commands executed by an agentic CLI depends entirely on Linux kernel namespaces (`bwrap`), Landlock LSM, separate UIDs, or VMs. **Without OS isolation, same-UID subprocesses can read anything the user owns** (and `git worktree` shares `.git/`!).
- **3. Edge cases / failure modes:** Distro blocks unprivileged user namespaces (`bwrap` fails — must NOT silently fall back to unsandboxed execution when strict isolation is requested!); symlink escape from staged workspace dir; agent invokes `git` which reads shared `.git/config` or hooks; CLI reads `/proc/self/environ` or sibling `/proc/<pid>/environ`; clipboard/D-Bus/SSH-agent leakage; cross-account prompt injection via shared temp dir `/tmp`.
- **4. Remaining unknowns:** Exact kernel version, Landlock ABI, and AppArmor/userns policy on target headless laptop; whether external CLIs (Codex, Antigravity ACP) function cleanly inside `bwrap` + read-only `/`.

---

## Cross-Provider Discrepancies & Unknowns Observed

1. **Auth mechanism & policy asymmetry:** OpenAI has documented `siwc` + `codex app-server` (Worker A, #7), Google Antigravity uses unmodified `agy -p` / `agy acp` (Worker B, #6; raw token extraction/proxying barred), while Anthropic consumer subscription third-party integration is `RESTRICTED` (**A05**, Worker C, #8; `support 13189465` warns third-party tools may draw usage credits). Do not design a single lowest-common-denominator auth abstraction that conceals these differences.
2. **Quota observability asymmetry:** Exact bucket units, scopes, and reset headers vary widely: OpenAI native SIWC has **no** pre-flight quota endpoint (only Codex `account/rateLimits/read`, **A10**); Google has `agy usage --json` whose standalone schema is unpublished (**A11**); Anthropic has 3 diverging reactive schemas across Python SDK / TS SDK / CLI `statusline` and no pre-flight API (**A09**).
3. **Config isolation heterogeneity:** Codex uses `CODEX_HOME`; Pi uses `PI_CODING_AGENT_DIR`; Anthropic `CLAUDE_CONFIG_DIR` isolates `claude.ai` `.credentials.json` (`0600`) **but NOT** keyless Console `user_oauth` in `~/.config/anthropic` (#8); Google Antigravity has **no** documented `AGY_CONFIG_DIR` env var (single keyring login per OS user, falling back to file-backed OAuth when headless without D-Bus, #6).
4. **Cross-client shared-bucket ambiguity:** Whether direct OAuth requests and CLI/app-server requests hit the same quota bucket (**A10**) or different ones cannot be inferred from general OAuth specs alone.
5. **Terms-of-Service & limit-evasion alignment:** OpenAI `sign-in-with-chatgpt-terms` §3.1 explicitly prohibits creating multiple accounts, splitting usage, or rotating accounts to bypass limits (#7), while Anthropic and Google forbid circumventing limits/credential sharing — making automatic account rotation unsafe and strictly out-of-policy across all three providers.

---

## Cross-Worker Integration Notes (From #6 Google, #7 OpenAI, #8 Anthropic)

Synthesizing findings posted after initial drafting (for coordinator reconciliation — no other worker's file was edited):

- **A12 (shared buckets) refuted across all three providers at `E1`:**
  - *OpenAI (#7):* Plus/Business share 5h + weekly pools across ChatGPT, Codex, Excel & all SIWC apps; Pro is weekly-only; speed multipliers (`2x`–`8x`) and credit rates (`80x`) break any linear token-to-% assumption.
  - *Google (#6):* Neon/Carbon/Helium/Hydrogen share one Gemini pool with 5h + weekly caps on paid Pro/Ultra (Workspace Team/PAYG differ).
  - *Anthropic (#8):* Models share `five_hour` (excl. verified Ultra) + `seven_day` across surfaces, plus separate weekly caps for Opus/Sonnet/Fable.
- **Scenario D (silent paid credit consumption) — concrete provider gaps beyond env stripping:**
  - *OpenAI (#7):* Personal ChatGPT plans can consume **purchased ChatGPT credits** via a web-side global toggle with no client API to inspect it.
  - *Google (#6):* `useG1Credits` defaults `false` (consumer only; does not govern Workspace/GCP Prepay Cloud credits).
  - *Anthropic (#8):* `ANTHROPIC_API_KEY` overrides subscription OAuth in `-p`; **Fable in `-p`/SDK silently bills usage credits without asking**; no CLI flag disables web-side overage credits. Therefore **D is strictly enforceable only for `harness`-owned native paths without server-side overage**, and **`BEST-EFFORT`** for opaque subscription CLIs.
- **External CLI silent-failure & escalation hazards (Scenarios H & I, A06):**
  - *Google (#6):* `hooks.json` `PreToolUse` **fails open** on crash/timeout/invalid JSON; Linux `--sandbox` and `auto` mode **silently turn off** when unprivileged user namespaces are unavailable (`v1.4.4+`); soft-denied `Ask` tools exit `0`.
  - *Anthropic (#8):* `--bare` (planned future `-p` default) ignores `claude.ai`/Console/`CLAUDE_CODE_OAUTH_TOKEN`; non-bare `-p` runs project `.claude/settings.json` hooks & `.mcp.json` even in untrusted folders; must explicitly suppress silent model/account fallback (`CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1`, `switchModelsOnFlag: false`, omit `--fallback-model` / `--allow-account-switch`).
  - *OpenAI (#7):* SIWC `env_key="ACCESS_TOKEN"` Codex mode requires restart + `thread/resume` on token expiry; direct HTTP `POST /responses/{id}/cancel` requires `background: true` (forbidden on SIWC -> client-side abort only, vs Codex `turn/interrupt`).
- **Spike ID reconciliation:** Keep provider spikes separate from cross-provider architecture spikes — coordinator should assign non-overlapping IDs (provisional below: **`S09`** and **`S10`**, avoiding collision with Worker B's `S05–S07` and Worker C's `S08`).

---

## Proposed Architecture-Level Experiments / Spike Inputs (Provisional S09–S10)

These are **proposals only** (do not execute inside this research-only task). Record outputs under `research/spikes/` using the `research-spike` skill once approved. *(Note: provisionally numbered `S09`/`S10` to avoid colliding with Worker B's Google `S05–S07` and Worker C's Anthropic `S08` — coordinator to confirm final IDs.)*

### S09 (formerly draft S07) — Multi-Account Credential & Runtime Isolation Spike (Maps to **A04, A07**, Scenario **I**, **D**)
1. **Host capability probe (target headless laptop):** Capture `uname -a`, systemd version, TPM2 presence (`/dev/tpmrm0`), D-Bus session bus status (with/without desktop login & `loginctl enable-linger`), `/proc/sys/kernel/keys/{maxkeys,maxbytes}`, Landlock ABI version, `bwrap` unprivileged userns test, swap status (`swapon --show`), and root filesystem type.
2. **Headless secret storage benchmark (A07):** Test minimal encrypted-at-rest vault prototype (`age` or AEAD file `0600` in `0700` dir) + optional `systemd-creds` KEK unseal on reboot without GUI/D-Bus. Confirm `PR_SET_DUMPABLE=0` prevents core dumps of dummy secret bytes.
3. **OAuth single-flight refresh race test:** Mock local token server implementing strict RFC 9700 §4.14 refresh-token rotation (family revocation on reuse) + 20 concurrent Rust tasks across 2 processes. Verify `flock` + `token_generation` CAS yields **1** refresh call and zero revocations; test crash-after-rotate recovery -> `NeedsReauth`.
4. **Concurrent external-CLI isolation test (A04):** Run two dummy/test isolated environments (Account Slot 1 vs Slot 2) simultaneously with `env_clear()`, separate `HOME`, `XDG_*`, `TMPDIR`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0`, and dummy canary `OPENAI_API_KEY`/`ANTHROPIC_API_KEY`/`GEMINI_API_KEY` in parent env. Use `strace -f -e trace=openat,connect` (or canary files in host `~/.codex`, `~/.config`, `~/.gemini`, etc.) to detect any escaped reads/writes or leaked canary env vars.
5. **OS sandbox & worktree boundary check:** Test `bwrap` and/or Landlock wrapping a dummy subprocess targeting a `git worktree` — confirm whether `.git/hooks`, sibling worktree, and sibling `runtime/<other-account>` are unreadable/unwritable, and confirm `systemd-run --user` kills orphaned grandchild processes cleanly before releasing a slot.

### S10 (formerly draft S08) — SQLite WAL Reservation & Crash-Recovery Benchmark (Maps to **A13**, Scenarios **C, G, F**)
1. **Concurrency stress test:** Spawn N concurrent tasks/threads racing to acquire `cap=2` slots (Scenario C) and finite local token budgets (Scenario G) using `WAL` + `BEGIN IMMEDIATE` + `busy_timeout`. Assert zero oversubscription and compare `synchronous=FULL` vs `NORMAL` latency on the target laptop's disk.
2. **Deferred-vs-Immediate regression test:** Deliberately reproduce `BEGIN DEFERRED` read->write upgrade failing with instant `SQLITE_BUSY` despite `busy_timeout=5000`, verifying why `BEGIN IMMEDIATE` / single-statement `UPDATE ... RETURNING` is mandatory.
3. **Crash / kill-9 recovery test:** `SIGKILL` worker while reservation is `Held` -> verify reaper moves concurrency slot only after cgroup death confirmation and moves consumable budget hold to `Unknown` (never silently `0`).
4. **Clock-skew & pause-until-reset test (Scenario F):** Simulate `429 Retry-After` (both integer seconds and HTTP-date with ±60s skewed clock) + daemon restart mid-pause; verify zero dispatches before deadline and correct `Date`-header skew detection.
5. **Auth-epoch logout fencing test:** Bump `auth_epoch` mid-flight while a mock refresh & mock long request are running -> verify stale refresh tokens are discarded, queued tasks stop fail-safe without switching accounts/billing modes, and in-flight cancellation triggers.

---

## Follow-Up Checklist (For Coordinator Review — Do Not Edit Other Files Yet)

- [ ] Cross-check Worker A (OpenAI), Worker B (Google/Antigravity), and Worker C (Anthropic) outputs against the capability taxonomy (Section 6) and cross-provider discrepancies.
- [ ] Schedule live provisional spikes **`S09`** and **`S10`** (after confirming final numbering alongside `S01–S08`) on the actual target headless Linux laptop before finalizing **A04, A07, A09, A12, A13**.
- [ ] Update `docs/assumptions.md` (`A07`, `A13` especially) and `research/R01-*.md` / `research/R02-*.md` only after coordinator synthesis.
- [ ] Archive raw snapshots of RFC 9700 §4.14, SQLite docs, and provider ToS clauses before promoting any security claim to future ADRs or OpenSpec specs.
