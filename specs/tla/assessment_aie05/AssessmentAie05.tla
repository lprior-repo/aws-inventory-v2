---- MODULE AssessmentAie05 ----
EXTENDS Integers, FiniteSets, Sequences, RecommendationBounds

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
ScopeKnown == "known"
ScopePartial == "partial"
ScopeUnknown == "unknown"
ScopeUnobserved == "unobserved"
Scopes == {ScopeKnown, ScopePartial, ScopeUnknown, ScopeUnobserved}
ScopeRecord(resource, outcome, source) ==
  [resource |-> resource, outcome |-> outcome, source |-> source]
EligibleScope == ScopeRecord(ResourceEligible, ScopeKnown, "S1")
DefaultScope == ScopeRecord(ResourceDefault, ScopeKnown, "S2")
PartialScope == ScopeRecord(ResourcePartial, ScopePartial, "S3")
UnknownScopeEvidence == ScopeRecord(ResourceUnknown, ScopeUnknown, "S4")
ScopeCatalog == {EligibleScope, DefaultScope, PartialScope, UnknownScopeEvidence}
ScopeConflictEvidence ==
  {EligibleScope, ScopeRecord(ResourceEligible, ScopePartial, "S-conflict")}
ReverseConflictEvidence ==
  {ScopeRecord(ResourceEligible, ScopePartial, "S1"),
   ScopeRecord(ResourceEligible, ScopeKnown, "S-conflict")}
ScopeOutcome(scopes, resource) ==
  LET matches == {scope \in scopes: scope.resource = resource}
  IN IF matches = {} THEN ScopeUnobserved
     ELSE (CHOOSE scope \in matches: TRUE).outcome
ScopeInputs(S) ==
  {scope \in ScopeCatalog: \E c \in S: c.resource = scope.resource}
ScopeEvidenceFor(S, scopes) ==
  LET missing == {c \in S : ~\E scope \in scopes : scope.resource = c.resource}
  IN scopes \cup {ScopeRecord(c.resource, ScopeUnobserved, "") : c \in missing}
Currencies == {"USD", "EUR"}
Components == {"C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10", "C11", "C12"}
Groups == {"G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9", "G10", "G11", "G12"}
Windows == {w \in [status : {"bounded"}, start : 0..30, end : 0..30] : w.start < w.end}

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
ScopeConflictInput == {ValidA}

BadUSD == Candidate("X", 8, TRUE, 3, ResourceEligible, "C1", Window(10, 20), "G1",
                    "USD", 120, 100, 20, Measured(80), "E4")
BadEUR == Candidate("Y", 9, TRUE, 3, ResourceEligible, "C1", Window(15, 25), "G1",
                    "EUR", 90, 60, 10, Measured(60), "E5")
BadIndependent == Candidate("I", 10, TRUE, 2, ResourceDefault, "C2", Window(25, 30), "G2",
                            "USD", 40, 40, 0, Measured(40), "E8")
BadInput == {BadUSD, BadEUR, BadIndependent}
BadReverseInput ==
  {[c EXCEPT !.currency = IF c.currency = "USD" THEN "EUR" ELSE "USD"]: c \in BadInput}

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

Inputs == {{}, ValidInput, {UnknownCandidate}, {PartialCandidate}, BadInput,
           BoundaryInput, MixedBasisInput, MixedConflictInput, AdjacentInput,
           VerifiedOverlapInput, SignedRecoveryInput, MixedIndependentInput,
           EligibilityInput, DefaultEligibilityInput, UnverifiedRankingInput,
           CrossGroupInput, ScopeConflictInput, BadReverseInput}
ScopeInputSets == {ScopeInputs(S): S \in Inputs} \cup {ScopeConflictEvidence}

HasMeasurement(c) == c.basis # 0 /\ c.yieldInfo.status = "measured"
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
ScopeEvidenceConflict(scopes) ==
  \E a, b \in scopes: a.resource = b.resource /\ a.outcome # b.outcome
CurrencyConflict(S) ==
  \E a, b \in S: OverlapConnected(S, a, b) /\ a.currency # b.currency
CompatibleAlternatives(S) ==
  \A a \in S: ConnectedIntervals(OverlapBucket(S, a))
ApiError(S, scopes) ==
  IF ScopeEvidenceConflict(scopes) THEN "ConflictingScope"
  ELSE IF ~NoCrossGroupOverlap(S) THEN "OverlappingIntervals"
  ELSE IF CurrencyConflict(S) THEN "MixedCurrency"
  ELSE "none"
CanAccept(S) ==
  S # {} /\ ApiError(S, ScopeInputs(S)) = "none" /\ CompatibleAlternatives(S)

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

YieldEvidenceFor(c, scopes) ==
  [alternative |-> c.alternative, resource |-> c.resource, component |-> c.component,
   eligible |-> c.eligible, group |-> c.group, source |-> c.evidence,
   interval |-> c.interval, currency |-> c.currency,
   scope |-> ScopeOutcome(scopes, c.resource),
   basis |-> c.basis, gross |-> c.gross, incremental |-> c.incremental,
   uncertain |-> c.uncertain, yield |-> c.yieldInfo]
CandidateExplanationTextFor(c, winners, scopes) ==
  LET scope == ScopeOutcome(scopes, c.resource)
  IN IF c.yieldInfo.status = "measured" /\ scope = ScopePartial
     THEN "partial scope; measured yield unverified"
     ELSE IF c.yieldInfo.status = "measured" /\ scope = ScopeUnknown
          THEN "unknown scope; measured yield unverified"
          ELSE IF scope = ScopeUnknown THEN "unknown scope; verified yield unavailable"
               ELSE IF c \in winners /\ HasMeasurement(c) THEN "selected"
                    ELSE IF HasMeasurement(c) THEN "overlapping alternative not counted"
                         ELSE IF c \in winners THEN "no verified yield"
                              ELSE "incomplete yield unavailable"
ExplanationFor(c, winners, scopes) ==
  [alternative |-> c.alternative, group |-> c.group, source |-> c.evidence,
   interval |-> c.interval, text |-> CandidateExplanationTextFor(c, winners, scopes)]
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
  IF record.amounts = {} THEN "empty"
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
BuildAssessment(S, scopes) ==
  LET winners == Winners(S)
      measured == {c \in winners: HasMeasurement(c) /\
                    ScopeOutcome(scopes, c.resource) = ScopeKnown}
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
       {YieldEvidenceFor(c, scopes): c \in measured}, Cardinality(measured),
       {ScopeOutcome(scopes, c.resource): c \in S},
       ScopeEvidenceFor(S, scopes), {YieldEvidenceFor(c, scopes): c \in S},
       {ExplanationFor(c, winners, scopes): c \in S})
NoResult ==
  ResultRecord("empty", "", "none", NoResource, {}, {}, {}, "empty", NoAmount,
               NoInterval, {}, NoAmount, NoAmount, NoAmount, NoAmount, {}, 0, {}, {}, {}, {})
ComputeWithScopes(S, scopes) ==
  IF S # {} /\ ApiError(S, scopes) = "none"
  THEN BuildAssessment(S, scopes) ELSE NoResult
Compute(S) == ComputeWithScopes(S, ScopeInputs(S))
AcceptedResult == Compute(ValidInput)
MixedCurrencyResult == ComputeWithScopes(BadInput, ScopeInputs(BadInput))
BoundaryResult == Compute(BoundaryInput)
AdjacentResult == Compute(AdjacentInput)
VerifiedOverlapResult == Compute(VerifiedOverlapInput)
SignedRecoveryResult == Compute(SignedRecoveryInput)
MixedIndependentResult == Compute(MixedIndependentInput)
MixedBasisResult == Compute(MixedBasisInput)
MixedConflictResult == ComputeWithScopes(MixedConflictInput, ScopeInputs(MixedConflictInput))
EligibilityResult == Compute(EligibilityInput)
DefaultEligibilityResult == Compute(DefaultEligibilityInput)
UnverifiedRankingResult == Compute(UnverifiedRankingInput)
PartialResult == Compute({PartialCandidate})
MissingResult == Compute({UnknownCandidate})
CrossGroupErrorResult == Compute(CrossGroupInput)
ScopeConflictResult == ComputeWithScopes(ScopeConflictInput, ScopeConflictEvidence)
AdverseReverseResult == ComputeWithScopes(BadReverseInput, ScopeInputs(BadReverseInput))
Results == {NoResult, AcceptedResult, MixedCurrencyResult, BoundaryResult, AdjacentResult,
            VerifiedOverlapResult, SignedRecoveryResult, MixedIndependentResult, MixedBasisResult,
            MixedConflictResult, EligibilityResult, DefaultEligibilityResult, UnverifiedRankingResult,
            PartialResult, MissingResult,
            CrossGroupErrorResult, ScopeConflictResult, AdverseReverseResult}
Phases == {"init", "partial", "missing", "accepted", "repeated", "adverse", "adjacent",
           "verified-overlap", "signed-recovery", "mixed-independent", "boundary", "mixed-basis",
           "mixed-conflict", "eligibility", "default-eligibility",
           "unverified-ranking", "cross-group-rejected", "scope-conflict-rejected",
           "scope-conflict-reverse", "adverse-reverse", "done"}

ErrorCodes == {"none", "ConflictingScope", "OverlappingIntervals", "MixedCurrency"}

VARIABLES phase, incoming, incomingScopes, apiError, result, committed, published, publicationCount
vars == <<phase, incoming, incomingScopes, apiError, result, committed, published, publicationCount>>
Init ==
  /\ phase = "init"
  /\ incoming = {}
  /\ incomingScopes = {}
  /\ apiError = "none"
  /\ result = NoResult
  /\ committed = NoResult
  /\ published = NoResult
  /\ publicationCount = 0
PartialMeasuredAction ==
  /\ phase = "init"
  /\ phase' = "partial"
  /\ incoming' = {PartialCandidate}
  /\ incomingScopes' = ScopeInputs({PartialCandidate})
  /\ apiError' = ApiError({PartialCandidate}, ScopeInputs({PartialCandidate}))
  /\ result' = PartialResult
  /\ committed' = NoResult
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
MissingEvidenceAction ==
  /\ phase = "init"
  /\ phase' = "missing"
  /\ incoming' = {UnknownCandidate}
  /\ incomingScopes' = ScopeInputs({UnknownCandidate})
  /\ apiError' = ApiError({UnknownCandidate}, ScopeInputs({UnknownCandidate}))
  /\ result' = MissingResult
  /\ committed' = NoResult
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
AcceptFirst ==
  /\ phase = "init"
  /\ CanAccept(ValidInput)
  /\ phase' = "accepted"
  /\ incoming' = ValidInput
  /\ incomingScopes' = ScopeInputs(ValidInput)
  /\ apiError' = ApiError(ValidInput, ScopeInputs(ValidInput))
  /\ result' = AcceptedResult
  /\ committed' = AcceptedResult
  /\ published' = AcceptedResult
  /\ publicationCount' = publicationCount + 1
RepeatAccepted ==
  /\ phase = "accepted"
  /\ result = AcceptedResult
  /\ phase' = "repeated"
  /\ incoming' = ValidInput
  /\ incomingScopes' = ScopeInputs(ValidInput)
  /\ apiError' = ApiError(ValidInput, ScopeInputs(ValidInput))
  /\ result' = AcceptedResult
  /\ committed' = committed
  /\ published' = AcceptedResult
  /\ publicationCount' = publicationCount + 1
AdverseAfterSuccess ==
  /\ phase = "repeated"
  /\ result = AcceptedResult
  /\ phase' = "adverse"
  /\ incoming' = BadInput
  /\ incomingScopes' = ScopeInputs(BadInput)
  /\ apiError' = ApiError(BadInput, ScopeInputs(BadInput))
  /\ result' = NoResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
AdjacentAction ==
  /\ phase = "adverse"
  /\ phase' = "adjacent"
  /\ incoming' = AdjacentInput
  /\ incomingScopes' = ScopeInputs(AdjacentInput)
  /\ apiError' = ApiError(AdjacentInput, ScopeInputs(AdjacentInput))
  /\ result' = AdjacentResult
  /\ committed' = committed
  /\ published' = AdjacentResult
  /\ publicationCount' = publicationCount + 1
VerifiedOverlapAction ==
  /\ phase = "adjacent"
  /\ phase' = "verified-overlap"
  /\ incoming' = VerifiedOverlapInput
  /\ incomingScopes' = ScopeInputs(VerifiedOverlapInput)
  /\ apiError' = ApiError(VerifiedOverlapInput, ScopeInputs(VerifiedOverlapInput))
  /\ result' = VerifiedOverlapResult
  /\ committed' = committed
  /\ published' = VerifiedOverlapResult
  /\ publicationCount' = publicationCount + 1
SignedRecoveryAction ==
  /\ phase = "verified-overlap"
  /\ phase' = "signed-recovery"
  /\ incoming' = SignedRecoveryInput
  /\ incomingScopes' = ScopeInputs(SignedRecoveryInput)
  /\ apiError' = ApiError(SignedRecoveryInput, ScopeInputs(SignedRecoveryInput))
  /\ result' = SignedRecoveryResult
  /\ committed' = committed
  /\ published' = SignedRecoveryResult
  /\ publicationCount' = publicationCount + 1
MixedIndependentAction ==
  /\ phase = "signed-recovery"
  /\ phase' = "mixed-independent"
  /\ incoming' = MixedIndependentInput
  /\ incomingScopes' = ScopeInputs(MixedIndependentInput)
  /\ apiError' = ApiError(MixedIndependentInput, ScopeInputs(MixedIndependentInput))
  /\ result' = MixedIndependentResult
  /\ committed' = committed
  /\ published' = MixedIndependentResult
  /\ publicationCount' = publicationCount + 1
BoundaryAction ==
  /\ phase = "mixed-independent"
  /\ phase' = "boundary"
  /\ incoming' = BoundaryInput
  /\ incomingScopes' = ScopeInputs(BoundaryInput)
  /\ apiError' = ApiError(BoundaryInput, ScopeInputs(BoundaryInput))
  /\ result' = BoundaryResult
  /\ committed' = committed
  /\ published' = BoundaryResult
  /\ publicationCount' = publicationCount + 1
MixedBasisAction ==
  /\ phase = "boundary"
  /\ phase' = "mixed-basis"
  /\ incoming' = MixedBasisInput
  /\ incomingScopes' = ScopeInputs(MixedBasisInput)
  /\ apiError' = ApiError(MixedBasisInput, ScopeInputs(MixedBasisInput))
  /\ result' = MixedBasisResult
  /\ committed' = committed
  /\ published' = MixedBasisResult
  /\ publicationCount' = publicationCount + 1
MixedConflictAction ==
  /\ phase = "mixed-basis"
  /\ phase' = "mixed-conflict"
  /\ incoming' = MixedConflictInput
  /\ incomingScopes' = ScopeInputs(MixedConflictInput)
  /\ apiError' = ApiError(MixedConflictInput, ScopeInputs(MixedConflictInput))
  /\ result' = MixedConflictResult
  /\ committed' = committed
  /\ published' = MixedConflictResult
  /\ publicationCount' = publicationCount + 1
EligibilityAction ==
  /\ phase = "mixed-conflict"
  /\ phase' = "eligibility"
  /\ incoming' = EligibilityInput
  /\ incomingScopes' = ScopeInputs(EligibilityInput)
  /\ apiError' = ApiError(EligibilityInput, ScopeInputs(EligibilityInput))
  /\ result' = EligibilityResult
  /\ committed' = committed
  /\ published' = EligibilityResult
  /\ publicationCount' = publicationCount + 1
DefaultEligibilityAction ==
  /\ phase = "eligibility"
  /\ phase' = "default-eligibility"
  /\ incoming' = DefaultEligibilityInput
  /\ incomingScopes' = ScopeInputs(DefaultEligibilityInput)
  /\ apiError' = ApiError(DefaultEligibilityInput, ScopeInputs(DefaultEligibilityInput))
  /\ result' = DefaultEligibilityResult
  /\ committed' = committed
  /\ published' = DefaultEligibilityResult
  /\ publicationCount' = publicationCount + 1
UnverifiedRankingAction ==
  /\ phase = "default-eligibility"
  /\ phase' = "unverified-ranking"
  /\ incoming' = UnverifiedRankingInput
  /\ incomingScopes' = ScopeInputs(UnverifiedRankingInput)
  /\ apiError' = ApiError(UnverifiedRankingInput, ScopeInputs(UnverifiedRankingInput))
  /\ result' = UnverifiedRankingResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
CrossGroupRejectedAction ==
  /\ phase = "unverified-ranking"
  /\ phase' = "cross-group-rejected"
  /\ incoming' = CrossGroupInput
  /\ incomingScopes' = ScopeInputs(CrossGroupInput)
  /\ apiError' = ApiError(CrossGroupInput, ScopeInputs(CrossGroupInput))
  /\ result' = NoResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
ScopeConflictRejectedAction ==
  /\ phase = "cross-group-rejected"
  /\ phase' = "scope-conflict-rejected"
  /\ incoming' = ScopeConflictInput
  /\ incomingScopes' = ScopeConflictEvidence
  /\ apiError' = ApiError(ScopeConflictInput, ScopeConflictEvidence)
  /\ result' = NoResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
ReverseConflictAction ==
  /\ phase = "scope-conflict-rejected"
  /\ phase' = "scope-conflict-reverse"
  /\ incomingScopes' = ReverseConflictEvidence
  /\ apiError' = ApiError(incoming, ReverseConflictEvidence)
  /\ result' = ComputeWithScopes(incoming, ReverseConflictEvidence)
  /\ UNCHANGED <<incoming, committed, published, publicationCount>>
AdverseReverseAction ==
  /\ phase = "scope-conflict-reverse"
  /\ phase' = "adverse-reverse"
  /\ incoming' = BadReverseInput
  /\ incomingScopes' = ScopeInputs(BadReverseInput)
  /\ apiError' = ApiError(BadReverseInput, ScopeInputs(BadReverseInput))
  /\ result' = NoResult
  /\ committed' = committed
  /\ published' = NoResult
  /\ publicationCount' = publicationCount
Finish ==
  /\ phase = "adverse-reverse"
  /\ phase' = "done"
  /\ UNCHANGED <<incoming, incomingScopes, apiError, result, committed, published, publicationCount>>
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
  \/ ReverseConflictAction
  \/ AdverseReverseAction
  \/ Finish
  \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ incoming \in Inputs
  /\ \A scope \in incomingScopes:
       scope.outcome \in {ScopeKnown, ScopePartial, ScopeUnknown, ScopeUnobserved}
  /\ apiError \in ErrorCodes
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
       /\ r.amounts \in
            {BuildAssessment(S, ScopeInputs(S)).amounts: S \in Inputs \ {{}}} \cup {{}}
       /\ r.verifiedEvidence \subseteq r.yieldEvidence
       /\ r.compatibleCount = Cardinality(r.verifiedEvidence)

Retention ==
  /\ (phase \in {"accepted", "repeated", "adverse", "adjacent", "verified-overlap",
                 "signed-recovery", "mixed-independent", "boundary", "eligibility",
                 "default-eligibility", "unverified-ranking", "cross-group-rejected",
                 "scope-conflict-rejected", "scope-conflict-reverse", "adverse-reverse", "done"}) =>
       committed = AcceptedResult
  /\ (phase = "missing") => committed = NoResult /\ published = NoResult
  /\ (phase = "scope-conflict-rejected") => published = NoResult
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
ExpectedPublicationCount ==
  CASE phase = "init" -> 0
    [] phase \in {"partial", "missing"} -> 0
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

NoStaleResult ==
  /\ apiError = ApiError(incoming, incomingScopes)
  /\ result = IF incoming = {} \/ apiError # "none"
              THEN NoResult ELSE BuildAssessment(incoming, incomingScopes)
  /\ (published # NoResult) => published = result
  /\ publicationCount = ExpectedPublicationCount
  /\ (phase = "scope-conflict-rejected") => result = NoResult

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
  /\ AcceptedResult.verifiedEvidence =
       {YieldEvidenceFor(ValidA, ScopeInputs(ValidInput))}
  /\ AcceptedResult.gross = Amount(120)
  /\ AcceptedResult.incremental = Amount(100)
  /\ AcceptedResult.uncertain = Amount(20)
  /\ AcceptedResult.compatibleCount = 1
  /\ Cardinality({e \in AcceptedResult.explanations: e.text = "selected"}) = 1

CurrencySafety ==
  /\ (phase = "adverse") =>
       (apiError = "MixedCurrency"
        /\ MixedCurrencyResult = NoResult
        /\ NoTotals(MixedCurrencyResult)
        /\ published = NoResult)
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
             {YieldEvidenceFor(MixedIndependentUSD, ScopeInputs(MixedIndependentInput)),
              YieldEvidenceFor(MixedIndependentEUR, ScopeInputs(MixedIndependentInput))}
        /\ published = MixedIndependentResult)
  /\ \A e \in result.verifiedEvidence:
       e.currency \in result.currencies /\ e.yield.status = "measured" /\ e.scope = ScopeKnown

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
  /\ VerifiedOverlapResult.verifiedEvidence =
       {YieldEvidenceFor(VerifiedOverlapMeasured, ScopeInputs(VerifiedOverlapInput))}
  /\ RecoversAtLimit(1) /\ RecoversAtLimit(-1)
  /\ AdmissionBoundaries
  /\ SignedRecoveryResult.checkedTotal = Amount(200)
  /\ SignedRecoveryResult.incremental = Amount(200)
  /\ SignedRecoveryResult.gross = NoAmount
  /\ CheckedTotal(Winners(SignedRecoveryInput)) = Amount(200)

EligibilitySafety ==
  /\ EligibilityResult.verified = Amount(80)
  /\ EligibilityResult.verifiedEvidence =
       {YieldEvidenceFor(EligibilityPreferred, ScopeInputs(EligibilityInput))}
  /\ DefaultEligibilityResult.status = "accepted"
  /\ {a.alternative: a \in DefaultEligibilityResult.amounts} = {"default-eligible-lower"}
  /\ {a.amount: a \in DefaultEligibilityResult.amounts} = {Amount(80)}
  /\ DefaultEligibilityResult.verified = Amount(50)
  /\ DefaultEligibilityResult.verifiedEvidence =
       {YieldEvidenceFor(DefaultEligibleLower, ScopeInputs(DefaultEligibilityInput))}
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
  /\ CandidateExplanationTextFor(PartialCandidate, {PartialCandidate},
                                 ScopeInputs({PartialCandidate})) =
       "partial scope; measured yield unverified"

ScopeEvidenceSafety ==
  /\ PartialResult.scopes = {ScopePartial}
  /\ PartialResult.scopeEvidence = {PartialScope}
  /\ PartialResult.yieldEvidence =
       {YieldEvidenceFor(PartialCandidate, ScopeInputs({PartialCandidate}))}
  /\ {e.source: e \in PartialResult.explanations} = {PartialCandidate.evidence}
  /\ BoundaryResult.scopes = {ScopeKnown}
  /\ BoundaryResult.scopeEvidence = {DefaultScope}
  /\ MissingResult.scopeEvidence = {UnknownScopeEvidence}
  /\ {e.source: e \in MissingResult.explanations} = {UnknownCandidate.evidence}

UnknownScopeSafety ==
  /\ MissingResult.status = "accepted"
  /\ MissingResult.scopes = {ScopeUnknown}
  /\ MissingResult.scopeEvidence = ScopeEvidenceFor({UnknownCandidate}, ScopeInputs({UnknownCandidate}))
  /\ MissingResult.yieldEvidence =
       {YieldEvidenceFor(UnknownCandidate, ScopeInputs({UnknownCandidate}))}
  /\ MissingResult.explanations =
       {ExplanationFor(UnknownCandidate, {UnknownCandidate}, ScopeInputs({UnknownCandidate}))}
  /\ {e.source: e \in MissingResult.explanations} = {UnknownCandidate.evidence}
  /\ {e.text: e \in MissingResult.explanations} = {"unknown scope; verified yield unavailable"}
  /\ MissingResult.verified = NoAmount
  /\ MissingResult.verifiedEvidence = {}
  /\ MissingResult.compatibleCount = 0
  /\ (phase = "missing") =>
       /\ incoming = {UnknownCandidate}
       /\ result = MissingResult
       /\ result.scopes = {ScopeUnknown}
       /\ result.scopeEvidence = ScopeEvidenceFor({UnknownCandidate}, incomingScopes)
       /\ result.yieldEvidence = {YieldEvidenceFor(UnknownCandidate, incomingScopes)}
       /\ {e.source: e \in result.explanations} = {UnknownCandidate.evidence}
       /\ {e.text: e \in result.explanations} = {"unknown scope; verified yield unavailable"}
       /\ result.verified = NoAmount
       /\ result.verifiedEvidence = {}
       /\ committed = NoResult
       /\ published = NoResult
       /\ publicationCount = 0

StructuralRejectionSafety ==
  /\ CrossGroupErrorResult = NoResult
  /\ ApiError(CrossGroupInput, {}) = "OverlappingIntervals"
  /\ NoTotals(CrossGroupErrorResult)
  /\ ScopeConflictResult = NoResult
  /\ ApiError(ScopeConflictInput, ScopeConflictEvidence) = "ConflictingScope"
  /\ NoTotals(ScopeConflictResult)

ExpectedWinnerAmounts(S) ==
  {<<c.alternative, CandidateAmount(c)>>: c \in Winners(S)}
ObservedWinnerAmounts(record) ==
  {<<entry.alternative, entry.amount.value>>: entry \in record.amounts}
AlternativeAccounting ==
  (phase \in {"accepted", "repeated"}) =>
    /\ incoming = ValidInput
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
    /\ result.verifiedEvidence = {YieldEvidenceFor(ValidA, ScopeInputs(ValidInput))}
    /\ published = AcceptedResult
    /\ publicationCount = IF phase = "accepted" THEN 1 ELSE 2

MixedCurrencyIsolation ==
  \A reverse \in {FALSE, TRUE}:
    LET input == IF reverse THEN BadReverseInput ELSE BadInput
        scopes == ScopeInputs(input)
    IN /\ ApiError(input, scopes) = "MixedCurrency"
       /\ ComputeWithScopes(input, scopes) = NoResult
       /\ input # {}
MixedCurrencyErrorNoPublication ==
  /\ (phase = "adverse") =>
       /\ apiError = "MixedCurrency"
       /\ result = NoResult
       /\ published = NoResult
       /\ publicationCount = 2
  /\ (phase = "adverse-reverse") =>
       /\ apiError = "MixedCurrency"
       /\ result = NoResult
       /\ published = NoResult
       /\ publicationCount = 11

ScopeConflictErrorNoPublication ==
  (phase \in {"scope-conflict-rejected", "scope-conflict-reverse"}) =>
    /\ incoming = ScopeConflictInput
    /\ incomingScopes = IF phase = "scope-conflict-rejected"
                        THEN ScopeConflictEvidence ELSE ReverseConflictEvidence
    /\ apiError = "ConflictingScope"
    /\ result = NoResult
    /\ published = NoResult
    /\ committed = AcceptedResult
    /\ publicationCount = 11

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
  /\ ScopeEvidenceSafety
  /\ StructuralRejectionSafety
  /\ AlternativeAccounting
  /\ MixedCurrencyIsolation
  /\ MixedCurrencyErrorNoPublication
  /\ ScopeConflictErrorNoPublication

HappyExact == phase = "repeated" /\ result = AcceptedResult /\ published = AcceptedResult
FailureExact == phase = "adverse" /\ apiError = "MixedCurrency" /\
                result = NoResult /\ published = NoResult
EdgeExact == phase = "boundary" /\ result = BoundaryResult /\ published = BoundaryResult
MixedBasisExact == phase = "mixed-basis" /\ result = MixedBasisResult
                  /\ published = MixedBasisResult
MixedConflictExact == phase = "mixed-conflict" /\ result = MixedConflictResult
                     /\ published = MixedConflictResult
AdjacentExact == phase = "adjacent" /\ result = AdjacentResult /\ published = AdjacentResult
VerifiedOverlapExact == phase = "verified-overlap" /\ result = VerifiedOverlapResult
                       /\ published = VerifiedOverlapResult
SignedRecoveryExact ==
  /\ phase = "signed-recovery" /\ result = SignedRecoveryResult
  /\ RecoversAtLimit(1) /\ RecoversAtLimit(-1)
  /\ AdmissionBoundaries
MixedIndependentExact == phase = "mixed-independent" /\ result = MixedIndependentResult
EligibilityExact == phase = "eligibility" /\ result = EligibilityResult
DefaultEligibilityExact == phase = "default-eligibility" /\ result = DefaultEligibilityResult
                          /\ published = DefaultEligibilityResult
UnverifiedRankingExact == phase = "unverified-ranking" /\ result = UnverifiedRankingResult
CrossGroupRejectedExact == phase = "cross-group-rejected" /\
                          apiError = "OverlappingIntervals" /\
                          result = NoResult /\ published = NoResult
AdverseReverseExact == phase = "adverse-reverse" /\ result = AdverseReverseResult
MissingExact == phase = "missing" /\ result = MissingResult /\ published = NoResult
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
NotReachedScopeConflictRejected ==
  ~(phase = "scope-conflict-rejected" /\ ScopeConflictErrorNoPublication)
NotReachedScopeConflictReverse ==
  ~(phase = "scope-conflict-reverse" /\ ScopeConflictErrorNoPublication)
NotReachedAdverseReverse == ~AdverseReverseExact
NotReachedMissing == ~MissingExact
====
