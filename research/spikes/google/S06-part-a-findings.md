# Spike: S06-part-a — Antigravity Model Discovery & Read-Only Quota Observability

- **Date:** 2026-12-21
- **Track:** R02 (Model Discovery & Quota Observability)
- **Assumption(s):** A11 (`E2` confirmed, scoped), A09 (`E2` partial for Antigravity personal Google OAuth; still `Scoped`), A12 (live metadata corroborates `Refuted`), A07 (incidental path observation only — macOS, not Linux)
- **Outcome:** **Confirmed (Scoped)** — `agy models` and `agy usage --json` (plus `text` and `stream-json`) operate cleanly without initiating inference, and the previously unpublished `agy usage --json` schema is now captured verbatim. Several critical metadata gaps remain (no machine-readable model slug list inside quota groups, no account/plan/timestamp/pool-capacity fields, 11–17s per-call latency).

## Hypothesis

The currently installed, authenticated Antigravity CLI exposes non-inference model discovery (`agy models`) and machine-readable quota observability (`agy usage --json`) with sufficient fields (model group, remaining fraction/count, unit, reset timestamp, window) to evaluate admission-time threshold policies without fabricating values.

## Method & Environment

- **OS / Architecture:** `Darwin 27.3.0 arm64` (macOS — **NOT** the target headless Linux laptop!)
- **Installed CLI Version:** `agy 1.6.1` *(newer than the `1.5.30` release documented during Phase 0 research)*
- **Authentication:** Existing authenticated Google OAuth session (no new login, no account switch, no settings change, no credential inspection, zero inference initiated)
- **Constraints honored:** Zero inference prompts executed (`num_turns: 0`, `total_tokens: 0` confirmed in JSON output), no installs, no `Cargo.toml` or production code, no settings modified.
- **Note on stdout/stderr:** The command runner merges stdout and stderr in task logs; exact separation between stdout and stderr streams is explicitly noted as unverified where spinner frames appeared.

### Exact Commands Executed

| # | Command | Mode | Exit Code | Duration | Output Notes |
|---:|---|---|---:|---:|---|
| 1 | `agy --version` | sandboxed | `0` | `<1s` | `1.6.1` |
| 2 | `agy --help` | sandboxed | `0` | `<1s` | Top-level flags & subcommands (confirms `--effort (none\|low\|medium\|high\|xhigh\|max)`, `--no-server`, `--server`, `--hub`, `--remote-agent`, `agentview`, `server`) |
| 3 | `agy models --help` | sandboxed | `0` | `<1s` | Only `-h` / `--help`; **no `--json` flag** |
| 4 | `agy usage --help` | sandboxed | `0` | `<1s` | `-h`, `--help`, `--json`, `--output-format (text, json, stream-json)` |
| 5 | `agy login --status` | sandboxed | `1` | `<1s` | Failed with `operation not permitted` on `~/.gemini/config/config.json` and `~/.gemini/antigravity-cli/antigravity-oauth-token` (incidental path exposure in CLI error message; files were **never** opened or read) |
| 6 | `agy login --status` | unsandboxed | `0` | `<1s` | `Signed in as <REDACTED_EMAIL> (Google OAuth).` |
| 7 | `agy models` | unsandboxed | `0` | `17s` | Spinner frames (`Fetching available models...`) + 8 two-column rows (`<slug>  <Display Name>`) |
| 8 | `agy usage --json` | unsandboxed | `0` | `17s` | Single-line JSON object; **no spinner frames** |
| 9 | `agy usage --output-format text` | unsandboxed | `0` | `11s` | Spinner frames (`Fetching usage...`) + `Quota:` table with rounded integer `%` and local timezone (`IST`, minute precision) |
| 10 | `agy usage --output-format stream-json` | unsandboxed | `0` | `11s` | 2 NDJSON lines (`command_result`, `result`); **no spinner frames** |

## Official Doc Evidence (Prior `E1` Baseline)

- Antigravity usage CLI docs — `https://antigravity.google/docs/cli/commands/usage/` (checked `2026-12-21`): documented `agy usage --json` existence without publishing the standalone JSON envelope schema.
- Antigravity `statusLine` docs — `https://antigravity.google/docs/cli/statusline/` (checked `2026-12-21`): documented `quota` map with `remaining_fraction`, `reset_time`, and `reset_in_seconds`.
- Phase 0 Google report — [research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/google/research.md).

## Observed Output (Redacted)

### `agy models` (exit `0`, `17s`)

```text
gemini-helium-high        Gemini Helium (High)
gemini-helium-xhigh       Gemini Helium (XHigh)
gemini-helium-medium      Gemini Helium (Medium)
gemini-helium-low         Gemini Helium (Low)
gemini-4-hydrogen-high    Gemini Hydrogen (High)
gemini-4-hydrogen-xhigh   Gemini Hydrogen (XHigh)
gemini-4-hydrogen-medium  Gemini Hydrogen (Medium)
gemini-4-hydrogen-low     Gemini Hydrogen (Low)
```

- **Actual model families returned:** 2 families × 4 effort variants = **8 slugs**:
  - `gemini-helium-{low,medium,high,xhigh}` (confirms **no `4`** in the slug!)
  - `gemini-4-hydrogen-{low,medium,high,xhigh}`
- **Reasoning effort configurations:** `low`, `medium`, `high`, `xhigh` encoded directly into the model slugs (no `none` or `max` variants returned for this account, even though `agy --help` `1.6.1` lists `none` and `max` on the global `--effort` flag).
- **Not returned for this account:** `gemini-4-neon-*`, `gemini-4-carbon-*`, `gemini-pro-orchestrator*`, `claude-sonnet-5-5-*`, `claude-opus-5-5-*` (consistent with Free/Plus or standard AI Pro trial entitlements — exact plan tier is **not** exposed by `agy models` or `agy usage`).

### `agy usage --json` (exit `0`, `17s`, formatted for readability — verbatim keys & values)

```json
{
  "conversation_id": "",
  "status": "SUCCESS",
  "response": "Gemini Models\tWeekly Limit Remaining\t45%\t2026-12-23T13:00:36Z\nGemini Models\tFive Hour Limit Remaining\t47%\t2026-12-21T17:24:00Z\n",
  "duration_seconds": 0,
  "num_turns": 0,
  "usage": {
    "input_tokens": 0,
    "output_tokens": 0,
    "thinking_tokens": 0,
    "cache_read_tokens": 0,
    "total_tokens": 0
  },
  "command": {
    "name": "usage",
    "data": {
      "description": "Within each group, models share a weekly limit and a 5-hour limit. Quota is consumed proportionally to the cost of the tokens. Thus, limits will last longer with shorter tasks or using more cost-effective models. The 5-hour limit smooths out aggregate demand to fairly distribute global capacity across all users, while your weekly limit is tied directly to your individual tier.",
      "groups": [
        {
          "name": "Gemini Models",
          "description": "Models within this group: Gemini Helium, Gemini Hydrogen",
          "buckets": [
            {
              "id": "gemini-weekly",
              "name": "Weekly Limit Remaining",
              "description": "You have used some of your weekly limit, it will fully refresh in 1 day, 20 hours.",
              "window": "weekly",
              "remaining_fraction": 0.4469129145145416,
              "reset_time": "2026-12-23T13:00:36Z"
            },
            {
              "id": "gemini-5h",
              "name": "Five Hour Limit Remaining",
              "description": "You have used some of your 5-hour limit, it will fully refresh in 25 minutes.",
              "window": "5h",
              "remaining_fraction": 0.46738201379776,
              "reset_time": "2026-12-21T17:24:00Z"
            }
          ]
        }
      ]
    }
  }
}
```

### `agy usage --output-format text` (exit `0`, `11s`)

```text
Quota:
Gemini Models  Weekly Limit Remaining     45%  2026-12-23 18:30 IST
Gemini Models  Five Hour Limit Remaining  47%  2026-12-21 22:54 IST
```

*(Note: rounds `remaining_fraction` to integer `%` and formats `reset_time` in local timezone without seconds — **never** parse text mode for policies.)*

### `agy usage --output-format stream-json` (exit `0`, `11s`)

Emits two NDJSON lines (no spinner frames):
1. `{"event":"command_result","command":{"name":"usage","data":{...}}}`
2. `{"event":"result","result":{"conversation_id":"","status":"SUCCESS","response":"...","duration_seconds":0,"num_turns":0,"usage":{...},"command":{"name":"usage","data":{...}}}}`

*(Second call captured ~25 seconds later, during this active Antigravity session, with zero `agy -p` calls launched by the spike itself:)*
- `gemini-weekly`: `0.44650107622146606` (`-0.00041183829307554` vs `--json` call 25s earlier)
- `gemini-5h`: `0.46573466062545776` (`-0.00164735317230224` vs `--json` call 25s earlier)

**Observed cross-surface / freshness behavior:** Even though this spike executed **zero** inference commands, both `remaining_fraction` values decremented noticeably in 25 seconds due to the concurrent Antigravity session hosting this conversation. This provides direct `E2` evidence that:
1. `agy usage --json` reflects **live, high-precision, cross-surface** consumption (not a frozen integer cache).
2. In this single observation, the `5h` bucket delta was exactly `4.0×` the `weekly` bucket delta (`0.00164735317230224 / 0.00041183829307554 = 4.0000000000002`, subject to float32→float64 representation precision). **Do not assume `4×` is a fixed constant** across plans, models, or time windows until tested further!
3. Also note the verbatim prose from `command.data.description`: *"Quota is consumed proportionally to the cost of the tokens."* (Important nuance compared to `plans.md`'s *"amount of work done by the agent"* — still **does not** publish per-model token weights or total bucket denominators, so tokens still cannot be converted locally to exact `%`.)

## Quota Field Audit (Observable vs. Missing / Ambiguous)

| Field | Observable in `agy usage --json`? | Exact Location / Type | Notes / Caveats |
|---|---|---|---|
| **Model group** | **Yes (display name + prose)** | `command.data.groups[].name` (`"Gemini Models"`), `.description` (`"Models within this group: Gemini Helium, Gemini Hydrogen"`) | **Ambiguous / fragile:** No machine-readable `models[]` or `slugs[]` array! Associating `gemini-helium-*` / `gemini-4-hydrogen-*` with `"Gemini Models"` requires either parsing free-text display names or a maintained static mapping table. |
| **Bucket ID** | **Yes** | `buckets[].id` (`"gemini-weekly"`, `"gemini-5h"`) | Matches `statusLine` doc's `"gemini-weekly"` example. |
| **Remaining percentage / fraction** | **Yes** | `buckets[].remaining_fraction` (JSON number, `0.0–1.0`, float32-like precision) | `response` TSV rounds to integer (`45%`, `47%`). Always read `remaining_fraction`, never parse `response`! Absent/null behavior on exhausted/Workspace buckets not tested live here. |
| **Limit unit** | **Implicit only** | No explicit `unit` field | Fraction of an unpublished pool denominator (`0.0–1.0`); `remaining_amount` / total limit / used tokens **absent**. |
| **Reset timestamp** | **Yes** | `buckets[].reset_time` (RFC 3339 UTC string with `Z`, second precision) | Unlike `statusLine`, **`reset_in_seconds` is NOT present** — `harness` must compute deltas from `reset_time` (watch local clock skew!). |
| **Window duration** | **Partial (enum label only)** | `buckets[].window` (`"weekly"`, `"5h"`) | No numeric `window_duration_seconds` field. |
| **Account / workspace identity** | **No** | **Absent** | Neither `account_id`, email, workspace ID, nor `plan_tier` appears anywhere in `agy usage --json`! Must be captured separately (e.g., `agy login --status` — note email is mutable, OIDC `sub` is **not** exposed!). |
| **Observation timestamp (`observed_at`)** | **No** | **Absent** | No server-side timestamp; `harness` must record local UTC + `CLOCK_MONOTONIC` at fetch completion. |
| **Overage / AI credit toggle & balance** | **No** | **Absent** | Does not report `useG1Credits` state or Google One AI credit balance. |
| **Usage / token cost of quota call itself** | **Yes** | `num_turns: 0`, `usage.*: 0`, `duration_seconds: 0` | Confirms `agy usage --json` initiates **zero** model inference. |
| **Command execution latency** | **Measured** | `11s–17s` wall clock per call | **Critical performance finding:** Synchronous pre-dispatch polling on every task would add 11–17s latency per step! |

## Confirmed vs. Unconfirmed

- **Confirmed (`E2` — on `agy 1.6.1`, macOS `Darwin 27.3.0 arm64`, Google OAuth personal account):**
  - `agy models` returns 8 exact slugs (`gemini-helium-{low,medium,high,xhigh}`, `gemini-4-hydrogen-{low,medium,high,xhigh}`); no `--json` flag exists; call takes ~`17s`.
  - `agy usage --json` and `agy usage --output-format stream-json` execute with **0 inference tokens** (`num_turns: 0`, `usage.*: 0`) and return structured `command.data.groups[].buckets[]` with `id`, `name`, `description`, `window`, `remaining_fraction` (high-precision `0.0–1.0`), and `reset_time` (UTC RFC 3339).
  - Both `gemini-weekly` and `gemini-5h` are exposed simultaneously for this account and share **one** `"Gemini Models"` group explicitly stating *"Models within this group: Gemini Helium, Gemini Hydrogen"*.
  - `remaining_fraction` reflects live cross-surface consumption (observed dropping over 25s during an active concurrent session without executing any spike inference).
  - `agy usage` omits `reset_in_seconds`, `account_id`, `workspace_id`, `plan_tier`, `observed_at`, explicit `unit`, absolute pool denominator, `useG1Credits` / credit balance, and machine-readable model slug arrays.
  - Incidental CLI error finding: on macOS sandbox denial, `agy login --status` reports attempting to read `~/.gemini/config/config.json` and `~/.gemini/antigravity-cli/antigravity-oauth-token` (files were never inspected).
  - `agy 1.6.1` `--help` now lists `--effort (none|low|medium|high|xhigh|max)` plus `--server`, `--no-server`, `--hub`, `--remote-agent`, and `agentview`.
- **Still unconfirmed (require further experiments):**
  - Exact output on **headless Linux** (target old laptop) vs macOS, and exact file permissions/format of the fallback OAuth token file (**S07**).
  - Exact JSON shape when a bucket is **exhausted (`0%`)**, **missing `remaining_fraction`**, **informational-only (Workspace)**, or **`modelProvider: "gemini"` (`GEMINI_API_KEY`)**.
  - Whether `agy models` / `agy usage` return different groups (e.g., Claude/GPT, Neon, Carbon) on a paid AI Pro / Ultra account, and whether model display names map unambiguously in those groups.
  - Exact stdout vs stderr stream separation for spinner frames in `agy models` and `agy usage --output-format text`.
  - Whether `--server` (shared local CLI server) reduces the `11s–17s` `agy usage --json` latency on repeated calls.
  - Isolated per-model consumption behavior (`gemini-helium-low` vs `gemini-4-hydrogen-low` — S06 Part B) and whether concurrent polling triggers rate limiting.

## Feasibility of Threshold-Based Admission Policies

**Verdict: `FEASIBLE AT ADMISSION TIME` (with explicit caveats — NOT strictly enforceable globally).**

- **Why feasible:** `agy usage --json` exposes high-precision `remaining_fraction` (`0.0–1.0`), explicit `window` (`"weekly"` / `"5h"`), and UTC RFC 3339 `reset_time` with zero token burn. `harness` can evaluate conjunctive thresholds across **both** `gemini-weekly` and `gemini-5h` before dispatching a task (e.g., block when `min(gemini-weekly.remaining_fraction, gemini-5h.remaining_fraction) < 0.40`), persist `paused_until = reset_time`, and fail closed when fields are missing or stale (Scenario **E**).
- **Why caveats are mandatory:**
  1. **Model-to-group mapping gap:** No machine-readable `slugs[]` array inside `groups[]` — requires maintaining/verifying a mapping from CLI slugs (`gemini-helium-*`) to group names (`"Gemini Models"`), failing closed on unrecognized groups/models!
  2. **11–17s latency per poll:** Cannot naively spawn `agy usage --json` synchronously on every dispatch step without degrading workflow latency; requires bounded TTL caching (e.g., refresh once per batch/background cycle) while honoring fail-closed staleness limits.
  3. **No account/plan identifier in JSON:** `harness` must bind each `agy usage --json` invocation to its isolated account context externally (not trust the payload to self-identify).
  4. **Cross-surface drift:** Live observation proved another active session drained `0.00165` of the `5h` bucket in 25 seconds — validating **`A13` Refuted** (admission-time only; never a hard guarantee against concurrent/in-flight overshoot).
  5. **No overage/credit telemetry:** `agy usage --json` does not report `useG1Credits` state or AI credit balance.

## Follow-Up (Remaining Experiments Required)

- **S06 Part B (low quota, deferred):** Isolated 2-prompt delta test (`gemini-helium-low` vs `gemini-4-hydrogen-low`) during an idle window (no concurrent session) to confirm per-model consumption ratios and caching/refresh behavior; test `statusLine` `quota` map cross-check; test `GEMINI_API_KEY` failure shape; check stdout vs stderr separation cleanly.
- **S05:** `agy 1.6.1` `--effort none|max`, `--no-server`/`--server` latency comparison, `agy acp`, custom `.md` agent prompt & subagent-blocking, `--settings '{"useG1Credits":false}'`, and `--sandbox` userns check.
- **S07:** Headless Linux execution, fallback OAuth token file permissions/isolation (`A04`, `A07`), and `bwrap`/Landlock + SQLite WAL reservation benchmark (`A19`, `A20`).
- **Updated:** [R02-quota-observability.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/R02-quota-observability.md) and [assumptions.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/docs/assumptions.md).
