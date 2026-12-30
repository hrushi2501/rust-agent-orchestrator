/-
  Harness.Workflow
  Core domain identifiers, task definitions, and workflow structures.
  Keep these types minimal and 1:1 with the planned Rust `harness-protocol`
  and `harness-workflow` representations.
-/

namespace Harness

abbrev TenantId := String
abbrev AccountId := String
abbrev TaskId := String
abbrev BucketId := String
abbrev Capability := String

/-- V1 autonomy levels (A0 = inference only, A4 = approved external side effects). -/
inductive Autonomy where
  | a0 | a1 | a2 | a3 | a4
  deriving Repr, DecidableEq, BEq

def Autonomy.rank : Autonomy → Nat
  | .a0 => 0
  | .a1 => 1
  | .a2 => 2
  | .a3 => 3
  | .a4 => 4

def Autonomy.le (a b : Autonomy) : Bool :=
  a.rank ≤ b.rank

/-- Lifecycle status of a workflow task. -/
inductive TaskStatus where
  | pending
  | running
  | succeeded
  | failed
  | cancelled
  deriving Repr, DecidableEq, BEq

def TaskStatus.isTerminal : TaskStatus → Bool
  | .succeeded => true
  | .failed => true
  | .cancelled => true
  | .pending => false
  | .running => false

theorem TaskStatus.isTerminal_iff (s : TaskStatus) :
    s.isTerminal = true ↔ s = .succeeded ∨ s = .failed ∨ s = .cancelled := by
  cases s <;> simp [TaskStatus.isTerminal]

/-- Declarative capability grant set (allow-list with explicit deny override). -/
structure CapabilitySet where
  allowed : List Capability
  denied : List Capability := []
  deriving Repr, DecidableEq

def CapabilitySet.permits (cs : CapabilitySet) (cap : Capability) : Bool :=
  cs.allowed.contains cap && !cs.denied.contains cap

/-- A single task node in a declarative V1 workflow DAG. -/
structure TaskDef where
  id : TaskId
  tenant : TenantId
  account : AccountId
  autonomy : Autonomy
  requiredCaps : List Capability
  deps : List TaskId
  /-- Many-to-one quota bucket bindings (per R01/R02 assumption A12). -/
  buckets : List BucketId
  /-- Estimated local reservation units drawn from each bound bucket. -/
  reservationCost : Nat
  deriving Repr, DecidableEq

/-- A tenant-scoped account binding. -/
structure AccountRef where
  id : AccountId
  tenant : TenantId
  deriving Repr, DecidableEq

end Harness
