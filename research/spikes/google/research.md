# Spike Research: Google / Antigravity (R01 / R02)

- **Date accessed:** 2026-12-21
- **Tracks:** R01 (Provider Authentication & Entitlements), R02 (Model Discovery & Quota Observability)
- **Worker:** `google-researcher` (documentation-only research pass; **no** OAuth logins, inference calls, credential inspection, or `agy usage` live executions performed)
- **Assumptions addressed:** A03, A04, A06, A07, A09, A11, A12, A13
- **Evidence ceiling:** **E1** (Verified from official documentation fetched on `2026-12-21`) and **E0** (Unverified assumption / open hypothesis). **No E2/E3 claims are made in this document.**
- **Documented product versions at access date** (`https://antigravity.google/api/releases.json`, accessed `2026-12-21`):
  - Antigravity App (`hub`): `2.42.0` (`2026-12-17`)
  - Antigravity CLI (`cli`): `1.5.30` (`2026-12-12`)
  - Antigravity IDE (`ide`): `2.10.0` (`2026-12-04`)
  - Antigravity Python SDK (`sdk`): `0.1.24` (`2026-11-16`)
  - Latest model launch (`models`): `gemini-helium` (`2026-12-18`)
  - ACP registry extensions (`jetbrains`, `xcode`, `zed`): `1.5.0` (`2026-11-10`)

> [!IMPORTANT]
> **Critical Architectural Boundary (Terms of Service):** Google Antigravity Terms of Service (`https://antigravity.google/terms/`) **explicitly prohibit** using Antigravity OAuth credentials directly in third-party software outside the official runtime or repurposing the Antigravity harness as a raw model proxy for an external agent loop. Running the **unmodified** Antigravity runtime via `agy acp` or `agy -p` headless mode—including calling it as a tool or subagent from another harness—is **explicitly permitted**. Native Rust HTTP calls are permitted only against official API-key / Google Cloud Vertex (`aiplatform.googleapis.com`) billing paths (or, for personal Google AI Ultra only, the 7-app fixed 30-day pilot ending `2027-01-09`—not arbitrary harnesses).

---

## Executive Summary

| Dimension | Capability State | Evidence | Key Finding for `bifrost` |
|---|---|---|---|
| **Subscription Terms for `bifrost`** | `RESTRICTED` | E1 | `agy -p` and `agy acp` from an external harness are explicitly permitted; raw OAuth token extraction/proxying is explicitly prohibited. |
| **Native Rust HTTP (subscription)** | `UNSUPPORTED` | E1 | Prohibited by Antigravity ToS. Only `GEMINI_API_KEY` / Vertex API paths allow native Rust HTTP clients. |
| **Headless CLI (`agy -p`)** | `DOCUMENTED` | E1 | Mature non-interactive interface with `text`/`json`/`stream-json` outputs, `--input-format stream-json` persistent turns, `--json-schema`, `--model`, `--effort`, `--agent`, `--conversation`, `--print-timeout`. |
| **ACP Server (`agy acp`)** | `CONDITIONAL` | E1 | Speaks ACP v1 over stdio JSON-RPC. Supports `model`/`thought_level`/`mode` config options, `session/load`, `resume`, `list`, `fork`, `close`, `session/cancel`, multimodal prompts, MCP, hooks. **Does NOT document** ACP quota methods (`quota/status`) or `systemPrompt` on `session/new` (both are ACP RFDs). |
| **Official Quota Discovery** | `CONDITIONAL` | E1 | `agy usage --json` (`v1.5.22+`) and `statusLine` JSON (`quota` map) exist for account-auth sessions (unavailable with `GEMINI_API_KEY`). **Exact standalone `agy usage --json` schema is NOT published in official docs.** |
| **Shared Model-Group Quotas** | `DOCUMENTED` | E1 | Models in a group share 5-hour and weekly limits (consumer Pro/Ultra). Gemini Neon/Carbon/Helium/Hydrogen share one "shared Gemini quota" pool. Workspace Team/PAYG have **no** consumer 5h/weekly resets. |
| **AI Credit Overages Control** | `DOCUMENTED` | E1 | CLI `useG1Credits` defaults to `false` (consumer Google One AI credits only). Separate from Google Cloud API Prepay credits and Workspace prepaid credits. |
| **Multi-Account Isolation** | `UNVERIFIED` / `UNSUPPORTED` | E1 / E0 | No documented `AGY_CONFIG_DIR` / profile selector flag or env var. OS keyring holds a single global login per OS user; headless Linux without D-Bus falls back to file-backed token storage (path/env override undocumented). |
| **Python SDK Auth** | `DOCUMENTED` | E1 | Supports `GEMINI_API_KEY`, Vertex Express API key, Vertex Standard ADC, and local offline models. **No consumer Google AI Pro/Ultra OAuth subscription auth.** |
| **Direct Gemini API via AI Pro** | `UNSUPPORTED` (direct) / `CONDITIONAL` (credits) | E1 | AI Pro does **not** grant raw subscription-backed Gemini API access. Paid Pro/Ultra include monthly promotional Cloud credits ($10 / $40 / $100) for a *separate* Prepay Cloud Billing account (requires initial Prepay deposit, usually ≥$5). |

---

## 1. Detailed Findings (Scope Topics 1–20)

Every finding below follows the required schema: finding/capability, exact official URL, document section, date accessed, version requirement, evidence level, capability state, auth/subscription restrictions, implications for `bifrost`, and remaining unknowns.

### 1.1 Google AI Pro / Ultra / Free / Workspace Subscription Entitlements

- **Finding / Capability:** Personal Google Accounts (`@gmail.com`) map to distinct Antigravity tiers with sharply different quotas, reset windows, and model access:
  - **Free (`$0/month`) & Google AI Plus:** Baseline weekly agent quota only (no 5-hour rolling window); Gemini Helium & Gemini Hydrogen only; unlimited Tab completions; CLI/Dynamic Workflows/Swarm access included.
  - **Google AI Pro (`$19.99/month`, paid or eligible premium-device trial):** High rolling **5-hour** quota capped by a **weekly** limit; unlocks Gemini Neon, Gemini Carbon, Orchestrator, and (non-trial only) Claude Sonnet/Opus 5.5 (thinking). **Standard free/promotional Pro trials** get *lower* quota and limited models (Helium & Hydrogen only — NOT Neon/Carbon/Claude).
  - **Google AI Ultra (`$99.99/month` entry; 5x / 20x tiers referenced in AI Studio docs):** Highest 5-hour and weekly quotas; full Gemini & partner model access; additionally eligible for the fixed 30-day third-party coding agent pilot (through `2027-01-09`) for 7 listed apps only.
  - **Google Workspace / Gemini Team Plans / Workspace PAYG / Gemini Enterprise:** Standard Workspace does **not** bundle Antigravity usage. Gemini Team plans (Team Standard ~1x Pro, Team Premium 5x Standard, up to 200 seats) and Workspace PAYG (prepaid credits) have **no consumer 5h/weekly resets** and **no personal BYOK or `useG1Credits`**. Enterprise seats start at `$30/seat/month` or `$0` seat fee PAYG via Google Cloud.
- **Official Source URLs:**
  - `https://antigravity.google/docs/plans.md` — Sections: `Baseline quota`, `Overages`, `Bring your own Gemini API key`, `Other`
  - `https://antigravity.google/pricing/` — JSON-LD `SoftwareApplication.offers`
  - `https://antigravity.google/docs/workspace.md` — Sections: `Gemini Team plans`, `Pay-as-you-go eligibility`, `Supported models`
  - `https://antigravity.google/docs/faq.md` — Sections: `Can I use Antigravity with my Google Workspace account?`, `How do I upgrade to a paid Google AI plan?`
  - `https://aistudio.google.com/docs/google-ai-plans` — Section: `Plan benefits`
- **Date accessed:** `2026-12-21`
- **Version requirement:** N/A (account entitlement policy; note `gemini-helium` launched `2026-12-18`, `gemini-4-neon` `2026-11-18`, `gemini-4-hydrogen` `2026-11-12`, `gemini-4-carbon` `2026-11-10`).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Personal `@gmail.com` accounts only for Google One AI Pro/Ultra plans; 18+ age verification and supported region required. Free/promotional Pro trials differ materially from paid Pro.
- **Implications for `bifrost`:** Account metadata in `bifrost` MUST distinguish `account_type` (`personal_free`, `personal_plus`, `personal_pro_trial`, `personal_pro_paid`, `personal_ultra`, `workspace_team`, `workspace_payg`, `gcp_payg`, `enterprise`) because reset semantics, model catalogs, and overage toggles differ per type. Do not assume "AI Pro" implies Neon/Carbon/Claude access without checking live account discovery (`agy models`).
- **Remaining unknowns:** Exact numeric quota sizes/multipliers between Free, Plus, Pro, Ultra 5x, and Ultra 20x are **not published**; docs state limits are dynamic and capacity-based ("correlate with the amount of work done by the agent"). Pricing of AI Pro annual / Ultra 20x exact SKU was not verified in `pricing.html` JSON-LD (only `$0`, `$19.99`, `$99.99`, and `$30/seat` appear in JSON-LD).

---

### 1.2 Antigravity Authentication (CLI, Desktop/IDE, Headless, Tokens/Storage)

- **Finding / Capability:**
  - **Unified local authentication layer:** Antigravity App, Antigravity CLI (`agy`), and IDE extensions share local credentials across a single local environment. Signing in on one shares credentials with the others.
  - **OS keyring primary storage:** On local machines, `agy` uses Apple Keychain (macOS), Linux Secret Service via D-Bus (`gnome-keyring` / `kwallet`), or Windows Credential Manager.
  - **File-backed fallback storage:** Over SSH, in containers, on headless Linux hosts without a D-Bus session bus, or in background `agy remote-control` daemons, `agy` falls back to file-backed OAuth credential storage (`changelog.md`: CLI `v1.1.3` bypasses keyring when no D-Bus session bus is present and skips for 1 hour after timeout; `v1.5.25` fixed keyring refresh deleting fallback file; `v1.5.27` fixed concurrent non-atomic writes leaving 0-byte token files).
  - **Shell auth subcommands (`v1.5.28+`):** `agy login`, `agy login --no-browser` (prints URL, paste auth code), `agy login --status` (exits `0` if signed in, `1` otherwise), `agy logout`. `--no-browser` and `--status` cannot be combined.
  - **Enterprise / API key alternatives:** `AGY_ADC_AUTH=true` with `gcloud auth application-default login` (GCP/Enterprise), or `modelProvider: "gemini"` in `~/.gemini/antigravity-cli/settings.json` + `GEMINI_API_KEY` env var (CLI does **not** load `.env` files and ignores `GOOGLE_API_KEY`). Setting `GEMINI_API_KEY` alone without `modelProvider: "gemini"` has **no effect**.
  - **App BYOK storage:** On desktop App (`v2.38.0+`), personal Gemini API key is stored in OS keychain (`antigravity.byok`) on macOS/Windows, or `0600` `~/.config/antigravity/byok-secrets.json` on Linux.
- **Official Source URLs:**
  - `https://antigravity.google/docs/install.md` — Sections: `Authenticate`, `Antigravity CLI`, `Signing in and checking status from the shell`, `Remote SSH OAuth flow`, `Using a Gemini API key`, `Application Default Credentials (ADC)`
  - `https://antigravity.google/docs/cli/troubleshooting.md` — Section: `Authorize keyring permissions`
  - `https://antigravity.google/docs/cli/reference.md` — Section: `Command-line subcommands`
  - `https://antigravity.google/docs/models.md` — Section: `Key storage`
  - `https://antigravity.google/docs/changelog.md` — Entries for CLI `v1.1.3`, `v1.5.25`, `v1.5.27`, `v1.5.28`
- **Date accessed:** `2026-12-21`
- **Version requirement:** `agy login` / `agy logout` require CLI `v1.5.28+`; D-Bus bypass fix in `v1.1.3+`; fallback file locking/atomic write fix in `v1.5.27+`.
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Headless `-p` requires pre-existing cached credentials; otherwise fails immediately with `authentication required`. Personal `GEMINI_API_KEY` BYOK is unsupported for Workspace/Enterprise.
- **Implications for `bifrost`:** On a headless Linux laptop without a desktop keyring daemon, `agy` automatically bypasses D-Bus keyring and uses file-backed OAuth token storage — good for avoiding keyring hang, **but** requires spike testing (S06/S07) to confirm exact file path, file permissions (`0600`?), refresh behavior, and at-rest encryption options (`A07`). Note that `agy` `v1.5.27+` is a minimum version floor to avoid 0-byte credential corruption under concurrency.
- **Remaining unknowns:** Exact filesystem path and format of the CLI's fallback OAuth token file; OAuth client ID, token TTL, refresh token rotation policy, and exact OAuth scopes (none are published in official docs).

---

### 1.3 Antigravity Headless CLI (`agy` commands, flags, exit codes)

- **Finding / Capability:**
  - **Single-prompt non-interactive mode:** `agy -p "<prompt>"` (aliases `--print`, `--prompt`). Response goes to `stdout`; diagnostics, errors, progress, and permission notices go to `stderr`.
  - **Output formats (`--output-format`):**
    - `text` (default)
    - `json`: single envelope with `conversation_id`, `status`, `response`, `error` (on failure), `duration_seconds`, `num_turns`, `structured_output` (with `--json-schema`), `json_schema` (with `--json-schema`), `usage` (`input_tokens`, `output_tokens`, `thinking_tokens`, `cache_read_tokens`, `total_tokens`).
    - `stream-json`: NDJSON lines emitting `init` (`cwd`, `tools`, `permission_mode`, optional `model`/`agent`/`json_schema`), `step_update` (`conversation_id`, `step_index`, `state`: `ACTIVE`/`DONE`, `step_type`, `tool_name`, `text_delta`, `duration_seconds`, `usage`, `tool_info`, `subagent_info`), and terminal `result` (same shape as `json`).
  - **Persistent multi-turn stdin driver:** `--input-format stream-json` (requires `--output-format stream-json`). Accepts `{"event":"user","message":{"content":"..."}}` or array of `{type:"text", text:"..."}` blocks (`text` is the **only** supported block type). Keeps one process alive across turns; emits one `result` per turn (`response` is per-turn; `num_turns`, `usage`, `duration_seconds` are **cumulative** across the session). Do NOT combine with `-p`. Closing `stdin` ends gracefully (exit `0`).
  - **Other key flags:** `--model <slug>`, `--effort <level>`, `--agent <name>`, `--mode <accept-edits|auto|plan>`, `--add-dir <path>` (repeatable), `-c`/`--continue`, `--conversation <id>`, `--json-schema <str|file|primitive>`, `--print-timeout <duration>` (`0s` = wait indefinitely for turn + background tasks since `v1.5.0`), `--disable-slash-commands`, `--sandbox`, `--settings <json|path>` (per-session override, never written to disk!), `--dangerously-skip-permissions`, `--project`, `--new-project`, `--log-file`.
  - **Standalone subcommands:** `acp`, `agents`, `changelog`, `conversations` (`list`, `clean`, `compact`), `help`, `install`, `login`, `logout`, `mcp`, `mic-serve`, `models`, `plugin`, `remote-control`, `update`, `usage`.
  - **Exit codes & statuses:**
    - `0`: completed (NOTE: soft-denied `Ask` tool actions in headless mode **still exit `0`** and print notice to `stderr`!).
    - `1` (or non-zero): failed to produce a response (e.g., unknown `--model`, invalid JSON line on stdin, missing `event` field, non-`text` content block, auth required).
    - `2`: `control_request`/`control_response` events or CLI-handled slash commands like `/model` or `/usage` sent over `--input-format stream-json`.
    - Terminal `status` values: `SUCCESS`, `ERROR`, `CANCELED`, `INTERRUPTED`, `INVALID`, `WAITING`, `RUNNING`.
    - Headless mode fails **loudly** on unknown `--model` (no silent fallback).
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/headless.md` — all sections
  - `https://antigravity.google/docs/cli/reference.md` — Sections: `Command-line flags`, `Command-line subcommands`, `Configuration keys (settings.json)`
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.5.0` (`--print-timeout` wait behavior), `v1.5.7` (default `auto` mode where available)
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.0+` (wait for background tasks without hidden 30m limit); `v1.5.7+` (`auto` default where available); `v1.5.22+` (`agy usage`); `v1.5.28+` (`agy login`/`logout`).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Works with cached personal/Workspace/Enterprise/ADC credentials or `modelProvider: "gemini"` + `GEMINI_API_KEY`.
- **Implications for `bifrost`:** `agy --input-format stream-json --output-format stream-json --settings <json>` is a **remarkably strong** execution primitive for deterministic workflows (per-session config overrides without mutating disk, strict model pinning with fail-loud exit `1`, JSON schema enforcement, per-step token tracking, cumulative cost counters). Watch out for **soft-denied tools exiting `0`** — `bifrost` must parse `stderr` or inspect `step_update` tool errors/denials rather than trusting exit code `0` alone!
- **Remaining unknowns:** Exact exit code on `CANCELED` / `INTERRUPTED` / `--print-timeout` expiration; whether `usage` in `result` distinguishes subagent tokens from root tokens or includes background classifier calls; exact schema of `subagent_info`; whether `--settings` can override `useG1Credits` and `permissions` cleanly per invocation without touching disk.

---

### 1.4 Agent Client Protocol (ACP) — Spec, Transport, Auth, Capabilities, Quota Refresh, Lifecycle

- **Finding / Capability:**
  - **Server invocation & transport:** `agy acp [flags]` starts `Antigravity ACP Server` speaking **ACP protocol version 1** over `stdio` JSON-RPC 2.0 (newline-delimited or `Content-Length` framed; EOF reader fix in `v1.5.26`).
  - **Server flags:** `--add-dir` (repeatable), `--agent <name>`, `--sandbox`, `--dangerously-skip-permissions`, `--process-per-session` (isolates each session in its own worker process; default for ACP Registry installs), `--ide-mcp-port <port>` (requires `nc`), `--login` (interactive SSH terminal login), `--log-file <path>`, `--disable-telemetry`.
  - **Authentication methods (`authMethods`):**
    - `oauth-personal` — unified browser flow (personal + Enterprise SSO/BYOID/WIF)
    - `gemini-api-key` — reads `GEMINI_API_KEY` from agent env or client `_meta`
    - `agent-platform` — Vertex AI / ADC (`GOOGLE_CLOUD_PROJECT`, `GOOGLE_CLOUD_LOCATION`, or `gcp.*` in `settings.json`)
    - `terminal-login` — personal Google Account code-paste SSH login (only offered if client advertises `clientCapabilities.auth.terminal`)
    - Unauthenticated requests fail with JSON-RPC error code `-32000` (`Authentication required`).
  - **Session lifecycle:** `session/new`, `session/load`, `session/resume` (reopens without replaying history), `session/list` (CLI + legacy imported ACP conversations only; App/IDE conversations return `-32002`), `session/fork` (`v1.5.23+`, optional per-turn `_meta.jetbrains.air.fork` `messageId` in `v1.5.28+`), `session/close`. Missing session ID returns `-32002` (`v1.5.23+`).
  - **Config options & modes:** Exposes `configOptions` with IDs `model`, `thought_level` (`None`, `Low`, `Medium`, `High`, `Extra`, `Max`), and `mode` (`default`, `accept-edits`, `auto`, `plan`). Also supports `session/set_model`, `session/set_mode`, `session/set_config_option`.
  - **Capabilities / updates:** Streaming tool calls & inline diffs, permission requests (`Allow`/`Deny`, honors `settings.json` rules fixed in `v1.5.30`), multimodal prompts (images, audio, video, PDF in `v1.5.27+`), MCP stdio & HTTP (`mcpCapabilities.http` in single-process mode `v1.5.26+`, lazy tool loading), ACP elicitation forms, steering (sending prompt mid-turn steers active turn), `autoReview` metadata (`v1.5.25+`), context-window `usage_update` (`used`, `size`, `v1.5.8+`).
  - **Hooks:** Runs `.agents/hooks.json` and `~/.gemini/config/hooks.json` (shell via `sh -c` with cwd at the `hooks.json` dir; strict config validation).
  - **CPU cap:** `agy acp` and `agy` cap in-process `GOMAXPROCS` at `4` (`v1.5.28+`).
  - **Critical ACP spec vs `agy acp` gap:**
    - `quota/status`, `quota/status_update`, and structured `Quota exceeded` errors are **ACP RFDs** (`https://agentclientprotocol.com/rfds/quotas-and-limits.md`), **NOT** part of baseline ACP v1 and **NOT** documented as implemented in `agy acp`.
    - `systemPrompt` on `session/new` is an **ACP RFD** (`https://agentclientprotocol.com/rfds/client-system-prompt.md`), **NOT** baseline ACP v1 and **NOT** documented in `agy acp`.
    - `token_usage` per-model-call notification is a **Draft ACP RFD** (`https://agentclientprotocol.com/rfds/token-usage.md`).
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/acp.md` — full page
  - `https://antigravity.google/docs/ide/extensions/acp.md` — Sections: `Work with the agent`, `Models, thinking level, and modes`, `Permissions`, `Sessions`, `Hooks`, `Authentication`, `Flags`
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.5.0`, `v1.5.1`, `v1.5.4`, `v1.5.8`, `v1.5.23`, `v1.5.25`, `v1.5.26`, `v1.5.27`, `v1.5.28`, `v1.5.30`
  - `https://agentclientprotocol.com/protocol/v1/authentication.md`
  - `https://agentclientprotocol.com/protocol/v1/session-config-options.md`
  - `https://agentclientprotocol.com/protocol/v1/cancellation.md`
  - `https://agentclientprotocol.com/rfds/quotas-and-limits.md` (RFD only)
  - `https://agentclientprotocol.com/rfds/client-system-prompt.md` (RFD only)
  - `https://agentclientprotocol.com/rfds/token-usage.md` (Draft RFD only)
  - `https://agentclientprotocol.com/rfds/session-usage.md` (RFD; `usage_update` implemented in `agy acp` v1.5.8+)
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.0+` (initial `agy acp`); `v1.5.30+` strongly recommended (fixes `agy acp` ignoring saved `settings.json` permission rules!).
- **Evidence level:** `E1`
- **Capability state:** `CONDITIONAL` (session/model/permission/cancel lifecycle `DOCUMENTED`; account quota refresh and system prompt delivery **not** documented in `agy acp`)
- **Auth / subscription restrictions:** Reuses cached `agy` login or accepts `GEMINI_API_KEY` / ADC. Note `agy acp --login` is documented for **personal Google Accounts only**.
- **Implications for `bifrost`:** `agy acp --process-per-session` is a strong structured backend for interactive/long-lived sessions, cancellation, steering, and permission callbacks — **and** allows Rust to drive it over stdio JSON-RPC without Python. However, `bifrost` **cannot** rely on ACP for account-level quota refresh (must shell out to `agy usage --json` separately) or for arbitrary system prompts (must use `--agent` custom Markdown agent definitions or hooks). Also note `--process-per-session` memory footprint on a resource-constrained laptop must be benchmarked.
- **Remaining unknowns:** Exact `initialize` capability JSON emitted by `agy acp` `v1.5.30` (whether any `_meta.antigravity.*` fields carry quota, system prompt, or billing metadata); exact model IDs returned in `configOptions[id="model"]` vs `agy models` slugs; whether `session/set_model` rejects invalid model IDs deterministically; whether `agy acp` supports passing per-session settings overrides analogous to CLI `--settings`.

---

### 1.5 Model Discovery and Model Selection (CLI & ACP)

- **Finding / Capability:**
  - **CLI discovery:** `agy models` lists all model identifiers/slugs available to the authenticated account (one slug + display name per line; **no JSON output flag is documented** for `agy models`).
  - **CLI selection:** `--model <slug>` (startup, fails loudly with exit `1` in headless mode if unknown), `/model` (TUI picker, persists to `settings.json`), `/model <model> <prompt>` (single-turn override in TUI). Note: `settings.json` stores `model` by label; `--model` accepts slug or name (e.g., `"Orchestrator (Neon)"` or `gemini-pro-orchestrator-neon`).
  - **ACP discovery & selection:** Server returns account-available models in `configOptions` under `id: "model"` during session setup (`session/new`, `session/load`, `session/resume`); selectable via `session/set_config_option` or `session/set_model`.
  - **Mid-turn behavior:** Changing the reasoning model during an active turn keeps the previous model until that turn completes (or is cancelled).
  - **Enterprise / ADC discovery (`v1.5.30+`):** `AGY_ADC_AUTH` sessions now fetch their live model catalog from the Google Cloud default-config endpoint by default (falling back to built-in catalog if disabled).
  - **Custom models (API key only):** `customModelsConfig` in `settings.json` adds custom `gemini-api://<base_url>/models/<model>` entries only when `modelProvider: "gemini"` and `GEMINI_API_KEY` are set (ignored for account sign-in).
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/headless.md` — Section: `Select a model, effort, or agent`
  - `https://antigravity.google/docs/models.md` — Sections: `Select a model`, `Antigravity CLI`
  - `https://antigravity.google/docs/ide/extensions/acp.md` — Section: `Models, thinking level, and modes`
  - `https://antigravity.google/docs/settings.md` — Sections: `Settings available only in settings.json`, `customModelsConfig and gcp`
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.5.30` (`AGY_ADC_AUTH` live model catalog)
- **Date accessed:** `2026-12-21`
- **Version requirement:** `agy acp` `v1.5.0+` (`v1.5.1+` expanded model access across ACP clients); ADC live catalog `v1.5.30+`.
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Returned model lists are strictly scoped by plan entitlement (Free/Plus vs Pro trial vs Pro paid vs Ultra vs Enterprise vs Admin Console allowlist).
- **Implications for `bifrost`:** Directly validates **A03** in principle (`Scoped` once live-tested): both CLI (`--model`) and ACP (`model` config option / `session/set_model`) support programmatic selection from the account's entitled catalog. Because `agy models` has no documented `--json` flag, ACP `session/new` `configOptions` is cleaner for machine-readable discovery if available, or `bifrost` parses `agy models` text output.
- **Remaining unknowns:** Exact `agy models` output format on Free/Pro trial/Pro paid/Ultra (whether unavailable models are hidden or shown); whether `agy models` has an undocumented `--json` flag; exact `session/new` `configOptions` values for `model` and `thought_level` in `agy acp` `v1.5.30`; whether `session/new` allows selecting `Orchestrator` planner/executor pairs programmatically.

---

### 1.6 Officially Documented Models (Helium, Hydrogen, Carbon, Neon & Others)

Every model name and CLI slug below is copied **verbatim** from official docs (`cli-headless.md`, `models.md`, `business-models.md`, `sdk-models.md`, `terms.html`). No IDs are fabricated.

| Display Name | Exact Documented CLI / API Slug(s) | Thinking Levels | Free / Plus | AI Pro Trial (std) | AI Pro Paid† | AI Ultra | Enterprise / GCP |
|---|---|---|---|---|---|---|---|
| **Gemini Neon** | `gemini-4-neon-xhigh`, `gemini-4-neon-high`, `gemini-4-neon-medium`, `gemini-4-neon-low` (base: `gemini-4-neon`) | `Low`, `Medium` (def), `High`, `Extra` (`xhigh`) | ❌ | ❌ (unless premium device trial) | ✅† | ✅ | ✅ |
| **Gemini Carbon** | `gemini-4-carbon-high`, `gemini-4-carbon-medium`, `gemini-4-carbon-low` (base: `gemini-4-carbon`) | `Low`, `Medium` (def), `High` | ❌ | ❌ (unless premium device trial) | ✅† | ✅ | ✅ |
| **Gemini Helium** | `gemini-helium-xhigh`, `gemini-helium-high`, `gemini-helium-medium`, `gemini-helium-low` (base: `gemini-helium`) | `Low`, `Medium`, `High` (def), `Extra` (`xhigh`) | ✅ (default) | ✅ (default) | ✅ | ✅ | ✅ |
| **Gemini Hydrogen** | `gemini-4-hydrogen-xhigh`, `gemini-4-hydrogen-high`, `gemini-4-hydrogen-medium`, `gemini-4-hydrogen-low` (base: `gemini-4-hydrogen`) | `Low`, `Medium`, `High`, `Extra` (`xhigh`) | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Orchestrator (Neon)** | `gemini-pro-orchestrator-neon` | Planner/executor configured separately; standalone `/effort` N/A | ❌ | ❌ | ✅† (custom planner/executor) | ✅ (custom planner/executor) | ❌ |
| **Orchestrator (Carbon)** | `gemini-pro-orchestrator` | Carbon High + Hydrogen High on Enterprise; custom on Pro/Ultra | ❌ | ❌ | ✅† | ✅ | ✅ (fixed Carbon H + Hydrogen H) |
| **Gemini Argon** | `gemini-4-argon-high`, `gemini-4-argon-medium` (base: `gemini-4-argon`) | `Medium`, `High` (shown in `agy models` snippet) | ❌ | ❌ | ❌ | ❌ | ✅ (GCP/Enterprise only; not Teams/WS PAYG) |
| **Gemini 3.8 Flash** | `gemini-3.8-flash-high`, `gemini-3.8-flash-medium` (base: `gemini-3.8-flash`) | `Medium`, `High` (shown in snippet) | ❌ | ❌ | ❌ | ❌ | ✅ (GCP/Enterprise only) |
| **Gemini 3.7 Flash** | `gemini-3.7-flash-high`, `gemini-3.7-flash-medium` (base: `gemini-3.7-flash`) | `Medium`, `High` (shown in snippet) | ❌ | ❌ | ❌ | ❌ | ✅ |
| **Gemini 3.6 Flash** | `gemini-3.6-flash-high`, `gemini-3.6-flash-medium` (base: `gemini-3.6-flash`) | `Medium`, `High` (shown in snippet) | ❌ | ❌ | ❌ | ❌ | ✅ |
| **Gemini 3.1 Pro** | `gemini-3.1-pro-high` (CLI) / `gemini-3.1-pro-preview` (Enterprise API table) | `High` (shown in snippet) | ❌ | ❌ | ❌ | ❌ | ✅ |
| **Claude Sonnet 5.5 (thinking)** | `claude-sonnet-5-5-{low,medium,high,max}` | `Low`, `Medium` (def), `High`, `Max` | ❌ | ❌ | ✅** (non-trial only) | ✅ | ✅** (admin opt-in + PAYG) |
| **Claude Opus 5.5 (thinking)** | `claude-opus-5-5-{low,medium,high,max}` | `Low`, `Medium` (def), `High`, `Max` | ❌ | ❌ | ✅** (non-trial only) | ✅ | ✅** (admin opt-in + PAYG) |

**Additional non-reasoning / stack / referenced models:**
- **Nano Banana 2** (`models.md`): non-customizable built-in generative image tool model.
- **`gemini-3.1-flash-lite-image`** (`sdk-models.md`): SDK `DEFAULT_IMAGE_GENERATION_MODEL` (`ModelType.IMAGE`).
- **Anthropic Fable 5 and 5.1** (`terms.html`, line 143): referenced in Antigravity Terms as consumer third-party models requiring telemetry enabled and 30-day safety retention (not listed in the main `models.md` matrix as of `2026-12-21`).

> **Notable Slug Discrepancies Verified Directly:**
> 1. **`gemini-helium` has NO `4` in its slug** — unlike `gemini-4-neon`, `gemini-4-carbon`, `gemini-4-hydrogen`, and `gemini-4-argon`! Do **not** assume `gemini-4-helium`.
> 2. **Gemini 3.1 Pro** is shown as `gemini-3.1-pro-high` in the `cli-headless.md` `agy models` example vs `gemini-3.1-pro-preview` in the `business-models.md` Enterprise table.
> 3. **Context windows:** Only **Gemini Neon** and **Gemini Helium** explicitly state `"Up to 512K tokens"` in `models.md` (whereas the `statusLine` payload example shows `1048576` for `Gemini 4 Argon (Medium)`). Do not assume context window size across models without reading live model/context telemetry.

- **Official Source URLs:**
  - `https://antigravity.google/docs/models.md` — Sections: `Reasoning model`, `Gemini Neon`, `Gemini Helium`, `Orchestrator`, `Additional models`
  - `https://antigravity.google/docs/cli/headless.md` — Section: `Select a model, effort, or agent`
  - `https://antigravity.google/docs/business/models.md` — Section: `Gemini Enterprise model list`
  - `https://antigravity.google/docs/sdk/models.md` — Section: `Default models and merge precedence`
  - `https://antigravity.google/terms/` — third-party model logging clause
- **Date accessed:** `2026-12-21`
- **Version requirement:** `gemini-helium` launched `2026-12-18`; `gemini-4-neon` `2026-11-18`; `gemini-4-hydrogen` `2026-11-12`; `gemini-4-carbon` `2026-11-10`.
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Pro trial excludes Neon, Carbon, Orchestrator (unless premium device trial), and Claude 5.5 (non-trial Pro only). Workspace Team base quota excludes Claude 5.5 (requires Workspace PAYG prepaid credits). Hybrid execution note (`business/models.md`): when Claude 5.5 runs as primary model, lightweight first-party Gemini models still run in the background for context management/summaries and consume first-party tokens.
- **Implications for `bifrost`:** Deterministic TOML workflow configs should validate exact model slugs against live `agy models` output at preflight rather than hardcoding static lists. Also note **no `gemini-helium` pricing discrepancy**: Antigravity subscription docs do NOT publish per-token prices for subscription usage; API pricing from `ai.google.dev` applies only to API billing, NOT subscription quota burn rates!
- **Remaining unknowns:** Exact slugs returned by `agy models` on personal AI Pro (paid vs trial) and Ultra accounts (e.g., whether third-party Claude slugs match `claude-sonnet-5-5-<level>` on consumer accounts); context window sizes of Carbon and Hydrogen in Antigravity CLI; whether `gemini-4-helium` is accepted as an alias (never assume so); Anthropic Fable 5/5.1 current availability.

---

### 1.7 Supported Reasoning-Effort Configurations

- **Finding / Capability:**
  - **CLI (`--effort` / `/effort`):** Recognizes five levels: `low`, `medium`, `high`, `xhigh`, `max`. Available subset depends on the selected model:
    - `low`, `medium`, `high`, `xhigh`: Gemini Neon (def `medium`), Gemini Helium (def `high`), Gemini Hydrogen.
    - `low`, `medium`, `high`: Gemini Carbon (def `medium`).
    - `low`, `medium`, `high`, `max`: Claude Sonnet 5.5 & Claude Opus 5.5 (def `medium`).
    - **Orchestrator:** Effort is **not** standalone-adjustable via `--effort` or `/effort` (configured per planner/executor role in `/model` or `settings.json` `orchestrator.{planner,executor}`).
  - **CLI headless note:** `agy -p "/effort"` is read-only (with optional `--output-format json`); `agy -p "/effort low"` fails. Use `--effort <level>` flag for single-run override (does not persist to disk).
  - **ACP (`thought_level` config option):** Documented values: `None`, `Low`, `Medium`, `High`, `Extra`, `Max` (shown when active model offers effort variants).
  - **Python SDK (`GeminiModelOptions`):** `ThinkingLevel` enum supports `MINIMAL` (`"minimal"`), `LOW` (`"low"`), `MEDIUM` (`"medium"`), `HIGH` (`"high"`), `EXTRA_HIGH` (`"xhigh"`). (No numeric `thinking_budget` field is exposed in `GeminiModelOptions` — only `thinking_level`, `service_tier`, and `max_output_tokens`.)
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/commands/effort.md` — all sections
  - `https://antigravity.google/docs/models.md` — Sections: `Select a model`, `Gemini Neon`, `Gemini Helium`
  - `https://antigravity.google/docs/ide/extensions/acp.md` — Section: `Models, thinking level, and modes`
  - `https://antigravity.google/docs/sdk/models.md` — Section: `Thinking levels`
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.2.11+` (`--effort` / `/effort`); SDK `v0.1.24+` (`ThinkingLevel.EXTRA_HIGH` -> `"xhigh"`).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Model availability itself gates effort variants.
- **Implications for `bifrost`:** `bifrost` can map deterministic TOML `effort` config directly to `--effort` (or encoded model slug like `gemini-helium-xhigh`) and ACP `thought_level`, rejecting `Orchestrator` + standalone `effort` at TOML validation time. Do not assume `minimal` is valid in CLI or `max` is valid on Gemini models.
- **Remaining unknowns:** Exact ACP wire string values for `thought_level` (`"xhigh"` vs `"extra"` vs `"Extra"`); default thinking level of `gemini-4-hydrogen` in CLI; exact quota weight differences across effort levels (docs note higher effort consumes more quota/tokens, but no ratios are published).

---

### 1.8 Programmatic System Instructions and Permission Controls

- **Finding / Capability — System Instructions:**
  - **CLI (`agy`):** **No `--system-prompt` or `--append-system-prompt` flag** is documented in `cli-reference.md` or `cli-headless.md`. Supported programmatic mechanisms:
    1. **Custom agent Markdown files (`.agents/agents/<name>.md` or `~/.gemini/config/agents/<name>/agent.md`)** selected via `--agent <name>`, with YAML frontmatter `excludeDefaultComponents: true` to omit default system prompt sections and default tools (otherwise default sections are appended after custom body).
    2. **Hooks (`hooks.json`):** `SessionStart` and `PreInvocation` hooks can emit `{"injectSteps": [{"systemMessage": {"systemMessage": "..."}}]}` (note: injected steps **persist in conversation history**!).
  - **ACP (`agy acp`):** Supports `--agent <name>` at launch and honors `.agents/hooks.json` / `~/.gemini/config/hooks.json`. **`systemPrompt` on `session/new` is NOT documented** (exists only as an ACP RFD).
  - **Python SDK:** Full first-class `system_instructions`: plain `str`, `TemplatedSystemInstructions(identity, sections)`, or full-replacement `CustomSystemInstructions(text, title)` (note: `CustomSystemInstructions` strips all default harness scaffolding, workspace context, and safety protocols).
- **Finding / Capability — Permission Controls & Enforcement Guarantees:**
  - **Unified `action(target)` engine** (`settings.json` `permissions.{allow,ask,deny}`): actions `read_file`, `write_file`, `read_url`, `execute_url`, `command`, `unsandboxed` (business/enterprise only), `mcp`. Strict precedence: **`Deny > Ask > Allow`**. Write implies read; deny read implies deny write.
  - **Shell exact-match fallback:** Dangerous POSIX constructs (`$(...)`, backticks, `<(...)`, `$((...))`, `{a,b}`, env-hijacking vars like `PATH`/`HOME`/`LD_*`/`GIT_SSH_COMMAND`) disable prefix matching and require exact character-for-character match (or `regex:`).
  - **Execution modes:** `default`, `accept-edits`, `auto` (default since `v1.5.7` where sandbox + personal/GCP PAYG account available; **not** available on Workspace/Enterprise), `plan`.
  - **Terminal sandbox (OS-level):** Linux uses **kernel namespaces** (isolates filesystem, hides host PIDs, cuts off network except `read_url` domains); blocks `~/.ssh`, `.env`, `~/.git-credentials`, `~/.config`/`XDG_CONFIG_HOME` by default (`v1.5.26+` / recent changelog). **Silent degradation risk (`v1.4.4+`):** On Linux hosts or containers blocking unprivileged user namespaces, `enableTerminalSandbox` and `--sandbox` **have NO effect**, `proceed-in-sandbox` behaves like `request-review`, and `auto` disables itself!
  - **Headless soft-deny quirk:** In `agy -p`, `Ask` actions that cannot prompt interactively are **soft-denied** — the run continues and **exits `0`** with a notice on `stderr`.
  - **`hooks.json` FAIL-OPEN hazard (CRITICAL):** User and workspace `PreToolUse` hooks **fail open** on execution errors (missing binary, non-zero exit code, timeout, invalid JSON, unrecognized `decision`). Safety gates must exit `0` and emit `{"decision":"deny","reason":"..."}`. (Enterprise admin-required `PreToolUse` hooks remain fail-closed.)
  - **Custom agent bug warning (`subagents.md`):** Unmapped/misspelled tool names in a custom agent's `tools` list may cause the subagent process to **hang**!
  - **CLI permission sync:** `agy acp` honors `settings.json` `permissions` rules (fixed in `v1.5.30`!). `--dangerously-skip-permissions` approves everything except deny? Wait — docs say: `always-proceed` ("`--dangerously-skip-permissions`") runs commands/web/MCP without prompting **unless an ask or deny rule matches** in `settings.json` (while `headless.md` warns it "approves all tool calls, including file writes and command execution" — test deny precedence in S05 before trusting!).
- **Official Source URLs:**
  - `https://antigravity.google/docs/permissions.md` — Sections: `Antigravity CLI`, `CLI fine-grained permissions`, `Execution modes and the terminal sandbox`
  - `https://antigravity.google/docs/sandbox.md` — Sections: `Antigravity CLI`, `If the sandbox isn't available`
  - `https://antigravity.google/docs/hooks.md` — Sections: `Timeouts and failure behavior`, `SessionStart`, `PreToolUse`, `PreInvocation`, `Stop`
  - `https://antigravity.google/docs/subagents.md` — Section: `Custom subagents` (`excludeDefaultComponents`, known issue)
  - `https://antigravity.google/docs/cli/commands/agents.md` — Section: `Custom agent selection and discovery`
  - `https://antigravity.google/docs/cli/headless.md` — Section: `Permissions in headless mode`
  - `https://antigravity.google/docs/sdk/personas.md` — Section: `Choose a system instructions format`
  - `https://antigravity.google/docs/sdk/policies.md` — Section: `Default security posture`
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.4.4+` (sandbox fallback); `v1.5.7+` (`auto` default); `v1.5.30+` (ACP permission rules fix).
- **Evidence level:** `E1`
- **Capability state:** `CONDITIONAL` (system instructions via custom `.md` agent / hooks `DOCUMENTED`, no CLI flag or ACP `systemPrompt`; permissions `DOCUMENTED` with fail-open hook & unavailable-sandbox caveats)
- **Auth / subscription restrictions:** `auto` mode and `unsandboxed` rules differ between personal/GCP PAYG and Workspace/Enterprise.
- **Implications for `bifrost`:** Directly scopes **A06**: arbitrary external system prompts in `agy` require generating/registering custom agent `.md` files (with `excludeDefaultComponents: true` if full replacement is desired, plus explicit `tools`) or `SessionStart` hooks — neither is as clean as a direct `--system-prompt` flag or OpenAI Responses `instructions`. For security isolation on a headless Linux box, `bifrost` must verify unprivileged user namespaces work (otherwise `agy --sandbox` silently does nothing!) and treat user/workspace `hooks.json` as advisory unless wrapped fail-closed.
- **Remaining unknowns:** Whether `excludeDefaultComponents: true` actually strips 100% of Google's built-in system prompt on `mainAgent: true` CLI runs (vs subagents) or leaves hidden safety/tool framing; exact precedence between `--dangerously-skip-permissions` and `permissions.deny` in headless mode; whether `--settings` can inject `permissions.deny` per invocation without disk mutation; whether ACP `session/request_permission` fires in headless `bifrost` control loops cleanly for `Ask` rules.

---

### 1.9 Streaming, Cancellation, and Session Resumption (CLI & ACP)

- **Finding / Capability:**
  - **CLI streaming:** `--output-format stream-json` emits live `init`, `step_update` (`ACTIVE` with `text_delta`, `DONE` with `usage` / `tool_info` / `subagent_info`), and `result` NDJSON events. Persistent multi-turn via `--input-format stream-json`.
  - **CLI cancellation:** Process signal (`SIGINT` produces `INTERRUPTED` status; `CANCELED` status documented). `--print-timeout <duration>` bounds turn duration. **No documented JSON control-cancel event** inside `--input-format stream-json` (`control_request` / `control_response` return `ERROR` and exit `2`). Gracefully ends when `stdin` closes after current turn completes.
  - **CLI session resumption:** `-c`/`--continue` (most recent in workspace), `--conversation <id>` (specific ID from `conversation_id`), `agy conversations list|clean|compact`. Conversations are workspace-scoped SQLite databases (with WAL files).
  - **ACP streaming:** Standard JSON-RPC `session/update` notifications (`agent_message_chunk`, `agent_thought_chunk`, `tool_call`, diffs, `usage_update` context window). Supports **steering** (prompt while turn runs steers active turn).
  - **ACP cancellation:** Spec defines `session/cancel` (cancels active prompt turn; pending permission requests answered with `cancelled`; returns `stopReason: "cancelled"`) and `$/cancel_request` (optional, error `-32800`). `agy acp` docs state: *"Cancelling a turn ends open tool calls and abandons pending permission requests."*
  - **ACP resumption:** `session/load`, `session/resume` (no replay), `session/list`, `session/fork` (`v1.5.23+`), `session/close`. Only CLI-saved (+ legacy ACP) conversations are accessible; App/IDE conversations return `-32002`.
  - **Python SDK:** `ChatResponse` lazy buffered async iterators (`text`, `thoughts`, `tool_calls`, `chunks`), `await response.cancel()` -> `AntigravityCancelledError` (session stays usable for subsequent turns!), `save_dir` + `conversation_id` (`≥32` chars, `^[a-zA-Z0-9-]+$`) + `SessionContinuationMode` (`RESUME`, `CREATE_OR_RESUME`, `CREATE_ONLY`).
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/headless.md` — Sections: `Streaming JSON`, `Continue a conversation`, `Stream prompts from stdin`, `Unsupported messages`, `Handle exit codes and errors`
  - `https://antigravity.google/docs/cli/conversations.md` — all sections
  - `https://antigravity.google/docs/ide/extensions/acp.md` — Sections: `Work with the agent`, `Sessions`
  - `https://agentclientprotocol.com/protocol/v1/cancellation.md` — all sections
  - `https://antigravity.google/docs/sdk/streaming.md` — Sections: `Consume ChatResponse streams`, `Cancel in-flight turns`
  - `https://antigravity.google/docs/sdk/sessions.md` — Sections: `Persist and resume sessions`, `Control reconnection with SessionContinuationMode`
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.23+` (`session/fork`, `-32002` error fix); `v1.5.28+` (`messageId` per-turn fork in ACP).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Same as CLI/ACP/SDK above.
- **Implications for `bifrost`:** If `bifrost` needs **in-process mid-turn cancellation without killing the subprocess**, **ACP (`session/cancel`)** is strictly superior to `agy --input-format stream-json` (which lacks a documented cancel message on `stdin` and requires `SIGINT`/process kill). For simple stateless or one-turn-per-step workflow nodes, `agy -p --output-format stream-json` is simpler and cleaner.
- **Remaining unknowns:** Exact `agy acp` latency and orphan-subprocess cleanup on `session/cancel`; whether `agy --input-format stream-json` recovers cleanly after `SIGINT` or exits the process; exact SQLite disk location of CLI conversations when attempting multi-account isolation (`A04`/`A07`).

---

### 1.10 Google Antigravity SDK Authentication

- **Finding / Capability:** The official Python SDK (`google-antigravity`, Python 3.10+, ships a compiled `localharness` binary inside platform PyPI wheels) supports **exactly four** authentication paths:
  1. **Gemini Developer API (`GeminiAPIEndpoint`):** `GEMINI_API_KEY` env var or `LocalAgentConfig(api_key=...)` (optional `GOOGLE_GEMINI_BASE_URL`).
  2. **Gemini Enterprise Express Mode (`VertexEndpoint`):** `LocalAgentConfig(vertex=True, api_key=...)` (does **not** read `VERTEX_API_KEY` automatically; mutually exclusive with `project`/`location` unless custom `base_url` is set).
  3. **Gemini Enterprise Standard Mode (`VertexEndpoint` + ADC):** `LocalAgentConfig(vertex=True, project=..., location=...)` or `GOOGLE_GENAI_USE_VERTEXAI=True` / `GOOGLE_GENAI_USE_ENTERPRISE=True` + `GOOGLE_CLOUD_PROJECT` + `GOOGLE_CLOUD_LOCATION` + `gcloud auth application-default login` / attached service account.
  4. **Local / Offline Models:** `LiteRTAgentConfig` (`.litertlm` checkpoints, e.g., Gemma 4) or `LocalOpenAIAgentConfig` (Ollama, LM Studio, vLLM).
  - **No consumer Google AI Pro / Ultra OAuth subscription login** exists in the Python SDK!
  - **Budget controls (API/local SDK only):** `BudgetConfig` enforces `max_model_calls`, `max_tool_calls`, `max_input_tokens` (net uncached), `max_output_tokens` (candidates + thoughts), `max_total_tokens` across `LIFETIME` or `FORWARD_LOOKING` scope, returning `StopReason.MAX_*_EXCEEDED` or `StopReason.QUOTA_EXHAUSTED`.
- **Official Source URLs:**
  - `https://antigravity.google/docs/sdk/authentication.md` — all sections
  - `https://antigravity.google/docs/sdk/sessions.md` — Section: `Enforce execution budgets and handle stop reasons`
  - `https://antigravity.google/docs/sdk/observability.md` — Section: `Token usage tracking`
  - `https://antigravity.google/docs/sdk/models.md` — Sections: `Default models and merge precedence`, `Gemini model options`
- **Date accessed:** `2026-12-21`
- **Version requirement:** SDK `v0.1.24` (`2026-11-16`); Python 3.10+.
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED` (API/ADC/local); `UNSUPPORTED` (consumer Google AI Pro/Ultra subscription OAuth)
- **Auth / subscription restrictions:** Cannot consume Google AI Pro/Ultra Antigravity baseline quotas directly via the SDK. Requires API billing (or local hardware).
- **Implications for `bifrost`:** The Python SDK is **NOT** a subscription-first integration path for `bifrost`, AND adds a Python runtime + compiled `localharness` wheel footprint that conflicts with the minimal Rust headless-laptop target. Only relevant if `bifrost` later adds an optional PAYG/API/local-model backend — in which case native Rust HTTP to Gemini/Vertex API is even leaner.
- **Remaining unknowns:** Whether Google plans to add consumer OAuth sign-in to `google-antigravity` in a future SDK release; exact RAM/disk footprint of the bundled `localharness` binary on Linux.

---

### 1.11 Direct Gemini API vs Subscription-Backed Agent Execution

- **Finding / Capability:** **Google AI Pro does NOT grant raw subscription-backed Gemini API access.** The four billing/quota pools are **completely separate**:
  1. **Consumer Antigravity subscription quota** (Google AI Pro / Ultra baseline 5h + weekly limits): usable **only** inside unmodified Antigravity surfaces (`App`, `CLI`, `IDE`, `IDE extensions`, `agy acp`, `agy -p`). **Cannot** be called directly via raw HTTP / Gemini Developer API.
  2. **Monthly promotional Google Cloud credits (Google Developer Program):** Paid **AI Pro** includes **`$10/month`**; **AI Ultra 5x** includes **`$40/month`**; **AI Ultra 20x** includes **`$100/month`**. Each grant lasts 12 months, applies to a **separate** paid Gemini API key via a **Prepay Cloud Billing account** (requires initial Prepay deposit, usually ≥`$5`; promotional credits **pause** if Prepay paid balance hits `$0`!). Primary subscriber `@gmail.com` only; family members, AI Plus, and Workspace accounts are **ineligible**.
  3. **Google One AI credits (consumer overage credits):** Separate consumer system usable as overages in Gemini Apps, Google Flow, and Antigravity (except Japan). Official AI Studio docs explicitly state: *"They do not work in AI Studio and do not overlap with Google Cloud credits."*
  4. **Google AI Ultra 30-day third-party coding agent pilot (through `2027-01-09`):** Personal **Google AI Ultra** (individual or paying family plan manager — **NOT Pro**, NOT Plus, NOT shared family members, NOT Workspace) gets an added monthly allowance shared across **7 officially listed apps only**: `Amp`, `fx` (Vercel), `Hermes Agent`, `omp`, `OpenClaw`, `OpenCode`, `Pi`. This pilot has **zero impact** on Antigravity / AI Studio / Gemini App quotas. Docs warn: *"Using your subscription in unlisted apps, unofficial plugins, or proxies may result in permanent loss of access to this feature."* (Note: Docs explicitly state T3 Code does **not** use this pilot — it runs `agy acp`.)
- **Official Source URLs:**
  - `https://aistudio.google.com/docs/google-ai-plans` — Sections: `Plan benefits`, `Claim monthly API credits in AI Studio`, `Limitations`
  - `https://aistudio.google.com/docs/google-ai-plan-in-other-apps` — Sections: `Eligible coding agents`, `Eligible plans`, `Does third-party usage count against my Gemini app, Google AI Studio, or Google Antigravity limits?`
  - `https://antigravity.google/docs/gemini-api.md` — Sections: `Option 1: Connect a Google Cloud project`, `Option 2: Create and use an API key`
  - `https://support.google.com/googleone/answer/16287445` — Sections: `Manage your AI credits with Google One`, `Availability`
  - `https://antigravity.google/docs/plans.md` — Sections: `Overages`, `Bring your own Gemini API key`
- **Date accessed:** `2026-12-21`
- **Version requirement:** Pilot expires `2027-01-09` (subject to change).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED` (separation confirmed); `UNSUPPORTED` (raw Gemini API using AI Pro subscription quota); `RESTRICTED` (Ultra pilot limited to 7 listed apps)
- **Auth / subscription restrictions:** Personal `@gmail.com` only for AI Pro/Ultra credits and pilot. Workspace / Business / Education excluded. AI Studio Prepay deposit required to claim monthly Developer Program credits.
- **Implications for `bifrost`:** Do **NOT** design `bifrost` assuming Google AI Pro gives a free Bearer token for `generativelanguage.googleapis.com`. For **subscription-first** execution on AI Pro/Ultra, `bifrost` **must** run unmodified `agy` (`agy -p` or `agy acp`). If the user wants optional direct Gemini API execution via Rust HTTP, that must use an explicit, user-authorized `GEMINI_API_KEY` (which can optionally spend claimed `$10/$40/$100` monthly Cloud credits — separate billing ledger, never silent fallback!).
- **Remaining unknowns:** Whether Google will extend or open the Ultra third-party coding agent pilot beyond `2027-01-09` or include additional open-source harnesses; exact monthly quota size of the Ultra pilot.

---

### 1.12 Official Machine-Readable Quota Discovery

- **Finding / Capability:** Two officially documented machine-readable surfaces expose account quota on Antigravity CLI (when authenticated with a Google account, NOT a Gemini API key):
  1. **`agy usage --json` / `agy usage --output-format {text,json,stream-json}`** (`v1.5.22+`), equivalent to `agy -p "/usage"`.
  2. **Custom `statusLine` command JSON payload** (piped to `stdin` of a configured shell command on state changes, max once per `300ms`, `5s` timeout, disabled after 30 consecutive failures). Contains a top-level `quota` object.
  - **Built-in TUI indicators (`v1.5.28+`):** `usageIndicators: ["context", "quota", "reset"]` (not machine-readable stdout, TUI display only).
  - **Not available with API keys:** Official `usage.md` explicitly states: *"The `agy usage` command isn’t available when you sign in with a Gemini API key. Check your key’s usage in Google AI Studio instead."*
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/commands/usage.md` — Section: `Checking usage from your shell`
  - `https://antigravity.google/docs/cli/statusline.md` — Sections: `Available JSON fields`, `JSON payload example`
  - `https://antigravity.google/docs/cli/reference.md` — Section: `Command-line subcommands` (`agy usage`)
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.22+` (`agy usage`); `v1.5.28+` (`usageIndicators`).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED` (commands exist); `UNVERIFIED` (exact standalone `agy usage --json` schema — see 1.13)
- **Auth / subscription restrictions:** Unavailable under `modelProvider: "gemini"` (`GEMINI_API_KEY`). Informational-only (no metered buckets) on Workspace shared-pool plans (fixed in `v1.5.30` so text output isn't empty).
- **Implications for `bifrost`:** `bifrost` has an **officially sanctioned** CLI polling mechanism (`agy usage --json`) for admission-time quota checks without starting a model turn! However, `bifrost` must handle absent `remaining_fraction`/`remaining_amount`, missing `reset_time`, informational-only groups (Workspace), and API-key mode as **"quota unknown"** (fail-safe blocking for Scenario E).
- **Remaining unknowns:** Rate limits / backend caching / staleness window of `agy usage --json` (whether repeated calls trigger live backend fetch or read a cached snapshot, and whether polling aggressively causes throttling).

---

### 1.13 `agy usage --json` — Exact Schema, Fields, and Version Requirements

- **Finding / Capability:**
  - **Version requirement:** Antigravity CLI **`v1.5.22`+** (released `2026-12-02`).
  - **Critical fixes in subsequent releases (`changelog.md`):**
    - `v1.5.27`: fixed crashes when a quota bucket has no reset timestamp or no account client is configured.
    - `v1.5.28`: fixed `agy usage`, `-p "/usage"`, and `statusLine` JSON payloads falsely reporting `remaining_amount: 0` when a bucket's remaining count is missing — **JSON output now omits `remaining_amount` and `remaining_fraction` when absent** (text prints `"quota info unavailable"`).
    - `v1.5.30`: fixed empty text output when quota summary contains only informational groups without metered buckets (e.g., shared-pool Workspace plans).
  - **Exact documented schema status:** The official `usage.md` page **does NOT publish** the full JSON schema or a verbatim sample JSON payload for `agy usage --json`! No `usage` JSON schema appears in `https://antigravity.google/.well-known/api-catalog`.
  - **Verified related `statusLine` `quota` object schema (`cli-statusline.md`, verbatim):**
    ```json
    "quota": {
      "gemini-weekly": {
        "remaining_fraction": 0.9378,
        "reset_time": "2026-07-06T07:50:32Z",
        "reset_in_seconds": 560580
      }
    }
    ```
    Documented field descriptions in `cli-statusline.md` for each bucket entry: `remaining_fraction` **or** `remaining_amount`, `reset_time`, `reset_in_seconds`, and optional `disabled`.
  - **Important honesty warning:** Do **not** assume `agy usage --json` wraps that exact `quota` object without capturing live output in Spike **S07**. For instance, `agy -p "/usage"` uses the headless JSON envelope (`conversation_id`, `status`, `response`, ...), and `usage.md` says `agy usage --json` *"produces the same output as `agy -p "/usage"`"* — so the top-level envelope shape of `agy usage --json` is **UNVERIFIED** from docs alone!
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/commands/usage.md` — Section: `Checking usage from your shell`
  - `https://antigravity.google/docs/cli/statusline.md` — Sections: `Available JSON fields`, `JSON payload example`
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.5.22`, `v1.5.27`, `v1.5.28`, `v1.5.30`
  - `https://antigravity.google/.well-known/api-catalog` — checked; contains docs/releases/i18n JSON schemas only (no usage schema)
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.22+` (minimum `v1.5.30+` recommended for accurate null-omission and Workspace handling).
- **Evidence level:** `E1` (for existence, flags, version, changelog fixes, and `statusLine` `quota` schema); `E0` (for standalone `agy usage --json` top-level envelope & exact bucket ID list)
- **Capability state:** `CONDITIONAL` / `UNVERIFIED` (exact schema requires live capture in S07)
- **Auth / subscription restrictions:** Google account sign-in only (not `GEMINI_API_KEY`).
- **Implications for `bifrost`:** Directly scopes **A11** (must **not** be marked `Confirmed` until S07 captures live redacted JSON output!). Parser design must be **strictly defensive**: treat absent `remaining_fraction`/`remaining_amount` as `Unknown` (never coerce to `0` or `1`!), tolerate informational-only groups with no metered buckets, and handle missing `reset_time`.
- **Remaining unknowns:** Exact top-level JSON structure of `agy usage --json` and `agy usage --output-format stream-json`; exact bucket key strings for 5-hour vs weekly vs Claude/GPT vs AI credits; whether `disabled` boolean or plan tier appears; whether quota fields represent account-wide snapshots shared with Desktop App/IDE.

---

### 1.14 ACP Quota and Usage Reporting

- **Finding / Capability:**
  - **What `agy acp` documents / implements:** Context-window token usage updates via `usage_update` notifications (`used` tokens and model context window `size`, added in CLI `v1.5.8`, `2026-11-13`) and per-turn token breakdowns in IDE extensions (`1.5.0`, `2026-11-10`). Note: `usage_update` measures **context window occupancy**, **NOT** subscription account quota!
  - **What ACP RFDs propose (NOT documented in `agy acp`):**
    - `https://agentclientprotocol.com/rfds/quotas-and-limits.md` proposes connection-scoped `quota/status`, `quota/status_update`, and structured `Quota exceeded` errors (`pools[]` with `meters[]`: `usedPercent`, `used`, `limit`, `remaining`, `unit`, `window`, `resetsAt`, `status`). Notably, the RFD's own "What agents know today" table does **not** list Antigravity (only Claude Code, Codex, Gemini CLI, etc., noting Gemini CLI sends *nothing* over ACP today!).
    - `https://agentclientprotocol.com/rfds/token-usage.md` (Draft) proposes `token_usage` per model call and `cumulativeUsage` on `usage_update`.
- **Official Source URLs:**
  - `https://antigravity.google/docs/ide/extensions/acp.md` — full page (zero mention of quota reporting/refresh methods)
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.5.8` (`usage_update` context window)
  - `https://agentclientprotocol.com/rfds/quotas-and-limits.md` — full RFD (`Status quo`, `What we propose to do about it`)
  - `https://agentclientprotocol.com/rfds/session-usage.md` — `usage_update` (`used`, `size`)
  - `https://agentclientprotocol.com/rfds/token-usage.md` — Draft status
- **Date accessed:** `2026-12-21`
- **Version requirement:** `agy acp` `v1.5.8+` for context-window `usage_update`.
- **Evidence level:** `E1`
- **Capability state:** `UNSUPPORTED` (account quota refresh over ACP is not documented in `agy acp`); `DOCUMENTED` (context-window `usage_update` only)
- **Auth / subscription restrictions:** N/A
- **Implications for `bifrost`:** **Never confuse ACP `usage_update` (`used`/`size`) with subscription quota!** (The ACP RFD explicitly warns adapters have broken UX by conflating token counts with quota.) To monitor Antigravity subscription quota while running `agy acp`, `bifrost` must poll `agy usage --json` out-of-band (or observe `statusLine` if applicable) and handle terminal quota errors on `session/prompt`.
- **Remaining unknowns:** Whether `agy acp` `v1.5.30` exposes any undocumented vendor `_meta` quota fields in `session/update` or `session/prompt` error responses (check during S05/S07 — do not rely on undocumented fields for V1).

---

### 1.15 Shared Model-Group Allowances

- **Finding / Capability:** Antigravity explicitly groups multiple models into **shared metering buckets**, refuting any assumption that each model has an independent quota (**A12**):
  - `usage.md`: *"Your remaining quota for each model group, such as **Gemini models (Gemini Flash and Gemini Pro)** and **Claude and GPT models**. The models in a group share a weekly limit and a five-hour limit."*
  - `models.md` & `plans.md`: *"Access to frontier Gemini models—including **Gemini Neon, Gemini Carbon, Gemini Helium, and Gemini Hydrogen**—within your **shared Gemini quota**, plus paid-tier third-party models."*
  - `statusline.md` JSON example shows a single bucket ID `"gemini-weekly"`.
  - **Hybrid execution (`business/models.md`):** Selecting Claude Opus/Sonnet 5.5 still runs lightweight first-party Gemini models in the background for context management/summaries, consuming first-party tokens.
  - **Non-linearity warning (`plans.md`):** *"Under the hood, the rate limits correlate with the amount of work done by the agent, which can differ from prompt to prompt."* Therefore **token counts do NOT map linearly to subscription bucket percentages**!
- **Official Source URLs:**
  - `https://antigravity.google/docs/cli/commands/usage.md` — Section: `Interactive panel features`
  - `https://antigravity.google/docs/models.md` — Section: `Reasoning model`
  - `https://antigravity.google/docs/plans.md` — Section: `Baseline quota`
  - `https://antigravity.google/docs/cli/statusline.md` — Section: `JSON payload example`
  - `https://antigravity.google/docs/business/models.md` — Section: `Architectural transparency: Hybrid execution`
- **Date accessed:** `2026-12-21`
- **Version requirement:** N/A
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Model-group composition may differ across Free, Pro, Ultra, Workspace Team, and Enterprise (Workspace Team shares per-user baseline quota across Gemini for business products AND Antigravity, with no consumer 5h/weekly resets).
- **Implications for `bifrost`:** **A12 is effectively REFUTED by primary docs (`E1`)** — `bifrost`'s quota ledger **must** model many-to-one `model -> bucket_id` mappings (e.g., Helium + Hydrogen + Carbon + Neon draining the shared Gemini bucket), never per-model independent counters! A background Helium swarm **can** exhaust the shared Gemini quota needed by a Carbon/Neon step.
- **Remaining unknowns:** Exact weighting ratios between Helium, Hydrogen, Carbon, and Neon inside the shared Gemini bucket (not published); whether Claude 5.5 Opus and Sonnet share one bucket or have separate buckets on consumer Pro/Ultra; whether Antigravity CLI/App/IDE share the exact same account bucket (strongly implied by unified account auth & shared plan, confirm in S07); whether GPT models are still present on consumer accounts.

---

### 1.16 Five-Hour and Weekly Limits

- **Finding / Capability:**
  - **Personal Free & Google AI Plus:** **Weekly** quota limit and weekly refresh only (no 5-hour rolling window).
  - **Personal Paid Google AI Pro & Google AI Ultra:** **Rolling 5-hour** quota limit *plus* a cumulative **weekly** limit (*"refreshed every five hours until the weekly limit is reached"*). Both apply to each model group (`usage.md`).
  - **Google Workspace Team plans (Standard / Premium) & Workspace PAYG:** Consumer 5-hour and weekly reset windows **do NOT apply** (informational quota / prepaid credits summaries instead).
  - **Error handling (`changelog.md`, CLI `v1.5.25`):** Rolling 5-hour usage limit errors are explicitly distinguished from transient errors so CLI stops retrying them and reports `"5-hour usage limit reached"`.
  - **UI formatting (`changelog.md`):** Reset countdowns ≥24h format as days/hours/minutes (`in 3d 3h 59m`); `statusLine` provides machine-readable ISO-8601 `reset_time` (UTC `Z`) and `reset_in_seconds`.
- **Official Source URLs:**
  - `https://antigravity.google/docs/plans.md` — Section: `Baseline quota`
  - `https://antigravity.google/docs/cli/commands/usage.md` — Section: `Interactive panel features`
  - `https://antigravity.google/docs/cli/statusline.md` — Section: `JSON payload example`
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.5.25` (5-hour error), `v1.5.17`/`v1.5.18` (countdown format)
  - Local reference: `/Users/hrushi.2501/.gemini/antigravity-cli/builtin/skills/antigravity_guide/references/plans-and-billing.md` — Section: `Shared Quota & No Consumer 5h/Weekly Resets`
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.25+` (non-retryable 5-hour limit error classification).
- **Evidence level:** `E1` (for `antigravity.google` docs; note Workspace no-5h/weekly rule corroborated by builtin `antigravity-guide` reference + `changelog.md` `v1.5.30` informational-groups fix)
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** Personal plans only (5h + weekly on Pro/Ultra; weekly only on Free/Plus).
- **Implications for `bifrost`:** Quota data model must store **multiple concurrent limit windows per model group** (e.g., `(bucket_group, window=5h)` AND `(bucket_group, window=weekly)`). Effective remaining availability is the **minimum/most-restrictive** applicable window; pausing on limit hit (Scenario F) must pick the relevant `resets_at` (5h reset if weekly still has room, weekly reset if weekly is exhausted).
- **Remaining unknowns:** Exact reset anchor behavior (rolling per first-request vs fixed clock window); exact behavior when 5-hour quota is at 0% while weekly is >0% (wait time reported in `agy usage --json`); exact error envelope/text emitted by `agy -p --output-format json` when 5h vs weekly limit is hit.

---

### 1.17 AI Credit Consumption and Disabling Paid Overages

- **Finding / Capability:**
  - **Personal consumer plans (Paid AI Pro / Ultra):** Purchased/promotional Google One AI credits are **overage-only** (*"always uses your model quota first, and switches back to it once it refreshes"*, billed at standard Gemini Enterprise consumption pricing).
  - **Default behavior (CLI):** `useG1Credits` in `~/.gemini/antigravity-cli/settings.json` defaults to **`false`** (`cli-reference.md`, `settings.md`). When `false`, Antigravity **does NOT consume AI credits** and halts until baseline quota refreshes.
  - **App toggle:** **Enable AI credit overages** under **Settings > Models** (not synced? — unknown if App toggle shares state with CLI `useG1Credits`).
  - **Separate paid surfaces NOT governed by `useG1Credits`:**
    - **Workspace Team / PAYG prepaid credits:** Controlled by org admin in Gemini Admin Console (`gemini.admin.google.com`), **not** `useG1Credits`.
    - **GCP Project PAYG (`aiplatform.googleapis.com`):** Pure per-token Cloud Billing from token 1 — no baseline quota.
    - **Personal BYOK (`GEMINI_API_KEY`):** Always takes precedence over plan quota in App (`v2.38.0+`) and CLI (`modelProvider: "gemini"`), with **no fallback** to subscription quota.
  - **Regional note:** Consumer Google One AI credits are unsupported in Japan (`support.google.com/googleone/answer/16287445`).
- **Official Source URLs:**
  - `https://antigravity.google/docs/plans.md` — Section: `Overages`
  - `https://antigravity.google/docs/cli/reference.md` — `useG1Credits` default `false`
  - `https://antigravity.google/docs/settings.md` — Section: `AI credits and feedback`
  - `https://antigravity.google/docs/cli/credits.md` — Sections: `Quota tracking`, `Settings configuration`
  - `https://antigravity.google/docs/models.md` — Section: `What uses your API key vs. your Antigravity plan`
  - `https://antigravity.google/docs/workspace.md` — Section: `Set up pay-as-you-go`
  - `https://support.google.com/googleone/answer/16287445` — Section: `Availability`
- **Date accessed:** `2026-12-21`
- **Version requirement:** App `v2.38.0+` for BYOK precedence.
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** `useG1Credits` is for personal Google Accounts only (hidden/unavailable on business accounts).
- **Implications for `bifrost`:** For personal accounts, `bifrost` can enforce Scenario D strongly at launch by: (1) passing `--settings '{"useG1Credits":false}'` (or verifying `settings.json` has `"useG1Credits": false`), (2) explicitly refusing/stripping `GEMINI_API_KEY` & unsetting `AGY_ADC_AUTH` & verifying `modelProvider != "gemini"` unless the user explicitly authorized API billing. **Never** assume `useG1Credits: false` blocks overages on Workspace or GCP accounts!
- **Remaining unknowns:** Whether `agy -p --settings '{"useG1Credits":false}'` reliably overrides `"useG1Credits": true` persisted in `~/.gemini/antigravity-cli/settings.json`; whether an account with **zero** AI credit balance vs positive balance behaves differently; whether App and CLI sync the AI credit overage setting remotely or store it independently; exact billing consumption rate of AI credits per model/task.

---

### 1.18 Multiple-Account Authentication and Credential Isolation

- **Finding / Capability:**
  - **No officially documented profile switcher or config-dir env var:** Inspecting `install.md`, `cli-reference.md`, `settings.md`, `cli-troubleshooting.md`, and `changelog.md` shows **no** documented `AGY_CONFIG_DIR`, `AGY_HOME`, `--profile`, or multi-account env var! (The complete list of `AGY_*` env vars referenced in `changelog.md` is: `AGY_ADC_AUTH`, `AGY_ALLOWED_DOMAINS`, `AGY_CLI_AUTO_COMPACT_OVERRIDE`, `AGY_CLI_CMD_OUTPUT_PERCENTAGE`, `AGY_CLI_DISABLE_ESCAPE_SEQUENCE_OPTIMIZATIONS`, `AGY_CLI_DISABLE_LATEX`, `AGY_CLI_GRAPHICS`, `AGY_CLI_HIDE_ACCOUNT_INFO`, `AGY_CLI_HIDE_LOGO`, `AGY_CLI_MAC_OPTION_AS_ALT`, `AGY_CLI_OSC7501`, `AGY_CLI_OSC7501_MESSAGES`, `AGY_CLI_OSC94`, `AGY_ERROR`, `AGY_LLM_GATEWAY_*`.)
  - **Global single-account design:** `install.md` explicitly describes a *unified authentication layer* per local OS user environment; `cli-troubleshooting.md` confirms OS keyring stores one credential item per OS user login.
  - **Machine-scoped BYOK:** `models.md` explicitly states BYOK API key is *"stored per OS user login rather than per Google Account"*.
  - **Community/secondary hypothesis (`E0` — NOT officially documented!):** Unofficial search results mention `AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1` and `SSH_CONNECTION` spoofing, **neither of which appears in official `antigravity.google` docs or `changelog.md`**. Do **not** rely on undocumented internal flags!
  - **Viable OS-level isolation hypothesis (`E0`, to test in S06):** Running separate OS users (`uid` per account), or testing whether isolated `HOME` + `XDG_CONFIG_HOME` + disabled D-Bus isolates file-backed OAuth tokens, `settings.json`, and SQLite conversation dirs concurrently without collisions (note `changelog.md` `v1.5.27` fixed concurrent non-atomic writes to file-backed OAuth tokens *within* one storage path, and `v1.5.28` fixed quota refresh leakage across account switches).
  - **Policy caveat:** Antigravity ToS prohibits *"sharing, pooling, or reselling individual entitlements across **multiple users**"* (`terms.html`). Single-user multi-account vs pooling must be carefully verified against ToS intent — owning multiple personal accounts or separating personal + work accounts for one user is distinct from multi-user pooling, **but** no official doc explicitly blesses concurrent multi-account rotation.
- **Official Source URLs:**
  - `https://antigravity.google/docs/install.md` — Section: `Authenticate` (unified local layer)
  - `https://antigravity.google/docs/cli/reference.md` — Section: `Environment variables` (only `AGY_CLI_GRAPHICS`, `AGY_CLI_OSC94`)
  - `https://antigravity.google/docs/cli/troubleshooting.md` — Section: `Authorize keyring permissions`
  - `https://antigravity.google/docs/models.md` — Section: `Limitations` (`Machine-scoped storage`)
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.1.3`, `v1.5.27`, `v1.5.28` (and full `AGY_*` env scan)
  - `https://antigravity.google/terms/` — abuse clause `(c)`
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.5.27+` (atomic file-backed token writes), `v1.5.28+` (account switch quota isolation).
- **Evidence level:** `E1` (absence of documented multi-account flags/env vars; unified single-credential design); `E0` (OS-user / `HOME` isolation workarounds)
- **Capability state:** `UNSUPPORTED` (native multi-account CLI switching); `INCONCLUSIVE` (OS-level / `HOME`-isolated concurrent execution — requires Spike S06)
- **Auth / subscription restrictions:** One credential per OS keyring / default user login.
- **Implications for `bifrost`:** **A04** (*multiple Google accounts run concurrently with isolated credentials*) is **NOT natively supported** by `agy`! `bifrost` must either (a) test `HOME`+`XDG_CONFIG_HOME`+no-D-Bus isolation in S06 (accepting fragility if `agy` hardcodes paths or touches keyring), (b) run per-account OS users/containers on Linux (cleanest hard boundary for **Scenario I**!), or (c) fall back to single active Google subscription account + API-key secondary accounts in V1.
- **Remaining unknowns:** Exact filesystem path where `agy` writes fallback OAuth tokens on Linux without D-Bus; whether `agy` honors `HOME` and `XDG_CONFIG_HOME` for **all** state (`~/.gemini/antigravity-cli/`, `~/.gemini/config/`, token file, updater locks); whether `dbus-run-session` per account or Linux user separation prevents cross-process token clobbering; ToS stance on a single human using two separately paid personal subscriptions concurrently via separate OS users.

---

### 1.19 Headless Linux and SSH Authentication Flows

- **Finding / Capability:**
  - **Consumer / Workspace OAuth over SSH / headless Linux:**
    - `agy login --no-browser` prints an authorization URL to copy into a local browser, then prompts to paste back the alphanumeric authorization code (`install.md`, CLI `v1.5.28+`).
    - Running `agy` over SSH auto-detects the remote SSH environment and triggers the same manual URL-and-code loop.
    - `agy acp --login` provides interactive SSH code-paste login for personal Google Accounts (`ide-acp.md`).
    - ACP `terminal-login` auth method supports SSH clients advertising `clientCapabilities.auth.terminal`.
  - **Linux headless keyring behavior:** CLI `v1.1.3+` automatically bypasses the OS keyring when **no D-Bus session bus is present** (headless hosts/containers) and skips it for 1 hour after a timeout (`changelog.md`). Alternatively, `cli-troubleshooting.md` mentions `export $(dbus-launch)` if using GNOME Keyring/KWallet.
  - **Enterprise / GCP headless auth:** `gcloud auth application-default login --project <ID>` + `export AGY_ADC_AUTH=true`.
  - **API-key headless/CI auth:** `settings.json` `{"modelProvider": "gemini"}` + `export GEMINI_API_KEY="..."`.
  - **Headless Linux sandbox caveat:** Linux terminal sandbox requires **kernel namespaces (unprivileged user namespaces)**. On hardened Linux kernels or containers where these are disabled, `--sandbox` and `auto` mode silently turn off (`v1.4.4+`).
  - **Auto-updater lock hazard:** Set `AGY_CLI_DISABLE_AUTO_UPDATE=true` on headless servers to prevent background self-updater races/locks (`~/.gemini/antigravity-cli/updater/update.lock`).
  - **Check auth health:** `agy login --status` exits `0` (signed in) or `1` (not signed in).
- **Official Source URLs:**
  - `https://antigravity.google/docs/install.md` — Sections: `Signing in and checking status from the shell`, `Remote SSH OAuth flow`, `Using a Gemini API key`, `Application Default Credentials (ADC)`
  - `https://antigravity.google/docs/cli/acp.md` — Section: `Quick start` (`--login`)
  - `https://antigravity.google/docs/ide/extensions/acp.md` — Sections: `Authentication`, `Flags`, `Troubleshooting`
  - `https://antigravity.google/docs/cli/troubleshooting.md` — Sections: `Authorize keyring permissions`, `Resolve self-updater locks and failures`
  - `https://antigravity.google/docs/sandbox.md` — Section: `If the sandbox isn't available`
  - `https://antigravity.google/docs/changelog.md` — CLI `v1.1.3` (D-Bus bypass)
- **Date accessed:** `2026-12-21`
- **Version requirement:** CLI `v1.1.3+` (no-D-Bus keyring bypass); `v1.4.4+` (sandbox fallback); `v1.5.28+` (`agy login --no-browser` / `--status`).
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Auth / subscription restrictions:** `agy acp --login` is documented for personal Google Accounts only (Workspace/Enterprise over headless Linux can use `agy login --no-browser`? — verify in S06!).
- **Implications for `bifrost`:** Directly informs **A07** (headless Linux secret storage). Because `agy` itself bypasses D-Bus and stores tokens in a fallback file on headless Linux, `bifrost` does **not** need a desktop keyring daemon — **but** must audit the plaintext vs encrypted security posture of `agy`'s fallback token file (permissions, parent dir perms, encrypted disk/LUKS recommendation) and set `AGY_CLI_DISABLE_AUTO_UPDATE=true` in managed runs.
- **Remaining unknowns:** Exact path, permissions (`0600`?), and plaintext vs encrypted format of the Linux file-backed OAuth token; whether `agy login --no-browser` supports Workspace/Enterprise SSO/WIF; whether `refresh_token` expires or revokes on idle headless laptops; exact unprivileged user namespace configuration required on target Linux laptop (Debian/Ubuntu/AppArmor `kernel.apparmor_restrict_unprivileged_userns`).

---

### 1.20 Native Rust HTTP Client vs External Agent Runtime (`agy` CLI / ACP / SDK)

| Capability | Native Rust HTTP (`reqwest`, etc.) | `agy` CLI (`-p` / `stream-json`) | `agy acp` (stdio JSON-RPC) | Antigravity Python SDK |
|---|---|---|---|---|
| **Consumer AI Pro / Ultra Subscription** | **PROHIBITED** (ToS violation) | **PERMITTED** | **PERMITTED** | **UNSUPPORTED** (no OAuth) |
| **Workspace / Team / Enterprise Subscription** | **PROHIBITED** (ToS violation) | **PERMITTED** | **PERMITTED** | ADC/Vertex only (no seat quota) |
| **Personal `GEMINI_API_KEY` (incl. claimed $10/$40/$100 Cloud credits)** | **PERMITTED** (Gemini API) | **PERMITTED** (`modelProvider: "gemini"`) | **PERMITTED** (`gemini-api-key`) | **PERMITTED** |
| **GCP Vertex AI (`aiplatform.googleapis.com`, ADC / Express)** | **PERMITTED** | **PERMITTED** (`AGY_ADC_AUTH`) | **PERMITTED** (`agent-platform`) | **PERMITTED** |
| **Model Discovery** | Gemini API `/models` (API billing only) | `agy models` (text output) | `session/new` `configOptions` | Static / Vertex config |
| **Account Quota Discovery** | **NONE** (no consumer API) | `agy usage --json` (`v1.5.22+`) | **NONE** (context-window only) | **NONE** (local `BudgetConfig` only) |
| **Mid-Turn Cancellation** | Drop HTTP stream | `SIGINT` / kill (no stdin cancel cmd) | **`session/cancel`** (clean RPC) | `response.cancel()` |
| **Arbitrary System Instructions** | Full (`system_instruction`) | Custom `.md` agent / `hooks.json` | Custom `.md` agent / `hooks.json` (no ACP `systemPrompt` yet) | Full (`CustomSystemInstructions`) |
| **Minimal Headless Linux Footprint** | **Best** (zero subprocesses) | Good (`GOMAXPROCS=4` cap, 1 binary) | Moderate (`--process-per-session` spawns workers) | Poor (Python 3.10+ + `localharness` wheel) |

- **Official Source URLs:** `https://antigravity.google/terms/`, `https://antigravity.google/docs/faq.md`, `https://antigravity.google/docs/cli/headless.md`, `https://antigravity.google/docs/cli/acp.md`, `https://antigravity.google/docs/sdk/authentication.md`
- **Date accessed:** `2026-12-21`
- **Evidence level:** `E1`
- **Capability state:** `DOCUMENTED`
- **Implications for `bifrost`:** For Google/Antigravity **subscription-first** execution in V1, `bifrost` **MUST** invoke the external unmodified `agy` binary (`agy -p` / `--input-format stream-json` and/or `agy acp`, plus `agy usage --json` for quota checks). Native Rust HTTP is reserved strictly for optional future API-key / Vertex AI backends (not subscription OAuth!). Skip the Python SDK for V1 (wrong auth model + heavy runtime footprint).

---

## 2. Critical Quota Scenarios Classification (Google / Antigravity)

> **Never assume tokens map linearly to subscription percentages.** Official `plans.md` explicitly states rate limits correlate with "the amount of work done by the agent" and are dynamic/capacity-based.

| Scenario | Classification | Why (Grounded in `E1` Evidence) |
|---|---|---|
| **A / B (reference): Percentage threshold policy (e.g., block flagship when remaining < 40%)** | `REQUIRES EXPERIMENT` (targeting `ENFORCEABLE AT ADMISSION TIME`) | `agy usage --json` (`v1.5.22+`) and `statusLine` `quota` expose `remaining_fraction` on personal plans, so admission-time gating is viable **once S07 verifies the exact JSON schema and staleness/bucket mapping**. It is **not** strictly enforceable mid-turn because (1) models share a single Gemini bucket (`A12`), (2) other clients (App/IDE) share the same account quota, and (3) a single admitted agent turn can consume arbitrary unpredicted quota before completing. Workspace shared-pool plans lack consumer percentage buckets (`NOT SUPPORTED` there). |
| **C: Allow at most two concurrent Helium agents** | `STRICTLY ENFORCEABLE` (for bifrost-launched agents) / `BEST-EFFORT` (if internal subagents/swarms allowed) | `bifrost` owns the process pool for `agy -p` / `agy acp` invocations and can hold a hard semaphore of `2` for agents launched with `--model gemini-helium-*`. **However**, if an admitted Helium agent is permitted to call `invoke_subagent` / `/swarm` / `/run-workflow` internally (up to depth 10!), it can spawn extra concurrent Helium workers *inside* `agy` unless `bifrost` denies subagent/workflow tools via `hooks.json` or custom agent `tools` list! (Note `hooks.json` fails open on crash, so custom agent `excludeDefaultComponents: true` + explicit `tools` omitting `invoke_subagent`/`define_subagent` is stronger — verify in S05.) |
| **D: Never silently consume paid API credits / AI credit overages** | `ENFORCEABLE AT ADMISSION TIME` (personal) / `BEST-EFFORT` (Workspace/GCP) | For **personal accounts**, `useG1Credits` defaults to `false`; `bifrost` can enforce `--settings '{"useG1Credits":false}'`, verify `modelProvider != "gemini"`, strip `GEMINI_API_KEY`, and unset `AGY_ADC_AUTH` before every spawn. **Caveat:** requires S05 verification that `--settings` overrides a disk-persisted `useG1Credits: true` and does not get bypassed by App-side toggles. For **Workspace PAYG**, prepaid overages are org-admin controlled (`gemini.admin.google.com`) and outside CLI flag control (`NOT SUPPORTED` locally). For **GCP PAYG**, every call is billed per token (`NOT SUPPORTED` — inherently paid). |
| **E: Block premium model when required quota is unknown or stale** | `STRICTLY ENFORCEABLE` (at admission time) | `bifrost` controls dispatch of every `agy` run. If `agy usage --json` fails, times out, lacks `remaining_fraction` (omitted in `v1.5.28+` when absent!), is older than configured TTL, returns informational-only Workspace groups, or is running under `GEMINI_API_KEY`, `bifrost` fails closed and refuses to launch Neon/Carbon/Claude. |
| **F: Pause execution until provider-reported reset time** | `ENFORCEABLE AT ADMISSION TIME` (pending S07 schema) | `statusLine` provides `reset_time` (ISO-8601 UTC) and `reset_in_seconds`; `agy usage` displays reset times per bucket (`usage.md`). Once S07 confirms exact `agy usage --json` reset field names and distinguishes 5h vs weekly windows, `bifrost` can persist `paused_until = max(applicable resets_at)` and re-poll `agy usage --json` after waking before resuming (never trusting the timestamp blindly without re-checking). Note: Workspace plans have **no** consumer 5h/weekly reset timers (`NOT SUPPORTED` there). |
| **G: Prevent concurrent workflows from oversubscribing local budgets** | `ENFORCEABLE AT ADMISSION TIME` (hard for concurrency/step count; `BEST-EFFORT` for shared provider quota) | Because `bifrost` is a single-user modular monolith orchestrator, it can atomically reserve concurrency slots and *local* call/token budgets inside its own durable transaction log before dispatching any `agy` run. **However**, it **cannot** strictly prevent overshoot on the *provider-side* subscription bucket (`A13`) because: (1) an in-flight `agy` turn makes unknown numbers of internal model/tool calls, (2) token counts do not map linearly to subscription %, and (3) external usage (App/IDE/phone/other processes) drains the same account bucket out-of-band. |
| **H: Require explicit authorization before switching models/accounts/billing modes** | `STRICTLY ENFORCEABLE` (for `bifrost`-initiated switches; `CONDITIONAL` inside `agy`) | `bifrost` pins `--model <exact-slug>` (fails loudly with exit `1` on unknown model — no silent fallback!), strips `GEMINI_API_KEY` / `AGY_ADC_AUTH`, sets `useG1Credits: false`, and never auto-switches accounts or retries on another provider/model without policy authorization. **Caveat:** **Do NOT select `Orchestrator`** when strict single-model pinning is required (Orchestrator internally hands off between planner & executor). Also note hybrid execution when using Claude 5.5 (`business/models.md`): lightweight first-party Gemini models still run in the background! |
| **I: Prevent cross-account/workspace credential/artifact access** | `REQUIRES EXPERIMENT` (OS/sandbox boundary required; `NOT SUPPORTED` natively by `agy`) | `agy` itself uses a single unified login per OS user and has **no** documented per-account config-dir env var. Furthermore, Antigravity's Linux terminal sandbox silently turns off if unprivileged user namespaces are unavailable (`v1.4.4+`), and `auto` mode (`v1.5.14+`) allows reading files *outside* the workspace by default! Hard isolation requires **OS-level separation** (distinct Linux UIDs or mount/network-isolated containers/namespaces per account/workspace) + explicit `deny` rules + verification of kernel namespace support. |

---

## 3. Mapping to Existing Assumptions Register (`docs/assumptions.md`)

*(Note: `docs/assumptions.md` is NOT modified by this worker. Below are recommended updates for coordinator review based on `E1` evidence only.)*

| ID | Assumption | Recommended Status (from `E1` docs) | Rationale |
|---|---|---|---|
| **A03** | Antigravity ACP supports required model selection | `Scoped` (pending S05 live test) | Documented via `configOptions` (`model`, `thought_level`, `mode`) and `session/set_model`/`session/set_config_option` (`ide-acp.md`). Exact model list & Orchestrator configurability need S05 verification. |
| **A04** | Multiple Google accounts run concurrently with isolated credentials | `Unverified` (natively **Refuted**; OS-isolation `Scoped` pending S06) | No native multi-account flag/env var exists; OS keyring holds 1 unified login per OS user. Concurrent isolation must rely on separate OS users/containers (or unverified `HOME` override) — test in S06. |
| **A06** | Arbitrary external system prompts are enforceable per backend | `Scoped` | CLI/ACP have **no** `--system-prompt` flag or ACP `systemPrompt` field (RFD only). Achievable via custom agent `.md` (`excludeDefaultComponents: true`) or `SessionStart`/`PreInvocation` `hooks.json` `systemMessage`. SDK supports full `CustomSystemInstructions`. |
| **A07** | Headless Linux secret storage can safely isolate per-account tokens | `Unverified` (partially `Scoped`) | Headless Linux without D-Bus bypasses OS keyring and uses file-backed OAuth token storage (`v1.1.3+`, atomic writes `v1.5.27+`). Exact file path, permissions, encryption, and per-account isolation require S06 check. |
| **A09** | Exact subscription quota is observable across providers | `Scoped` (Google partial; API/Workspace not percentage-based) | Consumer accounts expose bucket fractions/reset times via `agy usage --json` & `statusLine`; Workspace shared pools are informational-only; `GEMINI_API_KEY` has no CLI quota output. Exact numeric pool capacities are never published. |
| **A11** | `agy usage --json` exposes machine-readable buckets and reset info | `Unverified` (existence `Confirmed`, **schema unverified**) | Subcommand & `--json` flag exist in CLI `v1.5.22+` (`usage.md`), with null-omission fixes in `v1.5.28+`. Full JSON schema & bucket IDs are **NOT** published in official docs; requires S07 capture. |
| **A12** | Models in one provider have independent quotas | **`Refuted`** (by `E1` primary docs) | `usage.md`, `models.md`, and `plans.md` explicitly confirm Neon, Carbon, Helium, and Hydrogen share a **single Gemini quota group** with shared 5h and weekly limits; Claude/GPT models form a separate shared group. |
| **A13** | Provider-side budget overshoot can always be prevented locally | **`Refuted`** (as a hard guarantee) | Dynamic non-linear "amount of work" accounting, multi-step internal turns, hybrid background Gemini calls on Claude 5.5, and shared cross-client account quotas prevent exact local pre-spend guarantees. |

---

## 4. Proposed Executable Verification Checks (Inputs for Spikes S05–S07)

These are **proposals only** — none were executed in this research-only pass.

### Spike S05 — `agy` CLI & `agy acp` Protocol, Model Selection, System Prompt & Safety Enforcement
1. Record `agy --version` (confirm `≥1.5.30`) and verify Linux target kernel supports unprivileged user namespaces (so `--sandbox` does not silently disable itself).
2. Run `agy models` on each target account tier (AI Pro paid vs trial / Free / Ultra) and record exact slugs returned (verify `gemini-helium-*` vs `gemini-4-neon-*` vs `claude-*-5-5-*`).
3. Verify `--settings '{"useG1Credits":false}'` overrides a disk-persisted `"useG1Credits": true` and verify `permissions.deny` precedence against `--dangerously-skip-permissions`.
4. Verify custom agent `.md` with `excludeDefaultComponents: true` + explicit `tools` (omitting `invoke_subagent` / `define_subagent`) enforces both arbitrary system instructions **and** blocks internal subagent spawning (critical for Scenario C).
5. Verify soft-deny behavior in `agy -p --output-format stream-json` (confirm whether denied tool calls surface in `step_update` JSON even when exit code is `0`).
6. Launch `agy acp --process-per-session` (with `stdio` JSON-RPC client), capture redacted `initialize` response (check exact capabilities & any `_meta`), `session/new` `configOptions` (exact `model` and `thought_level` wire strings), `session/set_model`, `session/cancel` behavior/latency, and measure RSS memory per worker on the target headless machine.
7. Confirm whether `agy acp` emits only `usage_update` (context window) or any undocumented quota metadata on `session/update` / quota errors.

### Spike S06 — Headless Linux Auth & Multi-Account Credential Isolation
1. Inspect exact file path, ownership, permissions (`0600`?), and plaintext/encrypted format of `agy`'s fallback OAuth token file on headless Linux (no D-Bus session bus). **Redact all contents in logs.**
2. Test whether `agy login --no-browser` works cleanly for both personal `@gmail.com` and (if applicable) Google Workspace accounts.
3. Test OS-level isolation for two accounts running **concurrently**:
   - Test A: Two isolated `HOME` + `XDG_CONFIG_HOME` dirs with D-Bus disabled (`DBUS_SESSION_BUS_ADDRESS=""`), running `agy login --status` and `agy models` simultaneously — verify whether token files, `settings.json`, `conversations/` SQLite DBs, and updater locks (`AGY_CLI_DISABLE_AUTO_UPDATE=true`) stay strictly separated or collide.
   - Test B: Separate Linux OS users (or minimal bubblewrap/mount namespace) if Test A leaks any path or fails.
4. Confirm `agy acp` respects the same isolation boundary as `agy` CLI (no shared temp/socket/lock path leaks).
5. Evaluate at-rest token protection on headless Linux without desktop keyring (dedicated user perms + `0600` + full-disk LUKS / encrypted directory vs tmpfs).

### Spike S07 — `agy usage --json` Exact Schema, Bucket Mapping & Staleness Semantics
1. Capture verbatim (redacted) output of:
   - `agy usage` (text)
   - `agy usage --json`
   - `agy usage --output-format stream-json`
   - `agy -p "/usage" --output-format json`
   Document exact JSON envelope, field names, types, optional/omitted fields, and exact `bucket_id` strings.
2. Repeat on each account type available (personal Free, Pro trial/paid, Ultra; Workspace if available) and confirm how informational-only groups vs metered buckets serialize.
3. Test quota bucket sharing (**A12**): capture `agy usage --json` before and after a single small `gemini-helium-low` prompt vs a `gemini-4-hydrogen-low` prompt (and, if available, `gemini-4-neon-low` / `claude-sonnet-5-5-low`) to observe which buckets move together and whether percentages show fractional granularity.
4. Check staleness & caching: record `reset_time` / `remaining_fraction` across two back-to-back calls (and after a Desktop App / IDE turn on the same account) to verify refresh latency and whether `agy usage --json` reflects cross-surface consumption.
5. Trigger/simulate (do **not** burn paid credits!) `statusLine` JSON output once on an idle turn to cross-check `quota` map keys vs `agy usage --json`.
6. Confirm exact JSON error envelope returned by `agy -p --output-format json` when hitting a 5-hour limit vs weekly limit (if observed naturally during development).
