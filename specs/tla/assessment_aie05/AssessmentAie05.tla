---- MODULE AssessmentAie05 ----
EXTENDS Integers, FiniteSets, Sequences

RECURSIVE SumInput(_, _)
RECURSIVE SumVerified(_)
RECURSIVE SumAmounts(_)
RECURSIVE SumResultAmounts(_)
RECURSIVE ConnectedIntervals(_)

Amount(n) == [kind |-> "sum", value |-> n]
NoAmount == [kind |-> "not-summed"]
AmountRange == -200..200
TotalRange == -600..600
Measured(n) == [status |-> "measured", value |-> n]
IncompleteYield == [status |-> "incomplete"]
MissingYield == [status |-> "missing"]
VerifiedZero == Measured(0)
Window(start, end) == [status |-> "bounded", start |-> start, end |-> end]
NoInterval == [status |-> "none"]
ValidInterval(i) == i.status = "bounded" /\ i.start < i.end
IntervalsOverlap(a, b) ==
  ValidInterval(a) /\ ValidInterval(b) /\ a.start < b.end /\ b.start < a.end
AdjacentIntervals(a, b) ==
  ValidInterval(a) /\ ValidInterval(b) /\ (a.end = b.start \/ b.end = a.start)

ResourceEligible == [id |-> "R1", kind |-> "eligible"]
ResourceDefault == [id |-> "R2", kind |-> "default"]
ResourcePartial == [id |-> "R3", kind |-> "eligible"]
ResourceUnknown == [id |-> "R4", kind |-> "eligible"]
NoResource == [id |-> "none", kind |-> "none"]
Resources == {ResourceEligible, ResourceDefault, ResourcePartial, ResourceUnknown, NoResource}
ScopeKnown == "complete"
ScopePartial == "partial"
ScopeUnknown == "unobserved"
ScopeOutcomes == {ScopeKnown, ScopePartial, ScopeUnknown}
Currencies == {"USD", "EUR"}
Components == {"C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10", "C11", "C12"}
Groups == {"G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9", "G10", "G11", "G12"}
Windows == {Window(s, e): s \in 0..30, e \in 0..30, s < e}

Candidate(alternative, rank, eligible, basis, resource, component, interval, group,
          currency, gross, incremental, uncertain, yieldInfo, evidence) ==
  [alternative |-> alternative, rank |-> rank, eligible |-> eligible, basis |-> basis,
   resource |-> resource, component |-> component, interval |-> interval, group |-> group,
   currency |-> currency, gross |-> gross, incremental |-> incremental,
   uncertain |-> uncertain, yieldInfo |-> yieldInfo, evidence |-> evidence]

ValidA == Candidate("A", 1, TRUE, 3, ResourceEligible, "C1", Window(10, 20), "G1",
                    "USD", 120, 100, 20, Measured(80), "E1")
ValidB == Candidate("B", 2, TRUE, 3, ResourceEligible, "C1", Window(15, 25), "G1",
                    "USD", 90, 60, 10, Measured(60), "E1")
ValidC == Candidate("C", 3, TRUE, 3, ResourceEligible, "C1", Window(20, 30), "G1",
                    "USD", 70, 50, 20, IncompleteYield, "E3")
ValidInput == {ValidA, ValidB, ValidC}

PartialCandidate == Candidate("P", 4, TRUE, 3, ResourcePartial, "C4", Window(10, 20), "G4",
                              "USD", 30, 20, 10, Measured(15), "E9")
UnknownCandidate == Candidate("U", 5, TRUE, 2, ResourceUnknown, "C5", Window(10, 20), "G5",
                               "USD", 10, 10, 0, MissingYield, "E11")
CrossGroupCandidate == Candidate("D", 6, TRUE, 3, ResourceEligible, "C1", Window(19, 21), "G2",
                                 "USD", 40, 30, 10, Measured(30), "E10")
CrossGroupInput == {ValidA, CrossGroupCandidate}
ScopeConflictCandidate == Candidate("S", 7, TRUE, 2, ResourceEligible, "C2", Window(25, 30), "G2",
                                    "USD", 10, 10, 0, Measured(10), "E30")
ScopeConflictInput == {ScopeConflictCandidate}
BadUSD == Candidate("X", 8, TRUE, 3, ResourceEligible, "C1", Window(10, 20), "G1",
                    "USD", 120, 100, 20, Measured(80), "E4")
BadEUR == Candidate("Y", 9, TRUE, 3, ResourceEligible, "C1", Window(15, 25), "G1",
                    "EUR", 90, 60, 10, Measured(60), "E5")
BadIndependent == Candidate("I", 10, TRUE, 2, ResourceEligible, "C2", Window(25, 30), "G2",
                            "USD", 40, 40, 0, Measured(40), "E8")
BadInput == {BadUSD, BadEUR, BadIndependent}
BoundaryOne == Candidate("none", 11, TRUE, 1, ResourceDefault, "C2", Window(10, 20), "G2",
                         "USD", 40, 40, 0, VerifiedZero, "E6")
BoundaryTwo == Candidate("none", 12, TRUE, 1, ResourceDefault, "C3", Window(10, 20), "G3",
                         "USD", 60, 60, 10, MissingYield, "E7")
BoundaryInput == {BoundaryOne, BoundaryTwo}
MixedBasisCandidate == Candidate("none", 12, TRUE, 2, ResourceDefault, "C3", Window(10, 20), "G3",
                                 "USD", 60, 60, 10, MissingYield, "E7")
MixedBasisInput == {BoundaryOne, MixedBasisCandidate}
MixedConflictCandidate == Candidate("none", 12, TRUE, 2, ResourceDefault, "C3", Window(10, 20), "G3",
                                    "EUR", 60, 60, 10, MissingYield, "E7")
MixedConflictInput == {BoundaryOne, MixedConflictCandidate}

AdjacentOne == Candidate("L", 13, TRUE, 2, ResourceEligible, "C6", Window(10, 20), "G6",
                         "EUR", 40, 30, 10, Measured(30), "E13")
AdjacentTwo == Candidate("R", 14, TRUE, 2, ResourceEligible, "C6", Window(20, 30), "G6",
                         "EUR", 60, 45, 15, Measured(45), "E14")
AdjacentInput == {AdjacentOne, AdjacentTwo}

VerifiedOverlapMeasured == Candidate("measured", 24, TRUE, 2, ResourceEligible, "C12",
                                      Window(10, 20), "G12", "USD", 40, 30, 10,
                                      Measured(30), "E24")
VerifiedOverlapUnmeasured == Candidate("unmeasured", 25, TRUE, 2, ResourceEligible, "C12",
                                        Window(15, 25), "G12", "USD", 90, 70, 20,
                                        MissingYield, "E25")
VerifiedOverlapInput == {VerifiedOverlapMeasured, VerifiedOverlapUnmeasured}

SignedMaximum == Candidate("M", 15, TRUE, 2, ResourceDefault, "C6", Window(0, 10), "G6",
                           "USD", 200, 200, 0, Measured(0), "E15")
SignedPositive == Candidate("P", 16, TRUE, 2, ResourceDefault, "C7", Window(10, 20), "G7",
                            "USD", 1, 1, 0, Measured(0), "E16")
SignedNegative == Candidate("N", 17, TRUE, 2, ResourceDefault, "C8", Window(20, 30), "G8",
                            "USD", -1, -1, 0, Measured(0), "E17")
SignedRecoveryInput == {SignedMaximum, SignedPositive, SignedNegative}
SignedMaximumPositive == {SignedMaximum, SignedPositive}

MixedIndependentUSD == Candidate("none", 18, TRUE, 2, ResourceDefault, "C9", Window(10, 20), "G9",
                                 "USD", 40, 40, 0, Measured(20), "E18")
MixedIndependentEUR == Candidate("none", 19, TRUE, 2, ResourceDefault, "C10", Window(20, 30), "G10",
                                 "EUR", 60, 60, 0, Measured(30), "E19")
MixedIndependentInput == {MixedIndependentUSD, MixedIndependentEUR}

EligibilityIneligible == Candidate("ineligible-high", 20, FALSE, 2, ResourceEligible, "C11",
                                   Window(10, 20), "G11", "USD", 100, 100, 0, Measured(100),
                                   "E20")
EligibilityPreferred == Candidate("eligible-lower", 21, TRUE, 2, ResourceEligible, "C11",
                                  Window(15, 25), "G11", "USD", 80, 80, 0, Measured(80),
                                  "E21")
EligibilityInput == {EligibilityIneligible, EligibilityPreferred}
DefaultIneligibleHigh == Candidate("default-ineligible-high", 26, FALSE, 2, ResourceDefault,
                                   "C11", Window(10, 20), "G11", "USD", 120, 120, 0,
                                   Measured(50), "E26")
DefaultEligibleLower == Candidate("default-eligible-lower", 27, TRUE, 2, ResourceDefault,
                                  "C11", Window(15, 25), "G11", "USD", 80, 80, 0,
                                  Measured(50), "E27")
DefaultEligibilityInput == {DefaultIneligibleHigh, DefaultEligibleLower}
UnverifiedLow == Candidate("unverified-low", 22, TRUE, 2, ResourceEligible, "C12",
                           Window(10, 20), "G12", "USD", 40, 40, 0, MissingYield,
                           "E22")
UnverifiedHigh == Candidate("unverified-high", 23, TRUE, 2, ResourceEligible, "C12",
                            Window(15, 25), "G12", "USD", 60, 60, 0, MissingYield,
                            "E23")
UnverifiedRankingInput == {UnverifiedLow, UnverifiedHigh}

Inputs == {{}, ValidInput, {ValidC}, {UnknownCandidate}, {PartialCandidate}, BadInput,
           BoundaryInput, MixedBasisInput, MixedConflictInput, AdjacentInput, VerifiedOverlapInput, SignedRecoveryInput,
           MixedIndependentInput,
           EligibilityInput, DefaultEligibilityInput, UnverifiedRankingInput, CrossGroupInput,
           ScopeConflictInput}

ScopeRecord(resource, outcome, source) ==
  [resource |-> resource, outcome |-> outcome, source |-> source]
ValidScopeInput == {ScopeRecord(ResourceEligible, ScopeKnown, "SE1")}
PartialScopeInput == {ScopeRecord(ResourcePartial, ScopePartial, "SE9")}
UnknownScopeInput == {}
DefaultScopeInput == {ScopeRecord(ResourceDefault, ScopeKnown, "SE2")}
BadScopeInput == ValidScopeInput
BoundaryScopeInput == DefaultScopeInput
AdjacentScopeInput == ValidScopeInput
VerifiedOverlapScopeInput == ValidScopeInput
SignedRecoveryScopeInput == DefaultScopeInput
MixedIndependentScopeInput == DefaultScopeInput
EligibilityScopeInput == ValidScopeInput
DefaultEligibilityScopeInput == DefaultScopeInput
UnverifiedRankingScopeInput == ValidScopeInput
CrossGroupScopeInput == ValidScopeInput
ScopeConflictScopeInput == {ScopeRecord(ResourceEligible, ScopeKnown, "SE1"),
                            ScopeRecord(ResourceEligible, ScopePartial, "SE2")}
ScopeInputs == { {}, ValidScopeInput, PartialScopeInput, UnknownScopeInput, DefaultScopeInput,
                 ScopeConflictScopeInput }

HasMeasurement(c) == c.basis # 0 /\ c.yieldInfo.status = "measured"
ScopeOutcomeFor(scopeRecords, resource) ==
  LET matching == {s \in scopeRecords: s.resource = resource}
  IN IF matching = {} THEN ScopeUnknown ELSE (CHOOSE s \in matching: TRUE).outcome
ScopeSourcesFor(scopeRecords, resource) ==
  {s.source: s \in scopeRecords /\ s.resource = resource}
ScopeResources(S, scopeRecords) ==
  {s.resource: s \in scopeRecords} \cup {c.resource: c \in S}
ScopeEvidenceSet(S, scopeRecords) ==
  {[resource |-> resource, outcome |-> ScopeOutcomeFor(scopeRecords, resource),
    sourceEvidence |-> ScopeSourcesFor(scopeRecords, resource)]:
      resource \in ScopeResources(S, scopeRecords)}
ScopeRecordsValid(scopeRecords) ==
  \A s \in scopeRecords: s.resource \in Resources /\ s.outcome \in ScopeOutcomes
ScopeCompatible(scopeRecords) ==
  \A a, b \in scopeRecords: (a.resource = b.resource) => a.outcome = b.outcome
Comparable(c) == IF HasMeasurement(c) THEN c.yieldInfo.value
                  ELSE CASE c.basis = 0 -> c.uncertain
                         [] c.basis = 1 -> c.gross
                         [] OTHER -> c.incremental
Better(a, b) ==
  IF HasMeasurement(a) # HasMeasurement(b) THEN HasMeasurement(a)
  ELSE IF a.eligible # b.eligible THEN a.eligible
  ELSE IF Comparable(a) # Comparable(b) THEN Comparable(a) > Comparable(b)
  ELSE IF a.basis # b.basis THEN a.basis > b.basis
  ELSE a.rank < b.rank
Best(S) == CHOOSE c \in S: \A d \in S: c = d \/ ~Better(d, c)

SameBucket(a, b) ==
  a.resource = b.resource /\ a.component = b.component /\ a.group = b.group
ConnectedIntervals(S) ==
  \A left \in SUBSET S:
    (left # {} /\ left # S) =>
      \E a \in left: \E b \in (S \ left): IntervalsOverlap(a.interval, b.interval)
OverlapConnected(S, a, b) ==
  /\ a \in S
  /\ b \in S
  /\ SameBucket(a, b)
  /\ \E path \in SUBSET S:
       /\ a \in path
       /\ b \in path
       /\ \A c \in path: SameBucket(a, c)
       /\ ConnectedIntervals(path)
OverlapBucket(S, a) == {b \in S: OverlapConnected(S, a, b)}
NoCrossGroupOverlap(S) ==
  \A a, b \in S:
    (a.resource = b.resource /\ a.component = b.component /\
     IntervalsOverlap(a.interval, b.interval)) => a.group = b.group
CurrencyConflict(S) ==
  \E a, b \in S: OverlapConnected(S, a, b) /\ a.currency # b.currency
CompatibleAlternatives(S) ==
  \A a \in S: ConnectedIntervals(OverlapBucket(S, a))
CanAccept(S, scopeRecords) ==
  S # {} /\ NoCrossGroupOverlap(S) /\ ScopeCompatible(scopeRecords) /\
  CompatibleAlternatives(S) /\ ~CurrencyConflict(S)

BucketWinner(S, candidate) ==
  LET bucket == OverlapBucket(S, candidate)
      measured == {c \in bucket: HasMeasurement(c)}
  IN Best(IF measured = {} THEN bucket ELSE measured)
Winners(S) == {BucketWinner(S, candidate): candidate \in S}
BucketInterval(S, candidate) ==
  LET bucket == OverlapBucket(S, candidate)
      starts == {c.interval.start: c \in bucket}
      ends == {c.interval.end: c \in bucket}
  IN Window(CHOOSE n \in starts: \A m \in starts: n <= m,
            CHOOSE n \in ends: \A m \in ends: n >= m)

SumInput(S, field) ==
  IF S = {} THEN 0
  ELSE LET candidate == Best(S)
       IN candidate[field] + SumInput(S \ {candidate}, field)
BasisFieldPresent(c, field) ==
  CASE field = "gross" -> c.basis \in {1, 3}
    [] field = "incremental" -> c.basis \in {2, 3}
    [] field = "uncertain" -> c.basis \in {0, 3}
BasisAmount(S, field) ==
  LET present == {c \in S: BasisFieldPresent(c, field)}
  IN IF present = {} THEN NoAmount ELSE Amount(SumInput(present, field))
SumVerified(S) ==
  IF S = {} THEN 0
  ELSE LET candidate == CHOOSE c \in S: TRUE
       IN candidate.yieldInfo.value + SumVerified(S \ {candidate})
CandidateAmount(c) ==
  CASE c.basis = 0 -> c.uncertain
    [] c.basis = 1 -> c.gross
    [] OTHER -> c.incremental
SumAmounts(S) ==
  IF S = {} THEN 0
  ELSE LET candidate == CHOOSE c \in S: TRUE
       IN CandidateAmount(candidate) + SumAmounts(S \ {candidate})
SumResultAmounts(S) ==
  IF S = {} THEN 0
  ELSE LET entry == CHOOSE e \in S: TRUE
       IN entry.amount.value + SumResultAmounts(S \ {entry})

YieldEvidence(c) ==
  [alternative |-> c.alternative, resource |-> c.resource, component |-> c.component,
   eligible |-> c.eligible, group |-> c.group, source |-> c.evidence,
   interval |-> c.interval, currency |-> c.currency,
   basis |-> c.basis, gross |-> c.gross, incremental |-> c.incremental,
   uncertain |-> c.uncertain, yield |-> c.yieldInfo]
CandidateExplanationText(c, winners, scopeRecords) ==
  IF c.yieldInfo.status = "measured" /\ ScopeOutcomeFor(scopeRecords, c.resource) = ScopePartial
  THEN "partial scope; measured yield unverified"
  ELSE IF c.yieldInfo.status = "measured" /\ ScopeOutcomeFor(scopeRecords, c.resource) = ScopeUnknown
       THEN "unknown scope; measured yield unverified"
       ELSE IF ScopeOutcomeFor(scopeRecords, c.resource) = ScopeUnknown
            THEN "unknown scope; verified yield unavailable"
            ELSE IF c \in winners /\ HasMeasurement(c) THEN "selected"
                 ELSE IF HasMeasurement(c) THEN "overlapping alternative not counted"
                      ELSE IF c \in winners THEN "no verified yield"
                           ELSE "incomplete yield unavailable"
Explanation(c, winners, scopeRecords) ==
  [alternative |-> c.alternative, group |-> c.group, source |-> c.evidence,
   interval |-> c.interval, text |-> CandidateExplanationText(c, winners, scopeRecords)]
AmountEntry(S, c, verifiedCandidates) ==
  [alternative |-> c.alternative, component |-> c.component, group |-> c.group,
   currency |-> c.currency, interval |-> BucketInterval(S, c),
   amount |-> Amount(CandidateAmount(c)),
   gross |-> IF c.basis \in {1, 3} THEN Amount(c.gross) ELSE NoAmount,
   incremental |-> IF c.basis \in {2, 3} THEN Amount(c.incremental) ELSE NoAmount,
   uncertain |-> IF c.basis \in {0, 3} THEN Amount(c.uncertain) ELSE NoAmount,
   verified |-> IF c \in verifiedCandidates THEN Amount(c.yieldInfo.value) ELSE NoAmount,
   verifiedInterval |-> IF c \in verifiedCandidates THEN c.interval ELSE NoInterval,
   eligible |-> c.eligible, source |-> c.evidence]

EntryBasis(entry) ==
  IF entry.gross # NoAmount /\ entry.incremental # NoAmount /\ entry.uncertain # NoAmount
  THEN 3
  ELSE IF entry.gross # NoAmount THEN 1
       ELSE IF entry.incremental # NoAmount THEN 2
            ELSE 0
EntryBasisConflict(entries) ==
  (\E entry \in entries: EntryBasis(entry) = 3) \/
  (\E left \in entries: \E right \in entries: EntryBasis(left) # EntryBasis(right))
ResultTotalStatus(record) ==
  IF record.status = "rejected" \/ record.amounts = {} THEN "empty"
  ELSE IF EntryBasisConflict(record.amounts) THEN "mixed-basis"
  ELSE IF Cardinality(record.currencies) > 1 THEN "mixed-currency"
  ELSE "summed"
ResultCheckedTotal(record) ==
  IF ResultTotalStatus(record) = "summed"
  THEN Amount(SumResultAmounts(record.amounts))
  ELSE NoAmount

BasisConflict(winners) ==
  (\E c \in winners: c.basis = 3) \/
  (\E a \in winners: \E b \in winners: a.basis # b.basis)
TotalsStatus(winners) ==
  IF winners = {} THEN "empty"
  ELSE IF BasisConflict(winners) THEN "mixed-basis"
  ELSE IF Cardinality({c.currency: c \in winners}) > 1 THEN "mixed-currency"
  ELSE "summed"
CheckedTotal(winners) ==
  IF TotalsStatus(winners) = "summed" THEN Amount(SumAmounts(winners)) ELSE NoAmount
CurrencyTotals(winners) ==
  IF BasisConflict(winners) THEN {}
  ELSE {<<currency, SumAmounts({c \in winners: c.currency = currency})>>:
          currency \in {c.currency: c \in winners}}
NoTotals(r) == r.gross = NoAmount /\ r.incremental = NoAmount /\
                r.uncertain = NoAmount /\ r.verified = NoAmount
ResultRecord(status, reason, selected, resource, amounts, currencies, currencyTotals,
             totalStatus, total, interval, buckets, gross, incremental, uncertain, verified,
             verifiedEvidence, compatibleCount, scopes, scopeEvidence, yieldEvidence,
             explanations) ==
  [status |-> status, reason |-> reason, selectedAlternative |-> selected,
   resource |-> resource, amounts |-> amounts, currencies |-> currencies,
   currencyTotals |-> currencyTotals,
   checkedTotalStatus |-> totalStatus, checkedTotal |-> total,
   interval |-> interval, intervalBuckets |-> buckets,
   gross |-> gross, incremental |-> incremental, uncertain |-> uncertain, verified |-> verified,
   verifiedEvidence |-> verifiedEvidence, compatibleCount |-> compatibleCount, scopes |-> scopes,
   scopeEvidence |-> scopeEvidence, yieldEvidence |-> yieldEvidence,
   explanations |-> explanations]
ComputeError(S, scopeRecords) ==
  IF ~ScopeCompatible(scopeRecords) THEN "conflicting scope"
  ELSE IF ~NoCrossGroupOverlap(S) THEN "overlapping groups"
  ELSE IF CurrencyConflict(S) THEN "mixed currency"
  ELSE "none"
Compute(S, scopeRecords) ==
  IF ComputeError(S, scopeRecords) # "none" THEN NoResult
  ELSE LET winners == Winners(S)
           measured == {c \in winners: HasMeasurement(c) /\
                         ScopeOutcomeFor(scopeRecords, c.resource) = ScopeKnown}
           complete == measured = winners
           currencies == {c.currency: c \in winners}
           records == {AmountEntry(S, c, measured): c \in winners}
       IN ResultRecord(
            "accepted", IF Cardinality(currencies) > 1
                        THEN "independent currencies remain separate" ELSE "",
            IF Cardinality(winners) = 1
            THEN (CHOOSE c \in winners: TRUE).alternative ELSE "multiple",
            (CHOOSE c \in S: TRUE).resource, records, currencies,
            CurrencyTotals(winners), TotalsStatus(winners), CheckedTotal(winners), NoInterval,
            {BucketInterval(S, c): c \in winners},
            IF Cardinality(currencies) = 1 THEN BasisAmount(winners, "gross") ELSE NoAmount,
            IF Cardinality(currencies) = 1 THEN BasisAmount(winners, "incremental") ELSE NoAmount,
            IF Cardinality(currencies) = 1 THEN BasisAmount(winners, "uncertain") ELSE NoAmount,
            IF complete THEN Amount(SumVerified(measured)) ELSE NoAmount,
            {YieldEvidence(c): c \in measured}, Cardinality(measured),
            {e.outcome: e \in ScopeEvidenceSet(S, scopeRecords)},
            ScopeEvidenceSet(S, scopeRecords), {YieldEvidence(c): c \in S},
            {Explanation(c, winners, scopeRecords): c \in S})

NoResult ==
  ResultRecord("empty", "", "none", NoResource, {}, {}, {}, "empty", NoAmount,
               NoInterval, {}, NoAmount, NoAmount, NoAmount, NoAmount, {}, 0, {}, {}, {}, {})
AcceptedResult == Compute(ValidInput, ValidScopeInput)
RejectedResult == NoResult
BoundaryResult == Compute(BoundaryInput, BoundaryScopeInput)
AdjacentResult == Compute(AdjacentInput, AdjacentScopeInput)
VerifiedOverlapResult == Compute(VerifiedOverlapInput, VerifiedOverlapScopeInput)
SignedRecoveryResult == Compute(SignedRecoveryInput, SignedRecoveryScopeInput)
MixedIndependentResult == Compute(MixedIndependentInput, MixedIndependentScopeInput)
MixedBasisResult == Compute(MixedBasisInput, BoundaryScopeInput)
MixedConflictResult == Compute(MixedConflictInput, BoundaryScopeInput)
EligibilityResult == Compute(EligibilityInput, EligibilityScopeInput)
DefaultEligibilityResult == Compute(DefaultEligibilityInput, DefaultEligibilityScopeInput)
UnverifiedRankingResult == Compute(UnverifiedRankingInput, UnverifiedRankingScopeInput)
PartialResult == Compute({PartialCandidate}, PartialScopeInput)
MissingResult == Compute({UnknownCandidate}, UnknownScopeInput)
CrossGroupRejectedResult == NoResult
ScopeConflictRejectedResult == NoResult
Results == {NoResult, AcceptedResult, BoundaryResult, AdjacentResult,
            VerifiedOverlapResult, SignedRecoveryResult, MixedIndependentResult, MixedBasisResult,
            MixedConflictResult, EligibilityResult, DefaultEligibilityResult, UnverifiedRankingResult,
            PartialResult, MissingResult}
Phases == {"init", "partial", "missing", "accepted", "repeated", "adverse", "adjacent",
           "verified-overlap", "signed-recovery", "mixed-independent", "boundary", "mixed-basis",
           "mixed-conflict", "eligibility", "default-eligibility",
           "unverified-ranking", "cross-group-rejected", "scope-conflict-rejected", "done"}

VARIABLES phase, incoming, scopeInput, result, operationError, committed, published, publicationCount
vars == <<phase, incoming, scopeInput, result, operationError, committed, published, publicationCount>>
Init ==
  /\ phase = "init"
  /\ incoming = {}
  /\ scopeInput = {}
  /\ result = NoResult
  /\ operationError = "none"
  /\ committed = NoResult
  /\ published = NoResult
  /\ publicationCount = 0
PartialMeasuredAction ==
  /\ phase = "init"
  /\ phase' = "partial"
  /\ incoming' = {PartialCandidate}
  /\ scopeInput' = PartialScopeInput
  /\ operationError' = "none"
  /\ result' = PartialResult
  /\ committed' = NoResult
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
MissingEvidenceAction ==
  /\ phase = "init"
  /\ phase' = "missing"
  /\ incoming' = {UnknownCandidate}
  /\ scopeInput' = UnknownScopeInput
  /\ operationError' = "none"
  /\ result' = MissingResult
  /\ committed' = NoResult
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
AcceptFirst ==
  /\ phase = "init"
  /\ CanAccept(ValidInput, ValidScopeInput)
  /\ phase' = "accepted"
  /\ incoming' = ValidInput
  /\ scopeInput' = ValidScopeInput
  /\ operationError' = "none"
  /\ result' = AcceptedResult
  /\ committed' = AcceptedResult
  /\ published' = AcceptedResult
  /\ publicationCount' = publicationCount + 1
RepeatAccepted ==
  /\ phase = "accepted"
  /\ result = AcceptedResult
  /\ phase' = "repeated"
  /\ incoming' = ValidInput
  /\ scopeInput' = ValidScopeInput
  /\ operationError' = "none"
  /\ result' = AcceptedResult
  /\ committed' = committed
  /\ published' = AcceptedResult
  /\ publicationCount' = publicationCount + 1
AdverseAfterSuccess ==
  /\ phase = "repeated"
  /\ result = AcceptedResult
  /\ phase' = "adverse"
  /\ incoming' = BadInput
  /\ scopeInput' = BadScopeInput
  /\ operationError' = "mixed currency"
  /\ result' = RejectedResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
AdjacentAction ==
  /\ phase = "adverse"
  /\ phase' = "adjacent"
  /\ incoming' = AdjacentInput
  /\ scopeInput' = AdjacentScopeInput
  /\ operationError' = "none"
  /\ result' = AdjacentResult
  /\ committed' = committed
  /\ published' = AdjacentResult
  /\ publicationCount' = publicationCount + 1
VerifiedOverlapAction ==
  /\ phase = "adjacent"
  /\ phase' = "verified-overlap"
  /\ incoming' = VerifiedOverlapInput
  /\ scopeInput' = VerifiedOverlapScopeInput
  /\ operationError' = "none"
  /\ result' = VerifiedOverlapResult
  /\ committed' = committed
  /\ published' = VerifiedOverlapResult
  /\ publicationCount' = publicationCount + 1
SignedRecoveryAction ==
  /\ phase = "verified-overlap"
  /\ phase' = "signed-recovery"
  /\ incoming' = SignedRecoveryInput
  /\ scopeInput' = SignedRecoveryScopeInput
  /\ operationError' = "none"
  /\ result' = SignedRecoveryResult
  /\ committed' = committed
  /\ published' = SignedRecoveryResult
  /\ publicationCount' = publicationCount + 1
MixedIndependentAction ==
  /\ phase = "signed-recovery"
  /\ phase' = "mixed-independent"
  /\ incoming' = MixedIndependentInput
  /\ scopeInput' = MixedIndependentScopeInput
  /\ operationError' = "none"
  /\ result' = MixedIndependentResult
  /\ committed' = committed
  /\ published' = MixedIndependentResult
  /\ publicationCount' = publicationCount + 1
BoundaryAction ==
  /\ phase = "mixed-independent"
  /\ phase' = "boundary"
  /\ incoming' = BoundaryInput
  /\ scopeInput' = BoundaryScopeInput
  /\ operationError' = "none"
  /\ result' = BoundaryResult
  /\ committed' = committed
  /\ published' = BoundaryResult
  /\ publicationCount' = publicationCount + 1
MixedBasisAction ==
  /\ phase = "boundary"
  /\ phase' = "mixed-basis"
  /\ incoming' = MixedBasisInput
  /\ scopeInput' = BoundaryScopeInput
  /\ operationError' = "none"
  /\ result' = MixedBasisResult
  /\ committed' = committed
  /\ published' = MixedBasisResult
  /\ publicationCount' = publicationCount + 1
MixedConflictAction ==
  /\ phase = "mixed-basis"
  /\ phase' = "mixed-conflict"
  /\ incoming' = MixedConflictInput
  /\ scopeInput' = BoundaryScopeInput
  /\ operationError' = "none"
  /\ result' = MixedConflictResult
  /\ committed' = committed
  /\ published' = MixedConflictResult
  /\ publicationCount' = publicationCount + 1
EligibilityAction ==
  /\ phase = "mixed-conflict"
  /\ phase' = "eligibility"
  /\ incoming' = EligibilityInput
  /\ scopeInput' = EligibilityScopeInput
  /\ operationError' = "none"
  /\ result' = EligibilityResult
  /\ committed' = committed
  /\ published' = EligibilityResult
  /\ publicationCount' = publicationCount + 1
DefaultEligibilityAction ==
  /\ phase = "eligibility"
  /\ phase' = "default-eligibility"
  /\ incoming' = DefaultEligibilityInput
  /\ scopeInput' = DefaultEligibilityScopeInput
  /\ operationError' = "none"
  /\ result' = DefaultEligibilityResult
  /\ committed' = committed
  /\ published' = DefaultEligibilityResult
  /\ publicationCount' = publicationCount + 1
UnverifiedRankingAction ==
  /\ phase = "default-eligibility"
  /\ phase' = "unverified-ranking"
  /\ incoming' = UnverifiedRankingInput
  /\ scopeInput' = UnverifiedRankingScopeInput
  /\ operationError' = "none"
  /\ result' = UnverifiedRankingResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
CrossGroupRejectedAction ==
  /\ phase = "unverified-ranking"
  /\ phase' = "cross-group-rejected"
  /\ incoming' = CrossGroupInput
  /\ scopeInput' = CrossGroupScopeInput
  /\ operationError' = "overlapping groups"
  /\ result' = CrossGroupRejectedResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
ScopeConflictRejectedAction ==
  /\ phase = "cross-group-rejected"
  /\ phase' = "scope-conflict-rejected"
  /\ incoming' = ScopeConflictInput
  /\ scopeInput' = ScopeConflictScopeInput
  /\ operationError' = "conflicting scope"
  /\ result' = ScopeConflictRejectedResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
Finish ==
  /\ phase = "scope-conflict-rejected"
  /\ phase' = "done"
  /\ UNCHANGED <<incoming, scopeInput, result, operationError, committed, published, publicationCount>>
Terminal == phase \in {"partial", "missing", "done"} /\ UNCHANGED vars
Next ==
  \/ PartialMeasuredAction
  \/ MissingEvidenceAction
  \/ AcceptFirst
  \/ RepeatAccepted
  \/ AdverseAfterSuccess
  \/ AdjacentAction
  \/ VerifiedOverlapAction
  \/ SignedRecoveryAction
  \/ MixedIndependentAction
  \/ BoundaryAction
  \/ MixedBasisAction
  \/ MixedConflictAction
  \/ EligibilityAction
  \/ DefaultEligibilityAction
  \/ UnverifiedRankingAction
  \/ CrossGroupRejectedAction
  \/ ScopeConflictRejectedAction
  \/ Finish
  \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ incoming \in Inputs
  /\ scopeInput \in ScopeInputs
  /\ ValidScopeRecords(scopeInput)
  /\ operationError \in {"none", "conflicting scope", "overlapping groups", "mixed currency"}
  /\ result \in Results
  /\ committed \in {NoResult, AcceptedResult}
  /\ published \in {NoResult, AcceptedResult, AdjacentResult, VerifiedOverlapResult,
                     SignedRecoveryResult, MixedIndependentResult, BoundaryResult, MixedBasisResult,
                     MixedConflictResult, EligibilityResult, DefaultEligibilityResult}
  /\ publicationCount \in 0..11
  /\ Cardinality(incoming) <= 3
  /\ \A c \in incoming:
       /\ c.rank \in 1..27
       /\ c.resource \in Resources
       /\ c.component \in Components
       /\ c.group \in Groups
       /\ c.interval \in Windows
       /\ c.currency \in Currencies
       /\ c.basis \in 0..3
       /\ c.eligible \in BOOLEAN
       /\ c.gross \in AmountRange
       /\ c.incremental \in AmountRange
       /\ c.uncertain \in AmountRange
  /\ \A r \in {result, committed, published}:
       /\ r.resource \in Resources
       /\ r.status \in {"empty", "accepted"}
       /\ r.checkedTotalStatus \in {"empty", "mixed-currency", "mixed-basis", "summed"}
       /\ r.checkedTotal \in {NoAmount} \cup {Amount(n): n \in TotalRange}
       /\ r.currencyTotals \subseteq {<<currency, amount>>: currency \in Currencies,
                                           amount \in TotalRange}
       /\ r.compatibleCount \in 0..3
       /\ r.interval = NoInterval \/ r.interval \in Windows
       /\ r.intervalBuckets \subseteq Windows
       /\ r.currencies \subseteq Currencies
       /\ r.amounts \subseteq {entry: record \in Results, entry \in record.amounts}
       /\ r.verifiedEvidence \subseteq r.yieldEvidence
       /\ r.compatibleCount = Cardinality(r.verifiedEvidence)

Retention ==
  /\ (phase \in {"accepted", "repeated", "adverse", "adjacent", "verified-overlap",
                 "signed-recovery", "mixed-independent", "boundary", "eligibility",
                 "default-eligibility", "unverified-ranking",
                  "cross-group-rejected", "scope-conflict-rejected", "done"}) =>
       committed = AcceptedResult
  /\ (phase = "missing") => committed = NoResult /\ published = NoResult
  /\ (phase = "adverse") => published = NoResult
  /\ (phase = "mixed-independent") => published = MixedIndependentResult
  /\ (phase \in {"unverified-ranking", "cross-group-rejected", "scope-conflict-rejected", "done"}) =>
       published = NoResult
  /\ (phase \in {"accepted", "repeated"}) => published = AcceptedResult
  /\ (phase = "adjacent") => published = AdjacentResult
  /\ (phase = "verified-overlap") => published = VerifiedOverlapResult
  /\ (phase = "signed-recovery") => published = SignedRecoveryResult
  /\ (phase = "boundary") => published = BoundaryResult
  /\ (phase = "mixed-basis") => published = MixedBasisResult
  /\ (phase = "mixed-conflict") => published = MixedConflictResult
  /\ (phase = "eligibility") => published = EligibilityResult
  /\ (phase = "default-eligibility") => published = DefaultEligibilityResult
NoStaleResult ==
  /\ operationError = IF incoming = {} THEN "none" ELSE ComputeError(incoming, scopeInput)
  /\ result = IF operationError = "none" THEN
                 (IF incoming = {} THEN NoResult ELSE Compute(incoming, scopeInput))
              ELSE NoResult
  /\ (phase = "adverse") => published = NoResult
  /\ (published # NoResult) => published = result
  /\ publicationCount = CASE phase = "init" -> 0
                           [] phase = "partial" -> 0
                           [] phase = "missing" -> 0
                           [] phase = "accepted" -> 1
                           [] phase = "repeated" -> 2
                           [] phase = "adverse" -> 2
                           [] phase = "adjacent" -> 3
                           [] phase = "verified-overlap" -> 4
                           [] phase = "signed-recovery" -> 5
                           [] phase = "mixed-independent" -> 6
                           [] phase = "boundary" -> 7
                           [] phase = "mixed-basis" -> 8
                           [] phase = "mixed-conflict" -> 9
                           [] phase = "eligibility" -> 10
                           [] phase = "default-eligibility" -> 11
                           [] OTHER -> 11

DedupSafety ==
  /\ AcceptedResult.status = "accepted"
  /\ AcceptedResult.selectedAlternative = "A"
  /\ Cardinality(AcceptedResult.amounts) = 1
  /\ CandidateAmount(ValidA) = ValidA.incremental
  /\ {a.amount: a \in AcceptedResult.amounts} = {Amount(100)}
  /\ {a.interval: a \in AcceptedResult.amounts} = {Window(10, 30)}
  /\ {a.verified: a \in AcceptedResult.amounts} = {Amount(80)}
  /\ {a.verifiedInterval: a \in AcceptedResult.amounts} = {Window(10, 20)}
  /\ AcceptedResult.verified = Amount(80)
  /\ AcceptedResult.verifiedEvidence = {YieldEvidence(ValidA)}
  /\ AcceptedResult.gross = Amount(120)
  /\ AcceptedResult.incremental = Amount(100)
  /\ AcceptedResult.uncertain = Amount(20)
  /\ AcceptedResult.compatibleCount = 1
  /\ Cardinality({e \in AcceptedResult.explanations: e.text = "selected"}) = 1

CurrencySafety ==
  /\ (phase = "adverse") =>
       (operationError = "mixed currency"
        /\ result = NoResult
        /\ published = NoResult
        /\ NoTotals(result)
        /\ result.verifiedEvidence = {})
  /\ (phase = "mixed-independent") =>
       (MixedIndependentResult.status = "accepted"
        /\ MixedIndependentResult.currencyTotals = {<<"USD", 40>>, <<"EUR", 60>>}
        /\ MixedIndependentResult.checkedTotalStatus = "mixed-currency"
        /\ MixedIndependentResult.checkedTotal = NoAmount
        /\ MixedIndependentResult.amounts =
             {AmountEntry(MixedIndependentInput, MixedIndependentUSD,
                         {MixedIndependentUSD, MixedIndependentEUR}),
              AmountEntry(MixedIndependentInput, MixedIndependentEUR,
                         {MixedIndependentUSD, MixedIndependentEUR})}
        /\ MixedIndependentResult.verifiedEvidence =
             {YieldEvidence(MixedIndependentUSD), YieldEvidence(MixedIndependentEUR)}
        /\ published = MixedIndependentResult)
  /\ \A e \in result.verifiedEvidence:
       e.currency \in result.currencies /\ e.yield.status = "measured" /\
       \E s \in result.scopeEvidence: s.resource = e.resource /\ s.outcome = ScopeKnown

MixedCurrencyIsolation ==
  phase = "adverse" =>
    /\ incoming = BadInput
    /\ scopeInput = BadScopeInput
    /\ CurrencyConflict(incoming)
    /\ ComputeError(incoming, scopeInput) = "mixed currency"
    /\ operationError = "mixed currency"
    /\ result = NoResult
    /\ committed = AcceptedResult
    /\ published = NoResult
    /\ publicationCount = 2

ScopeConflictReachedExact == phase = "scope-conflict-rejected" /\
                          incoming = ScopeConflictInput /\
                          scopeInput = ScopeConflictScopeInput /\
                          operationError = "conflicting scope" /\
                          result = NoResult /\ published = NoResult /\
                          committed = AcceptedResult /\ publicationCount = 11
NotReachedScopeConflictRejected == ~ScopeConflictReachedExact

ScopeConflictErrorSafety ==
  /\ ScopeConflictInput = {ScopeConflictCandidate}
  /\ ScopeConflictScopeInput =
       {ScopeRecord(ResourceEligible, ScopeKnown, "SE1"),
        ScopeRecord(ResourceEligible, ScopePartial, "SE2")}
  /\ ScopeConflictCandidate.resource = ResourceEligible
  /\ ScopeConflictCandidate.component = "C2"
  /\ ScopeConflictCandidate.group = "G2"
  /\ ScopeConflictCandidate.evidence = "E30"
  /\ ScopeRecordsValid(ScopeConflictScopeInput)
  /\ {s.source: s \in ScopeConflictScopeInput} = {"SE1", "SE2"}
  /\ ScopeSourcesFor(ScopeConflictScopeInput, ResourceEligible) = {"SE1", "SE2"}
  /\ ScopeCompatible(ScopeConflictScopeInput) = FALSE
  /\ {c.resource: c \in ScopeConflictInput} =
       {s.resource: s \in ScopeConflictScopeInput}
  /\ ComputeError(ScopeConflictInput, ScopeConflictScopeInput) = "conflicting scope"
  /\ Compute(ScopeConflictInput, ScopeConflictScopeInput) = NoResult
  /\ ScopeConflictReachedExact =>
       /\ operationError = "conflicting scope"
       /\ result = NoResult
       /\ published = NoResult
       /\ committed = AcceptedResult
       /\ publicationCount = 11

UnknownScopeInputSafety ==
  /\ UnknownScopeInput = {}
  /\ UnknownCandidate.resource = ResourceUnknown
  /\ UnknownCandidate.evidence = "E11"
  /\ ScopeOutcomeFor(UnknownScopeInput, ResourceUnknown) = ScopeUnknown
  /\ ScopeSourcesFor(UnknownScopeInput, ResourceUnknown) = {}
  /\ MissingResult.scopeEvidence =
       {[resource |-> ResourceUnknown, outcome |-> ScopeUnknown, sourceEvidence |-> {}}]
  /\ {s.resource: s \in MissingResult.scopeEvidence} = {ResourceUnknown}
  /\ {s.sourceEvidence: s \in MissingResult.scopeEvidence} = {{}}
  /\ MissingResult.verified = NoAmount
  /\ MissingResult.verifiedEvidence = {}
  /\ {e.source: e \in MissingResult.explanations} = {UnknownCandidate.evidence}
  /\ {e.text: e \in MissingResult.explanations} =
       {"unknown scope; verified yield unavailable"}
  /\ (phase = "missing") =>
       /\ incoming = {UnknownCandidate}
       /\ scopeInput = UnknownScopeInput
       /\ operationError = "none"
       /\ result = MissingResult
       /\ committed = NoResult
       /\ published = NoResult
       /\ publicationCount = 0

BoundarySafety ==
  /\ BoundaryResult.checkedTotalStatus = "summed"
  /\ BoundaryResult.checkedTotal = Amount(100)
  /\ {a.component: a \in BoundaryResult.amounts} = {"C2", "C3"}
  /\ {a.amount: a \in BoundaryResult.amounts} = {Amount(40), Amount(60)}
  /\ {a.gross: a \in BoundaryResult.amounts} = {Amount(40), Amount(60)}
  /\ {a.incremental: a \in BoundaryResult.amounts} = {NoAmount}
  /\ {a.uncertain: a \in BoundaryResult.amounts} = {NoAmount}
  /\ BoundaryResult.gross = Amount(100)
  /\ BoundaryResult.incremental = NoAmount
  /\ BoundaryResult.uncertain = NoAmount
  /\ BoundaryResult.verified = NoAmount
  /\ {a.verified: a \in BoundaryResult.amounts} = {Amount(0), NoAmount}

MixedBasisSafety ==
  /\ BasisConflict(Winners(MixedBasisInput))
  /\ Cardinality({c.currency: c \in Winners(MixedBasisInput)}) = 1
  /\ MixedBasisResult.status = "accepted"
  /\ MixedBasisResult.checkedTotalStatus = "mixed-basis"
  /\ MixedBasisResult.checkedTotal = NoAmount
  /\ MixedBasisResult.currencyTotals = {}
  /\ {a.amount: a \in MixedBasisResult.amounts} = {Amount(40), Amount(60)}
  /\ MixedBasisResult.gross = Amount(40)
  /\ MixedBasisResult.incremental = Amount(60)
  /\ MixedBasisResult.uncertain = NoAmount

MixedConflictPrecedence ==
  (phase = "mixed-conflict") =>
    /\ incoming = MixedConflictInput
    /\ result = MixedConflictResult
    /\ published = MixedConflictResult
    /\ committed = AcceptedResult
    /\ BasisConflict(Winners(incoming))
    /\ Cardinality({c.currency: c \in Winners(incoming)}) > 1
    /\ TotalsStatus(Winners(incoming)) = "mixed-basis"
    /\ CheckedTotal(Winners(incoming)) = NoAmount
    /\ EntryBasisConflict(result.amounts)
    /\ Cardinality(result.currencies) > 1
    /\ ResultTotalStatus(result) = "mixed-basis"
    /\ ResultCheckedTotal(result) = NoAmount
    /\ result.checkedTotalStatus = "mixed-basis"
    /\ result.checkedTotal = NoAmount
    /\ result.currencyTotals = {}

MixedIndependentCurrencyIsolation ==
  (phase = "mixed-independent") =>
    /\ incoming = MixedIndependentInput
    /\ result = MixedIndependentResult
    /\ published = MixedIndependentResult
    /\ ~BasisConflict(Winners(incoming))
    /\ Cardinality({c.currency: c \in Winners(incoming)}) > 1
    /\ TotalsStatus(Winners(incoming)) = "mixed-currency"
    /\ CheckedTotal(Winners(incoming)) = NoAmount
    /\ ResultTotalStatus(result) = "mixed-currency"
    /\ ResultCheckedTotal(result) = NoAmount
    /\ result.currencyTotals = {<<"USD", 40>>, <<"EUR", 60>>}
    /\ {<<entry.currency, entry.amount.value>>: entry \in result.amounts} =
         {<<"USD", 40>>, <<"EUR", 60>>}
    /\ result.checkedTotal = NoAmount

IntervalSafety ==
  /\ AdjacentIntervals(AdjacentOne.interval, AdjacentTwo.interval)
  /\ ~IntervalsOverlap(AdjacentOne.interval, AdjacentTwo.interval)
  /\ {a.interval: a \in AdjacentResult.amounts} = {Window(10, 20), Window(20, 30)}
  /\ {a.verified: a \in AdjacentResult.amounts} = {Amount(30), Amount(45)}
  /\ {a.verifiedInterval: a \in AdjacentResult.amounts} = {Window(10, 20), Window(20, 30)}
  /\ AdjacentResult.checkedTotal = Amount(75)
  /\ VerifiedOverlapResult.status = "accepted"
  /\ {a.interval: a \in VerifiedOverlapResult.amounts} = {Window(10, 25)}
  /\ {a.verifiedInterval: a \in VerifiedOverlapResult.amounts} = {Window(10, 20)}
  /\ {a.verified: a \in VerifiedOverlapResult.amounts} = {Amount(30)}
  /\ VerifiedOverlapResult.verified = Amount(30)
  /\ VerifiedOverlapResult.verifiedEvidence = {YieldEvidence(VerifiedOverlapMeasured)}
  /\ SignedRecoveryResult.checkedTotal = Amount(200)
  /\ SignedRecoveryResult.gross = Amount(200)
  /\ CheckedTotal(Winners(SignedRecoveryInput)) = Amount(200)

EligibilitySafety ==
  /\ EligibilityResult.verified = Amount(80)
  /\ EligibilityResult.verifiedEvidence = {YieldEvidence(EligibilityPreferred)}
  /\ DefaultEligibilityResult.status = "accepted"
  /\ {a.alternative: a \in DefaultEligibilityResult.amounts} = {"default-eligible-lower"}
  /\ {a.amount: a \in DefaultEligibilityResult.amounts} = {Amount(80)}
  /\ DefaultEligibilityResult.verified = Amount(50)
  /\ DefaultEligibilityResult.verifiedEvidence = {YieldEvidence(DefaultEligibleLower)}
  /\ DefaultIneligibleHigh.resource.kind = "default"
  /\ DefaultIneligibleHigh.gross > DefaultEligibleLower.gross
  /\ DefaultIneligibleHigh.yieldInfo.value = DefaultEligibleLower.yieldInfo.value
  /\ Comparable(EligibilityIneligible) > Comparable(EligibilityPreferred)
  /\ ~EligibilityIneligible.eligible
  /\ EligibilityPreferred.eligible
  /\ UnverifiedRankingResult.verified = NoAmount
  /\ UnverifiedRankingResult.selectedAlternative = "unverified-high"
  /\ PartialResult.verified = NoAmount
  /\ PartialResult.verifiedEvidence = {}
  /\ MissingResult.verified = NoAmount
  /\ MissingResult.verifiedEvidence = {}
  /\ CandidateExplanationText(PartialCandidate, {PartialCandidate}, PartialScopeInput) =
       "partial scope; measured yield unverified"

PartialScopeSafety ==
  /\ PartialScopeInput = {ScopeRecord(ResourcePartial, ScopePartial, "SE9")}
  /\ PartialCandidate.resource = ResourcePartial
  /\ PartialCandidate.evidence = "E9"
  /\ PartialCandidate.yieldInfo = Measured(15)
  /\ PartialResult.status = "accepted"
  /\ PartialResult.scopes = {ScopePartial}
  /\ PartialResult.scopeEvidence =
       {[resource |-> ResourcePartial, outcome |-> ScopePartial, sourceEvidence |-> {"SE9"}]}
  /\ PartialResult.verified = NoAmount
  /\ PartialResult.verifiedEvidence = {}
  /\ {e.source: e \in PartialResult.explanations} = {"E9"}
  /\ {e.text: e \in PartialResult.explanations} =
       {"partial scope; measured yield unverified"}

PartialScopeExact == phase = "partial" /\ incoming = {PartialCandidate} /\
                    scopeInput = PartialScopeInput /\ result = PartialResult /\
                    operationError = "none" /\ published = NoResult
NotReachedPartialScope == ~PartialScopeExact

UnknownScopeSafety ==
  /\ MissingResult.status = "accepted"
  /\ MissingResult.scopes = {ScopeUnknown}
  /\ ScopeOutcomeFor(UnknownScopeInput, ResourceUnknown) = ScopeUnknown
  /\ ScopeSourcesFor(UnknownScopeInput, ResourceUnknown) = {}
  /\ MissingResult.scopeEvidence =
       {[resource |-> ResourceUnknown, outcome |-> ScopeUnknown, sourceEvidence |-> {}]}
  /\ MissingResult.yieldEvidence = {YieldEvidence(UnknownCandidate)}
  /\ MissingResult.explanations =
       {Explanation(UnknownCandidate, {UnknownCandidate}, UnknownScopeInput)}
  /\ {s.resource: s \in MissingResult.scopeEvidence} = {UnknownCandidate.resource}
  /\ {s.sourceEvidence: s \in MissingResult.scopeEvidence} = {{}}
  /\ MissingResult.verified = NoAmount
  /\ {e.source: e \in MissingResult.explanations} = {UnknownCandidate.evidence}
  /\ {e.text: e \in MissingResult.explanations} =
       {"unknown scope; verified yield unavailable"}
  /\ MissingResult.verifiedEvidence = {}
  /\ MissingResult.compatibleCount = 0
  /\ MissingResult.yieldEvidence = {YieldEvidence(UnknownCandidate)}
  /\ (phase = "missing") =>
       /\ incoming = {UnknownCandidate}
       /\ result = MissingResult
       /\ result.scopes = {ScopeUnknown}
       /\ result.scopeEvidence =
            {[resource |-> ResourceUnknown, outcome |-> ScopeUnknown, sourceEvidence |-> {}}]
       /\ result.yieldEvidence = {YieldEvidence(UnknownCandidate)}
       /\ {e.source: e \in result.explanations} = {UnknownCandidate.evidence}
       /\ {e.text: e \in result.explanations} = {"unknown scope; verified yield unavailable"}
       /\ result.verified = NoAmount
       /\ result.verifiedEvidence = {}
       /\ committed = NoResult
       /\ published = NoResult
       /\ publicationCount = 0

StructuralRejectionSafety ==
  /\ ComputeError(CrossGroupInput, CrossGroupScopeInput) = "overlapping groups"
  /\ Compute(CrossGroupInput, CrossGroupScopeInput) = NoResult
  /\ ComputeError(ScopeConflictInput, ScopeConflictScopeInput) = "conflicting scope"
  /\ Compute(ScopeConflictInput, ScopeConflictScopeInput) = NoResult

ExpectedWinnerAmounts(S) ==
  {<<c.alternative, CandidateAmount(c)>>: c \in Winners(S)}
ObservedWinnerAmounts(record) ==
  {<<entry.alternative, entry.amount.value>>: entry \in record.amounts}
AlternativeAccounting ==
  (phase \in {"accepted", "repeated"}) =>
    /\ incoming = ValidInput
    /\ scopeInput = ValidScopeInput
    /\ operationError = "none"
    /\ Cardinality(incoming) = 3
    /\ OverlapBucket(incoming, ValidA) = ValidInput
    /\ Winners(incoming) = {ValidA}
    /\ result.status = "accepted"
    /\ result.selectedAlternative = "A"
    /\ Cardinality(result.amounts) = 1
    /\ ObservedWinnerAmounts(result) = {<<"A", 100>>}
    /\ {a.amount: a \in result.amounts} = {Amount(100)}
    /\ {a.gross: a \in result.amounts} = {Amount(120)}
    /\ {a.incremental: a \in result.amounts} = {Amount(100)}
    /\ {a.uncertain: a \in result.amounts} = {Amount(20)}
    /\ result.compatibleCount = 1
    /\ result.verifiedEvidence = {YieldEvidence(ValidA)}
    /\ published = AcceptedResult
    /\ publicationCount = IF phase = "accepted" THEN 1 ELSE 2

MixedCurrencyIsolation ==
  phase = "adverse" =>
    /\ incoming = BadInput
    /\ scopeInput = BadScopeInput
    /\ CurrencyConflict(incoming)
    /\ ComputeError(incoming, scopeInput) = "mixed currency"
    /\ operationError = "mixed currency"
    /\ result = NoResult
    /\ committed = AcceptedResult
    /\ published = NoResult
    /\ publicationCount = 2


CheckedTotalBinding ==
  /\ \A record \in Results:
       /\ record.checkedTotalStatus = ResultTotalStatus(record)
       /\ record.checkedTotal = ResultCheckedTotal(record)

Safety ==
  /\ TypeOK
  /\ Retention
  /\ NoStaleResult
  /\ CheckedTotalBinding
  /\ DedupSafety
  /\ CurrencySafety
  /\ BoundarySafety
  /\ MixedBasisSafety
  /\ MixedConflictPrecedence
  /\ MixedIndependentCurrencyIsolation
  /\ IntervalSafety
  /\ EligibilitySafety
  /\ UnknownScopeSafety
  /\ PartialScopeSafety
  /\ UnknownScopeInputSafety
  /\ ScopeConflictErrorSafety
  /\ StructuralRejectionSafety
  /\ AlternativeAccounting
  /\ MixedCurrencyIsolation

HappyExact == phase = "repeated" /\ result = AcceptedResult /\ published = AcceptedResult
FailureExact == phase = "adverse" /\ incoming = BadInput /\ scopeInput = BadScopeInput /\
               operationError = "mixed currency" /\ result = NoResult /\
               committed = AcceptedResult /\ published = NoResult /\ publicationCount = 2
EdgeExact == phase = "boundary" /\ result = BoundaryResult /\ published = BoundaryResult
MixedBasisExact == phase = "mixed-basis" /\ result = MixedBasisResult
                  /\ published = MixedBasisResult
MixedConflictExact == phase = "mixed-conflict" /\ result = MixedConflictResult
                     /\ published = MixedConflictResult
AdjacentExact == phase = "adjacent" /\ result = AdjacentResult /\ published = AdjacentResult
VerifiedOverlapExact == phase = "verified-overlap" /\ result = VerifiedOverlapResult
                       /\ published = VerifiedOverlapResult
SignedRecoveryExact == phase = "signed-recovery" /\ result = SignedRecoveryResult
MixedIndependentExact == phase = "mixed-independent" /\ result = MixedIndependentResult
EligibilityExact == phase = "eligibility" /\ result = EligibilityResult
DefaultEligibilityExact == phase = "default-eligibility" /\ result = DefaultEligibilityResult
                          /\ published = DefaultEligibilityResult
UnverifiedRankingExact == phase = "unverified-ranking" /\ result = UnverifiedRankingResult
CrossGroupRejectedExact == phase = "cross-group-rejected" /\ result = CrossGroupRejectedResult
ScopeConflictRejectedExact == phase = "scope-conflict-rejected" /\ incoming = ScopeConflictInput /\
                              scopeInput = ScopeConflictScopeInput /\
                              operationError = "conflicting scope" /\ result = NoResult /\
                              published = NoResult /\ committed = AcceptedResult
MissingExact ==
  phase = "missing" /\ incoming = {UnknownCandidate} /\ scopeInput = UnknownScopeInput /\
  operationError = "none" /\ result = MissingResult /\ published = NoResult /\
  committed = NoResult /\ publicationCount = 0
NotReachedHappy == ~HappyExact
NotReachedFailure == ~FailureExact
NotReachedEdge == ~EdgeExact
NotReachedAdjacent == ~AdjacentExact
NotReachedVerifiedOverlap == ~VerifiedOverlapExact
NotReachedSignedRecovery == ~SignedRecoveryExact
NotReachedMixedIndependent == ~MixedIndependentExact
NotReachedMixedBasis == ~MixedBasisExact
NotReachedMixedConflict == ~MixedConflictExact
NotReachedEligibility == ~EligibilityExact
NotReachedDefaultEligibility == ~DefaultEligibilityExact
NotReachedUnverifiedRanking == ~UnverifiedRankingExact
NotReachedCrossGroupRejected == ~CrossGroupRejectedExact
NotReachedScopeConflictRejected == ~ScopeConflictRejectedExact
NotReachedPartialScope == ~PartialScopeExact
====
