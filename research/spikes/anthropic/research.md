# Spike: R01/R02 — Anthropic / Claude Technical & Policy Feasibility Research

- **Date:** 2026-12-21
- **Track:** R01 (Provider Authentication & Entitlements) & R02 (Model Discovery & Quota Observability)
- **Worker:** Worker C — Anthropic Researcher (Phase 0, research-only; no OAuth logins, inference requests, credential extraction, or dependency installs performed)
- **Assumptions Addressed:** A05, A06, A07, A09, A12, A13
- **Outcome:** Scoped (significant policy restrictions on consumer subscription OAuth for third-party tools; partial observability of subscription rate limits; high-risk silent-billing traps in headless mode; live verification still required for S07/S08)

> **Evidence legend**
> - **E0:** Unverified assumption
> - **E1:** Verified from official primary documentation inspected directly on `2026-12-21`
> - **E2/E3:** *Never claimed in this document* (research-only session; no live experiments executed)
>
> **Capability states:** `DOCUMENTED` | `CONDITIONAL` | `UNVERIFIED` | `UNSUPPORTED` | `INCONCLUSIVE` | `RESTRICTED`

---

## Executive Summary

1. **Direct consumer OAuth token reuse / proxying / client spoofing is unambiguously prohibited** across Anthropic's Consumer Terms (eff. Oct 8, 2025), Usage Policy / AUP (eff. Dec 8, 2026), Claude Code legal docs, Agent SDK docs, and Help Center article `13189465`. (`RESTRICTED` / `UNSUPPORTED`, E1)
2. **Wrapping the unmodified Claude Code binary (`claude -p`) with an end user's own subscription sits in a nuanced, policy-sensitive zone:**
   - `code.claude.com/docs/en/legal-and-compliance` explicitly states that hosting/running the **unmodified** Claude Code binary under the Commercial Terms is allowed if customers do not remove/disable built-in auth methods and do not pay for/resell/intermediate usage, and that *"Nor does it prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription."*
   - Simultaneously, `agent-sdk/overview` bars third-party developers from offering `claude.ai` login or rate limits without prior approval; Consumer Terms restrict automated/non-human access except via API key or where explicitly permitted; and Help Center `13189465` ("Updated this week") warns Anthropic *"reserves the right to draw use of such third-party tools from usage credits rather than subscription limits."*
   - **Implication for `harness` (A05):** Do **not** build a publicly distributed open-source harness around guaranteed consumer-subscription access without written clarification from Anthropic. Architect provider adapters so **API key / cloud / Linked Billing (API orgs)** are the guaranteed, policy-clean path, while any local `claude` CLI delegation treats subscription mode as user-owned, unmodified-binary execution with explicit risk disclosures.
3. **Claude Platform OAuth ("Sign in with Claude" & "Linked Billing") does NOT grant access to consumer subscriptions.** Linked Billing (`user-profiles-billing-2026-10-01`, Beta Terms eff. Nov 10, 2026) explicitly excludes subscription-only organizations and promotional/monthly API credits; it only bills Claude Console API organizations. (`DOCUMENTED`, E1)
4. **No standalone pre-flight quota query endpoint/CLI command is documented for consumer subscriptions.** Rate-limit telemetry (`RateLimitEvent` / `SDKRateLimitEvent` / `statusline` `rate_limits`) is **reactive** (emitted during/after API responses inside a session), and the three official schemas **diverge** across Python SDK, TypeScript SDK, and CLI `statusline`. (`CONDITIONAL` / `UNVERIFIED`, E1)
5. **Headless mode (`claude -p`) has critical silent-billing & silent-fallback traps:**
   - `ANTHROPIC_API_KEY` unconditionally overrides subscription OAuth in `-p` mode.
   - `--bare` (recommended for scripting and planned as future `-p` default) **ignores** claude.ai logins, Console logins, and `CLAUDE_CODE_OAUTH_TOKEN`.
   - **Fable models in `-p` / Agent SDK bill to usage credits without asking for consent** (`model-config.md`).
   - Account-side usage credits (if enabled on `claude.ai/settings/usage`) seamlessly transition requests to pay-as-you-go API rates when included limits are exhausted — no CLI flag disables them.
6. **Multi-account isolation via `CLAUDE_CONFIG_DIR` works for `claude.ai` logins and API keys, but NOT for keyless Console (`user_oauth`) profiles** (stored under `~/.config/anthropic`). On headless Linux, credentials are stored as **plaintext `0600`** `.credentials.json` (no desktop keyring daemon required, but no built-in encryption at rest).

---

## Detailed Findings by Research Area (1–17)

### 1. Subscription Plans & Entitlements (Pro, Max, Ultra, Team, Enterprise, API)

- **Finding/capability:** Anthropic currently documents the following individual, org, and developer tiers for Claude Code and Claude access:
  - **Free** (`claude.ai` only; Consumer Terms; not supported for `claude setup-token` or Claude Code subscription auth).
  - **Pro** (formerly baseline 1x; Consumer Terms; unified across `claude.ai`, Desktop, Mobile, Duet, and Claude Code; rolling 5-hour session limit + weekly limit; Opus 4.6 `[1m]` and Sonnet 4.6 `[1m]` require usage credits).
  - **Max** (*renamed from Max 5x*, `$100/mo` web pricing, monthly only; 5x Pro usage every 5 hours and every week; includes separate weekly limit for Fable; includes monthly Claude API credits — **which cannot be used in Claude Code or for usage credits**; Opus 4.6 `[1m]` included, Sonnet 4.6 `[1m]` requires usage credits).
  - **Ultra** (*renamed from Max 20x*, `$200/mo` per search-indexed pricing page — confirm live page in spike; 10x Pro weekly usage limit; **verified Ultra accounts have no 5-hour session limit**; separate weekly Fable limit; includes monthly Claude API credits that **cannot** be used in Claude Code or usage credits).
  - **Claude for Teams** (Standard & Premium seats; Commercial Terms; centralized billing, SSO, server-managed settings; Admin API **not** available to Team plan orgs).
  - **Claude for Enterprise** (seat-based or usage-based; Commercial Terms; domain capture, RBAC, Compliance API, Enterprise Analytics API, optional ZDR/BAA under eligible configs).
  - **Claude Console / API** (`platform.claude.com`; Commercial Terms; pay-per-token; Start `$500/mo`, Build `$1,000/mo`, Scale `$200,000/mo`, and Custom tiers).
  - **3P Cloud / Hosted Inference:** Amazon Bedrock, Claude Platform on AWS, Google Cloud's Agent Platform / Vertex AI, Microsoft Foundry.
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/feature-availability` (section: *Ultra plan*)
  - `https://support.claude.com/en/articles/11049741-what-is-the-max-plan` (sections: *Key benefits*, *Pricing*)
  - `https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan` (sections: *What happens when you hit usage limits*, *Claude Code billing*)
  - `https://support.claude.com/en/articles/11845131-use-claude-code-with-your-team-or-enterprise-plan` (intro)
  - `https://code.claude.com/docs/en/model-config` (section: *Extended context*)
  - `https://platform.claude.com/docs/en/api/rate-limits` (section: *Spend limits*)
  - `https://platform.claude.com/docs/en/manage-claude/rate-limits-api` (top Tip)
- **Date accessed:** `2026-12-21` (support articles marked "Updated this week" / "Updated over 2 weeks ago")
- **Version requirement:** N/A (plan-tier feature matrix; note Fable 5.2 requires Claude Code `>= v2.1.321`, Opus 5.5 `>= v2.1.280`, Sonnet 5.5 `>= v2.1.284`, Haiku 5.5 `>= v2.1.293`).
- **Evidence level:** E1 (Ultra `$200/mo` price & `$200` API credit amount came via search summary of `claude.com` pricing — direct pricing HTML not fetched; mark price/credit dollar figure as pending direct verification in S08).
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** Individual plans governed by Consumer Terms; Team/Enterprise/API governed by Commercial Terms. Monthly API credits bundled with Max/Ultra/Team are **ineligible** for Claude Code, Claude apps, usage credits, and Linked Billing.
- **Implications for `harness`:** Do not treat "Pro/Max/Ultra" as fixed static specs (Max 5x/20x were renamed to Max/Ultra; Ultra removed the 5h window for verified accounts). Never assume bundled monthly API credits can offset Claude Code usage.
- **Remaining unknowns:** Exact current Pro/Team/Enterprise pricing figures and exact Ultra API-credit dollar amount from live `claude.com/pricing`. Exact difference between "verified" vs unverified Ultra account temporary limits.

---

### 2. Claude Code Authentication (OAuth, API Key, Env Vars, Token Storage, Headless/SSH)

- **Finding/capability:** Claude Code supports:
  1. **Interactive browser OAuth** (`/login` or `claude auth login`; flags `--email`, `--sso`, `--console`). On headless terminals without a browser, press `c` to copy the URL and paste the resulting code at `Paste code here if prompted`.
  2. **Long-lived OAuth token** (`claude setup-token`): opens browser authorization flow, prints a **one-year** token to stdout without saving it. Pass via `CLAUDE_CODE_OAUTH_TOKEN`. Requires Pro, Max, Ultra, Team, or Enterprise. Cannot establish Remote Control sessions or fetch `claude.ai` connectors; local MCP servers still work. **Ignored in `--bare` mode.**
  3. **Developer API key** (`ANTHROPIC_API_KEY`, sent as `X-Api-Key`).
  4. **Bearer / gateway token** (`ANTHROPIC_AUTH_TOKEN`, sent as `Authorization: Bearer`) and dynamic `apiKeyHelper` shell script (warns if >10s; fails after 3 attempts).
  5. **Keyless Console sign-in & Anthropic profiles** (`v2.1.242+`): stores `user_oauth` profile (or `oidc_federation` for WIF) in `~/.config/anthropic` (macOS/Linux) or `%APPDATA%\Anthropic` (Windows). Not read in `--bare`, Desktop, or cloud sessions.
  6. **Cloud providers** (`CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_FOUNDRY`, `CLAUDE_CODE_USE_ANTHROPIC_AWS`) and **Claude apps gateway** corporate SSO.
- **Credential storage:**
  - **Linux:** `~/.claude/.credentials.json` (mode `0600`, plaintext).
  - **macOS:** encrypted macOS Keychain; **falls back** to `~/.claude/.credentials.json` (`0600`) if Keychain rejects write (e.g., locked in SSH session). Console login creating an API key fails until Keychain is writable.
  - **Windows:** `%USERPROFILE%\.claude\.credentials.json` (inherits user profile ACLs).
  - **`CLAUDE_CONFIG_DIR`:** redirects `.credentials.json` (including macOS fallback) and keys macOS Keychain entry to that directory.
- **Auth inspection commands:**
  - `claude auth status` outputs JSON (exits `0` if logged in, `1` if not): includes `authMethod` (`none` | `claude.ai` | `oauth_token` | `api_key` | `api_key_helper` | `third_party`), `configDirectory` (`v2.1.268+`), and `loginExpiresAt` (`v2.1.318+`, latest expected end date or `null`).
  - `claude auth status --text` prints `Sign-in ends: between <date1> and <date2>` (`v2.1.318+`). In `-p` text mode, prints stderr warning when `<10 days` remain.
  - `claude auth logout` / `/logout` removes and revokes stored credential.
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/authentication` (sections: *Log in to Claude Code*, *Sign in without an API key*, *Credential management*, *Check when a stored login ends*, *Authentication precedence*, *Anthropic profiles and federation credentials*, *Generate a long-lived token*)
  - `https://code.claude.com/docs/en/cli-reference` (section: *CLI commands* — `claude auth login|logout|status`, `claude setup-token`)
  - `https://code.claude.com/docs/en/env-vars` (rows: `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_OAUTH_TOKEN`, `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`)
- **Date accessed:** `2026-12-21`
- **Version requirement:** Keyless Console sign-in `>= v2.1.242`; `configDirectory` in `auth status` `>= v2.1.268`; `loginExpiresAt` & expiration window `>= v2.1.318`; skip setup login prompt `>= v2.1.290`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED` (Linux headless paste-code OAuth & `setup-token` token refresh/expiry behavior on headless laptop still warrant live confirmation in S07/S08).
- **Auth/subscription restrictions:** OAuth tokens / `claude setup-token` are subject to the third-party restrictions detailed in Sections 9–10. `harness` must never read or parse `.credentials.json`.
- **Implications for `harness`:** For A07 (headless Linux secret storage), Claude Code natively relies on `0600` plaintext JSON — it does **not** require a desktop keyring daemon, nor does it encrypt `.credentials.json` at rest. If `harness` invokes `claude`, the user runs `claude auth login` (copy URL / paste code) or manages `CLAUDE_CODE_OAUTH_TOKEN` themselves.
- **Remaining unknowns:** Exact full JSON schema of `claude auth status` (other fields like `email`, `orgId`, `subscriptionType` were not enumerated in the CLI reference table inspected). Exact refresh-token lifetime for `claude.ai` logins vs `setup-token` 1-year token, and whether `CLAUDE_CODE_OAUTH_TOKEN` triggers a different entitlement/rate-limit header behavior than `/login`.

---

### 3. Claude Agent SDK

- **Finding/capability:** Available in **Python** (`claude-agent-sdk`, Python 3.10+) and **TypeScript** (`@anthropic-ai/claude-agent-sdk`, Node.js 18.14+). **No official Rust Agent SDK exists.**
  - **Architecture:** Both SDKs **bundle and spawn the native Claude Code binary** as a subprocess (Python platform wheels; TypeScript optional npm dependencies; falls back to `PATH` / `pathToClaudeCodeExecutable`). They expose the same tools, agent loop, permissions, hooks, subagents, MCP, sessions, plugins, and `.claude/` discovery as Claude Code.
  - **Official guidance for other languages (including Rust):** *"To drive the same agent loop from a language other than Python or TypeScript, run the CLI as a subprocess with the `-p` flag and `--output-format json`."*
  - **Supported auth modes:** `ANTHROPIC_API_KEY`, `apiKeyHelper`, `ANTHROPIC_AUTH_TOKEN`, cloud providers (`CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_ANTHROPIC_AWS`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_FOUNDRY`). Technically wraps CLI auth precedence, **but policy restricts `claude.ai` OAuth in third-party products.**
  - **Branding rules:** Cannot use `"Claude Code"` or `"Claude Code Agent"` or mimic Claude Code ASCII art/UI. Allowed: `"Claude Agent"`, `"Claude"` (in Agents menu), `"{YourAgentName} Powered by Claude"`.
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/agent-sdk/overview` (sections: *Compare the Agent SDK to other Claude tools*, *Get started*, *Branding guidelines*, *License and terms*)
  - `https://code.claude.com/docs/en/agent-sdk/quickstart` (sections: *Prerequisites*, *Setup*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** Python 3.10+, Node.js 18.14+.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED` (for API key / 3P cloud); `RESTRICTED` (for consumer subscription OAuth in third-party products).
- **Auth/subscription restrictions:** Explicit warning in both `overview` and `quickstart`: *"Unless previously approved, Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK. Use the API key authentication methods described in the Quickstart instead."* Governed by **Commercial Terms of Service**.
- **Implications for `harness`:** Since `harness` is Rust 2024 on a resource-constrained headless Linux machine, embedding Python/Node just to wrap the Agent SDK binary adds unnecessary runtime bloat — invoking the official `claude` binary directly (if/where permitted) or calling the Messages API directly is leaner and aligns with official guidance.
- **Remaining unknowns:** Exact binary footprint/RAM overhead of Claude Code CLI on the target old laptop.

---

### 4. Non-Interactive Execution (`claude -p` / Headless Mode)

- **Finding/capability:**
  - **Core flag:** `-p` / `--print`. Exits `0` on success, non-zero on failure. Piped stdin capped at **10 MB**. Rejects `--bg` and `--cloud <task>` (queues message if `--cloud <session-id>`).
  - **`--bare` mode:** Skips auto-discovery of hooks, skills, commands, subagents, MCP servers, auto memory, and `CLAUDE.md`. **Recommended for scripted/SDK calls and documented to become the default for `-p` in a future release.**
    - **CRITICAL:** In `--bare` mode, Claude Code **does NOT read `claude.ai` login, Console login, or `CLAUDE_CODE_OAUTH_TOKEN`!** It only accepts `ANTHROPIC_API_KEY`, `apiKeyHelper` (via `--settings`), or 3P cloud credentials. Hooks do not run in `--bare` mode (even via `--settings` or plugins).
    - **SECURITY WARNING (non-bare `-p`):** Omitting `--bare` causes `claude -p` to run hooks in a project's `.claude/settings.json` and connect MCP servers in `.mcp.json` **even in an untrusted folder**, with no trust dialog.
  - **Output/input formats:** `--output-format` (`text` | `json` | `stream-json`), `--input-format` (`text` | `stream-json`), `--json-schema` (validates schema at startup; `format` keyword is annotation-only, not enforced; omit `structured_output` check is required).
  - **Permission modes:** `--permission-mode` accepts `default` / `manual`, `plan`, `acceptEdits`, `auto` (classifier-based), `dontAsk` (denies anything that would prompt), `bypassPermissions` (alias `--dangerously-skip-permissions`). As of `v2.1.302+`, `-p` defaults to Manual mode when unset (denies actions requiring approval unless hook/`--permission-prompt-tool` approves).
  - **Unattended prompts:** `--permission-prompts none` (`v2.1.259+`) removes interactive tools (`AskUserQuestion`) and denies anything unresolved rather than blocking on a permission host; denials appear as `permission_denied` / `permission_denials`. Persistent equivalent: `permissions.denyInsteadOfPrompting: true`.
  - **Controls:** `--allowedTools`, `--max-turns`, `--max-budget-usd` (client-side estimate; stops spawning subagents & stops running background subagents at cap, `v2.1.217+`), `--continue`, `--resume <session_id|transcript.jsonl>`, `--allow-account-switch` (`v2.1.341+`).
  - **Background tasks at exit:** Waits up to **10 min** idle by default (`CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS`, `0` = unlimited). Does *not* wait for remote/auto-backgrounded MCP work. Multi-turn answers populate `earlier_results` array (`v2.1.353+`) in `json` output; `result` holds only the final turn.
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/headless` (all major sections)
  - `https://code.claude.com/docs/en/cli-reference` (section: *CLI flags*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** `--permission-prompts` `>= v2.1.259`; `--bare` tightened limits `>= v2.1.286`; `-p` defaults to Manual `>= v2.1.302`; `--allow-account-switch` `>= v2.1.341`; `earlier_results` `>= v2.1.353`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** Notice the looming compatibility break: `--bare` does **not** support subscription OAuth (`claude.ai` or `CLAUDE_CODE_OAUTH_TOKEN`), and docs explicitly warn `--bare` *"will become the default for `-p` in a future release."*
- **Implications for `harness`:**
  1. Never trust `json.subtype == "success"` alone — always check `is_error` (API errors such as failed login or rate limit can set `is_error: true` while `subtype` is still `"success"`).
  2. Non-bare `-p` on untrusted repos is a local code-execution hazard (auto-runs `.claude/settings.json` hooks and `.mcp.json`).
  3. Future Claude Code versions making `--bare` default for `-p` could break subscription-backed `-p` automation entirely unless Anthropic changes `--bare` or keeps an explicit opt-out.
- **Remaining unknowns:** Exact planned version/date when `--bare` becomes default for `-p`, and whether an explicit `--no-bare` flag will exist.

---

### 5. Supported Programmatic Agent Interfaces

- **Finding/capability:**
  - **CLI `stream-json` (NDJSON):** Requires `--output-format stream-json --verbose`; add `--include-partial-messages` for token deltas (`stream_event` / `text_delta`). Supports bidirectional sessions with `--input-format stream-json` (plus `--replay-user-messages`).
  - **Key stream events:**
    - `system/init`: model, tools, `plugins`, `plugin_errors` (`path` `v2.1.283+`), `mcp_servers`, `mcp_server_errors` (skips reported only here when stderr is redirected!), and `capabilities` array (e.g., `interrupt_receipt_v1`, `interrupt_cancel_queued_v1`) for feature detection.
    - `system/api_retry`: `attempt`, `max_retries`, `retry_delay_ms`, `error_status`, `no_response` (`v2.1.261+`), `usage_limit` (`resets_at`, optional `rate_limit_type`, `v2.1.348+`, requires `CLAUDE_CODE_RETRY_WATCHDOG`), `error` enum (`authentication_failed`, `oauth_org_not_allowed`, `account_on_hold`, `billing_error`, `rate_limit`, `overloaded`, `invalid_request`, `model_not_found`, `server_error`, `max_output_tokens`, `cloud_credential_error`, `unknown`).
    - `system/plugin_install` (with `CLAUDE_CODE_SYNC_PLUGIN_INSTALL`).
    - `rate_limit_event` (see Section 14).
    - `assistant` / `user` messages with `parent_tool_use_id` (`null` for main thread; tool ID for subagents/forked skills; `forked-command-*` for prompt-started forked skills). Optional `--forward-subagent-text` / `CLAUDE_CODE_FORWARD_SUBAGENT_TEXT`.
    - `result`: `result`, `earlier_results`, `structured_output`, `is_error`, `subtype`, `total_cost_usd`, `modelUsage` (`model_usage` in Python), `permission_denials`, `session_id`.
  - **Hooks & MCP:** Full lifecycle hooks (note: disabled in `--bare`), MCP client/server integration (`--mcp-config`, `--include-hook-events`).
  - **Note on `/usage` in `-p`:** `SDKLocalCommandOutputMessage` docs explicitly note Claude Code does **not** emit `local_command_output`; sending `/usage` as a prompt arrives as an `SDKAssistantMessage` (prose, not a guaranteed structured JSON schema).
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/headless` (section: *Stream responses*)
  - `https://code.claude.com/docs/en/agent-sdk/typescript` (sections: *SDKRateLimitEvent*, *SDKLocalCommandOutputMessage*, *SDKSystemMessage*)
  - `https://code.claude.com/docs/en/agent-sdk/python` (sections: *RateLimitEvent*, *RateLimitInfo*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** See inline version tags (`v2.1.221+`, `v2.1.261+`, `v2.1.283+`, `v2.1.348+`).
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** Same as Sections 3–4 (no restriction on API key/3P; third-party consumer subscription restrictions apply).
- **Implications for `harness`:** Rust can drive `claude -p --input-format stream-json --output-format stream-json --verbose` via stdin/stdout pipes directly. Check `system/init.capabilities`, `plugin_errors`, and `mcp_server_errors` (since stderr warnings are suppressed when stderr is captured!).
- **Remaining unknowns:** Exact wire-format JSON emitted by CLI `claude -p --output-format stream-json` for `rate_limit_event` (snake_case vs camelCase — see Section 14 discrepancy!).

---

### 6. Raw Claude Messages API Access

- **Finding/capability:**
  - Endpoint: `https://api.anthropic.com/v1/messages` (plus `/v1/messages/batches`, `/v1/messages/count_tokens`, `/v1/models`, `/v1/files`, `/v1/skills`). Beta Managed Agents APIs: `/v1/agents`, `/v1/sessions`, `/v1/environments`.
  - Required headers: `Authorization: Bearer <token>` (access token or Developer API key) OR legacy `x-api-key: <api-key>`, `anthropic-version` (current example: `2026-10-21`), `content-type: application/json`, and `anthropic-workspace-id` (for org-scoped keys).
  - Auth methods: `ant auth login` (Console CLI sign-in, short-lived workspace token), Workload Identity Federation (OIDC service account), App Attest (iOS/macOS), Developer API key (`platform.claude.com`). Admin/Compliance APIs require Admin API keys (`org:admin`).
  - Billing: Strictly pay-per-token Console billing (prepaid credits or invoiced). **Completely separate from `claude.ai` consumer subscriptions** (Pro, Max, Ultra).
- **Exact official source URLs:**
  - `https://platform.claude.com/docs/en/api/overview` (sections: *Available APIs*, *Authentication*)
  - `https://platform.claude.com/docs/en/manage-claude/authentication` (all sections)
  - `https://platform.claude.com/docs/en/api/rate-limits` (all sections)
- **Date accessed:** `2026-12-21`
- **Version requirement:** API version header `2026-10-21` shown in current examples.
- **Evidence level:** E1 (also confirmed `GET https://api.anthropic.com/v1/models` unauthenticated returns HTTP `401`).
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** Governed by Commercial Terms. No restriction on building third-party/open-source Rust harnesses against the Messages API with user-supplied API keys or WIF.
- **Implications for `harness`:** Cleanest, lowest-dependency, fully policy-compliant backend for Rust 2024 (direct HTTPS/SSE, zero bundled Node/Python/CLI binary, exact `system` prompt, exact model discovery via `/v1/models`, exact token-bucket response headers, explicit spend limits).
- **Remaining unknowns:** None for R01; API-tier ramp limits and cache-aware ITPM must be tracked in policy logic.

---

### 7. Subscription Authentication vs. API Credentials (Billing Isolation & Env Precedence)

- **Finding/capability:** Claude Code evaluates credentials in this **strict precedence order** (except when a Claude apps gateway sign-in overrides items 2–7):
  1. Cloud provider env vars (`CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_FOUNDRY`).
  2. `ANTHROPIC_AUTH_TOKEN` (`Authorization: Bearer` header).
  3. **`ANTHROPIC_API_KEY` (`X-Api-Key` header).** Interactive mode prompts once to approve; **non-interactive `-p` ALWAYS uses it when present, overriding subscription OAuth!**
  4. `apiKeyHelper` script output.
  5. `CLAUDE_CODE_OAUTH_TOKEN` (from `claude setup-token`).
  6. Anthropic profile / WIF credentials (`ANTHROPIC_PROFILE` > `ANTHROPIC_FEDERATION_RULE_ID` + `ANTHROPIC_ORGANIZATION_ID` > `active_config`/`default` if `oidc_federation`; a `user_oauth` active profile ranks *below* a working `claude.ai` login).
  7. Subscription OAuth credentials from `/login` (`claude.ai`).
  - *Exception:* Cloud sessions (`claude.ai/code`) always use subscription credentials and ignore `ANTHROPIC_API_KEY` / `ANTHROPIC_AUTH_TOKEN`.
  - Managed-machine admin pins: `forceLoginMethod` (`"claudeai"` | `"console"` | `"gateway"`), `forceLoginOrgUUID`, `allowedProviders` (`v2.1.285+`). Note `forceLoginOrgUUID` is **not** checked for saved Console credentials or `claude setup-token`, only `claude.ai` logins on terminal/VS Code/Agent SDK.
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/authentication` (sections: *Authentication precedence*, *Restrict login to your organization*, *Restrict which API providers a machine may use*)
  - `https://code.claude.com/docs/en/env-vars` (rows: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`)
  - `https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan` (section: *Important* callout & *Claude Code billing*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** `forceLoginMethod` all login paths `>= v2.1.212`; `allowedProviders` `>= v2.1.285`; gateway-only enforcement `>= v2.1.261`/`v2.1.265`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** Critical billing boundary — mixing credentials causes silent billing shifts.
- **Implications for `harness`:** Subprocess spawning for Claude Code MUST use an **explicit allowlisted environment** (never blindly inherit `os::vars()`). To run strictly in subscription mode, strip `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_PROFILE`, `ANTHROPIC_FEDERATION_RULE_ID`, `ANTHROPIC_ORGANIZATION_ID`, `CLAUDE_CODE_USE_*`, and verify `claude auth status` reports `authMethod: "claude.ai"` or `"oauth_token"` before dispatch.
- **Remaining unknowns:** Exact behavior if a saved API key from an earlier `/login` Console choice coexists with an expired `claude.ai` login (docs warn expired `claude.ai` login can fall back to another saved credential like an `ant auth login` profile, billed to that org!).

---

### 8. Supported Third-Party Integration & Linked Billing

- **Finding/capability:** Anthropic offers **Claude Platform OAuth** (Beta Service, `auth.claude.com`, PKCE authorization code flow, requires OAuth app registered in Claude Console + WIF backend auth):
  1. **Sign in with Claude (OIDC + PKCE):** Identity only (`sub`, `name`, `email`). Docs explicitly state: *"Approving the sign-in doesn't let your app use Claude on the user's behalf or bill them."* Also explicitly notes: *"Can I use my Claude account to sign in to other apps? Yes, in apps that offer it. Signing in confirms who you are and doesn't let the app use your Claude plan."*
  2. **Linked billing** (`beta` header: `user-profiles-billing-2026-10-01`; governed by **Linked Billing Beta Terms**, eff. **Nov 10, 2026**): Allows an operator backend to pass `anthropic-user-profile-id` and `billing_policy.bill_to = "user_profile" | "self"` (or per-customer OAuth token) so requests are billed directly to the customer's Claude API organization.
     - **Eligibility exclusions:** Organizations with **only a Claude subscription and no Claude API access cannot link.** Organizations billed through cloud marketplaces (AWS/GCP/Azure) cannot be billed.
     - **Credit exclusions:** Monthly API credits from Max, Ultra, and Team plans (and partner/VC/startup credits) **cannot** pay for Linked Billing requests.
     - **Endpoint limits:** `/v1/messages` (no billable code execution) and `/v1/chat/completions` only. **No** Message Batches, **no** Claude Managed Agents.
     - **Compliance limits:** Requests still run under the *operator's* rate limits, tier, data retention, and encryption keys — **not** the customer's ZDR/BAA/CMEK/IP allowlist.
- **Exact official source URLs:**
  - `https://platform.claude.com/docs/en/manage-claude/oauth-apps/overview` (Beta Warning, *How it works*)
  - `https://platform.claude.com/docs/en/manage-claude/oauth-apps/sign-in-with-claude` (*How signing in with Claude works*)
  - `https://platform.claude.com/docs/en/manage-claude/oauth-apps/linked-billing` (*Eligible customers*, *Which credits can pay*, *Which endpoints can bill a customer*, *Whose terms and limits apply*)
  - `https://www.anthropic.com/legal/linked-billing-terms` (Effective `Nov 10, 2026`)
  - `https://support.claude.com/en/articles/13189465-log-in-to-your-claude-account` (*FAQ: Can I use my Claude account to sign in to other apps?*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** Beta header `user-profiles-billing-2026-10-01` (beta; subject to change). Note: `.../linked-billing/overview.md` returned `404`; actual page is `.../linked-billing.md`.
- **Evidence level:** E1
- **Capability state:** `CONDITIONAL` (Beta; API orgs only); `UNSUPPORTED` (for consumer subscription billing).
- **Auth/subscription restrictions:** Operator needs a direct-billed Claude Console org + WIF identity provider; does not fit a standalone open-source binary run locally by an individual user (which has no central operator org) and **cannot** access Pro/Max/Ultra subscriptions.
- **Implications for `harness`:** Do **not** conflate Anthropic's "Linked Billing" or "Sign in with Claude" with consumer subscription OAuth sharing. Neither solves V1's single-user, self-hosted, subscription-first goal.
- **Remaining unknowns:** Whether Linked Billing exits beta in 2027 or expands to subscription/individual plans (no commitment documented).

---

### 9. Third-Party Subscription Usage Restrictions — Policy Comparison & Evolution

Multiple primary sources govern this topic, with **material nuance and tightening between June 2025 and December 2026**:

| Primary Source | Effective / Updated Date | Key Verbatim Rule / Position | Tone & Nuance |
|---|---|---|---|
| **Commercial Terms of Service** (`anthropic.com/legal/commercial-terms`) | Eff. **Jun 17, 2025** | Governs API keys & org offerings (not consumer Claude.ai). Prohibits building competing products/models, reselling Services unless expressly approved, reverse engineering, or supporting third parties doing so. | Standard B2B SaaS restriction. |
| **Consumer Terms of Service** (`anthropic.com/legal/consumer-terms`) | Eff. **Oct 8, 2025** | Sec. 2: may not share login info, API key, or credentials or make account available to others. Sec. 3: may not resell, reverse engineer, crawl/scrape, or ***"Except when you are accessing our Services via an Anthropic API Key or where we otherwise explicitly permit it, to access the Services through automated or non-human means, whether through a bot, script, or otherwise."*** | Broad ban on automated/scripted consumer use unless **explicitly permitted** (e.g., Anthropic's own Claude Code). |
| **Usage Policy / AUP** (`anthropic.com/legal/aup`) | Eff. **Dec 8, 2026** | *Do Not Abuse Our Platform:* prohibits coordinating/creating multiple accounts to avoid detection or circumvent guardrails; bypassing product restrictions/login; and ***"Resell, proxy, or otherwise provide access to Claude through unauthorized means, including services that route requests through consumer subscriptions or misrepresent the product or client being used"*** | **Most explicit & recent legal prohibition** targeting consumer-subscription proxies and client spoofing. |
| **Claude Code Legal & Compliance** (`code.claude.com/docs/en/legal-and-compliance`) | Accessed **2026-12-21** (no effective date printed) | Permits preinstalling/running **unmodified** Claude Code binary in customer products under Commercial Terms if (1) binary unmodified & no auth methods disabled/removed, (2) no reselling/paying/intermediating. Explicitly bars third-party developers from offering `claude.ai` login, collecting/storing/intermediating tokens, or routing requests through Free/Pro/Max/Ultra on users' behalf — **BUT adds carve-out:** ***"Nor does it prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription, including where a platform hosts Claude Code as described under Can customers offer Claude Code in their products? above."*** | Distinguishes **direct token handling/proxying** (banned) from **hosting unmodified Claude Code binary where end user signs in directly** (permitted under stated conditions). |
| **Claude Agent SDK Overview & Quickstart** (`code.claude.com/docs/en/agent-sdk/overview`, `quickstart`) | Accessed **2026-12-21** | ***"Unless previously approved, Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK. Use the API key authentication methods described in the Quickstart instead."*** Governed by Commercial Terms. | Stricter than the `legal-and-compliance` Claude Code binary carve-out; explicitly covers Agent SDK products. |
| **Help Center `13189465`** (`support.claude.com/en/articles/13189465-log-in-to-your-claude-account`) | **"Updated this week"** (accessed `2026-12-21`) | *Authenticating to subscription plans:* ***"The preferred way to access Anthropic services using third-party software, tools, or services (“third-party tools”), including open-source projects, is through API key authentication... or through linked billing... Anthropic may at its discretion allow paid subscribers who have enabled usage credits to use certain third-party tools to access Anthropic services included in paid subscription plans, but reserves the right to draw use of such third-party tools from usage credits rather than subscription limits... Use of third-party tools that misrepresent their identity to Anthropic’s servers, attempt to route third-party traffic against subscription limits, or otherwise violate applicable terms or policies is prohibited and such use may be enforced against."*** | **Explicitly names "open-source projects"**! Softens flat ban slightly by noting *discretionary* allowance when usage credits are enabled — **while reserving the right to bill third-party traffic to usage credits rather than subscription limits!** |

- **Conflicts / tension highlighted (Fact vs. Policy Interpretation):**
  - *Observed fact:* There is genuine tension between `legal-and-compliance`'s carve-out for running the **unmodified Claude Code binary** with the user's own subscription login, `agent-sdk/overview`'s blanket rule against offering `claude.ai` login/rate limits without approval, `Consumer Terms` Sec. 3's ban on automated access unless explicitly permitted, and `support 13189465`'s explicit statement regarding **open-source third-party tools** possibly being billed to usage credits at Anthropic's discretion.
  - *Also note enforcement risk:* `legal-and-compliance` states *"Anthropic reserves the right to take measures to enforce these restrictions and may do so without prior notice."*
  - *Policy interpretation (not legal advice):* Anthropic appears to draw the sharpest line against **(a)** extracting/storing/replaying consumer OAuth tokens outside Claude Code, **(b)** impersonating Claude Code headers/client identity, **(c)** proxying/pooling/reselling subscription traffic, and **(d)** building Agent SDK products advertised around `claude.ai` login. Unattended, automated orchestration of the unmodified `claude -p` binary by a **third-party open-source harness** falls in a gray area that Anthropic could throttle, redirect to usage credits, or restrict without notice.
- **Evidence level:** E1 (all five primary texts fetched and inspected verbatim on `2026-12-21`).
- **Capability state:** `RESTRICTED` (direct OAuth / Agent SDK third-party login); `CONDITIONAL` (unmodified `claude` binary, user-owned auth — subject to policy ambiguity & `--bare` future default).

---

### 10. Critical Question: Can Publicly Distributed, Self-Hosted Open-Source `harness` Legitimately Access Claude Subscriptions?

| Integration Path | Legitimacy / Status | Primary Source Basis | Risk / Notes |
|---|---|---|---|
| **A. Direct OAuth token extraction / replaying consumer tokens / client spoofing against internal endpoints** | **`UNSUPPORTED` / `RESTRICTED` (PROHIBITED)** | Consumer Terms Sec. 2–3; AUP (Dec 8, 2026); `legal-and-compliance`; `support 13189465` | Violates Terms & AUP; risks account suspension/termination without notice. **Must NOT be implemented or recommended.** |
| **B. Wrapping unmodified Claude Code CLI (`claude -p`), user authenticates directly via Claude Code's own `/login` or `claude setup-token`; `harness` never reads/stores/proxies tokens** | **`CONDITIONAL` (Ambiguous for open-source automated harness)** | `legal-and-compliance` carve-out vs. Consumer Terms Sec. 3 vs. `support 13189465` vs. `headless.md` `--bare` warning | Technically closer to permitted unmodified-binary hosting, **but**: (1) `harness` is an automated/non-human orchestrator, (2) `support 13189465` says Anthropic may divert third-party open-source tools to usage credits, (3) `--bare` (future `-p` default) does not accept OAuth/subscription login, (4) cannot bundle/modify the Claude Code binary or disable auth methods, (5) cannot use "Claude Code" branding. Requires written confirmation from Anthropic Sales/Legal before relying on this as a public product promise. |
| **C. Wrapping Claude Agent SDK (Python/TS) with consumer subscription login** | **`RESTRICTED`** | `agent-sdk/overview`, `agent-sdk/quickstart` | Explicitly disallowed for third-party developers without prior approval; Commercial Terms apply. Also adds Node/Python runtime overhead incompatible with minimal Rust headless target. |
| **D. Raw Messages API / API key (`ANTHROPIC_API_KEY` or user's WIF / 3P cloud)** | **`DOCUMENTED` / `PERMITTED`** | Commercial Terms; `platform.claude.com/docs/en/api/overview`; `support 13189465` | Explicitly recommended path for third-party & open-source tools. Pay-per-token (not flat subscription). |
| **E. Claude Platform OAuth Linked Billing** | **`DOCUMENTED` (Beta) for API orgs; `UNSUPPORTED` for subscriptions** | `linked-billing.md`; Linked Billing Beta Terms (Nov 10, 2026) | Only for hosted SaaS/operators billing customers' direct-paid Console API orgs. Does not apply to individual consumer subscriptions or standalone self-hosted CLI binaries. |

- **Assumption A05 assessment:** *"Third-party Claude subscription integration is permitted"* — **Scoped / Restricted (do NOT mark Confirmed).** Only API-key/cloud paths are unambiguously permitted for a publicly distributed open-source tool; wrapping the unmodified `claude` CLI with a user's own login is conditionally referenced in `legal-and-compliance` but remains exposed to Consumer Terms / `13189465` discretion / future `--bare` defaults.

---

### 11. Model Discovery & Selection

- **Finding/capability:**
  - **Raw Messages API (`GET /v1/models`):** Fully documented. Pagination via `after_id`/`before_id`/`limit` (default 20, max 1000), filter via `lifecycle[]` (`active` | `deprecated` | `retired`). Each `ModelInfo` returns: `id`, `display_name`, `line` (`haiku` | `sonnet` | `opus` | `fable` | `mythos` | `null`), `lifecycle`, `created_at`, `deprecated_at`, `retires_at`, `max_input_tokens`, `max_tokens`, and structured `capabilities` (`async_tools`, `batch`, `citations`, `code_execution`, `context_management`, `effort`, `image_input`, `pdf_input`, `server_tools`, `structured_outputs`, `thinking`).
  - **Dateless pinned IDs (4.6+ generation):** IDs like `claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`, `claude-fable-5-2` are **pinned snapshots**, *not* rolling aliases (`model-ids-and-versions.md`). Older pre-4.6 models include `YYYYMMDD` dates (e.g., `claude-haiku-4-5-20251001`).
  - **Current lineup (from `models/overview.md`, accessed `2026-12-21`):**
    - `claude-fable-5-2` (`$8/$40` per MTok, 1M ctx, 128K out, adaptive thinking always on, default effort `high`)
    - `claude-opus-5-5` (`$4/$20` per MTok, 1M ctx, 128K out, adaptive thinking always on, default effort `medium`)
    - `claude-sonnet-5-5` (`$2/$10` per MTok, 1M ctx, 128K out, adaptive thinking, default effort `high`)
    - `claude-haiku-5-5` (from `$0.10/$0.50` per MTok, 1M ctx, 128K out, adaptive thinking, default effort `medium`)
  - **Claude Code / Agent SDK selection:** Uses `--model <alias-or-id>`, overriding `model` setting and `ANTHROPIC_MODEL`. Aliases: `default`, `best` (`= opus`), `fable` (`Fable 5.2` on API, `Fable 5` on gateway), `sonnet` (`Sonnet 5.5` on API), `opus` (`Opus 5.5` on API), `haiku` (`Haiku 5.5` on API), `sonnet[1m]`, `opus[1m]`, `opusplan`. Note: aliases resolve differently on Bedrock/Vertex/AWS/gateway, and **Anthropic removed Sonnet 4.6 from the Pro/Max/Ultra `/model` picker on December 17, 2026** (still selectable via `claude --model claude-sonnet-4-6`).
  - **Discovery gap for Claude Code subscriptions:** **No documented `claude models --json` CLI command exists** to query account-specific entitled models under subscription OAuth. `availableModels` and `modelOverrides` are allowlist/mapping settings, not discovery APIs.
- **Exact official source URLs:**
  - `https://platform.claude.com/docs/en/api/models/list`
  - `https://platform.claude.com/docs/en/models/overview`
  - `https://platform.claude.com/docs/en/about-claude/models/model-ids-and-versions`
  - `https://code.claude.com/docs/en/model-config` (sections: *Model aliases*, *Sonnet 4.6 on Pro, Max, and Ultra plans*, *Work with Fable*)
  - `https://code.claude.com/docs/en/cli-reference` (flag: `--model`)
- **Date accessed:** `2026-12-21`
- **Version requirement:** Sonnet 5.5 `>= v2.1.284`, Opus 5.5 `>= v2.1.280`, Haiku 5.5 `>= v2.1.293`, Fable 5.2 `>= v2.1.321`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED` (API `/v1/models`); `UNVERIFIED` / `UNSUPPORTED` (automated CLI subscription model discovery).
- **Auth/subscription restrictions:** `/v1/models` requires Console API auth (`401` unauthenticated); not documented for consumer OAuth tokens.
- **Implications for `harness`:** Do not hardcode aliases (`opus`, `sonnet`) in deterministic TOML workflows — aliases silently drift across releases and providers! Use pinned IDs (`claude-opus-5-5`, etc.) and handle model deprecation/removal (like Sonnet 4.6 Dec 17, 2026). On Claude Code subscription mode, treat model availability as static-configured + runtime-error-checked (`model_not_found` / unavailable fallback disabled).
- **Remaining unknowns:** Whether `system/init` or any undocumented/non-interactive slash command exposes entitled models per account in Claude Code.

---

### 12. System-Prompt Customization & Enforceability (A06)

- **Finding/capability:**
  - **Raw Messages API:** Full control over `system` prompt (plus mid-conversation `system` role messages on supported models). No hidden Claude Code prompt injection. **`DOCUMENTED` — strictly enforceable.**
  - **Claude Code CLI:**
    - `--system-prompt` / `--system-prompt-file`: replaces default Claude Code system prompt entirely (can be combined with `--append-system-prompt` / `--append-system-prompt-file`). Supports `__SYSTEM_PROMPT_DYNAMIC_BOUNDARY__` marker (`v2.1.275+`) to split static cached prefix from dynamic tail.
    - `--append-system-prompt` / `--append-system-prompt-file`: appends while keeping default Claude Code prompt & safety rules.
    - `--exclude-dynamic-system-prompt-sections`: moves per-user auto memory path out of system prompt into first user message for cache sharing.
    - `--system-prompt-snapshot off`: **crucial** — by default (`v2.1.265+`), Claude Code **records** the system prompt on the first request of a session and **ignores changes** on `--continue`/`--resume` until compaction! Passing `off` rebuilds it every request (at cache/preserved-thinking cost).
  - **Agent SDK:** `systemPrompt` / `system_prompt` supports: (a) minimal default (if omitted — differs from `claude -p`!), (b) `claude_code` preset (+ optional `append` and `excludeDynamicSections`), (c) custom string (or array with `SYSTEM_PROMPT_DYNAMIC_BOUNDARY` in TS only; file object in Python), plus `snapshot: false`.
  - **Context injected OUTSIDE the system prompt (even when replacing `systemPrompt`):** `CLAUDE.md` files, output styles, commit/PR `attribution` trailers, `includeGitInstructions` (part of Bash tool description!), hook `additionalContext`, available skills/subagents, task-list nudges, file-changed notes, and `@` file mention expansion. Turn these off explicitly with `settingSources: []`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`, `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1`, `CLAUDE_CODE_DISABLE_ATTACHMENTS=1`, `CLAUDE_CODE_DISABLE_FILE_MENTIONS=1` (`v2.1.299+`), `attribution: { commit: "", pr: "" }`, or `--bare` (API key only).
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/cli-reference` (section: *System prompt flags*)
  - `https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts` (all sections)
  - `https://code.claude.com/docs/en/headless` (section: *Customize the system prompt*)
  - `https://platform.claude.com/docs/en/build-with-claude/working-with-messages` (section: *System role in messages*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** System prompt recording default `>= v2.1.265`; `__SYSTEM_PROMPT_DYNAMIC_BOUNDARY__` `>= v2.1.275`; `snapshot` field TS SDK `>= v0.3.257` / Py SDK `>= v0.2.153`; `excludeDynamicSections` TS `>= v0.2.98` / Py `>= v0.1.58`; `CLAUDE_CODE_DISABLE_FILE_MENTIONS` `>= v2.1.299`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED` (API: exact; CLI/SDK: customizable with caveats on injected reminders/tool descriptions/snapshot caching).
- **Auth/subscription restrictions:** None specific beyond Section 9.
- **Implications for `harness` (A06):** Enforceability is **backend-dependent**: exact on Messages API; high-but-leaky on Claude Code unless `CLAUDE_CODE_DISABLE_*`, `attribution`, and `--system-prompt-snapshot off` are explicitly managed. Always verify with `OTEL_LOG_RAW_API_BODIES=file:<dir>` or local proxy during S08 if strict prompt determinism is needed.
- **Remaining unknowns:** Whether `--system-prompt` on subscription OAuth alters any server-side request validation or system-reminder tagging on Anthropic's servers (verify in S08).

---

### 13. Streaming & Cancellation Semantics

- **Finding/capability:**
  - **Raw Messages API (SSE):** Event sequence: `message_start` -> (`content_block_start`, `content_block_delta`*, `content_block_stop`)* -> `message_delta`+ (**cumulative** `usage`!) -> `message_stop`. Interleaved `ping` and `error` events (e.g., `overloaded_error`). May also carry `fallback` blocks on server-side fallback. Cancellation = abort HTTP connection / drop stream.
  - **Claude Code CLI (`stream-json`):** NDJSON on stdout. Requires `--verbose`; token deltas require `--include-partial-messages`. Slow-consumer drain wait up to **30 seconds** before exit.
    - **`SIGTERM`:** Exits with code **143**, terminates running Bash child process tree, runs `SessionEnd` hooks, sends no new tool calls/model requests, leaves in-progress turn unfinished (no `result` event). Resuming leaves interrupted turn as-is unless `CLAUDE_CODE_RESUME_INTERRUPTED_TURN=1`.
    - **`SIGINT`:** Ends the current turn cleanly instead of killing the process.
    - **Closing stdin (SDK mode):** Cancels any pending permission prompt immediately; closing both stdin & stdout can kill background commands/Monitor watches.
  - **Agent SDK:** `interrupt()` (TS `Query.interrupt()`, Python `ClaudeSDKClient.interrupt()`) stops the in-flight response, emits `ResultMessage` with `subtype: "error_during_execution"`, and keeps the session open for subsequent messages. Queued messages sent before `interrupt()` still reach Claude once the interrupted response ends.
- **Exact official source URLs:**
  - `https://platform.claude.com/docs/en/build-with-claude/streaming` (section: *Event types*)
  - `https://code.claude.com/docs/en/headless` (sections: *Stream responses*, *Stop a run with SIGTERM*, *Background tasks at exit*)
  - `https://code.claude.com/docs/en/agent-sdk/streaming-vs-single-mode` (section: *Interrupt Claude's response*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** `interrupt_receipt_v1` / `interrupt_cancel_queued_v1` feature-detectable via `system/init.capabilities`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** N/A.
- **Implications for `harness`:** For deterministic cancellation in Rust, prefer `SIGINT` (or SDK `interrupt` control message if confirmed stable) to get a clean end-of-turn before escalating to `SIGTERM` (expect exit 143 and no `result` record). Always keep stdout drained to prevent background work abortion. Note `message_delta.usage` on API SSE is **cumulative**, not incremental — don't double-count!
- **Remaining unknowns:** Exact stdin JSON control-message protocol for `interrupt()` when driving `claude -p --input-format stream-json` from Rust without the TS/Python SDKs (not documented on `headless.md`).

---

### 14. Subscription Rate-Limit Events, Utilization Fields & API Headers (A09)

**CRITICAL DISCOVERY — THREE DISTINCT, INCONSISTENT OFFICIAL SCHEMAS DOCUMENTED:**

1. **Python Agent SDK `RateLimitEvent` / `RateLimitInfo`** (`code.claude.com/docs/en/agent-sdk/python#ratelimitinfo`):
   ```python
   RateLimitStatus = Literal["allowed", "allowed_warning", "rejected"]
   RateLimitType = Literal[
       "five_hour", "seven_day", "seven_day_opus", "seven_day_sonnet", "overage"
   ]
   @dataclass
   class RateLimitInfo:
       status: RateLimitStatus
       resets_at: int | None = None          # Unix epoch seconds
       rate_limit_type: RateLimitType | None = None
       utilization: float | None = None      # 0.0 to 1.0 (fraction!)
       overage_status: RateLimitStatus | None = None
       overage_resets_at: int | None = None
       overage_disabled_reason: str | None = None
       raw: dict[str, Any] = field(default_factory=dict)
   ```
2. **TypeScript Agent SDK `SDKRateLimitEvent`** (`code.claude.com/docs/en/agent-sdk/typescript#sdkratelimitevent`):
   ```typescript
   type SDKRateLimitEvent = {
     type: "rate_limit_event";
     rate_limit_info: {
       status: "allowed" | "allowed_warning" | "rejected";
       resetsAt?: number;                    // camelCase!
       utilization?: number;
       errorCode?: "credits_required";       // v2.1.181+
       canUserPurchaseCredits?: boolean;     // v2.1.181+
       hasChargeableSavedPaymentMethod?: boolean; // v2.1.181+
       overageEnabled?: boolean;             // v2.1.295+, on status="allowed_warning"
     };
     uuid: UUID;
     session_id: string;
   };
   ```
   *(Notice TS omits `rateLimitType`, `overageStatus`, `overageResetsAt`, `overageDisabledReason` from its documented type snippet!)*
3. **CLI `statusline` stdin JSON `rate_limits`** (`code.claude.com/docs/en/statusline#rate-limit-usage`):
   - `rate_limits.five_hour.used_percentage` (`0` to `100` — **NOT `0.0–1.0`!**), `rate_limits.five_hour.resets_at` (Unix epoch seconds)
   - `rate_limits.seven_day.used_percentage` (`0` to `100`), `rate_limits.seven_day.resets_at`
   - `rate_limits.spend_limit.{used_percentage, resets_at, used_usd, limit_usd, period}` (Claude apps gateway only; `v2.1.251+`/`v2.1.284+`)
   - **Timing caveat:** *"appears only for claude.ai Pro, Max, and Ultra subscribers, or behind a Claude apps gateway that sets a spend limit for you. Even then, **it appears only after the first API response in the session.** Each window... may be independently absent, and Claude Code drops a window once its `resets_at` time passes."*
   - **Missing model-family buckets:** `statusline` does **not** document `seven_day_opus`, `seven_day_sonnet`, or Fable weekly windows!
4. **CLI `system/api_retry` event (`usage_limit` field, `v2.1.348+`):**
   - Present only while waiting for a usage limit reset with `CLAUDE_CODE_RETRY_WATCHDOG=1`.
   - Fields: `resets_at` (Unix seconds), optional `rate_limit_type` (e.g., `"seven_day"`).
5. **Raw Messages API HTTP Response Headers** (`platform.claude.com/docs/en/api/rate-limits#response-headers`):
   - `retry-after` (seconds; **absent on spend-cap 429!**)
   - `anthropic-ratelimit-requests-{limit,remaining,reset}` (RFC 3339 reset)
   - `anthropic-ratelimit-tokens-{limit,remaining,reset}` (rounded to nearest thousand; most restrictive limit in effect)
   - `anthropic-ratelimit-input-tokens-{limit,remaining,reset}` (cache-aware: excludes `cache_read_input_tokens`)
   - `anthropic-ratelimit-output-tokens-{limit,remaining,reset}`
   - `anthropic-priority-{input,output}-tokens-{limit,remaining,reset}` (Priority Tier only)
   - `anthropic-workspace-id`
   - Structured 429 `error.details.error_code`: `enforced_spend_limit_reached` (no `retry-after`), `ramp_limit_exceeded`. User-configured spend limit returns HTTP **400** (`invalid_request_error`), not 429!
   - **Note on unified subscription headers:** `code.claude.com/docs/en/errors` (line 857) explicitly references two header names — `anthropic-ratelimit-unified-overage-status` and `anthropic-ratelimit-unified-representative-claim` — and notes Anthropic distinguishes server throttles from plan limits by absence of unified quota headers. However, the **full `anthropic-ratelimit-unified-*` header schema is NOT publicly documented** in `platform.claude.com/docs/en/api/rate-limits`.
6. **Admin Rate Limits API (`GET /v1/organizations/rate_limits`):** API orgs only (`org:admin` / Admin API key). **Not** available for Team plan orgs, individual Console accounts, or consumer subscriptions.

- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/agent-sdk/python` (`#ratelimitevent`, `#ratelimitinfo`)
  - `https://code.claude.com/docs/en/agent-sdk/typescript` (`#sdkratelimitevent`)
  - `https://code.claude.com/docs/en/statusline` (`#rate-limit-usage`)
  - `https://code.claude.com/docs/en/headless` (`#handle-api-retries`)
  - `https://code.claude.com/docs/en/errors` (`#when-the-retry-watchdog-stops-retrying`, `#server-is-temporarily-limiting-requests`)
  - `https://platform.claude.com/docs/en/api/rate-limits` (`#response-headers`, `#reaching-your-spend-cap`, `#ramp-limits`)
  - `https://platform.claude.com/docs/en/manage-claude/rate-limits-api`
- **Date accessed:** `2026-12-21`
- **Version requirement:** `credits_required` fields `>= v2.1.181`; `overageEnabled` `>= v2.1.295`; `api_retry.usage_limit` `>= v2.1.348`; `spend_limit` `>= v2.1.251`/`v2.1.284`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED` (API headers, SDK/statusline schemas); `UNSUPPORTED` (pre-flight read-only subscription quota query endpoint/CLI flag); `INCONCLUSIVE` (exact CLI `stream-json` casing/fields for `rate_limit_event` & full unified headers — verify in S08).
- **Auth/subscription restrictions:** Subscription utilization is only observable inside an active authenticated session (and `harness` should not query undocumented internal endpoints).
- **Implications for `harness` (A09):** Refutes any assumption that exact pre-flight subscription quota is universally observable! Always store `observed_at`, `source`, `confidence`, and handle unit normalization carefully (`utilization` `0.0–1.0` vs `used_percentage` `0–100`). Do **not** assume `total_cost_usd` or token counts map linearly to subscription percentage.
- **Remaining unknowns:** Exact raw JSON line emitted by `claude -p --output-format stream-json --verbose` for `rate_limit_event` (whether `resetsAt` vs `resets_at`, whether `rate_limit_type` and `overage_*` are present, whether emitted on every turn or only on warning/reject). Whether `claude -p "/usage"` yields parseable fields (unreliable — documented as `SDKAssistantMessage` prose).

---

### 15. Reset Windows & Model-Family-Specific Limits (A12)

- **Finding/capability:**
  - **Shared account-level windows (all surfaces — `claude.ai`, Claude Code, Desktop, Duet — share the exact same pool!):**
    - **5-hour rolling session limit (`five_hour`):** Starts on the first message sent; resets in full 5 hours later. **Absent on verified Ultra accounts.** Small, capped wrap-up allowance may finish an in-progress step on Claude Code (Pro: up to 1x/week; Max: per 5h limit within weekly; counts toward weekly limit).
    - **Weekly limit (`seven_day`):** Shared across all models; resets at a **fixed day/time assigned to the account** (independent of usage or billing cycle start). Exhausting the weekly cap blocks access even after the 5-hour window resets.
  - **Model-family-specific limits:**
    - `seven_day_opus` and `seven_day_sonnet`: Explicitly present in Python SDK `RateLimitType` and `errors.md` (`"You've hit your Opus limit · resets ..."`, `"You've hit your Sonnet limit · resets ..."`). Unlike `five_hour`/`seven_day`, switching to a model outside that family restores work.
    - **Separate Fable weekly limit:** Documented on Max & Ultra plans in Help Center `12429409` and `11145838` (resets weekly; exact `rate_limit_type` string for Fable is **not** documented in Python SDK's `RateLimitType` Literal yet!).
  - **Usage counts simultaneously** against both session and weekly windows. Anthropic explicitly reserves the right to adjust usage limits dynamically to manage capacity.
  - **API rate limits (separate system):** Token-bucket RPM/ITPM/OTPM per model row (note: e.g. `Claude Opus 5.5` has its own row, while `Claude Opus 4.x` covers 4.5–4.8 sharing one pool; **ramp limits** apply per model).
- **Exact official source URLs:**
  - `https://support.claude.com/en/articles/11647753-how-do-usage-and-length-limits-work` (sections: *What are usage limits?*, *How does the five-hour limit work?*, *How do weekly limits work?*, *Can usage limits change?*)
  - `https://support.claude.com/en/articles/12429409-manage-usage-credits-for-paid-claude-plans` (section: *What are usage credits?*, *FAQ*)
  - `https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan` (section: *What happens when you hit usage limits*)
  - `https://code.claude.com/docs/en/errors` (section: *You've hit your session limit*)
  - `https://code.claude.com/docs/en/costs` (section: *When a developer asks about a limit*)
  - `https://platform.claude.com/docs/en/api/rate-limits` (section: *Limits by model and tier*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** Auto-continue at usage limit `>= v2.1.234` (interactive sessions only; max 3 continuations; not auto-started for resets >24h).
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED`
- **Auth/subscription restrictions:** N/A.
- **Implications for `harness` (A12):** **REFUTED** as a general claim. Models within one Anthropic subscription do **NOT** have independent quotas: ALL models share `five_hour` (except verified Ultra) and `seven_day` weekly pools, while Opus, Sonnet, and Fable *can additionally* have model-family weekly caps. Furthermore, `claude.ai` web/Desktop/Duet/IDE draw from the same pool. Normalize buckets as a **multi-constraint hierarchy** (shared account-level + optional model-family buckets) where effective remaining headroom is constrained by ALL applicable buckets.
- **Remaining unknowns:** Exact `rate_limit_type` identifier for Fable weekly limits in `RateLimitEvent`. Whether `seven_day_opus` / `seven_day_sonnet` are active on Pro vs Max vs Ultra in late 2026.

---

### 16. Paid Overage Controls & Silent-Spend / Silent-Switch Traps (A13)

- **Finding/capability:**
  - **Usage credits** (formerly "extra usage", `claude.ai/settings/usage`): On Pro, Max, and Ultra, users can opt in to continue past included 5h / weekly / Fable weekly limits at **standard API pricing rates**. Controls include monthly spend limit cap, prepaid balance purchase, and optional auto-reload. Note: **usage credits purchased on or after Dec 7, 2026 expire after 12 months** (non-refundable).
  - **No automatic cut-off in headless mode once usage credits are enabled on the account:** When included limits hit 100% and usage credits are enabled, requests seamlessly transition to pay-as-you-go (`"Now using credits"`). There is **no documented CLI flag** to force subscription-only refusal when the web account has usage credits toggled on.
  - **Fable silent billing in `-p` / Agent SDK:** Official verbatim quote from `model-config.md`: *"In non-interactive mode with the `-p` flag, and in an Agent SDK application that doesn't show the prompt, Claude Code never asks for consent. **When a Fable request there would bill to usage credits, Claude Code bills it without asking.**"*
  - **`[1m]` extended context entitlement check:** Sonnet 4.6 `[1m]` requires usage credits on ALL subscription plans (incl. Max & Ultra); Opus 4.6 `[1m]` requires usage credits on Pro. (Native 1M models like Opus 5.5 / Sonnet 5.5 / Haiku 5.5 / Fable 5.2 run 1M by default — check `model-config.md` for plan-specific credit rules.)
  - **Client-side budget cap (`--max-budget-usd`):** Stop-check uses **client-side cost estimates** from a bundled price table, *not* authoritative billing data. Docs explicitly warn *"Spend can pass the cap, so leave headroom"*, and restored totals from `--continue`/`--resume` don't count toward it.
  - **Silent model fallback controls:**
    - `--fallback-model` / `fallbackModel` setting (chain up to 3 models; only triggered by overload/unavailable/gateway 400-403, not rate-limit).
    - Model-unavailable automatic switch: disable with **`CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1`** (`v2.1.285+`) AND remove any `fallbackModel` chain.
    - Safety-classifier automatic fallback (cybersecurity/biology on Fable, Opus 5.5, Sonnet 5.5, Opus 5): disable automatic switching with **`switchModelsOnFlag: false`** (in `-p` / SDK without prompt UI, flagged request ends with refusal instead of switching; subagents also fail instead of switching on `v2.1.318+`!).
  - **Retry watchdog:** `CLAUDE_CODE_RETRY_WATCHDOG=1` (`v2.1.186+`) keeps retrying 429/529 indefinitely past `CLAUDE_CODE_MAX_RETRIES`, but stops on spend-limit 429, exhausted-usage-credits 429, or `x-should-retry: false` (`v2.1.311+`).
- **Exact official source URLs:**
  - `https://support.claude.com/en/articles/12429409-manage-usage-credits-for-paid-claude-plans` (sections: *How usage credits work*, *Set spend limits*, *Expiration and refunds*)
  - `https://code.claude.com/docs/en/costs` (section: *Add usage credits to your subscription*)
  - `https://code.claude.com/docs/en/model-config` (sections: *Fable and usage credits*, *Extended context*, *Fallback models*, *Ask before switching*, *Subagents switch or fail without asking*)
  - `https://code.claude.com/docs/en/cli-reference` (flag: `--max-budget-usd`, `--fallback-model`)
  - `https://code.claude.com/docs/en/env-vars` (rows: `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`, `CLAUDE_CODE_RETRY_WATCHDOG`)
  - `https://code.claude.com/docs/en/errors` (section: *When the retry watchdog stops retrying*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK` `>= v2.1.285`; subagent `switchModelsOnFlag` respect `>= v2.1.318`; retry watchdog stop cases `>= v2.1.239` / `v2.1.311`.
- **Evidence level:** E1
- **Capability state:** `DOCUMENTED` (traps & settings); `UNSUPPORTED` (CLI flag to suppress account-level usage credits overflow).
- **Auth/subscription restrictions:** Note Help Center `13189465` explicitly states Anthropic reserves the right to draw third-party tool usage from usage credits if enabled!
- **Implications for `harness` (A13):** **REFUTED** as a hard local guarantee! Provider-side budget overshoot *cannot* always be prevented locally because: (1) tokens don't map linearly to subscription %, (2) out-of-band `claude.ai`/Desktop/IDE traffic shares the same pool, (3) `--max-budget-usd` is a lagging client-side estimate, (4) in-flight requests and wrap-up allowances complete after crossing a boundary, and (5) enabled web-side usage credits overflow seamlessly without a CLI block.
- **Remaining unknowns:** Whether `rate_limit_event.rate_limit_info.overageEnabled` (`v2.1.295+`) is emitted early enough (e.g., on `allowed` or only `allowed_warning`) to abort before crossing 100%, and whether setting `monthly spend limit = $0` on `claude.ai/settings/usage` cleanly returns `credits_required` rather than charging.

---

### 17. Multiple-Account Credential Isolation (A07 & I)

- **Finding/capability:**
  - **Official mechanism:** `CLAUDE_CONFIG_DIR=<path>` (documented explicitly for work + personal accounts). Each directory isolates settings, session history, plugins, `.credentials.json` (Linux `0600`, macOS Keychain fallback), and keys macOS Keychain entries to that directory path.
  - **CRITICAL LIMITATIONS:**
    1. **Keyless Console sign-ins (`user_oauth` profiles) are NOT isolated by `CLAUDE_CONFIG_DIR`** — they live in `~/.config/anthropic` (default `ANTHROPIC_PROFILE` / `active_config`).
    2. **Breaking change (changelog):** When `CLAUDE_CONFIG_DIR` is set, `~/.claude` instructions stop loading automatically (no accidental cross-account `CLAUDE.md`/rules leak — actually good for isolation, though breaking for users expecting global rules!).
    3. **Linux storage is plaintext `0600` `.credentials.json`** — no desktop keyring daemon required (good for headless old laptop!), but no built-in encryption at rest; any process running as the same Unix UID can read every account's `CLAUDE_CONFIG_DIR`.
    4. **Concurrent session lock & network FS bugs:** Changelog documents a credentials lock during token renewal when multiple sessions share an Anthropic profile login, and notes that pre-`v2.1.318` saving `.credentials.json` on a full network FS could wipe a valid login.
    5. **Session cross-account guard:** `--allow-account-switch` (`v2.1.341+`) is off by default, meaning `claude -p --resume`/`--continue` stops with an error if the active sign-in differs from the session's original sign-in.
  - **Policy caveat on multiple accounts:** Having separate personal and work accounts is officially documented (`authentication.md#log-in-with-multiple-accounts`). However, **Consumer Terms** prohibit sharing accounts with others, and **AUP (Dec 8, 2026)** prohibits *"Coordinate malicious activity across multiple accounts, or create multiple accounts, to avoid detection, circumvent product guardrails..."* — so `harness` must **never** implement automatic multi-account rotation/pooling to evade rate limits!
- **Exact official source URLs:**
  - `https://code.claude.com/docs/en/authentication` (sections: *Log in with multiple accounts*, *Credential management*, *Anthropic profiles and federation credentials*)
  - `https://code.claude.com/docs/en/env-vars` (row: `CLAUDE_CONFIG_DIR`)
  - `https://code.claude.com/docs/en/cli-reference` (flag: `--allow-account-switch`)
  - `https://code.claude.com/docs/en/troubleshoot-install` (section: *Login fails on a network home directory*)
  - `https://code.claude.com/docs/en/changelog` (entries: breaking `CLAUDE_CONFIG_DIR`, credentials lock fixes)
  - `https://www.anthropic.com/legal/aup` (eff. `Dec 8, 2026`, *Do Not Abuse Our Platform*)
- **Date accessed:** `2026-12-21`
- **Version requirement:** Full-disk protection fix `>= v2.1.318`; `--allow-account-switch` `>= v2.1.341`.
- **Evidence level:** E1
- **Capability state:** `CONDITIONAL` (works for `claude.ai` logins & API keys; `UNSUPPORTED` for multiple keyless Console profiles via `CLAUDE_CONFIG_DIR` alone; concurrency on two *different* `CLAUDE_CONFIG_DIR`s needs live confirmation in S07).
- **Auth/subscription restrictions:** Explicit user authorization required before switching accounts (Scenario H); no rate-limit-evasion rotation.
- **Implications for `harness` (A07):** On a headless Linux laptop, `harness` should give each account its own `CLAUDE_CONFIG_DIR` (ideally isolated further by separate OS user / bubblewrap / mount namespace if hard isolation is desired, since `0600` under one UID only protects against other UIDs). Never read `.credentials.json` directly. Treat `ANTHROPIC_CONFIG` / `~/.config/anthropic` profiles as non-isolated unless overridden per-process (`XDG_CONFIG_HOME` — **unverified**, do not assume without testing in S07!).
- **Remaining unknowns:** Whether `XDG_CONFIG_HOME` isolates `~/.config/anthropic` keyless Console profiles. Whether running two concurrent `claude -p` processes with two distinct `CLAUDE_CONFIG_DIR`s has any hidden shared state (e.g., `~/.claude.json` global config or lock files).

---

## Critical Quota Scenarios Classification (Anthropic / Claude)

*(Reminder: Never assume tokens map linearly to subscription percentages.)*

| Scenario | Classification | Why (Grounded in E1 Evidence) |
|---|---|---|
| **B:** Do not use Opus when its applicable remaining quota is below 50%, unless explicitly approved. | **`BEST-EFFORT`** *(+ `REQUIRES EXPERIMENT`)* | Subscription utilization is reactive only — `statusline` emits **nothing** before the first API response in a session, and there is no documented standalone pre-flight quota endpoint. Furthermore, Opus is constrained by **multiple** windows simultaneously (`five_hour` on Pro/Max, `seven_day` shared, and potentially `seven_day_opus`), and TS SDK docs omit `rateLimitType`. Can enforce only from a *cached* recent observation (which may be stale due to web/Desktop/IDE usage). |
| **D:** Never silently consume paid API credits / extra usage overages. | **`BEST-EFFORT`** *(admission-time for env vars; `UNSUPPORTED` for account-side usage credits)* | Harness *can* strictly scrub `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_USE_*`, profiles, refuse `--bare`, reject `[1m]` variants, and block Fable in `-p` (which **silently bills usage credits without asking**). However, **no CLI flag disables web-side usage credits** if enabled on `claude.ai/settings/usage`, and `support 13189465` reserves the right to bill third-party tools from usage credits! `overageEnabled` only appears on `allowed_warning` (`v2.1.295+`). |
| **E:** Block premium model when required quota is unknown or stale. | **`ENFORCEABLE AT ADMISSION TIME`** | Local fail-closed admission control inside `harness`: because `harness` decides whether to launch the subprocess/request, if no fresh authoritative quota observation exists (e.g., cold start with no cached `RateLimitInfo` within TTL), `harness` can strictly block Opus/Fable and require explicit override. (Note: on a cold start, this will block by default until observed!) |
| **F:** Pause execution until provider-reported reset time. | **`ENFORCEABLE AT ADMISSION TIME`** | Structured reset timestamps exist (`resets_at`/`resetsAt` Unix seconds on `RateLimitEvent`/`statusline`/`api_retry.usage_limit`, RFC 3339 `anthropic-ratelimit-*-reset` & `retry-after` on API). **Caveats:** API spend-cap 429 carries **no** `retry-after`; Claude Code's built-in `autoContinueAtUsageLimit` only works in interactive sessions (not `-p`) and skips resets >24h. Harness must implement its own persistent pause/resume scheduler. |
| **G:** Prevent concurrent workflows from oversubscribing local budgets. | **`BEST-EFFORT`** | Harness can enforce local concurrency caps and API-dollar reservation budgets, **but** cannot strictly bound subscription % consumption because (1) tokens do not map linearly to %, (2) out-of-band `claude.ai`/Desktop/IDE/Duet sessions share the exact same pool, (3) `total_cost_usd` is a client-side estimate, and (4) in-flight subagents/turns can overshoot. |
| **H:** Require explicit authorization before switching models/accounts/billing modes. | **`ENFORCEABLE AT ADMISSION TIME`** *(with hardening; `REQUIRES EXPERIMENT` for edge cases)* | Harness controls `--model` (use pinned IDs, not aliases), strips billing env vars, omits `--fallback-model`, sets `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1` (`v2.1.285+`), sets `switchModelsOnFlag: false` (so `-p` and subagents `v2.1.318+` fail instead of switching), pins `CLAUDE_CONFIG_DIR`, and omits `--allow-account-switch` (`v2.1.341+`). Verify in S08 that no server-side fallback or expired-login credential fallback bypasses these. |
| **I:** Prevent cross-account/workspace credential/artifact access. | **`ENFORCEABLE AT ADMISSION TIME`** *(for `claude.ai`/API via `CLAUDE_CONFIG_DIR` + OS isolation)* / **`NOT SUPPORTED`** *(for keyless Console profiles via `CLAUDE_CONFIG_DIR` alone)* | Separate `CLAUDE_CONFIG_DIR` isolates `claude.ai` `.credentials.json`, settings, history, and plugins (and stops loading `~/.claude` instructions). **However:** plaintext `0600` files under one Linux UID need OS-user/container/namespace sandboxing for hard isolation against compromised child tools, and keyless Console `user_oauth` profiles live in `~/.config/anthropic` (not isolated by `CLAUDE_CONFIG_DIR`). |

---

## Repo Assumptions Impact Summary (Do Not Edit `docs/assumptions.md` Yet)

| ID | Current Status | Recommended Direction After R01/R02 Review | Key Evidence |
|---|---|---|---|
| **A05** | Unverified (restricted) | **Scoped / Restricted** (open legal question) | Direct OAuth/proxying/Agent SDK login prohibited (AUP Dec 8 2026, Consumer Terms Oct 8 2025, `agent-sdk/overview`). Unmodified `claude` binary carve-out in `legal-and-compliance` conflicts with `support 13189465` open-source/usage-credit wording & future `--bare` default. |
| **A06** | Unverified (backend-dependent) | **Scoped** | API `system` exact; Claude Code `--system-prompt` customizable but leaks CLAUDE.md, git instructions, attribution, reminders, and snapshot caching unless explicitly disabled. |
| **A07** | Unverified | **Scoped** | Linux headless needs no desktop keyring (`0600` plaintext `.credentials.json`), **but** is unencrypted at rest and keyless Console profiles bypass `CLAUDE_CONFIG_DIR`. |
| **A09** | Unverified (not universally true) | **Scoped / Refuted as universal** | No standalone pre-flight subscription quota API/CLI. Reactive only; 3 diverging schemas; `statusline` empty until after first response. |
| **A12** | Unverified (likely false generally) | **Refuted** | All models share `five_hour` (except verified Ultra) & `seven_day` across all surfaces; Opus/Sonnet/Fable add separate weekly caps. |
| **A13** | Unverified (false as hard guarantee) | **Refuted** | Out-of-band usage, non-linear % metering, client-side cost estimates, Fable `-p` auto-billing, and web-side usage credits prevent a hard local guarantee. |

---

## Proposed Verification Checks / Executable Spike Inputs (S07 & S08)

*Run only by the project owner with their own authorized account(s); never commit tokens, emails, org UUIDs, or session IDs.*

### S07 — Authentication, Storage & Multi-Account Isolation (Headless Linux)
1. **Binary & auth status baseline:** Record `claude --version` and redacted JSON keys/types of `CLAUDE_CONFIG_DIR=<dirA> claude auth status` (verify exact keys beyond `authMethod`, `configDirectory`, `loginExpiresAt`).
2. **Headless SSH login flow:** Test `CLAUDE_CONFIG_DIR=<dirA> claude auth login` over SSH with no display/keyring; confirm `.credentials.json` permissions (`0600`), absence of desktop-keyring errors, and renewal behavior.
3. **Concurrent dual-account isolation:** Run two concurrent minimal `claude -p --output-format json` checks with distinct `CLAUDE_CONFIG_DIR=<dirA>` and `<dirB>` (e.g., personal + work, or test API key + subscription — **do not rotate to evade limits**). Verify no lock errors, no cross-contamination of `~/.claude.json` or session transcripts, and that `--resume` across mismatched accounts fails without `--allow-account-switch`.
4. **Env-var precedence & scrubbing test:** Verify an allowlisted env with `ANTHROPIC_API_KEY` stripped selects `authMethod: "claude.ai"`, and verify `--bare` with only subscription auth fails cleanly instead of falling back.
5. **Keyless Console profile isolation check (optional):** Confirm whether `XDG_CONFIG_HOME` redirects `~/.config/anthropic` (currently unverified).
6. **Memory/CPU footprint check:** Measure idle/peak RSS and startup latency of `claude -p` vs raw HTTP API call on the target headless Linux laptop.

### S08 — Model Discovery, Rate-Limit Schemas, Fallback & Policy Clarifications
1. **Exact `stream-json` `rate_limit_event` capture:** Run `claude -p "<minimal prompt>" --output-format stream-json --verbose --include-partial-messages` and record **verbatim redacted JSON** for `system/init`, `rate_limit_event` (verify snake_case vs camelCase, presence of `rate_limit_type`, `utilization` scale `0–1` vs `0–100`, `overageEnabled`, and whether emitted on `status: "allowed"` or only warning/reject!), and `result`.
2. **Statusline `rate_limits` comparison:** Configure a temporary throwaway statusline script logging redacted `.rate_limits` JSON on turn 1 vs turn 2; confirm absence before first API response and presence/absence of `seven_day_opus`, `seven_day_sonnet`, and Fable keys.
3. **System-prompt leak audit:** Run `claude -p` with `--system-prompt "X"`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`, `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1`, `CLAUDE_CODE_DISABLE_ATTACHMENTS=1`, `--system-prompt-snapshot off`, and inspect logged request body (`OTEL_LOG_RAW_API_BODIES=file:<scratch>`) to confirm what `<system-reminder>` blocks or tool descriptions still appear.
4. **Fallback-suppression check:** Confirm `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1` + `switchModelsOnFlag: false` + omitted `--fallback-model` fails loudly on unavailable/flagged models without switching (and check `claude -p` behavior with subagents).
5. **Fable / `[1m]` & usage-credits guard check:** On an account with usage credits **disabled** (spend cap `$0`), verify exact error payload / `errorCode: "credits_required"` when hitting a limit or requesting `[1m]`/`fable` in `-p` mode.
6. **Policy confirmation (non-technical blocker):** Before freezing V1 architecture or advertising Claude subscription support in a public open-source release, submit written inquiry to Anthropic (`contact-sales` / developer support) asking specifically:
   - *Does an open-source, single-user, self-hosted Rust CLI that invokes an unmodified user-installed `claude -p` binary (without reading/storing/proxying tokens, modifying auth, or rotating accounts to evade limits) violate Consumer Terms Sec. 3, AUP (Dec 8, 2026), or Agent SDK policy?*
   - *Will such invocations draw from included subscription limits or be diverted to usage credits under Help Center `13189465`?*
   - *When `--bare` becomes the default for `claude -p`, will an opt-out preserve subscription OAuth support?*
7. **Live pricing & Ultra verification:** Fetch `https://claude.com/pricing` directly to confirm exact Pro/Max/Ultra pricing and bundled API credit figures (this session verified Max `$100/mo` directly on `support.claude.com`, while Ultra `$200/mo` came via search summary).

---

## Primary Sources Accessed (`2026-12-21`)

All URLs below returned HTTP `200` and were inspected directly in this session unless explicitly noted:

- `https://code.claude.com/docs/en/legal-and-compliance.md`
- `https://code.claude.com/docs/en/authentication.md`
- `https://code.claude.com/docs/en/headless.md`
- `https://code.claude.com/docs/en/cli-reference.md`
- `https://code.claude.com/docs/en/env-vars.md`
- `https://code.claude.com/docs/en/model-config.md`
- `https://code.claude.com/docs/en/costs.md`
- `https://code.claude.com/docs/en/errors.md`
- `https://code.claude.com/docs/en/interactive-mode.md`
- `https://code.claude.com/docs/en/statusline.md`
- `https://code.claude.com/docs/en/troubleshoot-install.md` (via `.well-known/search`)
- `https://code.claude.com/docs/en/feature-availability` (via `.well-known/search`)
- `https://code.claude.com/docs/en/changelog.md`
- `https://code.claude.com/docs/en/agent-sdk/overview.md`
- `https://code.claude.com/docs/en/agent-sdk/quickstart.md`
- `https://code.claude.com/docs/en/agent-sdk/python.md`
- `https://code.claude.com/docs/en/agent-sdk/typescript.md`
- `https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts.md`
- `https://code.claude.com/docs/en/agent-sdk/cost-tracking.md`
- `https://code.claude.com/docs/en/agent-sdk/streaming-vs-single-mode.md`
- `https://platform.claude.com/docs/en/api/overview.md`
- `https://platform.claude.com/docs/en/api/models/list.md`
- `https://platform.claude.com/docs/en/api/rate-limits.md`
- `https://platform.claude.com/docs/en/manage-claude/rate-limits-api.md`
- `https://platform.claude.com/docs/en/manage-claude/authentication.md`
- `https://platform.claude.com/docs/en/manage-claude/oauth-apps/overview.md`
- `https://platform.claude.com/docs/en/manage-claude/oauth-apps/sign-in-with-claude.md`
- `https://platform.claude.com/docs/en/manage-claude/oauth-apps/linked-billing.md` *(note: `.../linked-billing/overview.md` returned `404`)*
- `https://platform.claude.com/docs/en/models/overview.md`
- `https://platform.claude.com/docs/en/about-claude/models/model-ids-and-versions.md`
- `https://platform.claude.com/docs/en/build-with-claude/working-with-messages.md`
- `https://platform.claude.com/docs/en/build-with-claude/streaming.md`
- `https://support.claude.com/en/articles/13189465-log-in-to-your-claude-account` (updated this week)
- `https://support.claude.com/en/articles/12429409-manage-usage-credits-for-paid-claude-plans` (dated Nov 10, 2026)
- `https://support.claude.com/en/articles/11647753-how-do-usage-and-length-limits-work` (updated this week)
- `https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan` (updated this week)
- `https://support.claude.com/en/articles/11049741-what-is-the-max-plan` (updated this week)
- `https://support.claude.com/en/articles/11845131-use-claude-code-with-your-team-or-enterprise-plan` (updated >2 weeks ago)
- `https://www.anthropic.com/legal/consumer-terms` (eff. Oct 8, 2025)
- `https://www.anthropic.com/legal/commercial-terms` (eff. Jun 17, 2025)
- `https://www.anthropic.com/legal/aup` (eff. Dec 8, 2026)
- `https://www.anthropic.com/legal/linked-billing-terms` (eff. Nov 10, 2026)
- `https://raw.githubusercontent.com/anthropics/claude-code/main/README.md`
