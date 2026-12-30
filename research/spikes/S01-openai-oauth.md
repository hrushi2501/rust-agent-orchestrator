# Spike Plan: S01 — OpenAI SIWC Dynamic Registration, Headless Auth & Token Lifecycle

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#3** (run after zero-cost `S08` Part A + `S07` Part A and baseline `S06`)
- **Track:** R01 (Provider Authentication & Entitlements)

## 1. Objective

Validate end-to-end OpenAI Sign in with ChatGPT (`siwc`) open-source dynamic client registration (`client_id=dynamic_agent_client`), PKCE (`S256`) loopback auth over headless SSH, ID-token verification, granted `chatgpt.tokens.use.direct` scope, rotating refresh-token renewal (`earliest_refresh_at`), and explicit revocation on a single authorized account.

## 2. Assumptions Being Tested

- **A01** — OpenAI SIWC OAuth supports native Responses API inference (`store: false`, `stream: true`) *(auth precondition verified here; inference verified in S03)*.
- **A07** — Headless Linux storage safely isolates per-account tokens (`0600` atomic writes, no desktop keyring required).
- **A14** — Compliance constraint: explicit single-account ownership, real `agent_name_hint`, zero automatic rotation.

## 3. Official Documentation

- `https://auth.openai.com/.well-known/openid-configuration`
- `https://developers.openai.com/siwc/token-sharing-open-source/sign-in.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/token-reference.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
- `https://openai.com/policies/sign-in-with-chatgpt-terms/` (eff. `2026-11-04`)
- Worker report: [openai/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/openai/research.md)

## 4. Prerequisites

- Eligible ChatGPT subscription account (Plus or Pro recommended; note doc discrepancy on Go/Business).
- SSH access to the headless Linux laptop (no desktop keyring daemon required).
- Minimal throwaway script/binary (e.g., `python3` stdlib or `curl` + `jq` — **do NOT create `Cargo.toml` in the repo root**).
- Explicit check of `https://chatgpt.com/settings/usage`: **credit overages OFF** and app weekly cap `< 100%` (e.g., `10%` or `20%`) before authorizing.

## 5. Required User Participation

1. Manually open the printed authorization URL in a browser (via SSH `-L <port>:127.0.0.1:<port>` forwarding, or local login + SSH transfer per `self-hosted-vms.md`).
2. Confirm consent and verify `Settings > Usage > App limits` displays the registered app name (`harness_spike`) and `< 100%` cap.
3. Explicitly approve running the revocation check at the end of the spike (or revoking from ChatGPT Settings).

## 6. Minimal Experimental Procedure

1. Generate and persist a distinct `ext_agent_host_id` (`urn:uuid:<uuid>` or RFC 9278 JWK thumbprint) inside a `0700` scratch dir on the headless Linux host.
2. Start a temporary loopback listener strictly on `127.0.0.1:<ephemeral-port>` (forwarded via `ssh -L <port>:127.0.0.1:<port>`). Never bind `0.0.0.0` or use `localhost`.
3. Build authorize URL with `client_id=dynamic_agent_client`, `agent_name_hint="harness_spike"`, `ext_agent_host_id`, `response_type=code`, `redirect_uri=http://127.0.0.1:<port>/auth/callback`, `scope=openid profile email offline_access resource.invoke chatgpt.tokens.use.direct`, `resource=https://api.openai.com/v1`, fresh `state`, `nonce`, and PKCE `S256` `code_challenge`.
4. Capture callback `(code, state, client_id)`. Verify `state` matches; persist the **issued** `client_id` (e.g. `oaiapp_...`), never `dynamic_agent_client`.
5. Exchange code at `https://auth.openai.com/api/accounts/oauth/token` with `code_verifier`, issued `client_id`, `redirect_uri`, and `resource` (no client secret).
6. Verify ID token `RS256` signature against `jwks_uri`, `iss`, `aud == issued client_id`, `exp`, and `nonce`. Record **redacted** key names/types of token response — specifically exact type/format of `earliest_refresh_at`, `expires_in`, and granted `scope` (confirm `chatgpt.tokens.use.direct`).
7. Save token file atomically (temp file + `fsync` + `rename`, mode `0600`). Do **not** print tokens to terminal logs.
8. Perform one explicit `grant_type=refresh_token` call; confirm new `refresh_token` differs from old token and update atomically. Confirm `id_token_hint` re-auth binds to the same issued `client_id` (no `agent_name_hint`).
9. Test revocation: POST `token=<refresh_token>`, `token_type_hint=refresh_token`, issued `client_id` to `https://auth.openai.com/api/accounts/oauth/revoke` and verify empty HTTP `200` (keep token valid until after `S02`/`S03`/`S04` if reusing session!).

## 7. Expected Resource Consumption

- **Inference tokens / quota:** **0 tokens / 0% subscription usage.**
- **Time:** ~15–20 minutes including user browser consent.

## 8. Success Criteria

- Loopback auth completes over SSH `-L` with an ephemeral port and issues an `oaiapp_*` `client_id`.
- `chatgpt.tokens.use.direct` is present in granted `scope`; ID token passes JWKS/`iss`/`aud`/`exp`/`nonce` validation.
- Exact JSON key types of `earliest_refresh_at` and token claims are recorded (redacted).
- Single-host rotating refresh returns a fresh replacement token and atomic `0600` write succeeds.
- Revocation returns HTTP `200` and invalidates subsequent refresh with `invalid_grant` / `refresh_token_invalidated`.

## 9. Failure Scenarios

- **`403` / missing `chatgpt.tokens.use.direct`:** Account tier, region, or preview rollout gate not eligible; user declined plan-usage scope (requires `prompt=consent`).
- **Ephemeral port / SSH `-L` mismatch:** Fall back to documented `self-hosted-vms.md` local login + single-copy SSH transfer + delete laptop copy (preserving VM's `ext_agent_host_id`).
- **`refresh_token_reused`:** Caused by concurrent refresh or keeping laptop copy alive; clear tokens, re-auth, confirm single-flight lock requirement.
- **Unreadable `earliest_refresh_at`:** Record verbatim type/example and treat as advisory metadata only.

## 10. Security Considerations

- Redact `code`, `code_verifier`, `id_token`, `id_token_hint`, `access_token`, `refresh_token`, `sub`, `email`, and `per_user_salt` before writing any log under `research/spikes/`.
- Bind callback strictly to `127.0.0.1` (not `0.0.0.0`); verify `state` strictly; enforce `0700` dir / `0600` file.
- Never transfer/commit credential files to the git repo. Verify `git status` is clean of secrets.

## 11. Cleanup Procedure

- After completing `S02`–`S04` (if sharing the session), call `/api/accounts/oauth/revoke`, verify app disconnect in `ChatGPT Settings > Usage`, and securely delete the scratch credential directory (`rm -rf` / shred on non-CoW FS).
- Remove temporary SSH `-L` tunnel.

## 12. Expected Architecture Impact

- Confirms exact OAuth client parameters, callback/SSH onboarding UX, `earliest_refresh_at` scheduling field, and credential serialization format for `harness-providers/auth/openai`.
- Decides whether headless onboarding uses SSH `-L` forwarding (preferred, no token copy) vs `self-hosted-vms.md` transfer.

## 13. Alternative Approach if Unsuccessful

- If dynamic SIWC registration is blocked by preview rollout/region or Workspace admin policy: evaluate `codex app-server` managed ChatGPT auth (`--device-auth` beta, local/OSS only per Terms) or explicit `OPENAI_API_KEY` Platform API billing (clearly labeled paid, never silent fallback).
