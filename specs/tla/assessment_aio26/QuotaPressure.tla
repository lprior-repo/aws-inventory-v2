---- MODULE QuotaPressure ----
EXTENDS Naturals, Integers, FiniteSets

Accounts == {"acct-a", "acct-b"}
Coverage == {"fresh", "partial", "missing"}
Evidence == {"known", "unknown", "invalid"}
Ratios == {0, 79, 80, 94, 95, 100}
Growth == {"none", "flat", "decreasing", "increasing"}
NoDate == 0
Dates == {NoDate, 1, 2}

VARIABLES phase, coverage, evidence, ratio, growth, band, threshold, exhaustion_date, accepted
vars == <<phase, coverage, evidence, ratio, growth, band, threshold, exhaustion_date, accepted>>

Init ==
  /\ phase = "input"
  /\ coverage \in [Accounts -> Coverage]
  /\ evidence \in [Accounts -> Evidence]
  /\ ratio \in [Accounts -> Ratios]
  /\ growth \in [Accounts -> Growth]
  /\ band = [a \in Accounts |-> "unknown"]
  /\ threshold = [a \in Accounts |-> 0]
  /\ exhaustion_date = [a \in Accounts |-> NoDate]
  /\ accepted = FALSE

Classify(a) ==
  IF coverage[a] # "fresh" \/ evidence[a] # "known" THEN "unknown"
  ELSE IF ratio[a] >= 95 THEN "critical"
  ELSE IF ratio[a] >= 80 THEN "high"
  ELSE "below-watch"

SetThreshold(a) ==
  IF Classify(a) = "critical" THEN 95
  ELSE IF Classify(a) = "high" THEN 80
  ELSE 0

Decide ==
  /\ phase = "input"
  /\ band' = [a \in Accounts |-> Classify(a)]
  /\ threshold' = [a \in Accounts |-> SetThreshold(a)]
  /\ exhaustion_date' = [a \in Accounts |-> NoDate]
  /\ accepted' = \A a \in Accounts : evidence[a] # "invalid"
  /\ phase' = "settled"
  /\ UNCHANGED <<coverage, evidence, ratio, growth>>

RecordExhaustionDate ==
  /\ phase = "settled"
  /\ exhaustion_date' =
       [a \in DOMAIN exhaustion_date |->
          IF coverage[a] = "fresh"
             /\ evidence[a] = "known"
             /\ growth[a] = "increasing"
             /\ band[a] \in {"high", "critical"}
             /\ ratio[a] < 100
          THEN 1 ELSE NoDate]
  /\ accepted' = accepted
  /\ UNCHANGED <<phase, coverage, evidence, ratio, growth, band, threshold>>

Settle == /\ phase = "settled" /\ UNCHANGED vars
Next == Decide \/ RecordExhaustionDate \/ Settle
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"input", "settled"}
  /\ coverage \in [Accounts -> Coverage]
  /\ evidence \in [Accounts -> Evidence]
  /\ ratio \in [Accounts -> Ratios]
  /\ growth \in [Accounts -> Growth]
  /\ band \in [Accounts -> {"unknown", "below-watch", "high", "critical"}]
  /\ threshold \in [Accounts -> {0, 80, 95}]
  /\ exhaustion_date \in [Accounts -> Dates]
  /\ accepted \in BOOLEAN

UnknownNeverSuccessful ==
  phase = "input" \/ \A a \in Accounts :
    (coverage[a] # "fresh" \/ evidence[a] # "known") =>
      (band[a] = "unknown" /\ threshold[a] = 0 /\ exhaustion_date[a] = NoDate)

ExhaustionDateMatchesEvidence ==
  phase = "input" \/ \A a \in Accounts :
    exhaustion_date[a] # NoDate =>
      (coverage[a] = "fresh"
       /\ evidence[a] = "known"
       /\ growth[a] = "increasing"
       /\ band[a] \in {"high", "critical"}
       /\ ratio[a] < 100)

ThresholdMatchesBand ==
  phase = "input" \/ \A a \in Accounts :
    threshold[a] = IF band[a] = "critical" THEN 95
                   ELSE IF band[a] = "high" THEN 80 ELSE 0

InvalidEvidenceRejected ==
  phase = "input" \/ (\A a \in Accounts : evidence[a] = "invalid" => ~accepted)

NoGrowthHasNoExhaustionDate ==
  \A a \in Accounts : growth[a] # "increasing" => exhaustion_date[a] = NoDate

Happy ==
  /\ phase = "settled"
  /\ coverage = [a \in Accounts |-> "fresh"]
  /\ evidence = [a \in Accounts |-> "known"]
  /\ ratio["acct-a"] = 95
  /\ ratio["acct-b"] = 80
  /\ growth = [a \in Accounts |-> "none"]
  /\ band["acct-a"] = "critical"
  /\ band["acct-b"] = "high"
  /\ threshold["acct-a"] = 95
  /\ threshold["acct-b"] = 80
  /\ exhaustion_date = [a \in Accounts |-> NoDate]
  /\ accepted

Adverse ==
  /\ phase = "settled"
  /\ evidence["acct-a"] = "invalid"
  /\ exhaustion_date["acct-a"] = NoDate
  /\ ~accepted

Boundary ==
  /\ phase = "settled"
  /\ coverage["acct-a"] = "fresh"
  /\ evidence["acct-a"] = "known"
  /\ ratio["acct-a"] = 100
  /\ growth["acct-a"] = "none"
  /\ exhaustion_date["acct-a"] = NoDate
  /\ coverage["acct-b"] = "fresh"
  /\ evidence["acct-b"] = "known"
  /\ ratio["acct-b"] = 80
  /\ growth["acct-b"] = "increasing"
  /\ exhaustion_date["acct-b"] # NoDate

NotReachedHappy == ~Happy
NotReachedAdverse == ~Adverse
NotReachedBoundary == ~Boundary

THEOREM TypeOKIsInvariant == Spec => []TypeOK
THEOREM UnknownIsSafe == Spec => []UnknownNeverSuccessful
THEOREM ThresholdIsExact == Spec => []ThresholdMatchesBand
THEOREM InvalidIsRejected == Spec => []InvalidEvidenceRejected
THEOREM NoGrowthIsSafe == Spec => []NoGrowthHasNoExhaustionDate
THEOREM DatesRequireEvidence == Spec => []ExhaustionDateMatchesEvidence
====
