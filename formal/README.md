# Bifrost Formal Model (Lean 4)

Self-contained Lean 4 + Lake project (no Mathlib, zero external dependencies) modeling the core V1 control-plane invariants for `bifrost`.

## Layout

| File | Purpose |
|---|---|
| `Bifrost/Workflow.lean` | Core IDs, `Autonomy` (`A0`–`A4`), `TaskStatus`, `CapabilitySet`, `TaskDef` |
| `Bifrost/Authorization.lean` | Tenant/owner boundary, capability intersection, `authorize` |
| `Bifrost/Quota.lean` | Local reservation ledger (`A13`), `QuotaConfidence` (`A09`), many-to-one bindings (`A12`) |
| `Bifrost/Scheduler.lean` | `SchedulerState`, `canDispatch`, atomic `dispatch` |
| `Bifrost/Invariants.lean` | Zero-`sorry` proofs of the five V1 invariants plus R01/R02 safety lemmas |
| `Bifrost/Vectors.lean` | Deterministic JSON conformance test-vector generator |
| `Main.lean` | Executable (`bifrost-vectors`) that prints JSON vectors to stdout |

## Theorems

- `dependencies_satisfied_before_dispatch` — a task cannot dispatch until all declared predecessors are `succeeded`.
- `child_capabilities_subset` — capability intersection cannot escalate permissions or drop parent denies.
- `reservations_preserve_budget` — atomic local reservations preserve `reserved ≤ limit` (strictly local ledger per **A13**; does not bound out-of-band provider spend).
- `cross_tenant_access_denied` / `cross_tenant_dispatch_denied` — authorization and dispatch reject cross-tenant access.
- `terminal_state_cannot_dispatch` — tasks in `succeeded`, `failed`, or `cancelled` cannot dispatch.
- Additional R01/R02 lemmas: `unknown_quota_fails_closed`, `exhausted_quota_blocks_admission`, `reconcile_preserves_limit`, `dispatch_preserves_budget`.

## Build & Export Vectors

```sh
cd formal
lake build
lake exe bifrost-vectors
```

> **Note:** Lean 4 verifies this formal state-machine model, not SQLite, OS sandboxing, or external provider CLIs. Link proofs to the Rust implementation via the JSON conformance vectors emitted by `bifrost-vectors`.
