/-
  Harness.Invariants
  Formal proofs of the five V1 Harness state-machine invariants:
    1. `dependencies_satisfied_before_dispatch`
    2. `child_capabilities_subset`
    3. `reservations_preserve_budget` (strictly local ledger per A13)
    4. `cross_tenant_access_denied`
    5. `terminal_state_cannot_dispatch`

  Additional scoped R01/R02 safety theorems:
    - `unknown_quota_fails_closed` (A09)
    - `exhausted_quota_blocks_admission` (A09)
    - `reconcile_preserves_limit` (A13)
    - `dispatch_preserves_budget` (end-to-end)
-/

import Harness.Workflow
import Harness.Authorization
import Harness.Quota
import Harness.Scheduler

namespace Harness

/-! ## 1. Dependency safety -/

/-- A task cannot be dispatched before every declared predecessor has succeeded. -/
theorem dependencies_satisfied_before_dispatch
    {st st' : SchedulerState} {p : Principal} {task : TaskDef}
    (h : dispatch st p task = some st') :
    ∀ dep ∈ task.deps, st.status dep = .succeeded := by
  unfold dispatch at h
  split at h
  · rename_i hcan
    unfold canDispatch at hcan
    simp only [Bool.and_eq_true] at hcan
    have hdeps : allDepsSucceeded st task.deps = true := hcan.1.2
    unfold allDepsSucceeded at hdeps
    rw [List.all_eq_true] at hdeps
    intro dep hmem
    have hEq := hdeps dep hmem
    cases hs : st.status dep <;> rw [hs] at hEq <;> first | rfl | exact absurd hEq (by decide)
  · contradiction

/-! ## 2. Capability monotonicity -/

/-- Intersecting a child capability set with a parent always produces a set
    bounded by the parent: no child can gain permissions or drop parent denies. -/
theorem child_capabilities_subset (parent child : CapabilitySet) :
    isBoundedBy (intersectCaps parent child) parent := by
  intro cap hperm
  unfold intersectCaps CapabilitySet.permits at hperm
  unfold CapabilitySet.permits
  simp only [Bool.and_eq_true, Bool.not_eq_true', List.contains_eq_mem,
    decide_eq_true_eq, decide_eq_false_iff_not, List.mem_filter, List.mem_append, not_or] at hperm ⊢
  exact ⟨hperm.1.2, hperm.2.1⟩

/-- Capability intersection is also idempotent-bounded by the child itself. -/
theorem intersected_caps_subset_child (parent child : CapabilitySet) :
    isBoundedBy (intersectCaps parent child) child := by
  intro cap hperm
  unfold intersectCaps CapabilitySet.permits at hperm
  unfold CapabilitySet.permits
  simp only [Bool.and_eq_true, Bool.not_eq_true', List.contains_eq_mem,
    decide_eq_true_eq, decide_eq_false_iff_not, List.mem_filter, List.mem_append, not_or] at hperm ⊢
  exact ⟨hperm.1.1, hperm.2.2⟩

/-! ## 3. Local budget conservation (scoped per A13) -/

/-- A single successful local bucket reservation always preserves `reserved ≤ limit`. -/
theorem reserveBucket_preserves_limit
    {policy : UnknownQuotaPolicy} {b b' : QuotaBucket} {cost : Nat}
    (h : reserveBucket policy b cost = some b') :
    b'.withinLimit := by
  unfold reserveBucket at h
  split at h
  · rename_i hadmit
    cases h
    unfold canAdmitBucket at hadmit
    simp only [Bool.and_eq_true, decide_eq_true_eq] at hadmit
    exact hadmit.1.2
  · contradiction

/-- A single successful local bucket reservation respects the policy floor. -/
theorem reserveBucket_respects_floor
    {policy : UnknownQuotaPolicy} {b b' : QuotaBucket} {cost : Nat}
    (h : reserveBucket policy b cost = some b') :
    b.minRemaining ≤ b'.limit - b'.reserved := by
  unfold reserveBucket at h
  split at h
  · rename_i hadmit
    cases h
    unfold canAdmitBucket at hadmit
    simp only [Bool.and_eq_true, decide_eq_true_eq] at hadmit
    exact hadmit.2
  · contradiction

/-- Atomic conjunctive reservation across all bound buckets preserves local
    `reserved ≤ limit` for every bucket in the ledger (A12 + A13). -/
theorem reservations_preserve_budget
    {policy : UnknownQuotaPolicy} {buckets buckets' : List QuotaBucket}
    {targetIds : List BucketId} {cost : Nat}
    (hinv : allWithinLimit buckets)
    (hres : reserveAll policy buckets targetIds cost = some buckets') :
    allWithinLimit buckets' := by
  induction buckets generalizing buckets' with
  | nil =>
    simp [reserveAll] at hres
    cases hres
    intro b hmem
    cases hmem
  | cons b rest ih =>
    have hbInv : b.withinLimit := hinv b (by simp)
    have hrestInv : allWithinLimit rest := fun x hx => hinv x (by simp [hx])
    unfold reserveAll at hres
    split at hres
    · match h1 : reserveBucket policy b cost, h2 : reserveAll policy rest targetIds cost with
      | some b', some rest' =>
        simp [h1, h2] at hres
        cases hres
        intro x hx
        simp at hx
        cases hx with
        | inl hxEq =>
          subst hxEq
          exact reserveBucket_preserves_limit h1
        | inr hxMem =>
          exact ih hrestInv h2 x hxMem
      | none, _ => simp [h1] at hres
      | some _, none => simp [h1, h2] at hres
    · match h2 : reserveAll policy rest targetIds cost with
      | some rest' =>
        simp [h2] at hres
        cases hres
        intro x hx
        simp at hx
        cases hx with
        | inl hxEq =>
          subst hxEq
          exact hbInv
        | inr hxMem =>
          exact ih hrestInv h2 x hxMem
      | none => simp [h2] at hres

/-- End-to-end: successful `dispatch` preserves local budget conservation. -/
theorem dispatch_preserves_budget
    {st st' : SchedulerState} {p : Principal} {task : TaskDef}
    (hinv : allWithinLimit st.buckets)
    (h : dispatch st p task = some st') :
    allWithinLimit st'.buckets := by
  unfold dispatch at h
  split at h
  · match hres : reserveAll st.unknownPolicy st.buckets task.buckets task.reservationCost with
    | some buckets' =>
      simp [hres] at h
      cases h
      exact reservations_preserve_budget hinv hres
    | none => simp [hres] at h
  · contradiction

/-- Reconciling a bucket against actual usage always preserves `reserved ≤ limit`. -/
theorem reconcile_preserves_limit (b : QuotaBucket) (reservedAmount actualUsed : Nat) :
    (reconcileBucket b reservedAmount actualUsed).withinLimit := by
  unfold reconcileBucket QuotaBucket.withinLimit
  exact Nat.min_le_left b.limit _

/-- Fail-closed admission for `Unknown` quota under `block` policy (A09). -/
theorem unknown_quota_fails_closed (b : QuotaBucket) (cost : Nat)
    (h : b.confidence = .unknown) :
    canAdmitBucket .block b cost = false := by
  unfold canAdmitBucket
  simp [h, show (UnknownQuotaPolicy.block == UnknownQuotaPolicy.allowWithWarning) = false by rfl]

/-- Exhausted quota always blocks admission regardless of policy (A09). -/
theorem exhausted_quota_blocks_admission (policy : UnknownQuotaPolicy)
    (b : QuotaBucket) (cost : Nat) (h : b.confidence = .exhausted) :
    canAdmitBucket policy b cost = false := by
  unfold canAdmitBucket
  simp [h]

/-! ## 4. Tenant isolation -/

/-- Formal authorization strictly denies cross-tenant resource access. -/
theorem cross_tenant_access_denied (p : Principal) (r : Resource)
    (hne : p.tenant ≠ r.owner) :
    authorize p r = false := by
  unfold authorize sameTenant
  have hbeq : (p.tenant == r.owner) = false := beq_false_of_ne hne
  simp [hbeq]

/-- Scheduler dispatch strictly denies cross-tenant tasks. -/
theorem cross_tenant_dispatch_denied (st : SchedulerState) (p : Principal) (task : TaskDef)
    (hne : p.tenant ≠ task.tenant) :
    dispatch st p task = none := by
  unfold dispatch canDispatch
  have hauth := cross_tenant_access_denied p {
    owner := task.tenant
    account := task.account
    requiredAutonomy := task.autonomy
    requiredCaps := task.requiredCaps
  } hne
  simp [hauth]

/-! ## 5. Terminal-state safety -/

/-- A task in any terminal state (`succeeded`, `failed`, `cancelled`) cannot
    pass the dispatch guard or initiate new work. -/
theorem terminal_state_cannot_dispatch (st : SchedulerState) (p : Principal) (task : TaskDef)
    (hterm : (st.status task.id).isTerminal = true) :
    dispatch st p task = none := by
  unfold dispatch canDispatch
  simp [hterm]

end Harness
