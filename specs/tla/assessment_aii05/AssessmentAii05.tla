---- MODULE AssessmentAii05 ----
EXTENDS Naturals, Sequences
VARIABLES request, parseResult, published, history, attempts, phase
vars == <<request, parseResult, published, history, attempts, phase>>
Artifact == "state.json"
Ready == "ready"
Waiting == "waiting"
MaxAttempts == 4
NoOutput == [present |-> FALSE, resources |-> <<>>]
PresentOutput(resources) == [present |-> TRUE, resources |-> resources]
NoParseResult == [ok |-> FALSE, reason |-> "none", resources |-> <<>>]
MalformedResult == [ok |-> FALSE, reason |-> "malformed", resources |-> <<>>]
VersionResult == [ok |-> FALSE, reason |-> "version", resources |-> <<>>]
WriterKeyResult == [ok |-> FALSE, reason |-> "writer-key", resources |-> <<>>]
AddressJoinResult == [ok |-> FALSE, reason |-> "address-join", resources |-> <<>>]
DependencyResult == [ok |-> FALSE, reason |-> "dependencies", resources |-> <<>>]
DeposedShapeResult == [ok |-> FALSE, reason |-> "deposed-shape", resources |-> <<>>]
AttributesResult == [ok |-> FALSE, reason |-> "attributes", resources |-> <<>>]
SensitiveMetadataResult == [ok |-> FALSE, reason |-> "sensitive-metadata", resources |-> <<>>]
MalformedDirectIdResult == [ok |-> FALSE, reason |-> "direct-id-shape", resources |-> <<>>]
IdentityResult == [ok |-> FALSE, reason |-> "identity", resources |-> <<>>]
ParsedResult(resources) == [ok |-> TRUE, reason |-> "none", resources |-> resources]

NoModuleIndex == [kind |-> "none", value |-> ""]
NumberIndex(value) == [kind |-> "number", value |-> value]
StringIndex(value) == [kind |-> "string", value |-> value]
NulIndex == StringIndex("<NUL>")
IndexTokens(indexKey) ==
    CASE indexKey.kind = "none" -> <<>>
      [] indexKey.kind = "number" -> <<"[", indexKey.value, "]">>
      [] indexKey = NulIndex -> <<"[", "\"", "\\u0000", "\"", "]">>
      [] OTHER -> <<"[", "\"", indexKey.value, "\"", "]">>
IndexSpelling(key, tokens) == [key |-> key, tokens |-> tokens]
CanonicalSpelling(key) == IndexSpelling(key, IndexTokens(key))
EscapedWest == IndexSpelling(StringIndex("west"), <<"[", "\"", "\\u0077est", "\"", "]">>)

ModuleField(kind, name, indexKey) == [kind |-> kind, name |-> name, indexKey |-> indexKey]
AbsentModule == ModuleField("absent", "", NoModuleIndex)
NullModule == ModuleField("null", "", NoModuleIndex)
ModuleString(name, indexKey) == ModuleField("string", name, indexKey)
RootModule == ModuleString("", NoModuleIndex)
NormalizedModule(field) ==
    IF field \in {AbsentModule, NullModule, RootModule} THEN AbsentModule ELSE field

DependencyTarget(moduleSelectors, resourceSelector) ==
    [moduleSelectors |-> moduleSelectors, resourceSelector |-> resourceSelector]
SignedMaxSelector == NumberIndex("9223372036854775807")
SignedOverflowSelector == NumberIndex("9223372036854775808")
UnindexedDependency == DependencyTarget(<<NoModuleIndex>>, NoModuleIndex)
ModuleSelectedDependency == DependencyTarget(<<NumberIndex("0")>>, NoModuleIndex)
OverflowModuleDependency == DependencyTarget(<<SignedOverflowSelector>>, NoModuleIndex)

DeposedField(kind, bytes) == [kind |-> kind, bytes |-> bytes]
AbsentDeposed == DeposedField("absent", <<>>)
NullDeposed == DeposedField("null", <<>>)
DeposedString(bytes) == DeposedField("string", bytes)
EmptyDeposed == DeposedString(<<>>)
OpaqueDeposedKey == <<122, 122, 122, 122, 122, 122, 122, 122>>
MultibyteDeposedKey == <<195, 169, 195, 169, 195, 169, 195, 169>>
NormalizedDeposed(field) == IF field.kind = "string" THEN field.bytes ELSE <<>>

NoId == <<>>
PresentId(value) == <<value>>
IdField(status, value) == [status |-> status, value |-> value]
ValidDirectId == IdField("valid", "instance-id")
AbsentIdField == IdField("absent", "")
InvalidIdField == IdField("invalid-value", "")
WrongTypeIdField == IdField("wrong-type", "")
ModernProviderId == IdField("valid", "modern-id")
LegacyProviderId == IdField("valid", "legacy-id")
AttributeFields(shape, id, other) == [shape |-> shape, id |-> id, other |-> other]
AbsentAttributes == AttributeFields("absent", AbsentIdField, "absent")
NonObjectAttributes == AttributeFields("non-object", AbsentIdField, "absent")
AttributeObject(id, other) == AttributeFields("object", id, other)
AttributesWithId(id) == AttributeObject(id, "absent")
EmptyAttributes == AttributeObject(AbsentIdField, "absent")

StateResource(configAddress, mode, resourceType, name, provider, indexKey,
              checkModuleName, checkModuleIndex, objectModuleName, objectModuleIndex) ==
    [configAddress |-> configAddress, mode |-> mode,
     resourceType |-> resourceType, name |-> name, provider |-> provider,
     resourceModule |-> IF objectModuleName = "" THEN AbsentModule
                        ELSE ModuleString(objectModuleName, objectModuleIndex),
     dependencies |-> <<>>, dependsOn |-> <<>>, deposed |-> AbsentDeposed,
     indexKey |-> indexKey, checkObjectIndex |-> CanonicalSpelling(indexKey),
     checkModuleName |-> checkModuleName,
     checkModuleIndex |-> CanonicalSpelling(checkModuleIndex),
     objectModuleName |-> objectModuleName,
     objectModuleIndex |-> CanonicalSpelling(objectModuleIndex),
     modernAttributes |-> AbsentAttributes, flatAttributes |-> AbsentAttributes,
     sensitiveMetadataValid |-> TRUE, idSensitive |-> FALSE, directId |-> ValidDirectId]
RootResource(configAddress, mode, resourceType, name, provider, indexKey) ==
    StateResource(configAddress, mode, resourceType, name, provider, indexKey,
        "", NoModuleIndex, "", NoModuleIndex)
ModuleResource(configAddress, indexKey, checkModuleIndex, objectModuleIndex) ==
    StateResource(configAddress, "managed", "aws_s3_bucket", "bucket",
        "registry.terraform.io/hashicorp/aws", indexKey,
        "net", checkModuleIndex, "net", objectModuleIndex)
ProviderOnly(resource, modern, flat) ==
    [resource EXCEPT !.modernAttributes = modern, !.flatAttributes = flat,
                     !.directId = AbsentIdField]

ManagedStateResource ==
    RootResource(<<"aws_s3_bucket", ".", "bucket">>, "managed", "aws_s3_bucket", "bucket",
        "registry.terraform.io/hashicorp/aws", NumberIndex("0"))
KeyedManagedStateResource ==
    [ManagedStateResource EXCEPT !.indexKey = StringIndex("blue"),
                                 !.checkObjectIndex = CanonicalSpelling(StringIndex("blue"))]
DataStateResource ==
    RootResource(<<"data", ".", "terraform_remote_state", ".", "remote">>, "data",
        "terraform_remote_state", "remote",
        "registry.terraform.io/hashicorp/terraform", NumberIndex("0"))
WrongWriterKeyResource ==
    [ManagedStateResource EXCEPT !.configAddress = <<"aws_s3_bucket", ".", "other">>]
EscapedWriterKeyResource ==
    [ManagedStateResource EXCEPT !.indexKey = StringIndex("west"), !.checkObjectIndex = EscapedWest]
IndexedJoinMatchResource ==
    ModuleResource(<<"module", ".", "net", "[", "0", "]", ".", "aws_s3_bucket", ".", "bucket">>,
        NumberIndex("0"), NumberIndex("0"), NumberIndex("0"))
UnindexedCheckResource ==
    ModuleResource(<<"module", ".", "net", ".", "aws_s3_bucket", ".", "bucket">>,
        NumberIndex("1"), NoModuleIndex, NumberIndex("1"))
EscapedJoinMatchResource ==
    [ModuleResource(<<"module", ".", "net", "[", "\"", "\\u0077est", "\"", "]", ".",
                      "aws_s3_bucket", ".", "bucket">>, NulIndex,
        StringIndex("west"), StringIndex("west")) EXCEPT !.checkModuleIndex = EscapedWest]
IndexedJoinMismatchResource ==
    [IndexedJoinMatchResource EXCEPT !.objectModuleIndex = CanonicalSpelling(NumberIndex("1"))]
CrossTypeJoinMismatchResource ==
    [IndexedJoinMatchResource EXCEPT !.objectModuleIndex = CanonicalSpelling(StringIndex("0"))]
SensitiveAttributesResource ==
    [ManagedStateResource EXCEPT !.idSensitive = TRUE,
                                 !.modernAttributes = AttributesWithId(ValidDirectId)]
SensitiveLegacyOnlyResource ==
    [ProviderOnly(KeyedManagedStateResource, AbsentAttributes, AttributesWithId(LegacyProviderId))
        EXCEPT !.idSensitive = TRUE]
SensitiveModernOnlyResource ==
    [ProviderOnly(DataStateResource, AttributesWithId(ModernProviderId), AbsentAttributes)
        EXCEPT !.idSensitive = TRUE]
InvalidSensitiveExplicitIdResource ==
    [SensitiveAttributesResource EXCEPT !.directId = InvalidIdField]
MalformedSensitiveExplicitIdResource ==
    [SensitiveAttributesResource EXCEPT !.directId = WrongTypeIdField]
InvalidExplicitIdResource ==
    [ManagedStateResource EXCEPT !.directId = InvalidIdField]
InvalidAttributesSensitiveResource ==
    [SensitiveAttributesResource EXCEPT !.modernAttributes = NonObjectAttributes]
InvalidSensitiveMetadataResource ==
    [SensitiveAttributesResource EXCEPT !.sensitiveMetadataValid = FALSE]

StateInput(resources) ==
    [artifact |-> Artifact, jsonValid |-> TRUE, version |-> 4, resources |-> resources]
NoRequest == [StateInput(<<>>) EXCEPT !.artifact = "", !.jsonValid = FALSE, !.version = 0]
ManagedInput == StateInput(<<ManagedStateResource>>)
MalformedInput == [StateInput(<<>>) EXCEPT !.jsonValid = FALSE]
BadVersionInput == [ManagedInput EXCEPT !.version = 99]
DataInput == StateInput(<<ManagedStateResource, KeyedManagedStateResource, DataStateResource>>)
WriterKeyInput == StateInput(<<WrongWriterKeyResource>>)
EscapedWriterKeyInput == StateInput(<<EscapedWriterKeyResource>>)
IndexedJoinInput == StateInput(<<IndexedJoinMatchResource, UnindexedCheckResource, EscapedJoinMatchResource>>)
IndexedJoinMismatchInput == StateInput(<<ManagedStateResource, IndexedJoinMismatchResource>>)
CrossTypeJoinMismatchInput == StateInput(<<ManagedStateResource, CrossTypeJoinMismatchResource>>)
SensitiveAttributesInput ==
    StateInput(<<SensitiveAttributesResource, SensitiveLegacyOnlyResource, SensitiveModernOnlyResource>>)
InvalidExplicitIdInput == StateInput(<<InvalidExplicitIdResource>>)
InvalidAttributesSensitiveInput == StateInput(<<InvalidAttributesSensitiveResource>>)
InvalidSensitiveMetadataInput == StateInput(<<InvalidSensitiveMetadataResource>>)
InvalidSensitiveExplicitIdInput == StateInput(<<KeyedManagedStateResource, InvalidSensitiveExplicitIdResource>>)
MalformedSensitiveExplicitIdInput == StateInput(<<KeyedManagedStateResource, MalformedSensitiveExplicitIdResource>>)
ModernAttributesInput ==
    LET legacy == AttributesWithId(LegacyProviderId)
    IN StateInput(<<
        ProviderOnly(ManagedStateResource, AttributesWithId(ModernProviderId), legacy),
        ProviderOnly(KeyedManagedStateResource, AttributeObject(AbsentIdField, "string"), legacy),
        ProviderOnly(DataStateResource, EmptyAttributes, legacy)
    >>)
LegacyAttributesInput == StateInput(<<
    ProviderOnly(ManagedStateResource, AbsentAttributes, AttributesWithId(LegacyProviderId)),
    ProviderOnly(KeyedManagedStateResource, AbsentAttributes, AttributesWithId(InvalidIdField)),
    ProviderOnly(DataStateResource, AbsentAttributes, AbsentAttributes)
>>)
UnusableModernIdsInput ==
    LET legacy == AttributesWithId(LegacyProviderId)
    IN StateInput(<<
        ProviderOnly(ManagedStateResource, AttributesWithId(InvalidIdField), legacy),
        [KeyedManagedStateResource EXCEPT
            !.modernAttributes = AttributeObject(WrongTypeIdField, "non-string"),
            !.flatAttributes = legacy],
        [DataStateResource EXCEPT !.modernAttributes = AttributesWithId(ValidDirectId),
                                  !.flatAttributes = legacy]
    >>)
DirectIdConflictInput == StateInput(<<KeyedManagedStateResource,
    [ManagedStateResource EXCEPT !.modernAttributes = AttributesWithId(ModernProviderId)]
>>)
LegacyIdConflictInput == StateInput(<<
    [ManagedStateResource EXCEPT !.flatAttributes = AttributesWithId(LegacyProviderId)]
>>)
SensitiveDirectIdConflictInput ==
    [DirectIdConflictInput EXCEPT !.resources[2].idSensitive = TRUE]
SensitiveLegacyIdConflictInput ==
    [LegacyIdConflictInput EXCEPT !.resources[1].idSensitive = TRUE]
DirectIdConflictInputs == {DirectIdConflictInput, LegacyIdConflictInput,
                           SensitiveDirectIdConflictInput, SensitiveLegacyIdConflictInput}
InvalidFlatContainerInput == StateInput(<<
    [ManagedStateResource EXCEPT !.modernAttributes = EmptyAttributes,
                                 !.flatAttributes = NonObjectAttributes]
>>)
InvalidFlatEntriesInput == StateInput(<<KeyedManagedStateResource,
    [SensitiveAttributesResource EXCEPT !.flatAttributes = AttributeObject(LegacyProviderId, "non-string")]
>>)
InvalidFlatIdInput == StateInput(<<
    [ManagedStateResource EXCEPT !.flatAttributes = AttributesWithId(WrongTypeIdField)]
>>)
RootModuleInputs ==
    {[ManagedInput EXCEPT !.resources[1].resourceModule = field] : field \in {NullModule, RootModule}}
DependencyReplay(dependencies, dependsOn) ==
    StateInput(<<ManagedStateResource,
        [KeyedManagedStateResource EXCEPT !.dependencies = dependencies, !.dependsOn = dependsOn]>>)
DependencySelectorsInput ==
    DependencyReplay(
        <<UnindexedDependency, ModuleSelectedDependency,
          DependencyTarget(<<SignedMaxSelector, StringIndex("west")>>, NoModuleIndex)>>,
        <<ModuleSelectedDependency,
          DependencyTarget(<<NumberIndex("0"), StringIndex("west")>>, NumberIndex("1")),
          DependencyTarget(<<SignedMaxSelector>>, SignedMaxSelector)>>)
ConfigResourceSelectorInput ==
    DependencyReplay(<<DependencyTarget(<<NumberIndex("0")>>, NumberIndex("1"))>>, <<>>)
ConfigModuleOverflowInput == DependencyReplay(<<OverflowModuleDependency>>, <<>>)
InstanceModuleOverflowInput == DependencyReplay(<<>>, <<OverflowModuleDependency>>)
InstanceResourceOverflowInput ==
    DependencyReplay(<<>>, <<DependencyTarget(<<NoModuleIndex>>, SignedOverflowSelector)>>)
InvalidDependencyInputs == {ConfigResourceSelectorInput, ConfigModuleOverflowInput,
                            InstanceModuleOverflowInput, InstanceResourceOverflowInput}

RetiredPair == <<
    [ManagedStateResource EXCEPT !.deposed = DeposedString(OpaqueDeposedKey)],
    [ManagedStateResource EXCEPT !.deposed = DeposedString(MultibyteDeposedKey)]
>>
DeposedAndCurrentInput == StateInput(RetiredPair \o <<[ManagedStateResource EXCEPT !.deposed = EmptyDeposed]>>)
OnlyDeposedAtManagedAddressInput ==
    StateInput(RetiredPair \o <<[KeyedManagedStateResource EXCEPT !.deposed = NullDeposed]>>)
WrongWidthDeposedInputs ==
    {StateInput(<<KeyedManagedStateResource, [ManagedStateResource EXCEPT !.deposed = DeposedString(bytes)]>>)
        : bytes \in {SubSeq(OpaqueDeposedKey, 1, 7), Append(MultibyteDeposedKey, 122)}}
WrongShapeDeposedInput ==
    StateInput(<<KeyedManagedStateResource,
        [ManagedStateResource EXCEPT !.deposed = DeposedField("non-string", <<>>)]>>)
DuplicateIdentityInputs ==
    {StateInput(<<ManagedStateResource, [ManagedStateResource EXCEPT !.deposed = field]>>)
        : field \in {NullDeposed, EmptyDeposed}}
    \cup {StateInput(<<RetiredPair[1], RetiredPair[1]>>)}
DeposedInputs == {DeposedAndCurrentInput, OnlyDeposedAtManagedAddressInput, WrongShapeDeposedInput}
    \cup WrongWidthDeposedInputs \cup DuplicateIdentityInputs

BaseInputs == {ManagedInput, MalformedInput, BadVersionInput, DataInput, WriterKeyInput,
               EscapedWriterKeyInput, IndexedJoinInput, IndexedJoinMismatchInput,
               CrossTypeJoinMismatchInput, SensitiveAttributesInput, InvalidExplicitIdInput,
               InvalidAttributesSensitiveInput, InvalidSensitiveMetadataInput,
               InvalidSensitiveExplicitIdInput, MalformedSensitiveExplicitIdInput}
ProviderIdInputs == DirectIdConflictInputs \cup
    {ModernAttributesInput, LegacyAttributesInput, UnusableModernIdsInput,
     InvalidFlatContainerInput, InvalidFlatEntriesInput, InvalidFlatIdInput}
Inputs == BaseInputs \cup ProviderIdInputs \cup RootModuleInputs
    \cup {DependencySelectorsInput} \cup InvalidDependencyInputs \cup DeposedInputs

ModeTypeName(resource) ==
    (IF resource.mode = "data" THEN <<"data", ".">> ELSE <<>>)
        \o <<resource.resourceType, ".", resource.name>>
ModulePrefix(moduleName, indexTokens) ==
    IF moduleName = "" THEN <<>>
    ELSE <<"module", ".", moduleName>> \o indexTokens \o <<".">>
ResourceCheckBaseAddress(resource) ==
    ModulePrefix(resource.checkModuleName, resource.checkModuleIndex.tokens)
        \o ModeTypeName(resource)
ResourceAddress(resource) ==
    LET scope == NormalizedModule(resource.resourceModule)
    IN ModulePrefix(scope.name, IndexTokens(scope.indexKey))
        \o ModeTypeName(resource) \o IndexTokens(resource.indexKey)
ProviderId(resource) ==
    LET selected == IF resource.modernAttributes.shape = "absent"
                    THEN resource.flatAttributes ELSE resource.modernAttributes
    IN IF selected.id.status = "valid" THEN PresentId(selected.id.value) ELSE NoId
ProjectId(resource) ==
    IF resource.idSensitive THEN NoId
    ELSE IF resource.directId.status = "valid" THEN PresentId(resource.directId.value)
    ELSE ProviderId(resource)
ProjectResource(resource) ==
    [address |-> ResourceAddress(resource), provider |-> resource.provider,
     resourceType |-> resource.resourceType, mode |-> resource.mode,
     instanceKey |-> resource.indexKey, deposed |-> NormalizedDeposed(resource.deposed),
     id |-> ProjectId(resource)]
ProjectResources(input) ==
    [n \in 1..Len(input.resources) |-> ProjectResource(input.resources[n])]
WriterKeysValid(input) ==
    \A n \in 1..Len(input.resources) :
        LET resource == input.resources[n]
            objectIndex == resource.checkObjectIndex
        IN /\ resource.configAddress = ResourceCheckBaseAddress(resource)
           /\ objectIndex.tokens = IndexTokens(objectIndex.key)
AddressJoinsValid(input) ==
    \A n \in 1..Len(input.resources) :
        LET resource == input.resources[n]
            configKey == resource.checkModuleIndex.key
        IN /\ resource.checkModuleName = resource.objectModuleName
           /\ (configKey = NoModuleIndex \/ configKey = resource.objectModuleIndex.key)
InRangeDependencyCounts == {NumberIndex("0"), NumberIndex("1"), SignedMaxSelector}
DependencySelectorValid(selector) ==
    selector.kind \in {"none", "string"} \/ selector \in InRangeDependencyCounts
DependencyModulesValid(target) ==
    \A n \in 1..Len(target.moduleSelectors) : DependencySelectorValid(target.moduleSelectors[n])
ConfigDependencyValid(target) ==
    /\ target.resourceSelector = NoModuleIndex
    /\ DependencyModulesValid(target)
InstanceDependencyValid(target) ==
    /\ DependencySelectorValid(target.resourceSelector)
    /\ DependencyModulesValid(target)
DependenciesValid(input) ==
    \A n \in 1..Len(input.resources) :
        LET resource == input.resources[n]
        IN /\ \A j \in 1..Len(resource.dependencies) : ConfigDependencyValid(resource.dependencies[j])
           /\ \A j \in 1..Len(resource.dependsOn) : InstanceDependencyValid(resource.dependsOn[j])
DeposedShapesValid(input) ==
    \A n \in 1..Len(input.resources) : input.resources[n].deposed.kind \in {"absent", "null", "string"}
DeposedWidthsValid(input) ==
    \A n \in 1..Len(input.resources) : Len(NormalizedDeposed(input.resources[n].deposed)) \in {0, 8}
InstanceIdentity(resource) == <<ResourceAddress(resource), NormalizedDeposed(resource.deposed)>>
InstanceIdentitiesUnique(input) ==
    \A n \in 1..Len(input.resources) :
        \A m \in 1..(n - 1) : InstanceIdentity(input.resources[n]) # InstanceIdentity(input.resources[m])
AttributesContainersValid(input) ==
    \A n \in 1..Len(input.resources) :
        LET resource == input.resources[n]
            flat == resource.flatAttributes
        IN /\ resource.modernAttributes.shape \in {"absent", "object"}
           /\ flat.shape \in {"absent", "object"}
           /\ flat.id.status # "wrong-type"
           /\ flat.other # "non-string"
SensitiveMetadataValid(input) ==
    \A n \in 1..Len(input.resources) :
        input.resources[n].sensitiveMetadataValid
DirectIdShapesValid(input) ==
    \A n \in 1..Len(input.resources) : input.resources[n].directId.status # "wrong-type"
DirectIdValuesValid(input) ==
    \A n \in 1..Len(input.resources) : input.resources[n].directId.status # "invalid-value"
DirectIdsAgree(input) ==
    \A n \in 1..Len(input.resources) :
        LET resource == input.resources[n]
        IN IF resource.directId.status # "valid" THEN TRUE
           ELSE LET provider == ProviderId(resource)
                IN provider = NoId \/ provider = PresentId(resource.directId.value)
Parser(input) ==
    IF ~input.jsonValid THEN MalformedResult
    ELSE IF input.version # 4 THEN VersionResult
    ELSE IF ~WriterKeysValid(input) THEN WriterKeyResult
    ELSE IF ~AddressJoinsValid(input) THEN AddressJoinResult
    ELSE IF ~DependenciesValid(input) THEN DependencyResult
    ELSE IF ~DeposedShapesValid(input) THEN DeposedShapeResult
    ELSE IF ~DeposedWidthsValid(input) THEN IdentityResult
    ELSE IF ~SensitiveMetadataValid(input) THEN SensitiveMetadataResult
    ELSE IF ~AttributesContainersValid(input) THEN AttributesResult
    ELSE IF ~DirectIdShapesValid(input) THEN MalformedDirectIdResult
    ELSE IF ~DirectIdValuesValid(input) THEN IdentityResult
    ELSE IF ~DirectIdsAgree(input) THEN IdentityResult
    ELSE IF ~InstanceIdentitiesUnique(input) THEN IdentityResult
    ELSE ParsedResult(ProjectResources(input))
CallerOutput(result) ==
    IF result.ok THEN PresentOutput(result.resources) ELSE NoOutput
EventFor(input) ==
    LET result == Parser(input)
    IN [input |-> input, parseResult |-> result, output |-> CallerOutput(result)]
Events == {EventFor(input) : input \in Inputs}
ParseResults == {NoParseResult} \cup {Parser(input) : input \in Inputs}
Outputs == {NoOutput} \cup {CallerOutput(Parser(input)) : input \in Inputs}

OracleManagedOutput ==
    PresentOutput(<<
        [address |-> <<"aws_s3_bucket", ".", "bucket", "[", "0", "]">>,
         provider |-> "registry.terraform.io/hashicorp/aws",
         resourceType |-> "aws_s3_bucket", mode |-> "managed",
         instanceKey |-> NumberIndex("0"), deposed |-> <<>>, id |-> PresentId("instance-id")]
    >>)
OracleKeyedManaged ==
    [address |-> <<"aws_s3_bucket", ".", "bucket", "[", "\"", "blue", "\"", "]">>,
     provider |-> "registry.terraform.io/hashicorp/aws",
     resourceType |-> "aws_s3_bucket", mode |-> "managed",
     instanceKey |-> StringIndex("blue"), deposed |-> <<>>, id |-> PresentId("instance-id")]
OracleDataOutput ==
    PresentOutput(<<
        OracleManagedOutput.resources[1],
        OracleKeyedManaged,
        [address |-> <<"data", ".", "terraform_remote_state", ".", "remote", "[", "0", "]">>,
         provider |-> "registry.terraform.io/hashicorp/terraform",
         resourceType |-> "terraform_remote_state", mode |-> "data",
         instanceKey |-> NumberIndex("0"), deposed |-> <<>>, id |-> PresentId("instance-id")]
    >>)
OracleDataWithIds(ids) ==
    PresentOutput([n \in 1..Len(OracleDataOutput.resources) |->
        [OracleDataOutput.resources[n] EXCEPT !.id = ids[n]]])
OracleSensitiveOutput == OracleDataWithIds(<<NoId, NoId, NoId>>)
OracleModernOutput == OracleDataWithIds(<<PresentId("modern-id"), NoId, NoId>>)
OracleLegacyOutput == OracleDataWithIds(<<PresentId("legacy-id"), NoId, NoId>>)
OracleUnusableModernIdsOutput ==
    OracleDataWithIds(<<NoId, PresentId("instance-id"), PresentId("instance-id")>>)
IndexedJoinOutput ==
    PresentOutput(<<
        [address |-> <<"module", ".", "net", "[", "0", "]", ".",
                       "aws_s3_bucket", ".", "bucket", "[", "0", "]">>,
         provider |-> "registry.terraform.io/hashicorp/aws",
         resourceType |-> "aws_s3_bucket", mode |-> "managed",
         instanceKey |-> NumberIndex("0"), deposed |-> <<>>, id |-> PresentId("instance-id")],
        [address |-> <<"module", ".", "net", "[", "1", "]", ".",
                       "aws_s3_bucket", ".", "bucket", "[", "1", "]">>,
         provider |-> "registry.terraform.io/hashicorp/aws",
         resourceType |-> "aws_s3_bucket", mode |-> "managed",
         instanceKey |-> NumberIndex("1"), deposed |-> <<>>, id |-> PresentId("instance-id")],
        [address |-> <<"module", ".", "net", "[", "\"", "west", "\"", "]", ".",
                       "aws_s3_bucket", ".", "bucket", "[", "\"", "\\u0000", "\"", "]">>,
         provider |-> "registry.terraform.io/hashicorp/aws",
         resourceType |-> "aws_s3_bucket", mode |-> "managed",
         instanceKey |-> NulIndex, deposed |-> <<>>, id |-> PresentId("instance-id")]
    >>)

OracleRoot == OracleManagedOutput.resources[1]
OracleDependencyOutput == PresentOutput(<<OracleRoot, OracleKeyedManaged>>)
OracleRetiredPair == <<
    [OracleRoot EXCEPT !.deposed = OpaqueDeposedKey],
    [OracleRoot EXCEPT !.deposed = MultibyteDeposedKey]
>>
OracleDeposedAndCurrent == PresentOutput(OracleRetiredPair \o <<OracleRoot>>)
OracleOnlyDeposedAtManagedAddress == PresentOutput(OracleRetiredPair \o <<OracleKeyedManaged>>)
CurrentAt(output, address) ==
    {output.resources[n] : n \in {i \in 1..Len(output.resources) :
        output.resources[i].address = address /\ output.resources[i].deposed = <<>>}}
ConsumerReturn(result, output) == [reason |-> result.reason, output |-> output]
ObservableReturn ==
    IF phase = Ready /\ attempts > 0 THEN <<ConsumerReturn(parseResult, published)>> ELSE <<>>

Init ==
    /\ request = NoRequest
    /\ parseResult = NoParseResult
    /\ published = NoOutput
    /\ history = <<>>
    /\ attempts = 0
    /\ phase = Ready
BeginParse(input) ==
    /\ phase = Ready
    /\ attempts < MaxAttempts
    /\ input \in Inputs
    /\ request' = input
    /\ parseResult' = Parser(input)
    /\ phase' = Waiting
    /\ published' = NoOutput
    /\ UNCHANGED <<history, attempts>>
CallerPublish ==
    /\ phase = Waiting
    /\ parseResult.ok
    /\ published' = CallerOutput(parseResult)
    /\ history' = Append(history,
        [input |-> request, parseResult |-> parseResult,
         output |-> CallerOutput(parseResult)])
    /\ attempts' = attempts + 1
    /\ phase' = Ready
    /\ UNCHANGED <<request, parseResult>>
CallerRecover ==
    /\ phase = Waiting
    /\ ~parseResult.ok
    /\ published' = NoOutput
    /\ history' = Append(history,
        [input |-> request, parseResult |-> parseResult, output |-> NoOutput])
    /\ attempts' = attempts + 1
    /\ phase' = Ready
    /\ UNCHANGED <<request, parseResult>>
Finish ==
    /\ phase = Ready
    /\ attempts = MaxAttempts
    /\ UNCHANGED vars
NextInputs == IF attempts = 1 /\ request = ManagedInput THEN Inputs ELSE BaseInputs
Next ==
    (\E input \in NextInputs : BeginParse(input)) \/ CallerPublish \/ CallerRecover \/ Finish
Spec == Init /\ [][Next]_vars

ObservableStep ==
    IF phase' = Waiting
    THEN /\ ObservableReturn' = <<>>
         /\ UNCHANGED <<history, attempts>>
    ELSE IF phase = Waiting
         THEN /\ attempts' = attempts + 1
              /\ Len(history') = Len(history) + 1
              /\ \A n \in 1..Len(history) : history'[n] = history[n]
              /\ history'[Len(history')].input = request
              /\ ObservableReturn' = <<ConsumerReturn(parseResult, CallerOutput(parseResult))>>
         ELSE UNCHANGED <<history, attempts, ObservableReturn>>
CompletedCallsObservable == [][ObservableStep]_vars

TypeOK ==
    /\ request \in Inputs \cup {NoRequest}
    /\ parseResult \in ParseResults
    /\ published \in Outputs
    /\ Len(history) \in 0..MaxAttempts
    /\ \A n \in 1..Len(history) : history[n] \in Events
    /\ attempts \in 0..MaxAttempts
    /\ phase \in {Ready, Waiting}
HistoryMatchesAttempts == Len(history) = attempts
HistoryMatchesParser ==
    \A n \in 1..Len(history) :
        /\ history[n].parseResult = Parser(history[n].input)
        /\ history[n].output = CallerOutput(history[n].parseResult)
LatestMatchesHistory ==
    IF phase = Waiting \/ attempts = 0
    THEN /\ ObservableReturn = <<>>
         /\ published = NoOutput
    ELSE LET latest == history[Len(history)]
         IN ObservableReturn = <<ConsumerReturn(latest.parseResult, latest.output)>>
RequestMatchesHistory ==
    /\ (phase = Waiting => request \in Inputs)
    /\ (phase = Ready /\ attempts = 0 => request = NoRequest)
    /\ (phase = Ready /\ attempts > 0 => request = history[Len(history)].input)
ParseResultMatchesRequest ==
    IF phase = Waiting
    THEN parseResult = Parser(request)
    ELSE IF attempts = 0
         THEN parseResult = NoParseResult
         ELSE parseResult = history[Len(history)].parseResult
ProjectionMatchesOracle ==
    \A n \in 1..Len(history) :
        IF history[n].input = ManagedInput
        THEN history[n].output = OracleManagedOutput
        ELSE IF history[n].input = DataInput
             THEN history[n].output = OracleDataOutput
             ELSE TRUE
AcceptedExact ==
    \A n \in 1..Len(history) :
        history[n].input = ManagedInput =>
            /\ history[n].parseResult.ok
            /\ history[n].parseResult.resources = ProjectResources(ManagedInput)
            /\ history[n].output = OracleManagedOutput
RepeatExact ==
    \A n \in 1..(Len(history) - 1) :
        history[n].input = ManagedInput /\ history[n + 1].input = ManagedInput =>
            /\ history[n].output = OracleManagedOutput
            /\ history[n + 1].output = OracleManagedOutput
            /\ history[n].output = history[n + 1].output
DataDistinct ==
    \A n \in 1..Len(history) :
        history[n].input = DataInput =>
            /\ history[n].parseResult.resources = ProjectResources(DataInput)
            /\ history[n].output = OracleDataOutput
            /\ history[n].output.resources[3].mode = "data"
            /\ history[n].output.resources[1].mode = "managed"
            /\ history[n].output.resources[2].mode = "managed"
WriterKeysRejected ==
    \A n \in 1..Len(history) :
        history[n].input \in {WriterKeyInput, EscapedWriterKeyInput} =>
            /\ history[n].parseResult = WriterKeyResult
            /\ history[n].output = NoOutput
IndexedJoinExact ==
    \A n \in 1..Len(history) :
        history[n].input = IndexedJoinInput =>
            /\ history[n].parseResult.ok
            /\ history[n].output = IndexedJoinOutput
AddressJoinMismatchRejected ==
    \A n \in 1..Len(history) :
        history[n].input \in {IndexedJoinMismatchInput, CrossTypeJoinMismatchInput} =>
            /\ history[n].parseResult = AddressJoinResult
            /\ history[n].output = NoOutput
AcceptedEvent(event, output) ==
    /\ event.parseResult = ParsedResult(output.resources)
    /\ event.output = output
RootModuleExact ==
    \A n \in 1..Len(history) :
        history[n].input \in RootModuleInputs => AcceptedEvent(history[n], OracleManagedOutput)
DependencySelectorsScoped ==
    \A n \in 1..Len(history) :
        LET event == history[n]
        IN /\ (event.input = DependencySelectorsInput => AcceptedEvent(event, OracleDependencyOutput))
           /\ (event.input \in InvalidDependencyInputs =>
                /\ event.parseResult = DependencyResult
                /\ event.output = NoOutput)
DeposedInstancesExact ==
    \A n \in 1..Len(history) :
        LET event == history[n]
        IN /\ (event.input = DeposedAndCurrentInput =>
                /\ AcceptedEvent(event, OracleDeposedAndCurrent)
                /\ CurrentAt(event.output, OracleRoot.address) = {OracleRoot})
           /\ (event.input = OnlyDeposedAtManagedAddressInput =>
                /\ AcceptedEvent(event, OracleOnlyDeposedAtManagedAddress)
                /\ CurrentAt(event.output, OracleRoot.address) = {}
                /\ CurrentAt(event.output, OracleKeyedManaged.address) = {OracleKeyedManaged})
InvalidDeposedRejected ==
    \A n \in 1..Len(history) :
        LET event == history[n]
        IN /\ (event.input = WrongShapeDeposedInput =>
                /\ event.parseResult = DeposedShapeResult
                /\ event.output = NoOutput)
           /\ (event.input \in WrongWidthDeposedInputs \cup DuplicateIdentityInputs =>
                /\ event.parseResult = IdentityResult
                /\ event.output = NoOutput)
SensitiveIdsSuppressed ==
    \A n \in 1..Len(history) :
        history[n].input = SensitiveAttributesInput => AcceptedEvent(history[n], OracleSensitiveOutput)
ProviderIdsExact ==
    \A n \in 1..Len(history) :
        LET event == history[n]
        IN /\ (event.input = ModernAttributesInput => AcceptedEvent(event, OracleModernOutput))
           /\ (event.input = LegacyAttributesInput => AcceptedEvent(event, OracleLegacyOutput))
           /\ (event.input = UnusableModernIdsInput => AcceptedEvent(event, OracleUnusableModernIdsOutput))
DirectIdConflictsRejected ==
    \A n \in 1..Len(history) :
        history[n].input \in DirectIdConflictInputs =>
            /\ history[n].parseResult = IdentityResult
            /\ history[n].output = NoOutput
InvalidFlatAttributesRejected ==
    \A n \in 1..Len(history) :
        history[n].input \in {InvalidFlatContainerInput, InvalidFlatEntriesInput, InvalidFlatIdInput} =>
            /\ history[n].parseResult = AttributesResult
            /\ history[n].output = NoOutput
InvalidDirectIdRejected ==
    \A n \in 1..Len(history) :
        /\ (history[n].input \in {InvalidExplicitIdInput, InvalidSensitiveExplicitIdInput} =>
            /\ history[n].parseResult = IdentityResult
            /\ history[n].output = NoOutput)
        /\ (history[n].input = MalformedSensitiveExplicitIdInput =>
            /\ history[n].parseResult = MalformedDirectIdResult
            /\ history[n].output = NoOutput)
InvalidSensitiveContainerRejected ==
    \A n \in 1..Len(history) :
        history[n].input = InvalidAttributesSensitiveInput =>
            /\ history[n].parseResult = AttributesResult
            /\ history[n].output = NoOutput
InvalidSensitiveMetadataRejected ==
    \A n \in 1..Len(history) :
        history[n].input = InvalidSensitiveMetadataInput =>
            /\ history[n].parseResult = SensitiveMetadataResult
            /\ history[n].output = NoOutput
NoPartialReject ==
    /\ (~parseResult.ok => parseResult.resources = <<>>)
    /\ \A n \in 1..Len(history) :
        ~history[n].parseResult.ok =>
            /\ history[n].parseResult.resources = <<>>
            /\ history[n].output = NoOutput
RejectedClearsPublication ==
    ~parseResult.ok =>
        /\ published = NoOutput
        /\ ObservableReturn = (IF phase = Ready /\ attempts > 0
                                THEN <<ConsumerReturn(parseResult, NoOutput)>> ELSE <<>>)
DistinctRejectionReasons ==
    \A n \in 1..Len(history) :
        /\ (history[n].input = MalformedInput =>
            history[n].parseResult.reason = "malformed")
        /\ (history[n].input = BadVersionInput =>
            history[n].parseResult.reason = "version")
        /\ (history[n].input \in {WriterKeyInput, EscapedWriterKeyInput} =>
            history[n].parseResult.reason = "writer-key")
        /\ (history[n].input \in {IndexedJoinMismatchInput, CrossTypeJoinMismatchInput} =>
            history[n].parseResult.reason = "address-join")
        /\ (history[n].input \in {InvalidExplicitIdInput, InvalidSensitiveExplicitIdInput} =>
            history[n].parseResult.reason = "identity")
        /\ (history[n].input = MalformedSensitiveExplicitIdInput =>
            history[n].parseResult.reason = "direct-id-shape")
        /\ (history[n].input = InvalidAttributesSensitiveInput =>
            history[n].parseResult.reason = "attributes")
        /\ (history[n].input = InvalidSensitiveMetadataInput =>
            history[n].parseResult.reason = "sensitive-metadata")
HappyWitness ==
    /\ Len(history) >= 2
    /\ history[1].input = ManagedInput
    /\ history[2].input = ManagedInput
    /\ history[1].output = OracleManagedOutput
    /\ history[2].output = OracleManagedOutput
    /\ ObservableReturn = <<ConsumerReturn(ParsedResult(OracleManagedOutput.resources), OracleManagedOutput)>>
EdgeWitness ==
    /\ Len(history) >= 2
    /\ \E n \in 1..(Len(history) - 1) :
        /\ history[n].input = ManagedInput
        /\ history[n].output = OracleManagedOutput
    /\ history[Len(history)].input = DataInput
    /\ history[Len(history)].output = OracleDataOutput
    /\ ObservableReturn = <<ConsumerReturn(ParsedResult(OracleDataOutput.resources), OracleDataOutput)>>
AfterManaged(input, result, output) ==
    /\ Len(history) = 2
    /\ phase = Ready
    /\ history[1].input = ManagedInput
    /\ history[1].output = OracleManagedOutput
    /\ history[2].input = input
    /\ history[2].parseResult = result
    /\ history[2].output = output
    /\ ObservableReturn = <<ConsumerReturn(result, output)>>
MalformedWitness == AfterManaged(MalformedInput, MalformedResult, NoOutput)
VersionWitness == AfterManaged(BadVersionInput, VersionResult, NoOutput)
WriterKeyWitness == AfterManaged(WriterKeyInput, WriterKeyResult, NoOutput)
EscapedWriterKeyWitness == AfterManaged(EscapedWriterKeyInput, WriterKeyResult, NoOutput)
IndexedJoinWitness == AfterManaged(IndexedJoinInput, ParsedResult(IndexedJoinOutput.resources), IndexedJoinOutput)
IndexedJoinMismatchWitness == AfterManaged(IndexedJoinMismatchInput, AddressJoinResult, NoOutput)
CrossTypeJoinMismatchWitness == AfterManaged(CrossTypeJoinMismatchInput, AddressJoinResult, NoOutput)
PublishedAfterManaged(input, output) == AfterManaged(input, ParsedResult(output.resources), output)
RejectedDependencyAfterManaged(input) == AfterManaged(input, DependencyResult, NoOutput)
DependencySelectorsWitness == PublishedAfterManaged(DependencySelectorsInput, OracleDependencyOutput)
DeposedOnlyWitness ==
    /\ PublishedAfterManaged(OnlyDeposedAtManagedAddressInput, OracleOnlyDeposedAtManagedAddress)
    /\ CurrentAt(published, OracleRoot.address) = {}
    /\ CurrentAt(published, OracleKeyedManaged.address) = {OracleKeyedManaged}
SensitiveIdWitness == PublishedAfterManaged(SensitiveAttributesInput, OracleSensitiveOutput)
ModernAttributesWitness == PublishedAfterManaged(ModernAttributesInput, OracleModernOutput)
LegacyAttributesWitness == PublishedAfterManaged(LegacyAttributesInput, OracleLegacyOutput)
UnusableModernIdsWitness == PublishedAfterManaged(UnusableModernIdsInput, OracleUnusableModernIdsOutput)
DirectIdConflictWitness == AfterManaged(DirectIdConflictInput, IdentityResult, NoOutput)
LegacyIdConflictWitness == AfterManaged(LegacyIdConflictInput, IdentityResult, NoOutput)
SensitiveDirectIdConflictWitness == AfterManaged(SensitiveDirectIdConflictInput, IdentityResult, NoOutput)
SensitiveLegacyIdConflictWitness == AfterManaged(SensitiveLegacyIdConflictInput, IdentityResult, NoOutput)
InvalidFlatContainerWitness == AfterManaged(InvalidFlatContainerInput, AttributesResult, NoOutput)
InvalidFlatEntriesWitness == AfterManaged(InvalidFlatEntriesInput, AttributesResult, NoOutput)
InvalidFlatIdWitness == AfterManaged(InvalidFlatIdInput, AttributesResult, NoOutput)
InvalidDirectIdWitness == AfterManaged(InvalidExplicitIdInput, IdentityResult, NoOutput)
InvalidSensitiveContainerWitness == AfterManaged(InvalidAttributesSensitiveInput, AttributesResult, NoOutput)
InvalidSensitiveMetadataWitness == AfterManaged(InvalidSensitiveMetadataInput, SensitiveMetadataResult, NoOutput)
InvalidSensitiveDirectIdWitness == AfterManaged(InvalidSensitiveExplicitIdInput, IdentityResult, NoOutput)
MalformedSensitiveDirectIdWitness ==
    AfterManaged(MalformedSensitiveExplicitIdInput, MalformedDirectIdResult, NoOutput)
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~MalformedWitness
NotReachedVersion == ~VersionWitness
NotReachedEdge == ~EdgeWitness
NotReachedWriterKey == ~WriterKeyWitness
NotReachedEscapedWriterKey == ~EscapedWriterKeyWitness
NotReachedIndexedJoin == ~IndexedJoinWitness
NotReachedIndexedJoinMismatch == ~IndexedJoinMismatchWitness
NotReachedCrossTypeJoinMismatch == ~CrossTypeJoinMismatchWitness
NotReachedDependencySelectors == ~DependencySelectorsWitness
NotReachedConfigResourceSelector == ~RejectedDependencyAfterManaged(ConfigResourceSelectorInput)
NotReachedConfigModuleOverflow == ~RejectedDependencyAfterManaged(ConfigModuleOverflowInput)
NotReachedInstanceModuleOverflow == ~RejectedDependencyAfterManaged(InstanceModuleOverflowInput)
NotReachedInstanceResourceOverflow == ~RejectedDependencyAfterManaged(InstanceResourceOverflowInput)
NotReachedDeposedOnly == ~DeposedOnlyWitness
NotReachedSensitiveId == ~SensitiveIdWitness
NotReachedModernAttributes == ~ModernAttributesWitness
NotReachedLegacyAttributes == ~LegacyAttributesWitness
NotReachedUnusableModernIds == ~UnusableModernIdsWitness
NotReachedDirectIdConflict == ~DirectIdConflictWitness
NotReachedLegacyIdConflict == ~LegacyIdConflictWitness
NotReachedSensitiveDirectIdConflict == ~SensitiveDirectIdConflictWitness
NotReachedSensitiveLegacyIdConflict == ~SensitiveLegacyIdConflictWitness
NotReachedInvalidFlatContainer == ~InvalidFlatContainerWitness
NotReachedInvalidFlatEntries == ~InvalidFlatEntriesWitness
NotReachedInvalidFlatId == ~InvalidFlatIdWitness
NotReachedInvalidDirectId == ~InvalidDirectIdWitness
NotReachedInvalidSensitiveContainer == ~InvalidSensitiveContainerWitness
NotReachedInvalidSensitiveMetadata == ~InvalidSensitiveMetadataWitness
NotReachedInvalidSensitiveDirectId == ~InvalidSensitiveDirectIdWitness
NotReachedMalformedSensitiveDirectId == ~MalformedSensitiveDirectIdWitness
====
