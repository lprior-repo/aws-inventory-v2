---- MODULE AssessmentAie07 ----
EXTENDS Integers, FiniteSets, Sequences

Row(id, order, eligibility, amount, verified, uncertain, scope) ==
  [id |-> id,
   order |-> order,
   eligibility |-> eligibility,
   amount |-> amount,
   verified |-> verified,
   uncertain |-> uncertain,
   scope |-> scope]

TopLimit == 2

RowsEligibleComplete ==
  {Row("r1", 1, "eligible", 5, TRUE, TRUE, "complete"),
   Row("r2", 2, "eligible", 5, TRUE, TRUE, "complete"),
   Row("r3", 3, "eligible", 4, TRUE, FALSE, "complete"),
   Row("r0", 0, "eligible", 0, TRUE, FALSE, "complete"),
   Row("d1", 4, "default", 9, FALSE, FALSE, "partial")}

RowsPartial ==
  {Row("r1", 1, "eligible", 5, TRUE, TRUE, "complete"),
   Row("r2", 2, "eligible", 5, TRUE, TRUE, "partial"),
   Row("r3", 3, "eligible", 4, TRUE, FALSE, "complete"),
   Row("r0", 0, "eligible", 0, TRUE, FALSE, "complete"),
   Row("d1", 4, "default", 9, FALSE, FALSE, "partial")}

RowsUnverified ==
  {Row("r1", 1, "eligible", 5, FALSE, TRUE, "complete"),
   Row("r2", 2, "eligible", 7, TRUE, FALSE, "complete"),
   Row("r3", 3, "eligible", 4, TRUE, FALSE, "complete"),
   Row("d1", 4, "default", 9, FALSE, FALSE, "partial")}

RowsDefaultsOnly ==
  {Row("d1", 4, "default", 9, FALSE, FALSE, "partial")}

ModelRows == RowsEligibleComplete \union RowsPartial \union RowsUnverified \union RowsDefaultsOnly

Opportunity(r) ==
  [id |-> r.id,
   order |-> r.order,
   amount |-> r.amount,
   basis |-> "incremental",
   source_evidence |-> "cost-report",
   uncertain |-> r.uncertain,
   next_action |-> IF r.uncertain THEN "collect-missing" ELSE "assess"]

Before(left, right) ==
  left.amount > right.amount \/ (left.amount = right.amount /\ left.order < right.order)

RECURSIVE OrderRows(_)
OrderRows(rows) ==
  IF rows = {} THEN <<>>
  ELSE LET best == CHOOSE row \in rows : \A other \in rows : other = row \/ Before(row, other)
       IN <<best>> \o OrderRows(rows \ {best})

TopRows(rows) ==
  LET ordered == OrderRows(rows)
      count == IF Len(ordered) < TopLimit THEN Len(ordered) ELSE TopLimit
  IN SubSeq(ordered, 1, count)

OpportunitySequence(rows) ==
  LET publishable == {r \in rows :
        r.eligibility = "eligible" /\ r.scope = "complete" /\ r.verified /\ r.amount > 0}
      top == TopRows(publishable)
  IN IF Len(top) = 0 THEN <<>>
     ELSE [index \in 1..Len(top) |-> Opportunity(top[index])]

OpportunitySet(sequence) == {sequence[index] : index \in 1..Len(sequence)}

ExecutiveView(rows) ==
  LET all_complete == \A r \in rows : r.eligibility # "eligible" \/ r.scope = "complete"
      all_verified == \A r \in rows : r.eligibility # "eligible" \/ r.verified
      covered == {r \in rows : r.eligibility = "eligible" /\ r.scope = "complete"}
      assessed == all_complete /\ all_verified /\ Cardinality(covered) > 0
      reason == IF ~all_complete THEN "partial-scope"
                ELSE IF ~all_verified THEN "unverified-opportunity"
                ELSE IF Cardinality(covered) = 0 THEN "no-covered-eligible"
                ELSE "none"
      uncovered == {r \in rows : r.eligibility = "eligible" /\ r.scope # "complete"}
  IN [assessed |-> assessed,
      eligible |-> Cardinality(covered),
      uncovered |-> Cardinality(uncovered),
      defaults |-> Cardinality({r \in rows : r.eligibility = "default"}),
      opportunities |-> IF assessed THEN OpportunitySequence(rows) ELSE <<>>,
      reason |-> reason,
      next_action |-> IF assessed THEN "review-verified" ELSE "collect-missing"]

VARIABLES phase, rows, view
vars == <<phase, rows, view>>

Init ==
  /\ phase = "ready"
  /\ rows = {}
  /\ view = ExecutiveView({})

AssessComplete ==
  /\ phase = "ready"
  /\ rows' = RowsEligibleComplete
  /\ view' = ExecutiveView(rows')
  /\ phase' = "assessed-valid"

AssessUnverified ==
  /\ phase = "ready"
  /\ rows' = RowsUnverified
  /\ view' = ExecutiveView(rows')
  /\ phase' = "adverse-unverified"

AssessDefaultsOnly ==
  /\ phase = "ready"
  /\ rows' = RowsDefaultsOnly
  /\ view' = ExecutiveView(rows')
  /\ phase' = "adverse-no-covered"

RecoverNoCovered ==
  /\ phase = "adverse-no-covered"
  /\ rows' = RowsEligibleComplete
  /\ view' = ExecutiveView(rows')
  /\ phase' = "recovered-valid"

AssessPartial ==
  /\ phase = "assessed-valid"
  /\ rows' = RowsPartial
  /\ view' = ExecutiveView(rows')
  /\ phase' = "adverse-partial"

RecoverComplete ==
  /\ phase = "adverse-partial"
  /\ rows' = RowsEligibleComplete
  /\ view' = ExecutiveView(rows')
  /\ phase' = "recovered-valid"

RecoverPartial ==
  /\ phase = "recovered-valid"
  /\ rows' = RowsPartial
  /\ view' = ExecutiveView(rows')
  /\ phase' = "adverse-partial"

UnverifiedToValid ==
  /\ phase = "adverse-unverified"
  /\ rows' = RowsEligibleComplete
  /\ view' = ExecutiveView(rows')
  /\ phase' = "assessed-valid"

Next == AssessComplete \/ AssessUnverified \/ AssessDefaultsOnly \/ RecoverNoCovered \/ AssessPartial
          \/ RecoverComplete \/ RecoverPartial \/ UnverifiedToValid

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"ready", "assessed-valid", "adverse-partial", "recovered-valid", "adverse-unverified", "adverse-no-covered"}
  /\ rows \subseteq ModelRows

ViewMatchesRows == view = ExecutiveView(rows)

DefaultRowsExcluded ==
  \A r \in rows : r.eligibility = "eligible" \/ \A o \in OpportunitySet(view.opportunities) : o.id # r.id

OpportunitiesOrdered ==
  \A index \in 1..(Len(view.opportunities) - 1) :
    LET current == view.opportunities[index]
        next == view.opportunities[index + 1]
    IN current.amount > next.amount \/ (current.amount = next.amount /\ current.order < next.order)

AssessedOnlyOnCompleteVerifiedEvidence ==
  view.assessed => /\ (\A r \in rows : r.eligibility # "eligible" \/ r.scope = "complete")
                    /\ (\A r \in rows : r.eligibility # "eligible" \/ r.verified)
                    /\ Cardinality({r \in rows : r.eligibility = "eligible" /\ r.scope = "complete"}) > 0

NoCoveredEligibleSubjectsNotAssessed ==
  Cardinality({r \in rows : r.eligibility = "eligible" /\ r.scope = "complete"}) = 0 =>
    /\ ~view.assessed
    /\ view.reason = "no-covered-eligible"
    /\ view.opportunities = <<>>

PartialIsNotAssessed ==
  phase = "adverse-partial" =>
    /\ ~view.assessed
    /\ view.reason = "partial-scope"
    /\ view.opportunities = <<>>

UnverifiedIsNotAssessed ==
  phase = "adverse-unverified" =>
    /\ ~view.assessed
    /\ view.reason = "unverified-opportunity"
    /\ view.opportunities = <<>>

DenominatorsCovered ==
  /\ view.eligible = Cardinality({r \in rows : r.eligibility = "eligible" /\ r.scope = "complete"})
  /\ view.uncovered = Cardinality({r \in rows : r.eligibility = "eligible" /\ r.scope # "complete"})
  /\ view.eligible + view.uncovered = Cardinality({r \in rows : r.eligibility = "eligible"})
  /\ (view.assessed => view.defaults = Cardinality({r \in rows : r.eligibility = "default"}))

OpportunitiesMatchEvidence ==
  view.assessed => view.opportunities = OpportunitySequence(rows)

OpportunityAmountsPositive ==
  /\ Len(view.opportunities) <= TopLimit
  /\ \A o \in OpportunitySet(view.opportunities) : o.amount > 0

NextActionReflectsUncertainty ==
  \A o \in OpportunitySet(view.opportunities) :
    o.next_action = "collect-missing" <=> \A r \in rows : r.id = o.id => r.uncertain

Safety ==
  /\ TypeOK
  /\ ViewMatchesRows
  /\ DefaultRowsExcluded
  /\ OpportunitiesOrdered
  /\ AssessedOnlyOnCompleteVerifiedEvidence
  /\ NoCoveredEligibleSubjectsNotAssessed
  /\ PartialIsNotAssessed
  /\ UnverifiedIsNotAssessed
  /\ DenominatorsCovered
  /\ OpportunitiesMatchEvidence
  /\ OpportunityAmountsPositive
  /\ NextActionReflectsUncertainty

NotReachedAssessedValid == ~(phase = "assessed-valid")
NotReachedAdversePartial == ~(phase = "adverse-partial")
NotReachedRecoveredValid == ~(phase = "recovered-valid")
NotReachedAdverseUnverified == ~(phase = "adverse-unverified")
NotReachedNoCoveredEligible == ~(phase = "adverse-no-covered")
====