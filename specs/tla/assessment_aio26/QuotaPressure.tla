---- MODULE QuotaPressure ----
EXTENDS Naturals, Integers

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary"}
NoDate == 0
Ratios == {79, 80, 94, 95, 100}

VARIABLES phase, coverage, evidence, ratio, growth, band, threshold,
          exhaustion_date, published, recovered, confidence
vars == <<phase, coverage, evidence, ratio, growth, band, threshold,
          exhaustion_date, published, recovered, confidence>>

Classify ==
  IF coverage # "fresh" \/ evidence # "known" THEN "unknown"
  ELSE IF ratio >= 95 THEN "critical"
  ELSE IF ratio >= 80 THEN "high"
  ELSE "below-watch"

Threshold ==
  IF Classify = "critical" THEN 95
  ELSE IF Classify = "high" THEN 80
  ELSE 0

InitialRatio == IF Scenario = "boundary" THEN 100 ELSE 95
InitialGrowth == IF Scenario = "happy" THEN "increasing" ELSE "none"
ForecastDate == IF growth = "increasing" /\ ratio < 100 THEN 1 ELSE NoDate

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "input"
  /\ coverage = "fresh"
  /\ evidence = "known"
  /\ ratio = InitialRatio
  /\ ratio \in Ratios
  /\ growth = InitialGrowth
  /\ growth \in {"none", "increasing", "flat", "decreasing"}
  /\ band = "unknown"
  /\ threshold = 0
  /\ exhaustion_date = NoDate
  /\ published = FALSE
  /\ recovered = FALSE
  /\ confidence = "unknown"

Evaluate ==
  /\ phase = "input"
  /\ evidence = "known"
  /\ phase' = "settled"
  /\ band' = Classify
  /\ confidence' = "verified"
  /\ threshold' = Threshold
  /\ exhaustion_date' = ForecastDate
  /\ published' = TRUE
  /\ UNCHANGED <<coverage, evidence, ratio, growth, recovered>>

RejectAfterSuccess ==
  /\ Scenario = "adverse"
  /\ phase = "settled"
  /\ evidence = "known"
  /\ phase' = "rejected"
  /\ evidence' = "invalid"
  /\ band' = "unknown"
  /\ confidence' = "unavailable"
  /\ threshold' = 0
  /\ exhaustion_date' = NoDate
  /\ published' = FALSE
  /\ UNCHANGED <<coverage, ratio, growth, recovered>>

Recover ==
  /\ Scenario = "adverse"
  /\ phase = "rejected"
  /\ phase' = "input"
  /\ coverage' = "fresh"
  /\ evidence' = "known"
  /\ ratio' = 95
  /\ growth' = "none"
  /\ band' = "unknown"
  /\ threshold' = 0
  /\ exhaustion_date' = NoDate
  /\ published' = FALSE
  /\ recovered' = TRUE
  /\ confidence' = "unknown"

SettleUnknownEvidence ==
  /\ Scenario \in {"partial", "missing", "unknown-evidence"}
  /\ phase = "input"
  /\ phase' = "settled"
  /\ UNCHANGED <<coverage, evidence, denominator_zero, ratio, second_ratio, growth,
                 band, second_band, threshold, second_threshold, exhaustion_date,
                 second_exhaustion_date, published, second_published, recovered,
                 confidence, second_confidence>>

Continue ==
  /\ phase \in {"settled", "rejected"}
  /\ UNCHANGED vars

Next == Evaluate \/ RejectAfterSuccess \/ Recover \/ SettleUnknownEvidence \/ Continue
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ Scenario \in Scenarios
  /\ phase \in {"input", "settled", "rejected"}
  /\ coverage \in {"fresh", "partial", "missing"}
  /\ evidence \in {"known", "unknown", "invalid"}
  /\ ratio \in Ratios
  /\ growth \in {"none", "increasing", "flat", "decreasing"}
  /\ band \in {"unknown", "below-watch", "high", "critical"}
  /\ threshold \in {0, 80, 95}
  /\ exhaustion_date \in {NoDate, 1}
  /\ published \in BOOLEAN
  /\ recovered \in BOOLEAN
  /\ confidence \in {"unknown", "verified", "unavailable"}

UnknownNeverSuccessful ==
  (coverage # "fresh" \/ evidence # "known") =>
    (band = "unknown" /\ threshold = 0 /\ exhaustion_date = NoDate /\ ~published)

ThresholdMatchesBand ==
  threshold = IF band = "critical" THEN 95
               ELSE IF band = "high" THEN 80 ELSE 0

SafePublication ==
  published => coverage = "fresh" /\ evidence = "known"

ConfidenceMatchesEvidence ==
  confidence = "verified" => coverage = "fresh" /\ evidence = "known"

UnavailableIsNotSuccess ==
  confidence = "unavailable" => (~published /\ band = "unknown"
    /\ threshold = 0 /\ exhaustion_date = NoDate)

InvalidDenominatorIsUnavailable ==
  evidence = "invalid" => (~published /\ band = "unknown"
       /\ threshold = 0 /\ exhaustion_date = NoDate)

NoGrowthHasNoExhaustionDate == growth # "increasing" => exhaustion_date = NoDate

ExhaustionDateMatchesEvidence == exhaustion_date # NoDate =>
  (coverage = "fresh" /\ evidence = "known" /\ growth = "increasing"
   /\ ratio < 100 /\ band \in {"high", "critical"})

  (phase = "settled" /\ coverage = "fresh" /\ evidence = "known" /\ ~denominator_zero) =>
NinetyFivePrecedesEighty ==
  Scenario = "happy" /\ phase = "settled" => (band = "critical" /\ threshold = 95)

Happy ==
  Scenario = "happy" /\ phase = "settled" /\ published
  /\ band = "critical" /\ threshold = 95 /\ exhaustion_date = 1

Adverse ==
  /\ Scenario = "adverse" /\ phase = "rejected" /\ evidence = "invalid" /\ ~published
  /\ band = "unknown" /\ confidence = "unavailable"
  /\ threshold = 0 /\ exhaustion_date = NoDate

Boundary ==
  Scenario = "boundary" /\ phase = "settled" /\ published
  /\ ratio = 100 /\ growth = "none" /\ exhaustion_date = NoDate

NotReachedHappy == ~Happy
NotReachedAdverse == ~Adverse
NotReachedBoundary == ~Boundary

Recovery ==
  Scenario = "adverse" /\ recovered /\ phase = "settled" /\ evidence = "known"
  /\ coverage = "fresh" /\ ratio = 95 /\ growth = "none"
  /\ band = "critical" /\ confidence = "verified"
  /\ threshold = 95 /\ exhaustion_date = NoDate
  /\ published

NotReachedRecovery == ~Recovery

THEOREM TypeOKIsInvariant == Spec => []TypeOK
THEOREM UnknownIsSafe == Spec => []UnknownNeverSuccessful
THEOREM ThresholdIsExact == Spec => []ThresholdMatchesBand
THEOREM PublicationIsSafe == Spec => []SafePublication
THEOREM InvalidIsUnavailable == Spec => []InvalidDenominatorIsUnavailable
THEOREM NoGrowthIsSafe == Spec => []NoGrowthHasNoExhaustionDate
THEOREM DatesRequireEvidence == Spec => []ExhaustionDateMatchesEvidence
THEOREM 95Precedes80 == Spec => []NinetyFivePrecedesEighty
====
