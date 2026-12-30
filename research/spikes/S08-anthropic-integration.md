# Spike Plan: S08 — Anthropic Policy Clarification, Rate-Limit Schemas & Fallback Hardening

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#1 (Part A — written policy inquiry, $0 / 0 tokens!)** and **#9 (Part B — live `claude -p` tests gated on policy clarity / user decision)**
- **Track:** R01 (Policy/Entitlements, System Prompts, `--bare` Risk) / R02 (Diverging Quota Schemas, Overages, Fallback Suppression)

## 1. Objective

1. **Part A (Non-technical P0 blocker — $0):** Obtain written clarification from Anthropic on whether a publicly distributed, self-hosted open-source Rust CLI invoking an unmodified user-installed `claude -p` binary (no token access, proxying, or limit-evasion rotation) is permitted under Consumer Terms §3, AUP (`2026-12-08`), and Help Center `13189465`, whether traffic draws subscription limits or usage credits, and whether a future `--bare` `-p` default will keep an opt-out for subscription OAuth.
2. **Part B (Technical, user-owned account):** Capture verbatim redacted JSON for `claude auth status`, CLI `stream-json` `rate_limit_event` (resolving snake_case vs camelCase across Python/TS SDK docs), `statusline` `rate_limits` (turn 1 vs turn 2, Opus/Sonnet/Fable keys), system-prompt leaks (`CLAUDE_CODE_DISABLE_*`), fallback suppression (`CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1`, `switchModelsOnFlag: false`), and Fable/`[1m]`/`$0`-cap credit-guard behavior.

## 2. Assumptions Being Tested

- **A05** — Third-party Claude subscription integration legitimacy for public OSS `harness`.
- **A06** — System-prompt enforceability & leak audit in `claude -p`.
- **A09** — Subscription rate-limit observability (exact CLI `stream-json` schema vs `statusline`).
- **A12** — Shared `five_hour`/`seven_day` + model-family weekly buckets (`seven_day_opus`, `seven_day_sonnet`, Fable key).
- **A13** — Non-linearity, reactive-only cold start, and web-side usage-credit overage traps.
- **A15** — Whether `$0` usage-credit cap cleanly returns `credits_required` rather than billing.
- **A16** — `--bare` mode rejection of `claude.ai` / `CLAUDE_CODE_OAUTH_TOKEN`.

## 3. Official Documentation

- `https://www.anthropic.com/legal/consumer-terms` (eff. `2025-10-08`)
- `https://www.anthropic.com/legal/commercial-terms` (eff. `2025-06-17`)
- `https://www.anthropic.com/legal/aup` (eff. `2026-12-08`)
- `https://code.claude.com/docs/en/legal-and-compliance.md`
- `https://code.claude.com/docs/en/agent-sdk/overview.md` , `python.md` , `typescript.md` , `modifying-system-prompts.md`
- `https://code.claude.com/docs/en/authentication.md` , `headless.md` , `model-config.md` , `statusline.md` , `errors.md` , `env-vars.md`
- `https://support.claude.com/en/articles/13189465-log-in-to-your-claude-account` , `12429409` , `11647753` , `11145838`
- Worker report: [anthropic/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/anthropic/research.md)

## 4. Prerequisites

- **Part A:** None (email / support inquiry only).
- **Part B:** Unmodified `claude` CLI installed (prefer `>= v2.1.353` to cover `earlier_results`, `--allow-account-switch`, `loginExpiresAt`, `api_retry.usage_limit`, `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`). Explicit user-owned subscription login in an isolated `CLAUDE_CONFIG_DIR` (`0700`), with **usage credits disabled / monthly spend cap `$0`** on `https://claude.ai/settings/usage`.

## 5. Required User Participation

- **Part A:** Send the written policy inquiry to Anthropic support / developer sales and record the verbatim written reply (date, ticket/reference, policy contact).
- **Part B:** Confirm account has usage credits disabled (`$0` cap), run `claude auth login` in the isolated `CLAUDE_CONFIG_DIR`, and explicitly approve ~4–5 minimal single-sentence `-p` prompts (avoid Opus/Fable unless testing credit-cap error!).

## 6. Minimal Experimental Procedure

### Part A — Written Policy Inquiry ($0, zero inference)

1. Submit written question covering:
   - *Does a free, open-source, single-user, self-hosted Rust CLI that invokes an unmodified user-installed `claude -p` binary (never reading/storing/proxying OAuth tokens, never modifying auth, never impersonating official clients, never rotating accounts to evade limits) comply with Consumer Terms §3, AUP (`2026-12-08`), and Agent SDK policy?*
   - *Will such invocations draw from included subscription limits or be diverted to usage credits under Help Center `13189465`?*
   - *When `--bare` becomes the default for `claude -p`, will an explicit opt-out preserve `claude.ai` / `CLAUDE_CODE_OAUTH_TOKEN` subscription login?*
   - Archive anonymized reply summary with date in `research/spikes/`.

### Part B — Technical Verification (gated on user approval)

2. **Auth baseline & env scrubbing (`0` inference):**
   - Run `claude --version` and `CLAUDE_CONFIG_DIR=<dirA> claude auth status` → record redacted JSON keys/types beyond `authMethod`, `configDirectory`, `loginExpiresAt`.
   - Confirm allowlisted env (stripping `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_PROFILE`, `ANTHROPIC_FEDERATION_RULE_ID`, `ANTHROPIC_ORGANIZATION_ID`, `CLAUDE_CODE_USE_*`) reports `authMethod: "claude.ai"`.
   - Confirm `--bare` with only subscription auth fails cleanly without falling back (`A16`).
3. **Exact `stream-json` `rate_limit_event` capture (`A09`, `A12`):**
   - Run `claude -p "Reply OK" --output-format stream-json --verbose --include-partial-messages --permission-prompts none` (minimal Haiku/Sonnet model).
   - Capture verbatim redacted JSON for `system/init`, **every** `rate_limit_event` (verify snake_case vs camelCase, `rate_limit_type`, `utilization` scale `0–1` vs `0–100`, `overageEnabled`, emission on `status: "allowed"` vs warning/reject only), and `result` (check `is_error` vs `subtype`).
4. **`statusline` `rate_limits` comparison:** Configure temporary throwaway statusline script logging redacted `.rate_limits` JSON on turn 1 vs turn 2; confirm absence before 1st API response and check whether `seven_day_opus`, `seven_day_sonnet`, or any Fable key appears.
5. **System-prompt leak audit (`A06`):** Run `claude -p` in an empty scratch dir with `--system-prompt "SENTINEL"`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`, `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1`, `CLAUDE_CODE_DISABLE_ATTACHMENTS=1`, `CLAUDE_CODE_DISABLE_FILE_MENTIONS=1`, `--system-prompt-snapshot off`, and inspect what `<system-reminder>` blocks or tool descriptions still appear via `OTEL_LOG_RAW_API_BODIES=file:<scratch>` (delete raw file after recording redacted summary!).
6. **Fallback suppression & credit-guard check (`A15`, Scenario H):**
   - Verify `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK=1` + `switchModelsOnFlag: false` + omitted `--fallback-model` fails loudly on an unavailable/bogus model ID without switching.
   - With usage credits disabled (`$0` cap), record exact error / `errorCode: "credits_required"` when requesting a credit-gated option (e.g., `[1m]` on Pro or `fable` — **stop immediately** if any prompt warns of charge; do **not** run with credits enabled!).

## 7. Expected Resource Consumption

- **Part A:** **$0 / 0 tokens.**
- **Part B:** ~3–5 tiny prompts (prefer `claude-haiku-5-5` / `claude-sonnet-5-5`, < ~500 output tokens total).
- **Time:** Part A depends on Anthropic reply latency (async!); Part B ~25–35 minutes.

## 8. Success Criteria

- Written Anthropic policy position recorded (**A05** promoted out of ambiguity to `Confirmed` or `Refuted`/`Restricted`).
- Verbatim redacted wire schema of CLI `stream-json` `rate_limit_event` & `statusline` documented (resolving Python vs TS vs CLI divergence).
- Confirmed `--bare` rejection (`A16`), exact `claude auth status` schema, remaining system-prompt leaks (`A06`), and fallback-suppression behavior (`H`).
- Confirmed `$0` usage-credit cap cleanly blocks Fable/`[1m]` without charging.

## 9. Failure Scenarios

- **Anthropic declines / restricts unmodified `claude -p` for OSS harnesses (or says it draws usage credits):** Keep **A05** `Refuted`/`Restricted`; ship V1 Anthropic adapter strictly as **Messages API (`ANTHROPIC_API_KEY` / WIF)** + optional explicit user-acknowledged local binary delegation disclaimer (no subscription marketing claim).
- **No `rate_limit_event` emitted on `status: "allowed"`:** Confirms Scenario **B** (`Opus < 50%`) cannot rely on `stream-json` alone during healthy usage.
- **Usage credits silently charged despite `$0` assumption:** Confirm account settings immediately, abort spike, document hard `UNSUPPORTED` status for Scenario **D**.

## 10. Security Considerations

- **Never** read, copy, parse, or extract `.credentials.json` or impersonate official Claude Code headers/endpoints.
- **Never** run non-bare `claude -p` inside untrusted repositories (auto-executes `.claude/settings.json` hooks and `.mcp.json`).
- Delete `OTEL_LOG_RAW_API_BODIES` dump immediately after extracting redacted structure summary. Redact emails, org UUIDs, session IDs, and tokens.

## 11. Cleanup Procedure

- Run `claude auth logout` (if dedicated test dir), remove throwaway `CLAUDE_CONFIG_DIR`, `statusline` script, empty workspace, and `OTEL_LOG_RAW_API_BODIES` dump.

## 12. Expected Architecture Impact

- Decides whether Anthropic consumer subscription (`claude -p`) is included in V1 (`A05`), dropped in favor of raw Messages API (`ANTHROPIC_API_KEY` / WIF), or offered only as an opt-in "bring-your-own-CLI" experimental adapter with explicit risk warnings.
- Fixes exact normalization logic (`0.0–1.0` vs `0–100`, snake_case vs camelCase) for `harness-providers/anthropic`.

## 13. Alternative Approach if Unsuccessful

- Use **raw Claude Messages API** (`POST https://api.anthropic.com/v1/messages`) via native Rust HTTPS/SSE — unambiguously permitted, zero CLI binary overhead, exact `system` prompt, exact `GET /v1/models` discovery, exact `anthropic-ratelimit-*` headers, and explicit Console spend limits (pay-per-token rather than subscription).
