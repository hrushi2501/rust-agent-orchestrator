# AGENTS.md

Instructions for AI coding agents working in `bifrost`.

## Current Phase

- **Phase:** Pre-implementation **R01/R02 validation** (provider authentication, entitlements, model discovery, and quota observability).
- Do **not** freeze the architecture or scaffold the Cargo workspace (`crates/`, `Cargo.toml`, `formal/`, `benchmarks/`) until R01/R02 findings are recorded and reviewed.
- Do **not** install the remaining planned custom skills or third-party plugins/MCP servers until R01/R02 findings are recorded.

## Before Proposing Changes

- Always read `openspec/config.yaml` and `docs/assumptions.md` before proposing architectural changes or specifications.
- Respect the fixed V1 constraints:
  - Rust 2024, modular monolith (Lean 4 formal verification later).
  - Single-user, multi-account (not multi-tenant SaaS), with explicit tenant/owner boundaries in the data model.
  - Target deployment: headless old laptop (broken display) — keep dependencies, compile footprint, and tooling minimal.
  - Deterministic, user-programmed TOML workflows + quota/policy enforcement; no LLM-generated workflows or autonomous model selection in V1.
  - Original architecture — do not copy Codex or Claude Code designs.

## Repository Authority

- `research/` — raw evidence, spikes, and R01/R02 notes (use the `research-spike` skill).
- `docs/adr/` — one-page architecture decision records (why X over Y).
- `docs/assumptions.md` — live assumption status table.
- `openspec/specs/` — canonical source of truth for behavior.
