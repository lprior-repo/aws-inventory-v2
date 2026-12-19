---- MODULE AssessmentAirate ----
EXTENDS Integers, FiniteSets, Sequences

CONSTANT Mode

Modes == {"happy", "failure", "edge"}
ASSUME Mode \in Modes

RequestedRegion == "us-east-1"
OtherRegion == "us-east-2"
Sku == "PMC9N5C923BP22G8"
EarlyTermCode == "JRTCKXETXF"
LateTermCode == "6QCMYABX3D"
UpperTermCode == "HU7G6KETJZ"
SecondSku == "ZQVCC2M69R4S79XS"
EarlyAmount == 960000000
SecondSkuAmount == 960000000
LateAmount == 1040000000
UpperAmount == 2000000000
PublicationDate == "2026-03-01"
PublicationTimestamp == "2026-03-01T12:30:45Z"
EarlyDimensionCode == "PMC9N5C923BP22G8.JRTCKXETXF.SharedRate"
LateDimensionCode == "PMC9N5C923BP22G8.6QCMYABX3D.SharedRate"
UpperDimensionCode == "PMC9N5C923BP22G8.HU7G6KETJZ.SharedRate"
SecondDimensionCode == "ZQVCC2M69R4S79XS.JRTCKXETXF.SharedRate"
NoEffectiveEnd == "no-effective-end"
UnboundedTier == -1
EarlyDate == "2026-01-01T00:00:00Z"
BaseDate == "2026-01-15T00:00:00Z"
BeforeCutover == "2026-02-01T11:59:59Z"
Cutover == "2026-02-01T12:00:00Z"
AfterCutover == "2026-02-01T12:00:01Z"
DateLabels == {EarlyDate, BaseDate, BeforeCutover, Cutover, AfterCutover}

ProductDimensions(region) ==
  <<<<"location", "US East (N. Virginia)">>,
    <<"regionCode", region>>,
    <<"servicecode", "AWSLambda">>>>

RequestedDimensions == ProductDimensions(RequestedRegion)
ForeignDimensions == ProductDimensions(OtherRegion)
ReorderedDimensions ==
  <<<<"regionCode", RequestedRegion>>,
    <<"location", "US East (N. Virginia)">>,
    <<"servicecode", "AWSLambda">>>>
CandidateSet == {Sku, SecondSku}

RateRow(region, sku, dimensions, termCode, dimensionCode, effectiveStartRank,
        effectiveEndRank, effectiveStart, effectiveEnd, beginRange, endRange, amount) ==
  [ source |-> [partition |-> "aws",
                region |-> region,
                sourceDate |-> PublicationDate,
                publicationTimestamp |-> PublicationTimestamp],
    offer |-> [sku |-> sku, productDimensions |-> dimensions],
    rate |-> [termType |-> "OnDemand",
             offerTermCode |-> termCode,
             dimensionCode |-> dimensionCode,
             unit |-> "Requests",
             beginRange |-> beginRange,
             endRange |-> endRange,
             effectiveStartRank |-> effectiveStartRank,
             effectiveEndRank |-> effectiveEndRank,
             effectiveStart |-> effectiveStart,
             effectiveEnd |-> effectiveEnd,
             currency |-> "USD",
             amount |-> amount] ]

LocalEarly ==
  RateRow(RequestedRegion, Sku, RequestedDimensions,
    EarlyTermCode, EarlyDimensionCode, 0, 3, EarlyDate, Cutover, 0, 10, EarlyAmount)
SecondLocalEarly ==
  RateRow(RequestedRegion, SecondSku, RequestedDimensions,
    EarlyTermCode, SecondDimensionCode, 0, 3, EarlyDate, Cutover, 0, 10, SecondSkuAmount)
LocalLate ==
  RateRow(RequestedRegion, Sku, RequestedDimensions,
    LateTermCode, LateDimensionCode, 3, 5, Cutover, NoEffectiveEnd, 0, 10, LateAmount)
UpperEarly ==
  RateRow(RequestedRegion, Sku, RequestedDimensions,
    UpperTermCode, UpperDimensionCode, 0, 3, EarlyDate, Cutover, 10, UnboundedTier, UpperAmount)

TierLowerBoundary == LocalEarly
TierUpperBoundary == UpperEarly
ForeignEarly ==
  RateRow(OtherRegion, Sku, ForeignDimensions,
    EarlyTermCode, EarlyDimensionCode, 0, 3, EarlyDate, Cutover, 0, 10, 880000000)
PriceIndexRegion == RequestedRegion
IndexRates == {LocalEarly, LocalLate, UpperEarly, SecondLocalEarly}
CatalogRates == IndexRates \cup {ForeignEarly}

DateRank(date) ==
  CASE date = EarlyDate -> 0
    [] date = BaseDate -> 1
    [] date = BeforeCutover -> 2
    [] date = Cutover -> 3
    [] date = AfterCutover -> 4
    [] OTHER -> 5

RequestDomain ==
  [ partition: {"aws"},
    region: {RequestedRegion, OtherRegion},
    sku: {Sku, SecondSku},
     dimensions: {RequestedDimensions, ReorderedDimensions,
                  ForeignDimensions},
    termType: {"OnDemand"},
    dimensionCode: {EarlyDimensionCode, LateDimensionCode, UpperDimensionCode},
    date: DateLabels,
    tier: 0..10,
    currency: {"USD"} ]

BaseRequest ==
  [ partition |-> "aws",
    region |-> RequestedRegion,
    sku |-> Sku,
    dimensions |-> RequestedDimensions,
    termType |-> "OnDemand",
    dimensionCode |-> EarlyDimensionCode,
    date |-> BaseDate,
    tier |-> 9,
    currency |-> "USD" ]

AmbiguousSkuRequest == BaseRequest

ReorderedRequest ==
  [BaseRequest EXCEPT !.dimensions = ReorderedDimensions]
ForeignRequest ==
  [BaseRequest EXCEPT !.region = OtherRegion, !.dimensions = ForeignDimensions]
LateRequest ==
  [BaseRequest EXCEPT !.date = Cutover, !.dimensionCode = LateDimensionCode]
UpperRequest ==
  [BaseRequest EXCEPT !.tier = 10, !.dimensionCode = UpperDimensionCode]

RequestAt(tier, date) ==
  [BaseRequest EXCEPT !.tier = tier, !.date = date]

IndexLookup(request) ==
  IF request.partition = "aws" /\ request.region = PriceIndexRegion
  THEN IndexRates
  ELSE {}

SkuExists(request) ==
  \E row \in IndexLookup(request) : row.offer.sku = request.sku

DimensionSet(dimensions) ==
  {dimensions[index] : index \in 1..Len(dimensions)}

DimensionsMatch(requested, indexed) ==
  /\ Len(requested) = Len(indexed)
  /\ Cardinality(DimensionSet(requested)) = Len(requested)
  /\ DimensionSet(requested) = DimensionSet(indexed)

OfferExists(request) ==
  \E row \in IndexLookup(request) :
    /\ row.offer.sku = request.sku
    /\ DimensionsMatch(request.dimensions, row.offer.productDimensions)

TierMatches(row, request) ==
  request.tier >= row.rate.beginRange /\
    (row.rate.endRange = UnboundedTier \/ request.tier < row.rate.endRange)

DateMatches(row, request) ==
  DateRank(request.date) >= row.rate.effectiveStartRank /\
  DateRank(request.date) < row.rate.effectiveEndRank

RateMatches(row, request) ==
  /\ row.rate.termType = request.termType
  /\ row.rate.dimensionCode = request.dimensionCode
  /\ DateMatches(row, request)
  /\ TierMatches(row, request)
  /\ row.rate.currency = request.currency

CandidateRates(request) ==
  {row \in IndexLookup(request) :
    /\ row.offer.sku = request.sku
    /\ DimensionsMatch(request.dimensions, row.offer.productDimensions)
    /\ RateMatches(row, request)}

ItemRateMatches(row, request) ==
  RateMatches(
    row,
    [request EXCEPT !.sku = row.offer.sku,
      !.dimensionCode = IF row.offer.sku = Sku THEN EarlyDimensionCode ELSE SecondDimensionCode]
  )

ItemCandidateRates(request, candidates) ==
  {row \in IndexLookup(request) :
    /\ row.offer.sku \in candidates
    /\ DimensionsMatch(request.dimensions, row.offer.productDimensions)
    /\ ItemRateMatches(row, request)}

ItemResolveStatus(request, candidates) ==
  IF request.partition # "aws" \/ request.region # PriceIndexRegion
  THEN "region-mismatch"
  ELSE IF Cardinality(ItemCandidateRates(request, candidates)) = 0
       THEN "unpriced"
       ELSE IF Cardinality(ItemCandidateRates(request, candidates)) > 1
            THEN "ambiguous"
            ELSE "priced"

ExactRates(request) == CandidateRates(request)
ResolveStatus(request) ==
  IF request.partition # "aws" \/ request.region # PriceIndexRegion
  THEN "region-mismatch"
  ELSE IF ~OfferExists(request) \/ Cardinality(CandidateRates(request)) = 0
       THEN "unpriced"
       ELSE IF Cardinality(CandidateRates(request)) > 1
            THEN "ambiguous"
            ELSE "priced"

InitialRequestOK(request) ==
  /\ request = BaseRequest
  /\ request.dimensions = RequestedDimensions
  /\ request.dimensionCode = EarlyDimensionCode
  /\ request.date = BaseDate
  /\ request.tier = 9

TierBoundaryExamples ==
  /\ TierMatches(TierLowerBoundary, RequestAt(0, BaseDate))
  /\ TierMatches(TierLowerBoundary, RequestAt(9, BaseDate))
  /\ ~TierMatches(TierLowerBoundary, RequestAt(10, BaseDate))
  /\ ~TierMatches(TierLowerBoundary, RequestAt(-1, BaseDate))
  /\ TierMatches(TierUpperBoundary, UpperRequest)
  /\ ~TierMatches(TierUpperBoundary, RequestAt(9, BaseDate))

DateBoundaryExamples ==
  /\ DateMatches(LocalEarly, RequestAt(5, EarlyDate))
  /\ DateMatches(LocalEarly, RequestAt(5, BaseDate))
  /\ DateMatches(LocalEarly, RequestAt(5, BeforeCutover))
  /\ ~DateMatches(LocalEarly, RequestAt(5, Cutover))
  /\ DateMatches(LocalLate, RequestAt(5, Cutover))
  /\ DateMatches(LocalLate, RequestAt(5, AfterCutover))

VARIABLES phase, request, itemCandidates, publishedRequest, result, firstResult, published,
          outcome, priorSuccess
vars == <<phase, request, itemCandidates, publishedRequest, result, firstResult, published,
          outcome, priorSuccess>>

NoResult == [absentResult |-> TRUE]
NoRequest == [absentRequest |-> TRUE]

Init ==
  /\ phase = "initial"
  /\ request = BaseRequest
  /\ itemCandidates = {Sku}
  /\ publishedRequest = NoRequest
  /\ result = NoResult
  /\ firstResult = NoResult
  /\ published = FALSE
  /\ outcome = "pending"
  /\ priorSuccess = FALSE

ResolveInitial ==
  /\ phase = "initial"
  /\ InitialRequestOK(request)
  /\ Cardinality(ExactRates(request)) = 1
  /\ LET selected == CHOOSE row \in ExactRates(request) : TRUE
     IN /\ phase' = IF Mode = "happy" THEN "done" ELSE "first-priced"
        /\ result' = selected
        /\ firstResult' = selected
  /\ publishedRequest' = request
  /\ published' = TRUE
  /\ outcome' = "priced"
  /\ priorSuccess' = TRUE
  /\ UNCHANGED <<request, itemCandidates>>

SelectAmbiguousCandidates ==
  /\ Mode = "failure"
  /\ phase = "first-priced"
  /\ priorSuccess
  /\ result = firstResult
  /\ request' = AmbiguousSkuRequest
  /\ itemCandidates' = CandidateSet
  /\ phase' = "ambiguous-pending"
  /\ publishedRequest' = NoRequest
  /\ result' = NoResult
  /\ published' = FALSE
  /\ outcome' = "pending"
  /\ UNCHANGED <<firstResult, priorSuccess>>

RejectAmbiguousCandidates ==
  /\ Mode = "failure"
  /\ phase = "ambiguous-pending"
  /\ request = AmbiguousSkuRequest
  /\ itemCandidates = CandidateSet
  /\ ItemCandidateRates(request, itemCandidates) = {LocalEarly, SecondLocalEarly}
  /\ ItemResolveStatus(request, itemCandidates) = "ambiguous"
  /\ phase' = "done"
  /\ publishedRequest' = NoRequest
  /\ result' = NoResult
  /\ published' = FALSE
  /\ outcome' = "unpriced"
  /\ UNCHANGED <<request, itemCandidates, firstResult, priorSuccess>>

ChangeEffectiveDate ==
  /\ Mode = "edge"
  /\ phase = "first-priced"
  /\ result = LocalEarly
  /\ request' = LateRequest
  /\ phase' = "date-changed"
  /\ publishedRequest' = NoRequest
  /\ result' = NoResult
  /\ published' = FALSE
  /\ outcome' = "pending"
  /\ UNCHANGED <<itemCandidates, firstResult, priorSuccess>>

ResolveChangedDate ==
  /\ Mode = "edge"
  /\ phase = "date-changed"
  /\ request.date = Cutover
  /\ request.dimensionCode = LateDimensionCode
  /\ Cardinality(ExactRates(request)) = 1
  /\ LET selected == CHOOSE row \in ExactRates(request) : TRUE
     IN /\ phase' = "done"
        /\ result' = selected
  /\ publishedRequest' = request
  /\ published' = TRUE
  /\ outcome' = "priced"
  /\ UNCHANGED <<request, itemCandidates, firstResult, priorSuccess>>

Idle ==
  /\ phase = "done"
  /\ UNCHANGED vars

Next == ResolveInitial \/ SelectAmbiguousCandidates \/ RejectAmbiguousCandidates \/
        ChangeEffectiveDate \/ ResolveChangedDate \/ Idle

Spec == Init /\ [][Next]_vars

PositiveSpec == Init /\ [][Next]_vars /\ WF_vars(ResolveInitial)

TypeOK ==
  /\ Mode \in Modes
  /\ phase \in {"initial", "first-priced", "ambiguous-pending", "date-changed", "done"}
  /\ request \in RequestDomain
  /\ itemCandidates \in SUBSET {Sku, SecondSku}
  /\ publishedRequest \in RequestDomain \cup {NoRequest}
  /\ result \in CatalogRates \cup {NoResult}
  /\ firstResult \in IndexRates \cup {NoResult}
  /\ published \in BOOLEAN
  /\ outcome \in {"pending", "priced", "unpriced"}
  /\ priorSuccess \in BOOLEAN

PublishedResultIsUniqueExact ==
  published =>
    /\ outcome = "priced"
    /\ publishedRequest \in RequestDomain
    /\ result \in ExactRates(publishedRequest)
    /\ Cardinality(ExactRates(publishedRequest)) = 1

PublicationMatchesRequestedRegion ==
  published =>
    /\ result \in IndexRates
    /\ result.source.region = publishedRequest.region
    /\ result.source.region = PriceIndexRegion
    /\ result.source.partition = publishedRequest.partition

PublishedFieldsRetainSource ==
  published =>
    /\ result.source.sourceDate = PublicationDate
    /\ result.source.publicationTimestamp = PublicationTimestamp
    /\ result.rate.amount \in {EarlyAmount, SecondSkuAmount, LateAmount, UpperAmount}
    /\ result.rate.currency = publishedRequest.currency
    /\ result.rate.unit = "Requests"

PublicationStatusCoherent ==
  /\ (published <=> result # NoResult)
  /\ (published <=> outcome = "priced")
  /\ (published <=> publishedRequest \in RequestDomain)

UnpricedRequestHasNoPartialPublication ==
  outcome = "unpriced" =>
    /\ ~published
    /\ result = NoResult
    /\ publishedRequest = NoRequest

PendingRequestHasNoStaleResult ==
  phase \in {"ambiguous-pending", "date-changed"} =>
    /\ priorSuccess
    /\ ~published
    /\ result = NoResult
    /\ publishedRequest = NoRequest

PriorAcceptedResultIsRetained ==
  priorSuccess => firstResult = LocalEarly

NoRegionalFallback ==
  /\ IndexRates # {}
  /\ ForeignEarly \in CatalogRates
  /\ ForeignEarly \notin IndexRates
  /\ CandidateRates(BaseRequest) = {LocalEarly}
  /\ ResolveStatus(BaseRequest) = "priced"
  /\ CandidateRates(ReorderedRequest) = {LocalEarly}
  /\ ResolveStatus(ReorderedRequest) = "priced"
  /\ ItemCandidateRates(AmbiguousSkuRequest, CandidateSet) = {LocalEarly, SecondLocalEarly}
  /\ ItemResolveStatus(AmbiguousSkuRequest, CandidateSet) = "ambiguous"
  /\ CandidateRates(BaseRequest) = {LocalEarly}
  /\ ResolveStatus(BaseRequest) = "priced"
  /\ CandidateRates(ForeignRequest) = {}
  /\ ResolveStatus(ForeignRequest) = "region-mismatch"
  /\ CandidateRates(UpperRequest) = {UpperEarly}
  /\ CandidateRates(LateRequest) = {LocalLate}
  /\ TierBoundaryExamples
  /\ DateBoundaryExamples
  /\ \A query \in RequestDomain :
       query.region # PriceIndexRegion =>
         /\ IndexLookup(query) = {}
         /\ CandidateRates(query) = {}

ReachedHappy ==
  /\ Mode = "happy"
  /\ phase = "done"
  /\ published
  /\ outcome = "priced"
  /\ request = BaseRequest
  /\ publishedRequest = BaseRequest
  /\ result = LocalEarly
  /\ ResolveStatus(publishedRequest) = "priced"
  /\ result.source.region = RequestedRegion
  /\ result.source.partition = "aws"
  /\ result.source.sourceDate = PublicationDate
  /\ result.source.publicationTimestamp = PublicationTimestamp
  /\ result.offer.sku = Sku
  /\ result.offer.productDimensions = RequestedDimensions
  /\ result.rate.termType = "OnDemand"
  /\ result.rate.offerTermCode = EarlyTermCode
  /\ result.rate.dimensionCode = EarlyDimensionCode
  /\ result.rate.effectiveStart = EarlyDate
  /\ result.rate.effectiveEnd = Cutover
  /\ result.rate.beginRange = 0
  /\ result.rate.endRange = 10
  /\ result.rate.amount = EarlyAmount
  /\ result.rate.currency = "USD"
  /\ result.rate.unit = "Requests"

ReachedFailure ==
  /\ Mode = "failure"
  /\ phase = "done"
  /\ outcome = "unpriced"
  /\ priorSuccess
  /\ firstResult = LocalEarly
  /\ request = AmbiguousSkuRequest
  /\ itemCandidates = CandidateSet
  /\ ItemResolveStatus(request, itemCandidates) = "ambiguous"
  /\ ItemCandidateRates(request, itemCandidates) = {LocalEarly, SecondLocalEarly}
  /\ publishedRequest = NoRequest
  /\ ~published
  /\ result = NoResult

ReachedPositive == ReachedHappy
PositiveEventually == <>ReachedPositive

ReachedEdge ==
  /\ Mode = "edge"
  /\ phase = "done"
  /\ published
  /\ outcome = "priced"
  /\ priorSuccess
  /\ firstResult = LocalEarly
  /\ request = LateRequest
  /\ publishedRequest = request
  /\ ResolveStatus(request) = "priced"
  /\ result = LocalLate
  /\ result.source.region = RequestedRegion
  /\ result.offer.sku = Sku
  /\ result.offer.productDimensions = RequestedDimensions
  /\ result.rate.termType = "OnDemand"
  /\ result.rate.offerTermCode = LateTermCode
  /\ result.rate.dimensionCode = LateDimensionCode
  /\ result.rate.effectiveStart = Cutover
  /\ result.rate.effectiveEnd = NoEffectiveEnd
  /\ result.rate.effectiveStartRank = DateRank(request.date)
  /\ result.rate.beginRange = 0
  /\ result.rate.endRange = 10
  /\ result.rate.amount = LateAmount
  /\ result.rate.currency = "USD"
  /\ result.rate.unit = "Requests"
  /\ ResolveStatus([LateRequest EXCEPT !.date = BeforeCutover]) = "unpriced"
  /\ CandidateRates([LateRequest EXCEPT !.date = BeforeCutover]) = {}
  /\ CandidateRates(LateRequest) = {LocalLate}
  /\ result.source.sourceDate = PublicationDate
  /\ result.source.publicationTimestamp = PublicationTimestamp

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
