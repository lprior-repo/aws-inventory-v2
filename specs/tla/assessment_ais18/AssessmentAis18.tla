---- MODULE AssessmentAis18 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences, TLC

CONSTANTS Scenario, Trace
Scenarios == {"happy", "failure", "edge", "partial", "recovery", "absence",
             "order", "identity-conflict", "reset", "absence-after-success", "bound"}
TraceModes == {"full", "happy", "failure", "edge", "hidden-duplicate",
               "partial", "recovery", "absence", "omitted-target",
               "omitted-target-after-success", "order", "identity-conflict", "reset",
               "absence-after-success", "bound"}
ASSUME Scenario \in Scenarios
ASSUME Trace \in TraceModes

JobSet(choice) ==
    CASE choice \in {"happy", "absence"} -> {"late"}
      [] choice \in {"failure", "edge", "partial"} -> {"late", "ambiguous"}
      [] choice \in {"order", "identity-conflict", "reset", "absence-after-success", "bound"} -> {"late"}
      [] choice = "recovery" -> {"recovery"}

ResourceIds == {"late-version", "late-bare", "late-alias", "late-other-version",
                "late-other-account", "late-other-region", "late-other-kind",
                "late-invalid-extra", "late-invalid-empty-qualifier", "late-invalid-empty-name",
                "late-other-invalid-account", "late-other-invalid-region",
                "ambiguous-one", "ambiguous-two", "recovery-version"}
MAX_RESOURCE_COUNT == 16384
MAX_REFERENCES == 256
MAX_MODEL_RESOURCE_COUNT == Cardinality(ResourceIds)


SourcePosition(id) ==
    CASE id = "late-version" -> 0
      [] id = "late-bare" -> 1
      [] id = "late-alias" -> 2
      [] id = "late-other-version" -> 3
      [] id = "late-other-account" -> 4
      [] id = "late-other-region" -> 5
      [] id = "late-other-kind" -> 6
      [] id = "late-invalid-extra" -> 7
      [] id = "late-invalid-empty-qualifier" -> 8
      [] id = "late-invalid-empty-name" -> 9
      [] id = "late-other-invalid-account" -> 10
      [] id = "late-other-invalid-region" -> 11
      [] id = "ambiguous-one" -> 12
      [] id = "ambiguous-two" -> 13
      [] id = "recovery-version" -> 14

CandidateRecord(position, id) ==
    [sourcePosition |-> position, endpoint |-> id]
LastSourcePosition(records) ==
    IF Len(records) = 0 THEN -1 ELSE records[Len(records)].sourcePosition



ValidCandidateSequence(records) ==
    \A left, right \in 1..Len(records) :
        left < right => records[left].sourcePosition < records[right].sourcePosition

CandidateSequenceHasConflict(records) ==
    \E left, right \in 1..Len(records) :
        left < right
        /\ records[left].sourcePosition = records[right].sourcePosition
        /\ records[left].endpoint # records[right].endpoint

CandidateSequenceOutOfOrder(records) ==
    \E left, right \in 1..Len(records) :
        left < right
        /\ records[left].sourcePosition > records[right].sourcePosition

LateResourceIds == {"late-version", "late-bare", "late-alias", "late-other-version",
                    "late-other-account", "late-other-region", "late-other-kind",
                    "late-invalid-extra", "late-invalid-empty-qualifier", "late-invalid-empty-name",
                    "late-other-invalid-account", "late-other-invalid-region"}
AmbiguousResourceIds == {"ambiguous-one", "ambiguous-two"}
NoTarget == "no-target"
NoIdentity == [valid |-> FALSE]
NoFamily == <<>>
ScopeStates == {"open", "complete", "resolved"}
ResultStates == {"pending", "unresolved", "ambiguous", "resolved"}
MaxAttempts == 4

Digits == {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9"}
Lowercase == {"a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
              "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z"}
Uppercase == {"A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
              "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"}
LambdaNameCharacters == Digits \cup Lowercase \cup Uppercase \cup {"-", "_"}
LambdaRegions == {"us-east-1", "us-west-2"}

Slice(text, first, last) ==
    IF first <= last THEN SubSeq(text, first, last) ELSE ""

ValidDecimal(text) ==
    Len(text) > 0
    /\ \A index \in 1..Len(text) : SubSeq(text, index, index) \in Digits
ValidLambdaName(text) ==
    Len(text) > 0
    /\ Len(text) <= 64
    /\ \A index \in 1..Len(text) : SubSeq(text, index, index) \in LambdaNameCharacters

ValidFunctionQualifier(text) ==
    text = "$LATEST"
    \/ (Len(text) > 0
        /\ \A index \in 1..Len(text) : SubSeq(text, index, index) \in LambdaNameCharacters)

ValidAccount(text) == Len(text) = 12 /\ ValidDecimal(text)

RequestedAccount(job) ==
    IF job = "late-other-account" THEN "222222222222" ELSE "111111111111"
RequestedRegion(job) == "us-east-1"

ResourceAccount(id) ==
    IF id \in {"late-other-account", "late-other-invalid-account"}
    THEN "222222222222" ELSE "111111111111"
ResourceRegion(id) ==
    IF id \in {"late-other-region", "late-other-invalid-region"}
    THEN "us-west-2" ELSE "us-east-1"

RegionEnds(arn) ==
    {index \in 17..Len(arn) :
        SubSeq(arn, index, index) = ":"
        /\ Slice(arn, 16, index - 1) \in LambdaRegions}

KindEnds(arn, accountEnd) ==
    {index \in (accountEnd + 2)..Len(arn) :
        SubSeq(arn, index, index) = ":"
        /\ Slice(arn, accountEnd + 1, index - 1) \in {"function", "layer"}}

NameEnds(arn, kindEnd) ==
    {index \in (kindEnd + 2)..Len(arn) : SubSeq(arn, index, index) = ":"}

ParsedLambdaArn(arn, expectedAccount, expectedRegion) ==
    IF SubSeq(arn, 1, 15) # "arn:aws:lambda:"
    THEN NoIdentity
    ELSE
        LET regionEnds == RegionEnds(arn)
        IN IF Cardinality(regionEnds) # 1
           THEN NoIdentity
           ELSE
               LET regionEnd == CHOOSE index \in regionEnds : TRUE
                   accountEnd == regionEnd + 13
                   account == Slice(arn, regionEnd + 1, accountEnd - 1)
                   arnRegion == Slice(arn, 16, regionEnd - 1)
               IN IF accountEnd >= Len(arn)
                  THEN NoIdentity
                  ELSE IF SubSeq(arn, accountEnd, accountEnd) # ":"
                            \/ ~ValidAccount(account)
                            \/ ~ValidAccount(expectedAccount)
                            \/ expectedAccount # account
                            \/ expectedRegion \notin LambdaRegions
                            \/ expectedRegion # arnRegion
                       THEN NoIdentity
                       ELSE
                           LET kindEnds == KindEnds(arn, accountEnd)
                           IN IF Cardinality(kindEnds) # 1
                              THEN NoIdentity
                              ELSE
                                  LET kindEnd == CHOOSE index \in kindEnds : TRUE
                                      resourceKind == Slice(arn, accountEnd + 1, kindEnd - 1)
                                      nameEnds == NameEnds(arn, kindEnd)
                                  IN IF Cardinality(nameEnds) > 1
                                     THEN NoIdentity
                                     ELSE
                                         LET hasQualifier == Cardinality(nameEnds) = 1
                                             nameEnd == IF hasQualifier
                                                        THEN CHOOSE index \in nameEnds : TRUE
                                                        ELSE 0
                                             functionName == IF hasQualifier
                                                            THEN Slice(arn, kindEnd + 1, nameEnd - 1)
                                                            ELSE Slice(arn, kindEnd + 1, Len(arn))
                                             qualifierValue == IF hasQualifier
                                                              THEN Slice(arn, nameEnd + 1, Len(arn))
                                                              ELSE ""
                                             validQualifier == IF resourceKind = "function"
                                                              THEN ValidFunctionQualifier(qualifierValue)
                                                              ELSE ValidDecimal(qualifierValue)
                                         IN IF ~ValidLambdaName(functionName)
                                               \/ (hasQualifier /\ ~validQualifier)
                                            THEN NoIdentity
                                            ELSE [account |-> expectedAccount,
                                                  region |-> expectedRegion,
                                                  service |-> "lambda", resource_id |-> arn,
                                                  resourceKind |-> resourceKind,
                                                  functionName |-> functionName,
                                                  qualifier |-> [present |-> hasQualifier,
                                                                  value |-> qualifierValue]]

LateVersionArn == "arn:aws:lambda:us-east-1:111111111111:function:worker:7"
LateBareArn == "arn:aws:lambda:us-east-1:111111111111:function:worker"
LateAliasArn == "arn:aws:lambda:us-east-1:111111111111:function:worker:live"
LateOtherVersionArn == "arn:aws:lambda:us-east-1:111111111111:function:worker:8"
LateOtherAccountArn == "arn:aws:lambda:us-east-1:222222222222:function:worker:7"
LateOtherRegionArn == "arn:aws:lambda:us-west-2:111111111111:function:worker:7"
LateOtherKindArn == "arn:aws:lambda:us-east-1:111111111111:layer:worker:7"
LateInvalidExtraArn == "arn:aws:lambda:us-east-1:111111111111:function:worker:7:extra"
LateInvalidEmptyQualifierArn == "arn:aws:lambda:us-east-1:111111111111:function:worker:"
LateInvalidEmptyNameArn == "arn:aws:lambda:us-east-1:111111111111:function::7"
AmbiguousArn == "arn:aws:lambda:us-east-1:111111111111:function:worker:blue"
RecoveryArn == "arn:aws:lambda:us-east-1:111111111111:function:recovery:9"

RequestedArn(job) ==
    CASE job = "late" -> LateVersionArn
      [] job = "late-other-account" -> LateOtherAccountArn
      [] job = "ambiguous" -> AmbiguousArn
      [] job = "recovery" -> RecoveryArn

ResourceArn(id) ==
    CASE id = "late-version" -> LateVersionArn
      [] id = "late-other-invalid-account" -> "arn:aws:lambda:us-east-1:12345678901:function:worker:7"
      [] id = "late-other-invalid-region" -> "arn:aws:lambda:us-central-1:111111111111:function:worker:7"
      [] id = "late-bare" -> LateBareArn
      [] id = "late-alias" -> LateAliasArn
      [] id = "late-other-version" -> LateOtherVersionArn
      [] id = "late-other-account" -> LateOtherAccountArn
      [] id = "late-other-region" -> LateOtherRegionArn
      [] id = "late-other-kind" -> LateOtherKindArn
      [] id = "late-invalid-extra" -> LateInvalidExtraArn
      [] id = "late-invalid-empty-qualifier" -> LateInvalidEmptyQualifierArn
      [] id = "late-invalid-empty-name" -> LateInvalidEmptyNameArn
      [] id \in AmbiguousResourceIds -> AmbiguousArn
      [] id = "recovery-version" -> RecoveryArn

ResourceIdentity(id) == ParsedLambdaArn(ResourceArn(id), ResourceAccount(id), ResourceRegion(id))
RequestedIdentity(job) ==
    ParsedLambdaArn(RequestedArn(job), RequestedAccount(job), RequestedRegion(job))

LambdaFamily(identity) ==
    <<identity.account, identity.region, identity.service,
      identity.resourceKind, identity.functionName>>

ResourceFamily(id) ==
    LET identity == ResourceIdentity(id)
    IN IF identity = NoIdentity THEN NoFamily ELSE LambdaFamily(identity)

ProductionKey(identity) ==
    IF identity = NoIdentity
    THEN <<>>
    ELSE IF identity.resourceKind = "function" /\ identity.qualifier.present
         THEN <<identity.account, identity.region, identity.service,
               identity.resourceKind, identity.functionName, identity.qualifier.value>>
         ELSE <<identity.account, identity.region, identity.service,
               identity.resourceKind,
               IF identity.resourceKind = "function"
               THEN identity.functionName ELSE identity.resource_id>>

RequestedFamily(job) == LambdaFamily(RequestedIdentity(job))

ScenarioResources(choice) ==
    CASE choice \in {"happy", "absence", "bound"} -> LateResourceIds \ {"late-version"}
      [] choice = "failure" -> (LateResourceIds \ {"late-version"}) \cup {"ambiguous-one"}
      [] choice = "edge" -> (LateResourceIds \ {"late-version"}) \cup AmbiguousResourceIds
      [] choice = "partial" -> (LateResourceIds \ {"late-version"}) \cup {"ambiguous-one"}
      [] choice = "recovery" -> {}
      [] choice \in {"reset", "absence-after-success"} -> {"late-version"}
      [] choice \in {"order", "identity-conflict"} -> {"late-bare", "late-alias"}

ScopeResources(job, catalog) ==
    {id \in catalog : ResourceIdentity(id) # NoIdentity
                      /\ ResourceFamily(id) = RequestedFamily(job)}

Matching(job, seen) ==
    {id \in seen : ResourceIdentity(id) # NoIdentity
                   /\ ProductionKey(ResourceIdentity(id)) # <<>>
                   /\ ProductionKey(ResourceIdentity(id)) = ProductionKey(RequestedIdentity(job))}
MissingMatches(job, seen, catalog) == Matching(job, ScopeResources(job, catalog) \ seen)

LateIdentity == ParsedLambdaArn(LateVersionArn, "111111111111", "us-east-1")
LateBareIdentity == ParsedLambdaArn(LateBareArn, "111111111111", "us-east-1")
BareNameIdentity == [account |-> "111111111111", region |-> "us-east-1",
                     service |-> "lambda", resource_id |-> "worker",
                     resourceKind |-> "function", functionName |-> "worker",
                     qualifier |-> [present |-> FALSE, value |-> ""]]
QualifiedBareIdentity == [account |-> "111111111111", region |-> "us-east-1",
                         service |-> "lambda", resource_id |-> "worker:7",
                         resourceKind |-> "function", functionName |-> "worker",
                         qualifier |-> [present |-> TRUE, value |-> "7"]]
LateAliasIdentity == ParsedLambdaArn(LateAliasArn, "111111111111", "us-east-1")
LateOtherVersionIdentity == ParsedLambdaArn(LateOtherVersionArn, "111111111111", "us-east-1")
LateOtherAccountIdentity == ParsedLambdaArn(LateOtherAccountArn, "222222222222", "us-east-1")
LateOtherRegionIdentity == ParsedLambdaArn(LateOtherRegionArn, "111111111111", "us-west-2")
LateOtherKindIdentity == ParsedLambdaArn(LateOtherKindArn, "111111111111", "us-east-1")
LateOtherInvalidAccountIdentity == ResourceIdentity("late-other-invalid-account")
LateOtherInvalidRegionIdentity == ResourceIdentity("late-other-invalid-region")
AmbiguousIdentity == ParsedLambdaArn(AmbiguousArn, "111111111111", "us-east-1")
RecoveryIdentity == ParsedLambdaArn(RecoveryArn, "111111111111", "us-east-1")

ProductionIdentityBinding ==
    /\ LateIdentity = [account |-> "111111111111", region |-> "us-east-1",
                       service |-> "lambda", resource_id |-> LateVersionArn,
                       resourceKind |-> "function", functionName |-> "worker",
                       qualifier |-> [present |-> TRUE, value |-> "7"]]

ProductionIdentityStructure ==
    /\ LateBareIdentity = [account |-> "111111111111", region |-> "us-east-1",
                           service |-> "lambda", resource_id |-> LateBareArn,
                           resourceKind |-> "function", functionName |-> "worker",
                           qualifier |-> [present |-> FALSE, value |-> ""]]
    /\ LateAliasIdentity = [account |-> "111111111111", region |-> "us-east-1",
                            service |-> "lambda", resource_id |-> LateAliasArn,
                            resourceKind |-> "function", functionName |-> "worker",
                            qualifier |-> [present |-> TRUE, value |-> "live"]]
    /\ LateOtherVersionIdentity = [account |-> "111111111111", region |-> "us-east-1",
                                   service |-> "lambda", resource_id |-> LateOtherVersionArn,
                                   resourceKind |-> "function", functionName |-> "worker",
                                   qualifier |-> [present |-> TRUE, value |-> "8"]]
    /\ LateOtherAccountIdentity.account = "222222222222"
    /\ LateOtherRegionIdentity.region = "us-west-2"
    /\ LateOtherKindIdentity.resourceKind = "layer"
    /\ LateOtherInvalidAccountIdentity = NoIdentity
    /\ LateOtherInvalidRegionIdentity = NoIdentity
    /\ ResourceIdentity("late-other-invalid-account") = NoIdentity
    /\ ResourceIdentity("late-other-invalid-region") = NoIdentity
    /\ AmbiguousIdentity.qualifier.value = "blue"
    /\ RecoveryIdentity.functionName = "recovery"
    /\ RecoveryIdentity.qualifier.value = "9"
    /\ ResourceIdentity("late-invalid-extra") = NoIdentity
    /\ ResourceIdentity("late-invalid-empty-qualifier") = NoIdentity
    /\ ResourceIdentity("late-invalid-empty-name") = NoIdentity
    /\ LateOtherVersionIdentity.qualifier.value = "8"
    /\ LateIdentity # LateBareIdentity

ProductionIdentityBindingInvariant ==
    /\ ProductionIdentityBinding
    /\ ProductionIdentityStructure

VARIABLES scenario, queue, scope, catalog, observed, attempts, published, publicationCount,
          publishCalls, result, noMatchSeen, rejectedSeen, indexGeneration, retiredResult,
          retiredNoMatchSeen, retiredGeneration, response, previousResponse, traceStep,
          candidateRecords, sequenceError, resetUsed
stateWithoutTrace == <<scenario, queue, scope, catalog, observed, attempts, published, publicationCount,
                      publishCalls, result, noMatchSeen, rejectedSeen, indexGeneration,
                      retiredResult, retiredNoMatchSeen, retiredGeneration, response,
                      previousResponse, candidateRecords, sequenceError, resetUsed>>
vars == <<scenario, queue, scope, catalog, observed, attempts, published, publicationCount,
          publishCalls, result, noMatchSeen, rejectedSeen, indexGeneration, retiredResult,
          retiredNoMatchSeen, retiredGeneration, response, previousResponse, traceStep,
          candidateRecords, sequenceError, resetUsed>>

CandidateRecords(job) == candidateRecords[job]
SourcePositionsUnique ==
    \A job \in JobSet(scenario) :
        sequenceError[job] # "none"
            \/ \A left, right \in 1..Len(CandidateRecords(job)) :
                left >= right
                    \/ CandidateRecords(job)[left].sourcePosition #
                        CandidateRecords(job)[right].sourcePosition

CandidateEndpointsUnique ==
    \A job \in JobSet(scenario) :
        sequenceError[job] # "none"
            \/ \A left, right \in 1..Len(CandidateRecords(job)) :
                left >= right
                    \/ CandidateRecords(job)[left].endpoint #
                        CandidateRecords(job)[right].endpoint

CandidateOrderMatchesSourcePosition ==
    \A job \in JobSet(scenario) :
        sequenceError[job] = "none" =>
            /\ ValidCandidateSequence(CandidateRecords(job))
            /\ \A index \in 1..Len(CandidateRecords(job)) :
                CandidateRecords(job)[index].endpoint \in observed[job]
            /\ \A id \in observed[job] :
                \E index \in 1..Len(CandidateRecords(job)) :
                    CandidateRecords(job)[index].endpoint = id

CandidateIdentityCounts ==
    \A job \in JobSet(scenario) :
        \A index \in 1..Len(CandidateRecords(job)) :
            CandidateRecords(job)[index].endpoint \in ResourceIds

CandidateSequencesWellFormed ==
    \A job \in JobSet(scenario) :
        sequenceError[job] = "none" => ValidCandidateSequence(CandidateRecords(job))

MalformedCandidatesRejected ==
    \A job \in JobSet(scenario) :
        sequenceError[job] \in {"order", "identity-conflict"} =>
            /\ (sequenceError[job] = "order" => CandidateSequenceOutOfOrder(CandidateRecords(job)))
            /\ (sequenceError[job] = "identity-conflict" => CandidateSequenceHasConflict(CandidateRecords(job)))
            /\ scope[job] = "open"
            /\ result[job] = "pending"
            /\ published[job] = NoTarget
            /\ job \in queue
            /\ job \in rejectedSeen
            /\ response.job = job
            /\ response.status = "rejected"
            /\ response.target = NoTarget

Init ==
    /\ scenario = Scenario
    /\ queue = JobSet(scenario)
    /\ scope = [job \in JobSet(scenario) |-> "open"]
    /\ catalog = ScenarioResources(scenario)
    /\ observed = [job \in JobSet(scenario) |-> {}]
    /\ candidateRecords = [job \in JobSet(scenario) |-> <<>>]
    /\ sequenceError = [job \in JobSet(scenario) |-> "none"]
    /\ resetUsed = FALSE
    /\ attempts = [job \in JobSet(scenario) |-> 1]
    /\ published = [job \in JobSet(scenario) |-> NoTarget]
    /\ publicationCount = [job \in JobSet(scenario) |-> 0]
    /\ publishCalls = [job \in JobSet(scenario) |-> 0]
    /\ result = [job \in JobSet(scenario) |-> "pending"]
    /\ noMatchSeen = {}
    /\ rejectedSeen = {}
    /\ indexGeneration = 1
    /\ retiredResult = [job \in JobSet(scenario) |-> "none"]
    /\ retiredNoMatchSeen = {}
    /\ retiredGeneration = [job \in JobSet(scenario) |-> 0]
    /\ response = [job |-> "none", status |-> "pending", target |-> NoTarget]
    /\ previousResponse = response
    /\ traceStep = 0


Index(job, id) ==
    /\ job \in queue
    /\ scope[job] = "open"
    /\ sequenceError[job] = "none"
    /\ Len(CandidateRecords(job)) < MAX_RESOURCE_COUNT
    /\ id \in ScopeResources(job, catalog)
    /\ id \notin observed[job]
    /\ SourcePosition(id) > LastSourcePosition(CandidateRecords(job))
    /\ observed' = [observed EXCEPT ![job] = @ \cup {id}]
    /\ candidateRecords' = [candidateRecords EXCEPT ![job] =
          Append(@, CandidateRecord(SourcePosition(id), id))]
    /\ UNCHANGED <<queue, scope, catalog, attempts, published, publicationCount,
                    publishCalls, result, noMatchSeen, rejectedSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen, retiredGeneration,
                    sequenceError, response, previousResponse, resetUsed>>

MalformedOrderAppend(job) ==
    /\ Scenario = "order"
    /\ job \in queue
    /\ scope[job] = "open"
    /\ sequenceError[job] = "none"
    /\ Len(CandidateRecords(job)) = 1
    /\ Len(CandidateRecords(job)) < MAX_RESOURCE_COUNT
    /\ CandidateRecords(job)[1].sourcePosition = 2
    /\ CandidateRecords(job)[1].endpoint = "late-alias"
    /\ LET records == CandidateRecords(job)
           id == "late-bare"
       IN /\ id \in ScopeResources(job, catalog) \ observed[job]
          /\ SourcePosition(id) < records[1].sourcePosition
          /\ observed' = [observed EXCEPT ![job] = @ \cup {id}]
          /\ candidateRecords' = [candidateRecords EXCEPT ![job] =
                Append(@, CandidateRecord(SourcePosition(id), id))]
          /\ sequenceError' = [sequenceError EXCEPT ![job] = "order"]
          /\ response' = [job |-> job, status |-> "rejected", target |-> NoTarget]
          /\ previousResponse' = response
          /\ rejectedSeen' = rejectedSeen \cup {job}
    /\ UNCHANGED <<scenario, queue, scope, catalog, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,
                    retiredGeneration, resetUsed>>

ConflictingPositionAppend(job) ==
    /\ Scenario = "identity-conflict"
    /\ job \in queue
    /\ scope[job] = "open"
    /\ sequenceError[job] = "none"
    /\ Len(CandidateRecords(job)) = 1
    /\ Len(CandidateRecords(job)) < MAX_RESOURCE_COUNT
    /\ CandidateRecords(job)[1].endpoint = "late-bare"
    /\ LET records == CandidateRecords(job)
           alternatives == ScopeResources(job, catalog) \ {records[1].endpoint}
           id == CHOOSE candidate \in alternatives : TRUE
       IN /\ alternatives # {}
          /\ observed' = [observed EXCEPT ![job] = @ \cup {id}]
          /\ candidateRecords' = [candidateRecords EXCEPT ![job] =
                Append(@, CandidateRecord(records[1].sourcePosition, id))]
          /\ sequenceError' = [sequenceError EXCEPT ![job] = "identity-conflict"]
          /\ response' = [job |-> job, status |-> "rejected", target |-> NoTarget]
          /\ previousResponse' = response
          /\ rejectedSeen' = rejectedSeen \cup {job}
    /\ UNCHANGED <<scenario, queue, scope, catalog, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,
                    retiredGeneration, resetUsed>>

PartialScope(job) ==
    /\ job \in queue
    /\ scope[job] = "open"
    /\ sequenceError[job] = "none"
    /\ response' = [job |-> job, status |-> "pending", target |-> NoTarget]
    /\ previousResponse' = response
    /\ UNCHANGED <<queue, scope, catalog, observed, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen, rejectedSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,                     retiredGeneration, candidateRecords, sequenceError, resetUsed>>

FailScope(job) ==
    /\ job \in queue
    /\ scope[job] = "open"
    /\ sequenceError[job] = "none"
    /\ response' = [job |-> job, status |-> "rejected", target |-> NoTarget]
    /\ previousResponse' = response
    /\ rejectedSeen' = rejectedSeen \cup {job}
    /\ UNCHANGED <<queue, scope, catalog, observed, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,                     retiredGeneration, candidateRecords, sequenceError, resetUsed>>

CompleteScope(job) ==
    /\ job \in queue
    /\ scope[job] = "open"
    /\ sequenceError[job] = "none"
    /\ LET candidates == Matching(job, observed[job])
           missingMatches == MissingMatches(job, observed[job], catalog)
           status == IF Cardinality(candidates) > 1 THEN "ambiguous"
                     ELSE IF missingMatches # {} \/ candidates = {} THEN "unresolved"
                     ELSE "resolved"
       IN /\ scope' = [scope EXCEPT ![job] = "complete"]
          /\ result' = [result EXCEPT ![job] = status]
          /\ noMatchSeen' = IF candidates = {} /\ missingMatches = {}
                            THEN noMatchSeen \cup {job} ELSE noMatchSeen
          /\ response' = [job |-> job,
                          status |-> IF status = "resolved" THEN "pending" ELSE status,
                          target |-> NoTarget]
    /\ previousResponse' = response
    /\ UNCHANGED <<queue, catalog, observed, attempts, published, publicationCount,
                    publishCalls, rejectedSeen, indexGeneration,
                    retiredResult, retiredNoMatchSeen,                     retiredGeneration, candidateRecords, sequenceError, resetUsed>>


CatalogArrival(job, id) ==
    /\ job \in {"late", "recovery"}
    /\ id = IF job = "late" THEN "late-version" ELSE "recovery-version"
    /\ scope[job] = "open"
    /\ id \notin catalog
    /\ attempts[job] < MaxAttempts
    /\ catalog' = catalog \cup {id}
    /\ attempts' = [attempts EXCEPT ![job] = @ + 1]
    /\ UNCHANGED <<queue, scope, observed, published, publicationCount,
                    publishCalls, result, noMatchSeen, rejectedSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen, retiredGeneration,
                    candidateRecords, sequenceError, resetUsed,
                    response, previousResponse>>

Publish(job) ==
    /\ job \in queue
    /\ scope[job] = "complete"
    /\ sequenceError[job] = "none"
    /\ result[job] = "resolved"
    /\ MissingMatches(job, observed[job], catalog) = {}
    /\ Cardinality(Matching(job, observed[job])) = 1
    /\ LET target == CHOOSE id \in Matching(job, observed[job]) : TRUE
       IN /\ queue' = queue \ {job}
          /\ scope' = [scope EXCEPT ![job] = "resolved"]
          /\ published' = [published EXCEPT ![job] = target]
          /\ publicationCount' = [publicationCount EXCEPT ![job] = @ + 1]
          /\ publishCalls' = [publishCalls EXCEPT ![job] = @ + 1]
          /\ result' = result
          /\ response' = [job |-> job, status |-> "resolved", target |-> target]
    /\ previousResponse' = response
    /\ UNCHANGED <<catalog, observed, attempts, noMatchSeen, rejectedSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,                     retiredGeneration, candidateRecords, sequenceError, resetUsed>>

DiscardReplayMismatch ==
    /\ Scenario \in {"reset", "absence-after-success"}
    /\ indexGeneration = 1
    /\ response.status = "resolved"
    /\ result["late"] = "resolved"
    /\ published["late"] # NoTarget
    /\ previousResponse' = response
    /\ response' = [job |-> "late", status |-> "mismatch", target |-> NoTarget]
    /\ UNCHANGED <<scenario, queue, scope, catalog, observed, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen, rejectedSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,
                    retiredGeneration, candidateRecords, sequenceError, resetUsed>>


RepeatPublish(job) ==
    /\ scope[job] = "resolved"
    /\ published[job] # NoTarget
    /\ publishCalls[job] = 1
    /\ publishCalls' = [publishCalls EXCEPT ![job] = @ + 1]
    /\ response' = [job |-> job, status |-> "resolved", target |-> published[job]]
    /\ previousResponse' = response
    /\ UNCHANGED <<queue, scope, catalog, observed, attempts, published,
                    publicationCount, result, noMatchSeen, rejectedSeen, indexGeneration, retiredResult, retiredNoMatchSeen,                     retiredGeneration, candidateRecords, sequenceError, resetUsed>>

RetireTargetAfterReset ==

    /\ Scenario \in {"reset", "absence-after-success"}
    /\ resetUsed
    /\ "late-version" \in catalog
    /\ catalog' = catalog \ {"late-version"}
    /\ UNCHANGED <<scenario, queue, scope, observed, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen, rejectedSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,
                    retiredGeneration, candidateRecords, sequenceError, resetUsed,
                    response, previousResponse>>

RejectStaleGeneration(generation) ==
    /\ Scenario \in {"reset", "absence-after-success"}
    /\ generation = 2
    /\ indexGeneration = 1
    /\ response.status = "mismatch"
    /\ previousResponse.status = "resolved"
    /\ result["late"] = "resolved"
    /\ published["late"] # NoTarget
    /\ rejectedSeen' = rejectedSeen \cup {"late"}
    /\ response' = [job |-> "late", status |-> "stale", target |-> NoTarget]
    /\ UNCHANGED <<scenario, queue, scope, catalog, observed, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen,
                    retiredGeneration, previousResponse, candidateRecords,
                    sequenceError, resetUsed>>

ResetIndex ==
    /\ ((Scenario \in {"reset", "absence-after-success"}
         /\ response.status = "stale"
         /\ previousResponse.status = "resolved")
       \/ (Scenario = "recovery"
           /\ response.job = "recovery"
           /\ response.status = "unresolved"
           /\ result["recovery"] = "unresolved"
           /\ "recovery" \in queue))
    /\ resetUsed = FALSE
    /\ resetUsed' = TRUE
    /\ result' = [job \in DOMAIN result |-> "pending"]
    /\ scope' = [job \in DOMAIN scope |-> "open"]
    /\ observed' = [job \in DOMAIN observed |-> {}]
    /\ candidateRecords' = [job \in DOMAIN candidateRecords |-> <<>>]
    /\ sequenceError' = [job \in DOMAIN sequenceError |-> "none"]
    /\ retiredResult' = result
    /\ retiredGeneration' = [job \in DOMAIN retiredGeneration |-> indexGeneration]
    /\ queue' = JobSet(scenario)
    /\ published' = [job \in DOMAIN published |-> NoTarget]
    /\ publicationCount' = [job \in DOMAIN publicationCount |-> 0]
    /\ publishCalls' = [job \in DOMAIN publishCalls |-> 0]
    /\ indexGeneration' = 2
    /\ noMatchSeen' = {}
    /\ retiredNoMatchSeen' = retiredNoMatchSeen \cup noMatchSeen
    /\ response' = [job |-> "none", status |-> "pending", target |-> NoTarget]
    /\ UNCHANGED <<scenario, catalog, attempts, rejectedSeen,
                    previousResponse>>

AbsenceAfterReset ==
    /\ Scenario \in {"reset", "absence-after-success"}
    /\ resetUsed
    /\ "late-version" \notin catalog
    /\ "late" \in queue
    /\ published' = published
    /\ publicationCount' = publicationCount
    /\ publishCalls' = publishCalls
    /\ observed' = [observed EXCEPT !["late"] = {}]
    /\ candidateRecords' = [candidateRecords EXCEPT !["late"] = <<>>]
    /\ sequenceError' = [sequenceError EXCEPT !["late"] = "none"]
    /\ scope' = [scope EXCEPT !["late"] = "complete"]
    /\ result' = [result EXCEPT !["late"] = "unresolved"]
    /\ noMatchSeen' = noMatchSeen \cup {"late"}
    /\ response' = [job |-> "late", status |-> "unresolved", target |-> NoTarget]
    /\ previousResponse' = previousResponse
    /\ UNCHANGED <<scenario, queue, catalog, attempts,
                    rejectedSeen, indexGeneration, retiredResult, retiredNoMatchSeen,
                    retiredGeneration, resetUsed>>


RejectOversizedReferenceIndex ==
    /\ Scenario = "bound"
    /\ traceStep = 0
    /\ MAX_REFERENCES = 256
    /\ MAX_REFERENCES + 1 > MAX_REFERENCES
    /\ rejectedSeen' = rejectedSeen \cup {"late"}
    /\ response' = [job |-> "late", status |-> "rejected", target |-> NoTarget]
    /\ previousResponse' = response
    /\ UNCHANGED <<scenario, queue, scope, catalog, observed, attempts, published,
                    publicationCount, publishCalls, result, noMatchSeen,
                    indexGeneration, retiredResult, retiredNoMatchSeen, retiredGeneration,
                    candidateRecords, sequenceError, resetUsed>>
Idle == UNCHANGED stateWithoutTrace

ProtocolNext ==
    /\ scenario' = scenario
    /\ ((\E job \in JobSet(scenario) : \E id \in ResourceIds : Index(job, id))
       \/ (\E job \in JobSet(scenario) : MalformedOrderAppend(job))
       \/ (\E job \in JobSet(scenario) : ConflictingPositionAppend(job))
       \/ (\E job \in JobSet(scenario) : PartialScope(job))
       \/ (\E job \in JobSet(scenario) : FailScope(job))
       \/ (\E job \in JobSet(scenario) : CompleteScope(job))
       \/ (\E job \in JobSet(scenario) : \E id \in ResourceIds : CatalogArrival(job, id))
       \/ (\E job \in JobSet(scenario) : Publish(job))
       \/ (\E job \in JobSet(scenario) : RepeatPublish(job))
       \/ ResetIndex
       \/ (\E generation \in 1..2 : RejectStaleGeneration(generation))
       \/ DiscardReplayMismatch
       \/ RetireTargetAfterReset
       \/ AbsenceAfterReset
       \/ RejectOversizedReferenceIndex
       \/ Idle)

LateSuccessTrace ==
    CASE traceStep = 0 ->
           /\ CatalogArrival("late", "late-version")
           /\ traceStep' = 1
      [] traceStep = 1 ->
           /\ Index("late", "late-version")
           /\ traceStep' = 2
      [] traceStep = 2 ->
           /\ Index("late", "late-bare")
           /\ traceStep' = 3
      [] traceStep = 3 ->
           /\ Index("late", "late-alias")
           /\ traceStep' = 4
      [] traceStep = 4 ->
           /\ Index("late", "late-other-version")
           /\ traceStep' = 5
      [] traceStep = 5 ->
           /\ CompleteScope("late")
           /\ traceStep' = 6
      [] traceStep = 6 ->
           /\ Publish("late")
           /\ traceStep' = 7
      [] traceStep = 7 ->
           /\ RepeatPublish("late")
           /\ traceStep' = 8

TraceDone ==
    \/ (Trace = "happy" /\ traceStep = 8)
    \/ (Trace = "failure" /\ traceStep = 9)
    \/ (Trace = "edge" /\ traceStep = 11)
    \/ (Trace = "hidden-duplicate" /\ traceStep = 10)
    \/ (Trace = "partial" /\ traceStep = 10)
     \/ (Trace = "recovery" /\ traceStep = 7)
    \/ (Trace = "absence" /\ traceStep = 4)
    \/ (Trace = "order" /\ traceStep = 3)
    \/ (Trace = "identity-conflict" /\ traceStep = 3)
    \/ (Trace = "reset" /\ traceStep = 9)
    \/ (Trace = "absence-after-success" /\ traceStep = 8)
    \/ (Trace = "bound" /\ traceStep = 1)
    \/ (Trace = "omitted-target" /\ traceStep = 5)
    \/ (Trace = "omitted-target-after-success" /\ traceStep = 9)

OmittedTargetTrace ==
    CASE traceStep = 0 ->
             /\ Index("late", "late-bare")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ Index("late", "late-alias")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ Index("late", "late-other-version")
             /\ traceStep' = 3
      [] traceStep = 3 ->
             /\ CatalogArrival("late", "late-version")
             /\ traceStep' = 4
      [] traceStep = 4 ->
             /\ CompleteScope("late")
             /\ traceStep' = 5

AbsenceTrace ==
    CASE traceStep = 0 ->
             /\ Index("late", "late-bare")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ Index("late", "late-alias")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ Index("late", "late-other-version")
             /\ traceStep' = 3
      [] traceStep = 3 ->
             /\ CompleteScope("late")
             /\ traceStep' = 4

OrderTrace ==
    CASE traceStep = 0 ->
             /\ Index("late", "late-alias")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ MalformedOrderAppend("late")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ UNCHANGED stateWithoutTrace
             /\ traceStep' = 3

IdentityConflictTrace ==
    CASE traceStep = 0 ->
             /\ Index("late", "late-bare")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ ConflictingPositionAppend("late")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ UNCHANGED stateWithoutTrace
             /\ traceStep' = 3

AbsenceAfterSuccessTrace ==
    CASE traceStep = 0 ->
             /\ Index("late", "late-version")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ CompleteScope("late")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ Publish("late")
             /\ traceStep' = 3
      [] traceStep = 3 ->
             /\ DiscardReplayMismatch
             /\ traceStep' = 4
      [] traceStep = 4 ->
             /\ RejectStaleGeneration(2)
             /\ traceStep' = 5
      [] traceStep = 5 ->
             /\ ResetIndex
             /\ traceStep' = 6
      [] traceStep = 6 ->
             /\ RetireTargetAfterReset
             /\ traceStep' = 7
      [] traceStep = 7 ->
             /\ AbsenceAfterReset
             /\ traceStep' = 8
      [] traceStep = 8 ->
             /\ UNCHANGED stateWithoutTrace
             /\ traceStep' = 9

ResetTrace ==
    CASE traceStep = 0 ->
             /\ Index("late", "late-version")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ CompleteScope("late")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ Publish("late")
             /\ traceStep' = 3
      [] traceStep = 3 ->
             /\ DiscardReplayMismatch
             /\ traceStep' = 4
      [] traceStep = 4 ->
             /\ RejectStaleGeneration(2)
             /\ traceStep' = 5
      [] traceStep = 5 ->
             /\ ResetIndex
             /\ traceStep' = 6
      [] traceStep = 6 ->
             /\ Index("late", "late-version")
             /\ traceStep' = 7
      [] traceStep = 7 ->
             /\ CompleteScope("late")
             /\ traceStep' = 8
      [] traceStep = 8 ->
             /\ Publish("late")
             /\ traceStep' = 9

RecoveryTrace ==
    CASE traceStep = 0 ->
             /\ FailScope("recovery")
             /\ traceStep' = 1
      [] traceStep = 1 ->
             /\ CompleteScope("recovery")
             /\ traceStep' = 2
      [] traceStep = 2 ->
             /\ ResetIndex
             /\ traceStep' = 3
      [] traceStep = 3 ->
             /\ CatalogArrival("recovery", "recovery-version")
             /\ traceStep' = 4
      [] traceStep = 4 ->
             /\ Index("recovery", "recovery-version")
             /\ traceStep' = 5
      [] traceStep = 5 ->
             /\ CompleteScope("recovery")
             /\ traceStep' = 6
      [] traceStep = 6 ->
             /\ Publish("recovery")
             /\ traceStep' = 7
TraceGuide ==
    IF Trace = "full" THEN traceStep' = traceStep
    ELSE IF TraceDone THEN UNCHANGED vars
    ELSE CASE Trace \in {"happy", "failure", "edge", "hidden-duplicate", "partial",
                         "omitted-target-after-success"} /\ traceStep < 8 ->
               LateSuccessTrace
      [] Trace = "failure" /\ traceStep = 8 ->
               /\ FailScope("ambiguous")
               /\ traceStep' = 9
      [] Trace = "edge" /\ traceStep = 8 ->
               /\ Index("ambiguous", "ambiguous-one")
               /\ traceStep' = 9
      [] Trace = "edge" /\ traceStep = 9 ->
               /\ Index("ambiguous", "ambiguous-two")
               /\ traceStep' = 10
      [] Trace = "edge" /\ traceStep = 10 ->
               /\ CompleteScope("ambiguous")
               /\ traceStep' = 11
      [] Trace = "hidden-duplicate" /\ traceStep = 8 ->
               /\ Index("ambiguous", "ambiguous-one")
               /\ traceStep' = 9
      [] Trace = "hidden-duplicate" /\ traceStep = 9 ->
               /\ CompleteScope("ambiguous")
               /\ traceStep' = 10
      [] Trace = "partial" /\ traceStep = 8 ->
               /\ Index("ambiguous", "ambiguous-one")
               /\ traceStep' = 9
      [] Trace = "partial" /\ traceStep = 9 ->
               /\ PartialScope("ambiguous")
               /\ traceStep' = 10
      [] Trace = "omitted-target-after-success" /\ traceStep = 8 ->
               /\ CompleteScope("ambiguous")
               /\ traceStep' = 9
      [] Trace = "omitted-target" -> OmittedTargetTrace
      [] Trace = "absence" -> AbsenceTrace
      [] Trace = "order" -> OrderTrace
      [] Trace = "identity-conflict" -> IdentityConflictTrace
      [] Trace = "absence-after-success" -> AbsenceAfterSuccessTrace
      [] Trace = "reset" -> ResetTrace
      [] Trace = "recovery" -> RecoveryTrace
      [] Trace = "bound" ->
               /\ RejectOversizedReferenceIndex
               /\ traceStep' = 1
      [] OTHER -> FALSE

Next == IF Trace = "full"
        THEN ProtocolNext /\ traceStep' = traceStep
        ELSE ProtocolNext /\ TraceGuide

Spec == Init /\ ProductionIdentityBinding /\ [][Next]_vars

TypeOK ==
    /\ ProductionIdentityBindingInvariant
    /\ SourcePositionsUnique
    /\ CandidateEndpointsUnique
    /\ CandidateOrderMatchesSourcePosition
    /\ CandidateIdentityCounts
    /\ queue \subseteq JobSet(Scenario)
    /\ scope \in [JobSet(Scenario) -> ScopeStates]
    /\ catalog \subseteq ResourceIds
    /\ observed \in [JobSet(Scenario) -> SUBSET ResourceIds]
    /\ attempts \in [JobSet(Scenario) -> 1..MaxAttempts]
     /\ traceStep \in 0..11
    /\ resetUsed \in BOOLEAN
    /\ candidateRecords \in [JobSet(Scenario) -> Seq(
          [sourcePosition : 0..(MAX_MODEL_RESOURCE_COUNT - 1), endpoint : ResourceIds])]
    /\ sequenceError \in [JobSet(Scenario) -> {"none", "order", "identity-conflict"}]
    /\ CandidateSequencesWellFormed
    /\ MalformedCandidatesRejected
    /\ indexGeneration \in 1..2
    /\ retiredResult \in [JobSet(Scenario) -> (ResultStates \cup {"none"})]
    /\ retiredNoMatchSeen \subseteq JobSet(Scenario)
    /\ retiredGeneration \in [JobSet(Scenario) -> 0..1]
    /\ published \in [JobSet(Scenario) -> (ResourceIds \cup {NoTarget})]
    /\ publicationCount \in [JobSet(Scenario) -> 0..1]
    /\ publishCalls \in [JobSet(Scenario) -> 0..2]
    /\ result \in [JobSet(Scenario) -> ResultStates]
    /\ noMatchSeen \subseteq JobSet(Scenario)
    /\ rejectedSeen \subseteq JobSet(Scenario)
    /\ response \in [job : (JobSet(Scenario) \cup {"none"}),
                      status : (ResultStates \cup {"rejected", "mismatch", "stale"}),
                      target : (ResourceIds \cup {NoTarget})]
    /\ previousResponse \in [job : (JobSet(Scenario) \cup {"none"}),
                              status : (ResultStates \cup {"rejected", "mismatch", "stale"}),
                              target : (ResourceIds \cup {NoTarget})]

IdentityParserContract ==
    /\ ProductionIdentityBindingInvariant
    /\ ParsedLambdaArn("arn:aws:lambda:us-east-1:12345678901:function:worker:7", "12345678901", "us-east-1") = NoIdentity
    /\ ParsedLambdaArn("arn:aws:lambda:us-central-1:111111111111:function:worker:7", "111111111111", "us-central-1") = NoIdentity
    /\ ProductionKey(LateIdentity) =
         <<"111111111111", "us-east-1", "lambda", "function", "worker", "7">>
    /\ ProductionKey(LateBareIdentity) =
         <<"111111111111", "us-east-1", "lambda", "function", "worker">>
    /\ ProductionKey(LateAliasIdentity) =
         <<"111111111111", "us-east-1", "lambda", "function", "worker", "live">>
    /\ ProductionKey(LateOtherVersionIdentity) =
         <<"111111111111", "us-east-1", "lambda", "function", "worker", "8">>
    /\ ProductionKey(LateOtherAccountIdentity) =
         <<"222222222222", "us-east-1", "lambda", "function", "worker", "7">>
    /\ ProductionKey(LateOtherRegionIdentity) =
         <<"111111111111", "us-west-2", "lambda", "function", "worker", "7">>
    /\ ProductionKey(LateOtherKindIdentity) =
         <<"111111111111", "us-east-1", "lambda", "layer", LateOtherKindArn>>
    /\ ProductionKey(LateIdentity) = ProductionKey(QualifiedBareIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherVersionIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(BareNameIdentity)
    /\ \A id \in {"late-version", "late-bare", "late-alias", "late-other-version"} :
         LambdaFamily(ResourceIdentity(id)) = RequestedFamily("late")
    /\ ResourceFamily("late-other-account") # RequestedFamily("late")
    /\ ResourceFamily("late-other-region") # RequestedFamily("late")
    /\ ResourceFamily("late-other-kind") # RequestedFamily("late")
    /\ ResourceIdentity("late-other-account") # NoIdentity
    /\ ResourceIdentity("late-other-region") # NoIdentity
    /\ LambdaFamily(ResourceIdentity("late-other-account")) # RequestedFamily("late")
    /\ LambdaFamily(ResourceIdentity("late-other-region")) # RequestedFamily("late")
    /\ ResourceIdentity("ambiguous-one") = ResourceIdentity("ambiguous-two")

NormalizedIdentitySeparation ==
    /\ LateIdentity # LateBareIdentity
    /\ LateIdentity # LateAliasIdentity
    /\ LateIdentity # LateOtherVersionIdentity
    /\ LateIdentity # LateOtherAccountIdentity
    /\ LateIdentity # LateOtherRegionIdentity
    /\ LateIdentity # LateOtherKindIdentity
    /\ ProductionKey(LateIdentity) # ProductionKey(LateBareIdentity)
    /\ ProductionKey(LateBareIdentity) =
         <<"111111111111", "us-east-1", "lambda", "function", "worker">>
    /\ ProductionKey(LateIdentity) # ProductionKey(LateAliasIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherKindIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherVersionIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherAccountIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherRegionIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherKindIdentity)

UnqualifiedLambdaArnMatchesBare ==
    ProductionKey(LateBareIdentity) = ProductionKey(BareNameIdentity)

QualifiedRepresentationsMatchPrecisely ==
    /\ ProductionKey(LateIdentity) = ProductionKey(QualifiedBareIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(BareNameIdentity)
    /\ ProductionKey(LateIdentity) # ProductionKey(LateOtherVersionIdentity)

QualifiedIdentityDoesNotAliasBare ==
    /\ RequestedIdentity("late").qualifier.present
    /\ RequestedIdentity("late").qualifier.value = "7"
    /\ ~ResourceIdentity("late-bare").qualifier.present
    /\ ProductionKey(ResourceIdentity("late-bare")) # ProductionKey(RequestedIdentity("late"))
    /\ \A job \in JobSet(Scenario) :
         (job = "late" /\ "late-bare" \in observed[job]) =>
             /\ "late-bare" \notin Matching(job, observed[job])
             /\ published[job] # "late-bare"

ScopedObservationSound ==
    /\ \A job \in JobSet(Scenario) : observed[job] \subseteq catalog
    /\ \A job \in JobSet(Scenario) : observed[job] \subseteq ScopeResources(job, catalog)

QueueUntilResolved == queue = {job \in JobSet(Scenario) : published[job] = NoTarget}

PublicationSound ==
    \A job \in JobSet(Scenario) :
        IF published[job] = NoTarget
        THEN publicationCount[job] = 0 /\ publishCalls[job] = 0
        ELSE
            /\ published[job] \in observed[job]
            /\ ResourceIdentity(published[job]) = RequestedIdentity(job)
            /\ Cardinality(Matching(job, observed[job])) = 1
            /\ scope[job] = "resolved"
            /\ result[job] = "resolved"
            /\ publicationCount[job] = 1
            /\ publishCalls[job] \in {1, 2}
            /\ job \notin queue

CompleteScopeRequired ==
    \A job \in JobSet(Scenario) :
        (scope[job] = "resolved") =>
            /\ Cardinality(Matching(job, observed[job])) = 1
            /\ MissingMatches(job, observed[job], catalog) = {}
            /\ published[job] \in Matching(job, observed[job])

AmbiguityStaysUnresolved ==
    \A job \in JobSet(Scenario) :
        (scope[job] = "complete" /\ Cardinality(Matching(job, observed[job])) > 1) =>
            /\ result[job] = "ambiguous"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

IncompleteResultStaysPending ==
    \A job \in JobSet(Scenario) :
        scope[job] = "open" => result[job] = "pending"

PartialScopeStaysPending ==
    \A job \in JobSet(Scenario) :
        (scope[job] = "open" /\ Matching(job, observed[job]) # {}) =>
            /\ result[job] = "pending"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

FailureResponseLeavesIndexPending ==
    \A job \in JobSet(Scenario) :
        response.job = job /\ response.status = "rejected" =>
            /\ result[job] = "pending"
            /\ published[job] = NoTarget
            /\ job \in queue

RejectedStateRetained ==
    /\ rejectedSeen \subseteq JobSet(Scenario)
    /\ (response.status \in {"rejected", "stale"} => response.job \in rejectedSeen)
    /\ (previousResponse.status \in {"rejected", "stale"} => previousResponse.job \in rejectedSeen)

RejectedHistoryMonotonic == rejectedSeen \subseteq rejectedSeen'

AbsenceStaysUnresolved ==
    \A job \in JobSet(Scenario) :
        (scope[job] = "complete" /\ Matching(job, observed[job]) = {}) =>
            /\ result[job] = "unresolved"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

AbsenceRequiresCompleteObservation ==
    \A job \in JobSet(Scenario) :
        job \in noMatchSeen =>
            /\ scope[job] = "complete"
            /\ result[job] = "unresolved"
            /\ MissingMatches(job, observed[job], catalog) = {}

SingleMatchingCandidateWithMissingDuplicateStaysUnresolved ==
    \A job \in JobSet(Scenario) :
        (scope[job] = "complete"
         /\ Cardinality(Matching(job, observed[job])) = 1
         /\ MissingMatches(job, observed[job], catalog) # {}) =>
            /\ result[job] = "unresolved"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

AbsenceIsTerminal ==
    \A job \in JobSet(Scenario) :
        retiredResult[job] = "unresolved" /\ job \in retiredNoMatchSeen =>
            /\ scope[job] = "open"
            /\ result[job] = "pending"
            /\ observed[job] = {}
            /\ job \in queue
            /\ job \in rejectedSeen
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

AbsenceTerminal ==
    \A job \in noMatchSeen :
        /\ scope[job] = "complete"
        /\ Matching(job, observed[job]) = {}
        /\ MissingMatches(job, observed[job], catalog) = {}
        /\ result[job] = "unresolved"
        /\ job \in queue
        /\ published[job] = NoTarget
        /\ publicationCount[job] = 0

CompleteScopeResultSound ==
    \A job \in JobSet(Scenario) :
        scope[job] = "complete" =>
            LET candidates == Matching(job, observed[job])
                missingMatches == MissingMatches(job, observed[job], catalog)
            IN result[job] = IF Cardinality(candidates) > 1
                             THEN "ambiguous"
                             ELSE IF missingMatches # {} \/ candidates = {}
                                  THEN "unresolved" ELSE "resolved"

MalformedTraceEvidenceRetained ==
    /\ (Scenario = "order" =>
        /\ CandidateRecords("late") =
            <<CandidateRecord(2, "late-alias"), CandidateRecord(1, "late-bare")>>
        /\ "late-alias" \in observed["late"]
        /\ "late-bare" \in observed["late"])
    /\ (Scenario = "identity-conflict" =>
        /\ CandidateRecords("late") =
            <<CandidateRecord(1, "late-bare"), CandidateRecord(1, "late-alias")>>
        /\ SourcePosition("late-bare") # SourcePosition("late-alias")
        /\ "late-bare" \in observed["late"]
        /\ "late-alias" \in observed["late"])

RecoveryPreservesQueue ==
    /\ noMatchSeen \subseteq queue \cup {job \in JobSet(Scenario) : published[job] # NoTarget}
    /\ \A job \in JobSet(Scenario) :
         retiredResult[job] # "none" /\ published[job] = NoTarget => job \in queue

TerminalOutcomeRetained ==
    /\ \A job \in JobSet(Scenario) : retiredResult[job] = "none" => retiredGeneration[job] = 0

RecoveryUsesResetIndex ==
    /\ resetUsed => indexGeneration = 2
    /\ \A job \in JobSet(Scenario) : retiredResult[job] # "none" =>
        /\ retiredGeneration[job] = 1
        /\ IF retiredResult[job] = "resolved"
           THEN resetUsed
           ELSE retiredResult[job] \in {"unresolved", "ambiguous"}
                /\ (job \in retiredNoMatchSeen => retiredResult[job] = "unresolved")
        /\ resetUsed
        /\ indexGeneration = 2

PublicationAtMostOnce ==
    /\ \A job \in JobSet(Scenario) : publicationCount[job] <= 1
    /\ \A job \in JobSet(Scenario) : publishCalls[job] <= 2
    /\ \A job \in JobSet(Scenario) : publishCalls[job] = 2 => publicationCount[job] = 1

IndexReopenedOnlyAfterReset ==
    \A job \in JobSet(Scenario) :
        retiredResult[job] # "none" /\ scope[job] = "open" =>
            /\ result[job] = "pending"
            /\ resetUsed
            /\ retiredResult[job] \in {"resolved", "unresolved", "ambiguous"}
NoStaleSuccessfulOutput ==
    IF response.status = "resolved"
    THEN /\ response.job \in JobSet(Scenario)
         /\ response.target = published[response.job]
         /\ response.target # NoTarget
    ELSE response.target = NoTarget
StaleGenerationPreservesPriorResult ==
    response.status = "stale" =>
        /\ indexGeneration = 1
        /\ result["late"] = "resolved"
        /\ published["late"] # NoTarget
        /\ previousResponse.status = "resolved"
        /\ previousResponse.target = published["late"]
        /\ response.target = NoTarget
ResetReopensWithoutPublishedResult ==
    /\ Scenario \in {"reset", "absence-after-success"}
    /\ resetUsed /\ scope["late"] = "open" =>
        /\ result["late"] = "pending"
        /\ published["late"] = NoTarget
        /\ publicationCount["late"] = 0
        /\ "late" \in queue

AttemptBound == attempts \in [JobSet(Scenario) -> 1..MaxAttempts]

OmittedTargetCompleteUnresolved ==
    \A job \in JobSet(Scenario) :
        (job = "late" /\ "late-version" \in catalog
         /\ "late-version" \notin observed[job]
         /\ scope[job] = "complete" /\ Matching(job, observed[job]) = {}) =>
            /\ result[job] = "unresolved"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

OmittedTargetWitness ==
    /\ Scenario = "happy"
    /\ SourcePosition("late-version") = 0
    /\ SourcePosition("late-bare") = 1
    /\ "late-version" \in catalog
    /\ "late-version" \notin observed["late"]
    /\ MissingMatches("late", observed["late"], catalog) = {"late-version"}
    /\ Matching("late", observed["late"]) = {}
    /\ scope["late"] = "complete"
    /\ result["late"] = "unresolved"
    /\ "late" \in queue
    /\ published["late"] = NoTarget
    /\ publicationCount["late"] = 0
    /\ response.job = "late"
    /\ response.status = "unresolved"
    /\ response.target = NoTarget

HiddenDuplicateWitness ==
    /\ Scenario = "edge"
    /\ published["late"] = "late-version"
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ previousResponse.target = "late-version"
    /\ "ambiguous-one" \in observed["ambiguous"]
    /\ "ambiguous-two" \notin observed["ambiguous"]
    /\ "ambiguous-two" \in catalog
    /\ MissingMatches("ambiguous", observed["ambiguous"], catalog) = {"ambiguous-two"}
    /\ Matching("ambiguous", observed["ambiguous"]) = {"ambiguous-one"}
    /\ scope["ambiguous"] = "complete"
    /\ result["ambiguous"] = "unresolved"
    /\ "ambiguous" \in queue
    /\ published["ambiguous"] = NoTarget
    /\ publicationCount["ambiguous"] = 0
    /\ response.job = "ambiguous"
    /\ response.status = "unresolved"
    /\ response.target = NoTarget
OmittedTargetAfterSuccessWitness ==
    /\ Scenario = "failure"
    /\ published["late"] = "late-version"
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ previousResponse.target = "late-version"
    /\ "ambiguous-one" \in catalog
    /\ "ambiguous-one" \notin observed["ambiguous"]
    /\ MissingMatches("ambiguous", observed["ambiguous"], catalog) = {"ambiguous-one"}
    /\ Matching("ambiguous", observed["ambiguous"]) = {}
    /\ scope["ambiguous"] = "complete"
    /\ result["ambiguous"] = "unresolved"
    /\ "ambiguous" \in queue
    /\ published["ambiguous"] = NoTarget
    /\ publicationCount["ambiguous"] = 0
    /\ response.job = "ambiguous"
    /\ response.status = "unresolved"
    /\ response.target = NoTarget

NotReachedHiddenDuplicate == ~HiddenDuplicateWitness

NoMatchingCandidateStaysUnresolved ==
    \A job \in JobSet(Scenario) :
        (scope[job] = "complete" /\ Matching(job, observed[job]) = {}) =>
            /\ result[job] = "unresolved"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0

OmittedTargetAfterSuccessInvariant ==
    \A job \in JobSet(Scenario) :
        (job = "ambiguous"
         /\ previousResponse.job = "late"
         /\ previousResponse.status = "resolved"
         /\ scope[job] = "complete"
         /\ MissingMatches(job, observed[job], catalog) # {}
         /\ Matching(job, observed[job]) = {}) =>
            /\ result[job] = "unresolved"
            /\ job \in queue
            /\ published[job] = NoTarget
            /\ publicationCount[job] = 0
            /\ response.job = job
            /\ response.status = "unresolved"
            /\ response.target = NoTarget

OmittedTargetAfterSuccessWitnessEstablished ==
    OmittedTargetAfterSuccessWitness
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ response.job = "ambiguous"
    /\ response.status = "unresolved"
    /\ response.target = NoTarget

HappyWitness ==
    /\ "late" \in JobSet(Scenario)
    /\ published["late"] = "late-version"
    /\ CandidateRecords("late") = <<CandidateRecord(0, "late-version"),
                                     CandidateRecord(1, "late-bare"),
                                     CandidateRecord(2, "late-alias"),
                                     CandidateRecord(3, "late-other-version")>>
    /\ scope["late"] = "resolved"
    /\ result["late"] = "resolved"
    /\ publicationCount["late"] = 1
    /\ publishCalls["late"] = 2
    /\ "late-bare" \in observed["late"]
    /\ Matching("late", observed["late"]) = {"late-version"}
    /\ response.job = "late"
    /\ response.status = "resolved"
    /\ response.target = "late-version"

FailureWitness ==
    /\ "late" \in JobSet(Scenario)
    /\ "ambiguous" \in JobSet(Scenario)
    /\ "ambiguous" \in rejectedSeen
    /\ response.status = "rejected"
    /\ response.target = NoTarget
    /\ published["late"] = "late-version"
    /\ publicationCount["late"] = 1
    /\ scope["ambiguous"] = "open"
    /\ result["ambiguous"] = "pending"
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ previousResponse.target = "late-version"
    /\ "ambiguous" \in queue
    /\ published["ambiguous"] = NoTarget
    /\ response.job = "ambiguous"
    /\ response.status = "rejected"
    /\ response.target = NoTarget

EdgeWitness ==
    /\ "late" \in JobSet(Scenario)
    /\ "ambiguous" \in JobSet(Scenario)
    /\ CandidateRecords("ambiguous") = <<CandidateRecord(12, "ambiguous-one"),
                                           CandidateRecord(13, "ambiguous-two")>>
    /\ published["late"] = "late-version"
    /\ publicationCount["late"] = 1
    /\ scope["ambiguous"] = "complete"
    /\ Cardinality(Matching("ambiguous", observed["ambiguous"])) = 2
    /\ result["ambiguous"] = "ambiguous"
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ previousResponse.target = "late-version"
    /\ "ambiguous" \in queue
    /\ published["ambiguous"] = NoTarget
    /\ response.job = "ambiguous"
    /\ response.status = "ambiguous"
    /\ response.target = NoTarget

PartialWitness ==
    /\ "late" \in JobSet(Scenario)
    /\ "ambiguous" \in JobSet(Scenario)
    /\ published["late"] = "late-version"
    /\ scope["ambiguous"] = "open"
    /\ result["ambiguous"] = "pending"
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ previousResponse.target = "late-version"
    /\ "ambiguous" \in queue
    /\ published["ambiguous"] = NoTarget
    /\ response.job = "ambiguous"
    /\ response.status = "pending"
    /\ response.target = NoTarget

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ "recovery" \in JobSet(Scenario)
    /\ resetUsed
    /\ "recovery" \in rejectedSeen
    /\ "recovery" \in retiredNoMatchSeen
    /\ RecoveryUsesResetIndex
    /\ indexGeneration = 2
    /\ retiredGeneration["recovery"] = 1
    /\ retiredResult["recovery"] = "unresolved"
    /\ "recovery" \in rejectedSeen
    /\ "recovery-version" \in observed["recovery"]
    /\ published["recovery"] = "recovery-version"
    /\ scope["recovery"] = "resolved"
    /\ result["recovery"] = "resolved"
    /\ publicationCount["recovery"] = 1
    /\ attempts["recovery"] > 1

AbsenceWitness ==
    /\ Scenario = "absence"
    /\ traceStep = 4
    /\ observed["late"] = {"late-bare", "late-alias", "late-other-version"}
    /\ Matching("late", observed["late"]) = {}
    /\ MissingMatches("late", observed["late"], catalog) = {}
    /\ "late" \in noMatchSeen
    /\ result["late"] = "unresolved"
    /\ "late-version" \notin catalog
    /\ scope["late"] = "complete"
    /\ "late" \in queue
    /\ published["late"] = NoTarget
    /\ publicationCount["late"] = 0
    /\ response.job = "late"
    /\ response.status = "unresolved"
    /\ response.target = NoTarget

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedPartial == ~PartialWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedAbsence == ~AbsenceWitness

ReferenceBoundWitness ==
    /\ Scenario = "bound"
    /\ traceStep = 1
    /\ response.job = "late"
    /\ response.status = "rejected"
    /\ "late" \in rejectedSeen
    /\ MAX_REFERENCES = 256
    /\ MAX_REFERENCES + 1 > MAX_REFERENCES

NotReachedReferenceBound == ~ReferenceBoundWitness

AbsenceAfterSuccessWitness ==
    /\ Scenario = "absence-after-success"
    /\ retiredResult["late"] = "resolved"
    /\ traceStep = 8
    /\ "late" \in rejectedSeen
    /\ resetUsed
    /\ retiredGeneration["late"] = 1
    /\ previousResponse.job = "late"
    /\ published["late"] = NoTarget
    /\ publicationCount["late"] = 0
    /\ scope["late"] = "complete"
    /\ result["late"] = "unresolved"
    /\ observed["late"] = {}
    /\ Matching("late", observed["late"]) = {}
    /\ MissingMatches("late", observed["late"], catalog) = {}
    /\ "late" \in noMatchSeen
    /\ previousResponse.job = "late"
    /\ previousResponse.status = "resolved"
    /\ previousResponse.target = "late-version"
    /\ response.job = "late"
    /\ response.status = "unresolved"
    /\ response.target = NoTarget

MalformedOrderWitness ==
    /\ Scenario = "order"
    /\ traceStep = 3
    /\ MalformedTraceEvidenceRetained
    /\ CandidateSequenceOutOfOrder(CandidateRecords("late"))
    /\ sequenceError["late"] = "order"
    /\ "late" \in rejectedSeen
    /\ scope["late"] = "open"
    /\ result["late"] = "pending"
    /\ published["late"] = NoTarget
    /\ response.job = "late"
    /\ response.status = "rejected"
    /\ response.target = NoTarget

ConflictingPositionWitness ==
    /\ Scenario = "identity-conflict"
    /\ traceStep = 3
    /\ MalformedTraceEvidenceRetained
    /\ CandidateSequenceHasConflict(CandidateRecords("late"))
    /\ sequenceError["late"] = "identity-conflict"
    /\ "late" \in rejectedSeen
    /\ scope["late"] = "open"
    /\ result["late"] = "pending"
    /\ published["late"] = NoTarget
    /\ response.job = "late"
    /\ response.status = "rejected"
    /\ response.target = NoTarget


ResetWitness ==
    /\ Scenario = "reset"
    /\ traceStep = 9
    /\ response.job = "late"
    /\ response.status = "resolved"
    /\ response.target = "late-version"
    /\ retiredResult["late"] = "resolved"
    /\ retiredGeneration["late"] = 1
    /\ resetUsed
    /\ "late" \in rejectedSeen
    /\ indexGeneration = 2
    /\ "late" \notin queue
    /\ catalog = {"late-version"}
    /\ CandidateRecords("late") = <<CandidateRecord(0, "late-version")>>
    /\ observed["late"] = {"late-version"}
    /\ published["late"] = "late-version"
    /\ publicationCount["late"] = 1
    /\ scope["late"] = "resolved"
    /\ result["late"] = "resolved"

NotReachedOrder == ~MalformedOrderWitness
NotReachedIdentityConflict == ~ConflictingPositionWitness
NotReachedReset == ~ResetWitness
NotReachedAbsenceAfterSuccess == ~AbsenceAfterSuccessWitness

NotReachedOmittedTarget == ~OmittedTargetWitness
NotReachedOmittedTargetAfterSuccess == ~OmittedTargetAfterSuccessWitnessEstablished

====
