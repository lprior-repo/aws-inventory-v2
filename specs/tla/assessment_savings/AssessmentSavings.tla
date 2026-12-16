---- MODULE AssessmentSavings ----
EXTENDS Naturals, FiniteSets
Offer(r, p, n) == [resource |-> r, period |-> p, amount |-> n]
Options == {Offer("A", 1, 2), Offer("A", 1, 3), Offer("B", 1, 2), Offer("A", 2, 2)}
Key(o) == <<o.resource, o.period>>
Keys == {Key(o) : o \in Options}
Winners(os) == {o \in os : ~(\E x \in os : Key(x) = Key(o) /\ x.amount > o.amount)}
Total(os) == Cardinality(UNION {{<<o, i>> : i \in 1..o.amount} : o \in os})
Sources == {"comparable", "missing", "different-period"}
VARIABLES offers, selected, phase, basis, before, after, proposed, addressed, verified
vars == <<offers, selected, phase, basis, before, after, proposed, addressed, verified>>
Init ==
  /\ phase = "propose" /\ offers \in SUBSET Options /\ selected = {}
  /\ proposed = 0 /\ addressed = 0 /\ verified = 0
  /\ basis = "pending" /\ before = 0 /\ after = 0
Choose ==
  /\ phase = "propose"
  /\ selected' = Winners(offers)
  /\ proposed' = Total(selected')
  /\ phase' = IF offers = {} THEN "done" ELSE "review"
  /\ UNCHANGED <<offers, addressed, verified, basis, before, after>>
Review ==
  /\ phase = "review"
  /\ \/ /\ phase' = "measure" /\ addressed' = proposed
     \/ /\ phase' = "done" /\ addressed' = 0
  /\ UNCHANGED <<offers, selected, proposed, verified, basis, before, after>>
Measure ==
  /\ phase = "measure" /\ basis' \in Sources /\ before' \in 0..4 /\ after' \in 0..4
  /\ verified' = IF basis' = "comparable" /\ before' > after' THEN before' - after' ELSE 0
  /\ phase' = "done"
  /\ UNCHANGED <<offers, selected, proposed, addressed>>
Next == Choose \/ Review \/ Measure \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"propose", "review", "measure", "done"} /\ basis \in Sources \cup {"pending"}
  /\ offers \subseteq Options /\ selected \subseteq offers
  /\ proposed \in 0..7 /\ addressed \in 0..7 /\ verified \in 0..4
  /\ before \in 0..4 /\ after \in 0..4
OneOpportunity ==
  /\ addressed \in {0, proposed}
  /\ proposed = 2 * Cardinality(selected) + Cardinality({o \in selected : o.amount = 3})
  /\ \A key \in Keys : Cardinality({o \in selected : Key(o) = key}) <= 1
  /\ phase # "propose" =>
       (\A o \in offers : \E w \in selected : Key(w) = Key(o) /\ w.amount >= o.amount)
VerifiedOnly ==
  /\ (verified > 0 <=> addressed > 0 /\ basis = "comparable" /\ before > after)
  /\ (verified > 0 => phase = "done" /\ before = after + verified)
ReachedHappy == verified > 0 /\ verified # proposed
ReachedFailure == phase = "done" /\ basis = "missing" /\ before > after /\ verified = 0
ReachedEdge == offers = Options /\ Cardinality(selected) = 3 /\ addressed = 7 /\ proposed = 7 /\ phase = "done"
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
