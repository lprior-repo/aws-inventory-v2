---- MODULE AssessmentAio13 ----
EXTENDS Naturals, FiniteSets

CONSTANT Scenario
AllScenarios == {"happy", "failure", "edge", "mapping", "ambiguous", "mixed", "empty-scope"}
ASSUME Scenario \subseteq AllScenarios /\ Scenario # {}
ScenarioIncludes(value) == value \in Scenario

NoSelector == [none |-> TRUE]
SomeSelector(id) == [some |-> id]
Resource(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]
Notice(service, feature, selector) ==
    [service |-> service, feature |-> feature, selector |-> selector]

Source == Resource("123456789012", "us-east-1", "AWS::Lambda::Function", "source")
Affected == Resource("123456789012", "us-east-1", "AWS::EC2::Volume", "vol-1")
Neighbor == Resource("123456789012", "us-west-2", "AWS::EC2::Volume", "vol-10")
OtherAccount == Resource("210987654321", "us-east-1", "AWS::EC2::Volume", "vol-2")
DuplicateIdentity == Resource("210987654321", "us-west-1", "AWS::EC2::Volume", "vol-1")
AccountDuplicate == Resource("210987654321", "us-east-1", "AWS::EC2::Volume", "vol-1")
WrongKind == Resource("123456789012", "us-east-1", "AWS::EC2::Instance", "vol-1")
WildcardNotice == Notice("ec2", "v1", NoSelector)
DuplicateNotice == Notice("ec2", "v1", SomeSelector(Affected.id))
AmbiguousNotice == Notice("ec2", "v1", SomeSelector(Affected.id))
HappySelectorIds == {Affected.id, Neighbor.id}
HappyNoticeFor(resource_id) == Notice("ec2", "v1", SomeSelector(resource_id))
HappyNotices == {HappyNoticeFor(resource_id) : resource_id \in HappySelectorIds}
Resources == {Source, Affected, Neighbor, OtherAccount, DuplicateIdentity, AccountDuplicate, WrongKind}

Relationship == "attached-to"
AffectedEdge == [from |-> Source, to |-> Affected, relation |-> Relationship]
NeighborEdge == [from |-> Source, to |-> Neighbor, relation |-> Relationship]
OtherAccountEdge == [from |-> Source, to |-> OtherAccount, relation |-> Relationship]
WrongKindEdge == [from |-> Source, to |-> WrongKind, relation |-> Relationship]
AccountDuplicateEdge == [from |-> Source, to |-> AccountDuplicate, relation |-> Relationship]
Edges == {AffectedEdge, NeighborEdge, OtherAccountEdge, WrongKindEdge, AccountDuplicateEdge}
UnresolvedAffected == [from |-> Source, relation |-> Relationship, claim |-> "unresolved",
                       resolution |-> "unresolved",
                       target |-> [account |-> Affected.account,
                                   region |-> Affected.region,
                                   kind |-> Affected.kind,
                                   value |-> Affected.id],
                       candidates |-> {}]
UnresolvedValues == {UnresolvedAffected}
AmbiguousAffected == [from |-> Source, relation |-> Relationship, claim |-> "ambiguous",
                      resolution |-> "verified",
                      target |-> [account |-> Affected.account,
                                  region |-> Affected.region,
                                  kind |-> Affected.kind,
                                  value |-> Affected.id],
                      candidates |-> {Affected, DuplicateIdentity}]
UnverifiedAmbiguousAffected == [from |-> Source, relation |-> Relationship,
    claim |-> "ambiguous", resolution |-> "unverified",
    target |-> [account |-> Affected.account, region |-> Affected.region,
                 kind |-> Affected.kind, value |-> Affected.id],
    candidates |-> {Affected, DuplicateIdentity}]
AmbiguousValues == {AmbiguousAffected}
UnverifiedAmbiguousValues == {UnverifiedAmbiguousAffected}
EvidenceReferences == UNION {UnresolvedValues, AmbiguousValues, UnverifiedAmbiguousValues}

FailureNotice == Notice("ec2", "v1", SomeSelector(Affected.id))
EdgeNotice == Notice("ec2", "v1", SomeSelector(Neighbor.id))
Notices == HappyNotices \cup {FailureNotice, EdgeNotice, DuplicateNotice, AmbiguousNotice}
CoverageValues == {"complete", "partial"}
Statuses == {"idle", "impacted", "unresolved", "unverified", "ambiguous", "clear-scope", "incomplete", "unmapped"}
ReferenceStates == {"complete", "unresolved", "unverified", "ambiguous"}

NoResult == [status |-> "idle", referenceState |-> "complete", impacts |-> {}, unresolved |-> {},
             unverifiedClaims |-> {}, ambiguousClaims |-> {}, ambiguity |-> {}]
selector_matches(notice, resource) ==
    IF notice.selector = NoSelector THEN TRUE
    ELSE resource.id = notice.selector.some
MatchingEdges(notice, indexed) ==
    {edge \in indexed : edge.relation = Relationship
        /\ edge.to.kind = "AWS::EC2::Volume"
        /\ selector_matches(notice, edge.to)}
MatchingUnresolved(notice, refs) ==
    {ref \in refs : ref.claim = "unresolved" /\ ref.relation = Relationship
        /\ ref.target.kind = "AWS::EC2::Volume"
        /\ selector_matches(notice, Resource(ref.target.account, ref.target.region,
                                              ref.target.kind, ref.target.value))}
MatchingAmbiguous(notice, refs) ==
    {ref \in refs : ref.claim = "ambiguous" /\ ref.resolution = "verified"
        /\ ref.relation = Relationship /\ ref.target.kind = "AWS::EC2::Volume"
        /\ selector_matches(notice, Resource(ref.target.account, ref.target.region,
                                              ref.target.kind, ref.target.value))}
MatchingUnverified(notice, refs) ==
    {ref \in refs : ref.claim = "ambiguous" /\ ref.resolution = "unverified"
        /\ ref.relation = Relationship /\ ref.target.kind = "AWS::EC2::Volume"
        /\ selector_matches(notice, Resource(ref.target.account, ref.target.region,
                                              ref.target.kind, ref.target.value))}
MergedReferenceState(notice, refs) ==
    IF MatchingUnresolved(notice, refs) # {} THEN "unresolved"
    ELSE IF MatchingUnverified(notice, refs) # {} THEN "unverified"
    ELSE IF MatchingAmbiguous(notice, refs) # {} THEN "ambiguous"
    ELSE "complete"
RelevantTargets(notice, observed) ==
    {resource \in observed : resource.kind = "AWS::EC2::Volume"
        /\ selector_matches(notice, resource)}
CandidateTargets(notice, observed) == RelevantTargets(notice, observed)
Assess(notice, indexed, refs, coverage, completeScopes, observed) ==
    LET matches == MatchingEdges(notice, indexed)
        uncertain == MatchingUnresolved(notice, refs)
        unverifiedClaims == MatchingUnverified(notice, refs)
        ambiguousClaims == MatchingAmbiguous(notice, refs)
        referenceState == MergedReferenceState(notice, refs)
        identities == {edge.to : edge \in matches}
        candidates == CandidateTargets(notice, observed)
        collision == notice.selector # NoSelector /\ Cardinality(candidates) > 1
        impacts == IF collision \/ referenceState # "complete" THEN {} ELSE identities
        ambiguity == IF collision THEN candidates
                     ELSE UNION {ref.candidates : ref \in ambiguousClaims}
        applicableTargets == RelevantTargets(notice, observed)
        scopeComplete == applicableTargets # {} /\ applicableTargets \ completeScopes = {}
        status == IF uncertain # {} THEN "unresolved"
                  ELSE IF referenceState = "unverified" THEN "unverified"
                  ELSE IF ambiguousClaims # {} THEN "ambiguous"
                  ELSE IF collision THEN "ambiguous"
                  ELSE IF impacts # {} THEN "impacted"
                  ELSE IF applicableTargets = {} THEN "incomplete"
                  ELSE IF coverage = "complete" /\ scopeComplete THEN "clear-scope"
                  ELSE "incomplete"
    IN [status |-> status, referenceState |-> referenceState, impacts |-> impacts,
        unresolved |-> uncertain, unverifiedClaims |-> unverifiedClaims,
        ambiguousClaims |-> ambiguousClaims, ambiguity |-> ambiguity]

HappyObserved == {Source, Affected, Neighbor, WrongKind}
FailureObserved == {Source, Affected}
EdgeObserved == {Source, Neighbor}
DuplicateObserved == {Source, Affected, DuplicateIdentity}
WildcardObserved == {Source, Affected, Neighbor, OtherAccount}
FailureFirst == Assess(FailureNotice, {AffectedEdge}, {}, "complete", {}, FailureObserved)
FailureResult == Assess(FailureNotice, {}, {UnresolvedAffected}, "complete", {Affected}, FailureObserved)
AmbiguousObserved == {Source, Affected}
AmbiguousFirst == Assess(AmbiguousNotice, {AffectedEdge}, {}, "complete", {Affected}, AmbiguousObserved)
AmbiguousResult == Assess(AmbiguousNotice, {}, {AmbiguousAffected}, "complete", {Affected}, AmbiguousObserved)
MixedResult == Assess(AmbiguousNotice, {}, {AmbiguousAffected, UnverifiedAmbiguousAffected},
                      "complete", {Affected}, AmbiguousObserved)
NonAuthoritativeEmptyScopeResult == Assess(AmbiguousNotice, {}, {},
                                           "complete", {}, AmbiguousObserved)
AuthoritativeEmptyScopeResult == Assess(AmbiguousNotice, {}, {},
                                        "complete", {Affected}, AmbiguousObserved)
EdgeFirst == Assess(EdgeNotice, {NeighborEdge}, {}, "partial", {}, EdgeObserved)
EdgeResult == Assess(EdgeNotice, {}, {}, "complete", {Neighbor}, EdgeObserved)
DuplicateIdentityResult == Assess(DuplicateNotice, {AffectedEdge}, {}, "complete", {Affected, DuplicateIdentity}, DuplicateObserved)
AccountCollisionObserved == {Source, Affected, AccountDuplicate}
AccountCollisionResult == Assess(DuplicateNotice, {AffectedEdge, AccountDuplicateEdge}, {}, "partial", {}, AccountCollisionObserved)
WildcardResult == Assess(WildcardNotice, {AffectedEdge, NeighborEdge, OtherAccountEdge}, {}, "complete", {}, WildcardObserved)

BaseMapping == [service |-> "ec2", feature |-> "v1", relation |-> Relationship,
                direction |-> "to", kind |-> "AWS::EC2::Volume"]
WrongServiceMapping == [service |-> "s3", feature |-> "v1", relation |-> Relationship,
                        direction |-> "to", kind |-> "AWS::EC2::Volume"]
WrongVersionMapping == [service |-> "ec2", feature |-> "v2", relation |-> Relationship,
                        direction |-> "to", kind |-> "AWS::EC2::Volume"]
WrongRelationMapping == [service |-> "ec2", feature |-> "v1", relation |-> "detached-from",
                         direction |-> "to", kind |-> "AWS::EC2::Volume"]
WrongDirectionMapping == [service |-> "ec2", feature |-> "v1", relation |-> Relationship,
                          direction |-> "from", kind |-> "AWS::EC2::Volume"]
WrongKindMapping == [service |-> "ec2", feature |-> "v1", relation |-> Relationship,
                     direction |-> "to", kind |-> "AWS::EC2::Instance"]
MappingVariants == {WrongServiceMapping, WrongVersionMapping, WrongRelationMapping,
                    WrongDirectionMapping, WrongKindMapping}
MappingChoices == {BaseMapping, WrongServiceMapping, WrongVersionMapping,
                   WrongRelationMapping, WrongDirectionMapping, WrongKindMapping}
AssessMapping(notice, mapping, indexed, refs, coverage, completeScopes, observed) ==
    IF mapping.service # notice.service \/ mapping.feature # notice.feature
    THEN [status |-> "unmapped", referenceState |-> "complete", impacts |-> {}, unresolved |-> {},
          unverifiedClaims |-> {}, ambiguousClaims |-> {}, ambiguity |-> {}]
    ELSE IF mapping.relation # Relationship \/ mapping.direction # "to"
            \/ mapping.kind # "AWS::EC2::Volume"
    THEN [status |-> "incomplete", referenceState |-> "complete", impacts |-> {}, unresolved |-> {},
          unverifiedClaims |-> {}, ambiguousClaims |-> {}, ambiguity |-> {}]
    ELSE Assess(notice, indexed, refs, coverage, completeScopes, observed)
MappingMismatchResult == AssessMapping(DuplicateNotice, WrongServiceMapping,
    {AffectedEdge}, {}, "complete", {Affected}, {Source, Affected})
MappingResult(mapping) ==
    AssessMapping(DuplicateNotice, mapping, {AffectedEdge}, {}, "complete",
                  {Affected}, {Source, Affected})
MappingSafety ==
    \A mapping \in MappingVariants :
        LET result == MappingResult(mapping)
        IN result.impacts = {}
            /\ result.ambiguity = {}
            /\ result.status \in {"unmapped", "incomplete"}
CorrectMappingResult == AssessMapping(DuplicateNotice, BaseMapping, {AffectedEdge}, {},
                                      "complete", {Affected}, {Source, Affected})
CorrectMappingProducesImpact ==
    CorrectMappingResult.status = "impacted"
        /\ CorrectMappingResult.impacts = {Affected}
        /\ CorrectMappingResult.ambiguity = {}
        /\ CorrectMappingResult.unresolved = {}
MappingMismatchStatusIsUnmapped ==
    AssessMapping(DuplicateNotice, WrongServiceMapping, {AffectedEdge}, {},
                  "complete", {Affected}, {Source, Affected}).status = "unmapped"
        /\ AssessMapping(DuplicateNotice, WrongVersionMapping, {AffectedEdge}, {},
                         "complete", {Affected}, {Source, Affected}).status = "unmapped"
MappingRelationMismatchCannotClaimClear ==
    AssessMapping(DuplicateNotice, WrongRelationMapping, {AffectedEdge}, {},
                  "complete", {Affected}, {Source, Affected}).status = "incomplete"
        /\ AssessMapping(DuplicateNotice, WrongRelationMapping, {AffectedEdge}, {},
                         "complete", {Affected}, {Source, Affected}).impacts = {}
MappingDirectionMismatchCannotClaimClear ==
    AssessMapping(DuplicateNotice, WrongDirectionMapping, {AffectedEdge}, {},
                  "complete", {Affected}, {Source, Affected}).status = "incomplete"
        /\ AssessMapping(DuplicateNotice, WrongDirectionMapping, {AffectedEdge}, {},
                         "complete", {Affected}, {Source, Affected}).impacts = {}
MappingKindMismatchCannotClaimClear ==
    AssessMapping(DuplicateNotice, WrongKindMapping, {AffectedEdge}, {},
                  "complete", {Affected}, {Source, Affected}).status = "incomplete"
        /\ AssessMapping(DuplicateNotice, WrongKindMapping, {AffectedEdge}, {},
                         "complete", {Affected}, {Source, Affected}).impacts = {}
AccountCollisionResultIsAmbiguous ==
    AccountCollisionResult.status = "ambiguous"
        /\ AccountCollisionResult.impacts = {}
        /\ AccountCollisionResult.ambiguity = {Affected, AccountDuplicate}

VARIABLES phase, attempt, notice, mapping, mappingMode, index, unresolved, coverage, completeScopes, observed, result, published, firstResult, adverseResult
vars == <<phase, attempt, notice, mapping, mappingMode, index, unresolved, coverage, completeScopes, observed, result, published, firstResult, adverseResult>>

Init ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ notice = NoSelector
    /\ mapping = BaseMapping
    /\ mappingMode = FALSE
    /\ index = {}
    /\ unresolved = {}
    /\ coverage = "partial"
    /\ completeScopes = {}
    /\ observed = {}
    /\ result = NoResult
    /\ published = NoResult
    /\ firstResult = NoResult
    /\ adverseResult = NoResult

BeginHappy ==
    /\ ScenarioIncludes("happy") /\ phase = "idle"
    /\ phase' = "assessing" /\ attempt' = 1
    /\ \E selectedId \in HappySelectorIds :
        /\ notice' = HappyNoticeFor(selectedId)
        /\ mapping' = BaseMapping /\ mappingMode' = FALSE
        /\ index' = {AffectedEdge, NeighborEdge, WrongKindEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {}
    /\ observed' = HappyObserved
    /\ result' = NoResult /\ published' = NoResult
        /\ UNCHANGED <<firstResult, adverseResult>>

BeginFailure ==
    /\ ScenarioIncludes("failure") /\ phase = "idle"
    /\ phase' = "assessing" /\ attempt' = 1
    /\ notice' = FailureNotice /\ mapping' = BaseMapping /\ mappingMode' = FALSE
    /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {}
    /\ observed' = FailureObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>
BeginAmbiguous ==
    /\ ScenarioIncludes("ambiguous") /\ phase = "idle"
    /\ phase' = "assessing" /\ attempt' = 1
    /\ notice' = AmbiguousNotice /\ mapping' = BaseMapping /\ mappingMode' = FALSE
    /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = {Source, Affected}
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

BeginMixed ==
    /\ ScenarioIncludes("mixed") /\ phase = "idle"
    /\ phase' = "assessing" /\ attempt' = 1
    /\ notice' = AmbiguousNotice /\ mapping' = BaseMapping /\ mappingMode' = FALSE
    /\ index' = {} /\ unresolved' = {AmbiguousAffected, UnverifiedAmbiguousAffected}
    /\ coverage' = "complete" /\ completeScopes' = {Affected}
    /\ observed' = AmbiguousObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

BeginEmptyScope ==
    /\ ScenarioIncludes("empty-scope") /\ phase = "idle"
    /\ phase' = "assessing" /\ attempt' = 1
    /\ notice' = AmbiguousNotice /\ mapping' = BaseMapping /\ mappingMode' = FALSE
    /\ index' = {} /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {} /\ observed' = AmbiguousObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

BeginEdge ==
    /\ ScenarioIncludes("edge") /\ phase = "idle"
    /\ phase' = "assessing" /\ attempt' = 1
    /\ notice' = EdgeNotice /\ mapping' = BaseMapping /\ mappingMode' = FALSE
    /\ index' = {NeighborEdge}
    /\ unresolved' = {} /\ coverage' = "partial"
    /\ completeScopes' = {}
    /\ observed' = EdgeObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

BeginMappingSuccess ==
    /\ ScenarioIncludes("mapping") /\ phase = "idle" /\ mappingMode = FALSE
    /\ phase' = "assessing" /\ attempt' = 1
    /\ notice' = DuplicateNotice /\ mapping' = BaseMapping /\ mappingMode' = TRUE
    /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = {Source, Affected}
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

RetryMappingMismatch ==
    /\ ScenarioIncludes("mapping") /\ mappingMode = TRUE /\ phase = "done" /\ attempt = 1
    /\ result = CorrectMappingResult /\ published = CorrectMappingResult
    /\ phase' = "assessing" /\ attempt' = 2
    /\ notice' = DuplicateNotice /\ mapping' = WrongServiceMapping /\ mappingMode' = TRUE
    /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = {Source, Affected}
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

RetryMappingRecovery ==
    /\ ScenarioIncludes("mapping") /\ mappingMode = TRUE /\ phase = "done" /\ attempt = 2
    /\ result = MappingMismatchResult /\ published = MappingMismatchResult
    /\ phase' = "assessing" /\ attempt' = 3
    /\ notice' = DuplicateNotice /\ mapping' = BaseMapping /\ mappingMode' = TRUE
    /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = {Source, Affected}
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<firstResult, adverseResult>>

Evaluate ==
    /\ phase = "assessing"
    /\ phase' = "done"
    /\ result' = IF mappingMode
                    THEN AssessMapping(notice, mapping, index, unresolved, coverage, completeScopes, observed)
                    ELSE Assess(notice, index, unresolved, coverage, completeScopes, observed)
    /\ published' = IF mappingMode
                       THEN AssessMapping(notice, mapping, index, unresolved, coverage, completeScopes, observed)
                       ELSE Assess(notice, index, unresolved, coverage, completeScopes, observed)
    /\ firstResult' = IF attempt = 1 THEN result' ELSE firstResult
    /\ adverseResult' = IF attempt = 2 THEN result' ELSE adverseResult
    /\ UNCHANGED <<attempt, notice, mapping, mappingMode, index, unresolved, coverage, completeScopes, observed>>

RetryUnresolved ==
    /\ ScenarioIncludes("failure") /\ phase = "done" /\ attempt = 1
    /\ result = FailureFirst /\ published = FailureFirst
    /\ phase' = "assessing" /\ attempt' = 2
    /\ notice' = FailureNotice /\ mappingMode' = FALSE /\ index' = {}
    /\ unresolved' = {UnresolvedAffected} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = FailureObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<mapping, firstResult, adverseResult>>

RetryRecovery ==
    /\ ScenarioIncludes("failure") /\ phase = "done" /\ attempt = 2
    /\ result = FailureResult /\ published = FailureResult
    /\ phase' = "assessing" /\ attempt' = 3
    /\ notice' = FailureNotice /\ mappingMode' = FALSE /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = FailureObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<mapping, firstResult, adverseResult>>

RetryAmbiguous ==
    /\ ScenarioIncludes("ambiguous") /\ phase = "done" /\ attempt = 1
    /\ result = AmbiguousFirst /\ published = AmbiguousFirst
    /\ phase' = "assessing" /\ attempt' = 2
    /\ notice' = AmbiguousNotice /\ mappingMode' = FALSE /\ index' = {}
    /\ unresolved' = {AmbiguousAffected} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = AmbiguousObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<mapping, firstResult, adverseResult>>

RetryAmbiguousRecovery ==
    /\ ScenarioIncludes("ambiguous") /\ phase = "done" /\ attempt = 2
    /\ result = AmbiguousResult /\ published = AmbiguousResult
    /\ phase' = "assessing" /\ attempt' = 3
    /\ notice' = AmbiguousNotice /\ mappingMode' = FALSE /\ index' = {AffectedEdge}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Affected}
    /\ observed' = AmbiguousObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<mapping, firstResult, adverseResult>>
RetryCoverage ==
    /\ ScenarioIncludes("edge") /\ phase = "done" /\ attempt = 1
    /\ result = EdgeFirst /\ published = EdgeFirst
    /\ phase' = "assessing" /\ attempt' = 2
    /\ notice' = EdgeNotice /\ mappingMode' = FALSE /\ index' = {}
    /\ unresolved' = {} /\ coverage' = "complete"
    /\ completeScopes' = {Neighbor}
    /\ observed' = EdgeObserved
    /\ result' = NoResult /\ published' = NoResult
    /\ UNCHANGED <<mapping, firstResult, adverseResult>>

TerminalStutter == /\ phase = "done" /\ UNCHANGED vars
Next == BeginHappy \/ BeginFailure \/ BeginEdge \/ BeginMappingSuccess \/ BeginAmbiguous \/ BeginMixed \/ BeginEmptyScope \/ Evaluate \/ RetryUnresolved \/ RetryRecovery \/ RetryCoverage \/ RetryAmbiguous \/ RetryAmbiguousRecovery \/ RetryMappingMismatch \/ RetryMappingRecovery \/ TerminalStutter
ProgressNext == BeginHappy \/ BeginFailure \/ BeginEdge \/ BeginMappingSuccess \/ BeginAmbiguous \/ BeginMixed \/ BeginEmptyScope \/ Evaluate \/ RetryUnresolved \/ RetryRecovery \/ RetryCoverage \/ RetryAmbiguous \/ RetryAmbiguousRecovery \/ RetryMappingMismatch \/ RetryMappingRecovery
Spec == Init /\ [][Next]_vars /\ WF_vars(ProgressNext)

TypeOK ==
    /\ phase \in {"idle", "assessing", "done"}
    /\ attempt \in 0..3
    /\ notice \in {NoSelector} \cup Notices
    /\ mapping \in MappingChoices
    /\ mappingMode \in BOOLEAN
    /\ index \in SUBSET Edges
    /\ unresolved \in SUBSET EvidenceReferences
    /\ coverage \in CoverageValues
    /\ completeScopes \in SUBSET Resources
    /\ observed \in SUBSET Resources
    /\         result = NoResult \/ result \in [status : Statuses, referenceState : ReferenceStates,
            impacts : SUBSET Resources, unresolved : SUBSET EvidenceReferences,
            unverifiedClaims : SUBSET EvidenceReferences,
            ambiguousClaims : SUBSET EvidenceReferences, ambiguity : SUBSET Resources]
    /\ published = NoResult \/ published \in [status : Statuses, referenceState : ReferenceStates,
        impacts : SUBSET Resources, unresolved : SUBSET EvidenceReferences,
        unverifiedClaims : SUBSET EvidenceReferences,
        ambiguousClaims : SUBSET EvidenceReferences, ambiguity : SUBSET Resources]
    /\ firstResult = NoResult \/ firstResult \in [status : Statuses, referenceState : ReferenceStates,
        impacts : SUBSET Resources, unresolved : SUBSET EvidenceReferences,
        unverifiedClaims : SUBSET EvidenceReferences,
        ambiguousClaims : SUBSET EvidenceReferences, ambiguity : SUBSET Resources]
    /\ adverseResult = NoResult \/ adverseResult \in [status : Statuses, referenceState : ReferenceStates,
        impacts : SUBSET Resources, unresolved : SUBSET EvidenceReferences,
        unverifiedClaims : SUBSET EvidenceReferences,
        ambiguousClaims : SUBSET EvidenceReferences, ambiguity : SUBSET Resources]

ModelBounds == Cardinality(Resources) = 7 /\ Cardinality(Edges) = 5
    /\ Cardinality(MappingChoices) = 6 /\ Cardinality(EvidenceReferences) = 3 /\ attempt <= 3
PublicationMatches == (phase = "done" => result = published)
NoStaleResultDuringRetry == (phase = "assessing" /\ attempt > 1 => result = NoResult /\ published = NoResult)
ResultMatchesInput ==
    (phase = "done" =>
        IF mappingMode
        THEN result = AssessMapping(notice, mapping, index, unresolved, coverage, completeScopes, observed)
        ELSE result = Assess(notice, index, unresolved, coverage, completeScopes, observed))
NoImpactWithoutCoverage == (phase = "done" /\ result.status = "clear-scope" => coverage = "complete" /\ completeScopes \cap RelevantTargets(notice, observed) = RelevantTargets(notice, observed) /\ result.impacts = {})
UncertaintyPrecedesImpact == (phase = "done" /\ result.unresolved # {} => result.status = "unresolved" /\ result.impacts = {})
UnverifiedReferencePrecedesImpact ==
    (phase = "done" /\ result.referenceState = "unverified" =>
        result.status = "unverified" /\ result.impacts = {})
AmbiguousIdentityIsExplicit == (phase = "done" /\ result.status = "ambiguous" => result.impacts = {} /\ Cardinality(result.ambiguity) > 1)
UnresolvedReferencePrecedesImpact ==
    (phase = "done" /\ MatchingUnresolved(notice, unresolved) # {} =>
        result.status = "unresolved" /\ result.impacts = {})
AmbiguousClaimPrecedesImpact ==
    (phase = "done" /\ MatchingAmbiguous(notice, unresolved) # {}
        /\ MatchingUnresolved(notice, unresolved) = {}
        /\ MatchingUnverified(notice, unresolved) = {} =>
        result.status = "ambiguous" /\ result.impacts = {}
        /\ result.ambiguousClaims = MatchingAmbiguous(notice, unresolved)
        /\ result.ambiguity = UNION {ref.candidates : ref \in MatchingAmbiguous(notice, unresolved)})
MixedReferenceStateWitness == ScenarioIncludes("mixed") /\ phase = "done" /\ attempt = 1
    /\ result = MixedResult /\ result.referenceState = "unverified"
    /\ MatchingAmbiguous(notice, unresolved) = {AmbiguousAffected}
    /\ MatchingUnverified(notice, unresolved) = {UnverifiedAmbiguousAffected}
    /\ result.status = "unverified" /\ result.referenceState = "unverified"
    /\ result.impacts = {} /\ result.ambiguousClaims = {AmbiguousAffected}
    /\ result.unverifiedClaims = {UnverifiedAmbiguousAffected}
NotReachedMixedReferenceState == ~MixedReferenceStateWitness
NonAuthoritativeEmptyScopeWitness == ScenarioIncludes("empty-scope") /\ phase = "done" /\ attempt = 1
    /\ result = NonAuthoritativeEmptyScopeResult
    /\ result.status = "incomplete" /\ result.impacts = {}
    /\ AuthoritativeEmptyScopeResult.status = "clear-scope"
    /\ AuthoritativeEmptyScopeResult.impacts = {}
NotReachedNonAuthoritativeEmptyScope == ~NonAuthoritativeEmptyScopeWitness
AmbiguousClaimSafetyReached ==
    ScenarioIncludes("ambiguous") /\ phase = "done" /\ attempt = 2
        /\ MatchingAmbiguous(notice, unresolved) = {AmbiguousAffected}
        /\ result.status = "ambiguous" /\ result.impacts = {}
        /\ result.ambiguousClaims = {AmbiguousAffected}
        /\ result.ambiguity = {Affected, DuplicateIdentity}
NotReachedAmbiguousClaimSafety == ~AmbiguousClaimSafetyReached
AmbiguousAdverseReached ==
    ScenarioIncludes("ambiguous") /\ phase = "done" /\ attempt = 2
        /\ result = AmbiguousResult /\ result.status = "ambiguous"
        /\ result.impacts = {} /\ result.ambiguity = {Affected, DuplicateIdentity}
NotReachedAmbiguousAdverse == ~AmbiguousAdverseReached
SelectorMatchesOnlyItsExactId ==
    (phase = "done" /\ ScenarioIncludes("happy") /\ result.status = "impacted" =>
        result.impacts = {resource \in {Affected, Neighbor} :
            resource.id = notice.selector.some})

HappyReached == ScenarioIncludes("happy") /\ phase = "done"
    /\ notice.selector.some = Affected.id
    /\ result.status = "impacted" /\ result.impacts = {Affected}
    /\ WrongKind \notin result.impacts
NeighborSelectorReached ==
    ScenarioIncludes("happy") /\ phase = "done"
        /\ notice.selector.some = Neighbor.id
        /\ result.status = "impacted" /\ result.impacts = {Neighbor}
NotReachedNeighborSelector == ~NeighborSelectorReached
MappingRecoveryReached ==
    ScenarioIncludes("mapping") /\ mappingMode /\ phase = "done" /\ attempt = 3
        /\ firstResult = CorrectMappingResult
        /\ adverseResult = MappingMismatchResult
        /\ result = CorrectMappingResult
        /\ result.status = "impacted"
        /\ result.impacts = {Affected}
NotReachedMappingRecovery == ~MappingRecoveryReached
MappingRecoveryEventually == <>MappingRecoveryReached
MappingAdverseReached ==
    ScenarioIncludes("mapping") /\ mappingMode /\ phase = "done" /\ attempt = 2
        /\ firstResult = CorrectMappingResult
        /\ result = MappingMismatchResult
        /\ result.status = "unmapped"
        /\ result.impacts = {}
NotReachedMappingAdverse == ~MappingAdverseReached
MappingAdverseDoesNotClaimImpact ==
    (ScenarioIncludes("mapping") /\ mappingMode /\ phase = "done" /\ attempt = 2
     /\ result = MappingMismatchResult)
        => result.impacts = {} /\ result.status = "unmapped"
AmbiguousRecoveryReached ==
    ScenarioIncludes("ambiguous") /\ phase = "done" /\ attempt = 3
        /\ firstResult = AmbiguousFirst /\ adverseResult = AmbiguousResult
        /\ result = AmbiguousFirst /\ result.status = "impacted" /\ result.impacts = {Affected}
NotReachedAmbiguousRecovery == ~AmbiguousRecoveryReached
FailureReached == ScenarioIncludes("failure") /\ phase = "done" /\ attempt = 3 /\ firstResult = FailureFirst /\ adverseResult = FailureResult /\ result = FailureFirst /\ result.status = "impacted" /\ result.impacts = {Affected}
EdgeReached == ScenarioIncludes("edge") /\ phase = "done" /\ attempt = 2 /\ firstResult = EdgeFirst /\ firstResult.status = "impacted" /\ result = EdgeResult /\ result.status = "clear-scope" /\ result.impacts = {}
ScenarioResultContracts ==
    FailureFirst.status = "impacted"
        /\ FailureFirst.impacts = {Affected}
        /\ FailureResult.status = "unresolved"
        /\ FailureResult.impacts = {}
        /\ FailureResult.unresolved = {UnresolvedAffected}
        /\ EdgeFirst.status = "impacted"
        /\ EdgeResult.status = "clear-scope"
        /\ EdgeResult.impacts = {}
DuplicateIdentityIsExplicit == DuplicateIdentityResult.status = "ambiguous" /\ DuplicateIdentityResult.impacts = {} /\ DuplicateIdentityResult.ambiguity = {Affected, DuplicateIdentity}
WildcardMatchesOnlyRelationshipTargets ==
    WildcardResult.status = "impacted"
        /\ WildcardResult.impacts = {Affected, Neighbor, OtherAccount}
        /\ WrongKind \notin WildcardResult.impacts
WildcardWithoutCompleteScopesDoesNotClear ==
    Assess(WildcardNotice, {}, {}, "complete", {}, WildcardObserved).status = "incomplete"
WildcardKnownCompleteTargetsCanClear ==
    Assess(WildcardNotice, {}, {}, "complete", {Affected, Neighbor, OtherAccount, DuplicateIdentity}, {Affected, Neighbor, OtherAccount, DuplicateIdentity}).status = "clear-scope"
UnknownKindsNeverBecomeImpact ==
    WrongKind \notin Assess(Notice("ec2", "v1", SomeSelector("vol-1")), {}, {}, "complete", {}, {WrongKind}).impacts
NotReachedHappy == ~HappyReached
NotReachedFailure == ~FailureReached
NotReachedEdge == ~EdgeReached

====
