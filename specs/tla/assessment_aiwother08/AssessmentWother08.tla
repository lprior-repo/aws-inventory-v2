---- MODULE AssessmentWother08 ----
(*
Stack-level model of other.expired_sandbox_stack.

Mirrors crates/assessment/src/waste/wother08.rs:
  classify  : environment -> status -> expiry (one day past the assessment instant)
              -> retention protection; Finding and Retained are the only eligible outcomes
  assess    : records are grouped per stack. A stack is modelled as the pair of its first
              two records (a single-record stack repeats its record). Two records conflict
              when they differ in evidence, inventory, or the stack named by the inventory
              (Group::absorb). A conflict fails closed when some record is actionable (its
              stack-level classification is not NotEligible) and is silent otherwise.
              Resource membership is a per-record overlay, not part of the comparison.
              The inventory/owner overlay applies only to would-be findings, using the
              first failing record. NotEligible is never recorded.

The clock is fixed: assessed_at = 10, grace = 1, so the cutoff is 9 and an expiry
<= 9 has passed by at least one day. Each stack is assessed exactly once.
*)
EXTENDS Naturals, Integers, Sequences, FiniteSets

Stacks == {"s1", "s2"}
Cutoff == 9

Envs == {"sandbox", "production", "unobserved"}
Statuses == {"terminal", "active", "unobserved"}
ExpiryMissing == -9999
Expiries == {ExpiryMissing, 8, 9, 10, 11}
Protections == {"protected", "unprotected", "unobserved"}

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

\* stack: "same" when inventory.stack_id names the record's stack, "other" otherwise.
\* member: "in_scope" when the record's resource is listed, "wrong_scope" otherwise.
Case(env, status, expiry, prot, inv, owner, stack, member) ==
  [env |-> env, status |-> status, expiry |-> expiry, prot |-> prot,
   inv |-> inv, owner |-> owner, stack |-> stack, member |-> member]

CaseList == <<
  Case("sandbox", "terminal", 8, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "protected", "complete", "clear", "same", "in_scope"),
  Case("production", "terminal", 8, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("unobserved", "terminal", 8, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "unobserved", 8, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "active", 8, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", ExpiryMissing, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 11, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 9, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 10, "unprotected", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unobserved", "complete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "missing", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "incomplete", "clear", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "missing", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "incomplete", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "exempt", "same", "in_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "clear", "same", "wrong_scope"),
  Case("sandbox", "terminal", 8, "unprotected", "complete", "clear", "other", "in_scope"),
  Case("sandbox", "terminal", 8, "protected", "missing", "clear", "same", "in_scope")
>>
CaseSet == {CaseList[i] : i \in 1..Len(CaseList)}
Pairs == CaseSet \X CaseSet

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
  IF c.member = "wrong_scope" \/ c.stack = "other" THEN NA_WrongScope
  ELSE IF c.inv = "missing" THEN NA_MissingStackInventory
  ELSE IF c.inv = "incomplete" THEN NA_IncompleteStackInventory
  ELSE IF c.owner = "missing" THEN NA_MissingOwner
  ELSE IF c.owner = "incomplete" THEN NA_IncompleteOwner
  ELSE IF c.owner = "exempt" THEN NA_OwnerExempt
  ELSE Finding

\* Group::absorb compares evidence, inventory and the inventory's stack. Membership of the
\* record's resource is a per-record overlay, so it is erased before the comparison.
Core(c) == [c EXCEPT !.member = "in_scope"]
Conflicting(p) == Core(p[1]) # Core(p[2])

Actionable(p) ==
  ClassifyEvidence(p[1]) # NotEligible \/ ClassifyEvidence(p[2]) # NotEligible

\* The first failing record decides the overlay, as in the Rust Group.
GroupInventoryOutcome(p) ==
  IF InventoryOutcome(p[1]) # Finding THEN InventoryOutcome(p[1]) ELSE InventoryOutcome(p[2])

Classify(p) ==
  IF Conflicting(p) THEN
    IF Actionable(p) THEN NA_Conflict ELSE NotEligible
  ELSE LET e == ClassifyEvidence(p[1]) IN
    IF e = Finding THEN GroupInventoryOutcome(p) ELSE e

VARIABLES cases, records, done
vars == <<cases, records, done>>

TypeOK ==
  /\ cases \in [Stacks -> Pairs]
  /\ records \in [Stacks -> Seq(Outcomes)]
  /\ done \in [Stacks -> BOOLEAN]

Init ==
  /\ cases \in [Stacks -> Pairs]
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
      /\ ~Conflicting(cases[s])
      /\ cases[s][1].env = "sandbox"
      /\ cases[s][1].status = "terminal"
      /\ cases[s][1].expiry # ExpiryMissing
      /\ cases[s][1].expiry <= Cutoff
      /\ cases[s][1].prot = "unprotected"
      /\ GroupInventoryOutcome(cases[s]) = Finding

RetainedRequiresProtection ==
  \A s \in Stacks :
    records[s] = <<Retained>> => /\ ~Conflicting(cases[s]) /\ cases[s][1].prot = "protected"

\* A conflict is reported when some record is actionable and is silent otherwise.
ConflictFollowsActionability ==
  \A s \in Stacks :
    done[s] /\ Conflicting(cases[s]) =>
      IF Actionable(cases[s]) THEN records[s] = <<NA_Conflict>> ELSE records[s] = <<>>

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
NotReachedSilentConflict ==
  ~(\E s \in Stacks : done[s] /\ Conflicting(cases[s]) /\ ~Actionable(cases[s]))
NotReachedWrongScope == ~(\E s \in Stacks : records[s] = <<NA_WrongScope>>)
\* Two records with the same inventory and evidence, where only one resource is listed.
NotReachedMemberPairWrongScope ==
  ~(\E s \in Stacks :
      records[s] = <<NA_WrongScope>> /\ cases[s][1].member # cases[s][2].member)
NotReachedBothFindings == ~(\A s \in Stacks : records[s] = <<Finding>>)
NotReachedMixedOutcomes == ~(records["s1"] = <<Finding>> /\ records["s2"] = <<Retained>>)

====
