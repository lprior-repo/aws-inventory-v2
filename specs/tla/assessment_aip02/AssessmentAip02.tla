---- MODULE AssessmentAip02 ----
EXTENDS Naturals, FiniteSets, Sequences

MaxIndex == 2
MaxAttempts == 8

RequestedRegion == "us-east-1"
OtherRegion == "us-east-2"
InvalidRegion == "not-a-region"
Partitions == {"aws"}
ProductRegions == {RequestedRegion, OtherRegion}
PublicationTimestamp == "2026-03-01T12:30:45Z"
PublicationDate == "2026-03-01"
Sku == "M5-LINUX-ONDEMAND"
DimensionIdentity == "m5.large-Hrs"
EarlyTermCode == "ABCDJRTCKXETXFAB"
LateTermCode == "EFGHJRTCKXETXFAB"
DuplicateTermCode == "GHIJRTCKXETXFAB"
TermAttributes == {<<"operation", "">>}
AppliesTo == <<"Linux", "Shared">>
EarlyAmount == 960000000
LateAmount == 1040000000
Amounts == {EarlyAmount, LateAmount}

EffectiveDate(timestamp) ==
  CASE timestamp \in {"2026-01-01", "2026-01-01T00:00:00Z"} -> "2026-01-01"
    [] timestamp \in {"2026-02-01", "2026-02-01T00:00:00Z"} -> "2026-02-01"
    [] OTHER -> "invalid"

DateRank(d) ==
  CASE d = "2025-12-31" -> 0
    [] d = "2026-01-01" -> 1
    [] d = "2026-01-15" -> 2
    [] d = "2026-01-31" -> 3
    [] d = "2026-02-01" -> 4
    [] d = "2026-02-15" -> 5
    [] d = "infinity" -> 6

ProductDimensions(region) ==
  {<<"instanceType", "m5.large">>,
   <<"operatingSystem", "Linux">>,
   <<"regionCode", region>>,
   <<"tenancy", "Shared">>,
   <<"operation", "">>}

TermKey(sku, code) == <<sku, code>>
DimensionKey(sku, code, identity) == <<sku, code, identity>>

Rate(termCode, effectiveTimestamp, tier, amount) ==
  LET wireKey == DimensionKey(Sku, termCode, DimensionIdentity)
  IN [ sku |-> Sku,
       term |-> "OnDemand",
       termCode |-> termCode,
       termKey |-> TermKey(Sku, termCode),
       dimensionCode |-> wireKey,
       rateCode |-> wireKey,
       dimensionKey |-> wireKey,
       dimensionIdentity |-> DimensionIdentity,
       termAttributes |-> TermAttributes,
       unit |-> "Hrs",
       beginRange |-> tier[1],
       endRange |-> tier[2],
       appliesTo |-> AppliesTo,
       currency |-> "USD",
       effectiveTimestamp |-> effectiveTimestamp,
       amount |-> amount ]

Nil ==
  [ present |-> FALSE,
    partition |-> "aws",
    region |-> RequestedRegion,
    scopeEvidence |-> "known",
    publication |-> PublicationTimestamp,
    sku |-> Sku,
    productDimensions |-> ProductDimensions(RequestedRegion),
    rates |-> {} ]

EarlyRate == Rate(EarlyTermCode, "2026-01-01T00:00:00Z", <<"0", "10">>, EarlyAmount)
LateRate == Rate(LateTermCode, "2026-02-01", <<"00", "010">>, LateAmount)

ValidFile == [Nil EXCEPT !.present = TRUE, !.rates = {EarlyRate, LateRate}]

UnmatchedRegionFile ==
  [ValidFile EXCEPT
    !.region = OtherRegion,
    !.productDimensions = ProductDimensions(OtherRegion)]

DuplicateRate(amount) ==
  Rate(DuplicateTermCode, "2026-01-01", <<"00", "Inf">>, amount)

CorruptFile ==
  [UnmatchedRegionFile EXCEPT !.rates =
    {[EarlyRate EXCEPT !.endRange = "Inf"], DuplicateRate(LateAmount)}]

IdenticalPriceDuplicateFile ==
  [ValidFile EXCEPT !.rates =
    {[EarlyRate EXCEPT !.endRange = "Inf"], DuplicateRate(EarlyAmount)}]

TouchingRate ==
  [LateRate EXCEPT !.effectiveTimestamp = "2026-01-01", !.beginRange = "010", !.endRange = "Inf"]

TouchingTierFile == [ValidFile EXCEPT !.rates = {EarlyRate, TouchingRate}]
OverlapFile ==
  [ValidFile EXCEPT !.rates = {EarlyRate, [TouchingRate EXCEPT !.beginRange = "09"]}]
CrossDateOverlapFile ==
  [ValidFile EXCEPT !.rates = {EarlyRate, [LateRate EXCEPT !.beginRange = "09", !.endRange = "Inf"]}]

MissingScopeFile == [ValidFile EXCEPT !.scopeEvidence = "missing"]
MalformedScopeFile ==
  [ValidFile EXCEPT
    !.scopeEvidence = "malformed",
    !.region = InvalidRegion,
    !.productDimensions = ProductDimensions(InvalidRegion)]

BadDateFile ==
  [ValidFile EXCEPT !.rates =
    {EarlyRate, [LateRate EXCEPT !.effectiveTimestamp = "2026-02-01T00:00:01Z"]}]
BadTierFile ==
  [ValidFile EXCEPT !.rates = {[EarlyRate EXCEPT !.beginRange = "20"]}]
BadTermKeyFile ==
  [ValidFile EXCEPT !.rates = {[EarlyRate EXCEPT !.termKey = TermKey(Sku, LateTermCode)]}]
BadDimensionKeyFile ==
  [ValidFile EXCEPT !.rates =
    {[EarlyRate EXCEPT !.dimensionKey = DimensionKey(Sku, LateTermCode, DimensionIdentity)]}]

ScopeFailures == {MissingScopeFile, MalformedScopeFile}
InvalidFiles ==
  ScopeFailures \cup {CorruptFile, IdenticalPriceDuplicateFile, OverlapFile,
    CrossDateOverlapFile, BadDateFile, BadTierFile, BadTermKeyFile, BadDimensionKeyFile}
AcceptedFiles == {ValidFile, UnmatchedRegionFile, TouchingTierFile}
Files == InvalidFiles \cup AcceptedFiles

TierBounds == {"0", "00", "09", "10", "010", "20", "Inf"}
TierBound(raw) ==
  CASE raw \in {"0", "00"} -> 0
    [] raw = "09" -> 9
    [] raw \in {"10", "010"} -> 10
    [] raw = "20" -> 20
    [] raw = "Inf" -> 21

Tier(r) == <<TierBound(r.beginRange), TierBound(r.endRange)>>
EffectiveStart(r) == EffectiveDate(r.effectiveTimestamp)

SameRateFamily(r1, r2) ==
  /\ r1.sku = r2.sku
  /\ r1.dimensionIdentity = r2.dimensionIdentity
  /\ r1.term = r2.term
  /\ r1.termAttributes = r2.termAttributes
  /\ r1.unit = r2.unit
  /\ r1.appliesTo = r2.appliesTo
  /\ r1.currency = r2.currency

SameRateGroup(r1, r2) == SameRateFamily(r1, r2) /\ Tier(r1) = Tier(r2)

TierConflict(r1, r2) ==
  LET t1 == Tier(r1)
      t2 == Tier(r2)
  IN IF t1 = t2
     THEN EffectiveStart(r1) = EffectiveStart(r2)
     ELSE t1[1] < t2[2] /\ t2[1] < t1[2]

NoRateConflicts(rates) ==
  \A r1, r2 \in rates :
    (r1 # r2 /\ SameRateFamily(r1, r2)) => ~TierConflict(r1, r2)

EffectiveEnd(rates, r) ==
  LET later == {n \in rates :
        SameRateGroup(n, r) /\ DateRank(EffectiveStart(n)) > DateRank(EffectiveStart(r))}
      dates == {EffectiveStart(n) : n \in later}
  IN IF dates = {}
     THEN "infinity"
     ELSE CHOOSE d \in dates : \A following \in dates : DateRank(d) <= DateRank(following)

Transform(f, rates, r) ==
  [ partition |-> f.partition,
    region |-> f.region,
    publication |-> f.publication,
    sourceDate |-> PublicationDate,
    productSku |-> f.sku,
    productDimensions |-> f.productDimensions,
    sku |-> r.sku,
    term |-> r.term,
    termCode |-> r.termCode,
    termKey |-> r.termKey,
    dimensionCode |-> r.dimensionCode,
    rateCode |-> r.rateCode,
    dimensionKey |-> r.dimensionKey,
    dimensionIdentity |-> r.dimensionIdentity,
    termAttributes |-> r.termAttributes,
    unit |-> r.unit,
    beginRange |-> r.beginRange,
    endRange |-> r.endRange,
    appliesTo |-> r.appliesTo,
    currency |-> r.currency,
    from |-> EffectiveStart(r),
    to |-> EffectiveEnd(rates, r),
    amountScaled |-> r.amount ]

TransformSet(f) ==
  IF f.region = RequestedRegion
  THEN {Transform(f, f.rates, r) : r \in f.rates}
  ELSE {}

RequestedSku == [sku |-> Sku, dimensions |-> ProductDimensions(RequestedRegion)]
QueryOn(date) == [sku |-> RequestedSku.sku, dimensions |-> RequestedSku.dimensions, asOf |-> date]
QueryJan == QueryOn("2026-01-15")
QueryAtCutover == QueryOn("2026-02-01")
QuerySet ==
  {QueryOn("2025-12-31"), QueryJan, QueryOn("2026-01-31"), QueryAtCutover,
   QueryOn("2026-02-15"), [QueryJan EXCEPT !.dimensions = ProductDimensions(OtherRegion)]}

HitsIn(idx, q) ==
  {e \in idx :
    /\ e.sku = q.sku
    /\ e.productDimensions = q.dimensions
    /\ DateRank(e.from) <= DateRank(q.asOf)
    /\ DateRank(q.asOf) < DateRank(e.to)}

NoObs ==
  [kind |-> "none", sku |-> "", dimensions |-> {}, asOf |-> "",
   rates |-> {}, kept |-> {}, reason |-> ""]

Resolve(q, idx) ==
  LET hits == HitsIn(idx, q)
  IN [NoObs EXCEPT !.kind = IF hits = {} THEN "unpriced" ELSE "priced",
                   !.sku = q.sku, !.dimensions = q.dimensions, !.asOf = q.asOf,
                   !.rates = hits, !.reason = IF hits = {} THEN "no-entry" ELSE ""]

AcceptedObs(newIndex) == [NoObs EXCEPT !.kind = "accepted", !.rates = newIndex]

RejectedObs(priorIndex, reason) ==
  [NoObs EXCEPT !.kind = "rejected", !.kept = priorIndex, !.reason = reason]

ValidScope(f) ==
  /\ f.partition \in Partitions
  /\ f.scopeEvidence = "known"
  /\ f.region \in ProductRegions
  /\ f.productDimensions = ProductDimensions(f.region)

ValidRate(r, f) ==
  /\ r.sku = f.sku
  /\ r.term = "OnDemand"
  /\ r.termAttributes = TermAttributes
  /\ r.unit = "Hrs"
  /\ r.appliesTo = AppliesTo
  /\ r.currency = "USD"
  /\ r.dimensionIdentity = DimensionIdentity
  /\ r.termCode \in {EarlyTermCode, LateTermCode, DuplicateTermCode}
  /\ r.termKey = TermKey(r.sku, r.termCode)
  /\ r.dimensionCode = DimensionKey(r.sku, r.termCode, r.dimensionIdentity)
  /\ r.rateCode = r.dimensionCode
  /\ r.dimensionKey = r.dimensionCode
  /\ r.amount \in Amounts
  /\ EffectiveStart(r) # "invalid"
  /\ r.beginRange \in TierBounds \ {"Inf"}
  /\ r.endRange \in TierBounds
  /\ TierBound(r.beginRange) < TierBound(r.endRange)

WellFormed(f) ==
  /\ f.present
  /\ ValidScope(f)
  /\ f.publication = PublicationTimestamp
  /\ f.sku = Sku
  /\ f.rates # {}
  /\ Cardinality(f.rates) <= MaxIndex
  /\ \A r \in f.rates : ValidRate(r, f)
  /\ NoRateConflicts(f.rates)

RateProjection(rows) ==
  {<<r.termCode, r.from, r.to, r.beginRange, r.endRange, r.amountScaled, r.unit, r.currency>> : r \in rows}

ExpectedEarly == <<EarlyTermCode, "2026-01-01", "2026-02-01", "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedLate == <<LateTermCode, "2026-02-01", "infinity", "00", "010", LateAmount, "Hrs", "USD">>
ExpectedTouching ==
  {<<EarlyTermCode, "2026-01-01", "infinity", "0", "10", EarlyAmount, "Hrs", "USD">>,
   <<LateTermCode, "2026-01-01", "infinity", "010", "Inf", LateAmount, "Hrs", "USD">>}

ExpectedRows(f) ==
  CASE f = ValidFile -> {ExpectedEarly, ExpectedLate}
    [] f = TouchingTierFile -> ExpectedTouching
    [] OTHER -> {}

ExpectedLookup(f, q) ==
  IF q.sku # Sku \/ q.dimensions # ProductDimensions(RequestedRegion) \/ q.asOf = "2025-12-31"
  THEN {}
  ELSE CASE f = TouchingTierFile -> ExpectedTouching
          [] f = ValidFile ->
               IF q.asOf \in {"2026-01-15", "2026-01-31"} THEN {ExpectedEarly} ELSE {ExpectedLate}
          [] OTHER -> {}

MatchesRows(rows, expected) ==
  /\ RateProjection(rows) = expected
  /\ Cardinality(rows) = Cardinality(expected)

PricedAs(result, q, expected) ==
  /\ result.kind = "priced"
  /\ result.sku = q.sku
  /\ result.dimensions = q.dimensions
  /\ result.asOf = q.asOf
  /\ result.reason = ""
  /\ MatchesRows(result.rates, expected)

AdvanceHappy(step, f, result) ==
  CASE f = ValidFile /\ result.kind = "accepted" /\ MatchesRows(result.rates, {ExpectedEarly, ExpectedLate}) ->
         IF step = 3 THEN 4 ELSE 1
    [] step = 1 /\ PricedAs(result, QueryJan, {ExpectedEarly}) -> 2
    [] step = 2 /\ PricedAs(result, QueryAtCutover, {ExpectedLate}) -> 3
    [] step = 4 /\ PricedAs(result, QueryJan, {ExpectedEarly}) -> 5
    [] step = 5 /\ PricedAs(result, QueryAtCutover, {ExpectedLate}) -> 6
    [] OTHER -> 0

VARIABLES src, index, published, acceptedFile, rejectedFile,
          observed, priorKind, happyStep, attempts
vars == <<src, index, published, acceptedFile, rejectedFile,
          observed, priorKind, happyStep, attempts>>

Init ==
  /\ src = Nil
  /\ index = {}
  /\ published = {}
  /\ acceptedFile = Nil
  /\ rejectedFile = Nil
  /\ observed = NoObs
  /\ priorKind = "none"
  /\ happyStep = 0
  /\ attempts = 0

Receive(f) ==
  /\ ~src.present
  /\ attempts < MaxAttempts - 1
  /\ src' = f
  /\ attempts' = attempts + 1
  /\ UNCHANGED <<index, published, acceptedFile, rejectedFile,
                 observed, priorKind, happyStep>>

Observe(f, result) ==
  /\ observed' = result
  /\ priorKind' = observed.kind
  /\ happyStep' = AdvanceHappy(happyStep, f, result)
  /\ attempts' = attempts + 1

Activate ==
  /\ WellFormed(src)
  /\ attempts < MaxAttempts
  /\ LET newIndex == TransformSet(src)
     IN /\ index' = newIndex
        /\ published' = newIndex
        /\ Observe(src, AcceptedObs(newIndex))
  /\ acceptedFile' = src
  /\ src' = Nil
  /\ UNCHANGED rejectedFile

Discard ==
  /\ src.present
  /\ ~WellFormed(src)
  /\ attempts < MaxAttempts
  /\ Observe(src, RejectedObs(index, IF ValidScope(src) THEN "malformed" ELSE "invalid-scope"))
  /\ rejectedFile' = src
  /\ src' = Nil
  /\ UNCHANGED <<index, published, acceptedFile>>

Query ==
  /\ ~src.present
  /\ attempts < MaxAttempts
  /\ \E q \in QuerySet : Observe(Nil, Resolve(q, published))
  /\ UNCHANGED <<src, index, published, acceptedFile, rejectedFile>>

Terminal ==
  /\ attempts = MaxAttempts
  /\ UNCHANGED vars

Next ==
  \/ \E f \in Files : Receive(f)
  \/ Activate
  \/ Discard
  \/ Query
  \/ Terminal

Spec == Init /\ [][Next]_vars

ResultKinds == {"none", "accepted", "rejected", "priced", "unpriced"}

TypeOK ==
  /\ src \in {Nil} \cup Files
  /\ acceptedFile \in {Nil} \cup AcceptedFiles
  /\ rejectedFile \in {Nil} \cup InvalidFiles
  /\ observed.kind \in ResultKinds
  /\ priorKind \in ResultKinds
  /\ happyStep \in 0..6
  /\ attempts \in 0..MaxAttempts
  /\ Cardinality(index) <= MaxIndex
  /\ Cardinality(published) <= MaxIndex
  /\ Cardinality(observed.rates) <= MaxIndex
  /\ Cardinality(observed.kept) <= MaxIndex

EntryMetadata(e) ==
  /\ e.partition = "aws"
  /\ e.region = RequestedRegion
  /\ e.publication = PublicationTimestamp
  /\ e.sourceDate = "2026-03-01"
  /\ e.productSku = Sku
  /\ e.productDimensions = ProductDimensions(RequestedRegion)
  /\ e.sku = Sku
  /\ e.term = "OnDemand"
  /\ e.termAttributes = TermAttributes
  /\ e.dimensionIdentity = DimensionIdentity
  /\ e.appliesTo = AppliesTo
  /\ e.termKey = TermKey(Sku, e.termCode)
  /\ e.dimensionCode = DimensionKey(Sku, e.termCode, DimensionIdentity)
  /\ e.rateCode = e.dimensionCode
  /\ e.dimensionKey = e.dimensionCode

Retention ==
  /\ index = published
  /\ MatchesRows(index, ExpectedRows(acceptedFile))
  /\ \A e \in index : EntryMetadata(e)

AcceptedSound ==
  observed.kind = "accepted" =>
    /\ acceptedFile \in AcceptedFiles
    /\ observed.rates = published
    /\ observed.reason = ""

RejectionSound ==
  observed.kind = "rejected" =>
    /\ rejectedFile \in InvalidFiles
    /\ observed.reason = IF rejectedFile \in ScopeFailures THEN "invalid-scope" ELSE "malformed"
    /\ observed.rates = {}
    /\ observed.kept = published

ObservedQuery == [sku |-> observed.sku, dimensions |-> observed.dimensions, asOf |-> observed.asOf]

LookupSound ==
  observed.kind \in {"priced", "unpriced"} =>
    LET expected == ExpectedLookup(acceptedFile, ObservedQuery)
    IN /\ ObservedQuery \in QuerySet
       /\ IF expected = {}
          THEN /\ observed.kind = "unpriced"
               /\ observed.reason = "no-entry"
               /\ observed.rates = {}
          ELSE /\ PricedAs(observed, ObservedQuery, expected)
               /\ observed.rates \subseteq published

Safety ==
  /\ TypeOK
  /\ \A f \in Files : WellFormed(f) = (f \in AcceptedFiles)
  /\ Retention
  /\ AcceptedSound
  /\ RejectionSound
  /\ LookupSound

PublicationStep ==
  /\ IF src.present /\ src' = Nil
     THEN IF WellFormed(src)
          THEN /\ acceptedFile' = src
               /\ observed'.kind = "accepted"
          ELSE /\ rejectedFile' = src
               /\ observed'.kind = "rejected"
     ELSE TRUE
  /\ (~WellFormed(src) \/ src' # Nil) => UNCHANGED <<index, published, acceptedFile>>

PublicationAtomicity == [][PublicationStep]_vars

HappyWitness == happyStep = 6

FailureWitness ==
  /\ attempts = 5
  /\ acceptedFile = ValidFile
  /\ rejectedFile = CorruptFile
  /\ priorKind = "rejected"
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})
  /\ PricedAs(observed, QueryAtCutover, {ExpectedLate})

EdgeWitness ==
  /\ attempts = 3
  /\ acceptedFile = UnmatchedRegionFile
  /\ priorKind = "accepted"
  /\ published = {}
  /\ ObservedQuery = QueryJan
  /\ observed.kind = "unpriced"
  /\ observed.reason = "no-entry"
  /\ observed.rates = {}

InvalidScopeWitness ==
  /\ attempts = 4
  /\ acceptedFile = ValidFile
  /\ rejectedFile = MalformedScopeFile
  /\ observed.kind = "rejected"
  /\ observed.reason = "invalid-scope"
  /\ observed.rates = {}
  /\ observed.kept = published
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedInvalidScope == ~InvalidScopeWitness
====
