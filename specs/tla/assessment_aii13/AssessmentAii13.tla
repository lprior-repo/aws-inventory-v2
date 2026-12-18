------------------------- MODULE AssessmentAii13 -------------------------
EXTENDS Naturals, Sequences, FiniteSets

VARIABLES history, published, format, pending
vars == <<history, published, format, pending>>

Formats == {"CloudFormation", "Cdk", "Terraform", "OpenTofu", "Pulumi"}
CloudFormationFamily(fmt) == fmt \in {"CloudFormation", "Cdk"}
HclFamily(fmt) == fmt \in {"Terraform", "OpenTofu"}
SharedAttempts == 18
HclEmptyStateAttempt == SharedAttempts + 7
TransformReplayStart(fmt) == IF fmt = "Cdk" THEN 22 ELSE 19
TransformReplayEnd(fmt) == TransformReplayStart(fmt) + 6
PulumiEnvelopeReplay == SharedAttempts + 5
NumericByteReplayStart(fmt) == IF fmt = "Pulumi" THEN PulumiEnvelopeReplay + 1 ELSE TransformReplayEnd(fmt) + 1
ExpandingNumericReplayStart(fmt) == NumericByteReplayStart(fmt) + 7
NumericByteReplayEnd(fmt) == ExpandingNumericReplayStart(fmt) + 3
PlaintextReplayStart == NumericByteReplayEnd("Pulumi") + 1
PlaintextQuotaReplayStart == PlaintextReplayStart + 8
PlaintextReplayEnd == PlaintextQuotaReplayStart + 4
PlaintextQuotaBelow(n) == n \in (PlaintextQuotaReplayStart + 2)..(PlaintextQuotaReplayStart + 3)
PlaintextQuotaDeepFirst(n) == n \in {PlaintextQuotaReplayStart,
                                      PlaintextQuotaReplayStart + 2,
                                      PlaintextQuotaReplayStart + 4}
PlaintextQuotaScenarioCall(n, fmt) == fmt = "Pulumi" /\ n \in (PlaintextQuotaReplayStart + 2)..PlaintextReplayEnd
PlaintextQuotaOrderFailure == PlaintextQuotaReplayStart + 3
PlaintextQuotaOrderRetry == PlaintextReplayEnd
PlaintextQuotaOrderFailureCall(n, fmt) == fmt = "Pulumi" /\ n = PlaintextQuotaOrderFailure
PlaintextQuotaOrderRetryCall(n, fmt) == fmt = "Pulumi" /\ n = PlaintextQuotaOrderRetry
Attempts(fmt) == CASE HclFamily(fmt) -> HclEmptyStateAttempt
                   [] fmt = "Pulumi" -> PlaintextReplayEnd
                   [] OTHER -> NumericByteReplayEnd(fmt)
CdkAliasCall(n, fmt) == fmt = "Cdk" /\ n \in 19..21
PulumiEnvelopeCall(n, fmt) == fmt = "Pulumi" /\ n \in 19..PulumiEnvelopeReplay
TransformReplayCall(n, fmt) == CloudFormationFamily(fmt) /\ n \in TransformReplayStart(fmt)..TransformReplayEnd(fmt)
NumericByteReplayCall(n, fmt) == ~HclFamily(fmt) /\ n \in NumericByteReplayStart(fmt)..NumericByteReplayEnd(fmt)
PlaintextReplayCall(n, fmt) == fmt = "Pulumi" /\ n \in PlaintextReplayStart..PlaintextReplayEnd
RootTransformCall(n, fmt) == CloudFormationFamily(fmt) /\ n = TransformReplayStart(fmt) + 3
HclEvidenceCall(n, fmt) == HclFamily(fmt) /\ (n \in 19..22 \/ n = HclEmptyStateAttempt)
HclLateStateCall(n, fmt) == HclFamily(fmt) /\ n \in 13..15
HclStateCall(n, fmt) == HclLateStateCall(n, fmt)
    \/ (HclFamily(fmt) /\ n \in {16, 17, 21, 23, HclEmptyStateAttempt})
MaxDepth == 8
MaxInputNodes == 4096
MaxCdkValueNodes == 65536
MaxConfigBytes == 16 * 1024
SmallInputNodes == 32
ArtifactId == "declaration-1"

SettingPath == "Settings.Enabled"
SettingAlias == " Settings . Enabled "
ExtraPath == "Settings.Extra"
ExtraAlias == " Settings . Extra "
ZeroPath == "Settings.Zero"
NullPath == "Settings.Null"
SensitiveNullPath == "Settings.SensitiveNull"
OtherPath == "Settings.Other"
InvalidPath == "Settings..Extra"
CdkPayloadPath == "Payload"
ArnPath == "arn"
ProviderIdPath == "id"
NumberPath == "number"
NumberPathBytes == 6
PadPath == "pad"
PadPathBytes == 3
LookupPaths == {SettingPath, SettingAlias, ExtraPath, ExtraAlias,
                ZeroPath, NullPath, SensitiveNullPath, OtherPath, InvalidPath,
                CdkPayloadPath, ArnPath, ProviderIdPath, NumberPath, PadPath}

CanonicalPath(path) ==
    CASE path \in {SettingPath, SettingAlias} -> <<"Settings", "Enabled">>
      [] path \in {ExtraPath, ExtraAlias} -> <<"Settings", "Extra">>
      [] path = ZeroPath -> <<"Settings", "Zero">>
      [] path = NullPath -> <<"Settings", "Null">>
      [] path = SensitiveNullPath -> <<"Settings", "SensitiveNull">>
      [] path = OtherPath -> <<"Settings", "Other">>
      [] path = CdkPayloadPath -> <<"Payload">>
      [] path = ArnPath -> <<"arn">>
      [] path = ProviderIdPath -> <<"id">>
      [] path = NumberPath -> <<"number">>
      [] path = PadPath -> <<"pad">>
      [] OTHER -> <<>>

RawResourceType(fmt) ==
    CASE CloudFormationFamily(fmt) -> "AWS::IAM::Policy"
      [] HclFamily(fmt) -> "aws_iam_policy"
      [] OTHER -> "aws:iam/policy:Policy"

PaddedResourceType(fmt) ==
    CASE CloudFormationFamily(fmt) -> " AWS::IAM::Policy "
      [] HclFamily(fmt) -> " aws_iam_policy "
      [] OTHER -> " aws:iam/policy:Policy "

NormalizeResourceType(raw) ==
    CASE raw \in {"AWS::IAM::Policy", " AWS::IAM::Policy "} -> "AWS::IAM::Policy"
      [] raw = "AWS::S3::Bucket" -> raw
      [] raw \in {"aws_iam_policy", " aws_iam_policy "} -> "aws_iam_policy"
      [] raw = "aws_s3_bucket" -> raw
      [] raw \in {"aws:iam/policy:Policy", " aws:iam/policy:Policy "} -> "aws:iam/policy:Policy"
      [] OTHER -> ""

NormalizeSourceResourceType(raw, source) ==
    CASE CloudFormationFamily(source) /\ raw \in {"AWS::IAM::Policy", "AWS::S3::Bucket"} -> raw
      [] HclFamily(source) /\ raw \in {"aws_iam_policy", "aws_s3_bucket"} -> raw
      [] source = "Pulumi" /\ raw = "aws:iam/policy:Policy" -> "aws:iam/policy:Policy"
      [] OTHER -> ""

DynamicReferenceText == "{{resolve:ssm:/app/bucket}}"
PulumiComputedMarker == "04da6b54-80e4-46f7-96ec-b56ff0331ba9"
PulumiSignatureKey == "4dabf18193072939515e22adb298388d"
PulumiOutputTag == "d0e6a833031e9bbcd3f4e8bde6ca49a4"
PulumiSecretTag == "1b47061264138c4ac30d75fd1eb44270"
PulumiDependency == "urn:pulumi:stack::project::aws:iam/policy:Policy::policy"
MalformedReferenceText == "{{resolve:ssm:/app:bad}}"
IamMarkerText == "arn:aws:s3:::bucket/home/${aws:username}/*"
HclExpressionText == "arn:aws:s3:::bucket/home/${var.username}/*"

Literal(text) == [kind |-> "literal", text |-> text]
BooleanInput(value) == [kind |-> "boolean", value |-> value]
Numeric(lexeme, bytes) == [kind |-> "number", lexeme |-> lexeme, bytes |-> bytes]
UnsupportedNumber(bytes) == [kind |-> "unsupported-number", bytes |-> bytes]
PaddedZeroInput(exponentDigits) == Numeric("zero-with-padded-exponent", 2 + exponentDigits)
PaddedZeroExactExponentDigits == MaxConfigBytes - NumberPathBytes - 2
ExactHalfInput == Numeric("0.5", 3)
PrecisionLossInput == Numeric("0.1", 3)
ZeroInput == Numeric("0.0", 3)
NullInput == [kind |-> "null"]
SensitiveInput == [kind |-> "sensitive"]
SensitivePayload(value) == [kind |-> "sensitive-payload", value |-> value]
IntrinsicInput == [kind |-> "intrinsic"]
DiscardedDepthInput == [kind |-> "discarded-depth"]
ArrayInput(depth, leaves) == [kind |-> "array", depth |-> depth, leaves |-> leaves]
ObjectInput(fields) == [kind |-> "object", fields |-> fields]
CdkPayloadInput(nulls, enabled) == [kind |-> "cdk-payload", nulls |-> nulls, enabled |-> enabled]

PulumiEnvelope(tag, fields) ==
    [kind |-> "pulumi-envelope",
     fields |-> [key \in DOMAIN fields \cup {PulumiSignatureKey} |->
         IF key = PulumiSignatureKey THEN Literal(tag) ELSE fields[key]]]

PulumiDependenciesWellFormed(fields) ==
    IF "dependencies" \notin DOMAIN fields THEN TRUE
    ELSE LET dependencies == fields.dependencies
         IN IF dependencies.kind = "array" THEN
                \A i \in DOMAIN dependencies.leaves : dependencies.leaves[i].kind = "literal"
            ELSE FALSE

PulumiDependencyList == ArrayInput(1, <<Literal(PulumiDependency)>>)

ScalarInput == Literal("Enabled")
AdverseInput(fmt) == CASE fmt = "Pulumi" -> Literal(PulumiComputedMarker)
                      [] HclFamily(fmt) -> IntrinsicInput
                      [] OTHER -> PrecisionLossInput
CloudFormationUnsupportedInput == ObjectInput(
    [key \in {"Fn::Join"} |-> ArrayInput(1, <<Literal("unsupported")>>)])
UnsupportedInput(fmt) == CASE CloudFormationFamily(fmt) -> CloudFormationUnsupportedInput
                          [] HclFamily(fmt) -> IntrinsicInput
                          [] fmt = "Pulumi" -> Literal(PulumiComputedMarker)
                          [] OTHER -> IntrinsicInput
PartialAggregateInput(fmt) == ArrayInput(1,
    <<ScalarInput, BooleanInput(TRUE), ZeroInput, NullInput, UnsupportedInput(fmt)>>)
MalformedAfterScalarInput == ObjectInput(
    [accepted |-> ScalarInput, malformed |-> Literal(MalformedReferenceText)])
NestedKnownInput == ArrayInput(7, <<ScalarInput>>)
SettingAliasBytes == 20
SizedText(bytes) == [kind |-> "sized-text", bytes |-> bytes]
DeepText(bytes) == ArrayInput(8, <<SizedText(bytes)>>)

SettingInput(n, fmt) ==
    CASE n \in {1, 2, 4} -> ExactHalfInput
      [] n = 3 -> AdverseInput(fmt)
      [] n = 5 -> Literal(IF HclFamily(fmt) THEN HclExpressionText ELSE IamMarkerText)
      [] n = 6 -> NestedKnownInput
      [] n \in {7, 23} -> DeepText(MaxConfigBytes - SettingAliasBytes)
      [] n \in {16, 24} -> DeepText(MaxConfigBytes - SettingAliasBytes + 1)
      [] n = 8 -> IF CloudFormationFamily(fmt) THEN IntrinsicInput ELSE SensitiveInput
      [] n = 9 -> MalformedAfterScalarInput
      [] n \in {10, 11, 12} -> ScalarInput
      [] n = 13 -> Literal("RecoveredBeforeMalformedRow")
      [] n = 14 -> Literal("ValidPrefixBeforeMalformedRow")
      [] n = 15 -> Literal("RecoveredAfterMalformedRow")
      [] OTHER -> Literal("Recovered")

Entry(path, value) == [path |-> path, value |-> value]

HclBucketAddress == "aws_s3_bucket.bucket[0]"
HclBucketProviderId == "bucket-1"
HclBucketArn == "arn:aws:s3:::bucket-1"
DeclaredBucketSetting == "DeclaredBucketSetting"
HclEvidenceEntries(n) ==
    CASE n = 21 -> <<Entry(SettingAlias, Literal("ProviderStateValue")),
                     Entry(ArnPath, Literal(HclBucketArn)), Entry(NullPath, NullInput),
                     Entry(ProviderIdPath, Literal(HclBucketProviderId))>>
      [] n = HclEmptyStateAttempt -> <<>>
      [] OTHER -> <<Entry(SettingAlias, Literal(DeclaredBucketSetting)), Entry(NullPath, NullInput)>>

PlaintextText(root, suffix) == [kind |-> "plaintext-text", root |-> root, suffix |-> suffix]
Plaintext(root) == PlaintextText(root, "")
MalformedPlaintext == [kind |-> "plaintext-text", suffix |-> "not-json"]
PlaintextObject(members) == [kind |-> "plaintext-object", members |-> members]
PulumiSecret(fields) == PulumiEnvelope(PulumiSecretTag, fields)
PulumiOutput(fields) == PulumiEnvelope(PulumiOutputTag, fields)
Checkpoint(text) == PulumiSecret([plaintext |-> text])
PulumiPlaintextNull == Plaintext(NullInput)
PulumiPlaintextString == Plaintext(Literal("SecretPayload"))
PulumiPlaintextNested == Plaintext(Checkpoint(PulumiPlaintextString))
PulumiCiphertext == Literal("opaque")

PulumiEnvelopeEntries(n) ==
    LET output == CASE n \in {19, 23} -> [value |-> BooleanInput(TRUE), dependencies |-> PulumiDependencyList]
                    [] n = 20 -> [value |-> BooleanInput(TRUE),
                                  dependencies |-> ArrayInput(1, <<BooleanInput(FALSE)>>)]
                    [] n = 21 -> [value |-> BooleanInput(FALSE), dependencies |-> PulumiDependencyList,
                                  known |-> BooleanInput(TRUE), secret |-> BooleanInput(FALSE)]
                    [] n = 22 -> [value |-> NullInput]
        secretNull == PulumiSecret([plaintext |-> PulumiPlaintextNull])
        extra == CASE n \in {19, 21, 23} -> PulumiSecret([plaintext |-> PulumiPlaintextString])
                   [] n = 20 -> PulumiSecret([ciphertext |-> PulumiCiphertext, value |-> NullInput])
                   [] n = 22 -> PulumiOutput([key \in {} |-> key])
        entries == <<Entry(SettingAlias, PulumiOutput(output)), Entry(ExtraPath, extra)>>
    IN CASE n = 20 -> entries \o <<
               Entry(NullPath, PulumiSecret([ciphertext |-> PulumiCiphertext])),
               Entry(SensitiveNullPath, PulumiSecret([plaintext |-> PulumiPlaintextNull,
                                                     ciphertext |-> PulumiCiphertext])),
               Entry(ZeroPath, PulumiSecret([value |-> NullInput])),
               Entry(ArnPath, Checkpoint(MalformedPlaintext)),
               Entry(ProviderIdPath, PulumiOutput([plaintext |-> PulumiPlaintextNull])),
               Entry(CdkPayloadPath, PulumiSecret([plaintext |-> PulumiPlaintextNull, value |-> NullInput]))>>
         [] n = 22 -> entries \o <<
               Entry(NullPath, PulumiEnvelope(PulumiSignatureKey, [value |-> NullInput])),
               Entry(SensitiveNullPath, PulumiOutput([value |-> secretNull, secret |-> BooleanInput(TRUE)])),
               Entry(ZeroPath, Checkpoint(NullInput)),
               Entry(ProviderIdPath, [secretNull EXCEPT !.fields[PulumiSignatureKey] = BooleanInput(TRUE)]),
               Entry(CdkPayloadPath, Checkpoint(Plaintext(PulumiOutput([value |-> NullInput])))),
               Entry(ArnPath, Checkpoint(Plaintext(PulumiOutput([value |-> NullInput,
                                                                  known |-> BooleanInput(FALSE)]))))>>
         [] OTHER -> entries \o <<Entry(SensitiveNullPath, secretNull),
               Entry(CdkPayloadPath, PulumiSecret([plaintext |-> PulumiPlaintextNested]))>>

NumericByteEntries(n, fmt) ==
    LET offset == n - NumericByteReplayStart(fmt)
        expansion == ExpandingNumericReplayStart(fmt)
        exactBytes == MaxConfigBytes - NumberPathBytes
    IN IF n >= expansion THEN
           LET token == Numeric(IF n = expansion THEN "1e1" ELSE "1e2", 3)
               padBytes == exactBytes - PadPathBytes - token.bytes + (IF n = expansion + 2 THEN 1 ELSE 0)
           IN <<Entry(NumberPath, token), Entry(PadPath, SizedText(padBytes))>>
       ELSE LET value == CASE offset \in {1, 2} -> UnsupportedNumber(exactBytes + offset - 1)
                            [] offset \in {4, 5, 6} -> PaddedZeroInput(PaddedZeroExactExponentDigits + (IF offset = 5 THEN 1 ELSE 0))
                            [] OTHER -> Numeric("1", 1)
            IN <<Entry(NumberPath, value)>>

PlaintextQuotaText(deepFirst) ==
    LET zero == Numeric("0", 1)
        deep == Entry("deep", ArrayInput(MaxDepth - 2, <<zero>>))
        flat == Entry("flat", zero)
    IN Plaintext(PlaintextObject(IF deepFirst THEN <<deep, flat>> ELSE <<flat, deep>>))

PlaintextReplayEntries(n) ==
    LET zero == Numeric("0", 1)
        unsupported == Entry("a", UnsupportedNumber(5))
        deep == Entry("b", Checkpoint(Plaintext(ArrayInput(5, <<zero>>))))
        offset == n - PlaintextReplayStart
        text == CASE n >= PlaintextQuotaReplayStart ->
                        PlaintextQuotaText(PlaintextQuotaDeepFirst(n))
                   [] offset = 1 -> PlaintextText(zero, ":0")
                   [] offset = 3 -> Plaintext(ArrayInput(1, <<zero>>))
                   [] offset = 5 -> Plaintext(PlaintextObject(<<unsupported, deep>>))
                   [] offset = 6 -> Plaintext(PlaintextObject(<<deep, unsupported>>))
                   [] offset = 7 -> Plaintext(PlaintextObject(<<deep>>))
                   [] OTHER -> Plaintext(zero)
        entries == <<Entry(SettingAlias, BooleanInput(TRUE)), Entry(ExtraPath, Checkpoint(text))>>
    IN IF offset = 7 THEN Append(entries, Entry(ZeroPath, Checkpoint(Plaintext(unsupported.value))))
       ELSE entries

Entries(n, fmt) ==
    IF PulumiEnvelopeCall(n, fmt) THEN PulumiEnvelopeEntries(n)
    ELSE IF PlaintextReplayCall(n, fmt) THEN PlaintextReplayEntries(n)
    ELSE IF HclEvidenceCall(n, fmt) THEN HclEvidenceEntries(n)
    ELSE IF NumericByteReplayCall(n, fmt) THEN NumericByteEntries(n, fmt)
    ELSE LET setting == Entry(SettingAlias, SettingInput(n, fmt))
             numericContext == <<setting, Entry(ZeroPath, ZeroInput), Entry(NullPath, NullInput)>>
         IN CASE n \in 1..4 -> IF n = 3 THEN Append(numericContext, Entry(ExtraPath, PartialAggregateInput(fmt)))
                                         ELSE numericContext
              [] n = 5 -> <<setting, Entry(ExtraPath, Literal(DynamicReferenceText))>>
              [] n = 11 -> <<setting, Entry(InvalidPath, ScalarInput)>>
              [] n = 12 -> <<setting, Entry(SettingPath, Literal("Duplicate"))>>
              [] OTHER -> <<setting>>

RowId(fmt, row) ==
    CASE fmt = "CloudFormation" -> IF row = 1 THEN "First" ELSE "Second"
      [] fmt = "Cdk" -> IF row = 1 THEN "Stack/First" ELSE "Stack/Second"
      [] HclFamily(fmt) -> IF row = 1 THEN "aws_iam_policy.policy[0]" ELSE "aws_iam_policy.policy[1]"
      [] OTHER -> IF row = 1 THEN "urn:pulumi:stack::project::aws:iam/policy:Policy::policy"
                  ELSE "urn:pulumi:stack::project::aws:iam/policy:Policy::companion"

TemplateRow(id, resourceType, properties) ==
    [declarationId |-> id, Type |-> resourceType, Properties |-> properties]

Declaration(fmt, id, resourceType, entries) ==
    CASE CloudFormationFamily(fmt) -> TemplateRow(id, resourceType, [entries |-> entries])
      [] HclFamily(fmt) -> [declarationId |-> id, type |-> resourceType, raw |-> entries]
      [] OTHER -> [declarationId |-> id, type |-> resourceType, inputs |-> entries]

StateDeclaration(id, resourceType, providerId, entries) ==
    [declarationId |-> id, type |-> resourceType,
     instance |-> [id |-> providerId, attributes |-> entries]]

HclLateStateAddress(n, row) ==
    IF n = 15 THEN IF row = 1 THEN "aws_iam_policy.policy[2]" ELSE "aws_iam_policy.policy[3]"
    ELSE RowId("Terraform", row)

HclLateStateRows(n, fmt) ==
    <<StateDeclaration(HclLateStateAddress(n, 1), RawResourceType(fmt), "policy-1",
          Entries(IF n = 14 THEN 13 ELSE n, fmt)),
      StateDeclaration(HclLateStateAddress(n, 2), RawResourceType(fmt), "policy-2",
          IF n = 14 THEN Entries(12, fmt) ELSE <<Entry(NullPath, NullInput)>>)>>

TransformKey == "Fn::Transform"
RootTransformName == "AWS::Serverless-2016-10-31"
IncludeTransform == ObjectInput([Name |-> Literal("AWS::Include"),
    Parameters |-> ObjectInput([Location |-> Literal("s3://bucket/properties.json")])])
TransformProperties(fmt) ==
    [key \in (IF fmt = "Cdk" THEN {TransformKey, "entries"} ELSE {TransformKey}) |->
        IF key = TransformKey THEN IncludeTransform ELSE <<Entry(SettingPath, ScalarInput)>>]

PolicyVersion == Literal("2012-10-17")
LiteralPolicy == ObjectInput([Version |-> PolicyVersion])
TransformPolicy(mixed) == ObjectInput(
    [key \in (IF mixed THEN {TransformKey, "Version"} ELSE {TransformKey}) |->
        IF key = TransformKey THEN IncludeTransform ELSE PolicyVersion])

TransformReplayRow(n, fmt) ==
    LET start == TransformReplayStart(fmt)
        policy == CASE n <= start + 2 -> TransformPolicy(FALSE)
                     [] n = start + 5 -> TransformPolicy(TRUE)
                     [] OTHER -> LiteralPolicy
    IN Declaration(fmt, RowId(fmt, 1), RawResourceType(fmt),
           <<Entry(SettingAlias, Literal("Recovered")), Entry(ExtraPath, policy),
             Entry(NullPath, NullInput)>>)

DeclarationRowWellFormed(row, source) ==
    CASE CloudFormationFamily(source) ->
             /\ DOMAIN row = {"declarationId", "Type", "Properties"}
             /\ DOMAIN row.Properties \in {{"entries"}, {TransformKey}, {"entries", TransformKey}}
      [] HclFamily(source) ->
             IF "instance" \in DOMAIN row THEN
                 /\ DOMAIN row = {"declarationId", "type", "instance"}
                 /\ DOMAIN row.instance = {"id", "attributes"}
             ELSE DOMAIN row = {"declarationId", "type", "raw"}
      [] source = "Pulumi" -> DOMAIN row = {"declarationId", "type", "inputs"}

RequestedType(n, fmt) == CASE n = 10 -> "AWS:::IAM::Policy"
                          [] HclEvidenceCall(n, fmt) -> "aws_s3_bucket"
                          [] OTHER -> RawResourceType(fmt)

SourceDeclarations(n, fmt) ==
    CASE CdkAliasCall(n, fmt) ->
             LET representative(id, nulls, enabled) == Declaration(fmt, id, "AWS::S3::Bucket",
                     <<Entry(CdkPayloadPath, CdkPayloadInput(nulls, enabled))>>)
             IN <<representative("Stack32/Bucket", 2043, TRUE),
                  representative("Tail/Bucket", IF n = 20 THEN 29 ELSE 28, n # 21)>>
      [] TransformReplayCall(n, fmt) ->
             LET first == TransformReplayRow(n, fmt)
             IN IF n = TransformReplayStart(fmt) + 1 THEN
                    <<first, TemplateRow(RowId(fmt, 2), RawResourceType(fmt), TransformProperties(fmt))>>
                ELSE <<first>>
      [] HclLateStateCall(n, fmt) -> HclLateStateRows(n, fmt)
      [] HclStateCall(n, fmt) ->
             IF HclEvidenceCall(n, fmt) THEN <<StateDeclaration(HclBucketAddress, RequestedType(n, fmt),
                                                 HclBucketProviderId, Entries(n, fmt))>>
             ELSE <<StateDeclaration(RowId(fmt, 1), RequestedType(n, fmt),
                        "policy-1", Entries(n, fmt))>>
      [] OTHER ->
             LET id == RowId(fmt, IF n = 11 THEN 2 ELSE 1)
                 primary == Declaration(fmt, id, RequestedType(n, fmt), Entries(n, fmt))
                 companion(row, text) == Declaration(fmt, RowId(fmt, row), RawResourceType(fmt),
                                            <<Entry(SettingPath, Literal(text))>>)
             IN CASE n \in 1..4 -> <<primary, companion(2, "CompanionDuringReplay")>>
                  [] n = 11 -> <<companion(1, "ValidPrefixBeforeInvalidPath"), primary>>
                  [] n = 13 -> <<primary, companion(2, "CompanionBeforeMalformedRow")>>
                  [] n = 14 -> <<primary, Declaration(fmt, RowId(fmt, 2),
                                             RawResourceType(fmt), Entries(12, fmt))>>
                  [] n = 15 -> <<primary, companion(2, "CompanionAfterMalformedRow")>>
                  [] OTHER -> <<primary>>

ProjectDeclaration(row, source) ==
    LET projection(resourceType, evidence, entries) ==
            [declarationId |-> row.declarationId, resourceType |-> resourceType,
             evidence |-> evidence, entries |-> entries]
    IN CASE CloudFormationFamily(source) ->
                 IF TransformKey \in DOMAIN row.Properties THEN projection(row.Type, "transform", <<>>)
                 ELSE projection(row.Type, "declared", row.Properties.entries)
         [] HclFamily(source) ->
                 IF "instance" \in DOMAIN row THEN
                     projection(row.type, "state", row.instance.attributes)
                 ELSE projection(row.type, "raw", row.raw)
         [] source = "Pulumi" -> projection(row.type, "declared", row.inputs)

DirectPropertyOrder == <<SettingAlias, ZeroPath, NullPath, ExtraPath, SettingPath, InvalidPath>>
DirectPropertyMap(entries) ==
    [path \in {entries[i].path : i \in DOMAIN entries} |->
        entries[CHOOSE i \in DOMAIN entries : entries[i].path = path].value]
DirectPropertyEntries(properties) ==
    LET paths == SelectSeq(DirectPropertyOrder, LAMBDA path : path \in DOMAIN properties)
    IN [i \in DOMAIN paths |-> Entry(paths[i], properties[paths[i]])]

DirectInput(input) == "properties" \in DOMAIN input
DirectCallerLabel(input) == IF input.resourceType = "aws_s3_bucket" THEN HclBucketAddress ELSE RowId(input.source, 1)
InputRows(input) == IF DirectInput(input) THEN
        <<Declaration(input.source, DirectCallerLabel(input), input.resourceType, DirectPropertyEntries(input.properties))>>
    ELSE input.declarations
FirstRowEntries(input) == ProjectDeclaration(InputRows(input)[1], input.source).entries

SourceRowsWellFormed(input) ==
    \A row \in DOMAIN InputRows(input) :
        DeclarationRowWellFormed(InputRows(input)[row], input.source)

CdkRepresentativePayload(declarations, row) == declarations[row].Properties.entries[1].value
CdkTemplateJsonNodes(payload) == 8 + payload.nulls
CdkLargestTemplateNodes(declarations) ==
    LET shared == CdkTemplateJsonNodes(CdkRepresentativePayload(declarations, 1))
        tail == CdkTemplateJsonNodes(CdkRepresentativePayload(declarations, 2))
    IN IF shared >= tail THEN shared ELSE tail
CdkStackProjectedNodes(payload) == 4 + payload.nulls

PreviewInput(n, fmt) ==
    LET declarations == SourceDeclarations(n, fmt)
    IN CASE CdkAliasCall(n, fmt) ->
                 [source |-> fmt, declarations |-> declarations, sharedStackCount |-> 32,
                  nodeCount |-> CdkLargestTemplateNodes(declarations)]
         [] RootTransformCall(n, fmt) ->
                 [source |-> fmt, declarations |-> declarations, nodeCount |-> SmallInputNodes,
                  Transform |-> RootTransformName]
         [] OTHER -> [source |-> fmt, declarations |-> declarations,
                       nodeCount |-> CASE n = 5 /\ ~HclFamily(fmt) -> MaxInputNodes
                                        [] n = 21 /\ HclFamily(fmt) -> MaxInputNodes
                                        [] n = 17 -> MaxInputNodes + 1
                                        [] PlaintextReplayCall(n, fmt) /\ n <= PlaintextReplayStart + 4 -> MaxInputNodes - 1
                                        [] PlaintextReplayCall(n, fmt) /\ n >= PlaintextQuotaReplayStart ->
                                               MaxInputNodes - MaxDepth + (IF PlaintextQuotaBelow(n) THEN 1 ELSE 0)
                                        [] OTHER -> SmallInputNodes]

Request(n, fmt) ==
    [call |-> n, artifact |-> ArtifactId,
     input |-> IF HclFamily(fmt) /\ ~HclStateCall(n, fmt)
               THEN [source |-> fmt, resourceType |-> RequestedType(n, fmt),
                     properties |-> DirectPropertyMap(Entries(n, fmt))]
               ELSE PreviewInput(n, fmt)]

ExceedsInputNodeCap(input) == IF DirectInput(input) THEN FALSE ELSE input.nodeCount > MaxInputNodes

Known(typed, payload) == [tag |-> "known", typed |-> typed, payload |-> payload]
SensitiveObservation == [tag |-> "known", typed |-> "Sensitive"]
SensitiveNullObservation == [tag |-> "known", typed |-> "SensitiveNull"]
Unknown(reason) == [tag |-> "unknown", reason |-> reason]
NullObservation == [tag |-> "explicit-null"]
AbsentObservation == [tag |-> "absent"]
LookupError(error) == [tag |-> "lookup-error", error |-> error]
Rejected(error) == [tag |-> "rejected", error |-> error]

DecodeNumber(lexeme) ==
    LET tenths == CASE lexeme = "1" -> 10
                     [] lexeme = "0.5" -> 5
                     [] lexeme \in {"0", "0.0", "zero-with-padded-exponent"} -> 0
                     [] lexeme = "0.1" -> 1
                     [] lexeme = "1e1" -> 100
                     [] lexeme = "1e2" -> 1000
        exact == (2 * tenths) % 10 = 0
        payload == CASE lexeme = "1e1" -> "10.0"
                     [] lexeme = "1e2" -> "100.0"
                     [] lexeme = "zero-with-padded-exponent" \/ ~exact -> "0.0"
                     [] OTHER -> lexeme
        renderedBytes == CASE payload \in {"0", "1"} -> 1
                           [] payload = "10.0" -> 4
                           [] payload = "100.0" -> 5
                           [] OTHER -> 3
    IN [payload |-> payload, renderedBytes |-> renderedBytes, precisionLost |-> ~exact]

ReferenceText(text, fmt) ==
    CloudFormationFamily(fmt) /\ text \in {DynamicReferenceText, MalformedReferenceText}

NormalizeLeaf(input, fmt) ==
    CASE input.kind = "literal" ->
             IF ReferenceText(input.text, fmt) THEN
                 Unknown(IF input.text = DynamicReferenceText THEN "UnsupportedExpression"
                         ELSE "InvalidDeclaration")
             ELSE Known("String", input.text)
      [] input.kind = "sized-text" -> Known("String", [byte |-> "x", length |-> input.bytes])
      [] input.kind = "boolean" -> Known("Boolean", input.value)
      [] input.kind = "cdk-payload" ->
             Known("Object", [Enabled |-> Known("Boolean", input.enabled),
                              Values |-> [length |-> input.nulls, item |-> NullObservation]])
      [] input.kind = "number" ->
             LET decoded == DecodeNumber(input.lexeme)
             IN IF decoded.precisionLost THEN Unknown("UnsupportedExpression")
                ELSE Known("Number", decoded.payload)
      [] input.kind = "null" -> NullObservation
      [] input.kind = "sensitive" -> SensitiveObservation
      [] input.kind \in {"intrinsic", "unsupported-number"} -> Unknown("UnsupportedExpression")
      [] input.kind = "discarded-depth" -> Unknown("NestingLimitExceeded")

RECURSIVE NormalizeValue(_, _)
NormalizeValue(input, fmt) ==
    CASE input.kind = "array" ->
             IF input.depth >= MaxDepth THEN Unknown("NestingLimitExceeded")
             ELSE LET leaves == [i \in DOMAIN input.leaves |-> NormalizeValue(input.leaves[i], fmt)]
                      unknowns == {i \in DOMAIN leaves : leaves[i].tag = "unknown"}
                  IN IF unknowns = {} THEN Known("Array", [depth |-> input.depth, leaves |-> leaves])
                     ELSE leaves[CHOOSE i \in unknowns : \A j \in unknowns : i <= j]
      [] input.kind = "object" ->
             LET fields == [key \in DOMAIN input.fields |-> NormalizeValue(input.fields[key], fmt)]
                 unknowns == {key \in DOMAIN fields : fields[key].tag = "unknown"}
             IN IF unknowns = {} THEN Known("Object", fields)
                ELSE fields[CHOOSE key \in unknowns : TRUE]
      [] input.kind = "sensitive-payload" ->
             LET payload == NormalizeValue(input.value, fmt)
             IN CASE payload.tag = "unknown" -> payload
                   [] payload.tag = "explicit-null" \/ payload = SensitiveNullObservation ->
                          SensitiveNullObservation
                   [] OTHER -> SensitiveObservation
      [] OTHER -> NormalizeLeaf(input, fmt)

NormalizeProperties(entries, resourceType, fmt, evidence) ==
    IF resourceType = "" THEN Rejected("InvalidResourceType")
    ELSE LET paths == [i \in DOMAIN entries |-> CanonicalPath(entries[i].path)]
             keys == {paths[i] : i \in DOMAIN paths}
         IN IF <<>> \in keys THEN Rejected("InvalidPropertyPath")
            ELSE IF Cardinality(keys) # Len(entries) THEN Rejected("DuplicatePropertyPath")
            ELSE [tag |-> "ok", resourceType |-> resourceType, evidence |-> evidence,
                  properties |-> [key \in keys |->
                      LET i == CHOOSE j \in DOMAIN paths : paths[j] = key
                      IN NormalizeValue(entries[i].value, fmt)]]

PulumiOutputFlagsWellFormed(fields) ==
    /\ DOMAIN fields \subseteq {PulumiSignatureKey, "value", "known", "secret", "dependencies"}
    /\ (IF "known" \in DOMAIN fields THEN fields.known = BooleanInput(TRUE) ELSE TRUE)
    /\ (IF "secret" \in DOMAIN fields THEN fields.secret.kind = "boolean" ELSE TRUE)

EnvelopeKind(fields) ==
    LET signature == fields[PulumiSignatureKey]
    IN IF signature.kind # "literal" THEN "invalid"
       ELSE CASE signature.text = PulumiSecretTag ->
                     IF DOMAIN fields = {PulumiSignatureKey, "plaintext"}
                     THEN IF fields.plaintext.kind = "plaintext-text"
                          THEN "plaintext" ELSE "invalid"
                     ELSE "invalid"
               [] signature.text = PulumiOutputTag ->
                     IF "value" \in DOMAIN fields /\ PulumiOutputFlagsWellFormed(fields)
                        /\ PulumiDependenciesWellFormed(fields)
                     THEN "output" ELSE "invalid"
               [] OTHER -> "invalid"

RECURSIVE SumSeq(_)
SumSeq(values) == IF values = <<>> THEN 0 ELSE Head(values) + SumSeq(Tail(values))

RECURSIVE SumFields(_, _)
SumFields(values, keys) ==
    IF keys = {} THEN 0 ELSE LET key == CHOOSE k \in keys : TRUE
    IN values[key] + SumFields(values, keys \ {key})

PlaintextWireFields == <<PulumiSignatureKey, "plaintext", "value", "known", "secret", "dependencies", "ciphertext">>
PlaintextWireChildren(value) ==
    CASE value.kind = "array" -> value.leaves
      [] value.kind = "plaintext-object" -> [i \in DOMAIN value.members |-> value.members[i].value]
      [] value.kind = "pulumi-envelope" ->
             LET keys == SelectSeq(PlaintextWireFields, LAMBDA key : key \in DOMAIN value.fields)
             IN [i \in DOMAIN keys |-> value.fields[keys[i]]]
      [] OTHER -> <<>>

Admission(nodes, cutoff) == [nodes |-> nodes, cutoff |-> cutoff]
RECURSIVE AdmitPlaintextTree(_, _), AdmitPlaintextChildren(_, _)
AdmitPlaintextTree(value, depth) ==
    IF depth >= MaxDepth THEN Admission(0, TRUE)
    ELSE LET height == IF value.kind = "array" THEN value.depth ELSE 1
             children == PlaintextWireChildren(value)
         IN IF depth + height > MaxDepth THEN Admission(MaxDepth - depth, TRUE)
            ELSE LET admitted == AdmitPlaintextChildren(children, depth + height)
                 IN Admission(height + admitted.nodes, admitted.cutoff)

AdmitPlaintextChildren(children, depth) ==
    IF children = <<>> THEN Admission(0, FALSE)
    ELSE LET head == AdmitPlaintextTree(Head(children), depth)
             rest == AdmitPlaintextChildren(Tail(children), depth)
         IN Admission(head.nodes + rest.nodes, head.cutoff \/ rest.cutoff)

PreviewWork(value, nodes) == [value |-> value, nodes |-> nodes]

RECURSIVE DecodePlaintext(_, _), InspectPlaintext(_, _)
DecodePlaintext(text, depth) ==
    IF depth >= MaxDepth THEN PreviewWork(DiscardedDepthInput, 0)
    ELSE IF "root" \notin DOMAIN text THEN PreviewWork(IntrinsicInput, 0)
    ELSE LET admission == AdmitPlaintextTree(text.root, depth)
         IN IF admission.cutoff THEN PreviewWork(DiscardedDepthInput, admission.nodes)
            ELSE IF text.suffix # "" THEN PreviewWork(IntrinsicInput, admission.nodes)
            ELSE LET inspected == InspectPlaintext(text.root, depth)
                 IN PreviewWork(inspected.value, admission.nodes + inspected.nodes)

InspectPlaintext(value, depth) ==
    CASE value.kind = "null" -> PreviewWork(SensitivePayload(NullInput), 0)
      [] value.kind = "unsupported-number" -> PreviewWork(IntrinsicInput, 0)
      [] value.kind = "number" ->
             PreviewWork(IF DecodeNumber(value.lexeme).precisionLost THEN IntrinsicInput ELSE SensitiveInput, 0)
      [] value.kind = "literal" ->
             PreviewWork(IF value.text = PulumiComputedMarker THEN IntrinsicInput ELSE SensitiveInput, 0)
      [] value.kind = "pulumi-envelope" ->
             LET envelope == EnvelopeKind(value.fields)
             IN CASE envelope = "plaintext" -> DecodePlaintext(value.fields.plaintext, depth + 1)
                   [] envelope = "output" -> InspectPlaintext(value.fields.value, depth + 1)
                   [] OTHER -> PreviewWork(IntrinsicInput, 0)
      [] value.kind \in {"array", "plaintext-object"} ->
             LET children == PlaintextWireChildren(value)
                 height == IF value.kind = "array" THEN value.depth ELSE 1
                 work == [i \in DOMAIN children |-> InspectPlaintext(children[i], depth + height)]
                 outcomes == {work[i].value : i \in DOMAIN work}
                 outcome == IF DiscardedDepthInput \in outcomes THEN DiscardedDepthInput
                            ELSE IF IntrinsicInput \in outcomes THEN IntrinsicInput
                            ELSE SensitiveInput
             IN PreviewWork(outcome, SumSeq([i \in DOMAIN work |-> work[i].nodes]))
      [] OTHER -> PreviewWork(SensitiveInput, 0)

CloudFormationIntrinsicKey(key) ==
    IF key = "Ref" THEN TRUE
    ELSE IF Len(key) >= 4 THEN SubSeq(key, 1, 4) = "Fn::" ELSE FALSE
CloudFormationHasIntrinsic(values) ==
    \E key \in DOMAIN values : CloudFormationIntrinsicKey(key)

RECURSIVE ProjectPreviewValue(_, _, _)
ProjectPreviewValue(value, fmt, depth) ==
    IF depth >= MaxDepth THEN PreviewWork(DiscardedDepthInput, 0)
    ELSE CASE value.kind = "literal" ->
             PreviewWork(IF fmt = "Pulumi" /\ value.text = PulumiComputedMarker THEN IntrinsicInput ELSE value, 0)
      [] value.kind = "pulumi-envelope" ->
             IF fmt # "Pulumi" THEN PreviewWork(IntrinsicInput, 0)
             ELSE LET fields == value.fields
                      envelope == EnvelopeKind(fields)
                  IN CASE envelope = "plaintext" -> DecodePlaintext(fields.plaintext, depth + 1)
                        [] envelope = "output" ->
                               LET payload == ProjectPreviewValue(fields.value, fmt, depth + 1)
                               IN IF "secret" \in DOMAIN fields THEN
                                      IF fields.secret.value THEN PreviewWork(SensitivePayload(payload.value), payload.nodes)
                                      ELSE payload
                                  ELSE payload
                        [] OTHER -> PreviewWork(IntrinsicInput, 0)
      [] value.kind = "array" ->
             IF depth + value.depth >= MaxDepth THEN PreviewWork(ArrayInput(MaxDepth, value.leaves), 0)
             ELSE LET work == [i \in DOMAIN value.leaves |->
                          ProjectPreviewValue(value.leaves[i], fmt, depth + value.depth)]
                  IN PreviewWork(ArrayInput(value.depth, [i \in DOMAIN work |-> work[i].value]),
                                 SumSeq([i \in DOMAIN work |-> work[i].nodes]))
      [] value.kind = "object" ->
             IF CloudFormationFamily(fmt) /\ CloudFormationHasIntrinsic(value.fields) THEN
                    PreviewWork(IntrinsicInput, 0)
             ELSE LET work == [key \in DOMAIN value.fields |-> ProjectPreviewValue(value.fields[key], fmt, depth + 1)]
                  IN PreviewWork(ObjectInput([key \in DOMAIN work |-> work[key].value]),
                                 SumFields([key \in DOMAIN work |-> work[key].nodes], DOMAIN work))
      [] OTHER -> PreviewWork(value, 0)

ProjectPreviewEntries(entries, fmt) ==
    LET work == [i \in DOMAIN entries |-> ProjectPreviewValue(entries[i].value, fmt, 0)]
    IN [entries |-> [i \in DOMAIN entries |-> Entry(entries[i].path, work[i].value)],
        nodes |-> SumSeq([i \in DOMAIN work |-> work[i].nodes])]

ComputedMarkerFixture == <<Entry(SettingAlias, Literal(PulumiComputedMarker))>>

DeepTextBytes(leaf) == SettingAliasBytes + leaf.bytes

RECURSIVE FixtureValueBytes(_, _)
FixtureValueBytes(value, chargeTokens) ==
    CASE value.kind = "number" -> IF chargeTokens THEN value.bytes ELSE DecodeNumber(value.lexeme).renderedBytes
      [] value.kind = "unsupported-number" -> IF chargeTokens THEN value.bytes ELSE 0
      [] value.kind = "sized-text" -> value.bytes
      [] value.kind = "literal" -> Len(value.text)
      [] value.kind = "array" -> SumSeq([i \in DOMAIN value.leaves |-> FixtureValueBytes(value.leaves[i], chargeTokens)])
      [] value.kind \in {"object", "pulumi-envelope"} ->
             SumFields([key \in DOMAIN value.fields |-> Len(key) + FixtureValueBytes(value.fields[key], chargeTokens)], DOMAIN value.fields)
      [] value.kind = "sensitive-payload" -> FixtureValueBytes(value.value, chargeTokens)
      [] OTHER -> 0

FixturePathBytes(path) == CASE path = SettingAlias -> SettingAliasBytes
                            [] path = NumberPath -> NumberPathBytes
                            [] path = PadPath -> PadPathBytes
                            [] OTHER -> Len(path)

FixtureEntriesBytes(entries, chargeTokens) ==
    SumSeq([i \in DOMAIN entries |-> FixturePathBytes(entries[i].path) + FixtureValueBytes(entries[i].value, chargeTokens)])

RECURSIVE FixtureValueNodes(_)
FixtureValueNodes(value) ==
    CASE value.kind = "array" -> 1 + SumSeq([i \in DOMAIN value.leaves |-> FixtureValueNodes(value.leaves[i])])
      [] value.kind = "object" -> 1 + SumFields([key \in DOMAIN value.fields |-> FixtureValueNodes(value.fields[key])], DOMAIN value.fields)
      [] value.kind = "pulumi-envelope" -> 1 + SumFields([key \in DOMAIN value.fields |-> FixtureValueNodes(value.fields[key])], DOMAIN value.fields)
      [] value.kind = "sensitive-payload" -> 1 + FixtureValueNodes(value.value)
      [] OTHER -> 1

FixtureInputNodes(entries) == Len(entries) + SumSeq([i \in DOMAIN entries |-> FixtureValueNodes(entries[i].value)])
FixtureInputWithinNodeCap(entries) == FixtureInputNodes(entries) <= MaxInputNodes
FixtureNormalizedEntries(entries, fmt) ==
    IF HclFamily(fmt) THEN entries ELSE ProjectPreviewEntries(entries, fmt).entries
FixtureNormalizedWithinNodeCap(entries, fmt) ==
    LET normalized == FixtureNormalizedEntries(entries, fmt)
    IN Len(normalized)
       + SumSeq([i \in DOMAIN normalized |-> FixtureValueNodes(normalized[i].value)]) <= MaxInputNodes

FixtureWireBytes(entries) == FixtureEntriesBytes(entries, TRUE)
FixtureRenderedBytes(entries) == FixtureEntriesBytes(entries, FALSE)

NormalizeTypedProperties(entries, resourceType, fmt) ==
    IF FixtureRenderedBytes(entries) > MaxConfigBytes THEN Rejected("ConfigurationLimitExceeded")
    ELSE NormalizeProperties(entries, resourceType, fmt, "declared")

NormalizeDeclaredConfiguration(entries, resourceType, fmt) ==
    NormalizeTypedProperties(entries, NormalizeResourceType(resourceType), fmt)

ValidateStateProperties(entries, resourceType, source) ==
    LET paths == [i \in DOMAIN entries |-> CanonicalPath(entries[i].path)]
    IN IF <<>> \in {paths[i] : i \in DOMAIN paths} THEN Rejected("InvalidPropertyPath")
       ELSE IF FixtureWireBytes(entries) > MaxConfigBytes THEN Rejected("ConfigurationLimitExceeded")
       ELSE IF NormalizeSourceResourceType(resourceType, source) = "" THEN Rejected("InvalidResourceType")
       ELSE IF Cardinality({paths[i] : i \in DOMAIN paths}) # Len(entries) THEN Rejected("DuplicatePropertyPath")
       ELSE [tag |-> "ok", resourceType |-> resourceType, evidence |-> "state"]

DirectValue(value) ==
    IF value.kind = "array" THEN
        IF value.depth >= MaxDepth THEN DiscardedDepthInput ELSE value
    ELSE value

DirectEntries(entries) ==
    [i \in DOMAIN entries |-> Entry(entries[i].path, DirectValue(entries[i].value))]

NormalizeDirectRow(projected, source) ==
    NormalizeTypedProperties(DirectEntries(projected.entries),
        NormalizeSourceResourceType(projected.resourceType, source), source)

RowWork(configuration, nodes) == [configuration |-> configuration, nodes |-> nodes]

PrepareSourceRow(projected, source) ==
    IF projected.evidence = "raw" THEN RowWork(NormalizeDirectRow(projected, source), 0)
    ELSE IF projected.evidence = "transform" THEN RowWork(Rejected("MalformedSource"), 0)
    ELSE IF projected.evidence = "state" THEN
        RowWork(ValidateStateProperties(projected.entries, projected.resourceType, source), 0)
    ELSE IF FixtureWireBytes(projected.entries) > MaxConfigBytes THEN RowWork(Rejected("ConfigurationLimitExceeded"), 0)
    ELSE LET work == ProjectPreviewEntries(projected.entries, source)
         IN RowWork(NormalizeProperties(work.entries, NormalizeSourceResourceType(projected.resourceType, source),
                       source, projected.evidence), work.nodes)

NormalizeSourceRow(projected, source) == PrepareSourceRow(projected, source).configuration

Property(configuration, query) ==
    LET key == CanonicalPath(query)
    IN IF key = <<>> THEN LookupError("InvalidPropertyPath")
       ELSE IF configuration.evidence = "state" THEN Unknown("UnsupportedExpression")
       ELSE IF key \in DOMAIN configuration.properties THEN configuration.properties[key]
       ELSE AbsentObservation

ObserveRow(id, configuration) ==
    [declarationId |-> id, resourceType |-> configuration.resourceType,
     readings |-> [query \in LookupPaths |-> Property(configuration, query)]]

RECURSIVE StageRows(_, _, _, _)
StageRows(input, row, staged, remaining) ==
    IF row > Len(input.declarations) THEN [tag |-> "ok", rows |-> staged]
    ELSE LET projected == ProjectDeclaration(input.declarations[row], input.source)
             work == PrepareSourceRow(projected, input.source)
         IN IF work.configuration.tag = "rejected" THEN work.configuration
            ELSE IF work.nodes > remaining THEN Rejected("ConfigurationLimitExceeded")
            ELSE StageRows(input, row + 1, Append(staged, ObserveRow(projected.declarationId, work.configuration)),
                           remaining - work.nodes)

CdkRepresentativeOf(publicPosition, sharedStackCount) ==
    IF publicPosition \in 1..sharedStackCount THEN 1 ELSE 2
CdkPublicPositionCost(input, publicPosition) ==
    CdkStackProjectedNodes(CdkRepresentativePayload(input.declarations,
        CdkRepresentativeOf(publicPosition, input.sharedStackCount)))
CdkSharedExpansionCost(input) == input.sharedStackCount * CdkPublicPositionCost(input, 1)
CdkTailExpansionCost(input) == CdkPublicPositionCost(input, input.sharedStackCount + 1)
CdkExpansionCost(input) == CdkSharedExpansionCost(input) + CdkTailExpansionCost(input)
CdkExpansionFits(input) ==
    IF "sharedStackCount" \in DOMAIN input THEN CdkExpansionCost(input) <= MaxCdkValueNodes
    ELSE TRUE

StageCdkAlias(input) ==
    LET sharedCost == CdkSharedExpansionCost(input)
    IN IF sharedCost > MaxCdkValueNodes THEN Rejected("ConfigurationLimitExceeded")
       ELSE LET projected == ProjectDeclaration(input.declarations[1], input.source)
                shared == NormalizeSourceRow(projected, input.source)
            IN IF shared.tag = "rejected" THEN shared
               ELSE IF CdkTailExpansionCost(input) > MaxCdkValueNodes - sharedCost
                    THEN Rejected("ConfigurationLimitExceeded")
               ELSE StageRows(input, 2, <<ObserveRow(projected.declarationId, shared)>>, MaxInputNodes - input.nodeCount)

PreviewBatch(input) ==
    IF input.nodeCount > MaxInputNodes THEN Rejected("InputNodeLimitExceeded")
    ELSE IF "Transform" \in DOMAIN input THEN Rejected("MalformedSource")
    ELSE IF "sharedStackCount" \in DOMAIN input THEN StageCdkAlias(input)
    ELSE StageRows(input, 1, <<>>, MaxInputNodes - input.nodeCount)

NormalizeDirect(input) ==
    LET result == NormalizeDirectRow(ProjectDeclaration(InputRows(input)[1], input.source), input.source)
    IN IF result.tag = "rejected" THEN result
       ELSE [tag |-> "ok", rows |-> <<ObserveRow(DirectCallerLabel(input), result)>>]

CallResult(request, result) == [call |-> request.call, artifact |-> request.artifact, result |-> result]

NormalizeRequest(request) == CallResult(request,
    IF DirectInput(request.input) THEN NormalizeDirect(request.input)
    ELSE PreviewBatch(request.input))

ExpectedResourceType(fmt) ==
    CASE fmt \in {"CloudFormation", "Cdk"} -> "AWS::IAM::Policy"
      [] fmt \in {"Terraform", "OpenTofu"} -> "aws_iam_policy"
      [] OTHER -> "aws:iam/policy:Policy"

NormalizationBoundaryParity ==
    \A fmt \in Formats :
        /\ NormalizeResourceType(RawResourceType(fmt)) = ExpectedResourceType(fmt)
        /\ NormalizeResourceType(PaddedResourceType(fmt)) = ExpectedResourceType(fmt)
        /\ NormalizeSourceResourceType(RawResourceType(fmt), fmt) = ExpectedResourceType(fmt)
        /\ NormalizeSourceResourceType(PaddedResourceType(fmt), fmt) = ""

PreviewGenericNormalizationParity ==
    \A i \in DOMAIN history :
        LET input == history[i].input
        IN \A row \in DOMAIN InputRows(input) :
               LET projected == ProjectDeclaration(InputRows(input)[row], input.source)
                    entries == projected.entries
               IN IF DirectInput(input) THEN
                      NormalizeDeclaredConfiguration(DirectEntries(entries), projected.resourceType, input.source) =
                          NormalizeDirectRow(projected, input.source)
                  ELSE (~ExceedsInputNodeCap(input) /\ "Transform" \notin DOMAIN input
                        /\ FixtureWireBytes(entries) <= MaxConfigBytes /\ projected.evidence = "declared"
                        /\ FixtureRenderedBytes(entries) <= MaxConfigBytes
                        /\ ProjectPreviewEntries(entries, input.source).entries = entries) =>
                      NormalizeDeclaredConfiguration(entries, projected.resourceType, input.source) =
                          NormalizeSourceRow(projected, input.source)

OracleLookups(setting, extra, numericContext) ==
    [query \in LookupPaths |->
        CASE query \in {"Settings.Enabled", " Settings . Enabled "} -> setting
          [] query \in {"Settings.Extra", " Settings . Extra "} -> extra
          [] query = "Settings.Zero" /\ numericContext ->
                 [tag |-> "known", typed |-> "Number", payload |-> "0.0"]
          [] query = "Settings.Null" /\ numericContext -> [tag |-> "explicit-null"]
          [] query = "Settings..Extra" -> [tag |-> "lookup-error", error |-> "InvalidPropertyPath"]
          [] OTHER -> [tag |-> "absent"]]

OracleStateReadings ==
    [query \in LookupPaths |->
        IF query = "Settings..Extra" THEN LookupError("InvalidPropertyPath")
        ELSE Unknown("UnsupportedExpression")]

OracleReadings(n, fmt) ==
    LET setting ==
            CASE TransformReplayCall(n, fmt) -> [tag |-> "known", typed |-> "String", payload |-> "Recovered"]
              [] n \in {1, 2, 4} -> [tag |-> "known", typed |-> "Number", payload |-> "0.5"]
              [] n = 3 -> [tag |-> "unknown", reason |-> "UnsupportedExpression"]
              [] n = 5 -> [tag |-> "known", typed |-> "String",
                           payload |-> IF HclFamily(fmt) THEN HclExpressionText ELSE IamMarkerText]
              [] n = 6 -> [tag |-> "known", typed |-> "Array",
                           payload |-> [depth |-> 7, leaves |->
                               <<[tag |-> "known", typed |-> "String", payload |-> "Enabled"]>>]]
              [] n \in {7, 24} -> [tag |-> "unknown", reason |-> "NestingLimitExceeded"]
              [] n = 8 -> IF CloudFormationFamily(fmt)
                          THEN [tag |-> "unknown", reason |-> "UnsupportedExpression"]
                          ELSE [tag |-> "known", typed |-> "Sensitive"]
              [] n = 9 -> IF CloudFormationFamily(fmt)
                          THEN [tag |-> "unknown", reason |-> "InvalidDeclaration"]
                          ELSE [tag |-> "known", typed |-> "Object", payload |->
                              [accepted |-> Known("String", "Enabled"),
                               malformed |-> Known("String", MalformedReferenceText)]]
              [] n = 13 -> [tag |-> "known", typed |-> "String",
                            payload |-> "RecoveredBeforeMalformedRow"]
              [] n = 15 -> [tag |-> "known", typed |-> "String",
                            payload |-> "RecoveredAfterMalformedRow"]
              [] n = 18 -> [tag |-> "known", typed |-> "String", payload |-> "Recovered"]
              [] fmt = "Pulumi" /\ n \in {19, 23} -> [tag |-> "known", typed |-> "Boolean", payload |-> TRUE]
              [] fmt = "Pulumi" /\ n = 20 -> [tag |-> "unknown", reason |-> "UnsupportedExpression"]
              [] fmt = "Pulumi" /\ n = 21 -> [tag |-> "known", typed |-> "Boolean", payload |-> FALSE]
              [] fmt = "Pulumi" /\ n = 22 -> [tag |-> "explicit-null"]
        extra == CASE TransformReplayCall(n, fmt) /\ n \in {TransformReplayStart(fmt) + 4, TransformReplayEnd(fmt)} ->
                        Known("Object", [Version |-> Known("String", "2012-10-17")])
                   [] n = 3 \/ TransformReplayCall(n, fmt) ->
                        [tag |-> "unknown", reason |-> "UnsupportedExpression"]
                   [] n = 5 -> IF CloudFormationFamily(fmt)
                               THEN [tag |-> "unknown", reason |-> "UnsupportedExpression"]
                               ELSE [tag |-> "known", typed |-> "String", payload |-> DynamicReferenceText]
                   [] fmt = "Pulumi" /\ n \in {19, 21, 23} -> [tag |-> "known", typed |-> "Sensitive"]
                   [] fmt = "Pulumi" /\ n \in {20, 22} ->
                          [tag |-> "unknown", reason |-> "UnsupportedExpression"]
                   [] OTHER -> [tag |-> "absent"]
        readings == OracleLookups(setting, extra, n \in 1..4)
    IN CASE fmt = "Pulumi" /\ n = 20 ->
                 [query \in LookupPaths |->
                     IF query \in {"Settings.Null", "Settings.SensitiveNull", "Settings.Zero", "arn", "id", "Payload"}
                     THEN Unknown("UnsupportedExpression") ELSE readings[query]]
         [] fmt = "Pulumi" /\ n = 22 ->
                 [readings EXCEPT !["Settings.Null"] = Unknown("UnsupportedExpression"),
                                  !["Settings.SensitiveNull"] = SensitiveNullObservation,
                                  !["Settings.Zero"] = Unknown("UnsupportedExpression"),
                                  !["id"] = Unknown("UnsupportedExpression"),
                                  !["Payload"] = SensitiveNullObservation,
                                  !["arn"] = Unknown("UnsupportedExpression")]
         [] fmt = "Pulumi" /\ n \in {19, 21, 23} ->
                 [readings EXCEPT !["Settings.SensitiveNull"] = SensitiveNullObservation,
                                  !["Payload"] = SensitiveObservation]
         [] TransformReplayCall(n, fmt) -> [readings EXCEPT !["Settings.Null"] = NullObservation]
         [] OTHER -> readings

OracleCdkRow(id, nulls, enabled) ==
    [declarationId |-> id, resourceType |-> "AWS::S3::Bucket",
     readings |-> [query \in LookupPaths |->
         CASE query = "Payload" -> [tag |-> "known", typed |-> "Object", payload |->
             [Enabled |-> [tag |-> "known", typed |-> "Boolean", payload |-> enabled],
              Values |-> [length |-> nulls, item |-> [tag |-> "explicit-null"]]]]
           [] query = "Settings..Extra" -> [tag |-> "lookup-error", error |-> "InvalidPropertyPath"]
           [] OTHER -> [tag |-> "absent"]]]

OracleCdkRows(tailEnabled) ==
    <<OracleCdkRow("Stack32/Bucket", 2043, TRUE), OracleCdkRow("Tail/Bucket", 28, tailEnabled)>>

OracleHclEvidenceRow(n) ==
    [declarationId |-> HclBucketAddress, resourceType |-> "aws_s3_bucket",
     readings |-> IF n \in {21, HclEmptyStateAttempt} THEN OracleStateReadings
                  ELSE [query \in LookupPaths |->
                      CASE query = "Settings..Extra" -> LookupError("InvalidPropertyPath")
                        [] query \in {"Settings.Enabled", " Settings . Enabled "} ->
                               Known("String", DeclaredBucketSetting)
                        [] query = "Settings.Null" -> NullObservation
                        [] OTHER -> AbsentObservation]]

OracleLateStateRow(n, row) ==
    [declarationId |-> HclLateStateAddress(n, row), resourceType |-> "aws_iam_policy", readings |-> OracleStateReadings]

OracleNumericByteRow(n, fmt) ==
    LET offset == n - NumericByteReplayStart(fmt)
    IN [declarationId |-> RowId(fmt, 1), resourceType |-> ExpectedResourceType(fmt),
        readings |-> [query \in LookupPaths |->
            CASE query = "number" ->
                     (CASE offset = 1 -> Unknown("UnsupportedExpression")
                        [] offset \in 4..6 -> Known("Number", "0.0")
                        [] offset = 7 -> Known("Number", "10.0")
                        [] offset > 7 -> Known("Number", "100.0")
                        [] OTHER -> Known("Number", "1"))
              [] query = "pad" /\ offset >= 7 -> Known("String", [byte |-> "x", length |-> 16372])
              [] query = "Settings..Extra" -> LookupError("InvalidPropertyPath")
              [] OTHER -> AbsentObservation]]

OraclePlaintextRow(n) ==
    LET offset == n - PlaintextReplayStart
        extra == CASE offset = 1 -> Unknown("UnsupportedExpression")
                   [] offset >= 5 -> Unknown("NestingLimitExceeded")
                   [] OTHER -> SensitiveObservation
        readings == OracleLookups(Known("Boolean", TRUE), extra, FALSE)
    IN [declarationId |-> RowId("Pulumi", 1), resourceType |-> ExpectedResourceType("Pulumi"),
        readings |-> IF offset = 7 THEN [readings EXCEPT !["Settings.Zero"] = Unknown("UnsupportedExpression")]
                     ELSE readings]

OracleRows(n, fmt) ==
    IF fmt = "Cdk" /\ n \in 19..21 THEN OracleCdkRows(n = 19)
    ELSE IF HclEvidenceCall(n, fmt) THEN <<OracleHclEvidenceRow(n)>>
    ELSE IF HclLateStateCall(n, fmt) THEN <<OracleLateStateRow(n, 1), OracleLateStateRow(n, 2)>>
    ELSE IF NumericByteReplayCall(n, fmt) THEN <<OracleNumericByteRow(n, fmt)>>
    ELSE IF PlaintextReplayCall(n, fmt) THEN <<OraclePlaintextRow(n)>>
    ELSE LET resourceType == ExpectedResourceType(fmt)
             first == [declarationId |-> RowId(fmt, 1), resourceType |-> resourceType,
                       readings |-> IF HclFamily(fmt) /\ n = 23 THEN OracleStateReadings
                                    ELSE OracleReadings(n, fmt)]
         IN IF ~HclFamily(fmt) /\ n \in (1..4) \cup {13, 15} THEN
                LET companion == [tag |-> "known", typed |-> "String",
                                  payload |-> CASE n = 13 -> "CompanionBeforeMalformedRow"
                                               [] n = 15 -> "CompanionAfterMalformedRow"
                                               [] OTHER -> "CompanionDuringReplay"]
                IN <<first, [declarationId |-> RowId(fmt, 2), resourceType |-> resourceType,
                             readings |-> OracleLookups(companion, [tag |-> "absent"], FALSE)]>>
            ELSE <<first>>

OracleCall(n, fmt) ==
    [call |-> n, artifact |-> ArtifactId,
     result |-> CASE n = 10 -> Rejected("InvalidResourceType")
                  [] n = 11 -> Rejected("InvalidPropertyPath")
                  [] n = 12 -> Rejected("DuplicatePropertyPath")
                  [] n = 14 -> Rejected("DuplicatePropertyPath")
                  [] n = 16 -> Rejected("ConfigurationLimitExceeded")
                  [] n = 17 -> Rejected("InputNodeLimitExceeded")
                  [] n = 20 /\ fmt = "Cdk" -> Rejected("ConfigurationLimitExceeded")
                  [] NumericByteReplayCall(n, fmt) /\ n \in {NumericByteReplayStart(fmt) + 2,
                                                            NumericByteReplayStart(fmt) + 5,
                                                            ExpandingNumericReplayStart(fmt) + 2} ->
                         Rejected("ConfigurationLimitExceeded")
                  [] PlaintextReplayCall(n, fmt) /\ (n = PlaintextReplayStart + 3 \/ PlaintextQuotaBelow(n)) ->
                         Rejected("ConfigurationLimitExceeded")
                  [] RootTransformCall(n, fmt) \/ (TransformReplayCall(n, fmt) /\ n = TransformReplayStart(fmt) + 1) ->
                         Rejected("MalformedSource")
                  [] OTHER -> [tag |-> "ok", rows |-> OracleRows(n, fmt)]]

Reasons == {"UnsupportedExpression", "NestingLimitExceeded", "InvalidDeclaration"}
ConfigErrors == {"InvalidResourceType", "InvalidPropertyPath", "DuplicatePropertyPath",
                 "ConfigurationLimitExceeded", "InputNodeLimitExceeded", "MalformedSource"}

ReadingTypeOK(reading) ==
    CASE reading.tag = "known" ->
             IF reading.typed \in {"Sensitive", "SensitiveNull"} THEN DOMAIN reading = {"tag", "typed"}
             ELSE /\ reading.typed \in {"String", "Boolean", "Number", "Array", "Object"}
                  /\ DOMAIN reading = {"tag", "typed", "payload"}
      [] reading.tag = "unknown" -> DOMAIN reading = {"tag", "reason"}
      [] reading.tag = "lookup-error" -> DOMAIN reading = {"tag", "error"}
      [] OTHER -> /\ reading.tag \in {"explicit-null", "absent"}
                  /\ DOMAIN reading = {"tag"}

TypeOK ==
    /\ format \in Formats
    /\ Len(history) = Len(published)
    /\ Len(history) \in 0..Attempts(format)
    /\ Len(pending) \in 0..2
    /\ \A i \in DOMAIN history :
           /\ history[i].call = i
           /\ published[i].call = i
           /\ history[i].artifact = ArtifactId
           /\ published[i].artifact = history[i].artifact
           /\ LET input == history[i].input
              IN /\ input.source = format
                 /\ DirectInput(input) = (HclFamily(format) /\ ~HclStateCall(i, format))
                 /\ IF DirectInput(input) THEN
                        /\ DOMAIN input = {"source", "resourceType", "properties"}
                        /\ DOMAIN input.properties \subseteq {DirectPropertyOrder[j] : j \in DOMAIN DirectPropertyOrder}
                    ELSE /\ input.nodeCount \in 1..(MaxInputNodes + 1)
                         /\ ("Transform" \in DOMAIN input) = RootTransformCall(i, format)
                         /\ IF "sharedStackCount" \in DOMAIN input THEN
                                /\ CdkAliasCall(i, input.source)
                                /\ input.sharedStackCount = 32
                                /\ Len(input.declarations) = 2
                            ELSE /\ ~CdkAliasCall(i, input.source)
                                 /\ Len(input.declarations) \in 1..2
                 /\ SourceRowsWellFormed(input)
                 /\ \A row \in DOMAIN InputRows(input) :
                        LET projected == ProjectDeclaration(InputRows(input)[row], input.source)
                        IN /\ (projected.evidence = "raw") = DirectInput(input)
                           /\ (projected.evidence = "state") = HclStateCall(i, format)
                           /\ CASE projected.evidence = "transform" -> projected.entries = <<>>
                                 [] projected.evidence = "state" -> Len(projected.entries) \in 0..4
                                 [] PulumiEnvelopeCall(i, format) -> Len(projected.entries) \in 1..8
                                 [] OTHER -> Len(projected.entries) \in 1..4
           /\ LET result == published[i].result
              IN CASE result.tag = "rejected" ->
                         /\ DOMAIN result = {"tag", "error"}
                         /\ result.error \in ConfigErrors
                   [] OTHER ->
                         /\ result.tag = "ok"
                         /\ DOMAIN result = {"tag", "rows"}
                         /\ Len(result.rows) \in (IF DirectInput(history[i].input) THEN {1} ELSE 1..2)
                         /\ \A row \in DOMAIN result.rows :
                                LET observed == result.rows[row]
                                IN /\ DOMAIN observed = {"declarationId", "resourceType", "readings"}
                                   /\ DOMAIN observed.readings = LookupPaths
                                   /\ \A q \in LookupPaths : ReadingTypeOK(observed.readings[q])

InputIsCarriedUnchanged ==
    \A i \in DOMAIN history :
        /\ history[i] = Request(i, format)
        /\ history[i].input.source = format

PublishedMatchesOracle ==
    \A i \in DOMAIN published : published[i] = OracleCall(i, format)

Accepted(i) == published[i].result.tag = "ok"
ObservedRow(i, row) == published[i].result.rows[row]
ReadRow(i, row, query) == ObservedRow(i, row).readings[query]
Read(i, query) == ReadRow(i, 1, query)

DeclarationIdentityIsPreserved ==
    \A i \in DOMAIN published :
        LET input == history[i].input
        IN (~DirectInput(input) /\ Accepted(i)) =>
            /\ DOMAIN published[i].result.rows = DOMAIN input.declarations
            /\ \A row \in DOMAIN input.declarations :
                   ObservedRow(i, row).declarationId = input.declarations[row].declarationId

PreviewProjectionParity ==
    \A i \in DOMAIN published, fmt \in Formats :
        i <= Attempts(fmt) => NormalizeRequest(Request(i, fmt)) = OracleCall(i, fmt)

LookupMatchesCanonicalPath ==
    \A i \in DOMAIN published :
        Accepted(i) => \A row \in DOMAIN published[i].result.rows :
            /\ ReadRow(i, row, SettingPath) = ReadRow(i, row, SettingAlias)
            /\ ReadRow(i, row, ExtraPath) = ReadRow(i, row, ExtraAlias)
            /\ ReadRow(i, row, InvalidPath) = LookupError("InvalidPropertyPath")

UnknownRetainsReason ==
    \A i \in DOMAIN published :
        Accepted(i) => \A row \in DOMAIN published[i].result.rows, q \in LookupPaths :
            LET reading == ReadRow(i, row, q)
            IN reading.tag = "unknown" =>
                /\ reading.reason \in Reasons
                /\ DOMAIN reading = {"tag", "reason"}

NoStaleValueAfterAdverse ==
    \A i \in DOMAIN published \cap {3, 7} :
        /\ Accepted(i - 1)
        /\ Accepted(i)
        /\ Read(i - 1, SettingPath).tag = "known"
        /\ Read(i, SettingPath).tag = "unknown"
        /\ Read(i, SettingPath) # Read(i - 1, SettingPath)

NoPartialPublication ==
    \A i \in DOMAIN published :
        LET input == history[i].input
            result == published[i].result
            rows == InputRows(input)
        IN IF ExceedsInputNodeCap(input) THEN result = Rejected("InputNodeLimitExceeded")
           ELSE IF "Transform" \in DOMAIN input THEN result = Rejected("MalformedSource")
           ELSE IF ~CdkExpansionFits(input) THEN result = Rejected("ConfigurationLimitExceeded")
           ELSE LET work == [row \in DOMAIN rows |-> PrepareSourceRow(ProjectDeclaration(rows[row], input.source), input.source)]
                    capacity == IF DirectInput(input) THEN MaxInputNodes ELSE MaxInputNodes - input.nodeCount
                    failures == {row \in DOMAIN rows : work[row].configuration.tag = "rejected"
                          \/ SumSeq([j \in 1..row |-> work[j].nodes]) > capacity}
                IN IF failures = {} THEN
                       result = [tag |-> "ok", rows |-> [row \in DOMAIN rows |->
                                    ObserveRow(rows[row].declarationId, work[row].configuration)]]
                   ELSE LET failure == work[CHOOSE row \in failures : \A other \in failures : row <= other].configuration
                        IN result = IF failure.tag = "rejected" THEN failure ELSE Rejected("ConfigurationLimitExceeded")

NullDiffersFromOmission ==
    \A i \in DOMAIN published \cap (1..4) :
        /\ Accepted(i)
        /\ Read(i, NullPath) = NullObservation
        /\ Read(i, OtherPath) = AbsentObservation

DepthBoundaryIsExact ==
    /\ (Len(published) >= 6 =>
           /\ Accepted(6)
           /\ FirstRowEntries(history[6].input)[1].value.depth = MaxDepth - 1
           /\ Read(6, SettingPath).tag = "known"
           /\ Read(6, SettingPath).typed = "Array"
           /\ Read(6, SettingPath).payload.depth = MaxDepth - 1)
    /\ (Len(published) >= 7 =>
           /\ Accepted(7)
           /\ FirstRowEntries(history[7].input)[1].value.depth = MaxDepth
           /\ Read(7, SettingPath) = Unknown("NestingLimitExceeded"))

SensitivePayloadIsRedacted ==
    Len(published) >= 8 =>
        /\ Accepted(8)
        /\ Read(8, SettingPath) =
               IF CloudFormationFamily(format) THEN Unknown("UnsupportedExpression")
               ELSE SensitiveObservation
        /\ "payload" \notin DOMAIN Read(8, SettingPath)

InvalidDeclarationIsReasoned ==
    Len(published) >= 9 =>
        /\ Accepted(9)
        /\ Read(9, SettingPath) =
               IF CloudFormationFamily(format) THEN Unknown("InvalidDeclaration")
               ELSE Known("Object", [accepted |-> Known("String", "Enabled"),
                                      malformed |-> Known("String", MalformedReferenceText)])

UnsupportedAfterAcceptedSiblingIsReasoned ==
    Len(published) >= 3 =>
        LET entries == FirstRowEntries(history[3].input)
            aggregate == entries[4].value
            unsupported == aggregate.leaves[5]
            unsupportedProjected == IF HclFamily(format) THEN unsupported
                                  ELSE ProjectPreviewValue(unsupported, format, 1).value
            prepared == PrepareSourceRow(
                ProjectDeclaration(InputRows(history[3].input)[1], format), format)
        IN /\ entries[4] = Entry(ExtraPath, PartialAggregateInput(format))
           /\ aggregate.leaves[1] = ScalarInput
           /\ aggregate.leaves[2] = BooleanInput(TRUE)
           /\ aggregate.leaves[3] = ZeroInput
           /\ aggregate.leaves[4] = NullInput
           /\ NormalizeValue(aggregate.leaves[1], format) = Known("String", "Enabled")
           /\ NormalizeValue(aggregate.leaves[2], format) = Known("Boolean", TRUE)
           /\ NormalizeValue(aggregate.leaves[3], format) = Known("Number", "0.0")
           /\ NormalizeValue(aggregate.leaves[4], format) = NullObservation
           /\ unsupported = UnsupportedInput(format)
           /\ unsupportedProjected = IntrinsicInput
           /\ NormalizeValue(unsupportedProjected, format) = Unknown("UnsupportedExpression")
           /\ NormalizeValue(IF HclFamily(format) THEN aggregate
                             ELSE ProjectPreviewValue(aggregate, format, 0).value, format) =
                  Unknown("UnsupportedExpression")
           /\ (HclFamily(format) => UnsupportedInput(format) = IntrinsicInput)
           /\ ~ExceedsInputNodeCap(history[3].input)
           /\ FixtureInputWithinNodeCap(entries)
           /\ FixtureNormalizedWithinNodeCap(entries, format)
           /\ FixtureWireBytes(entries) <= MaxConfigBytes
           /\ FixtureRenderedBytes(entries) <= MaxConfigBytes
           /\ prepared.configuration.tag = "ok"
           /\ Property(prepared.configuration, ExtraPath) = Unknown("UnsupportedExpression")
           /\ Accepted(3)
           /\ Read(3, ExtraPath) = Unknown("UnsupportedExpression")
           /\ Read(3, ZeroPath) = Known("Number", "0.0")
           /\ Read(3, NullPath) = NullObservation
           /\ published[3].result.tag = "ok"
           /\ published[3].result # Rejected("ConfigurationLimitExceeded")
           /\ published[3].result # Rejected("InputNodeLimitExceeded")
           /\ PublishedMatchesOracle

MalformedLiteralIsReasonedWithoutHardCap ==
    Len(published) >= 9 =>
        LET input == history[9].input
            entry == FirstRowEntries(input)[1]
            malformed == entry.value
            prepared == PrepareSourceRow(ProjectDeclaration(InputRows(input)[1], format), format)
            expected == IF CloudFormationFamily(format) THEN Unknown("InvalidDeclaration")
                       ELSE Known("Object", [accepted |-> Known("String", "Enabled"),
                                             malformed |-> Known("String", MalformedReferenceText)])
        IN /\ entry = Entry(SettingAlias, MalformedAfterScalarInput)
           /\ ~ExceedsInputNodeCap(input)
           /\ FixtureInputWithinNodeCap(FirstRowEntries(input))
           /\ FixtureNormalizedWithinNodeCap(FirstRowEntries(input), format)
           /\ FixtureWireBytes(FirstRowEntries(input)) <= MaxConfigBytes
           /\ FixtureRenderedBytes(FirstRowEntries(input)) <= MaxConfigBytes
           /\ malformed.fields.accepted = ScalarInput
           /\ ProjectPreviewEntries(FirstRowEntries(input), format).entries =
                  FirstRowEntries(input)
           /\ malformed.fields.malformed = Literal(MalformedReferenceText)
           /\ NormalizeValue(malformed.fields.accepted, format) = Known("String", "Enabled")
           /\ NormalizeValue(malformed.fields.malformed, format) =
                  IF CloudFormationFamily(format) THEN Unknown("InvalidDeclaration")
                  ELSE Known("String", MalformedReferenceText)
           /\ prepared.configuration.tag = "ok"
           /\ Property(prepared.configuration, SettingPath) = expected
           /\ published[9].result.tag = "ok"
           /\ published[9].result # Rejected("ConfigurationLimitExceeded")
           /\ published[9].result # Rejected("InputNodeLimitExceeded")
           /\ PublishedMatchesOracle
           /\ Read(9, SettingPath) = expected
           /\ Accepted(9)

NumericProjectionIsExact ==
    /\ \A i \in DOMAIN published \cap (1..4) :
           /\ Accepted(i)
           /\ Read(i, ZeroPath) = Known("Number", "0.0")
           /\ Read(i, SettingPath) =
                  IF i = 3 THEN Unknown("UnsupportedExpression") ELSE Known("Number", "0.5")
    /\ (Len(published) >= 4 =>
           /\ history[4].input = history[1].input
           /\ published[4].result = published[1].result)

ConfigByteCapPrecedesDepthCutoff ==
    /\ (~HclFamily(format) /\ Len(published) >= 7 =>
           /\ LET setting == FirstRowEntries(history[7].input)[1].value
              IN /\ setting.depth = MaxDepth
                 /\ DeepTextBytes(setting.leaves[1]) = MaxConfigBytes
           /\ Accepted(7)
           /\ Read(7, SettingPath) = Unknown("NestingLimitExceeded"))
    /\ (Len(published) >= 16 =>
           /\ LET setting == FirstRowEntries(history[16].input)[1].value
              IN /\ setting.depth = MaxDepth
                 /\ DeepTextBytes(setting.leaves[1]) = MaxConfigBytes + 1
           /\ published[16].result = Rejected("ConfigurationLimitExceeded"))

HclStateAndDirectChargeDifferentBytes ==
    HclFamily(format) =>
        /\ (Len(published) >= 16 =>
               /\ "instance" \in DOMAIN history[16].input.declarations[1]
               /\ published[16].result = Rejected("ConfigurationLimitExceeded"))
        /\ (Len(published) >= 23 =>
               /\ LET row == history[23].input.declarations[1]
                      setting == row.instance.attributes[1].value
                  IN /\ setting.depth = MaxDepth
                     /\ DeepTextBytes(setting.leaves[1]) = MaxConfigBytes
               /\ Accepted(23)
               /\ Read(23, SettingPath) = Unknown("UnsupportedExpression")
               /\ Read(23, OtherPath) = Unknown("UnsupportedExpression"))
        /\ (Len(published) >= 24 =>
               /\ DirectInput(history[24].input)
               /\ LET entries == DirectPropertyEntries(history[24].input.properties)
                  IN /\ entries = history[16].input.declarations[1].instance.attributes
                     /\ DirectEntries(entries) = <<Entry(SettingAlias, DiscardedDepthInput)>>
               /\ Accepted(24)
               /\ Read(24, SettingPath) = Unknown("NestingLimitExceeded")
               /\ Read(24, OtherPath) = AbsentObservation)

InputNodeCapIsExact ==
    LET exact == IF HclFamily(format) THEN 21 ELSE 5
    IN /\ (Len(published) >= exact =>
               /\ history[exact].input.nodeCount = MaxInputNodes
               /\ Accepted(exact))
       /\ (Len(published) >= 17 =>
               /\ history[17].input.nodeCount = MaxInputNodes + 1
               /\ published[17].result = Rejected("InputNodeLimitExceeded"))

AcceptsTwoRows(i, first, second) ==
    /\ Len(history[i].input.declarations) = 2
    /\ Accepted(i)
    /\ Len(published[i].result.rows) = 2
    /\ ReadRow(i, 1, SettingPath) = Known("String", first)
    /\ ReadRow(i, 2, SettingPath) = Known("String", second)

RejectsLateRow(i, prefixText, error) ==
    LET input == history[i].input
    IN /\ Len(input.declarations) = 2
       /\ LET first == NormalizeSourceRow(ProjectDeclaration(input.declarations[1], input.source),
                           input.source)
              second == NormalizeSourceRow(ProjectDeclaration(input.declarations[2], input.source),
                            input.source)
          IN /\ first.tag = "ok"
             /\ Property(first, SettingPath) = Known("String", prefixText)
             /\ second = Rejected(error)
       /\ published[i].result = Rejected(error)

AcceptsTwoStateRows(i) ==
    /\ Len(history[i].input.declarations) = 2
    /\ Accepted(i)
    /\ published[i].result.rows = <<OracleLateStateRow(i, 1), OracleLateStateRow(i, 2)>>

RejectsLateStateRow ==
    LET input == history[14].input
        first == ProjectDeclaration(input.declarations[1], input.source)
        second == ProjectDeclaration(input.declarations[2], input.source)
        prefix == NormalizeSourceRow(first, input.source)
    IN /\ Len(input.declarations) = 2
       /\ input.declarations[1] = history[13].input.declarations[1]
       /\ prefix.tag = "ok"
       /\ ObserveRow(first.declarationId, prefix) = OracleLateStateRow(14, 1)
       /\ NormalizeSourceRow(second, input.source) = Rejected("DuplicatePropertyPath")
       /\ published[14].result = Rejected("DuplicatePropertyPath")

LateDuplicateAliasIsAtomicAndRecovers ==
    IF HclFamily(format) THEN
        /\ (Len(published) >= 13 => AcceptsTwoStateRows(13))
        /\ (Len(published) >= 14 => RejectsLateStateRow)
        /\ (Len(published) >= 15 =>
               /\ AcceptsTwoStateRows(15)
               /\ \A row \in 1..2 : ObservedRow(15, row).declarationId # ObservedRow(13, row).declarationId)
    ELSE /\ (Len(published) >= 13 =>
                 AcceptsTwoRows(13, "RecoveredBeforeMalformedRow", "CompanionBeforeMalformedRow"))
         /\ (Len(published) >= 14 =>
                 RejectsLateRow(14, "ValidPrefixBeforeMalformedRow", "DuplicatePropertyPath"))
         /\ (Len(published) >= 15 =>
                 /\ AcceptsTwoRows(15, "RecoveredAfterMalformedRow", "CompanionAfterMalformedRow")
                 /\ \A row \in 1..2 : ReadRow(15, row, SettingPath) # ReadRow(13, row, SettingPath))

InvalidConfigurationRejects ==
    /\ (Len(published) >= 10 => published[10].result = Rejected("InvalidResourceType"))
    /\ (Len(published) >= 11 =>
           IF HclFamily(format) THEN published[11].result = Rejected("InvalidPropertyPath")
           ELSE RejectsLateRow(11, "ValidPrefixBeforeInvalidPath", "InvalidPropertyPath"))
    /\ (Len(published) >= 12 => published[12].result = Rejected("DuplicatePropertyPath"))
    /\ LET recovery == IF HclFamily(format) THEN 18 ELSE 13
       IN Len(published) >= recovery =>
           /\ Accepted(recovery)
           /\ Read(recovery, SettingPath) = Known("String",
                  IF HclFamily(format) THEN "Recovered" ELSE "RecoveredBeforeMalformedRow")
           /\ Read(recovery, ExtraPath) = AbsentObservation

HclStateDoesNotEstablishConfiguration ==
    HclFamily(format) =>
        /\ (Len(published) >= 20 =>
               /\ Accepted(19)
               /\ Accepted(20)
               /\ history[19].input = history[20].input
               /\ published[19].result = published[20].result
               /\ Read(20, SettingPath) = Known("String", DeclaredBucketSetting)
               /\ Read(20, NullPath) = NullObservation
               /\ Read(20, OtherPath) = AbsentObservation
               /\ Read(20, ArnPath) = AbsentObservation
               /\ Read(20, ProviderIdPath) = AbsentObservation)
        /\ (Len(published) >= 21 =>
               /\ LET row == history[21].input.declarations[1]
                  IN /\ row.instance.id = HclBucketProviderId
                     /\ row.instance.attributes[2] = Entry(ArnPath, Literal(HclBucketArn))
                     /\ row.instance.attributes[3] = Entry(NullPath, NullInput)
                     /\ row.instance.attributes[4] = Entry(ProviderIdPath, Literal(row.instance.id))
                     /\ \A j \in DOMAIN row.instance.attributes :
                            CanonicalPath(row.instance.attributes[j].path) # CanonicalPath(OtherPath)
               /\ Accepted(21)
               /\ ObservedRow(21, 1).declarationId = ObservedRow(20, 1).declarationId
               /\ \A query \in {SettingPath, NullPath, ArnPath, ProviderIdPath, OtherPath} :
                      Read(21, query) = Unknown("UnsupportedExpression"))
        /\ (Len(published) >= 22 =>
               /\ history[22].input = history[19].input
               /\ published[22].result = published[19].result)
        /\ (Len(published) >= HclEmptyStateAttempt =>
               /\ LET i == HclEmptyStateAttempt
                      row == history[i].input.declarations[1]
                  IN /\ row.instance.attributes = <<>>
                     /\ Accepted(i)
                     /\ ObservedRow(i, 1).declarationId = ObservedRow(22, 1).declarationId
                     /\ Read(i, InvalidPath) = LookupError("InvalidPropertyPath")
                     /\ \A query \in LookupPaths \ {InvalidPath} :
                            Read(i, query) = Unknown("UnsupportedExpression"))

TemplatePropertiesTransformRejectsAndReplays ==
    CloudFormationFamily(format) =>
        LET first == TransformReplayStart(format)
            second == first + 1
            replay == first + 2
        IN /\ (Len(published) >= first =>
                   /\ Accepted(first)
                   /\ Read(first, SettingPath) = Known("String", "Recovered")
                   /\ Read(first, ExtraPath) = Unknown("UnsupportedExpression")
                   /\ Read(first, NullPath) = NullObservation
                   /\ Read(first, OtherPath) = AbsentObservation)
           /\ (Len(published) >= second =>
                   /\ history[second].input.declarations[1] = history[first].input.declarations[1]
                   /\ history[second].input.declarations[2].Properties[TransformKey].fields.Name = Literal("AWS::Include")
                   /\ RejectsLateRow(second, "Recovered", "MalformedSource"))
           /\ (Len(published) >= replay =>
                   /\ history[replay].input = history[first].input
                   /\ published[replay].result = published[first].result)

TemplateRootTransformRejectsAndRecovers ==
    CloudFormationFamily(format) =>
        LET root == TransformReplayStart(format) + 3
            control == root + 1
        IN /\ (Len(published) >= root =>
                   /\ history[root].input.Transform = RootTransformName
                   /\ published[root].result = Rejected("MalformedSource"))
           /\ (Len(published) >= control =>
                   /\ history[root].input.declarations = history[control].input.declarations
                   /\ "Transform" \notin DOMAIN history[control].input
                   /\ Accepted(control)
                   /\ Read(control, SettingPath) = Known("String", "Recovered")
                   /\ Read(control, ExtraPath) = Known("Object", [Version |-> Known("String", "2012-10-17")]))

NestedTemplateTransformIsUnknownAndReplays ==
    CloudFormationFamily(format) =>
        LET control == TransformReplayStart(format) + 4
            mixed == control + 1
            replay == mixed + 1
        IN /\ (Len(published) >= mixed =>
                   /\ LET before == FirstRowEntries(history[control].input)[2].value.fields
                          after == FirstRowEntries(history[mixed].input)[2].value.fields
                      IN /\ DOMAIN before = {"Version"}
                         /\ DOMAIN after = {TransformKey, "Version"}
                         /\ after.Version = before.Version
                         /\ after[TransformKey] = IncludeTransform
                   /\ Accepted(mixed)
                   /\ Read(mixed, ExtraPath) = Unknown("UnsupportedExpression")
                   /\ Read(mixed, ExtraPath) # Read(control, ExtraPath)
                   /\ \A path \in {SettingPath, NullPath, OtherPath} :
                          Read(mixed, path) = Read(control, path))
           /\ (Len(published) >= replay =>
                   /\ history[replay].input = history[control].input
                   /\ published[replay].result = published[control].result)

SourceAwareMarkerClassification ==
    Len(published) >= 5 =>
        /\ Accepted(5)
        /\ Read(5, SettingPath) =
               Known("String", IF HclFamily(format) THEN HclExpressionText ELSE IamMarkerText)

PulumiSignedEnvelopeIsValidatedAndRecovers ==
    format = "Pulumi" =>
        /\ (Len(published) >= 19 =>
               /\ Accepted(19)
               /\ Read(19, SettingPath) = Known("Boolean", TRUE)
               /\ Read(19, ExtraPath) = SensitiveObservation
               /\ Read(19, SensitiveNullPath) = SensitiveNullObservation
               /\ Read(19, CdkPayloadPath) = SensitiveObservation
               /\ Read(19, OtherPath) = AbsentObservation)
        /\ (Len(published) >= 20 =>
               /\ Accepted(20)
               /\ \A query \in {SettingPath, ExtraPath, NullPath, SensitiveNullPath, ZeroPath,
                               ArnPath, ProviderIdPath, CdkPayloadPath} :
                      /\ Read(20, query) = Unknown("UnsupportedExpression")
                      /\ Read(20, query) # Read(19, query)
               /\ Read(20, OtherPath) = AbsentObservation)
        /\ (Len(published) >= 21 =>
               /\ Accepted(21)
               /\ Read(21, SettingPath) = Known("Boolean", FALSE)
               /\ Read(21, SettingPath) # Read(19, SettingPath)
               /\ Read(21, ExtraPath) = SensitiveObservation
               /\ Read(21, SensitiveNullPath) = SensitiveNullObservation)
        /\ (Len(published) >= 22 =>
               /\ Accepted(22)
               /\ LET entry == FirstRowEntries(history[22].input)[4]
                  IN /\ entry.path = SensitiveNullPath
                     /\ ProjectPreviewValue(entry.value, format, 0).value = SensitivePayload(SensitivePayload(NullInput))
               /\ Read(22, SettingPath) = NullObservation
               /\ Read(22, ExtraPath) = Unknown("UnsupportedExpression")
               /\ Read(22, NullPath) = Unknown("UnsupportedExpression")
               /\ Read(22, SensitiveNullPath) = SensitiveNullObservation
               /\ Read(22, ZeroPath) = Unknown("UnsupportedExpression")
               /\ Read(22, ProviderIdPath) = Unknown("UnsupportedExpression")
               /\ Read(22, CdkPayloadPath) = SensitiveNullObservation
               /\ Read(22, ArnPath) = Unknown("UnsupportedExpression")
               /\ Read(22, OtherPath) = AbsentObservation)
        /\ (Len(published) >= 23 =>
               /\ history[23].input = history[19].input
               /\ published[23].result = published[19].result)

CdkPositionReading(i, position) ==
    LET representative == CdkRepresentativeOf(position, history[i].input.sharedStackCount)
    IN ReadRow(i, representative, CdkPayloadPath)

CdkAcceptsAliasRepresentatives(i, tailEnabled) ==
    /\ Accepted(i)
    /\ published[i].result.rows = OracleCdkRows(tailEnabled)
    /\ \A position \in 1..33 :
           CdkPositionReading(i, position) = Known("Object",
               [Enabled |-> Known("Boolean", IF position = 33 THEN tailEnabled ELSE TRUE),
                Values |-> [length |-> IF position = 33 THEN 28 ELSE 2043, item |-> NullObservation]])

CdkRepeatedTemplateExpansionIsBoundedAndRecovers ==
    format = "Cdk" =>
        /\ (Len(published) >= 19 =>
               /\ CdkSharedExpansionCost(history[19].input) = 32 * 2047
               /\ CdkTailExpansionCost(history[19].input) = 32
               /\ CdkExpansionCost(history[19].input) = MaxCdkValueNodes
               /\ CdkAcceptsAliasRepresentatives(19, TRUE))
        /\ (Len(published) >= 20 =>
               /\ CdkSharedExpansionCost(history[20].input) = 32 * 2047
               /\ CdkTailExpansionCost(history[20].input) = 33
               /\ CdkExpansionCost(history[20].input) = MaxCdkValueNodes + 1
               /\ published[20].result = Rejected("ConfigurationLimitExceeded"))
        /\ (Len(published) >= 21 =>
               /\ CdkExpansionCost(history[21].input) = MaxCdkValueNodes
               /\ CdkAcceptsAliasRepresentatives(21, FALSE))

PulumiSignedEnvelopeWitness ==
    /\ format = "Pulumi"
    /\ Len(history) = PulumiEnvelopeReplay
    /\ PulumiSignedEnvelopeIsValidatedAndRecovers

CdkRepeatedTemplateExpansionWitness ==
    /\ format = "Cdk"
    /\ Len(history) = 21
    /\ CdkRepeatedTemplateExpansionIsBoundedAndRecovers

ReachesPulumiSignedEnvelope ==
    format = "Pulumi" => <>PulumiSignedEnvelopeWitness

ReachesCdkRepeatedTemplateExpansion ==
    format = "Cdk" => <>CdkRepeatedTemplateExpansionWitness

PulumiComputedMarkerIsUnknownAndRecovers ==
    format = "Pulumi" =>
        /\ (Len(published) >= 3 =>
               /\ FirstRowEntries(history[3].input)[1].value = Literal(PulumiComputedMarker)
               /\ Read(3, SettingPath) = Unknown("UnsupportedExpression")
               /\ NormalizeDeclaredConfiguration(Entries(3, format),
                      RawResourceType(format), format).properties[<<"Settings", "Enabled">>]
                      = Known("String", PulumiComputedMarker))
        /\ (Len(published) >= 4 =>
               /\ Read(4, SettingPath) = Known("Number", "0.5")
               /\ history[4].input = history[1].input
               /\ Read(4, SettingPath) # Read(3, SettingPath))

ComputedMarkerFixtureMatchesSourceEncoding ==
    /\ NormalizeDeclaredConfiguration(ComputedMarkerFixture,
           ExpectedResourceType("Pulumi"), "Pulumi").properties[<<"Settings", "Enabled">>] =
           Known("String", PulumiComputedMarker)
    /\ PreviewBatch([source |-> "Pulumi", nodeCount |-> SmallInputNodes,
                     declarations |-> <<Declaration("Pulumi", RowId("Pulumi", 1),
                         ExpectedResourceType("Pulumi"), ComputedMarkerFixture)>>]).rows[1].readings[SettingPath] =
           Unknown("UnsupportedExpression")
    /\ NormalizeDeclaredConfiguration(ComputedMarkerFixture,
           ExpectedResourceType("Terraform"), "Terraform").properties[<<"Settings", "Enabled">>] =
           Known("String", PulumiComputedMarker)

DynamicReferenceIsUnresolved ==
    Len(published) >= 5 =>
        /\ Accepted(5)
        /\ Read(5, ExtraPath) =
               IF CloudFormationFamily(format) THEN Unknown("UnsupportedExpression")
               ELSE Known("String", DynamicReferenceText)

LiteralTextIsPreserved ==
    \A i \in DOMAIN published :
        Accepted(i) =>
            LET input == history[i].input
            IN \A row \in DOMAIN InputRows(input) :
                LET projected == ProjectDeclaration(InputRows(input)[row], input.source)
                IN projected.evidence # "state" => \A j \in DOMAIN projected.entries :
                    LET entry == projected.entries[j]
                    IN IF entry.value.kind = "literal" THEN
                           (~ReferenceText(entry.value.text, format)
                            /\ ~(format = "Pulumi" /\ entry.value.text = PulumiComputedMarker)) =>
                               ReadRow(i, row, entry.path) = Known("String", entry.value.text)
                       ELSE TRUE

FirstReadIsSuccess ==
    /\ Len(published) >= 1
    /\ Accepted(1)
    /\ FirstRowEntries(history[1].input)[1] = Entry(SettingAlias, ExactHalfInput)
    /\ Read(1, SettingPath) = Known("Number", "0.5")
    /\ Read(1, ExtraPath) = AbsentObservation

SecondReadRepeatsSuccess ==
    /\ Len(published) >= 2
    /\ FirstReadIsSuccess
    /\ history[2].artifact = history[1].artifact
    /\ history[2].input = history[1].input
    /\ published[2].call = published[1].call + 1
    /\ published[2].result = published[1].result

ThirdReadIsAdverse ==
    /\ Len(published) >= 3
    /\ SecondReadRepeatsSuccess
    /\ history[3].artifact = history[2].artifact
    /\ ProjectDeclaration(InputRows(history[3].input)[1], format).resourceType =
           ProjectDeclaration(InputRows(history[2].input)[1], format).resourceType
    /\ FirstRowEntries(history[3].input)[1] = Entry(SettingAlias, AdverseInput(format))
    /\ published[3].call = published[2].call + 1
    /\ Accepted(3)
    /\ ObservedRow(3, 1).declarationId = ObservedRow(2, 1).declarationId
    /\ Read(3, SettingPath) = Unknown("UnsupportedExpression")
    /\ Read(3, ExtraPath) = Unknown("UnsupportedExpression")
    /\ Read(3, SettingPath) # Read(2, SettingPath)
    /\ Read(3, ZeroPath) = Read(2, ZeroPath)
    /\ Read(3, NullPath) = Read(2, NullPath)
    /\ Read(3, OtherPath) = Read(2, OtherPath)

AdverseFollowsSuccessImmediately ==
    /\ (Len(published) >= 1 => FirstReadIsSuccess)
    /\ (Len(published) >= 2 => SecondReadRepeatsSuccess)
    /\ (Len(published) >= 3 => ThirdReadIsAdverse)

Init ==
    /\ history = <<>>
    /\ published = <<>>
    /\ pending = <<>>
    /\ format \in Formats

Publish(request, result) ==
    /\ history' = Append(history, request)
    /\ published' = Append(published, CallResult(request, result))
    /\ pending' = <<>>

Normalize ==
    /\ Len(history) < Attempts(format)
    /\ ~HclLateStateCall(Len(history) + 1, format)
    /\ ~PlaintextQuotaScenarioCall(Len(history) + 1, format)
    /\ LET request == Request(Len(history) + 1, format)
       IN Publish(request, NormalizeRequest(request).result)
    /\ UNCHANGED format

AdvanceStateBatch ==
    /\ HclLateStateCall(Len(history) + 1, format)
    /\ LET request == Request(Len(history) + 1, format)
           rows == request.input.declarations
       IN IF Len(pending) = Len(rows) THEN Publish(request, [tag |-> "ok", rows |-> pending])
          ELSE LET projected == ProjectDeclaration(rows[Len(pending) + 1], format)
                   validated == NormalizeSourceRow(projected, format)
               IN IF validated.tag = "rejected" THEN Publish(request, validated)
                  ELSE /\ pending' = Append(pending, ObserveRow(projected.declarationId, validated))
                       /\ UNCHANGED <<history, published>>
    /\ UNCHANGED format

StateBatchPrefixIsPrivate ==
    pending # <<>> =>
        LET n == Len(history) + 1
        IN /\ HclLateStateCall(n, format)
           /\ Len(published) = n - 1
           /\ Len(pending) <= (IF n = 14 THEN 1 ELSE 2)
           /\ \A row \in DOMAIN pending : pending[row] = OracleLateStateRow(n, row)

StateBatchNeverPublishesPrefix == [][pending' # <<>> => UNCHANGED <<history, published>>]_vars

Idle ==
    /\ Len(history) = Attempts(format)
    /\ Len(published) = Attempts(format)
    /\ pending = <<>>
    /\ UNCHANGED vars

NormalizeQuotaPermutation ==
    /\ Len(history) < Attempts(format)
    /\ PlaintextQuotaScenarioCall(Len(history) + 1, format)
    /\ LET request == Request(Len(history) + 1, format)
       IN Publish(request, NormalizeRequest(request).result)
    /\ UNCHANGED format

Advance == Normalize \/ NormalizeQuotaPermutation \/ AdvanceStateBatch
Next == Advance \/ Idle
Spec == Init /\ [][Next]_vars
        /\ WF_vars(Advance)

Completes ==
    (Len(history) < Attempts(format)) ~>
        (Len(history) = Attempts(format) /\ Len(published) = Attempts(format))

ObservesAll ==
    <>[](Len(history) = Attempts(format)
         /\ Len(published) = Attempts(format)
         /\ PublishedMatchesOracle)

PrefixUnchanged(before, after) ==
    /\ Len(after) >= Len(before)
    /\ \A i \in DOMAIN before : after[i] = before[i]

VisibleNeverRewritten ==
    [][PrefixUnchanged(history, history') /\ PrefixUnchanged(published, published')]_vars

WitnessPrefix(n) ==
    /\ Len(history) = n
    /\ Len(published) = n
    /\ pending = <<>>
    /\ InputIsCarriedUnchanged
    /\ PublishedMatchesOracle
    /\ DeclarationIdentityIsPreserved

Happy == WitnessPrefix(2) /\ SecondReadRepeatsSuccess /\ NumericProjectionIsExact
         /\ LookupMatchesCanonicalPath /\ PreviewProjectionParity
Failure == WitnessPrefix(3) /\ ThirdReadIsAdverse /\ NoStaleValueAfterAdverse
          /\ NumericProjectionIsExact /\ NoPartialPublication /\ PreviewProjectionParity
Edge == WitnessPrefix(4) /\ ThirdReadIsAdverse /\ NullDiffersFromOmission
       /\ Accepted(4) /\ Read(4, SettingPath) = Known("Number", "0.5")
       /\ Read(4, NullPath) = NullObservation /\ Read(4, OtherPath) = AbsentObservation
       /\ NumericProjectionIsExact /\ NoPartialPublication /\ PreviewProjectionParity
LateDuplicateAliasWitness == WitnessPrefix(15) /\ LateDuplicateAliasIsAtomicAndRecovers

UnsupportedAfterAcceptedSiblingWitness ==
    /\ WitnessPrefix(3)
    /\ UnsupportedAfterAcceptedSiblingIsReasoned

MalformedLiteralWitness ==
    /\ WitnessPrefix(9)
    /\ MalformedLiteralIsReasonedWithoutHardCap

HclLateStatePrefixWitness ==
    /\ HclFamily(format)
    /\ Len(history) = 13
    /\ Len(published) = 13
    /\ AcceptsTwoStateRows(13)
    /\ pending = <<OracleLateStateRow(14, 1)>>

HclLateStateRollbackWitness ==
    /\ HclFamily(format)
    /\ WitnessPrefix(14)
    /\ RejectsLateStateRow

NumericTokenBytesAreChargedAndReplay ==
    ~HclFamily(format) =>
        LET first == NumericByteReplayStart(format)
            exact == first + 1
            over == first + 2
            replay == first + 3
        IN /\ (Len(published) >= first =>
                   /\ Accepted(first)
                   /\ Read(first, NumberPath) = Known("Number", "1"))
           /\ (Len(published) >= exact =>
                   /\ FirstRowEntries(history[exact].input) =
                          <<Entry(NumberPath, UnsupportedNumber(MaxConfigBytes - NumberPathBytes))>>
                   /\ Accepted(exact)
                   /\ Read(exact, NumberPath) = Unknown("UnsupportedExpression"))
           /\ (Len(published) >= over =>
                   /\ FirstRowEntries(history[over].input) =
                          <<Entry(NumberPath, UnsupportedNumber(MaxConfigBytes - NumberPathBytes + 1))>>
                   /\ published[over].result = Rejected("ConfigurationLimitExceeded"))
           /\ (Len(published) >= replay =>
                   /\ history[replay].input = history[first].input
                   /\ published[replay].result = published[first].result)
           /\ (Len(published) >= first + 4 =>
                   /\ FirstRowEntries(history[first + 4].input) =
                          <<Entry(NumberPath, PaddedZeroInput(PaddedZeroExactExponentDigits))>>
                   /\ NumberPathBytes + FirstRowEntries(history[first + 4].input)[1].value.bytes = MaxConfigBytes
                   /\ Accepted(first + 4)
                   /\ Read(first + 4, NumberPath) = Known("Number", "0.0"))
           /\ (Len(published) >= first + 5 =>
                   /\ FirstRowEntries(history[first + 5].input) =
                          <<Entry(NumberPath, PaddedZeroInput(PaddedZeroExactExponentDigits + 1))>>
                   /\ NumberPathBytes + FirstRowEntries(history[first + 5].input)[1].value.bytes = MaxConfigBytes + 1
                   /\ published[first + 5].result = Rejected("ConfigurationLimitExceeded"))
           /\ (Len(published) >= first + 6 =>
                   /\ history[first + 6].input = history[first + 4].input
                   /\ published[first + 6].result = published[first + 4].result)

NumericTokenByteReplayWitness ==
    /\ ~HclFamily(format)
    /\ WitnessPrefix(NumericByteReplayStart(format) + 6)
    /\ NumericTokenBytesAreChargedAndReplay

ExpandingNumericTokensUseWireBudget ==
    ~HclFamily(format) =>
        LET first == ExpandingNumericReplayStart(format)
            replay == first + 3
        IN /\ \A i \in DOMAIN published \cap (first..replay) :
                   LET input == history[i].input
                       row == ProjectDeclaration(input.declarations[1], format)
                       entries == row.entries
                       spill == IF i = first + 2 THEN 1 ELSE 0
                   IN /\ entries[1] = Entry(NumberPath, Numeric(IF i = first THEN "1e1" ELSE "1e2", 3))
                      /\ entries[2] = Entry(PadPath, SizedText(16372 + spill))
                      /\ FixtureWireBytes(entries) = MaxConfigBytes + spill
                      /\ FixtureRenderedBytes(entries) = MaxConfigBytes + spill + (IF i = first THEN 1 ELSE 2)
                      /\ IF spill = 1 THEN published[i].result = Rejected("ConfigurationLimitExceeded")
                         ELSE /\ Accepted(i)
                              /\ Read(i, NumberPath) = Known("Number", IF i = first THEN "10.0" ELSE "100.0")
                              /\ Read(i, PadPath) = Known("String", [byte |-> "x", length |-> 16372])
                              /\ NormalizeDirectRow(row, format) = Rejected("ConfigurationLimitExceeded")
           /\ (Len(published) >= replay =>
                   /\ history[replay].input = history[first + 1].input
                   /\ published[replay].result = published[first + 1].result)

ExpandingNumericTokenReplayWitness ==
    /\ ~HclFamily(format)
    /\ WitnessPrefix(NumericByteReplayEnd(format))
    /\ ExpandingNumericTokensUseWireBudget

PlaintextReplayWork(i) == ProjectPreviewEntries(FirstRowEntries(history[i].input), format).nodes
PlaintextReplayRoot(i) == FirstRowEntries(history[i].input)[2].value.fields.plaintext.root

PlaintextMalformedRecoversWithinNodeQuota ==
    format = "Pulumi" =>
        LET first == PlaintextReplayStart
        IN /\ \A i \in DOMAIN published \cap (first..(first + 4)) :
                   /\ history[i].input.nodeCount = MaxInputNodes - 1
                   /\ PlaintextReplayWork(i) = IF i = first + 3 THEN 2 ELSE 1
                   /\ IF i = first + 3 THEN published[i].result = Rejected("ConfigurationLimitExceeded")
                      ELSE /\ Accepted(i)
                           /\ Read(i, SettingPath) = Known("Boolean", TRUE)
                           /\ Read(i, OtherPath) = AbsentObservation
                           /\ Read(i, ExtraPath) = IF i = first + 1 THEN Unknown("UnsupportedExpression")
                                                 ELSE SensitiveObservation
           /\ (Len(published) >= first + 1 =>
                   /\ PlaintextReplayRoot(first + 1) = PlaintextReplayRoot(first)
                   /\ FirstRowEntries(history[first + 1].input)[2].value.fields.plaintext.suffix = ":0")
           /\ \A i \in DOMAIN published \cap {first + 2, first + 4} :
                   /\ history[i].input = history[first].input
                   /\ published[i].result = published[first].result

PlaintextReasonIsPermutationStable ==
    format = "Pulumi" =>
        LET first == PlaintextReplayStart + 5
            control == first + 2
        IN /\ \A i \in DOMAIN published \cap (first..(first + 1)) :
                   /\ Accepted(i)
                   /\ PlaintextReplayWork(i) = 10
                   /\ Read(i, ExtraPath) = Unknown("NestingLimitExceeded")
           /\ (Len(published) >= first + 1 =>
                   /\ LET left == PlaintextReplayRoot(first).members
                          right == PlaintextReplayRoot(first + 1).members
                      IN /\ left # right
                         /\ right = <<left[2], left[1]>>
                   /\ published[first + 1].result = published[first].result)
           /\ (Len(published) >= control =>
                   /\ Accepted(control)
                   /\ PlaintextReplayRoot(control).members = <<PlaintextReplayRoot(first).members[2]>>
                   /\ Read(control, ExtraPath) = Unknown("NestingLimitExceeded")
                   /\ Read(control, ZeroPath) = Unknown("UnsupportedExpression"))

PlaintextQuotaPrecedesDepthInBothOrders ==
    format = "Pulumi" =>
        LET first == PlaintextQuotaReplayStart
        IN /\ \A i \in DOMAIN published \cap (first..PlaintextReplayEnd) :
                   LET below == PlaintextQuotaBelow(i)
                       reversed == ~PlaintextQuotaDeepFirst(i)
                       quota == MaxInputNodes - history[i].input.nodeCount
                       members == PlaintextReplayRoot(i).members
                       pair == PlaintextReplayRoot(first).members
                   IN /\ quota = IF below THEN 7 ELSE 8
                      /\ PlaintextReplayWork(i) = 8
                      /\ pair[1] = Entry("deep", ArrayInput(6, <<Numeric("0", 1)>>))
                      /\ pair[2] = Entry("flat", Numeric("0", 1))
                      /\ members = IF reversed THEN <<pair[2], pair[1]>> ELSE pair
                      /\ IF below THEN
                              published[i].result = Rejected("ConfigurationLimitExceeded")
                         ELSE /\ Accepted(i)
                              /\ Read(i, ExtraPath) = Unknown("NestingLimitExceeded")
                              /\ Read(i, SettingPath) = Known("Boolean", TRUE)
                              /\ Read(i, OtherPath) = AbsentObservation
                              /\ published[i].result = published[first].result
           /\ (Len(published) >= PlaintextReplayEnd =>
                   /\ PlaintextReplayRoot(PlaintextQuotaOrderFailure).members =
                          <<PlaintextReplayRoot(first).members[2], PlaintextReplayRoot(first).members[1]>>
                   /\ PlaintextReplayRoot(PlaintextQuotaOrderRetry).members =
                          PlaintextReplayRoot(first).members
                   /\ published[PlaintextQuotaOrderFailure].result =
                          Rejected("ConfigurationLimitExceeded")
                   /\ Accepted(PlaintextQuotaOrderRetry)
                   /\ Read(PlaintextQuotaOrderRetry, ExtraPath) =
                          Unknown("NestingLimitExceeded")
                   /\ Read(PlaintextQuotaOrderRetry, SettingPath) = Known("Boolean", TRUE)
                   /\ history[PlaintextQuotaOrderRetry].input.nodeCount = MaxInputNodes - 8
                   /\ history[PlaintextQuotaOrderRetry].input = history[first].input
                   /\ published[PlaintextQuotaOrderRetry].result = published[first].result)

PlaintextMalformedRecoveryWitness ==
    /\ format = "Pulumi"
    /\ WitnessPrefix(PlaintextReplayStart + 4)
    /\ PlaintextMalformedRecoversWithinNodeQuota

PlaintextPermutationWitness ==
    /\ format = "Pulumi"
    /\ WitnessPrefix(PlaintextReplayStart + 7)
    /\ PlaintextReasonIsPermutationStable

PlaintextQuotaPermutationWitness ==
    /\ format = "Pulumi"
    /\ WitnessPrefix(PlaintextReplayEnd)
    /\ PlaintextQuotaPrecedesDepthInBothOrders

PlaintextQuotaOrderRecovery ==
    format = "Pulumi" =>
        LET forward == PlaintextQuotaReplayStart + 2
            failure == PlaintextQuotaOrderFailure
            retry == PlaintextQuotaOrderRetry
        IN /\ (Len(published) >= forward =>
                   /\ Accepted(PlaintextQuotaReplayStart)
                   /\ history[forward].input.nodeCount = MaxInputNodes - 7
                   /\ PlaintextQuotaDeepFirst(forward)
                   /\ published[forward].result = Rejected("ConfigurationLimitExceeded"))
           /\ (Len(published) >= failure =>
                   /\ history[failure].input.nodeCount = history[forward].input.nodeCount
                   /\ PlaintextQuotaOrderFailureCall(failure, format)
                   /\ ~PlaintextQuotaDeepFirst(failure)
                   /\ PlaintextReplayRoot(failure).members =
                          <<PlaintextReplayRoot(forward).members[2],
                            PlaintextReplayRoot(forward).members[1]>>
                   /\ PlaintextReplayWork(forward) = 8
                   /\ PlaintextReplayWork(failure) = 8
                   /\ published[failure].result = published[forward].result)
           /\ (Len(published) >= retry =>
                   /\ PlaintextQuotaOrderRetryCall(retry, format)
                   /\ history[retry].input = history[PlaintextQuotaReplayStart].input
                   /\ Accepted(retry)
                   /\ Read(retry, ExtraPath) = Unknown("NestingLimitExceeded")
                   /\ Read(retry, SettingPath) = Known("Boolean", TRUE)
                   /\ published[retry].result = published[PlaintextQuotaReplayStart].result
                   /\ PublishedMatchesOracle)

PlaintextQuotaOrderRecoveryWitness ==
    /\ format = "Pulumi"
    /\ WitnessPrefix(PlaintextReplayEnd)
    /\ PlaintextQuotaOrderRecovery

HclEvidenceReplayWitness == HclFamily(format) /\ WitnessPrefix(22) /\ HclStateDoesNotEstablishConfiguration
HclEmptyStateEvidenceWitness ==
    /\ HclFamily(format)
    /\ WitnessPrefix(HclEmptyStateAttempt)
    /\ HclStateDoesNotEstablishConfiguration
HclByteBoundaryWitness == HclFamily(format) /\ WitnessPrefix(24) /\ HclStateAndDirectChargeDifferentBytes
TemplateTransformReplayWitness ==
    /\ CloudFormationFamily(format)
    /\ WitnessPrefix(TransformReplayEnd(format))
    /\ TemplatePropertiesTransformRejectsAndReplays
    /\ TemplateRootTransformRejectsAndRecovers
    /\ NestedTemplateTransformIsUnknownAndReplays

ReachesHappy == <>Happy
ReachesFailure == <>Failure
ReachesEdge == <>Edge
ReachesUnsupportedAfterAcceptedSibling == <>UnsupportedAfterAcceptedSiblingWitness
ReachesMalformedLiteral == <>MalformedLiteralWitness
ReachesLateDuplicateAlias == <>LateDuplicateAliasWitness
ReachesHclLateStateRollback == HclFamily(format) =>
    /\ <>HclLateStatePrefixWitness
    /\ <>HclLateStateRollbackWitness
    /\ <>LateDuplicateAliasWitness
ReachesNumericTokenByteReplay == ~HclFamily(format) => <>NumericTokenByteReplayWitness
ReachesExpandingNumericTokenReplay == ~HclFamily(format) => <>ExpandingNumericTokenReplayWitness
ReachesPlaintextMalformedRecovery == format = "Pulumi" => <>PlaintextMalformedRecoveryWitness
ReachesPlaintextPermutation == format = "Pulumi" => <>PlaintextPermutationWitness
ReachesPlaintextQuotaPermutation == format = "Pulumi" => <>PlaintextQuotaPermutationWitness
ReachesPlaintextQuotaOrderRecovery ==
    format = "Pulumi" => <>PlaintextQuotaOrderRecoveryWitness
ReachesHclEvidenceReplay == HclFamily(format) => <>HclEvidenceReplayWitness
ReachesHclEmptyStateEvidence == HclFamily(format) => <>HclEmptyStateEvidenceWitness
ReachesHclByteBoundary == HclFamily(format) => <>HclByteBoundaryWitness
ReachesTemplateTransformReplay == CloudFormationFamily(format) => <>TemplateTransformReplayWitness

NotReachedHappy == ~Happy
NotReachedFailure == ~Failure
NotReachedEdge == ~Edge
NotReachedUnsupportedAfterAcceptedSibling == ~UnsupportedAfterAcceptedSiblingWitness
NotReachedMalformedLiteral == ~MalformedLiteralWitness
NotReachedLateDuplicateAlias == ~LateDuplicateAliasWitness
NotReachedExpandingNumericTokenReplay == ~ExpandingNumericTokenReplayWitness
NotReachedPlaintextQuotaPermutation == ~PlaintextQuotaPermutationWitness

=============================================================================
