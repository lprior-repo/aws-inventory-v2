---- MODULE AssessmentAiestate ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Scenario, CatalogKinds

Scenarios == {"happy", "failure", "edge", "default-flag", "scope-collision", "gateway-attachments", "route-table-evidence", "vpc-conflict", "vpc-conflict-reverse", "vpc-conflict-recovery", "vpc-incomplete"}
CatalogKindUniverse == {"AWS::EC2::VPC", "AWS::EC2::InternetGateway", "AWS::EC2::RouteTable", "AWS::S3::Bucket"}
CatalogOnlyKind == "AWS::ApiOnly::Ec2AccountAttribute"
RowKinds == {"defaultVpc", "foreignDefaultVpc", "ownedVpc", "otherDefaultVpc", "defaultGateway", "ownedGateway", "gatewayOnMissingVpc", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "catalogOnly", "missingScopeGateway", "foreignDefaultGateway", "malformedVpcEvidence", "partialVpcEvidence", "partialVpcGateway", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMalformedField", "routeTableMissingVpcId", "routeTableInvalidAssociations", "routeTableUnresolvedField", "conflictDefaultVpc", "conflictOwnedVpc", "conflictRouteTable", "conflictGateway", "incompleteVpc", "incompleteVpcRouteTable", "unknown", "unreadable", "candidateVpc", "candidateGateway", "scopeCollisionDefaultVpc", "scopeCollisionGateway", "scopeCollisionForeignDefaultVpc", "detachedGateway", "mixedPartialGateway"}
EvidenceKinds == {"defaultGateway", "ownedGateway", "gatewayOnMissingVpc", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMalformedField", "routeTableMissingVpcId", "routeTableInvalidAssociations", "routeTableUnresolvedField", "missingScopeGateway", "foreignDefaultGateway", "partialVpcGateway", "candidateGateway", "scopeCollisionGateway", "conflictGateway", "detachedGateway", "mixedPartialGateway"}
GatewayRows == {"defaultGateway", "ownedGateway", "gatewayOnMissingVpc", "missingScopeGateway", "foreignDefaultGateway", "partialVpcGateway", "candidateGateway", "scopeCollisionGateway", "conflictGateway", "detachedGateway", "mixedPartialGateway"}
RouteTableRows == {"defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMalformedField", "routeTableMissingVpcId", "routeTableInvalidAssociations", "routeTableUnresolvedField", "conflictRouteTable", "incompleteVpcRouteTable"}
Dispositions == {"deployed", "excluded", "unknown", "unreadable"}
Statuses == {"none", "success", "unverified"}
Phases == {"ready", "observing", "classifying", "finalizing", "terminal"}
Bases == {"self", "defaultVpc", "ownedVpc", "missingScope", "main", "none", "evidenceFailure", "partialVpc", "partialResourceEvidence", "partialAttachment", "ambiguousVpc", "unresolvedField", "incompleteVpc"}
Scopes == {"account-a", "account-b"} \X {"region-a", "region-b"}
ScopeOf(row) ==
    CASE row = "scopeCollisionDefaultVpc" -> <<"account-a", "region-b">>
      [] row = "scopeCollisionForeignDefaultVpc" -> <<"account-b", "region-a">>
      [] row \in {"foreignDefaultVpc", "foreignDefaultGateway"} -> <<"account-b", "region-b">>
      [] OTHER -> <<"account-a", "region-a">>
VpcIdOf(row) ==
    CASE row \in {"defaultVpc", "defaultGateway", "defaultRouteTable"} -> "vpc-default-a"
      [] row \in {"ownedVpc", "ownedGateway", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMalformedField", "routeTableMissingVpcId", "routeTableInvalidAssociations", "routeTableUnresolvedField"} -> "vpc-owned-a"
      [] row \in {"foreignDefaultVpc", "foreignDefaultGateway"} -> "vpc-default-b"
      [] row = "otherDefaultVpc" -> "vpc-other-a"
      [] row = "routeTableOnDifferentVpc" -> "vpc-unlisted-a"
      [] row \in {"conflictDefaultVpc", "conflictOwnedVpc", "conflictRouteTable", "conflictGateway"} -> "vpc-same-scope-conflict"
      [] row \in {"incompleteVpc", "incompleteVpcRouteTable"} -> "vpc-default-a"
      [] row \in {"partialVpcEvidence", "partialVpcGateway"} -> "vpc-partial-a"
      [] row \in {"candidateVpc", "candidateGateway"} -> "vpc-candidate"
      [] row \in {"scopeCollisionDefaultVpc", "scopeCollisionGateway", "scopeCollisionForeignDefaultVpc"} -> "vpc-scope-collision"
      [] OTHER -> "vpc-missing-a"
VpcEvidenceRows == {"defaultVpc", "foreignDefaultVpc", "ownedVpc", "otherDefaultVpc", "scopeCollisionDefaultVpc", "scopeCollisionForeignDefaultVpc", "candidateVpc", "conflictDefaultVpc", "conflictOwnedVpc", "incompleteVpc"}
VpcDefaultValue(row, candidateVpcDefault) == IF row = "candidateVpc" THEN candidateVpcDefault ELSE IF row = "conflictDefaultVpc" THEN TRUE ELSE row \in {"defaultVpc", "foreignDefaultVpc", "otherDefaultVpc", "scopeCollisionDefaultVpc", "scopeCollisionForeignDefaultVpc"}
GatewayAttachments(row) ==
    CASE row = "detachedGateway" -> <<>>
      [] row = "mixedPartialGateway" -> <<[VpcId |-> "vpc-default-a", State |-> "available"], [State |-> "available"]>>
      [] OTHER -> <<[VpcId |-> VpcIdOf(row), State |-> "available"]>>
GatewayAttachmentRows == <<"defaultVpc", "defaultGateway", "detachedGateway", "mixedPartialGateway">>
InternetGatewayInput(row) == [account |-> ScopeOf(row)[1], region |-> ScopeOf(row)[2], kind |-> "AWS::EC2::InternetGateway", id |-> row, record |-> [Attachments |-> GatewayAttachments(row)]]
AssociationValue(kind, main, state, raw) == [kind |-> kind, Main |-> main, hasMain |-> kind # "missing-main", State |-> state, raw |-> raw]
AssociationCollection(kind, values, raw) == [kind |-> kind, values |-> values, raw |-> raw]
AssociationList(values) == AssociationCollection("list", values, "none")
MalformedAssociationCollection(raw) == AssociationCollection("malformed", <<>>, raw)
MalformedAssociation(raw) == AssociationValue("malformed", FALSE, "none", raw)
AssociationValues == {AssociationValue("main", TRUE, "none", "none"), AssociationValue("main", FALSE, "none", "none"), AssociationValue("missing-main", FALSE, "associated", "none"), MalformedAssociation("not-a-map"), AssociationValue("unresolved", FALSE, "none", "unknown-field-id")}
RouteTableAssociations(row) ==
    CASE row = "mainRouteTable" -> AssociationList(<<AssociationValue("main", TRUE, "none", "none")>>)
      [] row = "routeTableMissingMainFlag" -> AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none")>>)
      [] row = "routeTableMissingMainThenMain" -> AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none"), AssociationValue("main", TRUE, "none", "none")>>)
      [] row = "routeTableMainAfterNonMain" -> AssociationList(<<AssociationValue("main", FALSE, "none", "none"), AssociationValue("main", TRUE, "none", "none"), MalformedAssociation("not-a-map")>>)
      [] row = "routeTableMalformedAssociation" -> AssociationList(<<MalformedAssociation("not-a-map")>>)
       [] row = "routeTableMalformedField" -> AssociationList(<<AssociationValue("wrong-type", "not-a-boolean", "associated", "wrong-type")>>)
      [] row = "routeTableInvalidAssociations" -> MalformedAssociationCollection("not-a-list")
      [] row = "routeTableUnresolvedField" -> AssociationList(<<AssociationValue("unresolved", FALSE, "none", "unknown-field-id")>>)
      [] row = "routeTableNoAssociations" -> AssociationList(<<>>)
      [] row \in {"defaultRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingVpcId", "incompleteVpcRouteTable"} -> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>>)
      [] OTHER -> AssociationList(<<>>)
RouteTableEvidenceRows == <<"defaultVpc", "ownedVpc", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMalformedField", "routeTableMissingVpcId", "routeTableInvalidAssociations", "routeTableUnresolvedField">>
RouteTableInput(row) ==
    [account |-> ScopeOf(row)[1], region |-> ScopeOf(row)[2], kind |-> "AWS::EC2::RouteTable", id |-> row,
     record |-> IF row = "routeTableMissingVpcId"
                       THEN [Associations |-> RouteTableAssociations(row)]
                       ELSE IF row = "routeTableMissingAssociations"
                            THEN [VpcId |-> VpcIdOf(row)]
                            ELSE [VpcId |-> VpcIdOf(row), Associations |-> RouteTableAssociations(row)]]
StoredVpcInput(row, candidateVpcDefault) == [account |-> ScopeOf(row)[1], region |-> ScopeOf(row)[2], kind |-> "AWS::EC2::VPC", id |-> VpcIdOf(row), record |-> IF row = "incompleteVpc" THEN [VpcId |-> VpcIdOf(row)] ELSE [VpcId |-> VpcIdOf(row), IsDefault |-> VpcDefaultValue(row, candidateVpcDefault)]]
IsDefault(row, candidateVpcDefault) == IF row \in VpcEvidenceRows \ {"incompleteVpc"} THEN StoredVpcInput(row, candidateVpcDefault).record.IsDefault ELSE FALSE
VpcKey(row) == <<ScopeOf(row), VpcIdOf(row)>>
RouteTableVpcKey(row) == <<<<RouteTableInput(row).account, RouteTableInput(row).region>>, RouteTableInput(row).record.VpcId>>
VpcKeyUniverse == {VpcKey(row) : row \in RowKinds}
Classification == [kind : RowKinds, disposition : Dispositions, basis : Bases]
HappyRows == <<"defaultVpc", "defaultGateway", "ownedVpc", "ownedGateway", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "missingScopeGateway", "unknown", "foreignDefaultGateway", "otherDefaultVpc", "gatewayOnMissingVpc", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "partialVpcEvidence", "partialVpcGateway", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMissingVpcId", "routeTableInvalidAssociations">>
ValidRows == <<"defaultVpc", "defaultGateway", "ownedVpc", "ownedGateway", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "foreignDefaultVpc", "foreignDefaultGateway">>
FailureRows == <<"defaultVpc", "malformedVpcEvidence", "defaultGateway", "ownedVpc", "ownedGateway", "defaultRouteTable", "foreignDefaultVpc", "foreignDefaultGateway">>
CatalogOnlyRows == IF CatalogOnlyKind \in CatalogKinds THEN <<"catalogOnly">> ELSE <<>>
DefaultFlagRows == <<"candidateVpc", "candidateGateway">>
ScopeCollisionRows == <<"scopeCollisionDefaultVpc", "scopeCollisionForeignDefaultVpc", "scopeCollisionGateway">>
InputVpcDefaultFlag(n) == Scenario = "default-flag" /\ n = 1
NeedsEvidence(row) == row \in EvidenceKinds
InputRows(n) ==
    CASE Scenario = "route-table-evidence" -> RouteTableEvidenceRows
      [] Scenario = "edge" -> CatalogOnlyRows
      [] Scenario = "gateway-attachments" -> GatewayAttachmentRows
      [] Scenario = "failure" -> IF n = 2 THEN FailureRows ELSE ValidRows
      [] Scenario = "default-flag" -> DefaultFlagRows
      [] Scenario = "scope-collision" -> ScopeCollisionRows
      [] Scenario = "vpc-conflict" -> <<"conflictDefaultVpc", "conflictOwnedVpc", "conflictRouteTable", "conflictGateway">>
      [] Scenario = "vpc-conflict-reverse" -> <<"conflictOwnedVpc", "conflictDefaultVpc", "conflictRouteTable", "conflictGateway">>
      [] Scenario = "vpc-conflict-recovery" -> IF n = 1 THEN <<"conflictDefaultVpc", "conflictOwnedVpc", "conflictRouteTable", "conflictGateway">> ELSE <<"conflictOwnedVpc", "conflictRouteTable", "conflictGateway">>
      [] Scenario = "vpc-incomplete" -> IF n = 1 THEN <<"defaultVpc", "incompleteVpc", "incompleteVpcRouteTable">> ELSE <<"defaultVpc", "incompleteVpcRouteTable">>
      [] OTHER -> HappyRows
CountValues == 0..24
OutputType == [status : Statuses, deployed : CountValues, excluded : CountValues, unknown : CountValues, unreadable : CountValues, details : Seq(Classification)]
NoOutput == [status |-> "none", deployed |-> 0, excluded |-> 0, unknown |-> 0, unreadable |-> 0, details |-> <<>>]
EvidenceStatus(unknownCount, unreadableCount) == IF unknownCount > 0 \/ unreadableCount > 0 THEN "unverified" ELSE "success"
HasRowWithVpc(inputRows, kind, row) == \E i \in 1..Len(inputRows) : inputRows[i] = kind /\ VpcKey(inputRows[i]) = VpcKey(row)
HasDefaultVpc(inputRows, row, candidateVpcDefault) == \E i \in 1..Len(inputRows) : IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = VpcKey(row)
HasOwnedVpc(inputRows, row, candidateVpcDefault) == \E i \in 1..Len(inputRows) : inputRows[i] \in {"ownedVpc", "candidateVpc"} /\ ~IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = VpcKey(row)
HasPartialVpc(inputRows, row) == HasRowWithVpc(inputRows, "partialVpcEvidence", row)
HasDefaultVpcKeyRaw(inputRows, key, candidateVpcDefault) == \E i \in 1..Len(inputRows) : IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = key
HasOwnedVpcKeyRaw(inputRows, key, candidateVpcDefault) == \E i \in 1..Len(inputRows) : inputRows[i] \in {"ownedVpc", "candidateVpc", "conflictOwnedVpc"} /\ ~IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = key
HasAmbiguousVpcKey(inputRows, key, candidateVpcDefault) == HasDefaultVpcKeyRaw(inputRows, key, candidateVpcDefault) /\ HasOwnedVpcKeyRaw(inputRows, key, candidateVpcDefault)
HasIncompleteVpcKey(inputRows, key) == \E i \in 1..Len(inputRows) : inputRows[i] = "incompleteVpc" /\ VpcKey(inputRows[i]) = key
HasDefaultVpcKey(inputRows, key, candidateVpcDefault) == ~HasAmbiguousVpcKey(inputRows, key, candidateVpcDefault) /\ ~HasIncompleteVpcKey(inputRows, key) /\ HasDefaultVpcKeyRaw(inputRows, key, candidateVpcDefault)
HasOwnedVpcKey(inputRows, key, candidateVpcDefault) == ~HasAmbiguousVpcKey(inputRows, key, candidateVpcDefault) /\ ~HasIncompleteVpcKey(inputRows, key) /\ HasOwnedVpcKeyRaw(inputRows, key, candidateVpcDefault)
HasPartialVpcKey(inputRows, key) == \E i \in 1..Len(inputRows) : inputRows[i] = "partialVpcEvidence" /\ VpcKey(inputRows[i]) = key
GatewayVpcKey(row, attachment) == <<ScopeOf(row), attachment.VpcId>>
GatewayHasMissingVpcId(row) == \E i \in 1..Len(InternetGatewayInput(row).record.Attachments) : "VpcId" \notin DOMAIN InternetGatewayInput(row).record.Attachments[i]
HasUnknownGatewayAttachment(attachments, row, defaultKeys, ownedKeys) ==
    \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i]
        THEN GatewayVpcKey(row, attachments[i]) \notin defaultKeys /\ GatewayVpcKey(row, attachments[i]) \notin ownedKeys
        ELSE FALSE
HasPartialGatewayAttachment(attachments, row, partialKeys) ==
    \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i]
        THEN GatewayVpcKey(row, attachments[i]) \in partialKeys
        ELSE FALSE
HasDefaultGatewayAttachment(attachments, row, defaultKeys) ==
    \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i]
        THEN GatewayVpcKey(row, attachments[i]) \in defaultKeys
        ELSE FALSE
ObservedGatewayClassification(row, observedDefaultVpcKeys, observedOwnedVpcKeys, observedAmbiguousVpcKeys, observedIncompleteVpcKeys, observedPartialVpcKeys) ==
    LET attachments == InternetGatewayInput(row).record.Attachments
        hasUnknownScope == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN LET key == GatewayVpcKey(row, attachments[i]) IN key \notin observedDefaultVpcKeys /\ key \notin observedOwnedVpcKeys /\ key \notin observedAmbiguousVpcKeys /\ key \notin observedIncompleteVpcKeys ELSE FALSE
        hasAmbiguous == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN GatewayVpcKey(row, attachments[i]) \in observedAmbiguousVpcKeys ELSE FALSE
        hasIncomplete == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN GatewayVpcKey(row, attachments[i]) \in observedIncompleteVpcKeys ELSE FALSE
        hasPartialVpc == HasPartialGatewayAttachment(attachments, row, observedPartialVpcKeys)
        hasDefaultVpc == HasDefaultGatewayAttachment(attachments, row, observedDefaultVpcKeys)
    IN IF GatewayHasMissingVpcId(row) THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialAttachment"]
       ELSE IF hasAmbiguous THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"]
       ELSE IF hasIncomplete THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
       ELSE IF hasUnknownScope THEN [kind |-> row, disposition |-> "unknown", basis |-> IF hasPartialVpc THEN "partialVpc" ELSE "missingScope"]
       ELSE IF hasDefaultVpc THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
       ELSE IF Len(attachments) = 0 THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
       ELSE [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"]
EvidenceFailedAtScope(inputRows, scope) == \E i \in 1..Len(inputRows) : inputRows[i] = "malformedVpcEvidence" /\ ScopeOf(inputRows[i]) = scope
OracleGatewayClassification(row, inputRows, candidateVpcDefault) ==
    LET attachments == InternetGatewayInput(row).record.Attachments
        hasMissingVpcId == \E i \in 1..Len(attachments) : "VpcId" \notin DOMAIN attachments[i]
        hasUnknownScope == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN LET key == GatewayVpcKey(row, attachments[i]) IN ~HasDefaultVpcKey(inputRows, key, candidateVpcDefault) /\ ~HasOwnedVpcKey(inputRows, key, candidateVpcDefault) /\ ~HasAmbiguousVpcKey(inputRows, key, candidateVpcDefault) /\ ~HasIncompleteVpcKey(inputRows, key) ELSE FALSE
        hasAmbiguous == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN HasAmbiguousVpcKey(inputRows, GatewayVpcKey(row, attachments[i]), candidateVpcDefault) ELSE FALSE
        hasIncomplete == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN HasIncompleteVpcKey(inputRows, GatewayVpcKey(row, attachments[i])) ELSE FALSE
        hasPartialVpc == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN HasPartialVpcKey(inputRows, GatewayVpcKey(row, attachments[i])) ELSE FALSE
        hasDefaultVpc == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN HasDefaultVpcKey(inputRows, GatewayVpcKey(row, attachments[i]), candidateVpcDefault) ELSE FALSE
    IN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"]
       ELSE IF hasMissingVpcId THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialAttachment"]
       ELSE IF hasAmbiguous THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"]
       ELSE IF hasIncomplete THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
       ELSE IF hasUnknownScope THEN [kind |-> row, disposition |-> "unknown", basis |-> IF hasPartialVpc THEN "partialVpc" ELSE "missingScope"]
       ELSE IF hasDefaultVpc THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
       ELSE IF Len(attachments) = 0 THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
       ELSE [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"]
RouteTableAssociationHasUnresolvedField(associations) == associations.kind = "list" /\ \E i \in 1..Len(associations.values) : associations.values[i].raw = "unknown-field-id"
OracleMainAssociation(association) == IF association.kind = "main" /\ association.hasMain THEN association.Main = TRUE ELSE FALSE
OracleInvalidAssociation(association) == ~association.hasMain \/ association.kind \in {"malformed", "unresolved", "wrong-type", "missing-main"}
OracleRouteTableAssociationResult(associations) ==
    IF associations.kind # "list"
    THEN [disposition |-> "unknown", basis |-> "partialResourceEvidence"]
    ELSE
    LET values == associations.values
        mainIndices == {i \in 1..Len(values) : OracleMainAssociation(values[i])}
        invalidIndices == {i \in 1..Len(values) : OracleInvalidAssociation(values[i])}
        firstInvalid == IF invalidIndices = {} THEN Len(values) + 1 ELSE CHOOSE i \in invalidIndices : \A j \in invalidIndices : i <= j
        firstMain == IF mainIndices = {} THEN Len(values) + 1 ELSE CHOOSE i \in mainIndices : \A j \in mainIndices : i <= j
        unresolved == RouteTableAssociationHasUnresolvedField(associations)
    IN IF unresolved THEN [disposition |-> "unreadable", basis |-> "unresolvedField"]
       ELSE IF firstInvalid <= firstMain /\ firstInvalid <= Len(values) THEN [disposition |-> "unknown", basis |-> "partialResourceEvidence"]
       ELSE IF firstMain <= Len(values) THEN [disposition |-> "excluded", basis |-> "main"]
       ELSE [disposition |-> "deployed", basis |-> "ownedVpc"]
OracleRouteTableClassification(row, inputRows, candidateVpcDefault) ==
    LET stored == RouteTableInput(row)
        record == stored.record
    IN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"]
       ELSE IF "VpcId" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
       ELSE LET key == <<<<stored.account, stored.region>>, record.VpcId>>
        owned == HasOwnedVpcKey(inputRows, key, candidateVpcDefault)
        isDefault == HasDefaultVpcKey(inputRows, key, candidateVpcDefault)
        ambiguous == HasAmbiguousVpcKey(inputRows, key, candidateVpcDefault)
        incomplete == HasIncompleteVpcKey(inputRows, key)
            IN IF ambiguous THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"]
               ELSE IF incomplete THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
               ELSE IF isDefault THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
               ELSE IF ~owned THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
               ELSE IF "Associations" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialResourceEvidence"]
               ELSE LET oracleAssociationResult == OracleRouteTableAssociationResult(record.Associations)
                    IN [kind |-> row, disposition |-> oracleAssociationResult.disposition, basis |-> oracleAssociationResult.basis]

VARIABLES phase, run, rows, candidateVpcDefault, firstRunVpcDefault, scan, classIndex, defaultVpcKeys, ownedVpcKeys, ambiguousVpcKeys, incompleteVpcKeys, partialVpcKeys, incompleteVpcScopes, classified, deployed, excluded, unknown, unreadable, result, acceptedResult, failureResult, recoveredResult, outputs
vars == <<phase, run, rows, candidateVpcDefault, firstRunVpcDefault, scan, classIndex, defaultVpcKeys, ownedVpcKeys, ambiguousVpcKeys, incompleteVpcKeys, partialVpcKeys, incompleteVpcScopes, classified, deployed, excluded, unknown, unreadable, result, acceptedResult, failureResult, recoveredResult, outputs>>

Init ==
    /\ Scenario \in Scenarios
    /\ CatalogKinds \subseteq CatalogKindUniverse \cup {CatalogOnlyKind}
    /\ CatalogKinds # {}
    /\ (Scenario = "edge" => CatalogKinds = {CatalogOnlyKind})
    /\ (Scenario # "edge" => CatalogKindUniverse \subseteq CatalogKinds)
    /\ phase = "ready"
    /\ run = 0
    /\ rows = <<>>
    /\ candidateVpcDefault = FALSE
    /\ firstRunVpcDefault = FALSE
    /\ scan = 0
    /\ classIndex = 1
    /\ defaultVpcKeys = {}
    /\ ownedVpcKeys = {}
    /\ ambiguousVpcKeys = {}
    /\ incompleteVpcKeys = {}
    /\ partialVpcKeys = {}
    /\ incompleteVpcScopes = {}
    /\ classified = <<>>
    /\ deployed = 0
    /\ excluded = 0
    /\ unknown = 0
    /\ unreadable = 0
    /\ result = NoOutput
    /\ acceptedResult = NoOutput
    /\ failureResult = NoOutput
    /\ recoveredResult = NoOutput
    /\ outputs = <<>>
CanBegin == run = 0
    \/ (Scenario \in {"happy", "default-flag", "vpc-conflict-recovery", "vpc-incomplete"} /\ run = 1)
    \/ (Scenario = "failure" /\ run \in 1..2)
BeginRun ==
    /\ phase = "ready"
    /\ CanBegin
    /\ run' = run + 1
    /\ rows' = InputRows(run + 1)
    /\ candidateVpcDefault' = InputVpcDefaultFlag(run + 1)
    /\ scan' = 0
    /\ classIndex' = 1
    /\ defaultVpcKeys' = {}
    /\ ownedVpcKeys' = {}
    /\ ambiguousVpcKeys' = {}
    /\ incompleteVpcKeys' = {}
    /\ partialVpcKeys' = {}
    /\ incompleteVpcScopes' = {}
    /\ classified' = <<>>
    /\ deployed' = 0
    /\ excluded' = 0
    /\ unknown' = 0
    /\ unreadable' = 0
    /\ result' = NoOutput
    /\ phase' = IF Len(InputRows(run + 1)) = 0 THEN "finalizing" ELSE "observing"
    /\ UNCHANGED <<firstRunVpcDefault, acceptedResult, failureResult, recoveredResult, outputs>>
ObserveNext ==
    /\ phase = "observing"
    /\ scan < Len(rows)
    /\ LET row == rows[scan + 1]
           scope == ScopeOf(row)
           key == VpcKey(row)
           conflicting == row \in VpcEvidenceRows /\ row # "incompleteVpc" /\ ((IsDefault(row, candidateVpcDefault) /\ key \in ownedVpcKeys) \/ (~IsDefault(row, candidateVpcDefault) /\ key \in defaultVpcKeys))
           ambiguousSource == row \in VpcEvidenceRows /\ row # "incompleteVpc" /\ HasAmbiguousVpcKey(SubSeq(rows, 1, scan + 1), key, candidateVpcDefault)
           incomplete == row = "incompleteVpc"
       IN /\ scan' = scan + 1
          /\ ambiguousVpcKeys' = IF conflicting \/ ambiguousSource THEN ambiguousVpcKeys \cup {key} ELSE ambiguousVpcKeys
          /\ defaultVpcKeys' = IF conflicting \/ ambiguousSource \/ incomplete THEN defaultVpcKeys \ {key} ELSE IF IsDefault(row, candidateVpcDefault) /\ key \notin ambiguousVpcKeys /\ key \notin incompleteVpcKeys THEN defaultVpcKeys \cup {key} ELSE defaultVpcKeys
          /\ ownedVpcKeys' = IF conflicting \/ ambiguousSource \/ incomplete THEN ownedVpcKeys \ {key} ELSE IF row \in {"ownedVpc", "candidateVpc", "conflictOwnedVpc"} /\ ~IsDefault(row, candidateVpcDefault) /\ key \notin ambiguousVpcKeys /\ key \notin incompleteVpcKeys THEN ownedVpcKeys \cup {key} ELSE ownedVpcKeys
          /\ incompleteVpcKeys' = IF incomplete THEN incompleteVpcKeys \cup {key} ELSE incompleteVpcKeys
          /\ partialVpcKeys' = IF row = "partialVpcEvidence" THEN partialVpcKeys \cup {VpcKey(row)} ELSE partialVpcKeys
          /\ incompleteVpcScopes' = IF row = "malformedVpcEvidence" THEN incompleteVpcScopes \cup {scope} ELSE incompleteVpcScopes
    /\ phase' = IF scan + 1 = Len(rows) THEN "classifying" ELSE "observing"
    /\ UNCHANGED <<run, rows, candidateVpcDefault, firstRunVpcDefault, classIndex, classified, deployed, excluded, unknown, unreadable, result, acceptedResult, failureResult, recoveredResult, outputs>>
RouteTableAssociationResult(associations) == OracleRouteTableAssociationResult(associations)
ObservedRouteTableClassification(row, observedDefaultVpcKeys, observedOwnedVpcKeys, observedAmbiguousVpcKeys, observedIncompleteVpcKeys) ==
    LET stored == RouteTableInput(row)
        record == stored.record
    IN IF "VpcId" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
       ELSE LET key == <<<<stored.account, stored.region>>, record.VpcId>>
            IN IF key \in observedAmbiguousVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"]
               ELSE IF key \in observedIncompleteVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
               ELSE IF key \in observedDefaultVpcKeys THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
               ELSE IF key \notin observedOwnedVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
               ELSE IF "Associations" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialResourceEvidence"]
               ELSE LET associationResult == RouteTableAssociationResult(record.Associations)
                    IN [kind |-> row, disposition |-> associationResult.disposition, basis |-> associationResult.basis]
SharedClassification(row) ==
    IF row \in {"conflictDefaultVpc", "conflictOwnedVpc"} /\ VpcKey(row) \in ambiguousVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"]
    ELSE IF row \in VpcEvidenceRows /\ VpcKey(row) \in incompleteVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
    ELSE IF IsDefault(row, candidateVpcDefault) \/ row = "catalogOnly" THEN [kind |-> row, disposition |-> "excluded", basis |-> "self"]
    ELSE IF row \in {"ownedVpc", "candidateVpc", "conflictOwnedVpc"} /\ ~IsDefault(row, candidateVpcDefault) THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
    ELSE IF row \in GatewayRows THEN ObservedGatewayClassification(row, defaultVpcKeys, ownedVpcKeys, ambiguousVpcKeys, incompleteVpcKeys, partialVpcKeys)
    ELSE IF row = "partialVpcEvidence" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE IF row = "partialVpcGateway" THEN IF VpcKey(row) \in partialVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row \in RouteTableRows THEN ObservedRouteTableClassification(row, defaultVpcKeys, ownedVpcKeys, ambiguousVpcKeys, incompleteVpcKeys)
    ELSE IF row = "candidateGateway" THEN IF VpcKey(row) \in ambiguousVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"] ELSE IF VpcKey(row) \in incompleteVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"] ELSE IF VpcKey(row) \in defaultVpcKeys THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"] ELSE IF VpcKey(row) \in ownedVpcKeys THEN [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row = "malformedVpcEvidence" THEN [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
    ELSE IF row = "unknown" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE IF row = "incompleteVpc" THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
    ELSE [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
EffectiveClassification(row) == IF NeedsEvidence(row) /\ ScopeOf(row) \in incompleteVpcScopes THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"] ELSE SharedClassification(row)
ClassifyNext ==
    /\ phase = "classifying"
    /\ classIndex <= Len(rows)
    /\ (NeedsEvidence(rows[classIndex]) => scan = Len(rows))
    /\ LET item == EffectiveClassification(rows[classIndex])
           disposition == item.disposition
       IN /\ classified' = Append(classified, item)
          /\ deployed' = deployed + IF disposition = "deployed" THEN 1 ELSE 0
          /\ excluded' = excluded + IF disposition = "excluded" THEN 1 ELSE 0
          /\ unknown' = unknown + IF disposition = "unknown" THEN 1 ELSE 0
          /\ unreadable' = unreadable + IF disposition = "unreadable" THEN 1 ELSE 0
    /\ classIndex' = classIndex + 1
    /\ phase' = IF classIndex = Len(rows) THEN "finalizing" ELSE "classifying"
    /\ UNCHANGED <<run, rows, candidateVpcDefault, firstRunVpcDefault, scan, defaultVpcKeys, ownedVpcKeys, ambiguousVpcKeys, incompleteVpcKeys, partialVpcKeys, incompleteVpcScopes, result, acceptedResult, failureResult, recoveredResult, outputs>>
OracleClassification(row, inputRows, vpcDefaultFlag) ==
    IF row \in {"conflictDefaultVpc", "conflictOwnedVpc"} /\ HasAmbiguousVpcKey(inputRows, VpcKey(row), vpcDefaultFlag) THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"]
    ELSE IF row \in VpcEvidenceRows /\ HasIncompleteVpcKey(inputRows, VpcKey(row)) THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
    ELSE IF IsDefault(row, vpcDefaultFlag) \/ row = "catalogOnly" THEN [kind |-> row, disposition |-> "excluded", basis |-> "self"]
    ELSE IF row \in {"ownedVpc", "candidateVpc", "conflictOwnedVpc"} /\ ~IsDefault(row, vpcDefaultFlag) THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
    ELSE IF row \in GatewayRows THEN OracleGatewayClassification(row, inputRows, vpcDefaultFlag)
    ELSE IF row \in RouteTableRows THEN OracleRouteTableClassification(row, inputRows, vpcDefaultFlag)
    ELSE IF row = "partialVpcEvidence" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE IF row = "partialVpcGateway" THEN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"] ELSE IF HasPartialVpc(inputRows, row) THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row = "candidateGateway" THEN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"] ELSE IF HasAmbiguousVpcKey(inputRows, VpcKey(row), vpcDefaultFlag) THEN [kind |-> row, disposition |-> "unknown", basis |-> "ambiguousVpc"] ELSE IF HasIncompleteVpcKey(inputRows, VpcKey(row)) THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"] ELSE IF HasDefaultVpc(inputRows, row, vpcDefaultFlag) THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"] ELSE IF HasOwnedVpc(inputRows, row, vpcDefaultFlag) THEN [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row = "malformedVpcEvidence" THEN [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
    ELSE IF row = "unknown" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE IF row = "incompleteVpc" THEN [kind |-> row, disposition |-> "unknown", basis |-> "incompleteVpc"]
    ELSE [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
OracleDetails(inputRows, vpcDefaultFlag) == [i \in 1..Len(inputRows) |-> OracleClassification(inputRows[i], inputRows, vpcDefaultFlag)]
OracleCount(disposition, inputRows, vpcDefaultFlag) == Cardinality({i \in 1..Len(inputRows) : OracleDetails(inputRows, vpcDefaultFlag)[i].disposition = disposition})
EvidenceStatusForRows(inputRows, vpcDefaultFlag) == EvidenceStatus(OracleCount("unknown", inputRows, vpcDefaultFlag), OracleCount("unreadable", inputRows, vpcDefaultFlag))
OracleOutput(inputRows, vpcDefaultFlag) == [status |-> EvidenceStatusForRows(inputRows, vpcDefaultFlag), deployed |-> OracleCount("deployed", inputRows, vpcDefaultFlag), excluded |-> OracleCount("excluded", inputRows, vpcDefaultFlag), unknown |-> OracleCount("unknown", inputRows, vpcDefaultFlag), unreadable |-> OracleCount("unreadable", inputRows, vpcDefaultFlag), details |-> OracleDetails(inputRows, vpcDefaultFlag)]
CurrentOutput == [status |-> EvidenceStatus(unknown, unreadable), deployed |-> deployed, excluded |-> excluded, unknown |-> unknown, unreadable |-> unreadable, details |-> classified]
ContinueAfterRun == (Scenario = "happy" /\ run = 1) \/ (Scenario = "failure" /\ run < 3) \/ (Scenario \in {"default-flag", "vpc-conflict-recovery", "vpc-incomplete"} /\ run = 1)
Finalize ==
    /\ phase = "finalizing"
    /\ result' = CurrentOutput
    /\ firstRunVpcDefault' = IF run = 1 THEN candidateVpcDefault ELSE firstRunVpcDefault
    /\ acceptedResult' = IF run = 1 THEN CurrentOutput ELSE acceptedResult
    /\ failureResult' = IF Scenario = "failure" /\ run = 2 THEN CurrentOutput ELSE failureResult
    /\ recoveredResult' = IF Scenario = "failure" /\ run = 3 THEN CurrentOutput ELSE recoveredResult
    /\ outputs' = Append(outputs, CurrentOutput.status)
    /\ phase' = IF ContinueAfterRun THEN "ready" ELSE "terminal"
    /\ UNCHANGED <<run, rows, candidateVpcDefault, scan, classIndex, defaultVpcKeys, ownedVpcKeys, ambiguousVpcKeys, incompleteVpcKeys, partialVpcKeys, incompleteVpcScopes, classified, deployed, excluded, unknown, unreadable>>
TerminalStutter == /\ phase = "terminal" /\ UNCHANGED vars
Next == BeginRun \/ ObserveNext \/ ClassifyNext \/ Finalize \/ TerminalStutter
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ Scenario \in Scenarios
    /\ CatalogKinds \subseteq CatalogKindUniverse \cup {CatalogOnlyKind}
    /\ candidateVpcDefault \in BOOLEAN
    /\ firstRunVpcDefault \in BOOLEAN
    /\ phase \in Phases
    /\ run \in 0..3
    /\ rows \in Seq(RowKinds)
    /\ Len(rows) <= 24
    /\ scan \in 0..Len(rows)
    /\ classIndex \in 1..(Len(rows) + 1)
    /\ defaultVpcKeys \subseteq VpcKeyUniverse
    /\ ownedVpcKeys \subseteq VpcKeyUniverse
    /\ ambiguousVpcKeys \subseteq VpcKeyUniverse
    /\ incompleteVpcKeys \subseteq VpcKeyUniverse
    /\ partialVpcKeys \subseteq VpcKeyUniverse
    /\ incompleteVpcScopes \subseteq Scopes
    /\ classified \in Seq(Classification)
    /\ Len(classified) <= Len(rows)
    /\ deployed \in CountValues
    /\ excluded \in CountValues
    /\ unknown \in CountValues
    /\ unreadable \in CountValues
    /\ result \in OutputType
    /\ acceptedResult \in OutputType
    /\ failureResult \in OutputType
    /\ recoveredResult \in OutputType
    /\ outputs \in Seq({"success", "unverified"})
    /\ Len(outputs) <= 3
Observed(kinds) == {i \in 1..Len(rows) : rows[i] \in kinds}
EvidenceObservedBeforeDependentClassification ==
    run > 0 /\ phase \in {"classifying", "finalizing", "ready", "terminal"}
    => /\ scan = Len(rows)
        /\ defaultVpcKeys = ((UNION {IF IsDefault(rows[i], candidateVpcDefault) THEN {VpcKey(rows[i])} ELSE {} : i \in Observed(VpcEvidenceRows)}) \ ambiguousVpcKeys) \ incompleteVpcKeys
        /\ ownedVpcKeys = ((UNION {IF ~IsDefault(rows[i], candidateVpcDefault) /\ rows[i] \in {"ownedVpc", "candidateVpc", "conflictOwnedVpc"} THEN {VpcKey(rows[i])} ELSE {} : i \in Observed({"ownedVpc", "candidateVpc", "conflictOwnedVpc"})}) \ ambiguousVpcKeys) \ incompleteVpcKeys
        /\ ambiguousVpcKeys = {key \in VpcKeyUniverse : HasAmbiguousVpcKey(rows, key, candidateVpcDefault)}
        /\ incompleteVpcKeys = {key \in VpcKeyUniverse : HasIncompleteVpcKey(rows, key)}
        /\ partialVpcKeys = {VpcKey(rows[i]) : i \in Observed({"partialVpcEvidence"})}
        /\ incompleteVpcScopes = {ScopeOf(rows[i]) : i \in Observed({"malformedVpcEvidence"})}
ClassificationsMatchIndependentOracle == Len(classified) <= Len(rows) /\ \A i \in 1..Len(classified) : classified[i] = OracleClassification(rows[i], rows, candidateVpcDefault)
RouteTableClassificationsMatchRecords == \A i \in 1..Len(classified) : classified[i].kind \in RouteTableRows => classified[i] = OracleRouteTableClassification(classified[i].kind, rows, candidateVpcDefault)
ClassifiedAs(row, disposition, basis) == \E i \in 1..Len(classified) : classified[i] = [kind |-> row, disposition |-> disposition, basis |-> basis]
CollisionEvidence ==
    LET gateway == VpcKey("scopeCollisionGateway")
    IN /\ gateway = <<<<"account-a", "region-a">>, "vpc-scope-collision">>
       /\ defaultVpcKeys = {<<<<"account-b", "region-a">>, gateway[2]>>, <<<<"account-a", "region-b">>, gateway[2]>>}
       /\ gateway \notin defaultVpcKeys
       /\ ClassifiedAs("scopeCollisionGateway", "unknown", "missingScope")
       /\ result = OracleOutput(ScopeCollisionRows, candidateVpcDefault)
ScopeCollisionInvariant == Scenario = "scope-collision" /\ phase = "terminal" => CollisionEvidence
NoCrossScopeEvidenceLeak == \A i \in 1..Len(classified) : LET row == classified[i].kind IN IF NeedsEvidence(row) /\ ~HasDefaultVpc(rows, row, candidateVpcDefault) /\ (\E j \in 1..Len(rows) : IsDefault(rows[j], candidateVpcDefault) /\ VpcIdOf(rows[j]) = VpcIdOf(row) /\ ScopeOf(rows[j]) # ScopeOf(row)) THEN classified[i].disposition # "excluded" ELSE TRUE
CrossScopeSameIdDoesNotBorrowDefaultEvidence == \A i \in 1..Len(classified) : LET row == classified[i].kind IN IF row = "scopeCollisionGateway" /\ (\E j \in 1..Len(rows) : rows[j] = "scopeCollisionDefaultVpc" /\ VpcIdOf(rows[j]) = VpcIdOf(row) /\ ScopeOf(rows[j]) # ScopeOf(row)) THEN classified[i].disposition = "unknown" /\ classified[i].basis = "missingScope" ELSE TRUE
ScopeCollisionWitness ==
    /\ Scenario = "scope-collision" /\ phase = "terminal" /\ run = 1
    /\ CollisionEvidence /\ result.status = "unverified"
    /\ result.deployed = 0 /\ result.excluded = 2 /\ result.unknown = 1 /\ result.unreadable = 0
CandidateVpcRecordChangesOnlyIsDefault == Scenario = "default-flag" /\ phase = "terminal" => LET firstInput == StoredVpcInput("candidateVpc", firstRunVpcDefault) currentInput == StoredVpcInput("candidateVpc", candidateVpcDefault) IN /\ firstRunVpcDefault = TRUE /\ candidateVpcDefault = FALSE /\ firstInput.account = currentInput.account /\ firstInput.region = currentInput.region /\ firstInput.kind = currentInput.kind /\ firstInput.id = currentInput.id /\ firstInput.id = firstInput.record.VpcId /\ currentInput.id = currentInput.record.VpcId /\ VpcKey("candidateVpc") = <<<<firstInput.account, firstInput.region>>, firstInput.record.VpcId>> /\ VpcKey("candidateVpc") = <<<<currentInput.account, currentInput.region>>, currentInput.record.VpcId>> /\ firstInput.record = [VpcId |-> "vpc-candidate", IsDefault |-> TRUE] /\ currentInput.record = [VpcId |-> "vpc-candidate", IsDefault |-> FALSE]
CandidateVpcClassificationTracksIsDefault == Scenario = "default-flag" /\ phase = "terminal" => LET firstInput == StoredVpcInput("candidateVpc", firstRunVpcDefault) currentInput == StoredVpcInput("candidateVpc", candidateVpcDefault) IN /\ acceptedResult.details[1] = [kind |-> "candidateVpc", disposition |-> IF firstInput.record.IsDefault THEN "excluded" ELSE "deployed", basis |-> "self"] /\ result.details[1] = [kind |-> "candidateVpc", disposition |-> IF currentInput.record.IsDefault THEN "excluded" ELSE "deployed", basis |-> "self"] /\ acceptedResult.deployed = 0 /\ acceptedResult.excluded = 2 /\ result.deployed = 2 /\ result.excluded = 0
DependentGatewayClassificationTracksVpcFlag == Scenario = "default-flag" /\ phase = "terminal" => LET firstInput == StoredVpcInput("candidateVpc", firstRunVpcDefault) currentInput == StoredVpcInput("candidateVpc", candidateVpcDefault) IN /\ VpcKey("candidateVpc") = VpcKey("candidateGateway") /\ acceptedResult.details[2] = [kind |-> "candidateGateway", disposition |-> IF firstInput.record.IsDefault THEN "excluded" ELSE "deployed", basis |-> IF firstInput.record.IsDefault THEN "defaultVpc" ELSE "ownedVpc"] /\ result.details[2] = [kind |-> "candidateGateway", disposition |-> IF currentInput.record.IsDefault THEN "excluded" ELSE "deployed", basis |-> IF currentInput.record.IsDefault THEN "defaultVpc" ELSE "ownedVpc"]
DefaultFlagClassificationTracksObservedInput == CandidateVpcRecordChangesOnlyIsDefault /\ CandidateVpcClassificationTracksIsDefault /\ DependentGatewayClassificationTracksVpcFlag
CandidateVpcFlagWitness == Scenario = "default-flag" /\ phase = "terminal" /\ run = 2 /\ CandidateVpcRecordChangesOnlyIsDefault /\ CandidateVpcClassificationTracksIsDefault
DependentGatewayFlagWitness == Scenario = "default-flag" /\ phase = "terminal" /\ run = 2 /\ CandidateVpcRecordChangesOnlyIsDefault /\ DependentGatewayClassificationTracksVpcFlag
DefaultFlagEvidenceSensitivity == CandidateVpcFlagWitness /\ DependentGatewayFlagWitness
DefaultFlagWitness == DefaultFlagEvidenceSensitivity
NotReachedDefaultFlagWitness == ~DefaultFlagWitness
NotReachedScopeCollisionWitness == ~ScopeCollisionWitness
VPCConflictWitness ==
    Scenario \in {"vpc-conflict", "vpc-conflict-reverse"}
    /\ phase = "terminal"
    /\ run = 1
    /\ rows = InputRows(1)
    /\ Cardinality(ambiguousVpcKeys) = 1
    /\ defaultVpcKeys = {}
    /\ ownedVpcKeys = {}
    /\ result.status = "unverified"
    /\ result.deployed = 0
    /\ result.excluded = 0
    /\ result.unknown = 4
    /\ result.unreadable = 0
    /\ ClassifiedAs("conflictDefaultVpc", "unknown", "ambiguousVpc")
    /\ ClassifiedAs("conflictOwnedVpc", "unknown", "ambiguousVpc")
    /\ ClassifiedAs("conflictRouteTable", "unknown", "ambiguousVpc")
    /\ ClassifiedAs("conflictGateway", "unknown", "ambiguousVpc")
NotReachedVpcConflictWitness == ~VPCConflictWitness
VPCConflictRecoveryWitness ==
    Scenario = "vpc-conflict-recovery"
    /\ phase = "terminal"
    /\ run = 2
    /\ rows = <<"conflictOwnedVpc", "conflictRouteTable", "conflictGateway">>
    /\ acceptedResult.unknown = 4
    /\ acceptedResult.excluded = 0
    /\ acceptedResult.deployed = 0
    /\ acceptedResult.status = "unverified"
    /\ result.deployed = 3
    /\ result.unknown = 0
    /\ result.status = "success"
    /\ ClassifiedAs("conflictOwnedVpc", "deployed", "self")
    /\ ClassifiedAs("conflictRouteTable", "deployed", "ownedVpc")
    /\ ClassifiedAs("conflictGateway", "deployed", "ownedVpc")
NotReachedVpcConflictRecoveryWitness == ~VPCConflictRecoveryWitness
VPCIncompleteWitness ==
    Scenario = "vpc-incomplete"
    /\ phase = "terminal"
    /\ run = 2
    /\ acceptedResult.status = "unverified"
    /\ acceptedResult.deployed = 0
    /\ acceptedResult.excluded = 0
    /\ acceptedResult.unknown = 3
    /\ acceptedResult.unreadable = 0
    /\ acceptedResult.details[1] = [kind |-> "defaultVpc", disposition |-> "unknown", basis |-> "incompleteVpc"]
    /\ acceptedResult.details[2] = [kind |-> "incompleteVpc", disposition |-> "unknown", basis |-> "incompleteVpc"]
    /\ acceptedResult.details[3] = [kind |-> "incompleteVpcRouteTable", disposition |-> "unknown", basis |-> "incompleteVpc"]
    /\ rows = <<"defaultVpc", "incompleteVpcRouteTable">>
    /\ incompleteVpcKeys = {}
    /\ defaultVpcKeys = {VpcKey("defaultVpc")}
    /\ ownedVpcKeys = {}
    /\ result.status = "success"
    /\ result.deployed = 0
    /\ result.excluded = 2
    /\ result.unknown = 0
    /\ result.unreadable = 0
    /\ ClassifiedAs("defaultVpc", "excluded", "self")
    /\ ClassifiedAs("incompleteVpcRouteTable", "excluded", "defaultVpc")
VPCIncompleteWitnessIsExact == Scenario = "vpc-incomplete" /\ phase = "terminal" => VPCIncompleteWitness
TallyMatchesClassifications == /\ deployed = Cardinality({i \in 1..Len(classified) : classified[i].disposition = "deployed"}) /\ excluded = Cardinality({i \in 1..Len(classified) : classified[i].disposition = "excluded"}) /\ unknown = Cardinality({i \in 1..Len(classified) : classified[i].disposition = "unknown"}) /\ unreadable = Cardinality({i \in 1..Len(classified) : classified[i].disposition = "unreadable"})
ClassificationsPartitionInput == /\ Len(classified) = classIndex - 1 /\ deployed + excluded + unknown + unreadable = Len(classified) /\ (phase \in {"finalizing", "ready", "terminal"} => Len(classified) = Len(rows))
NoPrematurePublication == phase \in {"observing", "classifying", "finalizing"} => result = NoOutput
ResultMatchesOracle == IF result.status = "none" THEN result = NoOutput ELSE result = OracleOutput(rows, candidateVpcDefault)
UnreadableIsNotCountedAsUnowned == result.status = "unverified" /\ result.unreadable > 0 => result = OracleOutput(rows, candidateVpcDefault)
UnverifiedEvidenceIsNotSuccessful == result.status = "unverified" => result.unknown + result.unreadable > 0
UnknownEvidenceIsNotNegative ==
    \A i \in 1..Len(classified) :
        LET item == classified[i]
        IN item.disposition = "unknown" =>
            \/ item.basis \in {"missingScope", "none", "partialVpc", "partialResourceEvidence", "ambiguousVpc", "incompleteVpc"}
            \/ /\ item.basis = "partialAttachment"
               /\ item.kind \in GatewayRows
               /\ GatewayHasMissingVpcId(item.kind)
DefaultResourcesExcludedFromDeployed == result.status \in {"success", "unverified"} => /\ result = OracleOutput(rows, candidateVpcDefault) /\ \A i \in 1..Len(rows) : (IsDefault(rows[i], candidateVpcDefault) \/ rows[i] \in {"catalogOnly", "defaultGateway", "gatewayOnMissingVpc", "mixedPartialGateway", "defaultRouteTable", "mainRouteTable", "routeTableMainAfterNonMain", "routeTableOnDifferentVpc"}) => result.details[i].disposition # "deployed"
AcceptedResultStable == IF Len(outputs) = 0 THEN acceptedResult = NoOutput ELSE acceptedResult = OracleOutput(InputRows(1), InputVpcDefaultFlag(1))
FailedEvidenceInvalidatesDependents == /\ \A i \in 1..Len(classified) : NeedsEvidence(classified[i].kind) /\ ScopeOf(classified[i].kind) \in incompleteVpcScopes => classified[i].disposition = "unreadable" /\ (incompleteVpcScopes # {} /\ run > 0 /\ phase \in {"ready", "terminal"} => result.status = "unverified" /\ result.unreadable > 0)
EvidenceFailuresAreScopeLocal == \A i \in 1..Len(classified) : LET row == classified[i].kind IN NeedsEvidence(row) /\ ~EvidenceFailedAtScope(rows, ScopeOf(row)) => classified[i] = SharedClassification(row)
UnreadableEvidenceDoesNotPublishAcceptedSuccess == Scenario = "failure" /\ run = 2 /\ phase \in {"ready", "terminal"} => result.status = "unverified" /\ result = failureResult /\ result # acceptedResult
AcceptedRunPrecedesUnreadableRun == Scenario = "failure" /\ run >= 2 => acceptedResult = OracleOutput(ValidRows, InputVpcDefaultFlag(1)) /\ acceptedResult.status = "success" /\ outputs[1] = "success"
FailureResultUsesScopedEvidence == Scenario = "failure" /\ phase = "terminal" => /\ failureResult = OracleOutput(FailureRows, InputVpcDefaultFlag(2)) /\ failureResult.status = "unverified" /\ failureResult.unreadable = 4 /\ failureResult.details[3].disposition = "unreadable" /\ failureResult.details[8].disposition = "excluded" /\ failureResult.details[8].basis = "defaultVpc"
FailureAndRecoveryAreDistinct == Scenario = "failure" /\ phase = "terminal" => /\ outputs = <<"success", "unverified", "success">> /\ acceptedResult = OracleOutput(ValidRows, InputVpcDefaultFlag(1)) /\ failureResult = OracleOutput(FailureRows, InputVpcDefaultFlag(2)) /\ recoveredResult = OracleOutput(ValidRows, InputVpcDefaultFlag(3)) /\ result = recoveredResult /\ failureResult # result
CatalogEntriesDriveEstateInput == Scenario = "edge" => IF run = 0 THEN rows = <<>> ELSE rows = CatalogOnlyRows
CatalogOnlyHasZeroDeployed == Scenario = "edge" /\ phase = "terminal" => /\ CatalogKinds = {CatalogOnlyKind} /\ Len(rows) = 1 /\ Len(classified) = 1 /\ classified[1] = [kind |-> "catalogOnly", disposition |-> "excluded", basis |-> "self"] /\ result.status = "success" /\ result.deployed = 0 /\ result.excluded = 1 /\ result.unknown = 0 /\ result.unreadable = 0
RouteTableClassifierWitness ==
    Scenario = "route-table-evidence"
    /\ phase = "terminal"
    /\ run = 1
    /\ rows = RouteTableEvidenceRows
    /\ result.status = "unverified"
    /\ result.deployed = 4
    /\ result.excluded = 4
    /\ result.unknown = 8
    /\ result.unreadable = 1
    /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("defaultVpc", "excluded", "self")
    /\ ClassifiedAs("ownedVpc", "deployed", "self")
    /\ ClassifiedAs("defaultRouteTable", "excluded", "defaultVpc")
    /\ ClassifiedAs("ownedRouteTable", "deployed", "ownedVpc")
    /\ ClassifiedAs("routeTableOnOwnedVpc", "deployed", "ownedVpc")
    /\ ClassifiedAs("routeTableNoAssociations", "deployed", "ownedVpc")
    /\ ClassifiedAs("mainRouteTable", "excluded", "main")
    /\ ClassifiedAs("routeTableMainAfterNonMain", "excluded", "main")
    /\ ClassifiedAs("routeTableMissingAssociations", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMissingMainFlag", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMissingMainThenMain", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMissingVpcId", "unknown", "missingScope")
    /\ ClassifiedAs("routeTableInvalidAssociations", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableUnresolvedField", "unreadable", "unresolvedField")
    /\ ClassifiedAs("routeTableMalformedField", "unknown", "partialResourceEvidence")
NotReachedVpcIncompleteWitness == ~VPCIncompleteWitness
RouteTableClassifierResultIsExact == Scenario = "route-table-evidence" /\ phase = "terminal" => RouteTableClassifierWitness
NotReachedRouteTableClassifierWitness == ~RouteTableClassifierWitness
GatewayAttachmentWitness ==
    Scenario = "gateway-attachments"
    /\ phase = "terminal"
    /\ rows = GatewayAttachmentRows
    /\ result.status = "unverified"
    /\ result.deployed = 1
    /\ result.excluded = 2
    /\ result.unknown = 1
    /\ result.unreadable = 0
    /\ ClassifiedAs("defaultGateway", "excluded", "defaultVpc")
    /\ ClassifiedAs("detachedGateway", "deployed", "self")
    /\ ClassifiedAs("mixedPartialGateway", "unknown", "partialAttachment")
GatewayAttachmentCountsAndWitnesses == Scenario = "gateway-attachments" /\ phase = "terminal" => GatewayAttachmentWitness
RouteTableAssociationWitness == Scenario = "route-table-evidence" /\ phase = "terminal" /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMalformedField", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableUnresolvedField", "unreadable", "unresolvedField")
RouteTableAssociationsAreExplicit == Scenario = "route-table-evidence" /\ phase = "terminal" => RouteTableAssociationWitness
FailureRunUsesUnreadableBoundary == Scenario = "failure" /\ run = 2 => InputRows(run) = FailureRows
HappyWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ result = OracleOutput(HappyRows, InputVpcDefaultFlag(2)) /\ ClassifiedAs("foreignDefaultGateway", "unknown", "missingScope")
FailureWitness == Scenario = "failure" /\ phase = "terminal" /\ run = 3 /\ FailureAndRecoveryAreDistinct /\ FailureResultUsesScopedEvidence
EdgeWitness == Scenario = "edge" /\ phase = "terminal" /\ run = 1 /\ CatalogOnlyHasZeroDeployed
AcceptedThenUnreadableWitness == Scenario = "failure" /\ phase = "terminal" /\ run = 3 /\ acceptedResult = OracleOutput(ValidRows, InputVpcDefaultFlag(1)) /\ failureResult = OracleOutput(FailureRows, InputVpcDefaultFlag(2)) /\ recoveredResult = OracleOutput(ValidRows, InputVpcDefaultFlag(3)) /\ failureResult.status = "unverified" /\ failureResult # acceptedResult /\ result = recoveredResult
ReferencedVpcEvidenceIsExactWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ ClassifiedAs("gatewayOnMissingVpc", "unknown", "missingScope") /\ ClassifiedAs("routeTableOnOwnedVpc", "deployed", "ownedVpc") /\ ClassifiedAs("routeTableOnDifferentVpc", "unknown", "missingScope")
ReferencedVpcEvidenceIsExact == Scenario = "happy" /\ phase = "terminal" => ReferencedVpcEvidenceIsExactWitness
ReferencedVpcEvidenceHasBasis == Scenario = "happy" /\ phase = "terminal" => /\ ClassifiedAs("gatewayOnMissingVpc", "unknown", "missingScope") /\ ClassifiedAs("routeTableOnOwnedVpc", "deployed", "ownedVpc") /\ ClassifiedAs("routeTableOnDifferentVpc", "unknown", "missingScope")
PartialVpcEvidenceIsNotDefaultProof == Scenario = "happy" /\ phase = "terminal" => /\ ClassifiedAs("partialVpcEvidence", "unknown", "none") /\ ClassifiedAs("partialVpcGateway", "unknown", "partialVpc")
GatewayAttachmentFixtureIsExact ==
    Scenario = "gateway-attachments" =>
        /\ GatewayAttachmentRows = <<"defaultVpc", "defaultGateway", "detachedGateway", "mixedPartialGateway">>
        /\ Len(GatewayAttachmentRows) = 4
        /\ StoredVpcInput("defaultVpc", candidateVpcDefault) =
            [account |-> "account-a", region |-> "region-a", kind |-> "AWS::EC2::VPC", id |-> "vpc-default-a",
             record |-> [VpcId |-> "vpc-default-a", IsDefault |-> TRUE]]
        /\ InternetGatewayInput("defaultGateway").account = "account-a"
        /\ InternetGatewayInput("defaultGateway").region = "region-a"
        /\ InternetGatewayInput("defaultGateway").kind = "AWS::EC2::InternetGateway"
        /\ InternetGatewayInput("defaultGateway").id = "defaultGateway"
        /\ InternetGatewayInput("defaultGateway").record.Attachments = <<[VpcId |-> "vpc-default-a", State |-> "available"]>>
        /\ Len(InternetGatewayInput("defaultGateway").record.Attachments) = 1
        /\ InternetGatewayInput("defaultGateway").record.Attachments[1].VpcId = StoredVpcInput("defaultVpc", candidateVpcDefault).record.VpcId
        /\ InternetGatewayInput("detachedGateway").record.Attachments = <<>>
        /\ Len(InternetGatewayInput("detachedGateway").record.Attachments) = 0
        /\ InternetGatewayInput("mixedPartialGateway").account = "account-a"
        /\ InternetGatewayInput("mixedPartialGateway").region = "region-a"
        /\ InternetGatewayInput("mixedPartialGateway").kind = "AWS::EC2::InternetGateway"
        /\ InternetGatewayInput("mixedPartialGateway").id = "mixedPartialGateway"
        /\ InternetGatewayInput("mixedPartialGateway").record.Attachments =
            <<[VpcId |-> "vpc-default-a", State |-> "available"], [State |-> "available"]>>
        /\ Len(InternetGatewayInput("mixedPartialGateway").record.Attachments) = 2
        /\ "VpcId" \notin DOMAIN InternetGatewayInput("mixedPartialGateway").record.Attachments[2]
PartialVpcEvidenceWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ ClassifiedAs("partialVpcEvidence", "unknown", "none") /\ ClassifiedAs("partialVpcGateway", "unknown", "partialVpc")
RouteTableClassifierContrast == Scenario = "happy" /\ phase = "terminal" => /\ ClassifiedAs("defaultRouteTable", "excluded", "defaultVpc") /\ ClassifiedAs("ownedRouteTable", "deployed", "ownedVpc") /\ ClassifiedAs("routeTableNoAssociations", "deployed", "ownedVpc") /\ ClassifiedAs("mainRouteTable", "excluded", "main") /\ ClassifiedAs("routeTableMainAfterNonMain", "excluded", "main") /\ ClassifiedAs("routeTableMissingAssociations", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMissingMainFlag", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMissingMainThenMain", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMissingVpcId", "unknown", "missingScope") /\ ClassifiedAs("routeTableInvalidAssociations", "unknown", "partialResourceEvidence")
IncompleteRouteTableEvidenceIsNotDeployed == \A i \in 1..Len(classified) : classified[i].kind \in {"routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMalformedAssociation", "routeTableMalformedField", "routeTableInvalidAssociations"} /\ "VpcId" \in DOMAIN RouteTableInput(classified[i].kind).record /\ RouteTableVpcKey(classified[i].kind) \in ownedVpcKeys => classified[i].disposition = "unknown" /\ classified[i].basis = "partialResourceEvidence"
IncompleteRouteTableEvidenceWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ ClassifiedAs("ownedRouteTable", "deployed", "ownedVpc") /\ ClassifiedAs("routeTableNoAssociations", "deployed", "ownedVpc") /\ ClassifiedAs("mainRouteTable", "excluded", "main") /\ ClassifiedAs("routeTableMainAfterNonMain", "excluded", "main") /\ ClassifiedAs("routeTableMissingAssociations", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMissingMainFlag", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMissingMainThenMain", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence") /\ ClassifiedAs("routeTableMissingVpcId", "unknown", "missingScope") /\ ClassifiedAs("routeTableInvalidAssociations", "unknown", "partialResourceEvidence") /\ IncompleteRouteTableEvidenceIsNotDeployed
RouteTableEvidenceFixtureIsExact ==
    /\ StoredVpcInput("defaultVpc", candidateVpcDefault) =
        [account |-> "account-a", region |-> "region-a", kind |-> "AWS::EC2::VPC", id |-> "vpc-default-a",
         record |-> [VpcId |-> "vpc-default-a", IsDefault |-> TRUE]]
    /\ StoredVpcInput("ownedVpc", candidateVpcDefault) =
        [account |-> "account-a", region |-> "region-a", kind |-> "AWS::EC2::VPC", id |-> "vpc-owned-a",
         record |-> [VpcId |-> "vpc-owned-a", IsDefault |-> FALSE]]
    /\ RouteTableInput("defaultRouteTable") =
        [account |-> "account-a", region |-> "region-a", kind |-> "AWS::EC2::RouteTable", id |-> "defaultRouteTable",
         record |-> [VpcId |-> "vpc-default-a", Associations |-> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>> )]]
    /\ RouteTableInput("mainRouteTable") =
        [account |-> "account-a", region |-> "region-a", kind |-> "AWS::EC2::RouteTable", id |-> "mainRouteTable",
         record |-> [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<AssociationValue("main", TRUE, "none", "none")>> )]]
    /\ RouteTableInput("ownedRouteTable") =
        [account |-> "account-a", region |-> "region-a", kind |-> "AWS::EC2::RouteTable", id |-> "ownedRouteTable",
         record |-> [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>> )]]
    /\ RouteTableInput("routeTableMissingAssociations").record = [VpcId |-> "vpc-owned-a"]
    /\ RouteTableInput("routeTableMissingMainFlag").record =
        [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none")>>)]
    /\ RouteTableInput("routeTableMissingMainThenMain").record =
        [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none"), AssociationValue("main", TRUE, "none", "none")>>)]
    /\ RouteTableInput("routeTableNoAssociations").record =
        [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<>>)]
    /\ RouteTableInput("routeTableMalformedAssociation").record =
        [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<MalformedAssociation("not-a-map")>>)]
    /\ RouteTableInput("routeTableMainAfterNonMain").record =
        [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<AssociationValue("main", FALSE, "none", "none"), AssociationValue("main", TRUE, "none", "none"), MalformedAssociation("not-a-map")>>)]
    /\ RouteTableInput("routeTableMissingVpcId").record =
        [Associations |-> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>>)]
    /\ RouteTableInput("routeTableInvalidAssociations").record =
        [VpcId |-> "vpc-owned-a", Associations |-> MalformedAssociationCollection("not-a-list")]
    /\ RouteTableInput("routeTableOnOwnedVpc").record =
        [VpcId |-> "vpc-owned-a", Associations |-> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>>)]
    /\ RouteTableInput("routeTableOnDifferentVpc").record =
        [VpcId |-> "vpc-unlisted-a", Associations |-> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>>)]
    /\ RouteTableInput("routeTableMissingAssociations").record = [VpcId |-> "vpc-owned-a"]
    /\ RouteTableInput("routeTableMissingMainFlag").record.Associations = AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none")>>)
    /\ RouteTableInput("routeTableMalformedField").record.Associations.values[1].Main = "not-a-boolean"
    /\ RouteTableInput("routeTableUnresolvedField").record.Associations.values[1].raw = "unknown-field-id"
    /\ RouteTableInput("routeTableMalformedAssociation").record.Associations = AssociationList(<<MalformedAssociation("not-a-map")>>)
    /\ RouteTableInput("routeTableUnresolvedField").record.Associations.values[1].kind = "unresolved"
NotReachedEdge == ~EdgeWitness
NotReachedAcceptedThenUnreadable == ~AcceptedThenUnreadableWitness
NotReachedReferencedVpcEvidence == ~(HappyWitness /\ ReferencedVpcEvidenceIsExactWitness /\ PartialVpcEvidenceWitness /\ IncompleteRouteTableEvidenceWitness)
====
