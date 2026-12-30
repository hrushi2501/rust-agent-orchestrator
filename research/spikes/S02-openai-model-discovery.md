# Spike Plan: S02 — OpenAI Account-Specific Model Discovery (`GET /v1/models`)

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#4** (immediately after `S01`, reusing its valid SIWC token — zero inference cost!)
- **Track:** R02 (Model Discovery & Quota Observability)

## 1. Objective

Capture the exact, redacted JSON schema of `GET https://api.openai.com/v1/models` using a live SIWC Bearer token, confirm `.models[]` (`slug`, `visibility`) vs classic API `.data[].id`, inspect whether hidden entries exist, and verify whether all entitled ChatGPT models (e.g., `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`) are returned and match ChatGPT web / Codex pickers.

## 2. Assumptions Being Tested

- **A08** — All desired ChatGPT models are accessible via account-specific discovery (`GET /v1/models`).

## 3. Official Documentation

- `https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference.md` (§1)
- `https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server.md`
- `https://learn.chatgpt.com/docs/models.md`
- Worker report: [openai/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/openai/research.md)

## 4. Prerequisites

- Valid SIWC access token from **S01** (`chatgpt.tokens.use.direct` scope).
- Optionally, a second ChatGPT account on a different tier (e.g., Plus vs Pro or Go) to diff returned catalogs.
- No inference requests required.

## 5. Required User Participation

1. Screenshot or record which model names appear in the ChatGPT web picker (and Codex CLI picker, if installed) for the same account for side-by-side comparison.
2. Never share account emails or raw tokens in logs.

## 6. Minimal Experimental Procedure

1. Issue `GET https://api.openai.com/v1/models` with `Authorization: Bearer <ACCESS_TOKEN>` (read token from `0600` scratch file without echoing it).
2. Capture **HTTP status code**, **all response header names/non-secret values** (check for `x-ratelimit-*`, `etag`, `cache-control`, `x-request-id`), and **full JSON key structure**.
3. Partition entries by `visibility` (`"list"` vs any other value). Record exact fields per model object (e.g., `slug`, `display_name`, context lengths, supported `reasoning.effort` levels, modalities, if present).
4. Compare returned `slug` values against the account's visible ChatGPT web picker and against the Dec 2026 documented list (`gpt-6.3-astra`, `gpt-6.2-astra`, `gpt-6-astra`, `gpt-6.2-sol`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6-luna`).
5. Repeat with an expired/invalid dummy token (optional check) to confirm `401` JSON shape (`{"detail": ...}` vs `{"error": ...}`).
6. If a second tier account is authorized, repeat and diff `.models[]`.

## 7. Expected Resource Consumption

- **Inference tokens / quota:** **0 tokens / 0% subscription usage.**
- **Time:** ~5–10 minutes.

## 8. Success Criteria

- Complete redacted JSON schema of SIWC `GET /v1/models` captured and documented (confirming `.models[]` vs `.data[]`).
- Clear diff table showing which documented models (`gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`, etc.) appear with `visibility == "list"`, appear hidden, or are absent on the test plan.
- Presence/absence of capability metadata (reasoning effort, context window) and cache/rate-limit headers documented.

## 9. Failure Scenarios

- **`401` / `403` admission error:** Record exact `{"detail": ...}` or `{"error": ...}` body (check `subscription_sharing_user_not_eligible` or serving-region restriction).
- **Schema mismatch (returns `.data[]` instead of `.models[]`):** Document exact payload; update parser requirements.
- **Missing flagship slug (e.g., `gpt-6.3-astra` absent while shown in web UI):** Mark **A08** `Scoped` — certain models may be restricted from SIWC OSS tokens.

## 10. Security Considerations

- Never log `Authorization` header, Bearer token, cookies, or `x-request-id` tied to account emails if sensitive.
- Store redacted JSON schema snapshot only; do not dump user-identifying response headers.

## 11. Cleanup Procedure

- Keep S01 credential file only if proceeding straight into **S03**; otherwise delete scratch outputs containing unredacted headers.

## 12. Expected Architecture Impact

- Defines the exact `harness-providers/openai` model-discovery parser (distinct from classic Platform API `.data[].id`!).
- Determines whether TOML workflow validation can trust `GET /v1/models` as authoritative for `A08` and whether capability fields (`reasoning.effort`, context size) must come from a versioned static table overlaid on live slugs.

## 13. Alternative Approach if Unsuccessful

- If `GET /v1/models` fails or omits entitled models, require explicit user-configured model slugs validated by a dry-run/first-turn probe (handling `400 subscription_sharing_unsupported_capability` cleanly) — **do not** treat Codex `model/list` as an entitlement oracle.
