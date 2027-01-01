/-
  Bifrost.Vectors
  Deterministic JSON conformance test-vector generator linking the Lean 4
  formal model to future Rust conformance tests.
-/

import Bifrost.Workflow
import Bifrost.Authorization
import Bifrost.Quota
import Bifrost.Scheduler

namespace Bifrost

private def jsonBool (b : Bool) : String :=
  if b then "true" else "false"

private def jsonStr (s : String) : String :=
  "\"" ++ s ++ "\""

private def jsonArray (items : List String) : String :=
  "[" ++ String.intercalate ", " items ++ "]"

private def statusToStr : TaskStatus → String
  | .pending => "pending"
  | .running => "running"
  | .succeeded => "succeeded"
  | .failed => "failed"
  | .cancelled => "cancelled"

private def confidenceToStr : QuotaConfidence → String
  | .fresh => "fresh"
  | .stale => "stale"
  | .unknown => "unknown"
  | .exhausted => "exhausted"

private def vectorEntry (name invariant : String) (expectedAllow : Bool) (detail : String) : String :=
  "  {"
    ++ "\"name\": " ++ jsonStr name ++ ", "
    ++ "\"invariant\": " ++ jsonStr invariant ++ ", "
    ++ "\"expected_allow\": " ++ jsonBool expectedAllow ++ ", "
    ++ "\"detail\": " ++ jsonStr detail
    ++ "}"

private def samplePrincipal (tenant account : String) : Principal := {
  tenant := tenant
  account := account
  maxAutonomy := .a2
  caps := { allowed := ["read", "search", "edit"], denied := ["shell"] }
}

private def sampleTask (id tenant account : String) (deps : List TaskId)
    (buckets : List BucketId) (cost : Nat) : TaskDef := {
  id := id
  tenant := tenant
  account := account
  autonomy := .a1
  requiredCaps := ["read", "search"]
  deps := deps
  buckets := buckets
  reservationCost := cost
}

private def sampleFreshBucket (id account : String) (limit reserved floor : Nat) : QuotaBucket := {
  id := id
  account := account
  confidence := .fresh
  limit := limit
  reserved := reserved
  minRemaining := floor
}

/-- Generate the full JSON conformance test-vector suite. -/
def generateConformanceVectors : String :=
  let pPersonal := samplePrincipal "user-1" "openai/personal"

  -- 1. Dependency safety vectors
  let stDepFail : SchedulerState := {
    status := fun id => if id == "explore" then .pending else .pending
    buckets := [sampleFreshBucket "openai-5h" "openai/personal" 100 0 40]
    unknownPolicy := .block
  }
  let depBlocked := (dispatch stDepFail pPersonal
    (sampleTask "review" "user-1" "openai/personal" ["explore"] ["openai-5h"] 10)).isSome

  let stDepOk : SchedulerState := {
    status := fun id => if id == "explore" then .succeeded else .pending
    buckets := [sampleFreshBucket "openai-5h" "openai/personal" 100 0 40]
    unknownPolicy := .block
  }
  let depAllowed := (dispatch stDepOk pPersonal
    (sampleTask "review" "user-1" "openai/personal" ["explore"] ["openai-5h"] 10)).isSome

  -- 2. Capability monotonicity vector
  let parentCaps : CapabilitySet := { allowed := ["read", "search"], denied := ["shell"] }
  let childAttempt : CapabilitySet := { allowed := ["read", "edit", "shell"], denied := [] }
  let eff := intersectCaps parentCaps childAttempt
  let capNoEscalation := !eff.permits "edit" && !eff.permits "shell" && eff.permits "read"

  -- 3. Local budget conservation & A09/A12 vectors
  let bFreshOk := sampleFreshBucket "b1" "openai/personal" 100 50 40
  let budgetOk := (reserveBucket .block bFreshOk 10).isSome
  let budgetFloorBlocked := (reserveBucket .block bFreshOk 11).isSome
  let bUnknown : QuotaBucket := { bFreshOk with confidence := .unknown }
  let unknownBlocked := canAdmitBucket .block bUnknown 1
  let bExhausted : QuotaBucket := { bFreshOk with confidence := .exhausted, reserved := 100 }
  let exhaustedBlocked := canAdmitBucket .block bExhausted 1

  -- 4. Tenant isolation vector
  let crossTenantResource : Resource := {
    owner := "user-2"
    account := "openai/personal"
    requiredAutonomy := .a1
    requiredCaps := ["read"]
  }
  let crossTenantAllowed := authorize pPersonal crossTenantResource

  -- 5. Terminal-state safety vectors
  let stSucceeded : SchedulerState := {
    stDepOk with status := fun _ => .succeeded
  }
  let succeededAllowed := (dispatch stSucceeded pPersonal
    (sampleTask "done" "user-1" "openai/personal" [] ["openai-5h"] 10)).isSome

  let stCancelled : SchedulerState := {
    stDepOk with status := fun _ => .cancelled
  }
  let cancelledAllowed := (dispatch stCancelled pPersonal
    (sampleTask "abort" "user-1" "openai/personal" [] ["openai-5h"] 10)).isSome

  let entries := [
    vectorEntry "dep_pending_blocks_dispatch" "dependencies_satisfied_before_dispatch"
      depBlocked ("explore=" ++ statusToStr (stDepFail.status "explore")),
    vectorEntry "dep_succeeded_allows_dispatch" "dependencies_satisfied_before_dispatch"
      depAllowed ("explore=" ++ statusToStr (stDepOk.status "explore")),
    vectorEntry "child_cap_intersection_no_escalation" "child_capabilities_subset"
      capNoEscalation "parent=[read,search], deny=[shell], child=[read,edit,shell]",
    vectorEntry "budget_at_floor_allowed" "reservations_preserve_budget"
      budgetOk "limit=100, reserved=50, cost=10, min_remaining=40",
    vectorEntry "budget_below_floor_blocked" "reservations_preserve_budget"
      budgetFloorBlocked "limit=100, reserved=50, cost=11, min_remaining=40",
    vectorEntry "unknown_quota_fails_closed" "unknown_quota_fails_closed"
      unknownBlocked ("confidence=" ++ confidenceToStr bUnknown.confidence ++ ", policy=block"),
    vectorEntry "exhausted_quota_blocks" "exhausted_quota_blocks_admission"
      exhaustedBlocked ("confidence=" ++ confidenceToStr bExhausted.confidence),
    vectorEntry "cross_tenant_denied" "cross_tenant_access_denied"
      crossTenantAllowed "principal=user-1, resource_owner=user-2",
    vectorEntry "succeeded_task_no_redispatch" "terminal_state_cannot_dispatch"
      succeededAllowed "status=succeeded",
    vectorEntry "cancelled_task_no_redispatch" "terminal_state_cannot_dispatch"
      cancelledAllowed "status=cancelled"
  ]
  "{\n  \"schema_version\": 1,\n  \"source\": \"formal/Bifrost\",\n  \"vectors\": [\n"
    ++ String.intercalate ",\n" entries
    ++ "\n  ]\n}"

end Bifrost
