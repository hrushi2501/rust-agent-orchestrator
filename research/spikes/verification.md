# Independent Verification Report — Phase 0 (R01 / R02) Research

- **Date:** 2026-12-21
- **Verifier:** `@verifier` (Independent Verification Worker, fresh context)
- **Scope:** Phase 0 documentation-only feasibility research across all four worker reports:
  1. [openai/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/openai/research.md) — Worker A (`openai-researcher`, board #7)
  2. [google/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/google/research.md) — Worker B (`google-researcher`, board #6)
  3. [anthropic/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/anthropic/research.md) — Worker C (`anthropic-researcher`, board #8)
  4. [account-isolation/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/account-isolation/research.md) — Worker D (`isolation-architect`, board #5 + follow-up edit #10)
- **Verification Method:** Independent direct HTTP `GET` fetches of **94/95** primary official documentation/spec/legal URLs on `2026-12-21` (read-only, unauthenticated; no OAuth logins, no AI inference calls, no credential extraction, no `agy usage` or authenticated CLI runs, no installs). One URL (`https://man7.org/linux/man-pages/man7/keyrings.7.html`) timed out on read and was cross-checked via web search results referencing `man7.org` / `kernel.org`.
- **Stage:** **Final Post-Correction Report (Round 1 Complete)** — all targeted corrections verified independently against edited files.

---

## 1. Executive Summary & Overall Verdicts

| Report | Worker | Initial Verdict | Final Post-Correction Verdict | Key Audit Notes |
|---|---|---|---|---|
| `research/spikes/openai/research.md` | Worker A (`openai-researcher`) | `REQUIRES CORRECTION` *(2 minor items)* | **`PASS WITH LIMITATIONS`** | Both Round 1 patches verified (#12): quote attribution separated at line 395 (`profiles-and-sessions.md` vs `pricing.md`), Scenario **I** reclassified at line 563 to `ENFORCEABLE AT ADMISSION TIME` (internal HTTP/vault routing) / `BEST-EFFORT` (same-UID external `codex app-server` subprocesses without OS sandboxing). Remaining items are genuine live-spike unknowns (`S01–S04`, e.g., `A01`, `A02`, `A08`, `A10`). |
| `research/spikes/google/research.md` | Worker B (`google-researcher`) | `PASS WITH LIMITATIONS` | **`PASS WITH LIMITATIONS`** | All P0 URLs, versions (`hub 2.42.0`, `cli 1.5.30`, `sdk 0.1.24`, `gemini-helium`), Antigravity ToS verbatim clauses, model slugs, changelog fixes (`v1.1.3`, `v1.5.22`, `v1.5.25`, `v1.5.27`, `v1.5.28`, `v1.5.30`), `useG1Credits`, `excludeDefaultComponents`, fail-open hooks, and AI Studio credits verified directly. Limitations are documented unknowns/minor attribution notes (`usage_update` lives in `changelog.md`/`session-usage.md`, not `ide/extensions/acp.md`; one citation points to a local built-in reference file). |
| `research/spikes/anthropic/research.md` | Worker C (`anthropic-researcher`) | `PASS WITH LIMITATIONS` | **`PASS WITH LIMITATIONS`** | Exceptional primary-source fidelity on Terms/AUP evolution, `legal-and-compliance` vs `agent-sdk/overview` vs `support 13189465` tension, Linked Billing exclusions, `--bare` future default, Fable `-p` silent usage-credit billing, 3 diverging quota schemas, and `CLAUDE_CONFIG_DIR` vs `~/.config/anthropic`. Verifier additionally fetched `https://claude.com/pricing` directly and confirmed Ultra `$200/mo`, no 5h limit, `10x Pro` weekly, `$200/mo` API credits. |
| `research/spikes/account-isolation/research.md` | Worker D (`isolation-architect`) | `REQUIRES CORRECTION` *(stale refs & consistency)* | **`PASS WITH LIMITATIONS`** | All 5 Round 1 patches verified (#13): Worker B/C labels corrected (lines 69, 70, 463), stale `S07` references updated to `S09`/`S06`/`S10` (lines 30, 141, 214, 389, 401), `A12` row aligned to `Refuted at E1 (primary pools)` (line 33), Scenario D & I detailed breakdowns aligned with #6/#7/#8 (lines 356, 361–362, 401), and `howtocorrupt.html` §2.2 / `fork()` wording tightened (lines 59, 216). |

> **Ready for consolidation?** **YES** — all 4 reports are now **`PASS WITH LIMITATIONS`** with **ZERO** remaining `REQUIRES CORRECTION` or `REJECTED` items. Remaining items are strictly (a) live-execution unknowns (`REQUIRES EXPERIMENT` / `S01–S10`), (b) Anthropic legal/policy clarification (`A05`), (c) terminology harmonization in consolidation (Scenarios **B/D/G**), and (d) assigning final non-overlapping spike IDs to resolve the `S07`/`S08` overlap between Workers B and C.

---

## 2. Verification Responsibilities Audit (1–11)

### 2.1 Primary Source Inspection (Resp. #1 & #2)

Directly fetched and inspected on `2026-12-21` (HTTP `200`, 94 of 95 URLs; 1 timeout on `man7.org/linux/man-pages/man7/keyrings.7.html` verified via search):

- **OpenAI (verified verbatim):** `auth.openai.com/.well-known/openid-configuration`, `siwc/quickstart.md`, `siwc/token-sharing-open-source.md`, `sign-in.md`, `profiles-and-sessions.md`, `token-reference.md`, `models-and-inference.md`, `preview-limitations.md`, `errors-and-recovery.md`, `codex-app-server.md`, `self-hosted-vms.md`, `openai.com/policies/sign-in-with-chatgpt-terms/`, `learn.chatgpt.com/docs/app-server.md`, `models.md`, `pricing.md`, `auth.md`, `sign-in-with-chatgpt.md`, `help.openai.com/en/articles/20001542`, `responses/methods/cancel.md`, `ui-ux-guidelines.md`, `latest-model.md`.
- **Google / Antigravity (verified verbatim):** `antigravity.google/api/releases.json`, `terms/`, `docs/plans.md`, `pricing/`, `workspace.md`, `install.md`, `cli/headless.md`, `cli/reference.md`, `cli/commands/usage.md`, `cli/statusline.md`, `cli/credits.md`, `cli/acp.md`, `ide/extensions/acp.md`, `models.md`, `business/models.md`, `changelog.md`, `hooks.md`, `sandbox.md`, `subagents.md`, `sdk/authentication.md`, `settings.md`, `permissions.md`, `aistudio.google.com/docs/google-ai-plans`, `google-ai-plan-in-other-apps`, `support.google.com/googleone/answer/16287445`, `agentclientprotocol.com/rfds/{quotas-and-limits,client-system-prompt,session-usage}.md`. Also verified local reference `/Users/hrushi.2501/.gemini/antigravity-cli/builtin/skills/antigravity_guide/references/plans-and-billing.md` exists and matches.
- **Anthropic (verified verbatim):** `code.claude.com/docs/en/{legal-and-compliance,authentication,headless,cli-reference,env-vars,model-config,errors,statusline}.md`, `agent-sdk/{overview,python,typescript}.md`, `changelog.md` (spot-checked `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`), `platform.claude.com/docs/en/{api/rate-limits,models/overview,api/models/list,manage-claude/oauth-apps/linked-billing,manage-claude/oauth-apps/sign-in-with-claude}.md`, `support.claude.com/en/articles/{13189465,12429409,11647753,11145838,11049741}`, `anthropic.com/legal/{consumer-terms,commercial-terms,aup,linked-billing-terms}`, and **`https://claude.com/pricing`** (fetched live by verifier).
- **Standards & OS Manuals (verified verbatim unless noted):** `rfc9700.txt`, `rfc8252.txt`, `rfc7636.txt`, `rfc8628.txt`, `draft-ietf-oauth-v2-1/` (`draft-ietf-oauth-v2-1-18`, updated `2026-12-11`), `openid-connect-core-1_0.html` (§5.7), `sqlite.org/{wal,lang_transaction,pragma,howtocorrupt,isolation}.html`, `systemd-creds.html`, `c2sp.org/age`, `rfc6585.txt`, `rfc9110.txt`, `git-worktree`, `landlock.html`, `bubblewrap/main/README.md`, `prctl.2.html`, `secret-service/latest/`. (`keyrings.7.html` timed out; `maxkeys=200`, `maxbytes=20000` confirmed via web search referencing `man7.org` / `kernel.org`.)

**Citation mismatches / minor issues caught:**
1. **`openai/research.md:395`** — **RESOLVED (`PASS` post-correction #12):** Previously attributed verbatim quote `"The five-hour usage limit does not apply for Pro users"` to both `profiles-and-sessions.md` and `pricing.md`; now quotes `profiles-and-sessions.md` verbatim and `pricing.md` verbatim (`"Pro plans currently have no five-hour limit."`).
2. **`account-isolation/research.md:59, 216`** — **RESOLVED (`PASS` post-correction #13):** Now accurately cites `sqlite.org/howtocorrupt.html` §2.2 ("POSIX advisory locking") and its separate `fork()` section without implying the literal token `fcntl` appears verbatim in `howtocorrupt.html`.
3. **`google/research.md:143, 308, 434`** — `PASS WITH LIMITATIONS` (minor attribution note, no edit required): Lists `usage_update` context-window streaming alongside `ide/extensions/acp.md`, whereas the literal string `usage_update` appears in `changelog.md` (`v1.5.8`) and `agentclientprotocol.com/rfds/session-usage.md`, not in `ide/extensions/acp.md`.
4. **`google/research.md:486`** — `PASS WITH LIMITATIONS`: Cites a local built-in skill file (`/Users/hrushi.2501/.gemini/antigravity-cli/builtin/skills/antigravity_guide/references/plans-and-billing.md`), which exists and matches verbatim, though it is a local environment artifact rather than a public web URL (corroborated by `workspace.md` and `changelog.md` `v1.5.30` informational-groups fix).
5. **`anthropic/research.md:44, 59, 574`** — `PASS WITH LIMITATIONS` (resolved by verifier!): Honestly marked Ultra `$200/mo` and `$200` API credit as search-summary-derived; verifier directly fetched `https://claude.com/pricing` and **confirmed** both verbatim (`Ultra ... $200 Per month ... No 5-hour limit ... 10x Pro usage every week ... $200 a month in API credits, up from $100 on Max`). Note: `"renamed from Max 5x / Max 20x"` does not appear verbatim on `support 11049741` today (corroborated via secondary web sources).

### 2.2 Dates, Versions, Model IDs & Current Provider Policies (Resp. #3)

| Check | Claimed | Independently Verified (`2026-12-21`) | Verdict |
|---|---|---|---|
| OpenAI SIWC Terms effective date | `2026-11-04` | `Effective: November 4, 2026` | `PASS` |
| OpenAI models & Codex CLI floor | `gpt-6.3-astra`, `gpt-6.2-astra`, `gpt-6-astra`, `gpt-6.2-sol`, `gpt-6.1-sol`, `gpt-6.1-terra` (`>=0.159.0`), `gpt-6-luna` | All 7 slugs + `0.159.0` floor verified verbatim in `learn.chatgpt.com/docs/models.md` | `PASS` |
| OpenAI Pro pricing tiers & multipliers | Pro `$100/$200/$500/mo`; Fast `2x/2.5x`, Ultrafast `6x/8x`; `gpt-6.3-astra` output `1,000` vs `gpt-6-luna` `12.5` credits | All verified verbatim in `learn.chatgpt.com/docs/pricing.md` (`Plans at $100, $200, or $500 USD per month`) | `PASS` |
| Google releases (`releases.json`) | Hub `2.42.0`, CLI `1.5.30`, SDK `0.1.24`, `gemini-helium` (`2026-12-18`) | Verified verbatim in `antigravity.google/api/releases.json` | `PASS` |
| Google model slugs | `gemini-helium-*` (NO `4`), `gemini-4-neon-*`, `gemini-4-carbon-*`, `gemini-4-hydrogen-*`, `gemini-pro-orchestrator*`, `gemini-3.1-pro-high` (CLI) vs `gemini-3.1-pro-preview` (Enterprise), `claude-{sonnet,opus}-5-5-*` | All verified verbatim across `models.md`, `cli/headless.md`, `business/models.md` | `PASS` |
| Google Ultra 3rd-party pilot | Ends `2027-01-09`, 7 listed apps, T3 Code uses `agy acp` | Verified verbatim in `aistudio.google.com/docs/google-ai-plan-in-other-apps` | `PASS` |
| Google monthly Cloud credits | `$10/mo` Pro, `$40/mo` Ultra 5x, `$100/mo` Ultra 20x; Prepay deposit (usually ≥`$5`) | Verified verbatim in `aistudio.google.com/docs/google-ai-plans` | `PASS` |
| Anthropic Terms/AUP dates | Consumer `Oct 8, 2025`; Commercial `Jun 17, 2025`; AUP `Dec 8, 2026`; Linked Billing Beta `Nov 10, 2026`; Usage credits expiry `Dec 7, 2026` | All 5 dates verified verbatim on fetched HTML pages | `PASS` |
| Anthropic model IDs & pricing | `claude-fable-5-2` (`$8/$40`), `claude-opus-5-5` (`$4/$20`), `claude-sonnet-5-5` (`$2/$10`), `claude-haiku-5-5` (from `$0.10/$0.50`); Sonnet 4.6 left picker `Dec 17, 2026` | All verified verbatim in `models/overview.md` and `model-config.md` | `PASS` |
| Anthropic key CLI version gates | `v2.1.242` (keyless Console), `v2.1.268` (`configDirectory`), `v2.1.285` (`allowedProviders` & `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`), `v2.1.318` (`loginExpiresAt` & subagent `switchModelsOnFlag`), `v2.1.341` (`--allow-account-switch`), `v2.1.353` (`earlier_results`) | All verified verbatim in `authentication.md`, `cli-reference.md`, `env-vars.md`, `headless.md`, `model-config.md` | `PASS` |
| RFC / Draft dates & BCP numbers | RFC 9700 (BCP 240, Jan 2025), RFC 8252 (BCP 212, Oct 2017), RFC 7636 (Sep 2015), RFC 8628 (Aug 2019), `draft-ietf-oauth-v2-1-18` (Dec 2026) | All verified (`draft-ietf-oauth-v2-1-18` updated `2026-12-11`; BCP 240/212 confirmed via IETF/RFC references) | `PASS` |

### 2.3 Direct Subscription Inference vs. CLI/App-Server vs. API Billing (Resp. #4)

- **OpenAI:** `PASS` — Cleanly separates native SIWC direct HTTP/SSE (`POST /v1/responses`, `store: false`, `stream: true`, `chatgpt.tokens.use.direct`) from Codex `app-server` (`openai_chatgpt_plan` `env_key` mode vs managed `chatgpt` auth) and from Platform API billing (`OPENAI_API_KEY`). Properly flags **purchased ChatGPT credits overage** (`help.openai.com/en/articles/20001542`) as distinct from `OPENAI_API_KEY`.
- **Google / Antigravity:** `PASS` — Cleanly establishes that **Google AI Pro does NOT grant raw subscription-backed Gemini API access**, raw OAuth extraction/proxying is barred by `antigravity.google/terms/`, unmodified `agy -p` / `agy acp` is permitted, Python SDK lacks consumer OAuth, and `$10/$40/$100` Cloud credits require a separate Prepay Cloud Billing account.
- **Anthropic:** `PASS` — Cleanly distinguishes prohibited consumer OAuth extraction/proxying/Agent SDK third-party login from the nuanced unmodified `claude` binary carve-out (`legal-and-compliance.md`), `support 13189465` discretionary usage-credit risk, future `--bare` `-p` default breaking OAuth, and Linked Billing (`user-profiles-billing-2026-10-01`) excluding subscription-only orgs.

### 2.4 Multi-Account Support: Documented vs. Inferred (Resp. #5)

- **OpenAI:** `PASS` — Separate `(client_id, sub)` registration isolation IS officially documented (`profiles-and-sessions.md`), `CODEX_HOME` isolates Codex state, and `ext_agent_host_id` is documented (`urn:ietf:params:oauth:jwk-thumbprint:...`, `urn:uuid:...`, `did:key:...`). **Policy ban confirmed verbatim** in SIWC Terms §3.1: *"Creating multiple accounts, splitting usage, rotating accounts, or otherwise bypassing usage limits."*
- **Google / Antigravity:** `PASS` — Verified absence of `AGY_CONFIG_DIR`, `AGY_HOME`, or `--profile` in `cli/reference.md` and `changelog.md`. Correctly classifies unofficial `AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1` as `E0` (not in official docs) and OS-user/`HOME` isolation as `INCONCLUSIVE` pending `S06`.
- **Anthropic:** `PASS` — `CLAUDE_CONFIG_DIR` is officially documented for work+personal separation and redirects `0600` `.credentials.json`, **while** keyless Console `user_oauth` profiles live under `~/.config/anthropic` (not isolated by `CLAUDE_CONFIG_DIR`).

### 2.5 Quota Mechanisms Applied to Proposed Auth Mode (Resp. #6)

- **OpenAI:** `PASS` — Correctly notes native SIWC OAuth has **zero** documented pre-flight quota endpoint (only reactive `429`), while Codex `account/rateLimits/read` is documented under Codex ChatGPT auth (`A10` cross-visibility and `openai_chatgpt_plan` `env_key` compatibility remain `REQUIRES EXPERIMENT` in `S04`).
- **Google / Antigravity:** `PASS` — Correctly distinguishes `agy usage --json` (`v1.5.22+`, unavailable with `GEMINI_API_KEY`, standalone JSON schema unpublished -> `REQUIRES EXPERIMENT` in `S07`), `statusLine` `quota` map (documented schema), and ACP `usage_update` (context window only — NOT account quota; `quota/status` remains an ACP RFD).
- **Anthropic:** `PASS` — Correctly documents **all three diverging reactive schemas** verified verbatim: Python SDK `RateLimitInfo` (`utilization` `0.0–1.0`, `rate_limit_type`, `overage_*`, snake_case), TS SDK `SDKRateLimitEvent` (`resetsAt` camelCase, `errorCode: "credits_required"`, `overageEnabled`, omits `rateLimitType`), and CLI `statusline` (`used_percentage` `0–100`, only after 1st API response, omits Opus/Sonnet/Fable keys).

### 2.6 Quota Percentage Scope Verification (Resp. #7)

- **OpenAI:** `PASS` — Account-wide shared 5h (Plus/Business only; Pro is weekly-only) + weekly window across ChatGPT, Codex, Excel, and all SIWC apps, **plus** per-`client_id` app weekly cap (`Settings > Usage > App limits`, cap not reserved pool!). Speed multipliers (`2x–8x`) and 80x credit card range confirm non-linearity.
- **Google / Antigravity:** `PASS` — Shared model-group allowances (Gemini Neon/Carbon/Helium/Hydrogen share one Gemini pool; Claude/GPT separate group) with 5h + weekly on paid Pro/Ultra, weekly-only on Free/Plus, and **no consumer 5h/weekly resets** on Workspace Team/PAYG. Non-linear dynamic work-based metering confirmed.
- **Anthropic:** `PASS` — Account-wide `five_hour` (absent on verified Ultra) + `seven_day` shared across `claude.ai`/Desktop/Duet/Claude Code, **plus** separate model-family weekly caps (`seven_day_opus`, `seven_day_sonnet`, and documented Fable weekly cap whose `rate_limit_type` string is undocumented).

### 2.7 Invented / Unverifiable Identifiers Audit (Resp. #9)

Every flagged high-risk identifier was checked directly against primary docs:

| Identifier / Claim | Report | Direct Verification Result | Status |
|---|---|---|---|
| `OAuth 2.1 draft-18` (`draft-ietf-oauth-v2-1-18`) | D | Datatracker page shows `draft-ietf-oauth-v2-1-18`, last updated `2026-12-11` | `PASS` |
| `RFC 9700` (BCP 240, §4.14), `RFC 8252` (BCP 212, §7.3), `RFC 7636`, `RFC 8628`, `RFC 6585` §4, `RFC 9110` §10.2.3 | D | All fetched from `rfc-editor.org` verbatim (BCP numbers confirmed via IETF refs) | `PASS` |
| `ext_agent_host_id`, `jwk-thumbprint` (RFC 9278), `urn:uuid` (RFC 9562), `did:key`, `force_reconsent` | A | All verified verbatim across `token-sharing-open-source.md`, `sign-in.md`, `errors-and-recovery.md` | `PASS` |
| `earliest_refresh_at`, `per_user_salt`, `openai_chatgpt_plan`, `requires_openai_auth=false`, `supports_websockets=false` | A | All verified verbatim in `token-reference.md` and `codex-app-server.md` | `PASS` |
| `gpt-6.3-astra`, `gpt-6.2-astra`, `gpt-6-astra`, `gpt-6.2-sol`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6-luna` | A | All 7 slugs verified verbatim in `learn.chatgpt.com/docs/models.md` | `PASS` |
| `useG1Credits` | B | Verified verbatim in `cli/reference.md` (boolean, default `false`) | `PASS` |
| `excludeDefaultComponents` | B | Verified verbatim in `docs/subagents.md` (boolean, default `false`) | `PASS` |
| `gemini-helium-*`, `gemini-4-neon-*`, `gemini-4-carbon-*`, `gemini-4-hydrogen-*`, `gemini-3.1-pro-preview`, `claude-{sonnet,opus}-5-5-*` | B | All verified verbatim in `models.md`, `cli/headless.md`, `business/models.md` | `PASS` |
| `AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1` | B | Explicitly marked `E0` / *not in official docs*; confirmed absent from `changelog.md` | `PASS` *(honestly labeled E0)* |
| `switchModelsOnFlag` | C | Verified verbatim in `model-config.md` | `PASS` |
| `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK` | C | Verified verbatim in `env-vars.md` (`v2.1.285+`) and `model-config.md` | `PASS` |
| `anthropic-ratelimit-{requests,tokens,input-tokens,output-tokens}-{limit,remaining,reset}` | C | Verified verbatim in `platform.claude.com/docs/en/api/rate-limits.md` | `PASS` |
| `anthropic-ratelimit-unified-overage-status`, `anthropic-ratelimit-unified-representative-claim` | C | Verified verbatim in `code.claude.com/docs/en/errors.md` | `PASS` |
| `user-profiles-billing-2026-10-01` | C | Verified verbatim in `linked-billing.md` | `PASS` |
| `Landlock` Linux `5.13` / truncate `6.2` (ABI v3) / TCP net `6.7` (ABI v4) | D | `5.13` in `landlock.html`; `6.2` ABI v3 & `6.7` ABI v4 confirmed via kernel/Landlock references | `PASS` |
| `SQLite` `BEGIN IMMEDIATE`, `WAL`, `SQLITE_BUSY_SNAPSHOT`, `synchronous=NORMAL/FULL` | D | All verified verbatim in `sqlite.org/*.html` | `PASS` |
| `howtocorrupt.html` §2.2 POSIX advisory locking | D | Initial draft wrote literal `"fcntl"`; **RESOLVED in #13** to `"POSIX advisory locking"` + separate `fork()` section | `PASS` *(post-correction)* |

**Result:** **ZERO fabricated model IDs, endpoints, CLI flags, OAuth scopes, or RFC/draft numbers** found across all 4 reports.

### 2.8 Evidence Ceiling Check — No E2/E3 Mislabeling (Resp. #10)

- Checked all four reports for `\bE[23]\b`. Every occurrence is strictly inside legend/disclaimer text explicitly stating `E2/E3` are **never claimed**.
- **Verdict:** **`PASS`** across all 4 reports.

### 2.9 Provider Auth, Usage & Distribution Restrictions Compliance (Resp. #11)

- **OpenAI:** `PASS` — Recommends official `dynamic_agent_client` SIWC OSS flow (no secret, free, local user-controlled storage, consistent `agent_name_hint`, explicit opt-in for background workflows, no generic API proxy, no automatic account rotation per §3.1, notes Codex app-server auth barred for commercial/hosted services).
- **Google / Antigravity:** `PASS` — Explicitly bars raw OAuth extraction/proxying per ToS; scopes subscription path strictly to unmodified `agy -p` / `agy acp`; keeps Ultra 7-app pilot separate.
- **Anthropic:** `PASS` — Explicitly prohibits direct consumer OAuth replay/spoofing/proxying and third-party Agent SDK `claude.ai` login; honestly flags unmodified `claude -p` as a policy gray area requiring written Anthropic confirmation before public OSS promises.
- **Cross-Provider (`account-isolation`):** `PASS` — Enforces `account_switch_policy = explicit_only`, rejects rate-limit-evasion rotation, mandates `env_clear()` and explicit `BillingMode`.

---

## 3. Cross-Report Contradictions & Reconciliation Matrix (Resp. #8)

### 3.1 Scenario A–I Classification Comparison (All 4 Reports — Final Post-Correction)

| Scenario | Worker A (OpenAI) | Worker B (Google) | Worker C (Anthropic) | Worker D (Cross-Provider) | Contradiction / Delta Analysis |
|---|---|---|---|---|---|
| **A** (`Astra < 40%`) | `REQUIRES EXPERIMENT` (Codex: admission-time; SIWC native: `NOT SUPPORTED`) | `REQUIRES EXPERIMENT` (A/B note) | N/A | `ENFORCEABLE AT ADMISSION TIME` *(conditional on observability)* | **Aligned in substance** — conditional on `S04`/`A10` (OpenAI) & `S07`/`A11` (Google). |
| **B** (`Opus < 50%` w/ approval) | N/A | `REQUIRES EXPERIMENT` (A/B note) | `BEST-EFFORT` (+ `REQUIRES EXPERIMENT`) | `ENFORCEABLE AT ADMISSION TIME` *(conditional on observability + A05)* | **Remaining framing tension (not factual error):** Worker C stresses reactive-only cold-start & TS schema omission (cached reading may be stale); Worker D emphasizes admission-time guard structure. Consolidate as: *admission-time guard over potentially stale reactive data (`BEST-EFFORT` until pre-flight source exists).* |
| **C** (`≤2 concurrent Helium`) | `ENFORCEABLE AT ADMISSION TIME` (local) / `BEST-EFFORT` (account-wide) | `STRICTLY ENFORCEABLE` (harness-launched) / `BEST-EFFORT` (internal subagents/swarms) | N/A | `STRICTLY ENFORCEABLE` (local; OS-verified teardown) | **Aligned in substance** — Worker B adds caveat that internal `invoke_subagent`/`/swarm` inside `agy` can exceed 2 unless blocked via custom agent `tools` list. |
| **D** (`No silent paid credits`) | `ENFORCEABLE AT ADMISSION TIME` (API key) / `BEST-EFFORT` (**purchased ChatGPT credits toggle**) | `ENFORCEABLE AT ADMISSION TIME` (personal `useG1Credits:false`) / `BEST-EFFORT` (Workspace/GCP) | `BEST-EFFORT` (env scrub) / `UNSUPPORTED` (**account-side usage credits + Fable `-p` silent billing**) | `STRICTLY ENFORCEABLE` (native w/o server-side overage) / `BEST-EFFORT` (CLIs & overage toggles; **aligned in #13**) | **RESOLVED internal mismatch in Worker D (#13):** All 4 reports now recognize provider-side overage gaps (OpenAI purchased credits toggle, Anthropic Fable `-p` silent credit billing & no CLI disable flag, Google Workspace/GCP billing). **Consolidated V1 label:** `ENFORCEABLE AT ADMISSION TIME` for separate `*_API_KEY` env billing; **`BEST-EFFORT`** for server-side subscription overage credits. |
| **E** (`Block unknown/stale`) | `STRICTLY ENFORCEABLE` (local fail-closed; blocks Astra permanently on pure SIWC!) | `STRICTLY ENFORCEABLE` (at admission time) | `ENFORCEABLE AT ADMISSION TIME` | `STRICTLY ENFORCEABLE` | **Terminology alignment only** — all 4 agree fail-closed local gate works strictly at dispatch; operational catch is blocking cold-start / SIWC-native / API-key runs by default. |
| **F** (`Pause until reset`) | `ENFORCEABLE AT ADMISSION TIME` (Codex `resetsAt`) / `NOT SUPPORTED` (SIWC native `429`) | `ENFORCEABLE AT ADMISSION TIME` (pending `S07`; Workspace `NOT SUPPORTED`) | `ENFORCEABLE AT ADMISSION TIME` (API spend-cap 429 lacks `retry-after`) | `ENFORCEABLE AT ADMISSION TIME` (conditional on reset timestamp) | **Aligned** — depends on provider returning reset timestamp (`NOT SUPPORTED` on OpenAI native SIWC `429`, Google Workspace, Anthropic spend-cap 429). |
| **G** (`No workflow oversubscription`) | `ENFORCEABLE AT ADMISSION TIME` (local counts/leases) / `BEST-EFFORT` (subscription %) | `ENFORCEABLE AT ADMISSION TIME` (hard local count) / `BEST-EFFORT` (provider quota) | `BEST-EFFORT` | `STRICTLY ENFORCEABLE` (local ledger; not external spend) | **Remaining terminology/scope difference (not factual conflict):** Worker D scopes **G** strictly to the *local SQLite ledger*; Workers A/B/C explicitly distinguish local concurrency/count ledger (strict/admission-time) vs provider subscription % (**`BEST-EFFORT`**, `A13` refuted). Consolidation should state both explicitly. |
| **H** (`Explicit auth before switch`) | `STRICTLY ENFORCEABLE` (locally) | `STRICTLY ENFORCEABLE` (harness-initiated; avoid `Orchestrator` & note Claude 5.5 hybrid Gemini calls) | `ENFORCEABLE AT ADMISSION TIME` (with `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1`, `switchModelsOnFlag:false`, omit `--fallback-model`/`--allow-account-switch`) | `STRICTLY ENFORCEABLE` (state machine) | **Aligned** — local state-machine switch guard is strictly enforceable; external CLI internal behaviors (`Orchestrator`, Claude 5.5 hybrid Gemini, Anthropic edge fallbacks) require provider-specific hardening + spike checks. |
| **I** (`Cross-account isolation`) | `ENFORCEABLE AT ADMISSION TIME` (internal HTTP/vault) / `BEST-EFFORT` (same-UID `codex app-server` w/o OS sandbox — **aligned in #12**) | `REQUIRES EXPERIMENT` (OS/sandbox required; `NOT SUPPORTED` natively by `agy`) | `ENFORCEABLE AT ADMISSION TIME` (`claude.ai`/API w/ `CLAUDE_CONFIG_DIR` + OS sandbox) / `NOT SUPPORTED` (keyless Console profiles) | `BEST-EFFORT` (same-UID w/o sandbox) / `CONDITIONAL` (`bwrap`/Landlock, `S09`/`S06`) / `NOT SUPPORTED` (Anthropic keyless Console) | **RESOLVED contradiction (#12 & #13):** All 4 reports now consistently recognize same-UID subprocess limits without OS sandboxing (`bwrap`/Landlock or separate UIDs) and Anthropic's keyless Console `CLAUDE_CONFIG_DIR` gap. |

### 3.2 Additional Contradictions & Numbering Collisions (Resolved vs. Remaining)

1. **Spike Numbering Collisions (`S07` / `S08`) — *Worker D fixed; Workers B/C still overlap on `S07` for consolidation:***
   - Worker A (#7): `S01–S04` (OpenAI SIWC, models/tools, isolation, Codex quota bridge).
   - Worker B (#6): `S05–S07` (Google CLI/ACP, isolation, `agy usage --json`).
   - Worker C (#8): `S07–S08` (Anthropic headless auth/isolation, quota schemas/fallback/policy). *Remaining overlap on `S07` between Worker B (`agy usage --json`) and Worker C (Anthropic auth/isolation) — to resolve during coordinator consolidation (no worker edits requested).*
   - Worker D (#13): **RESOLVED** all internal stale `S07` references -> `S09`/`S06` (isolation) and `S10` (SQLite benchmark).
   - **Recommended clean global ID table for consolidation:** `S01–S04` (OpenAI), `S05–S07` (Google), `S08`–`S08b` or `S08` + `S11` (Anthropic auth/isolation & quota/policy), `S09–S10` (cross-provider isolation & SQLite WAL reservation).
2. **Worker B / Worker C Labels Swapped in `account-isolation/research.md`:** **RESOLVED (#13)** — lines 69, 70, and 463 now correctly list `Worker B` = Google/Antigravity, `Worker C` = Anthropic.
3. **Stale `A12` Row in `account-isolation/research.md:33`:** **RESOLVED (#13)** — now reads `Refuted at E1 (primary pools)` across all three providers, matching line 421.
4. **Model Name Note:** **RESOLVED (#10)** — `account-isolation/research.md:21` now recognizes `gpt-6.3-astra`, `gemini-helium-*`, `claude-opus-5-5` as real Dec 2026 provider models.

---

## 4. Correction Round 1 Resolution Log

| Worker | File | Requested Items | Verification Result |
|---|---|---|---|
| `@openai-researcher` (#12) | `research/spikes/openai/research.md` | (1) Line 395 verbatim quote attribution; (2) Line 563 Scenario I reclassification | **Verified directly — `RESOLVED`** |
| `@isolation-architect` (#13) | `research/spikes/account-isolation/research.md` | (1) Lines 69/70/463 Worker B/C labels; (2) Lines 30/141/214/389/401 stale `S07` refs; (3) Line 33 `A12` row; (4) Lines 355–362 Scenario D alignment; (5) Lines 59/216 `howtocorrupt.html` wording | **Verified directly — `RESOLVED`** |
| `@google-researcher` | `research/spikes/google/research.md` | None required (`PASS WITH LIMITATIONS`) | N/A |
| `@anthropic-researcher` | `research/spikes/anthropic/research.md` | None required (`PASS WITH LIMITATIONS`) | N/A |

---

## 5. Key P0 Limitations & Remaining Unknowns (Post-Documentation, Pre-Experiment)

1. **OpenAI:** No native SIWC pre-flight quota API (`A09`); `A10` (Codex `account/rateLimits/read` tracking native SIWC + working in `env_key` mode) untested; `A02` wire schema (flat vs namespaced vs `additional_tools`) untested; SIWC Terms §3.1 bans account rotation/splitting; purchased ChatGPT credits toggle invisible to clients.
2. **Google / Antigravity:** Standalone `agy usage --json` schema unpublished (`A11`); no `AGY_CONFIG_DIR` / native multi-account switcher (`A04`); fallback OAuth token file path/encryption unverified (`A07`); `PreToolUse` hooks fail open; Linux `--sandbox` silently disables without unprivileged userns; soft-denied `Ask` exits `0`.
3. **Anthropic:** **A05** unresolved legal tension (`legal-and-compliance` unmodified-binary carve-out vs `agent-sdk/overview` vs Consumer Terms Sec. 3 vs `support 13189465` open-source/usage-credits warning); future `--bare` `-p` default breaks OAuth; Fable `-p` silently bills usage credits; 3 diverging reactive quota schemas; keyless Console profiles bypass `CLAUDE_CONFIG_DIR`.
4. **Cross-Provider / Host:** Target headless Linux laptop capabilities (`systemd` version, TPM2, D-Bus, kernel/Landlock ABI, userns/AppArmor, swap, filesystem) unprobed (`S09`/`S10`). **A12** (independent quotas) is `Refuted` at `E1` across all three providers for primary pools; **A13** (hard local guarantee against provider overshoot) is `Refuted` as a global guarantee across all three providers.
