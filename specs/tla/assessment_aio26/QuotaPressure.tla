---- MODULE QuotaPressure ----
EXTENDS Naturals, Integers

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary", "partial", "missing", "unknown-evidence"}
NoDate == 0
Ratios == {0, 79, 80, 94, 95, 100}

VARIABLES phase, coverage, evidence, denominator_zero, ratio, second_ratio,
          growth, band, second_band, threshold, second_threshold,
          exhaustion_date, second_exhaustion_date, published, second_published,
          recovered, confidence, second_confidence
vars == <<phase, coverage, evidence, denominator_zero, ratio, second_ratio,
          growth, band, second_band, threshold, second_threshold,
          exhaustion_date, second_exhaustion_date, published, second_published,
          recovered, confidence, second_confidence>>

Classify(value, input_coverage, input_evidence) ==
  IF input_coverage # "fresh" \/ input_evidence # "known" THEN "unknown"
  ELSE IF value >= 95 THEN "critical"
  ELSE IF value >= 80 THEN "high"
  ELSE "below-watch"

Threshold(input_band) ==
  IF input_band = "critical" THEN 95
  ELSE IF input_band = "high" THEN 80
  ELSE 0

PressureRank(input_band) ==
  IF input_band = "critical" THEN 4
  ELSE IF input_band = "high" THEN 3
  ELSE IF input_band = "below-watch" THEN 2
  ELSE IF input_band = "unknown" THEN 1
  ELSE 0

HigherPressureFirst(left_band, right_band) == PressureRank(left_band) > PressureRank(right_band)

ForecastDate(value, input_growth, input_coverage, input_evidence) ==
  IF input_coverage = "fresh" /\ input_evidence = "known" /\ input_growth = "increasing" /\ value < 100
  THEN 1 ELSE NoDate

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "input"
  /\ coverage = IF Scenario = "partial" THEN "partial"
                ELSE IF Scenario = "missing" THEN "missing" ELSE "fresh"
  /\ evidence = IF Scenario = "unknown-evidence" THEN "unknown" ELSE "known"
  /\ denominator_zero = FALSE
  /\ ratio = IF Scenario = "boundary" THEN 100 ELSE 95
  /\ second_ratio = IF Scenario \in {"happy", "adverse"} THEN 80 ELSE ratio
  /\ ratio \in Ratios
  /\ second_ratio \in Ratios
  /\ growth = IF Scenario = "happy" THEN "increasing" ELSE "none"
  /\ growth \in {"none", "increasing", "flat", "decreasing"}
  /\ band = "unknown"
  /\ second_band = "unknown"
  /\ threshold = 0
  /\ second_threshold = 0
  /\ exhaustion_date = NoDate
  /\ second_exhaustion_date = NoDate
  /\ published = FALSE
  /\ second_published = FALSE
  /\ recovered = FALSE
  /\ confidence = "unknown"
  /\ second_confidence = "unknown"

Evaluate ==
  /\ phase = "input"
  /\ phase' = IF denominator_zero \/ evidence = "invalid" THEN "rejected" ELSE "settled"
  /\ ratio' = IF denominator_zero THEN 0 ELSE ratio
  /\ second_ratio' = IF denominator_zero THEN 0 ELSE second_ratio
  /\ band' = IF denominator_zero \/ evidence = "invalid" THEN "unknown"
             ELSE Classify(ratio, coverage, evidence)
  /\ second_band' = IF denominator_zero \/ evidence = "invalid" THEN "unknown"
                    ELSE Classify(second_ratio, coverage, evidence)
  /\ confidence' = IF denominator_zero \/ evidence = "invalid" THEN "unavailable"
                   ELSE IF coverage = "fresh" /\ evidence = "known" /\ band' # "unknown" THEN "verified"
                   ELSE "unknown"
  /\ second_confidence' = IF denominator_zero \/ evidence = "invalid" THEN "unavailable"
                          ELSE IF coverage = "fresh" /\ evidence = "known" /\ second_band' # "unknown" THEN "verified"
                          ELSE "unknown"
  /\ threshold' = Threshold(band')
  /\ second_threshold' = Threshold(second_band')
  /\ exhaustion_date' = IF denominator_zero \/ band' = "unknown" THEN NoDate
                        ELSE ForecastDate(ratio, growth, coverage, evidence)
  /\ second_exhaustion_date' = IF denominator_zero \/ second_band' = "unknown" THEN NoDate
                               ELSE ForecastDate(second_ratio, growth, coverage, evidence)
  /\ published' = ~denominator_zero /\ coverage = "fresh" /\ evidence = "known" /\ band' # "unknown"
  /\ second_published' = ~denominator_zero /\ coverage = "fresh" /\ evidence = "known" /\ second_band' # "unknown"
  /\ UNCHANGED <<coverage, evidence, denominator_zero, growth, recovered>>

RejectAfterSuccess ==
  /\ Scenario = "adverse" /\ phase = "settled" /\ ~denominator_zero
  /\ phase' = "rejected"
  /\ denominator_zero' = TRUE
  /\ ratio' = 0
  /\ second_ratio' = 0
  /\ band' = "unknown"
  /\ second_band' = "unknown"
  /\ threshold' = 0
  /\ second_threshold' = 0
  /\ exhaustion_date' = NoDate
  /\ second_exhaustion_date' = NoDate
  /\ published' = FALSE
  /\ second_published' = FALSE
  /\ confidence' = "unavailable"
  /\ second_confidence' = "unavailable"
  /\ UNCHANGED <<coverage, evidence, growth, recovered>>

Recover ==
  /\ Scenario = "adverse"
  /\ phase = "rejected"
  /\ phase' = "input"
  /\ coverage' = "fresh"
  /\ evidence' = "known"
  /\ denominator_zero' = FALSE
  /\ ratio' = 95
  /\ second_ratio' = 80
  /\ growth' = "none"
  /\ band' = "unknown"
  /\ second_band' = "unknown"
  /\ threshold' = 0
  /\ second_threshold' = 0
  /\ exhaustion_date' = NoDate
  /\ second_exhaustion_date' = NoDate
  /\ published' = FALSE
  /\ second_published' = FALSE
  /\ recovered' = TRUE
  /\ confidence' = "unknown"
  /\ second_confidence' = "unknown"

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
  /\ denominator_zero \in BOOLEAN
  /\ ratio \in Ratios
  /\ second_ratio \in Ratios
  /\ growth \in {"none", "increasing", "flat", "decreasing"}
  /\ band \in {"unknown", "below-watch", "high", "critical"}
  /\ second_band \in {"unknown", "below-watch", "high", "critical"}
  /\ threshold \in {0, 80, 95}
  /\ second_threshold \in {0, 80, 95}
  /\ exhaustion_date \in {NoDate, 1}
  /\ second_exhaustion_date \in {NoDate, 1}
  /\ published \in BOOLEAN
  /\ second_published \in BOOLEAN
  /\ recovered \in BOOLEAN
  /\ confidence \in {"unknown", "verified", "unavailable"}
  /\ second_confidence \in {"unknown", "verified", "unavailable"}

UnknownNeverSuccessful ==
  /\ ((coverage # "fresh" \/ evidence # "known") =>
      (band = "unknown" /\ threshold = 0 /\ exhaustion_date = NoDate /\ ~published))
  /\ ((coverage # "fresh" \/ evidence # "known") =>
      (second_band = "unknown" /\ second_threshold = 0 /\
       second_exhaustion_date = NoDate /\ ~second_published))

ThresholdMatchesBand ==
  /\ threshold = IF band = "critical" THEN 95 ELSE IF band = "high" THEN 80 ELSE 0
  /\ second_threshold = IF second_band = "critical" THEN 95
                        ELSE IF second_band = "high" THEN 80 ELSE 0

SafePublication ==
  /\ (published => coverage = "fresh" /\ evidence = "known" /\ ~denominator_zero)
  /\ (second_published => coverage = "fresh" /\ evidence = "known" /\ ~denominator_zero)

ConfidenceMatchesEvidence ==
  /\ (confidence = "verified" => coverage = "fresh" /\ evidence = "known" /\ ~denominator_zero)
  /\ (second_confidence = "verified" => coverage = "fresh" /\ evidence = "known" /\ ~denominator_zero)

UnavailableIsNotSuccess ==
  /\ (confidence = "unavailable" => ~published /\ band = "unknown" /\
      threshold = 0 /\ exhaustion_date = NoDate)
  /\ (second_confidence = "unavailable" => ~second_published /\ second_band = "unknown" /\
      second_threshold = 0 /\ second_exhaustion_date = NoDate)

InvalidDenominatorIsUnavailable ==
  denominator_zero =>
    (~published /\ ~second_published /\ ratio = 0 /\ second_ratio = 0 /\
     band = "unknown" /\ second_band = "unknown" /\ threshold = 0 /\ second_threshold = 0 /\
     exhaustion_date = NoDate /\ second_exhaustion_date = NoDate /\
     confidence = "unavailable" /\ second_confidence = "unavailable")

NoGrowthHasNoExhaustionDate ==
  /\ (growth # "increasing" => exhaustion_date = NoDate)
  /\ (growth # "increasing" => second_exhaustion_date = NoDate)

ExhaustionDateMatchesEvidence ==
  /\ (exhaustion_date # NoDate => coverage = "fresh" /\ evidence = "known" /\
      growth = "increasing" /\ ratio < 100 /\ band \in {"high", "critical"})
  /\ (second_exhaustion_date # NoDate => coverage = "fresh" /\ evidence = "known" /\
      growth = "increasing" /\ second_ratio < 100 /\ second_band \in {"high", "critical"})

RankingOrder ==
  (phase = "settled" /\ coverage = "fresh" /\ evidence = "known" /\ ~denominator_zero) =>
    (band = Classify(ratio, coverage, evidence) /\
     second_band = Classify(second_ratio, coverage, evidence) /\
     (ratio > second_ratio => PressureRank(band) >= PressureRank(second_band)) /\
     (ratio = 95 /\ second_ratio = 80 => HigherPressureFirst(band, second_band)))

NinetyFivePrecedesEighty ==
  Scenario = "happy" /\ phase = "settled" =>
    (ratio = 95 /\ second_ratio = 80 /\ band = "critical" /\ second_band = "high" /\
     HigherPressureFirst(band, second_band))

Happy ==
  Scenario = "happy" /\ phase = "settled" /\ published /\ second_published /\
  ratio = 95 /\ second_ratio = 80 /\ band = "critical" /\ second_band = "high" /\
  exhaustion_date = 1 /\ second_exhaustion_date = 1

PartialCase ==
  Scenario = "partial" /\ phase = "settled" /\ coverage = "partial" /\
  band = "unknown" /\ second_band = "unknown" /\
  confidence = "unknown" /\ second_confidence = "unknown" /\
  threshold = 0 /\ second_threshold = 0 /\ ~published /\ ~second_published

MissingCase ==
  Scenario = "missing" /\ phase = "settled" /\ coverage = "missing" /\
  band = "unknown" /\ second_band = "unknown" /\
  confidence = "unknown" /\ second_confidence = "unknown" /\
  threshold = 0 /\ second_threshold = 0 /\ ~published /\ ~second_published

UnknownEvidenceCase ==
  Scenario = "unknown-evidence" /\ phase = "settled" /\ evidence = "unknown" /\
  band = "unknown" /\ second_band = "unknown" /\
  confidence = "unknown" /\ second_confidence = "unknown" /\
  threshold = 0 /\ second_threshold = 0 /\ ~published /\ ~second_published

Adverse ==
  /\ Scenario = "adverse" /\ phase = "rejected" /\ denominator_zero
  /\ ratio = 0 /\ second_ratio = 0 /\ ~published /\ ~second_published
  /\ band = "unknown" /\ second_band = "unknown"
  /\ confidence = "unavailable" /\ second_confidence = "unavailable"
  /\ threshold = 0 /\ second_threshold = 0 /\ exhaustion_date = NoDate
  /\ second_exhaustion_date = NoDate

Boundary ==
  Scenario = "boundary" /\ phase = "settled" /\ published /\ second_published /\
  ratio = 100 /\ second_ratio = 100 /\ growth = "none" /\
  exhaustion_date = NoDate /\ second_exhaustion_date = NoDate

NotReachedHappy == ~Happy
NotReachedAdverse == ~Adverse
NotReachedBoundary == ~Boundary

Recovery ==
  Scenario = "adverse" /\ recovered /\ phase = "settled" /\ ~denominator_zero /\
  coverage = "fresh" /\ evidence = "known" /\ ratio = 95 /\ second_ratio = 80 /\
  growth = "none" /\ band = "critical" /\ second_band = "high" /\
  confidence = "verified" /\ second_confidence = "verified" /\
  threshold = 95 /\ second_threshold = 80 /\ exhaustion_date = NoDate /\
  second_exhaustion_date = NoDate /\ published /\ second_published

PartialState ==
  Scenario = "partial" /\ phase = "settled" /\ coverage = "partial" /\
  band = "unknown" /\ second_band = "unknown" /\
  confidence = "unknown" /\ second_confidence = "unknown" /\
  threshold = 0 /\ second_threshold = 0 /\ ~published /\ ~second_published

MissingState ==
  Scenario = "missing" /\ phase = "settled" /\ coverage = "missing" /\
  band = "unknown" /\ second_band = "unknown" /\
  confidence = "unknown" /\ second_confidence = "unknown" /\
  threshold = 0 /\ second_threshold = 0 /\ ~published /\ ~second_published

UnknownEvidenceState ==
  Scenario = "unknown-evidence" /\ phase = "settled" /\ evidence = "unknown" /\
  band = "unknown" /\ second_band = "unknown" /\
  confidence = "unknown" /\ second_confidence = "unknown" /\
  threshold = 0 /\ second_threshold = 0 /\ ~published /\ ~second_published

NotReachedPartial == ~PartialState
NotReachedMissing == ~MissingState
NotReachedUnknownEvidence == ~UnknownEvidenceState

NotReachedRecovery == ~Recovery

THEOREM TypeOKIsInvariant == Spec => []TypeOK
THEOREM UnknownIsSafe == Spec => []UnknownNeverSuccessful
THEOREM ThresholdIsExact == Spec => []ThresholdMatchesBand
THEOREM PublicationIsSafe == Spec => []SafePublication
THEOREM InvalidIsUnavailable == Spec => []InvalidDenominatorIsUnavailable
THEOREM NoGrowthIsSafe == Spec => []NoGrowthHasNoExhaustionDate
THEOREM DatesRequireEvidence == Spec => []ExhaustionDateMatchesEvidence
THEOREM RankingIsOrdered == Spec => []RankingOrder
THEOREM 95Precedes80 == Spec => []NinetyFivePrecedesEighty
THEOREM PartialEvidenceIsUnknown == Spec => []UnknownNeverSuccessful
THEOREM MissingEvidenceIsUnknown == Spec => []UnknownNeverSuccessful
THEOREM UnknownEvidenceIsUnknown == Spec => []UnknownNeverSuccessful
====
