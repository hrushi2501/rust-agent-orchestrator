# Spike Plan: S06 — Antigravity Model Discovery & `agy usage --json` Schema

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#2** (low/near-zero quota cost — run right after zero-cost `S08` Part A + `S07` Part A!)
- **Track:** R02 (Model Discovery & Quota Observability)

## 1. Objective

Capture exact live (redacted) output of `agy models`, `agy usage` (text), `agy usage --json`, `agy usage --output-format stream-json`, and `agy -p "/usage" --output-format json` on `agy >= v1.5.30` to determine the unpublished JSON schema, exact bucket IDs (`5h` vs `weekly` vs `Claude/GPT`), omitted-field behavior (`v1.5.28+`), staleness/caching latency, and shared model-group deltas (`gemini-helium` vs `gemini-4-hydrogen`).

## 2. Assumptions Being Tested

- **A09** — Exact subscription quota observability (Google consumer vs Workspace vs API key).
- **A11** — `agy usage --json` exposes machine-readable buckets and reset timestamps.
- **A12** — Shared model-group quota (`gemini-helium` and `gemini-4-hydrogen` decrementing the same Gemini pool).
- **A13** — Non-linear work-based metering vs token counts.

## 3. Official Documentation

- `https://antigravity.google/docs/cli/commands/usage.md`
- `https://antigravity.google/docs/cli/statusline.md` (`quota` object reference schema)
- `https://antigravity.google/docs/models.md` , `plans.md` , `workspace.md`
- `https://antigravity.google/docs/changelog.md` (`v1.5.22`, `v1.5.25`, `v1.5.27`, `v1.5.28`, `v1.5.30`)
- Worker report: [google/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/google/research.md)

## 4. Prerequisites

- Unmodified `agy` CLI **`>= v1.5.30`** (minimum for absent-field omission fix & Workspace informational groups fix).
- Authenticated Google account (`agy login --status` exits `0`; note plan tier: Free, Plus, Pro trial, Pro paid, Ultra, or Workspace).
- `AGY_CLI_DISABLE_AUTO_UPDATE=true`.

## 5. Required User Participation

- Ensure `agy` is logged into the test Google account (note plan tier without sharing email).
- Avoid using Antigravity App/IDE/CLI during the ~5-minute delta test so external consumption does not confound `A12` / staleness measurements.
- Approve 2 minimal single-word prompts (`gemini-helium-low` and `gemini-4-hydrogen-low`).

## 6. Minimal Experimental Procedure

1. **Model discovery (0 inference):** Run `agy models` and record exact slug list (note whether `gemini-helium-*`, `gemini-4-neon-*`, `gemini-4-carbon-*`, `gemini-4-hydrogen-*`, `claude-*-5-5-*` match the account's plan tier; check whether `--json` exists or is rejected cleanly).
2. **Baseline quota snapshot (0 inference):** Run and save redacted JSON/text outputs of:
   - `agy usage`
   - `agy usage --json`
   - `agy usage --output-format stream-json`
   - `agy -p "/usage" --output-format json`
   Record exact top-level envelope, field names/types, exact `bucket_id` keys, `remaining_fraction` vs `remaining_amount`, omitted fields, `reset_time` / `reset_in_seconds`, and any `disabled` / informational-group structures.
3. **API-key negative check (optional, 0 inference):** With a dummy invalid `GEMINI_API_KEY` and scratch `modelProvider: "gemini"` (do NOT mutate user `settings.json`), confirm `agy usage --json` fails cleanly as documented.
4. **Shared-bucket & granularity delta (`A12`):**
   - Capture baseline `agy usage --json` (`t=0`).
   - Run one minimal `gemini-helium-low` prompt; capture `agy usage --json` immediately and `+60s`.
   - Run one minimal `gemini-4-hydrogen-low` prompt; capture `agy usage --json` immediately and `+60s`.
   - (If account is paid Pro/Ultra, optionally compare 1 tiny `gemini-4-neon-low` or `claude-sonnet-5-5-low` call only if approved.)
   - Record which bucket ID(s) moved, decimal precision, and propagation lag.
5. **Staleness / cross-surface check:** Run two back-to-back `agy usage --json` calls 5s apart (check latency & whether timestamps change). Optionally perform 1 trivial turn in Desktop App/IDE (if used) and verify `agy usage --json` reflects it.
6. **Optional `statusLine` cross-check:** Configure a throwaway `statusLine` script in a scratch settings file (or `--settings`) to log redacted `.quota` JSON on one idle turn and compare keys directly against `agy usage --json`.

## 7. Expected Resource Consumption

- **Inference:** 2 minimal prompts (`gemini-helium-low` + `gemini-4-hydrogen-low`, < ~100 output tokens total; `agy models` and `agy usage` consume **0** inference tokens).
- **Time:** ~15–20 minutes.

## 8. Success Criteria

- Exact JSON schema, envelope, and bucket IDs of `agy usage --json` captured verbatim (redacted) — resolves **A11**.
- Confirmed `gemini-helium` & `gemini-4-hydrogen` bucket sharing (`A12` live check) and observed fractional precision / refresh lag.
- Confirmed exit behavior / output shape when fields are absent or informational-only (Workspace) or when `modelProvider: "gemini"`.
- Cross-check vs `statusLine` `quota` map documented.

## 9. Failure Scenarios

- **`agy usage --json` returns prose or omits JSON:** Fall back to `agy usage --output-format json` or `statusLine` payload (record exact CLI version & output).
- **No fractional delta after 2 tiny prompts:** Account quota granularity may be coarse (e.g., whole % or delayed server flush); log exact token usage and repeat only if user explicitly approves a slightly larger bounded prompt.
- **Throttling / rate-limit on polling `agy usage --json`:** Document minimum safe polling interval.
- **Workspace plan returns informational-only groups:** Expected per `v1.5.30` changelog; Scenario A/F remain `NOT SUPPORTED` on Workspace.

## 10. Security Considerations

- Redact emails, account IDs, conversation IDs, and tokens. Never commit raw unredacted CLI dumps.
- Ensure `useG1Credits` remains `false` during spike runs.

## 11. Cleanup Procedure

- Delete throwaway scratch settings / `statusLine` script and clean test conversation(s).

## 12. Expected Architecture Impact

- Defines the defensive parser for `harness-providers/antigravity` quota polling (missing `remaining_*` → `Unknown`, never `0` or `1`!).
- Sets safe polling TTL / staleness window for Scenario **E** (`Unknown`/`Stale` fail-closed) and Scenario **F** (`reset_time` pause scheduling).
- Confirms `model → bucket_id` bindings for shared Gemini vs Claude/GPT pools (`A12`).

## 13. Alternative Approach if Unsuccessful

- If `agy usage --json` schema is unstable or unavailable on target tier, rely on `statusLine` passive snapshots (reactive, like Anthropic) + local SQLite concurrency/step ledger (`Scenario C`/`G`), treating unknown quota fail-closed (`Scenario E`) unless explicitly overridden.
