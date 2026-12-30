# Bounded delegation

## Purpose

Let a lead request independent reviews within a finite user-authored workflow and receive only authorized evidence.

## ADDED Requirements

### Requirement: Compile all potential work
The runtime SHALL validate all branches offline, pin each role to one owner-scoped account and model profile, and display maximum task counts, destinations, data edges and limits before execution. A lead MAY activate only distinct direct reviewer IDs in its declared list via a single strict JSON object containing only a requests array of strings. Reviewers SHALL NOT delegate.

#### Scenario: Hidden cycle
- **WHEN** an optional reviewer depends on the synthesis task or an input lacks a declared predecessor
- **THEN** compilation fails before inference even if the reviewer might be skipped

#### Scenario: Invalid request
- **WHEN** a response repeats a key or reviewer, exceeds the bound, names an unknown ID, adds routing fields or fails parsing
- **THEN** the entire selection fails with zero child or synthesis calls

### Requirement: Authorize every dispatch
The runtime SHALL recheck ownership, entitlement, effective permissions, approvals, isolation, billing mode, hardware capacity, deadlines and all applicable limits before each dispatch. Child rights SHALL be bounded by parent rights and every enclosing policy with denies prevailing. All required local reservations SHALL succeed atomically or none shall be taken. Unknown, stale, exhausted or unmapped required quota SHALL block by default. No automatic account, model or paid fallback is permitted.

#### Scenario: Shared last unit
- **WHEN** two ready reviewers each need the last local unit in a shared window
- **THEN** at most one starts and the other acquires no partial reservation in any window

#### Scenario: Rate limit
- **WHEN** an admitted provider returns 429
- **THEN** record the limit, block further affected starts pending fresh admission and never retry on another account

#### Scenario: Missing evidence
- **WHEN** a required window is stale or a worker cannot enforce read-only execution
- **THEN** report the blocker without sending the task payload

### Requirement: Restrict data transfers
The runtime SHALL deliver only declared inputs approved for the destination owner and account. It SHALL treat returned findings as untrusted data and exclude ambient repository access, credentials, sibling outputs and transcripts from reviewer context.

#### Scenario: Unauthorized export
- **WHEN** a diff is approved for the lead alone or belongs to another tenant
- **THEN** no reviewer receives it even if the lead requests review

### Requirement: Bound the join and recovery
The runtime SHALL mark unselected tasks skipped, require every selected reviewer to succeed before synthesis and present selected outputs in declaration order. A selected failure SHALL prevent synthesis. Cancellation or timeout SHALL stop new starts, request child shutdown and retain unresolved charges. Replaying a selection SHALL NOT duplicate work.

#### Scenario: Empty selection
- **WHEN** the lead returns an empty list
- **THEN** synthesis can proceed with its required inputs and no reviewer output

#### Scenario: Reverse completion
- **WHEN** the second declared review finishes first
- **THEN** synthesis waits for both and receives the first declared result first

#### Scenario: Crash after send
- **WHEN** restart finds an uncertain dispatch
- **THEN** hold its reservation and require reconciliation before further dependent work without resending it

### Requirement: Explain subscription use
The runtime SHALL report each configured subscription's participation or reason for inactivity, observed usage separately from local reservations, elapsed time and verification outcome. Missing usage SHALL remain unknown.

#### Scenario: Idle subscription
- **WHEN** no selected task targets a configured account
- **THEN** report it as unassigned or unrequested without generating work for it
