# Spike Plan: S04 — OpenAI Codex App-Server Quota Bridge & Cross-Path Metering

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#7** (highest OpenAI quota burn — run **after** `S01`–`S03`)
- **Track:** R02 (Quota Observability, Shared Buckets, Cross-Path Coupling)

## 1. Objective

Determine whether Codex `app-server`'s `account/rateLimits/read` RPC (1) works under SIWC `env_key="ACCESS_TOKEN"` (`openai_chatgpt_plan`) mode or requires managed `chatgpt` login, (2) reflects consumption from a **separate native SIWC `POST /v1/responses` burst** (and with what propagation lag), (3) reveals live `limitId` keys (shared vs model-specific buckets, and app-specific weekly cap visibility), and (4) fits the target headless laptop's RAM/CPU budget.

## 2. Assumptions Being Tested

- **A09** — Exact subscription quota observability (Codex RPC vs native SIWC).
- **A10** — Codex `account/rateLimits/read` reflects separate native SIWC OAuth usage (and works in `env_key` mode).
- **A12** — Shared quota buckets vs model-specific secondary `limitId` buckets (`gpt-6.3-astra` vs `gpt-6.2-sol` vs `gpt-6-luna`).
- **A13** — Non-linearity, propagation lag, and app-cap invisibility vs hard local overshoot guarantees.

## 3. Official Documentation

- `https://learn.chatgpt.com/docs/app-server.md` (§6–8 `account/rateLimits/read`, `account/rateLimits/updated`, `account/usage/read`)
- `https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
- `https://learn.chatgpt.com/docs/pricing.md`
- `https://learn.chatgpt.com/docs/auth.md`
- Worker report: [openai/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/openai/research.md)

## 4. Prerequisites

- Current `codex` CLI installed (check version `>= 0.159.0` for `gpt-6.1-terra` support).
- Valid SIWC token from **S01** + working minimal `POST /v1/responses` driver from **S03**.
- Isolated temporary `CODEX_HOME` directory (`0700`) so personal `~/.codex/` is never touched.
- ChatGPT `Settings > Usage`: credit overages **OFF**, app weekly cap `< 100%`.

## 5. Required User Participation

1. Explicitly approve installing/running `codex` in an isolated `CODEX_HOME` (and logging in via `codex login --device-auth` beta or SSH `-L 1455` if testing Mode B).
2. Avoid using ChatGPT web/mobile/desktop/Excel during the ~10-minute delta window so background drain doesn't confound `A10` measurements!
3. Explicitly approve spending a small bounded burst on a reasoning model (enough to move `usedPercent` by `>= 1%` on a Plus account; **do not** run on a tight Pro/critical account without consent).

## 6. Minimal Experimental Procedure

1. Run `codex app-server generate-json-schema --out <scratch>/codex-schemas` (outside repo or gitignored scratch dir) to pin exact RPC shapes for the installed version.
2. **Mode A — SIWC `env_key` mode (`requires_openai_auth=false`):** Launch `codex app-server --listen stdio://` with `model_provider="openai_chatgpt_plan"`, `env_key="ACCESS_TOKEN"`, `supports_websockets=false`. Send `initialize` → `initialized` → call `account/read`, `model/list`, `account/rateLimits/read`, `account/usage/read`. Record exact responses/errors. Measure idle RSS memory & startup time.
3. **Mode B — Codex-managed `chatgpt` login (isolated `CODEX_HOME`):** Authenticate the **same** account, call `account/rateLimits/read`, and capture verbatim redacted JSON (`limitId` keys, `primary`/`secondary` `windowDurationMins`, `resetsAt`, `usedPercent`, `planType`, `credits`, `rateLimitReachedType`). **Never** call `account/rateLimitResetCredit/consume`.
4. **Cross-path delta test (`A10`):** With zero other ChatGPT activity, record baseline `account/rateLimits/read`. Execute a small bounded burst of native SIWC calls (from **S03**). Poll `account/rateLimits/read` at `t=0s`, `t=60s`, and `t=300s` (and listen for `account/rateLimits/updated` notifications). Record whether `usedPercent` shifts, which `limitId` changes, and propagation lag.
5. **Shared-bucket test (`A12`):** Compare `rateLimitsByLimitId` keys after calling two distinct models (e.g., `gpt-6.2-sol` vs `gpt-6-luna`; optionally `gpt-6.3-astra`). Verify whether one bucket or multiple buckets appear.
6. **Optional app-cap visibility check:** Temporarily lower `Settings > Usage > App limits` to `10%` and re-read `account/rateLimits/read` to verify whether the app cap is exposed or invisible.
7. Test `turn/interrupt` on one trivial Codex turn (optional, if Codex backend remains in V1 shortlist) and record peak RSS.

## 7. Expected Resource Consumption

- **Inference:** Moderate-low (~5–15 small bursts on `gpt-6.2-sol` / `gpt-6-luna`; stop immediately once `usedPercent` increments by `>= 1%` or after capped budget).
- **Memory / disk:** Temporary `codex` binary + schema dump + `CODEX_HOME` scratch.
- **Time:** ~30–45 minutes.

## 8. Success Criteria

- Conclusive answer on whether `account/rateLimits/read` works in `openai_chatgpt_plan` (`env_key`) mode.
- Conclusive `A10` result: `usedPercent` delta observed (with lag measured) OR confirmed decoupled/invisible.
- Exact live `limitId` map and `windowDurationMins` order (`primary` vs `secondary`) documented for the test plan.
- RSS memory / CPU idle footprint recorded for headless laptop sizing.

## 9. Failure Scenarios

- **`account/rateLimits/read` fails in `env_key` mode:** Expected possibility; means pre-flight % checks require Codex-managed auth (conflicting with OpenAI's SIWC migration guidance and adding dual-login friction).
- **Zero `usedPercent` change after small burst:** Could mean integer rounding (<1% used), Pro weekly pool granularity, server cache lag (>5 min), or `A10` refuted — note exact tokens consumed and plan type before declaring `Refuted`.
- **App-specific cap invisible:** Confirms Scenario A cannot rely on `account/rateLimits/read` alone to avoid `429 subscription_sharing_usage_limit_exceeded`.
- **Excessive RSS (> hundreds of MB idle):** Rules out running `codex app-server` permanently per account on the broken-display old laptop.

## 10. Security Considerations

- Remember Codex `app-server` auth is **never permitted for commercial/hosted services**; keep strictly local/OSS spike.
- Never print `ACCESS_TOKEN`, `auth.json`, emails, or workspace IDs in spike logs.
- Never invoke mutating `account/rateLimitResetCredit/consume` or `account/sendAddCreditsNudgeEmail`.

## 11. Cleanup Procedure

- Call `account/logout` (Mode B), terminate all `codex app-server` subprocesses, verify zero orphans, and delete the isolated `CODEX_HOME` and temporary schema output.

## 12. Expected Architecture Impact

- **If `A10` Confirmed:** Optional lightweight Codex quota probe (or `env_key` probe) unlocks admission-time Scenario **A** (`gpt-6.3-astra < 40%`) and Scenario **F** (`resetsAt` pause).
- **If `A10` Refuted / too heavy:** Native OpenAI SIWC runs **without** pre-flight % gating — Scenario **E** (fail-closed unknown) blocks Astra by default unless user explicitly opts in to `unknown_quota = "allow_with_local_budget"`.

## 13. Alternative Approach if Unsuccessful

- Use `harness`'s local SQLite concurrency/step/request ledger + manual user-checked `chatgpt.com/settings/usage` cap, treating OpenAI native SIWC quota as `Unknown` (fail-closed for premium models per Scenario E unless overridden), or offer optional `OPENAI_API_KEY` Platform API mode with exact token/cost budgeting.
