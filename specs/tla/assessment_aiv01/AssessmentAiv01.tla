---- MODULE AssessmentAiv01 ----
EXTENDS Naturals, FiniteSets, Sequences
CONSTANT mode
SeqToSet(items) == {items[i] : i \in DOMAIN items}
VARIABLES phase, attempt, rawNodes, candidateNodes, nodes, previousNodes,
    rawEdges, candidateEdges, edges, previousEdges, rawEdgeEvidenceKeys,
    candidateEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys,
    rawEvidence, evidence, previousEvidence, coverage, published, error, membershipOK
vars == <<phase, attempt, rawNodes, candidateNodes, nodes, previousNodes,
    rawEdges, candidateEdges, edges, previousEdges, rawEdgeEvidenceKeys,
    candidateEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys,
    rawEvidence, evidence, previousEvidence, coverage, published, error, membershipOK>>
ScopedLocalId == "shared-local-resource"
ScopedNodeRecordOne == "scope-one"
ScopedNodeRecordTwo == "scope-two"
ScopedNodeIdentityOne == <<"123456789012", "us-east-1", "aws::ec2::instance", ScopedLocalId>>
ScopedNodeIdentityTwo == <<"210987654321", "eu-west-1", "aws::s3::bucket", ScopedLocalId>>
ScopedIdentityModes == {"scope-identity", "scope-id-collapse"}
NodeOrder == <<"r1", "r2", "r3", ScopedNodeRecordOne, ScopedNodeRecordTwo>>
NodeIds == SeqToSet(NodeOrder)
AccountId == "123456789012"
EvidenceRecords == <<
    [identity |-> <<"stable-id-1", 1>>,
     observation_key |-> "opaque-observation-a",
     path_identity |-> <<"aws", AccountId, "us-east-1", "aws::ec2::instance", "r1">>,
     coverage |-> "partial", reason |-> "partial-coverage", observed_at_ms |-> 2,
     confidence_permille |-> 1000, amount_basis |-> [kind |-> "incremental", usd_micros |-> 25]],
    [identity |-> <<"stable-id-2", 2>>,
     observation_key |-> "opaque-observation-b",
     path_identity |-> <<"aws", AccountId, "us-east-1", "aws::ec2::instance", "r2">>,
     coverage |-> "no-coverage", reason |-> "field-absent", observed_at_ms |-> 3,
     confidence_permille |-> 1000, amount_basis |-> [kind |-> "absent"]],
    [identity |-> <<"stable-id-3", 1>>,
     observation_key |-> "opaque-observation-a",
     path_identity |-> <<"aws", AccountId, "us-east-1", "aws::ec2::instance", "r1">>,
     coverage |-> "no-coverage", reason |-> "field-absent", observed_at_ms |-> 2,
     confidence_permille |-> 1000, amount_basis |-> [kind |-> "absent"]],
    [identity |-> <<"stable-id-1", 2>>,
     observation_key |-> "opaque-observation-c",
     path_identity |-> <<"aws", AccountId, "us-east-1", "aws::ec2::instance", "r3">>,
     coverage |-> "complete", reason |-> "observed", observed_at_ms |-> 4,
     confidence_permille |-> 1000, amount_basis |-> [kind |-> "inventory"]]>>
EvidenceDomain == SeqToSet(EvidenceRecords)
EvidenceIdentity(item) == item.identity
EvidenceIdentitySet(items) == {EvidenceIdentity(items[i]) : i \in DOMAIN items}
EvidenceIdentityOrder == <<EvidenceRecords[1].identity, EvidenceRecords[4].identity,
    EvidenceRecords[2].identity, EvidenceRecords[3].identity>>
NodeIdentity(node) ==
    CASE node = ScopedNodeRecordOne -> ScopedNodeIdentityOne
      [] node = ScopedNodeRecordTwo -> ScopedNodeIdentityTwo
      [] OTHER -> <<AccountId, "us-east-1", "aws::ec2::instance", node>>
NodeIdentityOrder == <<NodeIdentity(NodeOrder[1]), NodeIdentity(NodeOrder[2]),
    NodeIdentity(NodeOrder[3]), NodeIdentity(NodeOrder[4]), NodeIdentity(NodeOrder[5])>>
NodeIdentitySet(items) == {NodeIdentity(items[i]) : i \in DOMAIN items}
UnresolvedTarget == NodeIdentity("r4")
EndpointIdentities == NodeIdentitySet(NodeOrder) \cup {UnresolvedTarget}
ResolvedEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "depends-on",
    provenance |-> "direct", reference_identity |-> <<"depends-on", "r2">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> NodeIdentity("r2"), candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
UnresolvedEdge == [source_identity |-> NodeIdentity("r2"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"references", "r4">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "unresolved", target |-> UnresolvedTarget, candidates |-> <<>>],
    verification_status |-> "unresolved"]
ReplacementEdge == [source_identity |-> NodeIdentity("r3"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"references", "r4">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "unresolved", target |-> UnresolvedTarget, candidates |-> <<>>],
    verification_status |-> "unresolved"]
CrossOutcomeResolvedEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "cross-outcome">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> NodeIdentity("r2"), candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
CrossOutcomeUnresolvedEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "cross-outcome">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "unresolved", target |-> UnresolvedTarget, candidates |-> <<>>],
    verification_status |-> "unresolved"]
CrossOutcomeAmbiguousEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "cross-outcome">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "ambiguous", target |-> NodeIdentity("r2"),
        candidates |-> <<NodeIdentity("r1"), NodeIdentity("r2")>>],
    verification_status |-> "unverified-claim"]
SameKeyTargetTwoEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "target-pair">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> NodeIdentity("r2"), candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
SameKeyTargetThreeEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "target-pair">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> NodeIdentity("r3"), candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
SameKeyTargetThreeEdgeLowerKey == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "target-pair">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> NodeIdentity("r3"), candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
TargetAccountFirstEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "account-first">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> ScopedNodeIdentityOne, candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
TargetAccountSecondEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"reference", "account-second">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> ScopedNodeIdentityTwo, candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
SourceOrderConflictEdge == [source_identity |-> NodeIdentity("r3"), relation |-> "depends-on",
    provenance |-> "direct", reference_identity |-> <<"depends-on", "source-conflict">>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> NodeIdentity("r1"), candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
ScopedResolvedEdge == [source_identity |-> ScopedNodeIdentityOne, relation |-> "depends-on",
    provenance |-> "direct", reference_identity |-> <<"depends-on", ScopedLocalId>>,
    target_mode |-> "selected-fields", target_path |-> <<>>,
    resolution |-> [status |-> "resolved", target |-> ScopedNodeIdentityTwo, candidates |-> <<>>],
    verification_status |-> "unverified-claim"]
TargetPathTwoEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"references", "path-order">>,
    target_mode |-> "selected-fields", target_path |-> <<2>>,
    resolution |-> [status |-> "unresolved", target |-> UnresolvedTarget, candidates |-> <<>>],
    verification_status |-> "unresolved"]
TargetPathOneEdge == [source_identity |-> NodeIdentity("r1"), relation |-> "references",
    provenance |-> "inferred", reference_identity |-> <<"references", "path-order">>,
    target_mode |-> "selected-fields", target_path |-> <<1>>,
    resolution |-> [status |-> "unresolved", target |-> UnresolvedTarget, candidates |-> <<>>],
    verification_status |-> "unresolved"]
EdgeOrder == <<ResolvedEdge, UnresolvedEdge, ReplacementEdge,
    CrossOutcomeResolvedEdge, CrossOutcomeUnresolvedEdge, CrossOutcomeAmbiguousEdge,
    SameKeyTargetThreeEdge, SameKeyTargetTwoEdge, TargetAccountFirstEdge,
    TargetAccountSecondEdge, SourceOrderConflictEdge, ScopedResolvedEdge,
    TargetPathTwoEdge, TargetPathOneEdge>>
EdgeRelationOrder == <<"depends-on", "references">>
EdgeProvenanceOrder == <<"direct", "inferred">>
EdgeReferenceOrder == <<ResolvedEdge.reference_identity, ScopedResolvedEdge.reference_identity,
    CrossOutcomeResolvedEdge.reference_identity, SameKeyTargetTwoEdge.reference_identity,
    UnresolvedEdge.reference_identity, TargetAccountSecondEdge.reference_identity,
    TargetAccountFirstEdge.reference_identity, SourceOrderConflictEdge.reference_identity>>
EdgeReferenceValueOrder == <<"r2", ScopedLocalId, "cross-outcome", "target-pair", "r4",
    "account-second", "account-first", "source-conflict">>
TargetAccountOrder == <<AccountId, "210987654321">>
TargetRegionOrder == <<"eu-west-1", "us-east-1">>
TargetKindOrder == <<"aws::ec2::instance", "aws::s3::bucket">>
TargetModeOrder == <<"selected-fields", "selected-root-text", "bound-context-fields",
    "bound-context-root-text", "canonical-id">>
TargetPathOrder == << <<>>, <<1>>, <<2>> >>
MembershipPrecedenceForward == <<UnresolvedEdge, ResolvedEdge>>
MembershipPrecedenceReverse == <<ResolvedEdge, UnresolvedEdge>>
EdgeDomain == SeqToSet(EdgeOrder)
OpaqueObservationKeys == <<"opaque-observation-a", "opaque-observation-b", "opaque-observation-c">>
DirectObservationKey == OpaqueObservationKeys[1]
InferredObservationKey == OpaqueObservationKeys[2]
ReplacementObservationKey == OpaqueObservationKeys[3]
OpaqueObservationKeyDomain == SeqToSet(OpaqueObservationKeys)
EdgeKeyModes == {"edge-key-periods", "edge-key-no-facts"}
PositionOf(items, value) == CHOOSE i \in DOMAIN items : items[i] = value
NodeAfter(left, right) == PositionOf(NodeOrder, left) > PositionOf(NodeOrder, right)
NodeRank(items, index) ==
    1 + Cardinality({i \in DOMAIN items :
        \/ NodeAfter(items[index], items[i])
        \/ items[i] = items[index] /\ i < index})
SortedNodes(items) ==
    [rank \in DOMAIN items |->
        LET index == CHOOSE i \in DOMAIN items : NodeRank(items, i) = rank
        IN items[index]]
ReferenceIdentity(edge) == <<edge.source_identity, edge.relation, edge.provenance, edge.reference_identity>>
ProjectedOutcomeIdentity(edge) == <<ReferenceIdentity(edge), edge.resolution.status,
    edge.resolution.target, edge.resolution.candidates, edge.verification_status>>
ProjectedOutcomeIdentities(items) == {ProjectedOutcomeIdentity(items[i]) : i \in DOMAIN items}
ProjectedOutcomeOccurrences(items, identity) ==
    Cardinality({i \in DOMAIN items : ProjectedOutcomeIdentity(items[i]) = identity})
CandidateSequenceAfter(left, right) ==
    LET commonLength == IF Len(left) < Len(right) THEN Len(left) ELSE Len(right)
        differing == {i \in 1..commonLength : left[i] # right[i]}
    IN IF differing = {} THEN Len(left) > Len(right)
       ELSE LET first == FirstIndex(differing)
            IN PositionOf(NodeIdentityOrder, left[first]) >
                PositionOf(NodeIdentityOrder, right[first])
ResolutionStatusOrder == <<"resolved", "ambiguous", "unresolved">>
ResolutionTargetOrder == <<NodeIdentity("r1"), NodeIdentity("r2"), NodeIdentity("r3"), UnresolvedTarget>>
VerificationStatusOrder == <<"verified-resolved", "verified-ambiguous", "unverified-claim", "unresolved">>
ResolutionAfter(left, right) ==
    IF left.resolution.status # right.resolution.status
    THEN PositionOf(ResolutionStatusOrder, left.resolution.status) >
        PositionOf(ResolutionStatusOrder, right.resolution.status)
    ELSE IF left.resolution.status = "ambiguous"
    THEN CandidateSequenceAfter(left.resolution.candidates, right.resolution.candidates)
    ELSE IF left.resolution.status = "resolved"
    THEN PositionOf(ResolutionTargetOrder, left.resolution.target) >
        PositionOf(ResolutionTargetOrder, right.resolution.target)
    ELSE FALSE
EdgeTargetOrderFields(edge) ==
    <<edge.resolution.target[1], edge.resolution.target[2], edge.resolution.target[3],
        edge.target_mode, edge.target_path>>
EdgeTargetAfter(left, right) ==
    IF left.resolution.target[1] # right.resolution.target[1]
    THEN PositionOf(TargetAccountOrder, left.resolution.target[1]) >
        PositionOf(TargetAccountOrder, right.resolution.target[1])
    ELSE IF left.resolution.target[2] # right.resolution.target[2]
    THEN PositionOf(TargetRegionOrder, left.resolution.target[2]) >
        PositionOf(TargetRegionOrder, right.resolution.target[2])
    ELSE IF left.resolution.target[3] # right.resolution.target[3]
    THEN PositionOf(TargetKindOrder, left.resolution.target[3]) >
        PositionOf(TargetKindOrder, right.resolution.target[3])
    ELSE IF left.target_mode # right.target_mode
    THEN PositionOf(TargetModeOrder, left.target_mode) > PositionOf(TargetModeOrder, right.target_mode)
    ELSE IF left.target_path # right.target_path
    THEN PositionOf(TargetPathOrder, left.target_path) > PositionOf(TargetPathOrder, right.target_path)
    ELSE FALSE
EdgeAfter(left, leftKey, right, rightKey) ==
    IF left.source_identity # right.source_identity
    THEN PositionOf(NodeIdentityOrder, left.source_identity) >
        PositionOf(NodeIdentityOrder, right.source_identity)
    ELSE IF left.relation # right.relation
    THEN PositionOf(EdgeRelationOrder, left.relation) > PositionOf(EdgeRelationOrder, right.relation)
    ELSE IF left.provenance # right.provenance
    THEN PositionOf(EdgeProvenanceOrder, left.provenance) > PositionOf(EdgeProvenanceOrder, right.provenance)
    ELSE IF EdgeTargetOrderFields(left) # EdgeTargetOrderFields(right)
    THEN EdgeTargetAfter(left, right)
    ELSE IF left.reference_identity # right.reference_identity
    THEN PositionOf(EdgeReferenceOrder, left.reference_identity) >
        PositionOf(EdgeReferenceOrder, right.reference_identity)
    ELSE IF left.reference_identity[2] # right.reference_identity[2]
    THEN PositionOf(EdgeReferenceValueOrder, left.reference_identity[2]) >
        PositionOf(EdgeReferenceValueOrder, right.reference_identity[2])
    ELSE IF leftKey # rightKey
    THEN PositionOf(OpaqueObservationKeys, leftKey) > PositionOf(OpaqueObservationKeys, rightKey)
    ELSE IF ResolutionAfter(left, right) THEN TRUE
    ELSE IF ResolutionAfter(right, left) THEN FALSE
    ELSE PositionOf(VerificationStatusOrder, left.verification_status) >
        PositionOf(VerificationStatusOrder, right.verification_status)
EdgePairOutOfOrder(items, keys) ==
    \E i \in 2..Len(items) : EdgeAfter(items[i - 1], keys[i - 1], items[i], keys[i])
EvidenceAfter(left, right) ==
    PositionOf(EvidenceIdentityOrder, left.identity) > PositionOf(EvidenceIdentityOrder, right.identity)
PairOutOfOrder(items, After(_, _)) == IF Len(items) = 2 THEN After(items[1], items[2]) ELSE FALSE
OrderPair(items, swap) == IF swap THEN <<items[2], items[1]>> ELSE items
SortedEvidence(items) == OrderPair(items, PairOutOfOrder(items, EvidenceAfter))
CanonicalNodes == <<"r1", "r2">>
CanonicalEdges == <<ResolvedEdge, UnresolvedEdge>>
CanonicalEdgeEvidenceKeys == <<DirectObservationKey, InferredObservationKey>>
CanonicalNodesThree == <<"r1", "r2", "r3">>
CrossOutcomeEdges == <<CrossOutcomeResolvedEdge, CrossOutcomeAmbiguousEdge, CrossOutcomeUnresolvedEdge>>
CrossOutcomeEdgeEvidenceKeys == <<InferredObservationKey, DirectObservationKey, DirectObservationKey>>
SameKeyTargetEdges == <<SameKeyTargetTwoEdge, SameKeyTargetThreeEdge>>
SameKeyTargetEdgeEvidenceKeys == <<DirectObservationKey, DirectObservationKey>>
CanonicalEvidence == <<EvidenceRecords[1], EvidenceRecords[2]>>
DuplicateEvidenceRows == <<EvidenceRecords[1], EvidenceRecords[1]>>
DuplicateNodes == <<"r1", "r1">>
NonR1DuplicateNodes == <<"r2", "r2">>
ReplacementDuplicateInputs == {DuplicateNodes, NonR1DuplicateNodes}
DuplicateNodesForward == <<"r2", "r1", "r2", "r1">>
DuplicateNodesReverse == <<"r1", "r2", "r1", "r2">>
ErrorValue(tag, identity) == [kind |-> tag, payload |-> identity]
NoError == ErrorValue("none", <<>>)
EdgeSourceMissing == ErrorValue("edge-source-missing", <<>>)
ResolvedTargetMissing == ErrorValue("resolved-target-missing", <<>>)
UnavailableError(status) ==
    ErrorValue(IF status = "failed" THEN "failed-coverage" ELSE "unobserved-coverage", <<>>)
ErrorDomain ==
    {NoError, EdgeSourceMissing, ResolvedTargetMissing, UnavailableError("failed"), UnavailableError("unobserved")}
    \cup {ErrorValue("duplicate-node-id", id) : id \in NodeIdentitySet(NodeOrder)}
    \cup {ErrorValue("duplicate-evidence", id) : id \in EvidenceIdentitySet(EvidenceRecords)}
FirstIndex(indices) == CHOOSE i \in indices : \A j \in indices : i <= j
FirstAdjacentDuplicate(items, Identity(_)) ==
    LET duplicates == {i \in 2..Len(items) : Identity(items[i - 1]) = Identity(items[i])}
    IN Identity(items[FirstIndex(duplicates)])
MembershipError(inputNodes, inputEdges) ==
    LET identities == NodeIdentitySet(inputNodes)
        sourceFailures == {i \in DOMAIN inputEdges : inputEdges[i].source_identity \notin identities}
        targetFailures == {i \in DOMAIN inputEdges :
            inputEdges[i].resolution.status = "resolved" /\ inputEdges[i].resolution.target \notin identities}
    IN IF sourceFailures # {} THEN EdgeSourceMissing
       ELSE IF targetFailures # {} THEN ResolvedTargetMissing ELSE NoError
Init ==
    /\ phase = "unobserved"
    /\ attempt = "initial"
    /\ rawNodes = <<>>
    /\ candidateNodes = <<>>
    /\ nodes = <<>>
    /\ previousNodes = <<>>
    /\ rawEdges = <<>>
    /\ candidateEdges = <<>>
    /\ edges = <<>>
    /\ previousEdges = <<>>
    /\ rawEdgeEvidenceKeys = <<>>
    /\ candidateEdgeEvidenceKeys = <<>>
    /\ edgeEvidenceKeys = <<>>
    /\ previousEdgeEvidenceKeys = <<>>
    /\ rawEvidence = <<>>
    /\ evidence = <<>>
    /\ previousEvidence = <<>>
    /\ coverage = "unobserved"
    /\ published = FALSE
    /\ error = NoError
    /\ membershipOK = FALSE
ObserveInput ==
    /\ mode \in ({"happy", "partial", "bug-sort", "bug-membership", "duplicate-edge",
        "duplicate-evidence", "replacement", "missing-target-only", "membership-precedence",
        "cross-outcome", "same-key-target", "mixed-edge-order", "bug-edge-order"}
        \cup EdgeKeyModes \cup ScopedIdentityModes)
    /\ phase = "unobserved"
    /\ (mode # "replacement" \/ attempt \in {"initial", "replay", "repeat"})
    /\ phase' = "input"
    /\ rawNodes' = IF mode \in {"bug-membership", "missing-target-only", "membership-precedence"} \/ attempt = "precedence"
        THEN <<"r1">>
        ELSE IF mode \in ScopedIdentityModes THEN <<ScopedNodeRecordTwo, ScopedNodeRecordOne>>
        ELSE IF mode = "cross-outcome" THEN <<"r2", "r1">>
        ELSE IF mode = "same-key-target" THEN <<"r3", "r2", "r1">>
        ELSE IF mode = "mixed-edge-order" THEN <<ScopedNodeRecordTwo, "r3", "r1", ScopedNodeRecordOne>>
        ELSE IF mode = "bug-edge-order" THEN <<"r3", "r2", "r1">>
        ELSE IF mode \in EdgeKeyModes THEN <<"r3", "r1">>
        ELSE IF attempt = "repeat" THEN <<"r3">> ELSE <<"r2", "r1">>
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ IF mode \in ScopedIdentityModes THEN rawEdges' = <<ScopedResolvedEdge>>
       ELSE IF mode = "cross-outcome" THEN rawEdges' =
            <<CrossOutcomeResolvedEdge, CrossOutcomeAmbiguousEdge, CrossOutcomeUnresolvedEdge>>
        ELSE IF mode = "same-key-target" THEN rawEdges' = <<SameKeyTargetThreeEdge, SameKeyTargetTwoEdge>>
       ELSE IF mode = "mixed-edge-order"
        THEN rawEdges' = <<TargetAccountSecondEdge, TargetAccountFirstEdge, SourceOrderConflictEdge,
            TargetPathTwoEdge, TargetPathOneEdge>>
       ELSE IF mode = "bug-edge-order"
        THEN rawEdges' = <<ReplacementEdge, CrossOutcomeResolvedEdge>>
       ELSE IF mode = "membership-precedence"
       THEN rawEdges' \in {MembershipPrecedenceForward, MembershipPrecedenceReverse}
       ELSE rawEdges' = IF attempt = "precedence" THEN <<UnresolvedEdge>>
            ELSE IF mode = "missing-target-only" THEN <<ResolvedEdge>>
            ELSE IF mode = "duplicate-edge" THEN <<ResolvedEdge, ResolvedEdge>>
            ELSE IF mode \in EdgeKeyModes THEN <<ReplacementEdge, ReplacementEdge>>
            ELSE IF attempt = "repeat" THEN <<ReplacementEdge>> ELSE <<UnresolvedEdge, ResolvedEdge>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ IF mode \in ScopedIdentityModes THEN rawEdgeEvidenceKeys' = <<DirectObservationKey>>
       ELSE IF mode = "cross-outcome" THEN rawEdgeEvidenceKeys' =
            <<InferredObservationKey, DirectObservationKey, DirectObservationKey>>
       ELSE IF mode = "same-key-target" THEN rawEdgeEvidenceKeys' = <<DirectObservationKey, DirectObservationKey>>
       ELSE IF mode = "mixed-edge-order"
        THEN rawEdgeEvidenceKeys' = <<DirectObservationKey, InferredObservationKey,
            ReplacementObservationKey, DirectObservationKey, InferredObservationKey>>
       ELSE IF mode = "bug-edge-order"
        THEN rawEdgeEvidenceKeys' = <<ReplacementObservationKey, InferredObservationKey>>
       ELSE IF mode = "membership-precedence"
       THEN rawEdgeEvidenceKeys' = IF rawEdges' = MembershipPrecedenceForward
            THEN <<InferredObservationKey, DirectObservationKey>>
            ELSE <<DirectObservationKey, InferredObservationKey>>
       ELSE rawEdgeEvidenceKeys' = IF attempt = "precedence" THEN <<InferredObservationKey>>
            ELSE IF mode = "missing-target-only" THEN <<DirectObservationKey>>
            ELSE IF mode = "duplicate-edge"
            THEN <<DirectObservationKey, DirectObservationKey>>
            ELSE IF mode \in EdgeKeyModes THEN <<ReplacementObservationKey, DirectObservationKey>>
            ELSE IF attempt = "repeat" THEN <<ReplacementObservationKey>>
            ELSE <<InferredObservationKey, DirectObservationKey>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ rawEvidence' = IF mode \in {"mixed-edge-order", "bug-edge-order"}
        THEN <<EvidenceRecords[4], EvidenceRecords[2]>>
        ELSE IF mode = "membership-precedence" THEN <<EvidenceRecords[2], EvidenceRecords[1]>>
        ELSE IF mode = "duplicate-evidence" THEN DuplicateEvidenceRows
        ELSE IF mode = "missing-target-only" THEN <<EvidenceRecords[1]>>
        ELSE IF mode = "edge-key-periods" THEN <<EvidenceRecords[4], EvidenceRecords[1]>>
        ELSE IF mode = "edge-key-no-facts" THEN <<>>
        ELSE IF attempt = "repeat" THEN <<EvidenceRecords[4]>>
        ELSE <<EvidenceRecords[2], EvidenceRecords[1]>>
    /\ evidence' = <<>>
    /\ coverage' = IF mode = "partial" THEN "partial" ELSE "complete"
    /\ published' = FALSE
    /\ error' = NoError
    /\ membershipOK' = FALSE
    /\ UNCHANGED <<attempt, previousNodes, previousEdges, previousEdgeEvidenceKeys, previousEvidence>>
RecordDuplicateInput(inputNodes) ==
    /\ rawNodes' = inputNodes
    /\ rawEdges' = IF mode = "duplicate-node-order" THEN <<ResolvedEdge>> ELSE <<ReplacementEdge>>
    /\ rawEdgeEvidenceKeys' = IF mode = "duplicate-node-order" THEN <<DirectObservationKey>>
        ELSE <<ReplacementObservationKey>>
    /\ rawEvidence' = IF mode = "duplicate-node-order" THEN <<EvidenceRecords[1]>>
        ELSE <<EvidenceRecords[4]>>
    /\ coverage' = "complete"
ObserveDuplicate ==
    /\ phase = "unobserved"
    /\ mode \in {"failure", "duplicate-node-order"}
    /\ attempt = "initial"
    /\ phase' = "input"
    /\ IF mode = "duplicate-node-order"
       THEN \E inputNodes \in {DuplicateNodesForward, DuplicateNodesReverse} : RecordDuplicateInput(inputNodes)
       ELSE RecordDuplicateInput(DuplicateNodes)
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ evidence' = <<>>
    /\ published' = FALSE
    /\ error' = NoError
    /\ membershipOK' = FALSE
    /\ UNCHANGED <<attempt, previousNodes, previousEdges, previousEdgeEvidenceKeys, previousEvidence>>
ObserveEmpty ==
    /\ mode = "edge"
    /\ phase = "unobserved"
    /\ phase' = "observed-empty"
    /\ rawNodes' = <<>>
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ previousNodes' = <<>>
    /\ rawEdges' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ previousEdges' = <<>>
    /\ rawEdgeEvidenceKeys' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ previousEdgeEvidenceKeys' = <<>>
    /\ rawEvidence' = <<>>
    /\ evidence' = <<>>
    /\ previousEvidence' = <<>>
    /\ coverage' = "complete"
    /\ published' = FALSE
    /\ error' = NoError
    /\ membershipOK' = TRUE
    /\ UNCHANGED attempt
ObserveUnavailable ==
    /\ mode \in {"failed", "unobserved"}
    /\ phase = "unobserved"
    /\ phase' = "unavailable"
    /\ rawNodes' = <<>>
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ previousNodes' = <<>>
    /\ rawEdges' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ previousEdges' = <<>>
    /\ rawEdgeEvidenceKeys' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ previousEdgeEvidenceKeys' = <<>>
    /\ rawEvidence' = <<>>
    /\ evidence' = <<>>
    /\ previousEvidence' = <<>>
    /\ coverage' = mode
    /\ published' = FALSE
    /\ error' = UnavailableError(mode)
    /\ membershipOK' = FALSE
    /\ UNCHANGED attempt
ValidateUniqueNodes ==
    /\ phase = "input"
    /\ Cardinality(NodeIdentitySet(rawNodes)) = Len(rawNodes)
    /\ phase' = "validated"
    /\ UNCHANGED <<attempt, rawNodes, candidateNodes, nodes, previousNodes, rawEdges, candidateEdges, edges, previousEdges, rawEdgeEvidenceKeys, candidateEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, evidence, previousEvidence, coverage, published, error, membershipOK>>
RejectDuplicateRows(inputNodes) ==
    /\ Cardinality(NodeIdentitySet(inputNodes)) # Len(inputNodes)
    /\ phase' = "rejected"
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ evidence' = <<>>
    /\ published' = FALSE
    /\ error' = ErrorValue("duplicate-node-id", FirstAdjacentDuplicate(SortedNodes(inputNodes), NodeIdentity))
    /\ membershipOK' = FALSE
RejectDuplicate ==
    /\ phase = "input"
    /\ RejectDuplicateRows(rawNodes)
    /\ UNCHANGED <<attempt, rawNodes, previousNodes, rawEdges, previousEdges, rawEdgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, previousEvidence, coverage>>
RejectDuplicateEvidence ==
    /\ phase = "checked"
    /\ Cardinality(EvidenceIdentitySet(rawEvidence)) # Len(rawEvidence)
    /\ phase' = "rejected"
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ evidence' = <<>>
    /\ published' = FALSE
    /\ error' = ErrorValue("duplicate-evidence", FirstAdjacentDuplicate(SortedEvidence(rawEvidence), EvidenceIdentity))
    /\ membershipOK' = FALSE
    /\ UNCHANGED <<attempt, rawNodes, previousNodes, rawEdges, previousEdges, rawEdgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, previousEvidence, coverage>>
CanonicalizeNodes ==
    /\ phase = "validated"
    /\ phase' = "canonicalized"
    /\ candidateNodes' = IF mode = "bug-sort" THEN rawNodes
        ELSE IF mode = "scope-id-collapse" THEN <<SortedNodes(rawNodes)[1]>>
        ELSE SortedNodes(rawNodes)
    /\ UNCHANGED <<attempt, rawNodes, nodes, previousNodes, rawEdges, candidateEdges, edges, previousEdges,
        rawEdgeEvidenceKeys, candidateEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys,
        rawEvidence, evidence, previousEvidence, coverage, published, error, membershipOK>>
CheckMembership ==
    /\ phase = "canonicalized"
    /\ LET failure == MembershipError(candidateNodes, rawEdges)
       IN /\ (failure = NoError \/ mode \in {"bug-membership", "scope-id-collapse"})
          /\ membershipOK' = (failure = NoError)
          /\ candidateEdges' = IF mode \in {"bug-sort", "bug-edge-order"}
                THEN rawEdges ELSE SortedEdges(rawEdges, rawEdgeEvidenceKeys)
          /\ candidateEdgeEvidenceKeys' = IF mode \in {"bug-sort", "bug-edge-order"}
                THEN rawEdgeEvidenceKeys ELSE SortedEdgeEvidenceKeys(rawEdges, rawEdgeEvidenceKeys)
    /\ phase' = "checked"
    /\ UNCHANGED <<attempt, rawNodes, candidateNodes, nodes, previousNodes, rawEdges, edges, previousEdges,
        rawEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, evidence,
        previousEvidence, coverage, published, error>>
RejectMembership ==
    /\ phase = "canonicalized"
    /\ LET failure == MembershipError(candidateNodes, rawEdges)
       IN /\ failure # NoError
          /\ error' = failure
    /\ phase' = "rejected"
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ evidence' = <<>>
    /\ published' = FALSE
    /\ membershipOK' = FALSE
    /\ UNCHANGED <<attempt, rawNodes, previousNodes, rawEdges, previousEdges,
        rawEdgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, previousEvidence, coverage>>
PublishValid ==
    /\ phase = "checked"
    /\ (membershipOK \/ mode \in {"bug-membership", "scope-id-collapse"})
    /\ Cardinality(EvidenceIdentitySet(rawEvidence)) = Len(rawEvidence)
    /\ phase' = "published"
    /\ nodes' = candidateNodes
    /\ edges' = candidateEdges
    /\ edgeEvidenceKeys' = candidateEdgeEvidenceKeys
    /\ evidence' = SortedEvidence(rawEvidence)
    /\ published' = TRUE
    /\ error' = NoError
    /\ UNCHANGED <<attempt, rawNodes, candidateNodes, previousNodes, rawEdges, candidateEdges,
        previousEdges, rawEdgeEvidenceKeys, candidateEdgeEvidenceKeys, previousEdgeEvidenceKeys,
        rawEvidence, previousEvidence, coverage, membershipOK>>
PublishEmpty ==
    /\ mode = "edge"
    /\ phase = "observed-empty"
    /\ phase' = "empty-published"
    /\ published' = TRUE
    /\ UNCHANGED <<attempt, rawNodes, candidateNodes, nodes, previousNodes, rawEdges, candidateEdges, edges, previousEdges, rawEdgeEvidenceKeys, candidateEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, evidence, previousEvidence, coverage, error, membershipOK>>
RejectUnavailable ==
    /\ mode \in {"failed", "unobserved"}
    /\ phase = "unavailable"
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<attempt, rawNodes, candidateNodes, nodes, previousNodes, rawEdges, candidateEdges, edges, previousEdges, rawEdgeEvidenceKeys, candidateEdgeEvidenceKeys, edgeEvidenceKeys, previousEdgeEvidenceKeys, rawEvidence, evidence, previousEvidence, coverage, error, membershipOK>>
RememberPublication ==
    /\ previousNodes' = nodes
    /\ previousEdges' = edges
    /\ previousEdgeEvidenceKeys' = edgeEvidenceKeys
    /\ previousEvidence' = evidence
RejectReplacement ==
    /\ mode = "replacement"
    /\ phase = "published"
    /\ attempt = "repeat"
    /\ attempt' = "failure-replacement"
    /\ RememberPublication
    /\ \E inputNodes \in ReplacementDuplicateInputs :
        /\ RecordDuplicateInput(inputNodes)
        /\ RejectDuplicateRows(inputNodes)
BeginReload ==
    /\ \/ /\ mode = "replacement"
          /\ phase = "published"
          /\ attempt \in {"initial", "replay"}
       \/ /\ mode = "duplicate-evidence"
          /\ phase = "rejected"
          /\ attempt = "initial"
    /\ phase' = "unobserved"
    /\ attempt' = IF mode = "duplicate-evidence" THEN "precedence"
                  ELSE IF attempt = "initial" THEN "replay" ELSE "repeat"
    /\ rawNodes' = <<>>
    /\ candidateNodes' = <<>>
    /\ nodes' = <<>>
    /\ rawEdges' = <<>>
    /\ candidateEdges' = <<>>
    /\ edges' = <<>>
    /\ candidateEdgeEvidenceKeys' = <<>>
    /\ edgeEvidenceKeys' = <<>>
    /\ rawEdgeEvidenceKeys' = <<>>
    /\ rawEvidence' = <<>>
    /\ evidence' = <<>>
    /\ coverage' = "unobserved"
    /\ published' = FALSE
    /\ error' = NoError
    /\ membershipOK' = FALSE
    /\ RememberPublication
Terminal ==
    /\ phase \in {"published", "empty-published", "rejected"}
    /\ (mode # "replacement" \/ phase = "rejected")
    /\ (mode # "duplicate-evidence" \/ attempt = "precedence")
    /\ UNCHANGED vars
Next ==
    \/ ObserveInput
    \/ ObserveDuplicate
    \/ ObserveEmpty
    \/ ObserveUnavailable
    \/ ValidateUniqueNodes
    \/ RejectDuplicate
    \/ CanonicalizeNodes
    \/ CheckMembership
    \/ RejectMembership
    \/ RejectDuplicateEvidence
    \/ PublishValid
    \/ PublishEmpty
    \/ RejectUnavailable
    \/ BeginReload
    \/ RejectReplacement
    \/ Terminal
Spec == Init /\ [][Next]_vars
BoundedSeq(items, itemDomain) == \E size \in 0..2 : items \in [1..size -> itemDomain]
BoundedEdgeSeq(items, itemDomain) ==
    \E size \in 0..(IF mode = "mixed-edge-order" THEN 5
        ELSE IF mode = "cross-outcome" THEN 3 ELSE 2) :
        items \in [1..size -> itemDomain]
EdgeRank(items, keys, index) ==
    1 + Cardinality({i \in DOMAIN items :
        \/ EdgeAfter(items[index], keys[index], items[i], keys[i])
        \/ ~EdgeAfter(items[index], keys[index], items[i], keys[i])
            /\ ~EdgeAfter(items[i], keys[i], items[index], keys[index])
            /\ i < index})
SortedEdges(items, keys) ==
    [rank \in 1..Len(items) |->
        LET index == CHOOSE i \in DOMAIN items : EdgeRank(items, keys, i) = rank
        IN items[index]]
SortedEdgeEvidenceKeys(items, keys) ==
    [rank \in 1..Len(items) |->
        LET index == CHOOSE i \in DOMAIN items : EdgeRank(items, keys, i) = rank
        IN keys[index]]
TypeOK ==
    /\ phase \in {"unobserved", "input", "validated", "canonicalized", "checked", "published",
        "rejected", "observed-empty", "empty-published", "unavailable"}
    /\ attempt \in {"initial", "replay", "repeat", "failure-replacement", "precedence"}
    /\ Len(rawNodes) <= (IF mode = "duplicate-node-order" THEN 4
        ELSE IF mode = "mixed-edge-order" THEN 4
        ELSE IF mode \in {"same-key-target", "bug-edge-order"} THEN 3 ELSE 2)
    /\ rawNodes \in [1..Len(rawNodes) -> NodeIds]
    /\ (IF mode = "mixed-edge-order" THEN Len(candidateNodes) <= 4
        ELSE IF mode \in {"same-key-target", "bug-edge-order"}
        THEN Len(candidateNodes) <= 3 ELSE Len(candidateNodes) <= 2)
    /\ candidateNodes \in [1..Len(candidateNodes) -> NodeIds]
    /\ (IF mode = "mixed-edge-order" THEN Len(nodes) <= 4
        ELSE IF mode \in {"same-key-target", "bug-edge-order"}
        THEN Len(nodes) <= 3 ELSE Len(nodes) <= 2)
    /\ nodes \in [1..Len(nodes) -> NodeIds]
    /\ (IF mode = "mixed-edge-order" THEN Len(previousNodes) <= 4
        ELSE IF mode \in {"same-key-target", "bug-edge-order"}
        THEN Len(previousNodes) <= 3 ELSE Len(previousNodes) <= 2)
    /\ previousNodes \in [1..Len(previousNodes) -> NodeIds]
    /\ BoundedEdgeSeq(rawEdges, EdgeDomain)
    /\ BoundedEdgeSeq(candidateEdges, EdgeDomain)
    /\ BoundedEdgeSeq(edges, EdgeDomain)
    /\ BoundedEdgeSeq(previousEdges, EdgeDomain)
    /\ BoundedEdgeSeq(rawEdgeEvidenceKeys, OpaqueObservationKeyDomain)
    /\ BoundedEdgeSeq(candidateEdgeEvidenceKeys, OpaqueObservationKeyDomain)
    /\ BoundedEdgeSeq(edgeEvidenceKeys, OpaqueObservationKeyDomain)
    /\ BoundedEdgeSeq(previousEdgeEvidenceKeys, OpaqueObservationKeyDomain)
    /\ Len(rawEdgeEvidenceKeys) = Len(rawEdges)
    /\ Len(candidateEdgeEvidenceKeys) = Len(candidateEdges)
    /\ Len(edgeEvidenceKeys) = Len(edges)
    /\ Len(previousEdgeEvidenceKeys) = Len(previousEdges)
    /\ BoundedSeq(rawEvidence, EvidenceDomain)
    /\ BoundedSeq(evidence, EvidenceDomain)
    /\ BoundedSeq(previousEvidence, EvidenceDomain)
    /\ coverage \in {"complete", "partial", "failed", "unobserved"}
    /\ published \in BOOLEAN
    /\ error \in ErrorDomain
    /\ membershipOK \in BOOLEAN
CanonicalOrder == published =>
    /\ \A i \in 2..Len(nodes) : ~NodeAfter(nodes[i - 1], nodes[i])
    /\ ~EdgePairOutOfOrder(edges, edgeEvidenceKeys)
    /\ ~PairOutOfOrder(evidence, EvidenceAfter)
    /\ SeqToSet(nodes) = SeqToSet(rawNodes)
    /\ Len(nodes) = Len(rawNodes)
CanonicalEdgeOrdering == published =>
    \A i \in 2..Len(edges) : ~EdgeAfter(edges[i - 1], edgeEvidenceKeys[i - 1],
        edges[i], edgeEvidenceKeys[i])
EdgeTargetPathPrimaryOrder == published =>
    \A i \in 2..Len(edges) :
        (edges[i - 1].source_identity = edges[i].source_identity
            /\ edges[i - 1].relation = edges[i].relation
            /\ edges[i - 1].provenance = edges[i].provenance
            /\ edges[i - 1].resolution.target[1] = edges[i].resolution.target[1]
            /\ edges[i - 1].resolution.target[2] = edges[i].resolution.target[2]
            /\ edges[i - 1].resolution.target[3] = edges[i].resolution.target[3]
            /\ edges[i - 1].target_mode = edges[i].target_mode
            /\ edges[i - 1].target_path # edges[i].target_path)
        => PositionOf(TargetPathOrder, edges[i - 1].target_path) <
            PositionOf(TargetPathOrder, edges[i].target_path)
EdgeSourcePrimaryOrder == published =>
    \A i \in 2..Len(edges) :
        PositionOf(NodeIdentityOrder, edges[i - 1].source_identity) <=
            PositionOf(NodeIdentityOrder, edges[i].source_identity)
EdgeTargetFieldsPrimaryOrder == published =>
    \A i \in 2..Len(edges) :
        (edges[i - 1].source_identity = edges[i].source_identity
            /\ edges[i - 1].relation = edges[i].relation
            /\ edges[i - 1].provenance = edges[i].provenance
            /\ EdgeTargetOrderFields(edges[i - 1]) # EdgeTargetOrderFields(edges[i]))
        => ~EdgeTargetAfter(edges[i - 1], edges[i])
EdgeOccurrences(items, keys, edge, key) ==
    Cardinality({i \in DOMAIN items : items[i] = edge /\ keys[i] = key})
EdgeSourceReferencePairs(items) ==
    {<<items[i].source_identity, ReferenceIdentity(items[i])>> : i \in DOMAIN items}
EdgeSourceOccurrences(items, source) ==
    Cardinality({i \in DOMAIN items : items[i].source_identity = source})
EdgeSourceIdentities(items) == {items[i].source_identity : i \in DOMAIN items}
EdgeSourceMultiplicityPreserved == published =>
    /\ EdgeSourceIdentities(edges) = EdgeSourceIdentities(rawEdges)
    /\ \A source \in EdgeSourceIdentities(rawEdges) :
        EdgeSourceOccurrences(edges, source) = EdgeSourceOccurrences(rawEdges, source)
EdgeSourceReferenceOccurrences(items, source, reference) ==
    Cardinality({i \in DOMAIN items :
        items[i].source_identity = source /\ ReferenceIdentity(items[i]) = reference})
EdgeSourceReferenceMultiplicityPreserved == published =>
    /\ Len(edges) = Len(rawEdges)
    /\ EdgeSourceReferencePairs(edges) = EdgeSourceReferencePairs(rawEdges)
    /\ \A pair \in EdgeSourceReferencePairs(rawEdges) :
        EdgeSourceReferenceOccurrences(edges, pair[1], pair[2]) =
            EdgeSourceReferenceOccurrences(rawEdges, pair[1], pair[2])
EdgeProjectionMultiplicityPreserved == published =>
    /\ Len(edges) = Len(rawEdges)
    /\ ProjectedOutcomeIdentities(edges) = ProjectedOutcomeIdentities(rawEdges)
    /\ \A identity \in ProjectedOutcomeIdentities(rawEdges) :
        ProjectedOutcomeOccurrences(edges, identity) =
            ProjectedOutcomeOccurrences(rawEdges, identity)
EdgeMultisetPreserved == published =>
    /\ Len(edges) = Len(rawEdges)
    /\ EdgeSourceMultiplicityPreserved
    /\ EdgeSourceReferenceMultiplicityPreserved
    /\ EdgeProjectionMultiplicityPreserved
    /\ \A i \in DOMAIN rawEdges :
        LET edge == rawEdges[i]
            key == rawEdgeEvidenceKeys[i]
        IN EdgeOccurrences(edges, edgeEvidenceKeys, edge, key) =
            EdgeOccurrences(rawEdges, rawEdgeEvidenceKeys, edge, key)
    /\ \A i \in DOMAIN rawEdges :
        LET identity == ProjectedOutcomeIdentity(rawEdges[i])
        IN Cardinality({j \in DOMAIN edges :
            ProjectedOutcomeIdentity(edges[j]) = identity /\ edgeEvidenceKeys[j] = rawEdgeEvidenceKeys[i]}) =
            Cardinality({j \in DOMAIN rawEdges :
                ProjectedOutcomeIdentity(rawEdges[j]) = identity /\ rawEdgeEvidenceKeys[j] = rawEdgeEvidenceKeys[i]})
SourceMembership == published =>
    \A edge \in SeqToSet(edges) : edge.source_identity \in NodeIdentitySet(nodes)
ResolvedTargetMembership == published => \A edge \in SeqToSet(edges) :
    edge.resolution.status = "resolved" => edge.resolution.target \in NodeIdentitySet(nodes)
EdgeEndpointIdentitiesPreserved == published => \A edge \in SeqToSet(edges) :
    /\ edge.source_identity \in EndpointIdentities
    /\ edge.resolution.target \in EndpointIdentities
AmbiguousCandidatesBelongToGraph == published => \A edge \in SeqToSet(edges) :
    edge.resolution.status = "ambiguous" =>
        /\ Len(edge.resolution.candidates) > 1
        /\ Cardinality(SeqToSet(edge.resolution.candidates)) = Len(edge.resolution.candidates)
        /\ \A i \in 2..Len(edge.resolution.candidates) :
            PositionOf(NodeIdentityOrder, edge.resolution.candidates[i - 1]) <
                PositionOf(NodeIdentityOrder, edge.resolution.candidates[i])
        /\ SeqToSet(edge.resolution.candidates) \subseteq NodeIdentitySet(nodes)
ScopedIdentityCasePreserved == mode \in ScopedIdentityModes /\ phase = "published" =>
    /\ published
    /\ coverage = "complete"
    /\ rawNodes = <<ScopedNodeRecordTwo, ScopedNodeRecordOne>>
    /\ nodes = <<ScopedNodeRecordOne, ScopedNodeRecordTwo>>
    /\ NodeIdentitySet(nodes) = {ScopedNodeIdentityOne, ScopedNodeIdentityTwo}
    /\ NodeIdentitySet(nodes) = NodeIdentitySet(rawNodes)
    /\ Cardinality(NodeIdentitySet(nodes)) = 2
    /\ ScopedNodeIdentityOne[4] = ScopedNodeIdentityTwo[4]
    /\ ScopedNodeIdentityOne[1] # ScopedNodeIdentityTwo[1]
    /\ ScopedNodeIdentityOne[2] # ScopedNodeIdentityTwo[2]
    /\ ScopedNodeIdentityOne[3] # ScopedNodeIdentityTwo[3]
    /\ {NodeIdentity(nodes[i])[4] : i \in DOMAIN nodes} = {ScopedLocalId}
    /\ edges = <<ScopedResolvedEdge>>
    /\ edges[1].source_identity = ScopedNodeIdentityOne
    /\ edges[1].resolution.status = "resolved"
    /\ edges[1].resolution.target = ScopedNodeIdentityTwo
NotReachedScopedIdentityPublication ==
    ~(mode = "scope-identity" /\ phase = "published" /\ published /\ ScopedIdentityCasePreserved)
EvidenceIdentityPreserved == published => EvidenceIdentitySet(evidence) = EvidenceIdentitySet(rawEvidence)
EvidenceContentPreserved == published => SeqToSet(evidence) = SeqToSet(rawEvidence)
EvidenceIdentitiesDistinct == published => Cardinality(EvidenceIdentitySet(evidence)) = Len(evidence)
EvidenceCoverageNotCollapsed == published =>
    \A record \in SeqToSet(evidence) :
        /\ record.confidence_permille = 1000
        /\ (record.coverage = "partial" =>
            /\ record.reason = "partial-coverage"
            /\ record.observed_at_ms = 2
            /\ record.amount_basis = [kind |-> "incremental", usd_micros |-> 25])
        /\ (record.coverage = "no-coverage" =>
            /\ record.reason = "field-absent"
            /\ record.observed_at_ms \in {2, 3}
            /\ record.amount_basis = [kind |-> "absent"])
        /\ (record.coverage = "complete" =>
            /\ record.reason = "observed"
            /\ record.observed_at_ms = 4
            /\ record.amount_basis = [kind |-> "inventory"])
TypedEdgeRecords == published => \A edge \in SeqToSet(edges) :
    /\ edge.relation \in {"depends-on", "references"}
    /\ edge.provenance \in {"direct", "inferred"}
    /\ edge.resolution.status \in {"resolved", "ambiguous", "unresolved"}
    /\ (edge.resolution.status = "resolved" =>
        /\ edge.resolution.candidates = <<>>
        /\ edge.verification_status \in {"unverified-claim", "verified-resolved"})
    /\ (edge.resolution.status = "ambiguous" =>
        /\ edge.resolution.candidates # <<>>
        /\ edge.verification_status \in {"unverified-claim", "verified-ambiguous"})
    /\ (edge.resolution.status = "unresolved" =>
        /\ edge.resolution.candidates = <<>>
        /\ edge.verification_status = "unresolved")
PublishedTypedEndpointWitness == published => \A edge \in SeqToSet(edges) :
    /\ (edge.relation = "depends-on" =>
        /\ edge.source_identity = NodeIdentity("r1")
        /\ edge.resolution.status = "resolved"
        /\ edge.resolution.target = NodeIdentity("r2"))
    /\ (edge.relation = "references" =>
        /\ edge.source_identity \in {NodeIdentity("r2"), NodeIdentity("r3")}
        /\ edge.resolution.status = "unresolved"
        /\ edge.resolution.target = UnresolvedTarget)
EmptyOutput == nodes = <<>> /\ edges = <<>> /\ edgeEvidenceKeys = <<>> /\ evidence = <<>>
AtomicPublication == published =>
    /\ phase \in {"published", "empty-published"}
    /\ error = NoError
    /\ nodes = candidateNodes
    /\ edges = candidateEdges
    /\ edgeEvidenceKeys = candidateEdgeEvidenceKeys
    /\ Cardinality(NodeIdentitySet(nodes)) = Len(nodes)
NoPartialPublication == ~published => EmptyOutput
PublicationRequiresAdmittedCoverage == published => coverage \in {"complete", "partial"}
DuplicateNodeRanks(items) ==
    {rank \in DOMAIN NodeOrder :
        Cardinality({i \in DOMAIN items : items[i] = NodeOrder[rank]}) > 1}
DuplicateNodeRejection ==
    /\ phase = "rejected"
    /\ ~published /\ EmptyOutput
    /\ LET ranks == DuplicateNodeRanks(rawNodes)
       IN \E rank \in ranks :
            /\ \A other \in ranks : rank <= other
            /\ error = ErrorValue("duplicate-node-id", NodeIdentity(NodeOrder[rank]))
DuplicateIsEmptyRejection ==
    phase \in {"published", "rejected"} /\ DuplicateNodeRanks(rawNodes) # {} =>
        DuplicateNodeRejection
DuplicateEvidenceIsRejected ==
    mode = "duplicate-evidence" /\ attempt = "initial" /\ phase \in {"published", "rejected"} =>
        /\ rawEvidence = DuplicateEvidenceRows
        /\ MembershipError(rawNodes, rawEdges) = NoError
        /\ phase = "rejected"
        /\ error = ErrorValue("duplicate-evidence", EvidenceRecords[1].identity)
        /\ EmptyOutput /\ ~published
CombinedPrecedenceInput ==
    /\ coverage = "complete"
    /\ rawNodes = <<"r1">>
    /\ rawEdges = <<UnresolvedEdge>>
    /\ rawEdgeEvidenceKeys = <<InferredObservationKey>>
    /\ rawEvidence = DuplicateEvidenceRows
CombinedPrecedenceRejection ==
    /\ CombinedPrecedenceInput
    /\ phase = "rejected"
    /\ error = EdgeSourceMissing
    /\ EmptyOutput /\ ~published
MissingSourcePrecedesDuplicateEvidence ==
    mode = "duplicate-evidence" /\ attempt = "precedence" /\ phase \in {"published", "rejected"} =>
        CombinedPrecedenceRejection
MissingTargetOnlyRejection ==
    /\ phase = "rejected"
    /\ coverage = "complete"
    /\ rawNodes = <<"r1">>
    /\ rawEdges = <<ResolvedEdge>>
    /\ rawEdgeEvidenceKeys = <<DirectObservationKey>>
    /\ rawEvidence = <<EvidenceRecords[1]>>
    /\ ResolvedEdge.source_identity \in NodeIdentitySet(rawNodes)
    /\ ResolvedEdge.resolution.status = "resolved"
    /\ ResolvedEdge.resolution.target \notin NodeIdentitySet(rawNodes)
    /\ error = ResolvedTargetMissing
    /\ ~published /\ EmptyOutput
MissingTargetOnlyIsRejected ==
    mode = "missing-target-only" /\ phase \in {"published", "rejected"} =>
        MissingTargetOnlyRejection
SourceBeforeTargetRejection ==
    mode = "membership-precedence" /\ phase \in {"published", "rejected"} =>
        /\ rawNodes = <<"r1">>
        /\ rawEdges \in {MembershipPrecedenceForward, MembershipPrecedenceReverse}
        /\ MembershipError(rawNodes, rawEdges) = EdgeSourceMissing
        /\ phase = "rejected"
        /\ error = EdgeSourceMissing
        /\ EmptyOutput
        /\ ~published
MembershipPrecedenceForwardRejected ==
    mode = "membership-precedence" /\ phase \in {"published", "rejected"}
        /\ rawEdges = MembershipPrecedenceForward =>
            /\ phase = "rejected"
            /\ error = EdgeSourceMissing
            /\ EmptyOutput
            /\ ~published
MembershipPrecedenceReverseRejected ==
    mode = "membership-precedence" /\ phase \in {"published", "rejected"}
        /\ rawEdges = MembershipPrecedenceReverse =>
            /\ phase = "rejected"
            /\ error = EdgeSourceMissing
            /\ EmptyOutput
            /\ ~published
EmptyCompletePublication ==
    /\ phase = "empty-published"
    /\ coverage = "complete"
    /\ rawNodes = <<>> /\ rawEdges = <<>> /\ rawEdgeEvidenceKeys = <<>> /\ rawEvidence = <<>>
    /\ published /\ EmptyOutput /\ error = NoError
EmptyCompleteIsPublished ==
    mode = "edge" /\ phase \in {"published", "empty-published", "rejected"} => EmptyCompletePublication
UnavailableCoverageIsRejected == coverage \in {"failed", "unobserved"} =>
    /\ EmptyOutput /\ ~published
    /\ (phase = "unobserved" \/ (phase \in {"unavailable", "rejected"} /\ error = UnavailableError(coverage)))
CanonicalOutput ==
    /\ nodes = CanonicalNodes
    /\ edges = CanonicalEdges
    /\ edgeEvidenceKeys = CanonicalEdgeEvidenceKeys
    /\ evidence = CanonicalEvidence
ResolvedAndUnresolvedPreserved == mode \in {"happy", "partial"} /\ phase = "published" =>
    /\ published
    /\ error = NoError
    /\ coverage = (IF mode = "partial" THEN "partial" ELSE "complete")
    /\ CanonicalOutput
ResolvedClaimRemainsUnverified == mode \in {"happy", "partial"} /\ phase = "published" =>
    /\ edges[1].resolution.status = "resolved"
    /\ edges[1].verification_status = "unverified-claim"
    /\ ~\E edge \in SeqToSet(edges) : edge.verification_status = "verified-resolved"
NotReachedResolvedClaimRemainsUnverified == ~(mode \in {"happy", "partial"} /\
    phase = "published" /\
    ResolvedClaimRemainsUnverified)
PreviousCanonicalOutput ==
    /\ previousNodes = CanonicalNodes
    /\ previousEdges = CanonicalEdges
    /\ previousEdgeEvidenceKeys = CanonicalEdgeEvidenceKeys
    /\ previousEvidence = CanonicalEvidence
ReplacementOutput ==
    /\ nodes = <<"r3">>
    /\ edges = <<ReplacementEdge>>
    /\ edgeEvidenceKeys = <<ReplacementObservationKey>>
    /\ evidence = <<EvidenceRecords[4]>>
PreviousReplacementOutput ==
    /\ previousNodes = <<"r3">>
    /\ previousEdges = <<ReplacementEdge>>
    /\ previousEdgeEvidenceKeys = <<ReplacementObservationKey>>
    /\ previousEvidence = <<EvidenceRecords[4]>>
ReplaySuccessStable == mode = "replacement" /\ attempt = "replay" /\ phase = "published" =>
    /\ published /\ coverage = "complete"
    /\ CanonicalOutput
    /\ PreviousCanonicalOutput
RepeatSuccessStable == mode = "replacement" /\ attempt = "repeat" /\ phase = "published" =>
    /\ published /\ coverage = "complete"
    /\ ReplacementOutput
    /\ PreviousCanonicalOutput
DuplicateNodeInput ==
    /\ coverage = "complete"
    /\ rawNodes \in (IF mode = "replacement" THEN ReplacementDuplicateInputs ELSE {DuplicateNodes})
    /\ rawEdges = <<ReplacementEdge>>
    /\ rawEdgeEvidenceKeys = <<ReplacementObservationKey>>
    /\ rawEvidence = <<EvidenceRecords[4]>>
ReplacementRejection == DuplicateNodeInput /\ DuplicateNodeRejection /\ PreviousReplacementOutput
FailedReplacementClearsPublication ==
    mode = "replacement" /\ attempt = "failure-replacement" /\ phase \in {"published", "rejected"} =>
        ReplacementRejection
TwoDuplicateNodesRejection ==
    /\ rawNodes \in {DuplicateNodesForward, DuplicateNodesReverse}
    /\ coverage = "complete"
    /\ rawEdges = <<ResolvedEdge>>
    /\ rawEdgeEvidenceKeys = <<DirectObservationKey>>
    /\ rawEvidence = <<EvidenceRecords[1]>>
    /\ MembershipError(rawNodes, rawEdges) = NoError
    /\ DuplicateNodeRejection
TwoDuplicateNodesSelectFirst ==
    mode = "duplicate-node-order" /\ phase \in {"published", "rejected"} =>
        TwoDuplicateNodesRejection
RejectedTypedWitness == phase = "rejected" /\ error.kind = "duplicate-node-id" =>
    IF mode = "duplicate-node-order" THEN TwoDuplicateNodesRejection
    ELSE DuplicateNodeInput /\ DuplicateNodeRejection
DuplicateEdgeOutput ==
    /\ nodes = CanonicalNodes
    /\ edges = <<ResolvedEdge, ResolvedEdge>>
    /\ edgeEvidenceKeys = <<DirectObservationKey, DirectObservationKey>>
    /\ evidence = CanonicalEvidence
DuplicateEdgeOccurrencesPreserved == mode = "duplicate-edge" /\ phase = "published" =>
    published /\ DuplicateEdgeOutput
EdgeKeyInput ==
    /\ rawEdges = <<ReplacementEdge, ReplacementEdge>>
TargetPathOrderingInput ==
    /\ rawEdges[4] = TargetPathTwoEdge
    /\ rawEdges[5] = TargetPathOneEdge
    /\ rawEdgeEvidenceKeys[4] = DirectObservationKey
    /\ rawEdgeEvidenceKeys[5] = InferredObservationKey
    /\ TargetPathOneEdge.source_identity = TargetPathTwoEdge.source_identity
    /\ TargetPathOneEdge.relation = TargetPathTwoEdge.relation
    /\ TargetPathOneEdge.provenance = TargetPathTwoEdge.provenance
    /\ ReferenceIdentity(TargetPathOneEdge) = ReferenceIdentity(TargetPathTwoEdge)
    /\ TargetPathOneEdge.resolution.target = TargetPathTwoEdge.resolution.target
    /\ TargetPathOneEdge.target_mode = TargetPathTwoEdge.target_mode
    /\ TargetPathOneEdge.target_path = <<1>>
    /\ TargetPathTwoEdge.target_path = <<2>>
    /\ PositionOf(TargetPathOrder, TargetPathTwoEdge.target_path) >
        PositionOf(TargetPathOrder, TargetPathOneEdge.target_path)
    /\ PositionOf(OpaqueObservationKeys, DirectObservationKey) <
        PositionOf(OpaqueObservationKeys, InferredObservationKey)
TargetPathOrderingOutput ==
    /\ phase = "published" /\ published /\ coverage = "complete"
    /\ edges[2] = TargetPathOneEdge
    /\ edges[3] = TargetPathTwoEdge
    /\ edgeEvidenceKeys[2] = InferredObservationKey
    /\ edgeEvidenceKeys[3] = DirectObservationKey
    /\ edges[2].target_path = <<1>>
    /\ edges[3].target_path = <<2>>
    /\ EdgeMultisetPreserved
TargetPathOrderingWitness == mode = "mixed-edge-order" /\ phase = "published" =>
    /\ TargetPathOrderingInput
    /\ TargetPathOrderingOutput
MixedEdgeOrderingInput ==
    /\ rawNodes = <<ScopedNodeRecordTwo, "r3", "r1", ScopedNodeRecordOne>>
    /\ rawEdges = <<TargetAccountSecondEdge, TargetAccountFirstEdge, SourceOrderConflictEdge,
        TargetPathTwoEdge, TargetPathOneEdge>>
    /\ rawEdgeEvidenceKeys = <<DirectObservationKey, InferredObservationKey,
        ReplacementObservationKey, DirectObservationKey, InferredObservationKey>>
    /\ rawEvidence = <<EvidenceRecords[4], EvidenceRecords[2]>>
EdgeKeyOutput ==
    /\ phase = "published" /\ published /\ coverage = "complete"
    /\ nodes = <<"r1", "r3">>
    /\ edges = <<ReplacementEdge, ReplacementEdge>>
    /\ edgeEvidenceKeys = <<DirectObservationKey, ReplacementObservationKey>>
EdgeKeyPeriodsOutput == EdgeKeyOutput /\ evidence = <<EvidenceRecords[1], EvidenceRecords[4]>>
SameReferenceAcrossOutcomesOutput ==
    /\ phase = "published" /\ published /\ coverage = "complete"
    /\ rawEdges = <<CrossOutcomeResolvedEdge, CrossOutcomeAmbiguousEdge, CrossOutcomeUnresolvedEdge>>
    /\ rawEdgeEvidenceKeys = <<InferredObservationKey, DirectObservationKey, DirectObservationKey>>
    /\ edges = CrossOutcomeEdges
    /\ edgeEvidenceKeys = CrossOutcomeEdgeEvidenceKeys
    /\ ReferenceIdentity(CrossOutcomeResolvedEdge) = ReferenceIdentity(CrossOutcomeUnresolvedEdge)
    /\ ReferenceIdentity(CrossOutcomeResolvedEdge) = ReferenceIdentity(CrossOutcomeAmbiguousEdge)
    /\ CrossOutcomeResolvedEdge.resolution.status = "resolved"
    /\ CrossOutcomeAmbiguousEdge.resolution.status = "ambiguous"
    /\ CrossOutcomeUnresolvedEdge.resolution.status = "unresolved"
    /\ nodes = CanonicalNodes
    /\ edges = CrossOutcomeEdges
    /\ edgeEvidenceKeys = CrossOutcomeEdgeEvidenceKeys
    /\ evidence = CanonicalEvidence
    /\ Cardinality({i \in DOMAIN edges :
        ReferenceIdentity(edges[i]) = ReferenceIdentity(CrossOutcomeResolvedEdge)}) = 3
    /\ {edges[i].resolution.status : i \in DOMAIN edges} = {"resolved", "ambiguous", "unresolved"}
SameReferenceAcrossOutcomesPreserved == mode = "cross-outcome" /\ phase = "published" =>
    /\ SameReferenceAcrossOutcomesOutput
    /\ EdgeProjectionMultiplicityPreserved
    /\ EdgeSourceMultiplicityPreserved
    /\ EdgeSourceReferenceMultiplicityPreserved
AmbiguousOutcomePreserved == mode = "cross-outcome" /\ phase = "published" =>
    /\ SameReferenceAcrossOutcomesOutput
    /\ Cardinality({i \in DOMAIN edges : edges[i] = CrossOutcomeAmbiguousEdge}) = 1
    /\ edges[2] = CrossOutcomeAmbiguousEdge
    /\ edges[2].resolution.target = NodeIdentity("r2")
    /\ edges[2].resolution.candidates = <<NodeIdentity("r1"), NodeIdentity("r2")>>
    /\ edges[2].verification_status = "unverified-claim"
    /\ SeqToSet(edges[2].resolution.candidates) \subseteq NodeIdentitySet(nodes)
MixedEdgeOrderingOutput ==
    /\ phase = "published" /\ published /\ coverage = "complete"
    /\ rawNodes = <<ScopedNodeRecordTwo, "r3", "r1", ScopedNodeRecordOne>>
    /\ rawEdges = <<TargetAccountSecondEdge, TargetAccountFirstEdge, SourceOrderConflictEdge,
        TargetPathTwoEdge, TargetPathOneEdge>>
    /\ rawEdgeEvidenceKeys = <<DirectObservationKey, InferredObservationKey,
        ReplacementObservationKey, DirectObservationKey, InferredObservationKey>>
    /\ rawEvidence = <<EvidenceRecords[4], EvidenceRecords[2]>>
    /\ nodes = <<"r1", "r3", ScopedNodeRecordOne, ScopedNodeRecordTwo>>
    /\ edges = <<TargetAccountFirstEdge, TargetPathOneEdge, TargetPathTwoEdge,
        TargetAccountSecondEdge, SourceOrderConflictEdge>>
    /\ edgeEvidenceKeys = <<InferredObservationKey, InferredObservationKey, DirectObservationKey,
        DirectObservationKey, ReplacementObservationKey>>
    /\ evidence = <<EvidenceRecords[4], EvidenceRecords[2]>>
    /\ EdgeMultisetPreserved
    /\ EdgeSourcePrimaryOrder
TargetFieldsBeforeReferenceWitness == mode = "mixed-edge-order" /\ phase = "published" =>
    /\ MixedEdgeOrderingInput
    /\ MixedEdgeOrderingOutput
    /\ TargetAccountFirstEdge.resolution.target[1] = AccountId
    /\ TargetAccountSecondEdge.resolution.target[1] = "210987654321"
    /\ PositionOf(EdgeReferenceOrder, TargetAccountSecondEdge.reference_identity) <
        PositionOf(EdgeReferenceOrder, TargetAccountFirstEdge.reference_identity)
    /\ edges[1] = TargetAccountFirstEdge
    /\ edges[4] = TargetAccountSecondEdge
SourceIdentityBeforeRelationWitness == mode = "mixed-edge-order" /\ phase = "published" =>
    /\ MixedEdgeOrderingInput
    /\ MixedEdgeOrderingOutput
    /\ PositionOf(NodeIdentityOrder, TargetAccountFirstEdge.source_identity) <
        PositionOf(NodeIdentityOrder, SourceOrderConflictEdge.source_identity)
    /\ PositionOf(EdgeRelationOrder, SourceOrderConflictEdge.relation) <
        PositionOf(EdgeRelationOrder, TargetAccountFirstEdge.relation)
    /\ edges[1].source_identity = TargetAccountFirstEdge.source_identity
    /\ edges[5].source_identity = SourceOrderConflictEdge.source_identity
MixedEdgeOrderingWitness == mode = "mixed-edge-order" /\ phase = "published" =>
    /\ MixedEdgeOrderingInput
    /\ MixedEdgeOrderingOutput
    /\ TargetFieldsBeforeReferenceWitness
    /\ SourceIdentityBeforeRelationWitness
    /\ TargetPathOrderingWitness
NotReachedMixedEdgeOrdering ==
    ~(mode = "mixed-edge-order" /\ phase = "published" /\ MixedEdgeOrderingInput /\ MixedEdgeOrderingOutput)
NotReachedMixedEdgeOrderingInput ==
    ~(mode = "mixed-edge-order" /\ phase \in {"input", "published"} /\ MixedEdgeOrderingInput)
NotReachedTargetPathOrdering ==
    ~(mode = "mixed-edge-order" /\ phase = "published" /\
        TargetPathOrderingWitness /\ EdgeTargetPathPrimaryOrder)
SameKeyDifferentResolvedTargetOutput ==
    /\ phase = "published" /\ published /\ coverage = "complete"
    /\ rawEdges = <<SameKeyTargetThreeEdge, SameKeyTargetTwoEdge>>
    /\ rawEdgeEvidenceKeys = <<DirectObservationKey, DirectObservationKey>>
    /\ ReferenceIdentity(SameKeyTargetThreeEdge) = ReferenceIdentity(SameKeyTargetTwoEdge)
    /\ SameKeyTargetThreeEdge.resolution.target # SameKeyTargetTwoEdge.resolution.target
    /\ nodes = CanonicalNodesThree
    /\ edges = SameKeyTargetEdges
    /\ edgeEvidenceKeys = SameKeyTargetEdgeEvidenceKeys
    /\ evidence = CanonicalEvidence
    /\ Cardinality({i \in DOMAIN edges :
        ReferenceIdentity(edges[i]) = ReferenceIdentity(SameKeyTargetTwoEdge)}) = 2
    /\ {edges[i].resolution.target : i \in DOMAIN edges} =
        {NodeIdentity("r2"), NodeIdentity("r3")}
SameKeyDifferentResolvedTargetPreserved == mode = "same-key-target" /\ phase = "published" =>
    /\ SameKeyDifferentResolvedTargetOutput
    /\ EdgeProjectionMultiplicityPreserved
    /\ EdgeSourceMultiplicityPreserved
    /\ EdgeSourceReferenceMultiplicityPreserved
SameKeyDifferentResolvedTargetWitness == mode = "same-key-target" /\ phase = "published" =>
    /\ SameKeyDifferentResolvedTargetOutput
    /\ EdgeProjectionMultiplicityPreserved
    /\ EdgeSourceMultiplicityPreserved
    /\ EdgeSourceReferenceMultiplicityPreserved
EdgeKeyOrderAndEvidencePeriodsPreserved == mode = "edge-key-periods" /\ phase = "published" =>
    EdgeKeyPeriodsOutput
EdgeKeysWithoutFactsOutput == EdgeKeyOutput /\ evidence = <<>>
EdgeKeysWithoutFactsPreserved == mode = "edge-key-no-facts" /\ phase \in {"published", "rejected"} =>
    EdgeKeyInput /\ rawEvidence = <<>> /\ EdgeKeysWithoutFactsOutput
NotReachedEdgeKeyPeriods == ~(mode = "edge-key-periods" /\ EdgeKeyInput /\
    rawEvidence = <<EvidenceRecords[4], EvidenceRecords[1]>> /\ EdgeKeyPeriodsOutput)
NotReachedSameReferenceAcrossOutcomes == ~(mode = "cross-outcome" /\
    rawEdges = <<CrossOutcomeResolvedEdge, CrossOutcomeAmbiguousEdge, CrossOutcomeUnresolvedEdge>> /\
    rawEdgeEvidenceKeys = <<InferredObservationKey, DirectObservationKey, DirectObservationKey>> /\
    SameReferenceAcrossOutcomesOutput)
NotReachedAmbiguousOutcome == ~(mode = "cross-outcome" /\
    phase = "published" /\
    AmbiguousOutcomePreserved)
NotReachedSameKeyDifferentResolvedTarget == ~(mode = "same-key-target" /\
    rawEdges = <<SameKeyTargetThreeEdge, SameKeyTargetTwoEdge>> /\
    rawEdgeEvidenceKeys = <<DirectObservationKey, DirectObservationKey>> /\
    SameKeyDifferentResolvedTargetOutput)
NotReachedEdgeKeysWithoutFacts == ~(mode = "edge-key-no-facts" /\ EdgeKeyInput /\
    rawEvidence = <<>> /\ EdgeKeysWithoutFactsOutput)
NotReachedHappy == ~(mode = "happy" /\ phase = "published" /\ published /\ coverage = "complete" /\ CanonicalOutput)
NotReachedFailure == ~(mode = "failure" /\ DuplicateNodeRejection /\ DuplicateNodeInput)
NotReachedMissingTargetOnly == ~(mode = "missing-target-only" /\ MissingTargetOnlyRejection)
NotReachedDuplicateNodesForward == ~(mode = "duplicate-node-order" /\
    rawNodes = DuplicateNodesForward /\ TwoDuplicateNodesRejection)
NotReachedDuplicateNodesReverse == ~(mode = "duplicate-node-order" /\
    rawNodes = DuplicateNodesReverse /\ TwoDuplicateNodesRejection)
NotReachedEdge == ~(mode = "edge" /\ EmptyCompletePublication)
NotReachedUnavailable == ~(mode = "failed" /\ phase = "rejected" /\ coverage = "failed" /\
    error = UnavailableError("failed") /\ EmptyOutput /\ ~published)
NotReachedUnobserved == ~(mode = "unobserved" /\ phase = "rejected" /\ coverage = "unobserved" /\
    error = UnavailableError("unobserved") /\ EmptyOutput /\ ~published)
NotReachedPartial == ~(mode = "partial" /\ phase = "published" /\ coverage = "partial" /\ published /\ CanonicalOutput)
NotReachedDuplicateEvidence == ~(mode = "duplicate-evidence" /\ attempt = "precedence" /\ CombinedPrecedenceRejection)
NotReachedDuplicateEdge == ~(mode = "duplicate-edge" /\ phase = "published" /\ published /\ DuplicateEdgeOutput)
ReplacementRejectionFor(inputNodes) ==
    /\ mode = "replacement"
    /\ attempt = "failure-replacement"
    /\ rawNodes = inputNodes
    /\ ReplacementRejection
NotReachedReplacement == ~ReplacementRejectionFor(DuplicateNodes)
NotReachedNonR1Replacement == ~ReplacementRejectionFor(NonR1DuplicateNodes)
====
