---- MODULE AssessmentWother08 ----
(*
Stack-level model of other.expired_sandbox_stack.

Mirrors crates/assessment/src/waste/wother08.rs:
  classify  : environment -> status -> expiry (one day past the assessment instant)
              -> retention protection; Finding and Retained are the only eligible outcomes
  assess    : records are grouped per stack; a conflict fails closed when some record
              is actionable and is silent when every record is NotEligible; the
              inventory/owner overlay applies only to would-be findings; NotEligible
              is never recorded.

The clock is fixed: assessed_at = 10, grace = 1, so the cutoff is 9 and an expiry
<= 9 has passed by at least one day. Each stack is assessed exactly once.
Per-stack inventory and owner flags are the aggregated values across that stack's
records, which is what the Rust Group carries.
*)
EXTENDS Naturals, Integers, Sequences, FiniteSets

Stacks == {"s1", "s2"}
Cutoff == 9

Envs == {"sandbox", "production", "unobserved"}
Statuses == {"terminal", "active", "unobserved"}
ExpiryMissing == -9999
Expiries == {ExpiryMissing, 8, 9, 10, 11}
Protections == {"protected", "unprotected", "unobserved"}
Inventories == {"complete", "missing", "incomplete"}
Owners == {"clear", "exempt", "missing", "incomplete"}
Scopes == {"in_scope", "wrong_scope"}
Conflicts == {"none", "conflict", "conflict_silent"}

Case(env, status, expiry, prot, inv, owner, scope, conflict) ==
  [env |-> env, status |-> status, expiry |-> expiry, prot |-> prot,
   inv |-> inv, owner |-> owner, scope |-> scope, conflict |-> conflict]

CaseList == <<
  Case("sandbox", "terminal", 8, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "protected", "complete", "clear", "in_scope", "none"),
  Case("production", "terminal", 8, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("unobserved", "terminal", 8, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "unobserved", 8, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "active", 8, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", ExpiryMissing, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 11, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 9, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 10, "unprotected", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unobserved", "complete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "missing", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "incomplete", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "missing", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "incomplete", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "exempt", "in_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "clear", "wrong_scope", "none"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "clear", "in_scope", "conflict"),
  Case("sandbox", "terminal", 8, "protected", "missing", "clear", "in_scope", "none"),
  Case("sandbox", "terminal", 11, "unprotected", "complete", "clear", "in_scope", "conflict_silent")
>>
CaseSet == {CaseList[i] : i \in 1..Len(CaseList)}

NotEligible == "not_eligible"
Finding == "finding"
Retained == "retained"
NA_MissingEnv == "na_missing_environment_tag"
NA_MissingStatus == "na_missing_status"
NA_MissingExpiry == "na_missing_expiry"
NA_MissingProtection == "na_missing_protection"
NA_MissingStackInventory == "na_missing_stack_resource_inventory"
NA_IncompleteStackInventory == "na_incomplete_stack_resource_inventory"
NA_MissingOwner == "na_missing_stack_owner_evidence"
NA_IncompleteOwner == "na_incomplete_stack_owner_inventory"
NA_OwnerExempt == "na_owner_exempt"
NA_Conflict == "na_conflicting_evidence"
NA_WrongScope == "na_wrong_scope"

Outcomes == {NotEligible, Finding, Retained, NA_MissingEnv, NA_MissingStatus, NA_MissingExpiry,
             NA_MissingProtection, NA_MissingStackInventory, NA_IncompleteStackInventory,
             NA_MissingOwner, NA_IncompleteOwner, NA_OwnerExempt, NA_Conflict, NA_WrongScope}

ClassifyEvidence(c) ==
  IF c.env = "unobserved" THEN NA_MissingEnv
  ELSE IF c.env = "production" THEN NotEligible
  ELSE IF c.status = "unobserved" THEN NA_MissingStatus
  ELSE IF c.status = "active" THEN NotEligible
  ELSE IF c.expiry = ExpiryMissing THEN NA_MissingExpiry
  ELSE IF c.expiry > Cutoff THEN NotEligible
  ELSE IF c.prot = "unobserved" THEN NA_MissingProtection
  ELSE IF c.prot = "protected" THEN Retained
  ELSE Finding

InventoryOutcome(c) ==
  IF c.scope = "wrong_scope" THEN NA_WrongScope
  ELSE IF c.inv = "missing" THEN NA_MissingStackInventory
  ELSE IF c.inv = "incomplete" THEN NA_IncompleteStackInventory
  ELSE IF c.owner = "missing" THEN NA_MissingOwner
  ELSE IF c.owner = "incomplete" THEN NA_IncompleteOwner
  ELSE IF c.owner = "exempt" THEN NA_OwnerExempt
  ELSE Finding

Classify(c) ==
  IF c.conflict = "conflict_silent" THEN NotEligible
  ELSE IF c.conflict = "conflict" THEN NA_Conflict
  ELSE LET e == ClassifyEvidence(c) IN
    IF e = Finding THEN InventoryOutcome(c) ELSE e

VARIABLES cases, records, done
vars == <<cases, records, done>>

TypeOK ==
  /\ cases \in [Stacks -> CaseSet]
  /\ records \in [Stacks -> Seq(Outcomes)]
  /\ done \in [Stacks -> BOOLEAN]

Init ==
  /\ cases \in [Stacks -> CaseSet]
  /\ records = [s \in Stacks |-> <<>>]
  /\ done = [s \in Stacks |-> FALSE]

Assess(s) ==
  /\ ~done[s]
  /\ done' = [done EXCEPT ![s] = TRUE]
  /\ records' = [records EXCEPT ![s] =
       IF Classify(cases[s]) = NotEligible THEN <<>> ELSE <<Classify(cases[s])>>]
  /\ UNCHANGED cases

Settle == UNCHANGED vars

Next == (\E s \in Stacks : Assess(s)) \/ Settle

Spec == Init /\ [][Next]_vars

OneResultPerStack == \A s \in Stacks : Len(records[s]) <= 1

NotEligibleNotRecorded ==
  \A s \in Stacks : done[s] /\ Classify(cases[s]) = NotEligible => records[s] = <<>>

FindingRequiresEligibility ==
  \A s \in Stacks :
    records[s] = <<Finding>> =>
      /\ cases[s].env = "sandbox"
      /\ cases[s].status = "terminal"
      /\ cases[s].expiry # ExpiryMissing
      /\ cases[s].expiry <= Cutoff
      /\ cases[s].prot = "unprotected"
      /\ cases[s].conflict = "none"
      /\ InventoryOutcome(cases[s]) = Finding

RetainedRequiresProtection ==
  \A s \in Stacks : records[s] = <<Retained>> => cases[s].prot = "protected"

ConflictIsNotAssessed ==
  \A s \in Stacks : cases[s].conflict = "conflict" /\ records[s] # <<>> => records[s] = <<NA_Conflict>>

\* Witness invariants: each is violated by a reachable state that records the outcome.
NotReachedFinding == ~(\E s \in Stacks : records[s] = <<Finding>>)
NotReachedRetained == ~(\E s \in Stacks : records[s] = <<Retained>>)
NotReachedMissingEnvironmentTag == ~(\E s \in Stacks : records[s] = <<NA_MissingEnv>>)
NotReachedMissingStatus == ~(\E s \in Stacks : records[s] = <<NA_MissingStatus>>)
NotReachedMissingExpiry == ~(\E s \in Stacks : records[s] = <<NA_MissingExpiry>>)
NotReachedMissingProtection == ~(\E s \in Stacks : records[s] = <<NA_MissingProtection>>)
NotReachedMissingStackInventory == ~(\E s \in Stacks : records[s] = <<NA_MissingStackInventory>>)
NotReachedIncompleteStackInventory == ~(\E s \in Stacks : records[s] = <<NA_IncompleteStackInventory>>)
NotReachedMissingOwnerEvidence == ~(\E s \in Stacks : records[s] = <<NA_MissingOwner>>)
NotReachedIncompleteOwnerInventory == ~(\E s \in Stacks : records[s] = <<NA_IncompleteOwner>>)
NotReachedOwnerExempt == ~(\E s \in Stacks : records[s] = <<NA_OwnerExempt>>)
NotReachedConflictingEvidence == ~(\E s \in Stacks : records[s] = <<NA_Conflict>>)
NotReachedWrongScope == ~(\E s \in Stacks : records[s] = <<NA_WrongScope>>)
NotReachedBothFindings == ~(\A s \in Stacks : records[s] = <<Finding>>)
NotReachedMixedOutcomes == ~(records["s1"] = <<Finding>> /\ records["s2"] = <<Retained>>)

====
