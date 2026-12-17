---- MODULE AssessmentAii02 ----
EXTENDS Naturals, Sequences, FiniteSets

VARIABLES latest, coverage, published, history, capability

vars == <<latest, coverage, published, history, capability>>

Regions == {"us-east-1", "eu-west-1"}
Statuses == {"complete", "failed", "unobserved"}
Requests == {"ok", "error", "none"}
Pagination == {"exhausted", "more", "unknown"}
StackNames == {"api", "worker", "partial", "west-api"}
MaxHistory == 4
StackRegion == [s \in StackNames |-> IF s = "west-api" THEN "eu-west-1" ELSE "us-east-1"]
StacksFor(r) == {s \in StackNames : StackRegion[s] = r}
Capabilities == {"supported", "unsupported"}

NoRequest(r) == [
  region |-> r,
  request |-> "none",
  stacks |-> {},
  pagination |-> "unknown"
]

SuccessA == [
  region |-> "us-east-1",
  request |-> "ok",
  stacks |-> {"api", "worker"},
  pagination |-> "exhausted"
]

SuccessWest == [
  region |-> "eu-west-1",
  request |-> "ok",
  stacks |-> {"west-api"},
  pagination |-> "exhausted"
]

Truncated == [
  region |-> "us-east-1",
  request |-> "ok",
  stacks |-> {"partial"},
  pagination |-> "more"
]

MissingPagination == [
  region |-> "us-east-1",
  request |-> "ok",
  stacks |-> {"partial"},
  pagination |-> "unknown"
]

EmptyUnknown == [
  region |-> "us-east-1",
  request |-> "ok",
  stacks |-> {},
  pagination |-> "unknown"
]

EmptyExhausted == [
  region |-> "us-east-1",
  request |-> "ok",
  stacks |-> {},
  pagination |-> "exhausted"
]

FailedRequest == [
  region |-> "us-east-1",
  request |-> "error",
  stacks |-> {},
  pagination |-> "unknown"
]

NoEvidence == NoRequest("us-east-1")
NoEvidenceWest == NoRequest("eu-west-1")

Inputs == {
  SuccessA,
  SuccessWest,
  Truncated,
  MissingPagination,
  EmptyUnknown,
  EmptyExhausted,
  FailedRequest,
  NoEvidence,
  NoEvidenceWest
}

Evidence == {
  e \in [
    region : Regions,
    request : Requests,
    stacks : SUBSET StackNames,
    pagination : Pagination
  ] : e.stacks \subseteq StacksFor(e.region)
}

AllNoEvidence == [r \in Regions |-> NoRequest(r)]
AllUnobserved == [r \in Regions |-> "unobserved"]
AllEmpty == [r \in Regions |-> {}]

ClassifySummary(e, pages, records) ==
  IF e.request = "none" THEN "unobserved"
  ELSE IF e.request = "error" THEN "failed"
  ELSE IF pages = 0 \/ pages > 10000 \/ records > 100000 \/ records > pages * 18724 THEN "failed"
  ELSE IF e.pagination = "exhausted" THEN "complete"
  ELSE "failed"

Classify(e) == ClassifySummary(e, 1, Cardinality(e.stacks))

SummaryBounds ==
  \A n \in {0, 1, 5, 6, 9999, 10000, 10001}, m \in {0, 18724, 18725, 99999, 100000, 100001} :
    (ClassifySummary(SuccessA, n, m) = "complete") =
       (n \in 1..10000 /\ m \in 0..100000 /\ m <= n * 18724)

CompleteClassificationExact ==
  \A e \in Evidence :
    (Classify(e) = "complete") =
      (e.request = "ok" /\ e.pagination = "exhausted")

FailedClassificationExact ==
  \A e \in Evidence :
    (Classify(e) = "failed") =
      (e.request = "error" \/
       (e.request = "ok" /\ e.pagination # "exhausted"))

UnobservedClassificationExact ==
  \A e \in Evidence :
    (Classify(e) = "unobserved") = (e.request = "none")

PublishedFor(e) ==
  IF Classify(e) = "complete" THEN e.stacks ELSE {}

Record(e) == [
  evidence |-> e,
  outcome |-> Classify(e),
  publication |-> PublishedFor(e)
]

RecordType == [
  evidence : Inputs,
  outcome : Statuses,
  publication : SUBSET StackNames
]

Observe(e) ==
  /\ capability = "supported"
  /\ e \in Inputs
  /\ Len(history) < MaxHistory
  /\ latest' = [r \in Regions |-> IF r = e.region THEN e ELSE latest[r]]
  /\ coverage' = [r \in Regions |-> IF r = e.region THEN Classify(e) ELSE coverage[r]]
  /\ published' = [r \in Regions |-> IF r = e.region THEN PublishedFor(e) ELSE published[r]]
  /\ history' = Append(history, Record(e))
  /\ UNCHANGED capability

CallerWithdrawsGlobalCapability ==
  /\ capability = "supported"
  /\ capability' = "unsupported"
  /\ latest' = AllNoEvidence
  /\ coverage' = AllUnobserved
  /\ published' = AllEmpty
  /\ UNCHANGED history

Stop ==
  /\ (capability = "unsupported" \/ Len(history) = MaxHistory)
  /\ UNCHANGED vars

Init ==
  /\ latest = AllNoEvidence
  /\ coverage = AllUnobserved
  /\ published = AllEmpty
  /\ history = <<>>
  /\ capability = "supported"

Next == (\E e \in Inputs : Observe(e)) \/ CallerWithdrawsGlobalCapability \/ Stop

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ latest \in [Regions -> Evidence]
  /\ coverage \in [Regions -> Statuses]
  /\ published \in [Regions -> SUBSET StackNames]
  /\ capability \in Capabilities
  /\ history \in Seq(RecordType)
  /\ Len(history) <= MaxHistory

SnapshotCoherent ==
  /\ coverage = [r \in Regions |-> Classify(latest[r])]
  /\ published = [r \in Regions |-> PublishedFor(latest[r])]

InputRegionConsistent ==
  \A e \in Inputs : e.stacks \subseteq StacksFor(e.region)

LatestRegionConsistent ==
  \A r \in Regions :
    /\ latest[r].region = r
    /\ latest[r].stacks \subseteq StacksFor(r)

NoPartialPublication ==
  \A r \in Regions : coverage[r] = "complete" \/ published[r] = {}

PublishedRegionConsistent ==
  \A r \in Regions : published[r] \subseteq StacksFor(r)

GlobalUnsupportedClears ==
  capability = "unsupported" =>
    /\ latest = AllNoEvidence
    /\ coverage = AllUnobserved
    /\ published = AllEmpty

HistoryConsistent ==
  \A i \in 1..Len(history) :
    /\ history[i].outcome = Classify(history[i].evidence)
    /\ history[i].publication = PublishedFor(history[i].evidence)

FailureClearsPriorPublication ==
  \A i \in 1..(Len(history) - 1) :
    ((history[i].outcome = "complete")
      /\ (history[i + 1].evidence.region = history[i].evidence.region)
      /\ (history[i + 1].outcome # "complete"))
      => history[i + 1].publication = {}

ResourceBound == Len(history) <= MaxHistory

LimitBlocksObservation ==
  Len(history) = MaxHistory => ~ENABLED (\E e \in Inputs : Observe(e))

UnsupportedBlocksObservation ==
  capability = "unsupported" => ~ENABLED (\E e \in Inputs : Observe(e))

Safety ==
  /\ TypeOK
  /\ SummaryBounds
  /\ CompleteClassificationExact
  /\ FailedClassificationExact
  /\ UnobservedClassificationExact
  /\ SnapshotCoherent
  /\ InputRegionConsistent
  /\ LatestRegionConsistent
  /\ NoPartialPublication
  /\ PublishedRegionConsistent
  /\ GlobalUnsupportedClears
  /\ HistoryConsistent
  /\ FailureClearsPriorPublication
  /\ ResourceBound
  /\ LimitBlocksObservation
  /\ UnsupportedBlocksObservation

HappyExact ==
  /\ history = <<Record(SuccessA), Record(SuccessA)>>
  /\ coverage[SuccessA.region] = "complete"
  /\ published[SuccessA.region] = SuccessA.stacks

FailureExact ==
  /\ history = <<Record(SuccessA), Record(FailedRequest)>>
  /\ coverage[FailedRequest.region] = "failed"
  /\ published[FailedRequest.region] = {}

TruncatedExact ==
  /\ history = <<Record(SuccessA), Record(Truncated)>>
  /\ coverage[Truncated.region] = "failed"
  /\ published[Truncated.region] = {}

MissingPaginationExact ==
  /\ history = <<Record(SuccessA), Record(MissingPagination)>>
  /\ coverage[MissingPagination.region] = "failed"
  /\ published[MissingPagination.region] = {}

EmptyUnknownExact ==
  /\ history = <<Record(SuccessA), Record(EmptyUnknown)>>
  /\ coverage[EmptyUnknown.region] = "failed"
  /\ published[EmptyUnknown.region] = {}

EmptyExhaustedExact ==
  /\ history = <<Record(SuccessA), Record(EmptyExhausted)>>
  /\ coverage[EmptyExhausted.region] = "complete"
  /\ published[EmptyExhausted.region] = {}

ImmediateFailureExact ==
  /\ history = <<Record(FailedRequest)>>
  /\ coverage[FailedRequest.region] = "failed"
  /\ published[FailedRequest.region] = {}

EdgeExact ==
  /\ history = <<Record(NoEvidence)>>
  /\ coverage[NoEvidence.region] = "unobserved"
  /\ published[NoEvidence.region] = {}

ScopeIsolationExact ==
  /\ history = <<Record(SuccessA), Record(SuccessWest), Record(FailedRequest)>>
  /\ coverage[FailedRequest.region] = "failed"
  /\ published[FailedRequest.region] = {}
  /\ coverage[SuccessWest.region] = "complete"
  /\ published[SuccessWest.region] = SuccessWest.stacks

GlobalUnsupportedExact ==
  /\ history = <<Record(SuccessA), Record(SuccessWest)>>
  /\ capability = "unsupported"
  /\ latest = AllNoEvidence
  /\ coverage = AllUnobserved
  /\ published = AllEmpty

LimitExact ==
  /\ Len(history) = MaxHistory
  /\ history = <<Record(SuccessA), Record(FailedRequest), Record(NoEvidence), Record(SuccessWest)>>

NotReachedHappy == ~HappyExact
NotReachedFailure == ~FailureExact
NotReachedTruncated == ~TruncatedExact
NotReachedMissingPagination == ~MissingPaginationExact
NotReachedEmptyUnknown == ~EmptyUnknownExact
NotReachedEmptyExhausted == ~EmptyExhaustedExact
NotReachedImmediateFailure == ~ImmediateFailureExact
NotReachedEdge == ~EdgeExact
NotReachedScopeIsolation == ~ScopeIsolationExact
NotReachedGlobalUnsupported == ~GlobalUnsupportedExact
NotReachedLimit == ~LimitExact
====
