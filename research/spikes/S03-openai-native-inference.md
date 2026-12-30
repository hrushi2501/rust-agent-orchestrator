# Spike Plan: S03 — OpenAI Native Responses API Inference, Tools & SSE Abort

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#6** (after `S01`, `S02`, and `S05` confirm basic auth/discovery with low quota burn)
- **Track:** R01 (Inference, Tool Calling, System Instructions, Cancellation) / R02 (Headers & Usage)

## 1. Objective

Validate end-to-end SIWC subscription-backed `POST https://api.openai.com/v1/responses` (`store: false`, `stream: true`) including: response headers (`x-ratelimit-*` / `Retry-After`), SSE terminal `response.completed` `usage` fields, `instructions` / `developer` vs rejected `system` role, exact **function/custom tool calling wire schema** (flat vs namespaced vs `additional_tools`), `reasoning.effort` / `text.format` acceptance, and client-side SSE abort behavior.

## 2. Assumptions Being Tested

- **A01** — OpenAI SIWC supports native Responses API inference end-to-end.
- **A02** — OpenAI SIWC supports required native function/custom tool calling and multi-turn `call_id` replay.
- **A06** — System instruction enforceability (`instructions` / developer messages vs hidden server prefixing).
- **A09 / A13** (partial) — Whether SIWC HTTP responses emit any rate-limit headers or token `usage` payloads.

## 3. Official Documentation

- `https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations.md`
- `https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery.md`
- `https://developers.openai.com/api/docs/guides/function-calling.md`
- `https://developers.openai.com/api/docs/guides/reasoning.md`
- `https://developers.openai.com/api/reference/resources/responses/methods/cancel.md`
- Worker report: [openai/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/openai/research.md)

## 4. Prerequisites

- Valid SIWC access token from **S01** and at least one verified cheap slug (e.g., `gpt-6-luna`) + one reasoning slug (e.g., `gpt-6.2-sol`) from **S02**.
- ChatGPT `Settings > Usage`: credit overages **OFF**, app weekly cap `< 100%`.
- `maxRetries = 0` on all requests.

## 5. Required User Participation

- Explicitly approve spending a tiny bounded number of requests (~8–10 minimal single-sentence calls, primarily on `gpt-6-luna`) from the test subscription's allowance.

## 6. Minimal Experimental Procedure

1. **Baseline inference + headers (`gpt-6-luna`):** Send minimal `POST https://api.openai.com/v1/responses` with `store: false`, `stream: true`, `instructions: "Reply with the word OK."`, single user text item. Save: all non-secret HTTP response header names/values (checking specifically for `x-ratelimit-*`, `retry-after`, `openai-*`), ordered SSE event types, and redacted terminal `response.completed` `usage` object (check `input_tokens`, `output_tokens`, `output_tokens_details.reasoning_tokens`).
2. **System instruction enforcement:**
   - Test `{ role: "developer", content: [...] }` → expect accept.
   - Test `{ type: "message", role: "system", content: [...] }` → expect `400` rejection (`error.code` + `error.param`).
3. **Tool-calling wire schemas (`A02`, `gpt-6-luna` or `gpt-6.2-sol`):**
   - (a) Standard flat top-level `tools: [{ type: "function", name: "get_ping", ... }]` → record accept vs `400`.
   - (b) Namespaced function tool shape → record accept vs `400`.
   - (c) `additional_tools` input item → record accept vs `400`.
   - (d) For the accepted shape, execute **one** full stateless round-trip (`store: false`) replaying full `input` + `function_call_output` referencing `call_id` (plus test `strict: true` and `parallel_tool_calls`).
4. **Forbidden / conditional parameter checks:**
   - Confirm `max_output_tokens` and `tool_search` return `400 subscription_sharing_unsupported_capability` (record exact `error.code` and `error.param`).
   - Test `reasoning: { effort: "low" }` and `"high"` on an entitled reasoning model (`gpt-6.2-sol` — check accept vs `400`).
   - Optional: test `text.format` (JSON Schema structured output) and `service_tier: "fast"` only if needed.
5. **Client-side SSE abort test:** Start one streaming prompt requesting a short paragraph, close TCP/HTTP stream after first 2 `output_text.delta` events, confirm no server error crash and record that client abort completes cleanly (billing impact checked separately if paired with **S04**).

## 7. Expected Resource Consumption

- **Inference:** ~8–10 tiny requests (predominantly `gpt-6-luna`, 1–2 `gpt-6.2-sol`), total < ~2K output tokens. Several negative tests return `400` before inference (0 tokens).
- **Time:** ~15–20 minutes.

## 8. Success Criteria

- Minimal SSE call reaches terminal `response.completed` and returns `usage` (or explicitly documents absence).
- Accepted tool-calling wire schema (`flat` vs `namespaced` vs `additional_tools`) + stateless `call_id` round-trip verified.
- `instructions` / `developer` acceptance and `{type: "message", role: "system"}` rejection verified.
- `reasoning.effort` acceptance and exact `400` error shapes documented.
- Presence/absence of `x-ratelimit-*` / `Retry-After` headers conclusively logged.

## 9. Failure Scenarios

- **`403 subscription_sharing_user_not_eligible` / `403` admission `{"detail": ...}`:** Stop immediately — do not retry or loop OAuth.
- **`429 subscription_sharing_usage_limit_exceeded`:** Stop immediately, check `Settings > Usage > App limits`, record exact headers & JSON body.
- **`response.failed` mid-stream:** Capture exact event payload; confirm harness must NOT commit results on HTTP `200` alone.
- **No tool-calling shape accepted:** **A02** fails — OpenAI native adapter cannot run tool-calling agent loops and must fall back to Codex app-server or API billing.

## 10. Security Considerations

- Redact prompts/tokens/account identifiers before saving outputs.
- Keep `maxRetries = 0` so unexpected `503`/`429` do not spam subscription quota.
- Never point requests at undocumented `backend-api` URLs.

## 11. Cleanup Procedure

- Delete temporary raw SSE capture files if any user data/IDs remain; retain only redacted schema summaries.

## 12. Expected Architecture Impact

- Unblocks design of `harness-providers/openai` Responses API client (exact tool schema serializer, `instructions` mapper, `reasoning.effort` validator, SSE terminal-state parser, client-side turn/token caps replacing forbidden `max_output_tokens`/`max_tool_calls`).

## 13. Alternative Approach if Unsuccessful

- If native SIWC tool calling or `reasoning.effort` is blocked/broken, delegate OpenAI tool-using tasks to `codex app-server` (`stdio://`, accepting restart overhead and higher RAM) or explicit `OPENAI_API_KEY` Platform API mode.
