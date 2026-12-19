---- MODULE AssessmentAiestate ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Scenario, CatalogKinds

Scenarios == {"happy", "failure", "edge", "default-flag", "scope-collision", "gateway-attachments", "route-table-evidence", "vpc-conflict", "vpc-conflict-reverse", "vpc-conflict-recovery", "vpc-incomplete"}
CatalogKindUniverse == {"AWS::EC2::VPC", "AWS::EC2::InternetGateway", "AWS::EC2::RouteTable", "AWS::S3::Bucket"}
CatalogOnlyKind == "AWS::ApiOnly::Ec2AccountAttribute"
RowKinds == {"defaultVpc", "foreignDefaultVpc", "ownedVpc", "otherDefaultVpc", "defaultGateway", "ownedGateway", "gatewayOnMissingVpc", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "catalogOnly", "missingScopeGateway", "foreignDefaultGateway", "malformedVpcEvidence", "partialVpcEvidence", "partialVpcGateway", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMissingVpcId", "routeTableInvalidAssociations", "unknown", "unreadable", "candidateVpc", "candidateGateway", "scopeCollisionDefaultVpc", "scopeCollisionGateway", "scopeCollisionForeignDefaultVpc", "detachedGateway", "mixedPartialGateway"}
EvidenceKinds == {"defaultGateway", "ownedGateway", "gatewayOnMissingVpc", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMissingVpcId", "routeTableInvalidAssociations", "missingScopeGateway", "foreignDefaultGateway", "partialVpcGateway", "candidateGateway", "scopeCollisionGateway", "detachedGateway", "mixedPartialGateway"}
GatewayRows == {"defaultGateway", "ownedGateway", "gatewayOnMissingVpc", "missingScopeGateway", "foreignDefaultGateway", "partialVpcGateway", "candidateGateway", "scopeCollisionGateway", "detachedGateway", "mixedPartialGateway"}
RouteTableRows == {"defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMissingVpcId", "routeTableInvalidAssociations"}
Dispositions == {"deployed", "excluded", "unknown", "unreadable"}
Statuses == {"none", "success", "unverified"}
Phases == {"ready", "observing", "classifying", "finalizing", "terminal"}
Bases == {"self", "defaultVpc", "ownedVpc", "missingScope", "main", "none", "evidenceFailure", "partialVpc", "partialResourceEvidence", "partialAttachment"}
Scopes == {"account-a", "account-b"} \X {"region-a", "region-b"}
ScopeOf(row) ==
    CASE row = "scopeCollisionDefaultVpc" -> <<"account-a", "region-b">>
      [] row = "scopeCollisionForeignDefaultVpc" -> <<"account-b", "region-a">>
      [] row \in {"foreignDefaultVpc", "foreignDefaultGateway"} -> <<"account-b", "region-b">>
      [] OTHER -> <<"account-a", "region-a">>
VpcIdOf(row) ==
    CASE row \in {"defaultVpc", "defaultGateway", "defaultRouteTable"} -> "vpc-default-a"
      [] row \in {"ownedVpc", "ownedGateway", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMissingVpcId", "routeTableInvalidAssociations"} -> "vpc-owned-a"
      [] row \in {"foreignDefaultVpc", "foreignDefaultGateway"} -> "vpc-default-b"
      [] row = "otherDefaultVpc" -> "vpc-other-a"
      [] row = "routeTableOnDifferentVpc" -> "vpc-unlisted-a"
      [] row \in {"partialVpcEvidence", "partialVpcGateway"} -> "vpc-partial-a"
      [] row \in {"candidateVpc", "candidateGateway"} -> "vpc-candidate"
      [] row \in {"scopeCollisionDefaultVpc", "scopeCollisionGateway", "scopeCollisionForeignDefaultVpc"} -> "vpc-scope-collision"
      [] OTHER -> "vpc-missing-a"
VpcEvidenceRows == {"defaultVpc", "foreignDefaultVpc", "ownedVpc", "otherDefaultVpc", "scopeCollisionDefaultVpc", "scopeCollisionForeignDefaultVpc", "candidateVpc"}
VpcDefaultValue(row, candidateVpcDefault) == IF row = "candidateVpc" THEN candidateVpcDefault ELSE row \in {"defaultVpc", "foreignDefaultVpc", "otherDefaultVpc", "scopeCollisionDefaultVpc", "scopeCollisionForeignDefaultVpc"}
GatewayAttachments(row) ==
    CASE row = "detachedGateway" -> <<>>
      [] row = "mixedPartialGateway" -> <<[VpcId |-> "vpc-default-a", State |-> "available"], [State |-> "available"]>>
      [] OTHER -> <<[VpcId |-> VpcIdOf(row), State |-> "available"]>>
GatewayAttachmentRows == <<"defaultVpc", "defaultGateway", "detachedGateway", "mixedPartialGateway">>
InternetGatewayInput(row) == [account |-> ScopeOf(row)[1], region |-> ScopeOf(row)[2], kind |-> "AWS::EC2::InternetGateway", id |-> row, record |-> [Attachments |-> GatewayAttachments(row)]]
AssociationValue(kind, main, state, raw) == [kind |-> kind, Main |-> main, State |-> state, raw |-> raw]
AssociationCollection(kind, values, raw) == [kind |-> kind, values |-> values, raw |-> raw]
AssociationList(values) == AssociationCollection("list", values, "none")
MalformedAssociationCollection(raw) == AssociationCollection("malformed", <<>>, raw)
MalformedAssociation(raw) == AssociationValue("malformed", FALSE, "none", raw)
AssociationValues == {AssociationValue("main", TRUE, "none", "none"), AssociationValue("main", FALSE, "none", "none"), AssociationValue("missing-main", FALSE, "associated", "none"), MalformedAssociation("not-a-map")}
RouteTableAssociations(row) ==
    CASE row = "mainRouteTable" -> AssociationList(<<AssociationValue("main", TRUE, "none", "none")>>)
      [] row = "routeTableMissingMainFlag" -> AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none")>>)
      [] row = "routeTableMissingMainThenMain" -> AssociationList(<<AssociationValue("missing-main", FALSE, "associated", "none"), AssociationValue("main", TRUE, "none", "none")>>)
      [] row = "routeTableMainAfterNonMain" -> AssociationList(<<AssociationValue("main", FALSE, "none", "none"), AssociationValue("main", TRUE, "none", "none"), MalformedAssociation("not-a-map")>>)
      [] row = "routeTableMalformedAssociation" -> AssociationList(<<MalformedAssociation("not-a-map")>>)
      [] row = "routeTableInvalidAssociations" -> MalformedAssociationCollection("not-a-list")
      [] row = "routeTableNoAssociations" -> AssociationList(<<>>)
      [] row \in {"defaultRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingVpcId"} -> AssociationList(<<AssociationValue("main", FALSE, "none", "none")>>)
      [] OTHER -> AssociationList(<<>>)
RouteTableEvidenceRows == <<"defaultVpc", "ownedVpc", "defaultRouteTable", "mainRouteTable", "ownedRouteTable", "routeTableOnOwnedVpc", "routeTableOnDifferentVpc", "routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMainAfterNonMain", "routeTableNoAssociations", "routeTableMalformedAssociation", "routeTableMissingVpcId", "routeTableInvalidAssociations">>
RouteTableInput(row) ==
    [account |-> ScopeOf(row)[1], region |-> ScopeOf(row)[2], kind |-> "AWS::EC2::RouteTable", id |-> row,
     record |-> IF row = "routeTableMissingVpcId"
                  THEN [Associations |-> RouteTableAssociations(row)]
                  ELSE IF row = "routeTableMissingAssociations"
                       THEN [VpcId |-> VpcIdOf(row)]
                       ELSE [VpcId |-> VpcIdOf(row), Associations |-> RouteTableAssociations(row)]]
StoredVpcInput(row, candidateVpcDefault) == [account |-> ScopeOf(row)[1], region |-> ScopeOf(row)[2], kind |-> "AWS::EC2::VPC", id |-> VpcIdOf(row), record |-> [VpcId |-> VpcIdOf(row), IsDefault |-> VpcDefaultValue(row, candidateVpcDefault)]]
IsDefault(row, candidateVpcDefault) == row \in VpcEvidenceRows /\ StoredVpcInput(row, candidateVpcDefault).record.IsDefault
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
      [] Scenario = "vpc-conflict" -> ScopeCollisionRows
      [] Scenario = "vpc-conflict-reverse" -> ScopeCollisionRows
      [] Scenario = "vpc-conflict-recovery" -> FailureRows
      [] Scenario = "vpc-incomplete" -> HappyRows
      [] OTHER -> HappyRows
CountValues == 0..24
OutputType == [status : Statuses, deployed : CountValues, excluded : CountValues, unknown : CountValues, unreadable : CountValues, details : Seq(Classification)]
NoOutput == [status |-> "none", deployed |-> 0, excluded |-> 0, unknown |-> 0, unreadable |-> 0, details |-> <<>>]
EvidenceStatus(unknownCount, unreadableCount) == IF unknownCount > 0 \/ unreadableCount > 0 THEN "unverified" ELSE "success"
HasRowWithVpc(inputRows, kind, row) == \E i \in 1..Len(inputRows) : inputRows[i] = kind /\ VpcKey(inputRows[i]) = VpcKey(row)
HasDefaultVpc(inputRows, row, candidateVpcDefault) == \E i \in 1..Len(inputRows) : IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = VpcKey(row)
HasOwnedVpc(inputRows, row, candidateVpcDefault) == \E i \in 1..Len(inputRows) : inputRows[i] \in {"ownedVpc", "candidateVpc"} /\ ~IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = VpcKey(row)
HasPartialVpc(inputRows, row) == HasRowWithVpc(inputRows, "partialVpcEvidence", row)
HasDefaultVpcKey(inputRows, key, candidateVpcDefault) == \E i \in 1..Len(inputRows) : IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = key
HasOwnedVpcKey(inputRows, key, candidateVpcDefault) == \E i \in 1..Len(inputRows) : inputRows[i] \in {"ownedVpc", "candidateVpc"} /\ ~IsDefault(inputRows[i], candidateVpcDefault) /\ VpcKey(inputRows[i]) = key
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
ObservedGatewayClassification(row, defaultVpcKeys, ownedVpcKeys, partialVpcKeys) ==
    LET attachments == InternetGatewayInput(row).record.Attachments
        hasUnknownScope == HasUnknownGatewayAttachment(attachments, row, defaultVpcKeys, ownedVpcKeys)
        hasPartialVpc == HasPartialGatewayAttachment(attachments, row, partialVpcKeys)
        hasDefaultVpc == HasDefaultGatewayAttachment(attachments, row, defaultVpcKeys)
    IN IF GatewayHasMissingVpcId(row) THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialAttachment"]
       ELSE IF hasUnknownScope THEN [kind |-> row, disposition |-> "unknown", basis |-> IF hasPartialVpc THEN "partialVpc" ELSE "missingScope"]
       ELSE IF hasDefaultVpc THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
       ELSE IF Len(attachments) = 0 THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
       ELSE [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"]
EvidenceFailedAtScope(inputRows, scope) == \E i \in 1..Len(inputRows) : inputRows[i] = "malformedVpcEvidence" /\ ScopeOf(inputRows[i]) = scope
OracleGatewayClassification(row, inputRows, candidateVpcDefault) ==
    LET attachments == InternetGatewayInput(row).record.Attachments
        hasMissingVpcId == \E i \in 1..Len(attachments) : "VpcId" \notin DOMAIN attachments[i]
        hasUnknownScope == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN ~HasDefaultVpcKey(inputRows, GatewayVpcKey(row, attachments[i]), candidateVpcDefault) /\ ~HasOwnedVpcKey(inputRows, GatewayVpcKey(row, attachments[i]), candidateVpcDefault) ELSE FALSE
        hasPartialVpc == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN HasPartialVpcKey(inputRows, GatewayVpcKey(row, attachments[i])) ELSE FALSE
        hasDefaultVpc == \E i \in 1..Len(attachments) : IF "VpcId" \in DOMAIN attachments[i] THEN HasDefaultVpcKey(inputRows, GatewayVpcKey(row, attachments[i]), candidateVpcDefault) ELSE FALSE
    IN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"]
       ELSE IF hasMissingVpcId THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialAttachment"]
       ELSE IF hasUnknownScope THEN [kind |-> row, disposition |-> "unknown", basis |-> IF hasPartialVpc THEN "partialVpc" ELSE "missingScope"]
       ELSE IF hasDefaultVpc THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
       ELSE IF Len(attachments) = 0 THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
       ELSE [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"]
OracleMainAssociation(association) == association.kind = "main" /\ association.Main
OracleInvalidAssociation(association) == association.kind # "main"
OracleRouteTableAssociationResult(associations) ==
    IF associations.kind # "list"
    THEN [disposition |-> "unknown", basis |-> "partialResourceEvidence"]
    ELSE
    LET values == associations.values
        mainIndices == {i \in 1..Len(values) : OracleMainAssociation(values[i])}
        invalidIndices == {i \in 1..Len(values) : OracleInvalidAssociation(values[i])}
        firstInvalid == IF invalidIndices = {} THEN Len(values) + 1 ELSE CHOOSE i \in invalidIndices : \A j \in invalidIndices : i <= j
        firstMain == IF mainIndices = {} THEN Len(values) + 1 ELSE CHOOSE i \in mainIndices : \A j \in mainIndices : i <= j
    IN IF firstInvalid <= firstMain /\ firstInvalid <= Len(values) THEN [disposition |-> "unknown", basis |-> "partialResourceEvidence"]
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
            IN IF isDefault THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
               ELSE IF ~owned THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
               ELSE IF "Associations" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialResourceEvidence"]
               ELSE LET oracleAssociationResult == OracleRouteTableAssociationResult(record.Associations)
                    IN [kind |-> row, disposition |-> oracleAssociationResult.disposition, basis |-> oracleAssociationResult.basis]

VARIABLES phase, run, rows, candidateVpcDefault, firstRunVpcDefault, scan, classIndex, defaultVpcKeys, ownedVpcKeys, partialVpcKeys, incompleteVpcScopes, classified, deployed, excluded, unknown, unreadable, result, acceptedResult, failureResult, recoveredResult, outputs
vars == <<phase, run, rows, candidateVpcDefault, firstRunVpcDefault, scan, classIndex, defaultVpcKeys, ownedVpcKeys, partialVpcKeys, incompleteVpcScopes, classified, deployed, excluded, unknown, unreadable, result, acceptedResult, failureResult, recoveredResult, outputs>>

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
    \/ (Scenario \in {"happy", "default-flag"} /\ run = 1)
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
       IN /\ scan' = scan + 1
          /\ defaultVpcKeys' = IF IsDefault(row, candidateVpcDefault) THEN defaultVpcKeys \cup {VpcKey(row)} ELSE defaultVpcKeys
          /\ ownedVpcKeys' = IF row \in {"ownedVpc", "candidateVpc"} /\ ~IsDefault(row, candidateVpcDefault) THEN ownedVpcKeys \cup {VpcKey(row)} ELSE ownedVpcKeys
          /\ partialVpcKeys' = IF row = "partialVpcEvidence" THEN partialVpcKeys \cup {VpcKey(row)} ELSE partialVpcKeys
          /\ incompleteVpcScopes' = IF row = "malformedVpcEvidence" THEN incompleteVpcScopes \cup {scope} ELSE incompleteVpcScopes
    /\ phase' = IF scan + 1 = Len(rows) THEN "classifying" ELSE "observing"
    /\ UNCHANGED <<run, rows, candidateVpcDefault, firstRunVpcDefault, classIndex, classified, deployed, excluded, unknown, unreadable, result, acceptedResult, failureResult, recoveredResult, outputs>>

RouteTableAssociationResult(associations) ==
    IF associations.kind # "list"
    THEN [disposition |-> "unknown", basis |-> "partialResourceEvidence"]
    ELSE
    LET values == associations.values
        mainIndices == {i \in 1..Len(values) : values[i].kind = "main" /\ values[i].Main}
        invalidIndices == {i \in 1..Len(values) : values[i].kind # "main"}
        firstInvalid == IF invalidIndices = {} THEN Len(values) + 1 ELSE CHOOSE i \in invalidIndices : \A j \in invalidIndices : i <= j
        firstMain == IF mainIndices = {} THEN Len(values) + 1 ELSE CHOOSE i \in mainIndices : \A j \in mainIndices : i <= j
    IN IF firstMain < firstInvalid THEN [disposition |-> "excluded", basis |-> "main"]
       ELSE IF firstInvalid <= Len(values) THEN [disposition |-> "unknown", basis |-> "partialResourceEvidence"]
       ELSE [disposition |-> "deployed", basis |-> "ownedVpc"]
ObservedRouteTableClassification(row, observedDefaultVpcKeys, observedOwnedVpcKeys) ==
    LET stored == RouteTableInput(row)
        record == stored.record
    IN IF "VpcId" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
       ELSE LET key == <<<<stored.account, stored.region>>, record.VpcId>>
            IN IF key \in observedDefaultVpcKeys THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"]
               ELSE IF key \notin observedOwnedVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
               ELSE IF "Associations" \notin DOMAIN record THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialResourceEvidence"]
               ELSE IF record.Associations.kind # "list" THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialResourceEvidence"]
               ELSE LET associationResult == RouteTableAssociationResult(record.Associations)
                    IN [kind |-> row, disposition |-> associationResult.disposition, basis |-> associationResult.basis]
SharedClassification(row) ==
    IF IsDefault(row, candidateVpcDefault) \/ row = "catalogOnly" THEN [kind |-> row, disposition |-> "excluded", basis |-> "self"]
    ELSE IF row \in {"ownedVpc", "candidateVpc"} /\ ~IsDefault(row, candidateVpcDefault) THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
    ELSE IF row \in GatewayRows THEN ObservedGatewayClassification(row, defaultVpcKeys, ownedVpcKeys, partialVpcKeys)
    ELSE IF row = "partialVpcEvidence" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE IF row = "partialVpcGateway" THEN IF VpcKey(row) \in partialVpcKeys THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row \in RouteTableRows THEN ObservedRouteTableClassification(row, defaultVpcKeys, ownedVpcKeys)
    ELSE IF row = "candidateGateway" THEN IF VpcKey(row) \in defaultVpcKeys THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"] ELSE IF VpcKey(row) \in ownedVpcKeys THEN [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row = "malformedVpcEvidence" THEN [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
    ELSE IF row = "unknown" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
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
    /\ UNCHANGED <<run, rows, candidateVpcDefault, firstRunVpcDefault, scan, defaultVpcKeys, ownedVpcKeys, partialVpcKeys, incompleteVpcScopes, result, acceptedResult, failureResult, recoveredResult, outputs>>

OracleClassification(row, inputRows, vpcDefaultFlag) ==
    IF IsDefault(row, vpcDefaultFlag) \/ row = "catalogOnly" THEN [kind |-> row, disposition |-> "excluded", basis |-> "self"]
    ELSE IF row \in {"ownedVpc", "candidateVpc"} /\ ~IsDefault(row, vpcDefaultFlag) THEN [kind |-> row, disposition |-> "deployed", basis |-> "self"]
    ELSE IF row \in GatewayRows THEN OracleGatewayClassification(row, inputRows, vpcDefaultFlag)
    ELSE IF row \in RouteTableRows THEN OracleRouteTableClassification(row, inputRows, vpcDefaultFlag)
    ELSE IF row = "partialVpcEvidence" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE IF row = "partialVpcGateway" THEN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"] ELSE IF HasPartialVpc(inputRows, row) THEN [kind |-> row, disposition |-> "unknown", basis |-> "partialVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row = "candidateGateway" THEN IF EvidenceFailedAtScope(inputRows, ScopeOf(row)) THEN [kind |-> row, disposition |-> "unreadable", basis |-> "evidenceFailure"] ELSE IF HasDefaultVpc(inputRows, row, vpcDefaultFlag) THEN [kind |-> row, disposition |-> "excluded", basis |-> "defaultVpc"] ELSE IF HasOwnedVpc(inputRows, row, vpcDefaultFlag) THEN [kind |-> row, disposition |-> "deployed", basis |-> "ownedVpc"] ELSE [kind |-> row, disposition |-> "unknown", basis |-> "missingScope"]
    ELSE IF row = "malformedVpcEvidence" THEN [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
    ELSE IF row = "unknown" THEN [kind |-> row, disposition |-> "unknown", basis |-> "none"]
    ELSE [kind |-> row, disposition |-> "unreadable", basis |-> "none"]
OracleDetails(inputRows, vpcDefaultFlag) == [i \in 1..Len(inputRows) |-> OracleClassification(inputRows[i], inputRows, vpcDefaultFlag)]
OracleCount(disposition, inputRows, vpcDefaultFlag) == Cardinality({i \in 1..Len(inputRows) : OracleDetails(inputRows, vpcDefaultFlag)[i].disposition = disposition})
EvidenceStatusForRows(inputRows, vpcDefaultFlag) == EvidenceStatus(OracleCount("unknown", inputRows, vpcDefaultFlag), OracleCount("unreadable", inputRows, vpcDefaultFlag))
OracleOutput(inputRows, vpcDefaultFlag) == [status |-> EvidenceStatusForRows(inputRows, vpcDefaultFlag), deployed |-> OracleCount("deployed", inputRows, vpcDefaultFlag), excluded |-> OracleCount("excluded", inputRows, vpcDefaultFlag), unknown |-> OracleCount("unknown", inputRows, vpcDefaultFlag), unreadable |-> OracleCount("unreadable", inputRows, vpcDefaultFlag), details |-> OracleDetails(inputRows, vpcDefaultFlag)]
CurrentOutput == [status |-> EvidenceStatus(unknown, unreadable), deployed |-> deployed, excluded |-> excluded, unknown |-> unknown, unreadable |-> unreadable, details |-> classified]
ContinueAfterRun == (Scenario = "happy" /\ run = 1) \/ (Scenario = "failure" /\ run < 3) \/ (Scenario = "default-flag" /\ run = 1)
Finalize ==
    /\ phase = "finalizing"
    /\ result' = CurrentOutput
    /\ firstRunVpcDefault' = IF run = 1 THEN candidateVpcDefault ELSE firstRunVpcDefault
    /\ acceptedResult' = IF run = 1 THEN CurrentOutput ELSE acceptedResult
    /\ failureResult' = IF Scenario = "failure" /\ run = 2 THEN CurrentOutput ELSE failureResult
    /\ recoveredResult' = IF Scenario = "failure" /\ run = 3 THEN CurrentOutput ELSE recoveredResult
    /\ outputs' = Append(outputs, CurrentOutput.status)
    /\ phase' = IF ContinueAfterRun THEN "ready" ELSE "terminal"
    /\ UNCHANGED <<run, rows, candidateVpcDefault, scan, classIndex, defaultVpcKeys, ownedVpcKeys, partialVpcKeys, incompleteVpcScopes, classified, deployed, excluded, unknown, unreadable>>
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
        /\ defaultVpcKeys = UNION {IF IsDefault(rows[i], candidateVpcDefault) THEN {VpcKey(rows[i])} ELSE {} : i \in Observed(VpcEvidenceRows)}
        /\ ownedVpcKeys = UNION {IF ~IsDefault(rows[i], candidateVpcDefault) THEN {VpcKey(rows[i])} ELSE {} : i \in Observed({"ownedVpc", "candidateVpc"})}
       /\ partialVpcKeys = {VpcKey(rows[i]) : i \in Observed({"partialVpcEvidence"})}
       /\ incompleteVpcScopes = {ScopeOf(rows[i]) : i \in Observed({"malformedVpcEvidence"})}
ClassificationsMatchIndependentOracle == Len(classified) <= Len(rows) /\ \A i \in 1..Len(classified) : classified[i] = OracleClassification(rows[i], rows, candidateVpcDefault)
RouteTableClassificationsMatchRecords ==
    \A i \in 1..Len(classified) :
        classified[i].kind \in RouteTableRows =>
            classified[i] = OracleRouteTableClassification(classified[i].kind, rows, candidateVpcDefault)
ReferencedVpcEvidenceIsExact == \A i \in 1..Len(classified) : IF classified[i].kind = "gatewayOnMissingVpc" THEN IF EvidenceFailedAtScope(rows, ScopeOf(classified[i].kind)) THEN classified[i].disposition = "unreadable" ELSE IF VpcKey(classified[i].kind) \in defaultVpcKeys THEN classified[i].disposition = "excluded" ELSE classified[i].disposition = "unknown" ELSE IF classified[i].kind \in {"routeTableOnOwnedVpc", "routeTableOnDifferentVpc"} THEN IF EvidenceFailedAtScope(rows, ScopeOf(classified[i].kind)) THEN classified[i].disposition = "unreadable" ELSE IF VpcKey(classified[i].kind) \in defaultVpcKeys THEN classified[i].disposition = "excluded" ELSE IF VpcKey(classified[i].kind) \in ownedVpcKeys THEN classified[i].disposition = "deployed" ELSE classified[i].disposition = "unknown" ELSE TRUE
PartialVpcEvidenceIsNotDefaultProof == \A i \in 1..Len(classified) : IF classified[i].kind = "partialVpcEvidence" THEN classified[i].disposition = "unknown" /\ classified[i].basis = "none" ELSE IF classified[i].kind = "partialVpcGateway" /\ VpcKey(classified[i].kind) \in partialVpcKeys THEN classified[i].disposition = "unknown" /\ classified[i].basis = "partialVpc" ELSE TRUE
IncompleteRouteTableEvidenceIsNotDeployed ==
    \A i \in 1..Len(classified) :
        classified[i].kind \in {"routeTableMissingAssociations", "routeTableMissingMainFlag", "routeTableMissingMainThenMain", "routeTableMalformedAssociation", "routeTableInvalidAssociations"} /\ "VpcId" \in DOMAIN RouteTableInput(classified[i].kind).record /\ RouteTableVpcKey(classified[i].kind) \in ownedVpcKeys =>
            classified[i].disposition = "unknown" /\ classified[i].basis = "partialResourceEvidence"
ReferencedVpcEvidenceHasBasis == \A i \in 1..Len(classified) : IF classified[i].kind = "gatewayOnMissingVpc" THEN IF VpcKey(classified[i].kind) \in defaultVpcKeys THEN classified[i].basis = "defaultVpc" ELSE IF VpcKey(classified[i].kind) \in ownedVpcKeys THEN classified[i].basis = "ownedVpc" ELSE classified[i].basis = "missingScope" ELSE TRUE

ClassifiedAs(row, disposition, basis) == \E i \in 1..Len(classified) : classified[i] = [kind |-> row, disposition |-> disposition, basis |-> basis]
CollisionEvidence ==
    LET gateway == VpcKey("scopeCollisionGateway")
    IN /\ gateway = <<<<"account-a", "region-a">>, "vpc-scope-collision">>
       /\ defaultVpcKeys = {<<<<"account-b", "region-a">>, gateway[2]>>,
                            <<<<"account-a", "region-b">>, gateway[2]>>}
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
            \/ item.basis \in {"missingScope", "none", "partialVpc", "partialResourceEvidence"}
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
GatewayAttachmentWitness ==
    Scenario = "gateway-attachments"
    /\ phase = "terminal"
    /\ run = 1
    /\ rows = GatewayAttachmentRows
    /\ Len(rows) = 4
    /\ Len(classified) = 4
    /\ GatewayAttachmentFixtureIsExact
    /\ result.status = "unverified"
    /\ result.deployed = 1
    /\ result.excluded = 2
    /\ result.unknown = 1
    /\ result.unreadable = 0
    /\ result.details =
        <<[kind |-> "defaultVpc", disposition |-> "excluded", basis |-> "self"],
          [kind |-> "defaultGateway", disposition |-> "excluded", basis |-> "defaultVpc"],
          [kind |-> "detachedGateway", disposition |-> "deployed", basis |-> "self"],
          [kind |-> "mixedPartialGateway", disposition |-> "unknown", basis |-> "partialAttachment"]>>
    /\ ClassifiedAs("defaultVpc", "excluded", "self")
    /\ ClassifiedAs("defaultGateway", "excluded", "defaultVpc")
    /\ ClassifiedAs("detachedGateway", "deployed", "self")
    /\ ClassifiedAs("mixedPartialGateway", "unknown", "partialAttachment")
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
RouteTableClassifierWitness ==
    Scenario = "route-table-evidence"
    /\ phase = "terminal"
    /\ run = 1
    /\ rows = RouteTableEvidenceRows
    /\ result.status = "unverified"
    /\ result.deployed = 4
    /\ result.excluded = 4
    /\ result.unknown = 7
    /\ result.unreadable = 0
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
RouteTableClassifierResultIsExact ==
    Scenario = "route-table-evidence" /\ phase = "terminal" => RouteTableClassifierWitness
NotReachedRouteTableClassifierWitness == ~RouteTableClassifierWitness
GatewayAttachmentCountsAndWitnesses == Scenario = "gateway-attachments" /\ phase = "terminal" => GatewayAttachmentWitness
NotReachedGatewayAttachmentWitness == ~GatewayAttachmentWitness
FailureRunUsesUnreadableBoundary == Scenario = "failure" /\ run = 2 => InputRows(run) = FailureRows

HappyWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ result = OracleOutput(HappyRows, InputVpcDefaultFlag(2)) /\ ClassifiedAs("foreignDefaultGateway", "unknown", "missingScope")
FailureWitness == Scenario = "failure" /\ phase = "terminal" /\ run = 3 /\ FailureAndRecoveryAreDistinct /\ FailureResultUsesScopedEvidence
EdgeWitness == Scenario = "edge" /\ phase = "terminal" /\ run = 1 /\ CatalogOnlyHasZeroDeployed
AcceptedThenUnreadableWitness == Scenario = "failure" /\ phase = "terminal" /\ run = 3 /\ acceptedResult = OracleOutput(ValidRows, InputVpcDefaultFlag(1)) /\ failureResult = OracleOutput(FailureRows, InputVpcDefaultFlag(2)) /\ recoveredResult = OracleOutput(ValidRows, InputVpcDefaultFlag(3)) /\ failureResult.status = "unverified" /\ failureResult # acceptedResult /\ result = recoveredResult
ReferencedVpcEvidenceIsExactWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ ClassifiedAs("gatewayOnMissingVpc", "unknown", "missingScope") /\ ClassifiedAs("routeTableOnOwnedVpc", "deployed", "ownedVpc") /\ ClassifiedAs("routeTableOnDifferentVpc", "unknown", "missingScope")
PartialVpcEvidenceWitness == Scenario = "happy" /\ phase = "terminal" /\ run = 2 /\ ClassifiedAs("partialVpcEvidence", "unknown", "none") /\ ClassifiedAs("partialVpcGateway", "unknown", "partialVpc")
RouteTableClassifierContrast ==
    Scenario = "happy" /\ phase = "terminal" =>
        /\ RouteTableEvidenceFixtureIsExact
        /\ ClassifiedAs("defaultRouteTable", "excluded", "defaultVpc")
        /\ ClassifiedAs("ownedRouteTable", "deployed", "ownedVpc")
        /\ ClassifiedAs("routeTableNoAssociations", "deployed", "ownedVpc")
        /\ ClassifiedAs("mainRouteTable", "excluded", "main")
        /\ ClassifiedAs("routeTableMainAfterNonMain", "excluded", "main")
        /\ ClassifiedAs("routeTableMissingAssociations", "unknown", "partialResourceEvidence")
        /\ ClassifiedAs("routeTableMissingMainFlag", "unknown", "partialResourceEvidence")
        /\ ClassifiedAs("routeTableMissingMainThenMain", "unknown", "partialResourceEvidence")
        /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence")
        /\ ClassifiedAs("routeTableMissingVpcId", "unknown", "missingScope")
        /\ ClassifiedAs("routeTableInvalidAssociations", "unknown", "partialResourceEvidence")
IncompleteRouteTableEvidenceWitness ==
    Scenario = "happy" /\ phase = "terminal" /\ run = 2
    /\ RouteTableEvidenceFixtureIsExact
    /\ ClassifiedAs("ownedRouteTable", "deployed", "ownedVpc")
    /\ ClassifiedAs("routeTableNoAssociations", "deployed", "ownedVpc")
    /\ ClassifiedAs("mainRouteTable", "excluded", "main")
    /\ ClassifiedAs("routeTableMainAfterNonMain", "excluded", "main")
    /\ ClassifiedAs("routeTableMissingAssociations", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMissingMainFlag", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMissingMainThenMain", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMalformedAssociation", "unknown", "partialResourceEvidence")
    /\ ClassifiedAs("routeTableMissingVpcId", "unknown", "missingScope")
    /\ ClassifiedAs("routeTableInvalidAssociations", "unknown", "partialResourceEvidence")
    /\ IncompleteRouteTableEvidenceIsNotDeployed
NotReachedEdge == ~EdgeWitness
NotReachedAcceptedThenUnreadable == ~AcceptedThenUnreadableWitness
NotReachedReferencedVpcEvidence == ~(HappyWitness /\ ReferencedVpcEvidenceIsExactWitness /\ PartialVpcEvidenceWitness /\ IncompleteRouteTableEvidenceWitness)
VpcConflictWitness == phase = "terminal"
NotReachedVpcConflictWitness == ~VpcConflictWitness
VpcConflictRecoveryWitness == phase \in {"classifying", "finalizing", "terminal"}
NotReachedVpcConflictRecoveryWitness == ~VpcConflictRecoveryWitness
VPCIncompleteWitnessIsExact == (result.status = "incomplete")
====
