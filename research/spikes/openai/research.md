# OpenAI Provider Research — R01 / R02 Feasibility (Phase 0)

- **Date:** 2026-12-21
- **Track:** R01 (Provider Authentication & Entitlements), R02 (Model Discovery & Quota Observability)
- **Worker:** Worker A — OpenAI Researcher (`openai-researcher`)
- **Mode:** Documentation-only research (no OAuth logins, no inference calls, no credential extraction, no undocumented endpoints, no package installs).
- **Evidence Ceiling:** `E1` (Verified from official documentation). No `E2`/`E3` claims are made in this document.
- **Repository Scope Note:** Written exclusively to `research/spikes/openai/research.md`. `docs/assumptions.md`, `research/R01-*.md`, and `research/R02-*.md` are intentionally untouched pending coordinator review.

> **Key Date & Catalog Note:** All documentation pages below were fetched directly on `2026-12-21`. OpenAI's live documentation as of December 2026 documents the **GPT-6 / GPT-6.1 / GPT-6.2 / GPT-6.3** model family (`gpt-6.3-astra`, `gpt-6.2-astra`, `gpt-6-astra`, `gpt-6.2-sol`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6-luna`). Notice that "Astra", "Sol", and "Luna" are **real, officially documented model families** as of December 2026 (not user placeholders), though exact per-account availability MUST be discovered dynamically via `GET /v1/models` rather than hard-coded.

---

## Legend

- **Evidence Levels**
  - `E0` — Unverified assumption / inference / hypothesis not directly stated in official docs.
  - `E1` — Verified directly from primary official documentation fetched on `2026-12-21`.
  - *(No `E2` or `E3` claimed in this research-only session.)*
- **Capability States**
  - `DOCUMENTED` — Explicitly documented and supported as described.
  - `CONDITIONAL` — Supported only under specific prerequisites, plans, flags, or rollout gates.
  - `RESTRICTED` — Subject to explicit technical, policy, legal, or distribution constraints.
  - `UNVERIFIED` — Not explicitly confirmed or refuted by official docs; requires spike verification.
  - `UNSUPPORTED` — Explicitly prohibited or unavailable in official docs.
  - `INCONCLUSIVE` — Official docs conflict, omit key details, or leave runtime behavior ambiguous.

---

## 1. Executive Summary

OpenAI provides **two distinct, officially documented subscription-backed execution pathways** relevant to `bifrost`:

1. **Native Sign in with ChatGPT (`siwc`) for open-source / locally hosted apps** (`client_id=dynamic_agent_client` dynamic registration + OAuth 2.0 Auth Code + PKCE + `chatgpt.tokens.use.direct` scope) calling **`POST https://api.openai.com/v1/responses`** directly over HTTP/SSE.
   - **Major win:** First-class, secret-free, officially sanctioned OSS path for direct model inference with subscription plans, account-specific model discovery (`GET https://api.openai.com/v1/models`), and multi-account registration separation.
   - **Major limitations:** Preview constraints forbid `store: true`, `stream: false`, `background`, `max_output_tokens`, `max_tool_calls`, `temperature`, `top_p`, `previous_response_id` (HTTP), `role: "system"` message items (must use `instructions` or developer messages), `tool_search`, `programmatic_tool_calling`, hosted MCP/connectors, audio/video input, and file upload APIs. **No native OAuth quota/rate-limit read endpoint is documented.** Server-side `POST /responses/{id}/cancel` requires `background: true`, which is forbidden here.
2. **Codex App Server (`codex app-server`)** — bidirectional JSON-RPC 2.0 (JSONL over `stdio`, or experimental WebSocket / Unix socket) managing full agent threads, turns, local shell/MCP tools, approvals, streaming deltas, `turn/interrupt`, and ChatGPT quota RPCs (`account/rateLimits/read`, `account/rateLimits/updated`, `account/usage/read`).
   - **Major caveat:** `siwc/token-sharing-open-source/codex-app-server.md` documents launching `codex app-server` with a custom `model_provider="openai_chatgpt_plan"` (`env_key="ACCESS_TOKEN"`, `requires_openai_auth=false`, `supports_websockets=false`). Under that setup, `model/list` may return a **bundled client catalog** (not an entitlement check), and token renewal requires restarting `codex app-server` and calling `thread/resume`. Moreover, official docs recommend migrating local/OSS apps off Codex's built-in managed auth to SIWC, and **explicitly state app-server auth has never been permitted for commercial or hosted services**.

**Critical Legal / Policy Blocker for Multi-Account Design:**
Section 3.1 of the **Sign in with ChatGPT Terms** (effective November 4, 2026) explicitly prohibits enabling or encouraging:
> *"Creating multiple accounts, splitting usage, rotating accounts, or otherwise bypassing usage limits."*

Single-user management of separate legitimate accounts/workspaces with **explicit user selection** is documented (`profiles-and-sessions.md`), **but automatic quota-driven account rotation or usage splitting across accounts is prohibited by contract.**

---

## 2. Explicit Architectural Distinctions

### 2.1 Direct Model Inference vs. Codex-Managed Agent Execution

| Dimension | Direct SIWC Responses API (`POST /v1/responses`) | Codex App Server (`codex app-server`) |
|---|---|---|
| **Control boundary** | `bifrost` owns prompt assembly, context history (`input`), tool execution loop, retries, and state. | Codex owns agent loop, thread persistence, shell/MCP execution, subagents, approvals, and rollout files. |
| **Protocol** | HTTPS + SSE streaming (`store: false`, `stream: true`). | Bidirectional JSON-RPC 2.0 (omits `"jsonrpc":"2.0"` on wire) over `stdio` JSONL (default), Unix socket, or experimental WebSocket. |
| **Model discovery** | `GET https://api.openai.com/v1/models` returns account-specific catalog (`models[]`, `visibility == "list"`, `slug`, `display_name`). | `model/list` RPC — documented as potentially returning a **bundled/cached client catalog**, not a live entitlement check (especially with `openai_chatgpt_plan` provider). |
| **Tool calling** | Model emits function/custom tool calls; `bifrost` executes locally. Hosted tools (file search, Code Interpreter, image gen, hosted MCP, `tool_search`) are unsupported on SIWC route. | Codex runs local shell, MCP tools, and child agents internally; also supports experimental `dynamicTools` on `thread/start` and `toolOutput` on `turn/start`. |
| **Cancellation** | Client-side HTTP stream abort only (`POST /responses/{id}/cancel` requires `background: true`, forbidden by SIWC). | Explicit `turn/interrupt` RPC; turn finishes with `status: "interrupted"`. |
| **Conversation persistence** | Stateless over HTTP (`store: false`, no `previous_response_id`). | Local thread history & `thread/resume` still work even with `store: false`. |
| **Token refresh** | In-process refresh via `grant_type=refresh_token` serialized across processes. | Managed mode auto-refreshes; SIWC `env_key` mode requires killing/restarting `codex app-server` with new `ACCESS_TOKEN` and calling `thread/resume`; experimental `chatgptAuthTokens` mode uses server-initiated `account/chatgptAuthTokens/refresh` (~10s timeout). |
| **Quota visibility** | **None documented** prior to hitting `429 subscription_sharing_usage_limit_exceeded` (or SSE `response.failed`). | `account/rateLimits/read`, `account/rateLimits/updated`, `account/usage/read`, `account/rateLimitResetCredit/consume` (requires Codex-service-backed auth; behavior under SIWC `env_key` mode is **unverified**). |
| **Bifrost fit** | Best fit for deterministic, user-programmed TOML workflows needing strict control over context/tools/routing. | Alternative execution backend when delegating a full sandboxed coding sub-task to Codex, or as a read-only quota-probing surface (if permitted and verified in S04). |

### 2.2 Subscription Entitlement vs. API Billing (and ChatGPT Credits)

| Billing Path | Auth Credential | Endpoint / Surface | Pricing & Pool | Silent Fallback Risk |
|---|---|---|---|---|
| **ChatGPT Subscription Included Usage** | SIWC OAuth access token (`chatgpt.tokens.use.direct`) or Codex `chatgpt` login | `POST https://api.openai.com/v1/responses` (SIWC) or Codex `chatgpt` mode | Draws from shared ChatGPT plan allowance (5h + weekly on Plus/Business Standard; weekly-only on Pro). | OpenAI states it does **not** silently switch billing paths on error. |
| **ChatGPT Overage Credits** (same subscription!) | Same SIWC OAuth token / Codex `chatgpt` login | Same endpoints | Personal plans: off by default; enabled globally in `Settings > Usage` **AND** requires app weekly cap = `100%`. Business: governed by workspace credit balance/admin permission. Automatic credit purchase is a separate setting. | **Real risk if user enabled credit use + 100% app limit + auto-purchase in ChatGPT Settings!** Client has no documented API to inspect those ChatGPT Settings toggles. |
| **Platform API Billing** | `OPENAI_API_KEY` (`sk-...`) | OpenAI Platform API / Codex `apiKey` mode | Separate per-token USD API pricing (`developers.openai.com/api/docs/pricing`). No ChatGPT cloud features. | Prevented locally if `bifrost` strictly isolates credentials and never falls back to `OPENAI_API_KEY` without explicit authorization. |
| **Enterprise Codex Access Token** | `CODEX_ACCESS_TOKEN` | Codex CLI (`--with-access-token`) | ChatGPT Enterprise workspace-managed entitlements/controls. | Separate from Platform API keys and OSS SIWC flow. |

### 2.3 Application-Specific Limits vs. Account-Wide Limits

| Limit Scope | Where Configured | What It Governs | Observable via Official API? |
|---|---|---|---|
| **Account-wide 5-hour window** | OpenAI plan (Plus, Business Standard; **not** Pro) | Shared across **all** ChatGPT, Codex, Excel add-in, and SIWC apps (private & OSS). No app gets a separate 5h pool. | In Codex `account/rateLimits/read` (as `primary`/`secondary` window); **not** documented for native SIWC OAuth. |
| **Account-wide weekly window** | OpenAI plan (Plus, Pro, Business) | Shared across ChatGPT, Codex, and SIWC apps. | In Codex `account/rateLimits/read` (exact `limitId` mapping unverified); **not** documented for native SIWC OAuth. |
| **App-specific weekly percentage cap** | User-configured in `ChatGPT Settings > Usage > App limits` (10%–100% slider; Business admin can also cap "Usage in other services" 0%–100%) | Caps how much of the **overall weekly plan allowance** a given registered `client_id` can consume. **Cap, not a reserved pool.** Setting `< 100%` also blocks ChatGPT credit overage for that app. | **Not exposed** in documented SIWC error/response payloads. When hit, returns `429 subscription_sharing_usage_limit_exceeded` — docs explicitly warn: *"Do not assume the entire plan is empty or infer a reset time from this code alone; an app-specific limit can also apply."* |
| **Host attribution (`ext_agent_host_id`)** | Client-generated per runtime host | Associates plan usage with a specific machine/host separately from `client_id`. Multiple hosts share one `client_id`'s limits. | Not yet active for transferred VM sessions (`self-hosted-vms.md`). |
| **Codex-internal metered buckets (`limitId`)** | Server-side Codex backend (`codex`, `codex_other`, etc.) | Per-bucket `usedPercent`, `windowDurationMins`, `resetsAt`. | Exposed in Codex `account/rateLimits/read` & `account/rateLimits/updated`. |

---

## 3. Detailed Research Findings (Scope Items 1–16)

Each finding below includes all required provenance fields. All dates accessed: `2026-12-21`.

### 3.1 Official Sign in with ChatGPT (`siwc`) for Open-Source & Locally Hosted Apps (Scope #1)

- **Finding / Capability:** OpenAI officially supports ChatGPT plan usage via Sign in with ChatGPT for open-source and locally hosted apps. Unlike commercial partner integrations (which require waitlist approval and a dashboard `oaiapp_` client ID), ChatGPT plan usage is available to all open-source partners and selected private clients via dynamic client registration — no client secret and no partner API key required. Requests access eligible Responses API calls without exposing ChatGPT chat history or memories.
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc.md`
  - `https://developers.openai.com/siwc/quickstart.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source.md`
- **Relevant Document Sections:** `Quickstart → Choose an integration`; `Overview → Introduction`, `A client vs. an agent host`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A (public preview feature; OpenAI labels limitations as "Preview limitations").
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (preview)
- **Auth / Subscription Restrictions:** Plan usage requires an eligible ChatGPT plan (Help Center / `learn.chatgpt.com/docs/sign-in-with-chatgpt.md` list Go, Plus, Pro, Business; `quickstart.md` highlights Plus and Pro; workspace admin controls govern Business/Enterprise). Paid or remotely hosted commercial apps must apply via the interest form.
- **Implications for `bifrost`:** Directly validates `bifrost`'s subscription-first strategy for OpenAI. `bifrost` should treat SIWC OSS dynamic registration as the primary auth integration path rather than copying Codex's internal login flow or scraping cookies.
- **Remaining Unknowns:** Whether preview rollout gates block specific accounts/regions/workspaces (`403 subscription_sharing_user_not_eligible` or direct-admission `403`). Exact plan eligibility matrix for Go/Business/Enterprise on the OSS dynamic-client path specifically (some SIWC pages say "Plus and Pro" while user-facing docs add Go/Business).

---

### 3.2 OAuth Registration, PKCE, Token Exchange, Scopes, and Refresh Lifecycle (Scope #2)

- **Finding / Capability:** Standard OAuth 2.0 Authorization Code + PKCE (`S256`) + OIDC (`RS256` ID token) flow using dynamic client registration:
  - **Public OIDC Discovery (`https://auth.openai.com/.well-known/openid-configuration`, fetched live `2026-12-21`):**
    - `issuer`: `https://auth.openai.com`
    - `authorization_endpoint`: `https://auth.openai.com/api/accounts/authorize`
    - `token_endpoint`: `https://auth.openai.com/api/accounts/oauth/token`
    - `revocation_endpoint`: `https://auth.openai.com/api/accounts/oauth/revoke`
    - `jwks_uri`: `https://auth.openai.com/.well-known/jwks.json`
    - `userinfo_endpoint`: `https://auth.openai.com/api/accounts/oauth/userinfo`
    - `code_challenge_methods_supported`: `["S256"]`
    - `grant_types_supported`: `["authorization_code", "refresh_token"]` (no `device_code` grant advertised)
    - `token_endpoint_auth_methods_supported`: `["client_secret_basic", "client_secret_post", "none"]`
    - `id_token_signing_alg_values_supported`: `["RS256"]`
    - `scopes_supported`: `["openid", "profile", "email", "offline_access"]` *(note: SIWC plan-usage scopes are documented separately below, not listed in discovery)*
  - **Initial Registration:** Send `client_id=dynamic_agent_client`, `agent_name_hint` (app's real name, consistent across installs; omit on reauth), `ext_agent_host_id` (required opaque host ID: prefer RFC 9278 `urn:ietf:params:oauth:jwk-thumbprint:…`, also accepts `urn:uuid:…` UUIDv4 or `did:key:<key>`), `response_type=code`, `redirect_uri` (HTTP loopback on `127.0.0.1` ONLY — e.g. `http://127.0.0.1:1455/auth/callback`; port may vary on subsequent sign-ins, scheme/host/path must match; do NOT substitute `localhost`), `scope=openid profile email offline_access resource.invoke chatgpt.tokens.use.direct`, `resource=https://api.openai.com/v1`, fresh `state`, `nonce`, `code_challenge_method=S256`, `code_challenge`.
  - **Callback & Exchange:** New registration callback returns `code`, `state`, and issued `client_id` (e.g. `oaiapp_…`) — persist the issued `client_id` (never save `dynamic_agent_client`). POST form-encoded `authorization_code` grant to `/api/accounts/oauth/token` with issued `client_id`, `code`, `code_verifier`, exact same `redirect_uri`, and `resource`. No client secret required.
  - **ID Token Validation:** Verify signature against `jwks_uri`, check `iss`, `aud` == issued `client_id`, `exp`, and `nonce`. Use `sub` as account identity (note: email and `sub` are **not** workspace identifiers — keep `(client_id, sub)` paired). Confirm granted `scope` in token response contains `chatgpt.tokens.use.direct` before inference.
  - **Access-Token Claims:** `sub`, `aud` (`https://api.openai.com/v1`), `client_id`, `scope`, `https://api.openai.com/auth` (contains opaque `per_user_salt` and `encrypted_auth_metadata`), `iss`, `iat`, `exp`, `jti`, `nbf`.
  - **Token Lifetimes:** Access token `expires_in: 3600` (1 hour). Refresh token valid for **30 days**; **rotating** — every successful refresh issues a replacement refresh token with a fresh 30-day lifetime and no fixed cap on successive renewals. Token response also includes `earliest_refresh_at`.
  - **Refresh:** POST form-encoded `grant_type=refresh_token`, issued `client_id`, saved `refresh_token`, and `resource=https://api.openai.com/v1` to `/api/accounts/oauth/token`. Omit `scope` to retain grant. **Must serialize refreshes per session** so concurrent processes do not race a rotating refresh token.
  - **Revocation / Sign-out:** POST form-encoded `token=<REFRESH_TOKEN>`, `token_type_hint=refresh_token`, issued `client_id` to `revocation_endpoint` (`/api/accounts/oauth/revoke`). Empty HTTP `200` indicates success. Note: OpenAI does **not** send disconnect notifications for OSS clients (back-channel logout in `account-security-notification.md` requires a public HTTPS endpoint and registered `oaiapp_` client config in Platform dashboard).
  - **Re-consent when plan scope declined:** Repeat OAuth with saved `client_id` and full scope set including `chatgpt.tokens.use.direct`, using `prompt=consent` (`force_reconsent=true` only after OpenAI confirms deployment for the integration).
- **Exact Official Source URLs:**
  - `https://auth.openai.com/.well-known/openid-configuration`
  - `https://developers.openai.com/siwc/token-sharing-open-source.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/token-reference.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
  - `https://developers.openai.com/siwc/account-security-notification.md`
- **Relevant Document Sections:** `sign-in.md §1–5`; `token-reference.md → Token response and refresh tokens`, `Token lifetimes`, `Access-token claims`; `profiles-and-sessions.md → Refreshing tokens`, `End the renewable session`; `errors-and-recovery.md → Refresh errors`, `Disconnection`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** RFC 9278 (optional JWK thumbprint host ID) / RFC 9562 (UUIDv4 host ID).
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED`
- **Auth / Subscription Restrictions:** Refresh errors `invalid_grant`, `invalid_refresh_token`, `token_expired`, `refresh_token_expired`, `refresh_token_invalidated`, `refresh_token_reused` require clearing tokens and re-authenticating with saved issued `client_id`. `invalid_client` indicates broken client config.
- **Implications for `bifrost`:** Requires file/process lock (e.g., `flock` or SQLite transaction lock) around per-account refresh token rotation, atomic `0600` credential writes, strict `127.0.0.1` loopback binding, and persistent `ext_agent_host_id` distinct per host.
- **Remaining Unknowns:** Exact semantics/type/units of `earliest_refresh_at` (mentioned in `token-reference.md` without field type/example). Exact grace period (if any) on concurrent rotating refresh token submission. Whether `userinfo_endpoint` works with `aud=https://api.openai.com/v1` access tokens. Whether `dynamic_agent_client` enforces rate limits on registrations.

---

### 3.3 Account-Specific Model Discovery (Scope #3)

- **Finding / Capability:**
  - **SIWC Native Path:** Query `GET https://api.openai.com/v1/models` with `Authorization: Bearer $ACCESS_TOKEN`. Response contains a `models` array; official example filters by `select(.visibility == "list")` and extracts `{slug, display_name}` while preserving server order. Pass `slug` as `model` in `POST /v1/responses`. Docs note: *"Refresh these choices when the user switches ChatGPT accounts. If you use Codex app-server, its `model/list` RPC may use a bundled or cached catalog. Use the request above when your UI needs current account-specific model choices."*
  - **Codex App Server Path:** `model/list` RPC returns `{ data: [{ id, model, displayName, hidden, defaultReasoningEffort, supportedReasoningEfforts[], inputModalities[], supportsPersonality, isDefault, upgrade?, upgradeInfo? }], nextCursor }`. With the SIWC `openai_chatgpt_plan` provider config, OpenAI explicitly warns `model/list` *"can return a bundled client catalog. Treat it as a catalog, not an entitlement check; a successfully completed inference turn verifies access to the selected model for that request."*
  - **Officially Documented Model Slugs (as of `2026-12-21`):**
    - `gpt-6.3-astra` — flagship coding/design/reasoning (default Codex context: 272,000 tokens; Plus/Pro/Business/Enterprise/Edu)
    - `gpt-6.2-astra` — earlier Astra (272,000 tokens)
    - `gpt-6-astra` — earlier Astra
    - `gpt-6.2-sol` — everyday coding/work (default Codex context: 500,000 tokens; Plus/Pro/Business/Enterprise/Edu)
    - `gpt-6.1-sol` — earlier Sol (500,000 tokens; example slug used across SIWC & app-server docs)
    - `gpt-6.1-terra` — fast/efficient model (requires Codex CLI `0.159.0`+ for CLI usage)
    - `gpt-6-luna` — most efficient / high-volume model (Free, Go, Plus, Pro, Business)
    - *(Pricing table also displays human labels `GPT-6 Sol`, `GPT-5.6 Sol/Terra/Luna`, `Daybreak Blue/Red` (cyber Trusted Access), `GPT-6 Rosalind Research`, `GPT-5.5 Rosalind Research/Discovery` — exact API slugs for those labels were **not** verified from a `ModelDetails` card in this session.)*
  - **Important Check on User Terminology:** `Astra`, `Sol`, and `Luna` are **real, current OpenAI model families** in December 2026 docs — NOT placeholder codenames! However, **no official doc guarantees every ChatGPT tier or every SIWC OSS account sees all of these slugs via `GET /v1/models`.**
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server.md`
  - `https://learn.chatgpt.com/docs/models.md`
  - `https://learn.chatgpt.com/docs/pricing.md`
  - `https://developers.openai.com/api/docs/guides/latest-model.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
- **Relevant Document Sections:** `models-and-inference.md §1`; `codex-app-server.md → Using Codex app-server`; `learn.chatgpt.com/docs/models.md → Recommended models, Additional models`; `app-server.md → List models (model/list)`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Codex CLI `>= 0.159.0` for `gpt-6.1-terra`.
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (endpoint & schema) / `INCONCLUSIVE` (completeness across all entitled models & plans)
- **Auth / Subscription Restrictions:** Model visibility depends on plan, workspace admin settings, rollout, and regional residency (e.g., `gpt-6.1-terra` lacks UAE inference residency). Using an unentitled or unsupported model returns `400 subscription_sharing_unsupported_capability`.
- **Implications for `bifrost`:** Directly impacts **A08**. `bifrost` MUST dynamically query `GET /v1/models` per account (and cache with TTL/account key), never assume Codex `model/list` reflects entitlements, and treat `visibility: "list"` filtering carefully (should inspect raw `models[]` during S02 to see if entitled models are ever marked hidden).
- **Remaining Unknowns:** Complete JSON schema of `GET https://api.openai.com/v1/models` under SIWC Bearer token (specifically note it returns `.models[]` with `.slug` and `.visibility`, **which differs** from the classic OpenAI API `/v1/models` schema `.data[]` with `.id`!). Whether `reasoning.effort` capabilities or context lengths are included in the SIWC `/v1/models` response. Whether all models entitled in ChatGPT web/Codex (e.g. `gpt-6.3-astra`) are actually exposed to SIWC OSS tokens (test in S02!).

---

### 3.4 Subscription-Backed Responses API Inference (Scope #4)

- **Finding / Capability:** Send `POST https://api.openai.com/v1/responses` with `Authorization: Bearer <ACCESS_TOKEN>`, `store: false`, and `stream: true`. Docs explicitly prohibit pointing this flow at ChatGPT's internal `backend-api` endpoints. HTTP `403 subscription_sharing_route_not_supported` is returned for unsupported methods/routes. Official SDK examples work by passing the OAuth access token into `apiKey` (sent as `Bearer`) with `maxRetries: 0`.
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
- **Relevant Document Sections:** `models-and-inference.md §2–3`; `preview-limitations.md → Responses API requirements`; `errors-and-recovery.md → Structured Responses errors`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A (public preview).
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (live end-to-end execution unverified — `A01`)
- **Auth / Subscription Restrictions:** Requires granted `chatgpt.tokens.use.direct` scope, eligible plan/workspace, permitted serving region (`403` on direct admission otherwise).
- **Implications for `bifrost`:** Directly supports **A01** at `E1` (documented). In Rust, `bifrost` needs only a thin HTTPS + SSE client (`reqwest` or minimal HTTP/TLS client) targeting `POST /v1/responses` — no official OpenAI SDK required! Always set `maxRetries: 0` on non-idempotent streaming inference or implement explicit policy-aware retry handling.
- **Remaining Unknowns:** Live end-to-end success with an issued `dynamic_agent_client` token (spike S01). Whether `response.completed` carries token `usage` (`input_tokens`, `output_tokens`, `output_tokens_details.reasoning_tokens`) on the SIWC route identically to standard API billing. Whether WebSocket mode for Responses API is supported with SIWC tokens (mentioned obliquely in `preview-limitations.md`: *"WebSocket continuation can reference only responses from the same authenticated connection"* — exact WS endpoint/headers not detailed on SIWC pages).

---

### 3.5 Supported Inference Parameters and Function/Tool Calling (Scope #5)

- **Finding / Capability:**
  - **Required fields (HTTP):** `model`, `input` (array containing full required context per request), `store: false`, `stream: true`.
  - **Explicitly Unsupported / Forbidden Fields on SIWC Route:** `background`, `conversation`, `max_output_tokens`, `max_tool_calls`, `metadata`, `moderation`, `multi_agent`, `previous_response_id` (over HTTP), `prompt`, `prompt_cache_retention`, `safety_identifier`, `temperature`, `top_logprobs`, `top_p`, `truncation`, `user`.
  - **Supported Tools (SIWC):** *"Group function/custom tools in namespaces or supply them through `additional_tools` input items. Web search remains subject to model and account/workspace policy."*
  - **Explicitly Unsupported Tools (SIWC):** Image generation, file search, Code Interpreter, native computer use, hosted MCP/connectors, Responses `tool_search` (*"Client-side execution does not make `tool_search` supported"*), and top-level `programmatic_tool_calling`.
  - **Supported Input Modalities (SIWC):** Text, images, and files when accepted by selected model. **Unsupported:** Audio/video input, Files upload API, transcription API.
  - **General Responses API Function Calling:** JSON-schema `function` tools and free-form `custom` tools; tool call outputs returned referencing `call_id`. Note: GPT-6 Astra and GPT-6.1 Sol **require the Responses API** for tool calling (not Chat Completions).
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
  - `https://developers.openai.com/api/docs/guides/function-calling.md`
- **Relevant Document Sections:** `preview-limitations.md → Responses API requirements`; `function-calling.md → How it works`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A
- **Evidence Level:** `E1`
- **Capability State:** `CONDITIONAL` / `RESTRICTED` (requires spike for `A02`)
- **Auth / Subscription Restrictions:** `400 subscription_sharing_unsupported_capability` returned if forbidden fields/tools are sent. `max_output_tokens` and `max_tool_calls` cannot be used to bound token/tool spend server-side on SIWC.
- **Implications for `bifrost`:**
  - **Critical for A02:** Notice the phrasing *"Group function/custom tools in namespaces or supply them through `additional_tools` input items"* — standard flat top-level `tools: [{ type: "function", ... }]` arrays MAY be rejected or require namespacing/wrapping in `additional_tools`! Must test both shapes in spike S02.
  - **Cost/loop safety:** Because `max_output_tokens` and `max_tool_calls` are forbidden, `bifrost` itself must enforce turn counts, tool-call counts, deadlines, and client-side abort thresholds.
  - Do NOT rely on `temperature`/`top_p` for determinism in TOML workflows on SIWC.
- **Remaining Unknowns:** Exact wire schema required for namespaced function/custom tools and `additional_tools` input items on the SIWC route (flat tools vs. namespaced tools vs. `additional_tools`). Whether `strict: true` JSON Schema structured tool args and `parallel_tool_calls` are supported. Whether `text.format` (Structured Outputs JSON schema) is accepted on SIWC.

---

### 3.6 System Instructions and Reasoning Effort Configuration (Scope #6)

- **Finding / Capability:**
  - **System Instructions (SIWC):** `preview-limitations.md` explicitly states: *"Use `instructions` or developer messages; explicit `{type: "message", role: "system"}` items are rejected."*
  - **Reasoning Effort (General Responses API):** `reasoning: { effort: "<level>" }` supports model-dependent subset of `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`. Examples: `gpt-6.3-astra` accepts `low`, `medium`, `high`, `xhigh`, `max` (default `medium`; does NOT support `mode: "pro"` or `service_tier: "ultrafast"`). `gpt-6.2-astra`, `gpt-6.2-sol`, `gpt-6-astra` reject `none`. `gpt-6.1-sol` rejects `none` and `minimal` (default `medium`). Reasoning tokens occupy context window and count as output tokens.
  - **Codex App Server:** `turn/start` accepts `effort`, `summary`, `outputSchema`, and `collaborationMode.settings.developer_instructions`. `thread/start` returns `instructionSources` (e.g., loaded `AGENTS.md` files).
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
  - `https://developers.openai.com/api/docs/guides/reasoning.md`
  - `https://developers.openai.com/api/docs/guides/latest-model.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
- **Relevant Document Sections:** `preview-limitations.md → Responses API requirements`; `reasoning.md → Reasoning effort`, `Reasoning mode`, `How reasoning works`; `latest-model.md → Migrating from GPT-6.2 Astra`; `app-server.md → Turns`, `Start or resume a thread`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Model-dependent.
- **Evidence Level:** `E1` (for `instructions`/developer rule and general API `reasoning.effort`); `E0` (for whether SIWC route accepts all `reasoning.effort` / `reasoning.mode` / `service_tier` values).
- **Capability State:** `DOCUMENTED` (`instructions` / developer messages); `UNVERIFIED` (`reasoning.effort` / `reasoning.mode` / `service_tier` acceptance on SIWC direct route)
- **Auth / Subscription Restrictions:** `errors-and-recovery.md` explicitly lists *"service-tier override"* as a potential cause of `400 subscription_sharing_unsupported_capability`.
- **Implications for `bifrost`:** Directly affects **A06**. The OpenAI SIWC adapter MUST map bifrost system prompts to the top-level `instructions` field (or `{ role: "developer", ... }` items) and NEVER emit `{ type: "message", role: "system" }`. Whether OpenAI injects hidden server-side system framing ahead of `instructions` on SIWC is undocumented. For Codex app-server, custom `AGENTS.md` or `developer_instructions` layers atop Codex's built-in system instructions (so arbitrary *exclusive* system prompt replacement is NOT guaranteed there).
- **Remaining Unknowns:** Exact acceptance of `reasoning.effort` (`low`/`medium`/`high`/`xhigh`/`max`), `reasoning.mode: "pro"`, `reasoning.summary`, and `service_tier: "fast"` on the SIWC direct route (test in S01/S02). Whether `instructions` has hidden length caps or prepended safety/product instructions on SIWC.

---

### 3.7 SSE Streaming and Cancellation Semantics (Scope #7)

- **Finding / Capability:**
  - **SIWC HTTP Streaming:** Mandatory (`stream: true`). Server emits semantic SSE events (e.g., `response.output_text.delta`, `response.failed`, `response.incomplete`, `response.completed`). Docs mandate: *"Treat inference as successful only after receiving `response.completed`. Read through the terminal event. A usage-limit error can arrive as `response.failed` with `subscription_sharing_usage_limit_exceeded` or `subscription_sharing_usage_unavailable` after streaming has begun."*
  - **Server-Side Cancel Endpoint:** `POST /responses/{response_id}/cancel` is documented strictly as: *"Only responses created with the `background` parameter set to `true` can be cancelled."* Because SIWC **forbids** `background`, **server-side cancel via this endpoint is unavailable on SIWC direct HTTP requests.**
  - **SIWC Client-Side Abort:** SDK examples pass context timeouts / cancellation tokens and call `stream.close()` — closing the HTTP connection. Docs do **not** state whether upstream generation stops immediately or how partial tokens are billed/charged against subscription quota on abort.
  - **Codex App Server Cancellation:** `turn/interrupt` RPC takes `{ threadId, turnId }`. On success, the active turn terminates with `status: "interrupted"`.
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
  - `https://developers.openai.com/api/docs/guides/streaming-responses.md`
  - `https://developers.openai.com/api/reference/resources/responses/methods/cancel.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
- **Relevant Document Sections:** `models-and-inference.md §2–3`; `cancel.md → Cancel a response`; `app-server.md → Interrupt a turn`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (streaming & Codex `turn/interrupt`); `UNSUPPORTED` (SIWC `POST /responses/{id}/cancel`); `INCONCLUSIVE` (quota billing impact of client-side SSE abort)
- **Auth / Subscription Restrictions:** Partial stream failure due to quota can occur **mid-stream** (`response.failed`), not only at HTTP admission.
- **Implications for `bifrost`:** Never rely on HTTP `200 OK` headers to prove admission or quota sufficiency. Buffer/commit side-effectful step results only after terminal `response.completed`. Classify interrupted SSE streams as `unknown/aborted` in the local ledger rather than `zero-cost`.
- **Remaining Unknowns:** Whether dropping the HTTPS connection cancels server-side generation/reasoning immediately or bills through internal completion. Whether SSE stream emits `usage` on `response.completed` or `response.incomplete` (and never on `response.failed` / abort).

---

### 3.8 Restrictions of the Subscription OAuth Integration (Scope #8)

- **Finding / Capability:** Combines technical preview limits, structured error contracts, and binding legal terms:
  - **Technical / Endpoint:** Only `POST https://api.openai.com/v1/responses` (not `backend-api`, not Chat Completions, not Files/Audio/Transcription). Mandatory `store: false`, `stream: true`.
  - **Direct-Admission Failures (before SSE):** May return non-standard JSON `{"detail":"..."}` with HTTP `401` (identity/scope rejected), `403` (policy/serving region restriction), or `503` (direct routing unavailable/not enabled).
  - **Structured Responses Error Codes:**
    - `403 subscription_sharing_user_not_eligible` — do not retry or re-loop OAuth.
    - `429 subscription_sharing_usage_limit_exceeded` — pause requests; link to `https://chatgpt.com/settings/usage`; may be app-specific cap OR plan limit; do NOT infer reset time.
    - `503 subscription_sharing_usage_unavailable` — bounded backoff; preserve credentials.
    - `400 subscription_sharing_unsupported_capability` — inspect `error.param`; do not retry same body.
    - `403 subscription_sharing_route_not_supported` — wrong HTTP method/path.
    - `401 subscription_sharing_invalid_user` — subscriber context failed; diagnose/re-auth after confirmed revocation.
    - `403 chatpass_v2_scope_not_authorized` / `chatpass_v2_invalid_authorization_context` — scope/grant mismatch.
    - `503 subscription_sharing_user_unavailable` — bounded backoff.
  - **Policy / Legal (`sign-in-with-chatgpt-terms`, effective `2026-11-04`):**
    - No password/cookie scraping (`§1`).
    - Persistent token storage must be **local and under the user's control**, not in a remote/managed vendor environment (`§1`).
    - **No creating multiple accounts, splitting usage, rotating accounts, or bypassing usage limits (`§3.1`).**
    - No pooling, transferring, reselling, gifting, or sharing plan usage/tokens across users (`§3.1`).
    - **Express consent required before automated or background use (`§3.1`).**
    - Connected application only — **must not act as a general-purpose API proxy for unrelated external tools (`§3.1`).**
    - **No charge** — users must be able to use their ChatGPT plan via SIWC without paying the app developer or upgrading to a paid tier (`§3.1`).
    - No impersonation of OpenAI or other OSS projects; OpenAI may monitor and suspend access (`§1`, `§7`).
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
  - `https://openai.com/policies/sign-in-with-chatgpt-terms/`
- **Relevant Document Sections:** `errors-and-recovery.md → Before a stream opens`, `Structured Responses errors`; `Sign in with ChatGPT Terms §1, §2, §3.1, §4, §7`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Terms effective `2026-11-04`.
- **Evidence Level:** `E1`
- **Capability State:** `RESTRICTED`
- **Auth / Subscription Restrictions:** As listed above. Note: *"These restrictions do not affect separately authorized API use."*
- **Implications for `bifrost`:**
  - `bifrost` **must not** expose a generic OpenAI-compatible HTTP proxy forwarding SIWC tokens to arbitrary external tools.
  - `bifrost` **must not** implement automated quota-based account rotation/failover between ChatGPT accounts.
  - `bifrost` **must** obtain explicit user consent/config acknowledgment before running unattended/scheduled headless TOML workflows against a ChatGPT plan.
  - `bifrost` **must** handle both `{"detail": "..."}` admission bodies and `{"error": {"code": ..., "param": ...}}` JSON bodies.
- **Remaining Unknowns:** Exact list of permitted serving regions (docs only cite "permitted serving region" as an example of `403`). Whether `bifrost` running a user-authored deterministic TOML workflow qualifies cleanly as "expressly authorized automations or background processes" once the user opts in (looks affirmative from exact wording, not confirmed by legal counsel).

---

### 3.9 Codex App-Server as an Alternative Execution Backend (Scope #9)

- **Finding / Capability:** `codex app-server` (open source in `openai/codex/codex-rs/app-server`) is a bidirectional JSON-RPC 2.0 server powering VS Code, TUI remote mode, and custom clients.
  - **Transports:** `stdio://` (default, JSONL), `unix://` / `unix://PATH`, `ws://IP:PORT` (explicitly marked *"experimental and unsupported"*; non-loopback allows unauth during rollout unless `--ws-auth capability-token` or `signed-bearer-token` is configured; bounded ingress returns `-32001`), `off`.
  - **Handshake & Schema:** `initialize` (with `clientInfo: { name, title, version }` and optional `capabilities: { experimentalApi, optOutNotificationMethods, requestAttestation, mcpServerOpenaiFormElicitation }`) → `initialized` notification. Generate exact version-pinned schemas with `codex app-server generate-ts --out ./schemas` or `generate-json-schema --out ./schemas`.
  - **Core Primitives & RPCs:** Threads (`thread/start`, `thread/resume`, `thread/fork`, `thread/turns/list`, `thread/items/list`, `thread/inject_items`, `thread/archive`, `thread/delete`, `thread/compact`, etc.), Turns (`turn/start`, `turn/steer`, `turn/interrupt`), Models (`model/list`), Config (`config/read`, `config/value/write`, `config/batchWrite`, `configRequirements/read`), Filesystem (`fs/*`), Approvals (command/file/MCP/permission), Skills, Auth & Quotas (`account/read`, `account/login/start`, `account/login/cancel`, `account/logout`, `account/rateLimits/read`, `account/usage/read`, `account/rateLimitResetCredit/consume`, `account/sendAddCreditsNudgeEmail`, `account/workspaceMessages/read`).
  - **Auth Modes:**
    1. `apikey` (`type: "apiKey"`) — API billing.
    2. `chatgpt` (browser flow or `chatgptDeviceCode`) — Codex-managed ChatGPT OAuth; auto-refreshes.
    3. `chatgptAuthTokens` (experimental, requires `experimentalApi: true`) — host supplies `accessToken`, `chatgptAccountId`, optional `chatgptPlanType`; server calls `account/chatgptAuthTokens/refresh` on `401` (~10s timeout).
    4. **SIWC Custom Provider Mode** (`codex-app-server.md`): Launch with `-c 'model_provider="openai_chatgpt_plan"'` + `base_url="https://api.openai.com/v1"` + `env_key="ACCESS_TOKEN"` + `wire_api="responses"` + `requires_openai_auth=false` + `supports_websockets=false`. Uses `stdio`, HTTP/SSE (`store: false`, `stream: true`), sets `clientInfo.name` matching `agent_name_hint`. On token expiry, **parent must refresh token, restart `codex app-server`, re-initialize, and call `thread/resume`.**
    5. Amazon Bedrock (`amazonBedrock`, `amazonBedrockAccessKeys`, experimental).
- **Exact Official Source URLs:**
  - `https://learn.chatgpt.com/docs/app-server.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
  - `https://github.com/openai/codex/tree/main/codex-rs/app-server`
- **Relevant Document Sections:** `app-server.md → Protocol`, `Initialization`, `API overview`, `Models`, `Threads`, `Turns`, `Auth endpoints`; `codex-app-server.md → Using Codex app-server`; `preview-limitations.md → Codex app-server behavior`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Schema varies by CLI version — generate via `codex app-server generate-json-schema`.
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (protocol & SIWC `env_key` mode); `CONDITIONAL` (WebSocket experimental, `chatgptAuthTokens` experimental, `dynamicTools` experimental); `RESTRICTED` (app-server auth explicitly **not** permitted for commercial/hosted services)
- **Auth / Subscription Restrictions:** `app-server.md → Auth endpoints` explicitly states: *"If you’ve built a local or open-source application using Codex app-server authentication, you can continue using it, though we recommend migrating to Sign in with ChatGPT... App-server authentication has never been permitted for commercial or hosted services."* Configurations that emit Responses `tool_search` fail under SIWC `env_key` mode.
- **Implications for `bifrost`:**
  - If `bifrost` embeds `codex app-server` as an optional backend, use `stdio://` (not experimental WS) and prefer SIWC `env_key` mode for subscription compliance, accepting the restart + `thread/resume` cost on hourly token expiry.
  - Because `bifrost` targets a resource-constrained headless old laptop, spawning a full `codex app-server` subprocess per account (plus local Code Mode host unless remote) adds noticeable RAM/process overhead compared to direct Rust HTTP/SSE calls to `/v1/responses`.
- **Remaining Unknowns:** Memory/CPU footprint of `codex app-server` on headless Linux. Exact Codex CLI minimum version supporting `openai_chatgpt_plan` / `supports_websockets=false` / `account/rateLimits/read`. Whether `account/rateLimits/read` works in `env_key` mode (`requires_openai_auth=false`) — likely **not**, because docs say Codex-service-backed auth is required for `account/usage/read` (must verify in S04). *(Note: GitHub API rate-limited our unauthenticated lookup of `codex-rs/app-server` source; raw file path `codex_message_processor.rs` returned no match for `get_account_rate_limits`.)*

---

### 3.10 Official Quota & Usage Visibility (Scope #10)

- **Finding / Capability:**
  - **Native SIWC OAuth Path:** **No programmatic quota / rate-limit read endpoint is documented.** Docs (`profiles-and-sessions.md`, `ui-ux-guidelines.md`, `errors-and-recovery.md`) exclusively direct users to `https://chatgpt.com/settings/usage` (web UI). The only programmatic signal is reactive: `429 subscription_sharing_usage_limit_exceeded` (HTTP or mid-stream `response.failed`), with NO reset timestamp guaranteed in the error spec.
  - **Codex App Server Path:** Officially exposes four ChatGPT-account observability/control RPCs:
    1. `account/rateLimits/read` — returns `rateLimits` (single-bucket compat view), `rateLimitsByLimitId` (map keyed by metered `limit_id`, e.g., `"codex"`, `"codex_other"`), `rateLimitResetCredits` (`availableCount`, optional `credits[]`), optional `planType`, `credits` (workspace credit details), `rateLimitReachedType`.
    2. `account/rateLimits/updated` (server notification) — pushed when rate limits change (`{ rateLimits: { limitId, primary: { usedPercent, windowDurationMins, resetsAt } } }`).
    3. `account/usage/read` — returns token-activity summaries (`lifetimeTokens`, `peakDailyTokens`, `longestRunningTurnSec`, `currentStreakDays`, `longestStreakDays`) and `dailyUsageBuckets[]` (`{ startDate, tokens }`). Requires Codex-service-backed auth (`chatgpt`, `chatgptAuthTokens`, agent identity, or PAT); fails on `apikey` and Bedrock.
    4. `account/rateLimitResetCredit/consume` — mutating action to redeem an earned reset credit with `idempotencyKey` (do **not** invoke autonomously in `bifrost` without explicit user authorization!).
  - **Codex CLI interactive:** `/status` shows remaining limits; `/usage daily|weekly|cumulative` shows token activity; web dashboard at `https://chatgpt.com/codex/settings/usage`.
  - **Platform API (non-subscription):** Separate org-level RPM/TPM limits and Platform dashboard health alerts (out of scope for subscription path).
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
  - `https://developers.openai.com/siwc/ui-ux-guidelines.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
  - `https://learn.chatgpt.com/docs/pricing.md`
- **Relevant Document Sections:** `profiles-and-sessions.md → Tracking usage`; `errors-and-recovery.md → Structured Responses errors`; `app-server.md §6–8 (Auth endpoints)`; `pricing.md → Where can I see my current usage limits?`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Codex CLI/app-server version supporting v2 `account/rateLimits/read` and `account/usage/read` (verify via `generate-json-schema`).
- **Evidence Level:** `E1`
- **Capability State:** `UNSUPPORTED` / `UNVERIFIED` (native SIWC OAuth quota read endpoint); `DOCUMENTED` (Codex app-server RPCs)
- **Auth / Subscription Restrictions:** `account/usage/read` explicitly rejects API-key-only and Bedrock auth; `account/rateLimits/read` is under `Rate limits (ChatGPT)`. Whether HTTP response headers on `POST /v1/responses` (SIWC) include undocumented/documented rate-limit remaining headers is **not** documented in SIWC docs.
- **Implications for `bifrost`:** Directly impacts **A09**. Exact subscription quota is **NOT** natively observable on the pure SIWC OAuth path! If `bifrost` wants pre-admission quota percentage checks for OpenAI, its only documented programmatic mechanism is Codex app-server `account/rateLimits/read` — which introduces a critical dependency on **A10** (whether Codex's view reflects native SIWC usage and accepts SIWC credentials).
- **Remaining Unknowns:** Whether `POST /v1/responses` returns any `x-ratelimit-*` or custom headers on SIWC tokens (inspect headers in S01/S04!). Exact semantics of `account/rateLimits/read` under `chatgptAuthTokens` vs `openai_chatgpt_plan` (`env_key`) vs native `chatgpt` login (verify in S04). Exact enum values of `rateLimitReachedType` and `credits` object shape.

---

### 3.11 Rate-Limit Bucket Structure and Reset Windows (Scope #11)

- **Finding / Capability:**
  - **Codex App Server Schema (`account/rateLimits/read`):**
    ```json
    {
      "rateLimits": {
        "limitId": "codex",
        "limitName": null,
        "primary": { "usedPercent": 25, "windowDurationMins": 15, "resetsAt": 1730947200 },
        "secondary": null,
        "rateLimitReachedType": null
      },
      "rateLimitsByLimitId": {
        "codex": { ... },
        "codex_other": { "limitId": "codex_other", "limitName": "codex_other", "primary": { "usedPercent": 42, "windowDurationMins": 60, "resetsAt": 1730950800 }, "secondary": null, "rateLimitReachedType": null }
      },
      "rateLimitResetCredits": { "availableCount": 2, "credits": [ ... ] }
    }
    ```
    *(Note: `windowDurationMins: 15` and `60` in the doc are illustrative schema examples! Real plan windows below are 5 hours / weekly.)*
  - **Documented Subscription Window Structure (`pricing.md`, `profiles-and-sessions.md`):**
    - **Plus & Standard Business:** **5-hour rolling window** + **weekly window** (`primary`/`secondary` — mapping order unverified live).
    - **Pro ($100 / $200 / $500/mo):** **Weekly window only** (`profiles-and-sessions.md` states verbatim: *"The five-hour usage limit does not apply for Pro users"*; `pricing.md` states verbatim: *"Pro plans currently have no five-hour limit."*).
    - **Enterprise / Edu (flexible pricing):** No fixed rate limits; scales with credits.
    - **Enterprise / Edu (non-flexible):** Same per-seat limits as Plus for most features (`GPT-6.3 Astra` differs).
  - **Why Tokens ≠ Linear Percentage:** Official docs explicitly emphasize:
    - *"Tasks that look similar can consume different amounts of your allowance. Model choice, context, reasoning, tool use, retrieval, and caching all affect usage, so prompt length alone isn't a reliable estimate."*
    - Speed multipliers further distort burn rates: **Fast** = `2x` (`gpt-6.3-astra`, `gpt-6.2-astra`, `gpt-6.2-sol`) or `2.5x` (`gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6-*`) on included usage; **Ultrafast** = `6x` (`gpt-6.2-*`) or `8x` (`gpt-6-astra`, `gpt-6.1-sol`).
    - Credit rate cards vary **80x** across models (e.g., Standard output credits/1M tokens: `gpt-6.3-astra` = `1,000`, `gpt-6.2-sol` = `250`, `gpt-6.1-terra` = `125`, `gpt-6-luna` = `12.5`; cached input is heavily discounted, e.g., `gpt-6.3-astra` input `200` vs cached `10`).
    - OpenAI explicitly states *"API prices don't estimate included tasks."*
  - **Instant Text Replies Exception:** Text replies on ChatGPT Instant do **not** count toward the shared allowance (escalated reasoning or image generation does).
- **Exact Official Source URLs:**
  - `https://learn.chatgpt.com/docs/app-server.md`
  - `https://learn.chatgpt.com/docs/pricing.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
- **Relevant Document Sections:** `app-server.md §6 → Rate limits (ChatGPT)`; `pricing.md → Included usage`, `Speed multipliers`, `Token rates`; `profiles-and-sessions.md → Tracking usage`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (schema & high-level plan windows); `UNVERIFIED` (exact live `limitId` values and whether models have separate buckets)
- **Auth / Subscription Restrictions:** `usedPercent` is an integer percentage (0–100) reported by the server; docs don't document decimal precision or refresh cadence/caching TTL.
- **Implications for `bifrost`:** Do **not** build a local "tokens → exact % remaining" formula. Store `windowDurationMins`, `resetsAt` (Unix seconds), `usedPercent`, `limitId`, `planType`, and `observed_at` as server-reported snapshots with explicit staleness TTLs.
- **Remaining Unknowns:** Exact live `limitId` keys returned on Plus/Pro/Business accounts (e.g. does `gpt-6.3-astra` emit a separate `limitId` or share `"codex"`?). Whether `primary` is always 5h and `secondary` is always 7d on Plus. Exact rounding/granularity and staleness lag of `usedPercent`. Whether `resetsAt` represents a fixed reset boundary or rolling window expiry.

---

### 3.12 Do Codex Quota Observations Apply to Native OAuth Inference? (Scope #12 — Assumption A10)

- **Finding / Capability:**
  - **Policy/Accounting Coupling (`E1`):** Official docs confirm **both** share the same underlying ChatGPT subscription allowance:
    - `learn.chatgpt.com/docs/sign-in-with-chatgpt.md`: *"These requests count toward the usage allowance your plan includes for Codex and eligible tasks in ChatGPT."*
    - `profiles-and-sessions.md`: *"For ChatGPT Plus users, the five-hour usage limit is shared across all apps where they use their ChatGPT plan, including private and open-source clients. Usage in one app contributes to the same five-hour usage total, and no app receives a separate allowance."*
  - **API Observability Coupling (`E0` / `INCONCLUSIVE`):** Official docs do **NOT** explicitly guarantee that Codex's `account/rateLimits/read` RPC reflects consumption from a separate native SIWC `POST /v1/responses` client in real time, nor whether Codex exposes an app-specific weekly cap bucket for that SIWC `client_id`!
  - **Important Edge Case:** Even if `account/rateLimits/read` accurately tracks the **account-wide** 5h/weekly pool, an external SIWC client can still be blocked earlier by its **app-specific weekly cap** (`Settings > Usage > App limits`), which may **not** appear in `account/rateLimits/read` at all!
- **Exact Official Source URLs:**
  - `https://learn.chatgpt.com/docs/sign-in-with-chatgpt.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
- **Relevant Document Sections:** `sign-in-with-chatgpt.md → Use your ChatGPT plan`; `profiles-and-sessions.md → Tracking usage`; `app-server.md §6`; `errors-and-recovery.md → subscription_sharing_usage_limit_exceeded`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A
- **Evidence Level:** `E1` (shared pool policy); `E0` (real-time RPC visibility across SIWC & Codex)
- **Capability State:** `UNVERIFIED` / `INCONCLUSIVE`
- **Auth / Subscription Restrictions:** Reading `account/rateLimits/read` requires an authenticated Codex session — note the doc recommendation to migrate off Codex app-server auth to SIWC, and potential double-auth/policy friction if running `codex login` solely as a quota sidecar.
- **Implications for `bifrost`:** Directly governs **A10**. Do **not** assume Codex `account/rateLimits/read` reflects native SIWC usage (or app-specific caps) until verified by live before/after delta experiment in **S04**.
- **Remaining Unknowns:** (1) Does a native SIWC call measurably increment `account/rateLimits/read`'s `usedPercent`? (2) With what propagation delay? (3) Does `rateLimitsByLimitId` include a per-`client_id` app cap entry? (4) Does `account/rateLimits/read` fail under SIWC `openai_chatgpt_plan` provider config?

---

### 3.13 Shared Limits Between ChatGPT, Codex, and External Apps (Scope #13 — Assumption A12)

- **Finding / Capability:** **Strongly refutes A12 ("models in one provider have independent quotas") for OpenAI subscriptions:**
  - Plus, Pro, and Business plans pool usage across **ChatGPT (non-Instant reasoning/work), Codex (local + cloud), ChatGPT for Excel (Plus/Pro), and all SIWC external apps (commercial + OSS)**.
  - Within a plan, **all models draw from the shared allowance** at different effective rates (credit table ranges from `2.5 / 12.5` credits/1M for `gpt-6-luna` to `200 / 1,000` credits/1M for `gpt-6.3-astra`; local message estimates for Plus 5h range from `18–150` on `gpt-6.3-astra` / `6–50` on `gpt-6.2-astra` / `5–45` on `gpt-6-astra` to `350–3,000` on `gpt-6-luna`).
  - Connecting an external app (or running two hosts with the same `client_id`) **does not create a new allowance**.
  - Exception: **GitHub `@Codex` PR Code Review** has separate "Code Review usage" (whereas local/outside-GitHub reviews count against general limits). Free plan image generation in ChatGPT also has separate limits.
  - Note: Whether any specialized/legacy model (e.g. `codex_other` bucket shown as an illustrative example in `app-server.md`) carries a secondary separate cap is possible and unverified live — **never assume independence without live bucket observation.**
- **Exact Official Source URLs:**
  - `https://learn.chatgpt.com/docs/pricing.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
  - `https://learn.chatgpt.com/docs/sign-in-with-chatgpt.md`
  - `https://help.openai.com/en/articles/20001542`
- **Relevant Document Sections:** `pricing.md → Included usage`, `Token rates`, `What counts as Code Review usage?`; `profiles-and-sessions.md → Tracking usage`; `sign-in-with-chatgpt.md → See and manage usage`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED`
- **Auth / Subscription Restrictions:** Out-of-band usage in ChatGPT web, mobile, desktop, Excel, or another app/host depletes the exact same bucket silently from `bifrost`'s perspective.
- **Implications for `bifrost`:** **A12 is effectively `Refuted` for OpenAI's primary subscription pool** (recommend marking `Refuted` or `Scoped` once verified in S04). Policy engine must model shared hierarchical buckets (account-wide 5h/weekly + per-app weekly cap + optional model-specific secondary buckets if observed).
- **Remaining Unknowns:** Whether `rateLimitsByLimitId` ever exposes a distinct bucket for `gpt-6.3-astra` vs `gpt-6.2-sol` vs `gpt-6-luna` on Plus/Pro/Business (verify in S04).

---

### 3.14 Multiple-Account Credential Isolation (Scope #14 — Assumptions A07 & Policy)

- **Finding / Capability:**
  - **SIWC Native Path:** Explicitly designed for multiple saved account registrations: *"Keep each registration’s basic account info, issued client ID, and credentials separate, even when two registrations have the same email address."* Store each record separately (e.g. under `~/.config/YOUR_TOOL/` with atomic writes and owner-only `0600` permissions on Unix). Never mix one registration's `client_id` with another's tokens. Never treat `email` or `sub` alone as workspace ID (two workspaces under one email get distinct issued `client_id`s). On reauth, pass `id_token_hint` (and optional `login_hint`) tied strictly to that registration. Redact authorization URLs containing `id_token_hint` from logs.
  - **Codex Path:** Credentials stored in `$CODEX_HOME/auth.json` (defaults to `~/.codex`) or OS keyring (`cli_auth_credentials_store = "file" | "keyring" | "auto" | "ephemeral"`). `CODEX_HOME` isolates per-account `config.toml`, profiles, and `auth.json`. Note: `cli_auth_credentials_store = "keyring"` **fails** if no OS credential store daemon is available (critical on headless Linux!). `auto` falls back to `auth.json`. `ephemeral` keeps credentials in memory only.
  - **Legal Constraint (`§3.1`):** Multi-account isolation for **legitimate separate user accounts/workspaces** (e.g., personal vs. work) with **explicit user selection** is permitted/documented; **automatic account rotation or usage splitting to bypass limits is prohibited.**
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
  - `https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md`
  - `https://learn.chatgpt.com/docs/auth.md`
  - `https://learn.chatgpt.com/docs/config-file/config-reference.md`
  - `https://openai.com/policies/sign-in-with-chatgpt-terms/`
- **Relevant Document Sections:** `profiles-and-sessions.md → Managing ChatGPT accounts`, `Switching ChatGPT accounts`, `Credential security`; `sign-in.md §5`; `auth.md → Credential storage`; `SIWC Terms §3.1`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** N/A
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (technical isolation); `RESTRICTED` (usage rotation/splitting prohibited)
- **Auth / Subscription Restrictions:** `forced_chatgpt_workspace_id` / `forced_login_method` may exist on managed machines. Remember SIWC `§1`: persistent token storage must be local and under the user's control.
- **Implications for `bifrost`:** Directly informs **A07**. On headless Linux without a desktop keyring daemon, owner-only `0600` (or user-passphrase/age-encrypted) per-account files inside dedicated per-account directories (plus isolated `CODEX_HOME` if Codex is invoked) matches OpenAI's documented guidance. Add explicit account-ID / `client_id` scoping to every credential file, refresh lock, workflow binding, and artifact store. Never share a single `CODEX_HOME` across accounts.
- **Remaining Unknowns:** Whether OpenAI server-side applies per-`ext_agent_host_id` limits or flags multiple `client_id` registrations sharing one `ext_agent_host_id` for distinct personal/work accounts. Best headless Linux encryption-at-rest design (`age` / `systemd-creds` / `0600` file) remains a separate engineering spike for **A07**.

---

### 3.15 Supported Headless Linux / SSH Authentication Flows (Scope #15)

- **Finding / Capability:**
  - **SIWC OSS Path (`self-hosted-vms.md`):** OpenAI **does NOT** advertise OAuth Device Authorization Grant in `/.well-known/openid-configuration` for SIWC OSS clients. Instead, the documented flow for headless Linux / remote VMs is:
    1. Generate and persist a distinct, stable `ext_agent_host_id` **on the headless VM**.
    2. Complete the `127.0.0.1` loopback OAuth flow on a machine with a browser (same tool/client, same user/workspace).
    3. Transfer the protected credential file (`client_id`, `access_token`, `refresh_token`, `id_token`, metadata) over a secure channel such as **SSH**, **preserving the VM's own `ext_agent_host_id`** (do not overwrite it with the laptop's host ID).
    4. Let the VM own all subsequent token refreshes and future authorizations (since refresh tokens rotate — never keep the laptop refreshing the same session!).
    - **Explicit Preview Gap:** *"This procedure transfers an existing credential session. Host-specific usage attribution and revocation of ChatGPT plan access for transferred sessions are not yet available."*
  - **Codex CLI / App Server Path (`auth.md`, `app-server.md`):** Three documented headless options:
    1. **Preferred — Device code authentication (beta):** `codex login --device-auth` (or `account/login/start` `{ type: "chatgptDeviceCode" }`, verification URL `https://auth.openai.com/codex/device`). Requires user/admin to enable device code login in ChatGPT security settings / workspace permissions.
    2. **Fallback — Copy `auth.json` over SSH** (requires `cli_auth_credentials_store = "file"` or `"auto"` without keyring).
    3. **Fallback — SSH local port forwarding:** `ssh -L 1455:localhost:1455 user@remote`, then run `codex login` remotely and open the URL in the local browser.
- **Exact Official Source URLs:**
  - `https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms.md`
  - `https://learn.chatgpt.com/docs/auth.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
  - `https://auth.openai.com/.well-known/openid-configuration`
- **Relevant Document Sections:** `self-hosted-vms.md §1–4`; `auth.md → Login on headless devices`; `app-server.md §3b (device-code flow)`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Device-code flow is marked `(beta)` and requires explicit security-setting opt-in.
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` (with caveats)
- **Auth / Subscription Restrictions:** Rotating refresh tokens mean **only one host may actively refresh a transferred session**; running the laptop and headless server concurrently on the same copied refresh token will trigger `refresh_token_reused` / invalidation!
- **Implications for `bifrost`:** For `bifrost`'s broken-display headless Linux laptop, **two clean options** exist for SIWC:
  - Option 1: SSH port-forward (`ssh -L <port>:127.0.0.1:<port>`) running `bifrost auth login` directly on the headless box — keeps `ext_agent_host_id` and token issuance/refresh strictly on the laptop with no laptop-copy race! *(Verify in S01 whether OpenAI's auth server allows arbitrary ephemeral loopback port matched identically in authorize + token exchange, which `sign-in.md` explicitly states is allowed: "only the port may vary".)*
  - Option 2: Officially documented `self-hosted-vms.md` local login + SSH transfer + wipe laptop copy.
  - Ensure `bifrost` never stores a copy of the refresh token on the workstation after transfer.
- **Remaining Unknowns:** Whether OpenAI plans to enable device-code OAuth for third-party SIWC OSS apps (not present today). When host-specific usage attribution & revocation for transferred sessions will ship. Whether SSH port-forwarded loopback callback works smoothly with zero browser-origin issues on `127.0.0.1:<port>`.

---

### 3.16 Distribution Restrictions for Publicly Distributed Open-Source / Self-Hosted Apps (Scope #16)

- **Finding / Capability:**
  - Publicly distributed open-source and locally hosted self-hosted tools **are explicitly permitted** to integrate SIWC ChatGPT plan usage via `client_id=dynamic_agent_client` without partner waitlist approval (`quickstart.md`, `token-sharing-open-source.md`).
  - **Open-Source Reference Integrations Listed by OpenAI (`learn.chatgpt.com/docs/sign-in-with-chatgpt.md`):** OpenClaw, OpenCode, Pi, T3.
  - **Mandatory Distribution Conditions (`sign-in-with-chatgpt-terms`, `ui-ux-guidelines.md`, `sign-in.md`):**
    1. **Consistent real `agent_name_hint`:** Must use the app's actual name consistently across installations; must not impersonate OpenAI or another OSS project.
    2. **Local user-controlled storage only:** Persistent tokens must remain local / self-hosted under the user's control.
    3. **No charge:** Users must be able to use their ChatGPT plan via SIWC without paying the developer or upgrading to a paid edition of the app.
    4. **UI/UX disclosures:** Use approved "Continue with ChatGPT" / "Sign in with ChatGPT" branding; first-sign-in confirmation ("You're using your ChatGPT plan"); link to `https://chatgpt.com/settings/usage` ("Manage usage") near usage summaries, active model selectors, and limit errors; show "Using ChatGPT plan" when active; on pricing/plan pages clearly list eligible plans (if any paid tiers exist).
    5. **No Codex app-server auth in commercial/hosted products:** Only SIWC is permitted for commercial or remotely hosted services (and paid/remotely hosted SIWC requires waitlist approval).
    6. **Terms & Licenses:** Must comply with SIWC Terms, Terms of Use, Service Terms, Usage Policies, and *"cannot alter, reverse engineer, or otherwise amend the SIWC software"* or *"sublicense SIWC or any underlying technology."*
- **Exact Official Source URLs:**
  - `https://openai.com/policies/sign-in-with-chatgpt-terms/`
  - `https://developers.openai.com/siwc/quickstart.md`
  - `https://developers.openai.com/siwc/request-client-id.md`
  - `https://developers.openai.com/siwc/ui-ux-guidelines.md`
  - `https://learn.chatgpt.com/docs/sign-in-with-chatgpt.md`
  - `https://learn.chatgpt.com/docs/app-server.md`
- **Relevant Document Sections:** `SIWC Terms §1, §3.1, §4, §5`; `ui-ux-guidelines.md`; `request-client-id.md`; `app-server.md → Auth endpoints`
- **Date Accessed:** `2026-12-21`
- **Version Requirement:** Terms effective `2026-11-04`.
- **Evidence Level:** `E1`
- **Capability State:** `DOCUMENTED` / `RESTRICTED`
- **Auth / Subscription Restrictions:** Commercial/hosted/SaaS distribution cannot use `dynamic_agent_client` self-serve without completing the commercial interest form (`https://openai.com/form/sign-in-with-chatgpt-interest/`).
- **Implications for `bifrost`:** Cleanly compatible with an open-source, self-hosted, free, single-user Rust CLI/daemon! Must keep `bifrost` free of SIWC paywalls, document/implement required usage links & first-run confirmation in CLI/TUI, and never bundle shared/hardcoded OAuth credentials.
- **Remaining Unknowns:** Whether distributing a prebuilt OSS binary alongside an optional hosted/paid companion service triggers commercial waitlist review. Exact approved branding asset download rules for terminal/CLI apps (text-only "Continue with ChatGPT" vs logo).

---

## 4. Critical Quota Scenarios Classification (OpenAI)

> **Never assume tokens map linearly to subscription percentages.** Official docs confirm consumption depends on model, reasoning tokens, context, caching, tool use, retrieval, and speed multipliers (`2x`–`8x`).

| Scenario | Classification | Explanation (Grounded in `E1` Official Docs) |
|---|---|---|
| **A.** Do not use flagship/Astra model when applicable remaining quota `< 40%`. | **REQUIRES EXPERIMENT** *(Codex path: `ENFORCEABLE AT ADMISSION TIME` if live bucket & freshness verified; SIWC native path: `NOT SUPPORTED` today)* | Native SIWC OAuth exposes **no** pre-flight remaining-percentage endpoint or documented header — only reactive `429`. Codex `account/rateLimits/read` exposes `usedPercent` (so `remaining = 100 - usedPercent`), making admission-time gating feasible **only if** (1) S04 proves Codex `rateLimits` tracks native SIWC usage (A10), (2) the relevant bucket (`limitId`) maps cleanly to Astra, and (3) no unseen app-specific weekly cap (`Settings > Usage > App limits`) or out-of-band ChatGPT web usage changes it mid-flight. Even then, **never** strictly enforceable against concurrent out-of-band use or in-flight burn. |
| **C.** Concurrent agent limit (if relevant). | **ENFORCEABLE AT ADMISSION TIME** *(local only)* / **BEST-EFFORT** *(account-wide)* | OpenAI docs specify **no** fixed numeric concurrent-agent cap for SIWC or Codex local turns (unlike RPM/TPM org limits on API keys). `bifrost` can strictly cap its *own* local concurrent agent/workflow count at admission time via semaphores/leases, but cannot prevent the user from opening ChatGPT web, Codex IDE, or another host concurrently. |
| **D.** Never silently consume paid API credits. | **ENFORCEABLE AT ADMISSION TIME** *(for Platform API key billing)* / **BEST-EFFORT** *(for ChatGPT overage credits!)* | `bifrost` can **strictly** prevent falling back to `OPENAI_API_KEY` (and OpenAI guarantees SIWC never silently switches to API billing). **HOWEVER**, OpenAI Help Center (`20001542`) reveals ChatGPT plans can draw from **purchased ChatGPT credits** (and trigger automatic credit purchases if configured) after included plan usage runs out, if the user enabled credit use + 100% app limit in `Settings > Usage` (or Business admin enabled workspace credits). There is **no** documented SIWC request flag or API to forbid credit overage per request or inspect that toggle! Fail-safe mitigation: require user to set app weekly cap `< 100%` (e.g., `90%`) in ChatGPT Settings if they want a hard block against personal credit use, and confirm preference during onboarding. |
| **E.** Block premium model when required quota is unknown or stale. | **STRICTLY ENFORCEABLE** *(local fail-closed gate)* | Pure local policy decision: if `bifrost` tracks `(observed_at, source, confidence)` per bucket and treats missing/stale/unmapped quota (such as native SIWC without a verified probe) as `UNKNOWN`, it can strictly refuse to dispatch flagship/Astra steps. **Operational catch:** On pure SIWC without a verified Codex quota bridge (A10), this rule would **block Astra permanently** unless explicitly overridden or scoped to a Codex-monitored mode. |
| **F.** Pause execution until provider-reported reset time. | **ENFORCEABLE AT ADMISSION TIME** *(Codex `resetsAt`)* / **NOT SUPPORTED** *(SIWC native `429`)* | Codex `account/rateLimits/read` returns `resetsAt` (Unix seconds), enabling local pause scheduling until `resetsAt + jitter`. On native SIWC OAuth, `429 subscription_sharing_usage_limit_exceeded` explicitly warns: *"Do not assume the entire plan is empty or infer a reset time from this code alone; an app-specific limit can also apply."* Without Codex `resetsAt` (or an undocumented `Retry-After` header), `bifrost` can only pause with manual resume or bounded backoff. |
| **G.** Prevent concurrent workflows from oversubscribing local budgets. | **ENFORCEABLE AT ADMISSION TIME** *(for counts/leases/local reservations)* / **BEST-EFFORT** *(for actual subscription % burn)* | `bifrost` can atomically serialize admission and reserve local concurrency slots or step budgets across parallel TOML workflows (e.g., SQLite transaction / Rust actor). However, **actual subscription percentage consumption cannot be bounded per request** because (1) SIWC forbids `max_output_tokens` and `max_tool_calls`, (2) tokens do not map linearly to subscription %, and (3) out-of-band ChatGPT/Codex usage depletes the same shared bucket concurrently. |
| **H.** Require explicit authorization before switching models/accounts/billing modes. | **STRICTLY ENFORCEABLE** *(locally)* | `bifrost` fully controls which `model`, `account_id`/`client_id`, and `auth_mode` (`siwc` vs `api_key`) it sends. Enforcing this also keeps `bifrost` compliant with **SIWC Terms §3.1**, which **prohibits** automatic account rotation / usage splitting across accounts to bypass limits! |
| **I.** Prevent cross-account/workspace credential/artifact access. | **ENFORCEABLE AT ADMISSION TIME** *(for `bifrost`-internal HTTP/vault routing)* / **BEST-EFFORT** *(for same-UID external `codex app-server` subprocesses without OS sandboxing)* | Using per-registration `(account_id, client_id)` namespaces, separate `0600` credential records, separate refresh locks, separate `CODEX_HOME` dirs (when using Codex), and owner-tagged workspace/artifact directories, `bifrost` can enforce isolation across its own native HTTP/vault routing. Server-side, each issued `client_id` is already bound to a single user and workspace. However, for same-UID external `codex app-server` subprocesses without OS sandboxing (such as `bwrap`/Landlock or separate OS UIDs), filesystem/environment isolation cannot be treated as strictly enforced against subprocess escapes. |

---

## 5. Mapping to Repository Assumptions (`docs/assumptions.md`)

*(Proposed updates for coordinator review — `docs/assumptions.md` was NOT edited.)*

| ID | Assumption | Current Status in Repo | Evidence Assessment (`E1` Docs Only) | Recommended Next Status |
|---|---|---|---|---|
| **A01** | ChatGPT OAuth supports native inference | Unverified (documented) | Confirmed in official docs (`siwc/token-sharing-open-source/models-and-inference.md`) via `POST /v1/responses` (`store: false`, `stream: true`). Still untested live. | Keep `Unverified (documented — E1)` until **S01** completes live call. |
| **A02** | OAuth integration supports required native tool calling | Unverified (partially documented) | `preview-limitations.md` says *"Group function/custom tools in namespaces or supply them through `additional_tools` input items."* Hosted tools & `tool_search` & `programmatic_tool_calling` are unsupported. Exact wire schema needs live test. | Keep `Unverified (partially documented — E1)` until **S02** tests flat vs namespaced vs `additional_tools`. |
| **A06** | Arbitrary external system prompts are enforceable per backend | Unverified (backend-dependent) | On SIWC `/v1/responses`, `instructions` or developer messages are supported; `{type: "message", role: "system"}` is **rejected**. On Codex app-server, custom `developer_instructions`/`AGENTS.md` layer over built-in instructions (not exclusive replacement). Hidden server-side prefixing on SIWC is undocumented. | Candidate for `Scoped` after **S02** & Codex check. |
| **A07** | Headless Linux secret storage can safely isolate per-account tokens | Unverified | Official docs (`sign-in.md §5`, `auth.md`) explicitly sanction owner-only `0600` JSON files per registration (or per-`CODEX_HOME` for Codex) and warn `keyring` fails without an OS keyring daemon. Encryption-at-rest design on headless Linux remains to be chosen/tested. | Keep `Unverified` until headless storage spike validates encrypted/locked storage. |
| **A08** | All desired ChatGPT models are accessible via account discovery | Unverified | `GET /v1/models` returns account-specific `models[]` (`visibility == "list"`, `{slug, display_name}`); Codex `model/list` may be a bundled catalog (NOT an entitlement check!). Unconfirmed whether all plan models (e.g., `gpt-6.3-astra`) appear via SIWC OSS. | Keep `Unverified` until **S02** captures raw `GET /v1/models` output. |
| **A09** | Exact subscription quota is observable across providers | Unverified (not universally true) | **False for OpenAI native SIWC OAuth** (no documented quota endpoint; only reactive `429` + web UI). **Partially true for Codex app-server** (`account/rateLimits/read` gives `usedPercent`, `windowDurationMins`, `resetsAt`), subject to A10. | Candidate for **`Refuted` (universal)** / **`Scoped`** (Codex RPC only) after **S04**. |
| **A10** | Codex `account/rateLimits/read` reflects separate native OAuth usage | Unverified | Docs confirm **shared underlying pool** (`sign-in-with-chatgpt.md`, `profiles-and-sessions.md`), **not** real-time RPC reflection, propagation lag, or app-cap visibility. Also unverified whether `account/rateLimits/read` works under SIWC `env_key` mode. | Keep `Unverified` until **S04** before/after delta test. |
| **A12** | Models in one provider have independent quotas | Unverified (likely false generally) | **Refuted for OpenAI's primary subscription pool** by official docs (`pricing.md`, `profiles-and-sessions.md`, `sign-in-with-chatgpt.md`): ChatGPT, Codex, Excel, and SIWC apps share a single allowance across models (varying credit/burn multipliers). Secondary `limitId` exceptions (if any) must be verified live. | Candidate for **`Refuted` (for primary pool)** / `Scoped` after checking `rateLimitsByLimitId` in **S04**. |
| **A13** | Provider-side budget overshoot can always be prevented locally | Unverified (false as a hard guarantee) | **Strongly refuted** by `E1` docs: (1) SIWC forbids `max_output_tokens` and `max_tool_calls`; (2) tokens ≠ linear %; (3) out-of-band ChatGPT/Codex/app usage depletes the same shared bucket; (4) `429` can arrive mid-stream; (5) SSE abort billing impact is undocumented; (6) ChatGPT credit overage toggle is invisible to client. | Candidate for **`Refuted`** as a hard guarantee (design must use fail-safe admission + local ledger + explicit limits). |

---

## 6. Key Cross-Cutting Risks & Unknowns (OpenAI)

1. **No SIWC native quota endpoint:** Blocks deterministic Scenario A (`< 40%` gate) and Scenario F (`resetsAt` pause) unless Codex `account/rateLimits/read` works reliably as a quota probe AND reflects SIWC consumption (A10).
2. **SIWC Terms §3.1 vs. multi-account workflows:** Multi-account storage is fine; **automatic account rotation/splitting to bypass limits is forbidden.** Also requires explicit opt-in for background/unattended workflows and forbids acting as a general-purpose API proxy.
3. **ChatGPT overage credit invisibility:** Even without `OPENAI_API_KEY`, a user who enabled credit use + 100% app cap + auto-purchase in `ChatGPT Settings > Usage` could silently incur credit charges after hitting included limits.
4. **SIWC `preview-limitations.md` API friction:** Rejects `max_output_tokens`, `max_tool_calls`, `temperature`, `top_p`, `background`, `previous_response_id` (HTTP), `role: "system"`, `tool_search`, `programmatic_tool_calling`, and requires namespaced/`additional_tools` function declarations.
5. **Exact `GET /v1/models` schema mismatch:** SIWC docs show `.models[]` with `.slug` and `.visibility`, NOT the classic OpenAI API `.data[]` with `.id`.
6. **Headless VM transfer caveat:** `self-hosted-vms.md` explicitly notes host-specific usage attribution and revocation for transferred sessions are not yet available, and rotating refresh tokens forbid dual-host concurrent refresh.
7. **Unverified HTTP headers on SIWC responses:** Unknown whether `POST /v1/responses` returns `x-ratelimit-*` or `Retry-After` headers on `200`/`429`.
8. **Codex `account/rateLimits/read` auth compatibility:** Unverified whether `account/rateLimits/read` works in SIWC `env_key` (`requires_openai_auth=false`) or experimental `chatgptAuthTokens` mode, or requires full Codex-managed `chatgpt` login (which OpenAI docs recommend migrating away from for apps).
9. **Help/docs minor eligibility inconsistency:** `quickstart.md` emphasizes Plus & Pro, while `learn.chatgpt.com/docs/sign-in-with-chatgpt.md` and Help Center `20001542` also mention Go and Business (and workspace admin enablement).

---

## 7. Proposed Verification Checks / Executable Spike Inputs (S01–S04)

*(Do NOT execute during Phase 0 research; inputs for the subsequent authorized spike phase.)*

### S01 — SIWC Dynamic Registration, Headless Auth & Minimal Streaming Inference (`A01`, `A07`)
- **Preconditions:** Dedicated test ChatGPT Plus/Pro account (not production/work if avoidable); inspect `Settings > Usage` beforehand (ensure credit overage is **OFF** and app cap `< 100%` during testing); confirm local Rust/curl throwaway environment inside `research/spikes/`.
- **Checks:**
  1. Run dynamic registration (`client_id=dynamic_agent_client`, `agent_name_hint="bifrost_spike"`, `ext_agent_host_id="urn:uuid:<uuid>"`, `redirect_uri="http://127.0.0.1:<ephemeral-port>/auth/callback"`, full scopes, `resource="https://api.openai.com/v1"`, PKCE `S256`). Test via SSH `-L` port-forward from a headless Linux host to verify headless loopback flow without credential copying.
  2. Verify callback returns issued `client_id` (`oaiapp_…`), exchange code, validate ID token JWKS/claims (`iss`, `aud`, `exp`, `nonce`, `sub`), confirm `chatgpt.tokens.use.direct` is present in granted `scope`.
  3. Record (redacted) token response keys — specifically capture the exact type/format of `earliest_refresh_at` and confirm `expires_in`.
  4. Send minimal `POST https://api.openai.com/v1/responses` (`store: false`, `stream: true`, `instructions: "..."`, single user item). Capture **full HTTP response headers** (check for any `x-ratelimit-*`, `openai-*`, `retry-after`, `x-request-id` headers), SSE event types, and whether `response.completed` includes `usage` + `output_tokens_details.reasoning_tokens`.
  5. Test explicit refresh (`grant_type=refresh_token`) and confirm rotating replacement + verify file permissions (`0600`) and atomic write.
  6. Test client-side SSE abort mid-stream and record whether subsequent usage counters shift.

### S02 — Model Discovery, Tool Calling, System Instructions & Reasoning Params (`A02`, `A06`, `A08`)
- **Checks:**
  1. Call `GET https://api.openai.com/v1/models` with the SIWC Bearer token. Save raw redacted structure (confirm `.models[]` vs `.data[]`, inspect all fields including hidden entries where `visibility != "list"`). Compare against the account's visible ChatGPT web & Codex model pickers (especially `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`).
  2. Test system instruction forms: (a) top-level `instructions`, (b) `{ role: "developer", ... }`, and (c) confirm `{ type: "message", role: "system" }` fails as documented.
  3. Test function/tool calling schemas: (a) flat top-level `tools: [{ type: "function", ... }]`, (b) namespaced function tool, (c) `additional_tools` input item, (d) `strict: true` JSON schema, (e) multi-turn round-trip returning `function_call_output` with `call_id` (`store: false`, full `input` replay). Confirm `tool_search` and `max_output_tokens` fail with `400 subscription_sharing_unsupported_capability` and inspect exact `error.param`.
  4. Test `reasoning: { effort: "low" | "medium" | "high" | "xhigh" | "max" }` on an entitled model (`gpt-6.3-astra` / `gpt-6.2-sol`) and check acceptance vs rejection. Test `text.format` (JSON schema structured output) if required by `bifrost`.

### S03 — Multi-Account Isolation & Revocation (`A07`, Scenario I)
- **Checks:**
  1. Register two distinct accounts (or two workspaces under one email, if available) using the **same** `ext_agent_host_id`, separate `0600` credential records, and separate refresh locks. Confirm distinct issued `client_id`s and confirm `GET /v1/models` reflects each account's entitlements independently.
  2. Test returning sign-in with `id_token_hint` (no `agent_name_hint`), verify workspace remains bound to original `client_id`.
  3. Test `revocation_endpoint` (`/api/accounts/oauth/revoke`) on one registration; verify HTTP `200` and verify the second registration remains unaffected.
  4. Verify concurrent `flock`/serialized refresh prevents `refresh_token_reused` when two processes refresh the same account simultaneously.

### S04 — Codex App-Server Quota Bridge & Cross-Path Metering (`A09`, `A10`, `A12`, `A13`)
- **Preconditions:** Install current `codex` CLI (check version `>= 0.159.0`); run `codex app-server generate-json-schema --out ./schemas` (in scratch/spike dir, do not commit bloat) to pin exact RPC schemas.
- **Checks:**
  1. **Mode A (`openai_chatgpt_plan` SIWC `env_key` mode):** Start `codex app-server --listen stdio://` with `env_key="ACCESS_TOKEN"` and `requires_openai_auth=false`. Call `initialize` → `initialized` → `account/read`, `model/list`, `account/rateLimits/read`, `account/usage/read`. Record exact responses/errors (confirm whether `account/rateLimits/read` works or rejects non-Codex auth).
  2. **Mode B (Codex-managed `chatgpt` login in isolated `CODEX_HOME`):** Authenticate with the same test account; capture raw `account/rateLimits/read` output (exact `limitId` keys, `primary` vs `secondary` `windowDurationMins`, `resetsAt`, `usedPercent`, `planType`, `credits`, `rateLimitReachedType`).
  3. **Cross-path delta test (core A10 test):** Record baseline `account/rateLimits/read`. Execute a bounded burst of native SIWC `POST /v1/responses` calls (e.g., on `gpt-6.3-astra` / `gpt-6.2-sol`). Poll `account/rateLimits/read` immediately and after 1m / 5m. Record whether `usedPercent` shifts, which `limitId` moves, and the propagation lag.
  4. **Shared-bucket test (core A12 test):** Compare `rateLimitsByLimitId` keys before/after calling two different models (e.g., `gpt-6.3-astra` vs `gpt-6.2-sol` vs `gpt-6-luna`) to confirm whether they hit the exact same bucket or expose any separate model-level bucket.
  5. **App-cap test (optional):** Temporarily lower app weekly limit in `Settings > Usage > App limits` to observe whether `account/rateLimits/read` exposes the app cap or only the overall plan bucket; observe exact `429` JSON body & headers if triggered (do not exhaust production quota).
  6. **Footprint check:** Record RSS memory & idle CPU of `codex app-server` on headless Linux target (or comparable Linux container) to inform the modular-monolith hardware budget.
  7. Check `turn/interrupt` behavior and confirm `account/chatgptAuthTokens/refresh` (~10s timeout) only if evaluating `chatgptAuthTokens` experimental mode.

---

## 8. Primary Sources Index (All Accessed `2026-12-21`)

1. `https://developers.openai.com/siwc.md` — SIWC index
2. `https://developers.openai.com/siwc/quickstart.md` — SIWC quickstart & OSS eligibility
3. `https://developers.openai.com/siwc/request-client-id.md` — Commercial partner OAuth client lifecycle
4. `https://developers.openai.com/siwc/ui-ux-guidelines.md` — Required UX disclosures & Settings links
5. `https://developers.openai.com/siwc/account-security-notification.md` — OIDC Back-Channel Logout (partner apps)
6. `https://developers.openai.com/siwc/website.md` — Standard OIDC / JWKS validation reference
7. `https://developers.openai.com/siwc/token-sharing-open-source.md` — OSS ChatGPT plan usage overview, client vs host ID
8. `https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md` — Dynamic registration, PKCE, parameters, credential file format
9. `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md` — Multi-account, reauth, revocation, refresh, 5h shared limit
10. `https://developers.openai.com/siwc/token-sharing-open-source/token-reference.md` — Token response fields, lifetimes (1h / 30d), JWT claims
11. `https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference.md` — `GET /v1/models` & `POST /v1/responses` SSE streaming
12. `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md` — Forbidden parameters/tools, `instructions` requirement, Codex app-server behavior
13. `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md` — Admission statuses, structured error codes, refresh errors, disconnection
14. `https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server.md` — Running `codex app-server` with SIWC `env_key="ACCESS_TOKEN"`
15. `https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms.md` — Headless VM host ID & SSH credential transfer procedure
16. `https://auth.openai.com/.well-known/openid-configuration` — Live public OIDC discovery JSON
17. `https://openai.com/policies/sign-in-with-chatgpt-terms/` — Sign in with ChatGPT Terms (effective `2026-11-04`)
18. `https://learn.chatgpt.com/docs/app-server.md` — Codex App Server protocol, lifecycle, `model/list`, `turn/interrupt`, `auth`, `account/rateLimits/read`, `account/usage/read`
19. `https://learn.chatgpt.com/docs/auth.md` — Codex authentication modes, `cli_auth_credentials_store`, headless login (device code beta, SSH forward, copy `auth.json`)
20. `https://learn.chatgpt.com/docs/config-file/config-reference.md` — `CODEX_HOME`, `model_provider`, `config.toml` rules
21. `https://learn.chatgpt.com/docs/models.md` — Official GPT-6.3 Astra / 6.2 Sol / 6.1 Terra / 6 Luna model cards
22. `https://learn.chatgpt.com/docs/pricing.md` — Shared allowance, 5h vs weekly windows, speed multipliers, credit rate cards
23. `https://learn.chatgpt.com/docs/sign-in-with-chatgpt.md` — User-facing SIWC usage caps, Business admin controls, OSS partner list
24. `https://help.openai.com/en/articles/20001542` — Help Center: Using your ChatGPT plan in other apps and sites (credit overage toggles & app caps)
25. `https://developers.openai.com/api/docs/guides/latest-model.md` — GPT-6.3 Astra API guide
26. `https://developers.openai.com/api/docs/guides/reasoning.md` — Responses API `reasoning.effort` & `reasoning.mode`
27. `https://developers.openai.com/api/docs/guides/function-calling.md` — Responses API function/custom tool calling
28. `https://developers.openai.com/api/docs/guides/streaming-responses.md` — SSE semantic streaming events
29. `https://developers.openai.com/api/reference/resources/responses/methods/cancel.md` — `POST /responses/{response_id}/cancel` (`background: true` requirement)
