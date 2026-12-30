/-
  Harness.Authorization
  Deterministic authorization, tenant/owner isolation, and capability
  intersection hierarchy (installation → user → workspace → workflow → agent → task).
-/

import Harness.Workflow

namespace Harness

/-- Principal attempting to act on a tenant-owned resource. -/
structure Principal where
  tenant : TenantId
  account : AccountId
  maxAutonomy : Autonomy
  caps : CapabilitySet
  deriving Repr, DecidableEq

/-- Resource protected by tenant ownership and capability requirements. -/
structure Resource where
  owner : TenantId
  account : AccountId
  requiredAutonomy : Autonomy
  requiredCaps : List Capability
  deriving Repr, DecidableEq

/-- Intersect two capability sets: allowed must be in both; denies accumulate. -/
def intersectCaps (parent child : CapabilitySet) : CapabilitySet where
  allowed := child.allowed.filter (fun c => parent.allowed.contains c)
  denied := parent.denied ++ child.denied

/-- A child capability set is strictly bounded by a parent if every permitted
    capability in the child is also permitted in the parent. -/
def isBoundedBy (child parent : CapabilitySet) : Prop :=
  ∀ cap : Capability, child.permits cap = true → parent.permits cap = true

/-- Check that every required capability is permitted by `cs`. -/
def permitsAll (cs : CapabilitySet) (reqs : List Capability) : Bool :=
  reqs.all (fun cap => cs.permits cap)

/-- Explicit-only tenant and account boundary check (aligned with A14). -/
def sameTenant (p : Principal) (r : Resource) : Bool :=
  p.tenant == r.owner

/-- Full deterministic authorization decision. -/
def authorize (p : Principal) (r : Resource) : Bool :=
  sameTenant p r
    && p.account == r.account
    && Autonomy.le r.requiredAutonomy p.maxAutonomy
    && permitsAll p.caps r.requiredCaps

end Harness
