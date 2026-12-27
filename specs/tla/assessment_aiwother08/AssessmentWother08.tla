---- MODULE AssessmentWother08 ----
EXTENDS Naturals, Integers, Sequences, FiniteSets

Stacks == {"s1", "s2"}
GraceSeconds == 1

Envs == {"sandbox", "production", "unobserved"}
TerminalStatuses == {"terminal_a", "terminal_b"}
Statuses == TerminalStatuses \cup {"in_progress", "deleted", "unobserved"}
ExpiryMissing == -9999
Expiries == {ExpiryMissing, 8, 9, 10, 11}
Assessments == {10, 11}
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

Base == [env |-> "sandbox", status |-> "terminal_a", expiry |-> 8, prot |-> "unprotected",
         inv |-> "complete", owner |-> "clear", assessed |-> 10, stack |-> "same",
         ids |-> "full", member |-> "in_scope"]

CaseList == <<
  Base,
  [Base EXCEPT !.prot = "protected"],
  [Base EXCEPT !.env = "production"],
  [Base EXCEPT !.env = "unobserved"],
  [Base EXCEPT !.status = "unobserved"],
  [Base EXCEPT !.status = "in_progress"],
  [Base EXCEPT !.status = "deleted"],
  [Base EXCEPT !.status = "terminal_b"],
  [Base EXCEPT !.expiry = ExpiryMissing],
  [Base EXCEPT !.expiry = 11],
  [Base EXCEPT !.expiry = 9],
  [Base EXCEPT !.expiry = 10],
  [Base EXCEPT !.prot = "unobserved"],
  [Base EXCEPT !.inv = "missing"],
  [Base EXCEPT !.inv = "incomplete"],
  [Base EXCEPT !.owner = "missing"],
  [Base EXCEPT !.owner = "incomplete"],
  [Base EXCEPT !.owner = "exempt"],
  [Base EXCEPT !.member = "wrong_scope"],
  [Base EXCEPT !.stack = "other1"],
  [Base EXCEPT !.stack = "other2"],
  [Base EXCEPT !.ids = "partial"],
  [Base EXCEPT !.ids = "alt"],
  [Base EXCEPT !.assessed = 11],
  [Base EXCEPT !.assessed = 11, !.expiry = 10],
  [Base EXCEPT !.prot = "protected", !.inv = "missing"]
>>
CaseSet == {CaseList[i] : i \in 1..Len(CaseList)}
Pairs == CaseSet \X CaseSet

Cutoff(c) == c.assessed - GraceSeconds

ClassifyEvidence(c) ==
  IF c.env = "unobserved" THEN NA_MissingEnv
  ELSE IF c.env = "production" THEN NotEligible
  ELSE IF c.status = "unobserved" THEN NA_MissingStatus
  ELSE IF c.status \notin TerminalStatuses THEN NotEligible
  ELSE IF c.expiry = ExpiryMissing THEN NA_MissingExpiry
  ELSE IF c.expiry > Cutoff(c) THEN NotEligible
  ELSE IF c.prot = "unobserved" THEN NA_MissingProtection
  ELSE IF c.prot = "protected" THEN Retained
  ELSE Finding

InventoryOutcome(c) ==
  IF c.member = "wrong_scope" \/ c.stack # "same" THEN NA_WrongScope
  ELSE IF c.inv = "missing" THEN NA_MissingStackInventory
  ELSE IF c.inv = "incomplete" THEN NA_IncompleteStackInventory
  ELSE IF c.owner = "missing" THEN NA_MissingOwner
  ELSE IF c.owner = "incomplete" THEN NA_IncompleteOwner
  ELSE IF c.owner = "exempt" THEN NA_OwnerExempt
  ELSE Finding

Core(c) == [c EXCEPT !.member = "in_scope"]
Conflicting(p) == Core(p[1]) # Core(p[2])

Actionable(p) ==
  ClassifyEvidence(p[1]) # NotEligible \/ ClassifyEvidence(p[2]) # NotEligible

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
  /\ cases = [s \in Stacks |-> <<Base, Base>>]
  /\ records = [s \in Stacks |-> <<>>]
  /\ done = [s \in Stacks |-> FALSE]

Assess(s) ==
  /\ ~done[s]
  /\ \E p \in Pairs :
       /\ cases' = [cases EXCEPT ![s] = p]
       /\ records' = [records EXCEPT ![s] =
            IF Classify(p) = NotEligible THEN <<>> ELSE <<Classify(p)>>]
  /\ done' = [done EXCEPT ![s] = TRUE]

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
      /\ cases[s][1].status \in TerminalStatuses
      /\ cases[s][1].expiry # ExpiryMissing
      /\ cases[s][1].expiry <= Cutoff(cases[s][1])
      /\ cases[s][1].prot = "unprotected"
      /\ GroupInventoryOutcome(cases[s]) = Finding

RetainedRequiresProtection ==
  \A s \in Stacks :
    records[s] = <<Retained>> => /\ ~Conflicting(cases[s]) /\ cases[s][1].prot = "protected"

ConflictFollowsActionability ==
  \A s \in Stacks :
    done[s] /\ Conflicting(cases[s]) =>
      IF Actionable(cases[s]) THEN records[s] = <<NA_Conflict>> ELSE records[s] = <<>>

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
NotReachedMemberPairWrongScope ==
  ~(\E s \in Stacks :
      records[s] = <<NA_WrongScope>> /\ cases[s][1].member # cases[s][2].member)
NotReachedBothFindings == ~(\A s \in Stacks : records[s] = <<Finding>>)
NotReachedMixedOutcomes == ~(records["s1"] = <<Finding>> /\ records["s2"] = <<Retained>>)

====
