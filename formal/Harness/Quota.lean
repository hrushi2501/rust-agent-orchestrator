/-
  Harness.Quota
  Local admission and reservation ledger model.

  IMPORTANT BOUNDARY (R01/R02 Assumption A13):
  This module models STRICTLY the local admission check and durable local
  reservation ledger (e.g., SQLite `BEGIN IMMEDIATE`). It does NOT claim
  to prevent out-of-band provider-side budget overshoot.

  Models:
  - A09: `Fresh`, `Stale`, `Unknown`, `Exhausted` as first-class states (fail closed).
  - A12: Many-to-one `task → bucket_id` bindings evaluated conjunctively.
-/

import Harness.Workflow

namespace Harness

/-- First-class observability confidence state for a quota bucket (A09). -/
inductive QuotaConfidence where
  | fresh
  | stale
  | unknown
  | exhausted
  deriving Repr, DecidableEq, BEq

/-- Policy behavior when a required quota bucket is unknown or stale. -/
inductive UnknownQuotaPolicy where
  | block
  | allowWithWarning
  deriving Repr, DecidableEq, BEq

/-- Normalized local quota bucket state. -/
structure QuotaBucket where
  id : BucketId
  account : AccountId
  confidence : QuotaConfidence
  /-- Local budget ceiling (e.g., local reservation units or normalized basis points). -/
  limit : Nat
  /-- Units currently reserved locally (in-flight + committed local ledger). -/
  reserved : Nat
  /-- Policy floor that must remain unreserved (e.g., keep ≥ 40% for flagship models). -/
  minRemaining : Nat
  deriving Repr, DecidableEq

/-- Well-formedness invariant on a single local bucket ledger entry. -/
def QuotaBucket.withinLimit (b : QuotaBucket) : Prop :=
  b.reserved ≤ b.limit

/-- Remaining local capacity after active reservations. -/
def QuotaBucket.remainingAfter (b : QuotaBucket) (cost : Nat) : Nat :=
  b.limit - (b.reserved + cost)

/-- Can a single bucket admit `cost` units under the given unknown-quota policy? -/
def canAdmitBucket (policy : UnknownQuotaPolicy) (b : QuotaBucket) (cost : Nat) : Bool :=
  let confidenceOk :=
    match b.confidence with
    | .fresh => true
    | .exhausted => false
    | .unknown => policy == .allowWithWarning
    | .stale => policy == .allowWithWarning
  confidenceOk
    && (b.reserved + cost ≤ b.limit)
    && (b.minRemaining ≤ b.limit - (b.reserved + cost))

/-- Apply a local reservation to a single bucket when admission succeeds. -/
def reserveBucket (policy : UnknownQuotaPolicy) (b : QuotaBucket) (cost : Nat) :
    Option QuotaBucket :=
  if canAdmitBucket policy b cost then
    some { b with reserved := b.reserved + cost }
  else
    none

/-- Atomic conjunctive reservation across all bound buckets (A12).
    If any bound bucket fails admission, returns `none` (all-or-nothing). -/
def reserveAll (policy : UnknownQuotaPolicy) (buckets : List QuotaBucket)
    (targetIds : List BucketId) (cost : Nat) : Option (List QuotaBucket) :=
  match buckets with
  | [] => some []
  | b :: rest =>
    if targetIds.contains b.id then
      match reserveBucket policy b cost, reserveAll policy rest targetIds cost with
      | some b', some rest' => some (b' :: rest')
      | _, _ => none
    else
      match reserveAll policy rest targetIds cost with
      | some rest' => some (b :: rest')
      | none => none

/-- Predicate asserting every bucket in the ledger satisfies `reserved ≤ limit`. -/
def allWithinLimit (buckets : List QuotaBucket) : Prop :=
  ∀ b ∈ buckets, b.withinLimit

/-- Reconcile a previously reserved amount against actual local consumption.
    Never underflows `reserved` (saturating subtraction via `Nat.sub`). -/
def reconcileBucket (b : QuotaBucket) (reservedAmount : Nat) (actualUsed : Nat) :
    QuotaBucket :=
  let released := b.reserved - reservedAmount
  let updated := min b.limit (released + actualUsed)
  { b with reserved := updated }

end Harness
