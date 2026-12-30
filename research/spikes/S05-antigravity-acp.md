# Spike Plan: S05 — Antigravity CLI (`agy -p` / `stream-json`) & `agy acp` Protocol & Safety

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#5** (run after `S06` baseline `agy usage --json` & `agy models`)
- **Track:** R01 (External Agent Execution, Model Selection, System Prompts, Permissions, Cancellation)

## 1. Objective

Verify `agy` (`>= v1.5.30`) headless CLI and `agy acp` (`--process-per-session`) capabilities on the target headless Linux machine: exact `initialize` / `session/new` `configOptions` wire strings (`model`, `thought_level`, `mode`), `session/set_model`, `session/cancel` latency & orphan cleanup, custom `.md` agent `excludeDefaultComponents: true` + blocking internal subagents (Scenario **C**), `--settings '{"useG1Credits":false}'` override (Scenario **D**), `--dangerously-skip-permissions` vs `permissions.deny`, soft-deny exit `0` detection, and unprivileged userns `--sandbox` availability.

## 2. Assumptions Being Tested

- **A03** — Antigravity ACP supports required model & effort selection.
- **A06** — System instruction enforcement via custom `.md` agent (`excludeDefaultComponents: true`) / hooks.
- **A15** — `useG1Credits: false` override via `--settings` prevents personal Google One AI credit overages.
- **A18** — Antigravity `--sandbox` (userns) & `PreToolUse` fail-open hazard verification.

## 3. Official Documentation

- `https://antigravity.google/terms/`
- `https://antigravity.google/docs/cli/headless.md`
- `https://antigravity.google/docs/cli/acp.md`
- `https://antigravity.google/docs/ide/extensions/acp.md`
- `https://antigravity.google/docs/subagents.md` (`excludeDefaultComponents`, known tool-name hang issue)
- `https://antigravity.google/docs/permissions.md` , `sandbox.md` , `hooks.md` , `cli/reference.md`
- `https://antigravity.google/docs/changelog.md` (`v1.4.4`, `v1.5.7`, `v1.5.25`, `v1.5.30`)
- Worker report: [google/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/google/research.md)

## 4. Prerequisites

- Unmodified `agy` CLI installed at version **`>= 1.5.30`** (minimum floor for ACP `settings.json` permission fix and Workspace quota fix).
- Authenticated test Google account (personal AI Pro or Free; `agy login --status` exits `0`).
- `AGY_CLI_DISABLE_AUTO_UPDATE=true` set during spike runs.
- Dedicated throwaway empty scratch directory as workspace (never run on the real `harness` repo with destructive flags!).

## 5. Required User Participation

- Ensure `agy login` is already completed on the test account (do **not** run inside this spike plan until authorized).
- Approve 3–5 minimal single-sentence turns using `gemini-helium-low` (lowest quota cost).

## 6. Minimal Experimental Procedure

1. Record `agy --version` and probe Linux unprivileged user namespaces (`unshare -Ur true` or `/proc/sys/kernel/apparmor_restrict_unprivileged_userns`) so `--sandbox` behavior is known upfront.
2. **`--settings` credit override check (`A15`):** Temporarily inspect (do NOT leak tokens) whether setting `"useG1Credits": false` via `--settings '{"useG1Credits":false}'` is accepted without mutating disk `settings.json` (and test precedence against a scratch `settings.json` if safely isolated).
3. **Soft-deny & `permissions.deny` check:** In an empty scratch dir, run `agy -p "Run echo denied-test" --model gemini-helium-low --output-format stream-json --settings '{"permissions":{"deny":["command(echo)"]}}'` and check exit code vs `step_update` JSON vs `stderr`. Repeat with `--dangerously-skip-permissions` to verify `deny` precedence!
4. **Custom `.md` agent prompt & subagent-blocking check (`A06`, Scenario C):** Create `.agents/agents/spike-minimal.md` with `excludeDefaultComponents: true` and explicit valid `tools` list (omitting `invoke_subagent`, `define_subagent`). Run `agy -p` with `--agent spike-minimal --model gemini-helium-low` asking it to report whether subagent tools exist and repeat a short sentinel phrase. Watch for the documented hang bug on invalid tool names!
5. **`agy acp --process-per-session` stdio JSON-RPC handshake:** Spawn `agy acp --process-per-session` over stdio (`Content-Length` or newline JSON-RPC):
   - Send `initialize` → record redacted server capabilities & any `_meta`.
   - Send `session/new` → record exact `configOptions` entries for `model`, `thought_level`, and `mode` (exact wire IDs vs `agy models` slugs).
   - Send `session/set_model` with a valid slug and once with an invalid slug (confirm loud failure, no silent fallback).
   - Start one trivial streaming `session/prompt`, capture `session/update` notifications (confirm whether only context-window `usage_update` appears or any vendor quota `_meta`), test `session/cancel`, and verify clean termination with zero orphan processes.
   - Measure RSS memory of parent + worker process.
6. Confirm **no** `Orchestrator` slug is accepted when strict single-model pinning is requested.

## 7. Expected Resource Consumption

- **Inference:** ~4–6 minimal turns on `gemini-helium-low` (lowest burn rate in shared Gemini pool).
- **Memory / disk:** Measure idle/peak RSS of `agy -p` vs `agy acp --process-per-session` on headless Linux.
- **Time:** ~25–35 minutes.

## 8. Success Criteria

- `agy --version >= 1.5.30` and unprivileged userns status conclusively known.
- Exact `agy acp` `configOptions` (`model`, `thought_level`, `mode`) wire strings & `session/cancel` behavior captured.
- `permissions.deny` vs `--dangerously-skip-permissions` and soft-deny exit-`0` JSON surfacing conclusively verified.
- Custom `.md` agent confirmed to enforce system instructions and remove subagent tools (or limitations documented).
- RSS footprint recorded for single-host laptop sizing.

## 9. Failure Scenarios

- **Unprivileged userns disabled:** `agy --sandbox` and `auto` mode **silently turn off** (`v1.4.4+`); `harness` must treat `agy` as unsandboxed unless wrapped by `bwrap`/Landlock/separate UID (`S07`).
- **Custom agent hangs:** Known `subagents.md` bug for misspelled/unmapped tool names — record exact valid tool list from `init.tools` first!
- **`--dangerously-skip-permissions` overrides `permissions.deny`:** Never pass `--dangerously-skip-permissions` from `harness`.
- **ACP memory too high on old laptop:** Prefer ephemeral `agy -p --input-format stream-json` for batch steps over persistent `agy acp --process-per-session`.

## 10. Security Considerations

- **Never** extract Antigravity OAuth tokens or proxy Antigravity as a raw model endpoint (`antigravity.google/terms/` violation).
- **Never** rely on user/workspace `hooks.json` `PreToolUse` as a sole security gate (fails open on crash/timeout/invalid JSON).
- Redact session IDs, paths with usernames, emails, and any `_meta` auth details before logging.

## 11. Cleanup Procedure

- Remove the throwaway workspace scratch directory and `.agents/agents/spike-minimal.md`.
- Kill any lingering `agy acp` worker processes and verify none remain (`ps`).
- Clean test conversation(s) via `agy conversations list` / `clean`.

## 12. Expected Architecture Impact

- Selects primary Google adapter mode (`agy acp` vs `agy -p --input-format stream-json`) and exact JSON-RPC/NDJSON parser schemas for `harness-providers/antigravity`.
- Determines whether Scenario **C** (`<= 2` concurrent Helium agents) is `STRICTLY ENFORCEABLE` (subagent tools stripped) or `BEST-EFFORT`, and whether `harness` must provide its own OS sandbox wrapper (`S07`).

## 13. Alternative Approach if Unsuccessful

- If `agy acp` lacks clean session/cancel ergonomics or uses too much RAM, drive `agy -p --output-format stream-json` one turn per workflow step (using `SIGINT` + cgroup kill on cancel). If subscription automation proves too fragile, offer optional user-authorized `GEMINI_API_KEY` native Rust HTTP (paid/Cloud-credit billing, explicitly separated from subscription).
