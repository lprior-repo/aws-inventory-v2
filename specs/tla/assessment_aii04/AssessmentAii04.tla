---- MODULE AssessmentAii04 ----
EXTENDS Naturals, FiniteSets, Sequences

VARIABLES phase, complete, declarations, mappings, indexedIdentities, results, source, relationship
vars == <<phase, complete, declarations, mappings, indexedIdentities, results, source, relationship>>

Phases == {"ready", "matched", "rejected", "recovered", "done"}
Ids == {"none", "physical", "other"}
Accounts == {"111122223333", "999988887777"}
Regions == {"us-east-1", "us-west-2"}
Kinds == {"aws::ec2::instance", "aws::ec2::volume", "aws::ec2::network_interface"}
ResourceTypes == {"AWS::EC2::Instance"}
IndexedIdentity == [id: Ids, account: Accounts, region: Regions, kind: Kinds]
RelationshipState == {"unverified", "verified"}
Reasons == {"none", "missing", "linked", "no-exact", "ambiguous", "scope", "account", "region", "account-region", "incomplete", "mapping"}

KindCandidate(declaration, candidate, mappingRows) ==
    /\ declaration.physicalId = candidate.id
    /\ \E mapping \in mappingRows :
        /\ mapping.resourceType = declaration.resourceType
        /\ mapping.kind = candidate.kind

ExactCandidate(declaration, candidate, mappingRows) ==
    /\ KindCandidate(declaration, candidate, mappingRows)
    /\ declaration.account = candidate.account
    /\ declaration.region = candidate.region

Classify(declaration, candidateRows, mappingRows, inventoryComplete) ==
    LET exact == {candidate \in candidateRows : ExactCandidate(declaration, candidate, mappingRows)}
        typed == {candidate \in candidateRows : KindCandidate(declaration, candidate, mappingRows)}
        typeMappings == {mapping \in mappingRows : mapping.resourceType = declaration.resourceType}
        mappedKinds == {mapping.kind : mapping \in typeMappings}
        accountOnly == {candidate \in typed : candidate.account # declaration.account /\ candidate.region = declaration.region}
        regionOnly == {candidate \in typed : candidate.account = declaration.account /\ candidate.region # declaration.region}
        both == {candidate \in typed : candidate.account # declaration.account /\ candidate.region # declaration.region}
    IN IF declaration.physicalId = "none" THEN "missing"
       ELSE IF Cardinality(mappedKinds) = 0 THEN "mapping"
       ELSE IF Cardinality(mappedKinds) > 2 THEN "mapping"
       ELSE IF Cardinality(exact) = 1 THEN "linked"
       ELSE IF Cardinality(exact) > 1 THEN "ambiguous"
       ELSE IF ~inventoryComplete THEN "incomplete"
       ELSE IF both # {} THEN "account-region"
       ELSE IF accountOnly # {} /\ regionOnly = {} THEN "account"
       ELSE IF regionOnly # {} /\ accountOnly = {} THEN "region"
       ELSE IF accountOnly # {} /\ regionOnly # {} THEN "scope"
       ELSE "no-exact"

InitialDeclarations ==
    <<[physicalId |-> "physical", account |-> "111122223333", region |-> "us-east-1", resourceType |-> "AWS::EC2::Instance"],
      [physicalId |-> "none", account |-> "111122223333", region |-> "us-east-1", resourceType |-> "AWS::EC2::Instance"]>>
InitialMappings == {[resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::instance"]}
ExactCandidates == {[id |-> "physical", account |-> "111122223333", region |-> "us-east-1", kind |-> "aws::ec2::instance"]}

Init ==
    /\ phase = "ready"
    /\ complete = TRUE
    /\ declarations = InitialDeclarations
    /\ mappings = InitialMappings
    /\ indexedIdentities = ExactCandidates
    /\ results = <<"none", "none">>
    /\ source = "initial"
    /\ relationship = "unverified"

ExactMatch ==
    /\ phase = "ready"
    /\ results' = <<Classify(declarations[1], indexedIdentities, mappings, complete), Classify(declarations[2], indexedIdentities, mappings, complete)>>
    /\ relationship' = "verified"
    /\ phase' = "matched"
    /\ UNCHANGED <<complete, declarations, mappings, indexedIdentities, source>>

RejectNoExact ==
    /\ phase = "matched"
    /\ indexedIdentities' = {}
    /\ results' = <<Classify(declarations[1], {}, mappings, complete), Classify(declarations[2], {}, mappings, complete)>>
    /\ relationship' = "unverified"
    /\ phase' = "rejected"
    /\ UNCHANGED <<complete, declarations, mappings, source>>

RecoverExact ==
    /\ phase = "rejected"
    /\ complete' = TRUE
    /\ indexedIdentities' = ExactCandidates
    /\ results' = <<Classify(declarations[1], ExactCandidates, mappings, TRUE), Classify(declarations[2], ExactCandidates, mappings, TRUE)>>
    /\ phase' = "recovered"
    /\ UNCHANGED <<declarations, mappings, source, relationship>>

PartialUnrelatedCoverage ==
    /\ phase = "ready"
    /\ complete' = FALSE
    /\ mappings' = mappings
    /\ indexedIdentities' = ExactCandidates
    /\ results' = <<Classify(declarations[1], ExactCandidates, mappings, FALSE), Classify(declarations[2], ExactCandidates, mappings, FALSE)>>
    /\ relationship' = "verified"
    /\ phase' = "matched"
    /\ UNCHANGED <<declarations, source>>

FailedSourceScope ==
    /\ phase = "ready"
    /\ complete' = TRUE
    /\ mappings' = mappings
    /\ indexedIdentities' = ExactCandidates
    /\ results' = <<Classify(declarations[1], ExactCandidates, mappings, TRUE), Classify(declarations[2], ExactCandidates, mappings, TRUE)>>
    /\ relationship' = "unverified"
    /\ phase' = "matched"
    /\ UNCHANGED <<declarations, source>>


AmbiguousMapping ==
    /\ phase = "ready"
    /\ mappings' = {[resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::instance"], [resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::volume"], [resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::network_interface"]}
    /\ indexedIdentities' = {[id |-> "physical", account |-> "111122223333", region |-> "us-east-1", kind |-> "aws::ec2::instance"]}
    /\ results' = <<Classify(declarations[1], indexedIdentities', mappings', TRUE), "missing">>
    /\ phase' = "rejected"
    /\ UNCHANGED <<complete, declarations, source, relationship>>

AmbiguousExact ==
    /\ phase = "ready"
    /\ mappings' = {[resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::instance"], [resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::volume"]}
    /\ indexedIdentities' = {[id |-> "physical", account |-> "111122223333", region |-> "us-east-1", kind |-> "aws::ec2::instance"], [id |-> "physical", account |-> "111122223333", region |-> "us-east-1", kind |-> "aws::ec2::volume"]}
    /\ results' = <<Classify(declarations[1], indexedIdentities', mappings', TRUE), "missing">>
    /\ phase' = "rejected"
    /\ UNCHANGED <<complete, declarations, source, relationship>>

CrossScope ==
    /\ phase = "ready"
    /\ indexedIdentities' = {[id |-> "physical", account |-> "999988887777", region |-> "us-east-1", kind |-> "aws::ec2::instance"]}
    /\ results' = <<Classify(declarations[1], indexedIdentities', mappings, TRUE), Classify(declarations[2], indexedIdentities', mappings, TRUE)>>
    /\ phase' = "rejected"
    /\ UNCHANGED <<complete, declarations, mappings, source, relationship>>

PartialNoMatch ==
    /\ phase = "ready"
    /\ complete' = FALSE
    /\ indexedIdentities' = {}
    /\ results' = <<Classify(declarations[1], {}, mappings, FALSE), Classify(declarations[2], {}, mappings, FALSE)>>
    /\ phase' = "rejected"
    /\ UNCHANGED <<declarations, mappings, source, relationship>>

PartialExact ==
    /\ phase = "ready"
    /\ complete' = FALSE
    /\ indexedIdentities' = ExactCandidates
    /\ LET updated == [declarations EXCEPT ![2].physicalId = "other"]
       IN /\ declarations' = updated
          /\ results' = <<Classify(updated[1], ExactCandidates, mappings, FALSE), Classify(updated[2], ExactCandidates, mappings, FALSE)>>
    /\ phase' = "matched"
    /\ UNCHANGED <<mappings, source, relationship>>

PartialMultipleKindExact ==
    /\ phase = "ready"
    /\ complete' = FALSE
    /\ mappings' = {[resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::instance"], [resourceType |-> "AWS::EC2::Instance", kind |-> "aws::ec2::volume"]}
    /\ indexedIdentities' = ExactCandidates
    /\ results' = <<Classify(declarations[1], ExactCandidates, mappings, FALSE), "missing">>
    /\ phase' = "matched"
    /\ UNCHANGED <<declarations, source, relationship>>

Terminal ==
    /\ phase \in {"matched", "rejected", "recovered", "done"}
    /\ phase' = "done"
    /\ UNCHANGED <<complete, declarations, mappings, indexedIdentities, results, source, relationship>>

Next == ExactMatch \/ RejectNoExact \/ RecoverExact \/ AmbiguousMapping \/ AmbiguousExact \/ CrossScope \/ PartialNoMatch \/ PartialExact \/ PartialMultipleKindExact \/ PartialUnrelatedCoverage \/ FailedSourceScope \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ complete \in BOOLEAN
    /\ relationship \in RelationshipState
    /\ Len(declarations) = 2
    /\ declarations[1].physicalId \in Ids
    /\ declarations[2].physicalId \in Ids
    /\ declarations[1].account \in Accounts
    /\ declarations[2].account \in Accounts
    /\ declarations[1].region \in Regions
    /\ declarations[2].region \in Regions
    /\ declarations[1].resourceType \in ResourceTypes
    /\ declarations[2].resourceType \in ResourceTypes
    /\ mappings \subseteq {[resourceType |-> resourceType, kind |-> kind] : resourceType \in ResourceTypes, kind \in Kinds}
    /\ indexedIdentities \subseteq IndexedIdentity
    /\ Len(results) = 2
    /\ results[1] \in Reasons
    /\ results[2] \in Reasons

LinkedRequiresExact ==
    results[1] = "linked" =>
        Cardinality({candidate \in indexedIdentities : ExactCandidate(declarations[1], candidate, mappings)}) = 1

MissingIsRetained ==
    results[2] = "missing" => declarations[2].physicalId = "none"

NoStaleResult ==
    phase = "rejected" => results[1] \in {"no-exact", "ambiguous", "scope", "account", "region", "account-region", "incomplete", "mapping"}

RelationshipRequiresCurrentSourceScope ==
    relationship = "verified" =>
        results[1] = "linked" /\ source = "initial" /\ phase \in {"matched", "recovered"}

NotReachedHappy == ~(phase = "matched" /\ results = <<"linked", "missing">> /\ complete)
NotReachedFailure == ~(phase = "rejected" /\ results[1] = "no-exact")
NotReachedEdge == ~(phase = "rejected" /\ results[1] = "ambiguous")
NotReachedMapping == ~(phase = "rejected" /\ results[1] = "mapping")
NotReachedScope == ~(phase = "rejected" /\ results[1] \in {"account", "region", "account-region", "scope"})

NotReachedIncomplete == ~(phase = "rejected" /\ results[1] = "incomplete")
NotReachedPartialExact == ~(phase = "matched" /\ results[1] = "linked" /\ ~complete)
NotReachedPartialCoverage == ~(phase = "matched" /\ results[1] = "linked" /\ relationship = "verified" /\ ~complete)
NotReachedFailedScope == ~(phase = "matched" /\ results[1] = "linked" /\ relationship = "unverified" /\ complete)
====
