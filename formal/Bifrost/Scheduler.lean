/-
  Bifrost.Scheduler
  Deterministic, dependency-aware task dispatch model combining
  dependency checks, tenant/capability authorization, terminal-state
  guards, and atomic local quota reservations.
-/

import Bifrost.Workflow
import Bifrost.Authorization
import Bifrost.Quota

namespace Bifrost

/-- Scheduler snapshot for a single workflow run. -/
structure SchedulerState where
  status : TaskId → TaskStatus
  buckets : List QuotaBucket
  unknownPolicy : UnknownQuotaPolicy

/-- Check that every required predecessor task has succeeded. -/
def allDepsSucceeded (st : SchedulerState) (deps : List TaskId) : Bool :=
  deps.all (fun dep => st.status dep == .succeeded)

/-- Full dispatch precondition guard. -/
def canDispatch (st : SchedulerState) (p : Principal) (task : TaskDef) : Bool :=
  let r : Resource := {
    owner := task.tenant
    account := task.account
    requiredAutonomy := task.autonomy
    requiredCaps := task.requiredCaps
  }
  (st.status task.id == .pending)
    && !((st.status task.id).isTerminal)
    && allDepsSucceeded st task.deps
    && authorize p r

/-- Update one task's status in the state function. -/
def setStatus (f : TaskId → TaskStatus) (tid : TaskId) (s : TaskStatus) :
    TaskId → TaskStatus :=
  fun id => if id == tid then s else f id

/-- Attempt to atomically admit and dispatch `task` on behalf of `p`.
    Returns `none` if any guard or local quota reservation fails. -/
def dispatch (st : SchedulerState) (p : Principal) (task : TaskDef) :
    Option SchedulerState :=
  if canDispatch st p task then
    match reserveAll st.unknownPolicy st.buckets task.buckets task.reservationCost with
    | some buckets' =>
      some {
        st with
        status := setStatus st.status task.id .running
        buckets := buckets'
      }
    | none => none
  else
    none

end Bifrost
