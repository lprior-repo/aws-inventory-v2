---- MODULE AssessmentAii06 ----
EXTENDS Integers, Sequences, FiniteSets

Phases == 0..11
EachConsumers ==
  [terraform |-> [baseSerial |-> 50, id |-> "terraform-each-id",
                  lineages |-> <<"terraform-each-valid", "terraform-each-invalid",
                                 "terraform-each-recovered", "terraform-each-omitted-recovered">>],
   opentofu |-> [baseSerial |-> 60, id |-> "opentofu-each-id",
                 lineages |-> <<"opentofu-each-valid", "opentofu-each-invalid",
                                "opentofu-each-recovered", "opentofu-each-omitted-recovered">>]]
StateArtifacts == {"state-A", "state-B", "state-sparse", "state-empty",
                  "state-provider-pair", "state-provider-override",
                  "state-skip-destroy-null", "state-deposed"} \cup DOMAIN EachConsumers
Artifacts == {"none"} \cup StateArtifacts
Sources == {"not-supplied", "absent", "present"}
ReadResults == {"not-attempted", "unreadable", "readable"}
ParseResults == {"not-attempted", "invalid", "valid"}
SerialValues == {"serial-0", "serial-1", "serial-2", "serial-3"}
SerialEvidence == {"serial-unknown", "serial-missing"} \cup SerialValues
SerialNumber(serial) ==
  CASE serial = "serial-0" -> 0
    [] serial = "serial-1" -> 1
    [] serial = "serial-2" -> 2
    [] serial = "serial-3" -> 3
CaptureSerial(i) ==
  LET serial == SerialNumber(i.evidence.serial) IN
    IF i.artifact \in DOMAIN EachConsumers
    THEN EachConsumers[i.artifact].baseSerial + serial
    ELSE serial
LineageIds == {"lineage-A", "lineage-B", "lineage-sparse", "lineage-empty",
               "lineage-provider-pair", "lineage-provider-override",
               "lineage-skip-destroy-null", "lineage-deposed",
               "lineage-terraform-dependencies", "lineage-opentofu-dependencies"}
              \cup UNION {{EachConsumers[engine].lineages[step] : step \in 1..4}
                           : engine \in DOMAIN EachConsumers}
LineageEvidence == {"unknown", "missing"} \cup LineageIds
DependencyAddress == "module.child.aws_instance.node"
ModuleSelectedDependencyAddress == "module.net[0].aws_item.a"
ResourceSelectedDependencyAddress == ModuleSelectedDependencyAddress \o "[0]"
IndexedDependencyAddress == "module.child[\"west\"].aws_instance.node[0]"
SignedMaxDependencyAddress == "aws_item.a[9223372036854775807]"
SignedOverflowDependencyAddress == "aws_item.a[9223372036854775808]"
ConfigDependencyAddresses == {DependencyAddress, ModuleSelectedDependencyAddress}
InstanceDependencyAddresses ==
  ConfigDependencyAddresses \cup {ResourceSelectedDependencyAddress, IndexedDependencyAddress,
                                 SignedMaxDependencyAddress}
TerraformProviderSource == "registry.terraform.io/hashicorp/aws"
OpenTofuProviderSource == "registry.opentofu.org/hashicorp/aws"
ExternalProviderSource == "registry.example.org/hashicorp/aws"
ProviderSources == {TerraformProviderSource, OpenTofuProviderSource,
                    ExternalProviderSource}
ProviderResourceIds == {"resource-A", "resource-B", "module-child-resource"}
ProviderScopes == {"resource", "instance"}
ProviderAliases == {"default", "west", "regional", "other"}
ProviderKeys == {"none", "east", "west", "index0"}
ProviderBinding(resource, scope, configuredSource, referenceSource, alias, key) ==
  [resource |-> resource, scope |-> scope, instance |-> "",
   configuredSource |-> configuredSource, referenceSource |-> referenceSource,
   alias |-> alias, key |-> key]
InstanceProviderBinding(instance, source, alias, key) ==
  [ProviderBinding(instance.resource, "instance", source, source, alias, key)
     EXCEPT !.instance = instance.id]
ProviderOverrideInstances ==
  <<[id |-> "b-public-id", resource |-> "resource-A"],
    [id |-> "b-sensitive-id", resource |-> "resource-B"]>>
ProviderOverrideReferences ==
  <<ProviderBinding("resource-A", "resource", OpenTofuProviderSource,
                    OpenTofuProviderSource, "regional", "none"),
    InstanceProviderBinding(ProviderOverrideInstances[1], OpenTofuProviderSource,
                            "regional", "east"),
    ProviderBinding("resource-B", "resource", ExternalProviderSource,
                    ExternalProviderSource, "default", "none")>>
ProviderBindingsFor(instance, references) ==
  LET matches == {index \in 1..Len(references) :
                    references[index].resource = instance.resource}
      overrides == {index \in matches :
                      /\ references[index].scope = "instance"
                      /\ references[index].instance = instance.id}
  IN IF overrides # {} THEN overrides
     ELSE {index \in matches : references[index].scope = "resource"}
ProviderAliasSuffixes == [default |-> "", west |-> ".west", regional |-> ".regional",
                          other |-> ".other"]
ProviderKeySuffixes == [east |-> "[\"east\"]", west |-> "[\"west\"]", index0 |-> "[0]"]
UnkeyedProviderAddress(binding) ==
  binding.referenceSource \o ProviderAliasSuffixes[binding.alias]
KeyedProviderAddress(binding) ==
  UnkeyedProviderAddress(binding) \o ProviderKeySuffixes[binding.key]
ProjectedProviderAddress(binding) ==
  IF binding.key # "none" THEN KeyedProviderAddress(binding)
  ELSE UnkeyedProviderAddress(binding)
ProviderProjection(instances, references) ==
  [index \in 1..Len(instances) |->
     LET candidates == ProviderBindingsFor(instances[index], references) IN
       IF Cardinality(candidates) = 1
       THEN LET selected == CHOOSE candidate \in candidates : TRUE IN
              ProjectedProviderAddress(references[selected])
       ELSE "invalid-provider-address"]
ProviderBindingValid(binding) ==
  /\ binding.resource \in ProviderResourceIds
  /\ binding.scope \in ProviderScopes
  /\ binding.configuredSource \in ProviderSources
  /\ binding.referenceSource \in ProviderSources
  /\ binding.alias \in ProviderAliases
  /\ binding.key \in ProviderKeys
  /\ IF binding.scope = "resource" THEN binding.instance = "" ELSE binding.instance # ""
NumericSensitivityForms == {"bare-number", "typed-number", "typed-number-string"}
NumericSensitivity(form, mantissa, exponent) ==
  [form |-> form, mantissa |-> mantissa, exponent |-> exponent]
NoNumericSensitivity == NumericSensitivity("absent", 0, 0)
NumericPathIndexValid(step) ==
  \/ step = NoNumericSensitivity
  \/ /\ step.form \in NumericSensitivityForms
     /\ \/ /\ step.mantissa = 0
           /\ step.exponent = 1000000000
        \/ /\ step.exponent = 646456992
           /\ step.mantissa \in 1..8
WireToken(tag, text, number, flag) ==
  [tag |-> tag, text |-> text, number |-> number, flag |-> flag]
UnobservedToken == WireToken("unobserved", "", 0, FALSE)
AbsentToken == WireToken("absent", "", 0, FALSE)
NullToken == WireToken("null", "", 0, FALSE)
StringToken(text) == WireToken("string", text, 0, FALSE)
IntegerToken(number) == WireToken("integer", "", number, FALSE)
BooleanToken(flag) == WireToken("boolean", "", 0, flag)
NumberToken(text) == WireToken("number", text, 0, FALSE)
SignedVersionComponents == <<"9223372036854775807", "9223372036854775808">>
SignedBoundaryVersion(position, deltaFromMax) ==
  LET components == [<<"1", "10", "0">> EXCEPT
                       ![position] = SignedVersionComponents[deltaFromMax + 1]]
  IN components[1] \o "." \o components[2] \o "." \o components[3]
AcceptedVersionTexts == {"", "1.10.0"} \cup {SignedBoundaryVersion(position, 0) : position \in 1..3}
TerraformVersionValid(token) ==
  \/ token.tag \in {"absent", "null"}
  \/ /\ token.tag = "string"
     /\ token.text \in AcceptedVersionTexts
TypedOutput(descriptor, value) == [descriptor |-> descriptor, value |-> value]
RepresentableCtyNumberTexts == {"1e400", "+.1e+401", "01.", "8e646456992"}
PrimitiveOutputValid(descriptor, value) ==
  CASE descriptor = "string" -> value.tag \in {"null", "string", "integer", "number", "boolean"}
    [] descriptor = "bool" ->
         \/ value.tag \in {"null", "boolean"}
         \/ /\ value.tag = "string"
            /\ value.text \in {"true", "false", "1", "0"}
    [] descriptor = "number" ->
         \/ value.tag \in {"null", "integer"}
         \/ /\ value.tag \in {"number", "string"}
            /\ value.text \in RepresentableCtyNumberTexts
    [] OTHER -> FALSE
TypedOutputsValid(outputs) ==
  \A index \in 1..Len(outputs) :
    PrimitiveOutputValid(outputs[index].descriptor, outputs[index].value)
DependencyWire(tag, items, number) == [tag |-> tag, items |-> items, number |-> number]
AbsentDependency == DependencyWire("absent", <<>>, 0)
NullDependency == DependencyWire("null", <<>>, 0)
DependencyArray(items) == DependencyWire("array", items, 0)
NoDependencyFields == [dependencies |-> AbsentDependency, depends_on |-> AbsentDependency]
DependencyListValid(value, addresses) ==
  \/ value = AbsentDependency
  \/ /\ value.tag = "array"
     /\ \A index \in 1..Len(value.items) :
          /\ value.items[index].tag = "string"
          /\ value.items[index].text \in addresses
InstanceDependenciesValid(rows) ==
  \A index \in 1..Len(rows) :
    /\ DependencyListValid(rows[index].dependencies, ConfigDependencyAddresses)
    /\ \/ rows[index].depends_on = NullDependency
       \/ DependencyListValid(rows[index].depends_on, InstanceDependencyAddresses)
AttributesWire(tag, id) == [tag |-> tag, values |-> [id |-> id]]
AbsentAttributes == AttributesWire("absent", AbsentToken)

IndexedInstance(address, deposed) ==
  [address |-> address, deposed |-> deposed, identityShape |-> "absent"]
InstanceIdentityShapesValid(wire) ==
  \A index \in 1..Len(wire.indexedInstances) :
    wire.indexedInstances[index].identityShape \in {"absent", "null", "object"}
DeposedStringToken(text, decodedBytes) == WireToken("string", text, decodedBytes, FALSE)
DeposedTokenValid(token) ==
  \/ token.tag \in {"absent", "null"}
  \/ /\ token.tag = "string"
     /\ token.number = (IF token.text = "" THEN 0 ELSE 8)
NormalizedDeposed(token) ==
  IF token.tag = "string" /\ token.text # "" THEN StringToken(token.text) ELSE AbsentToken
IndexedIdentities(wire) ==
  IF wire.indexedInstances = <<>> THEN <<>>
  ELSE [index \in 1..Len(wire.indexedInstances) |->
         LET row == wire.indexedInstances[index] IN
           <<row.address, NormalizedDeposed(row.deposed)>>]
IndexedInstancesValid(wire, count) ==
  IF wire.indexedInstances = <<>> THEN TRUE
  ELSE LET identities == IndexedIdentities(wire) IN
         /\ Len(identities) = count
         /\ Len(wire.providerAddresses) = 1
         /\ \A index \in 1..count : DeposedTokenValid(wire.indexedInstances[index].deposed)
         /\ Cardinality({identities[index] : index \in 1..count}) = count

NoWireEvidence ==
  [instanceDependencies |-> <<>>,
   outputs |-> <<>>,
   attributes |-> AttributesWire("unobserved", UnobservedToken),
   attributesFlat |-> AttributesWire("unobserved", UnobservedToken),
   terraformVersion |-> UnobservedToken,
   resourceEach |-> UnobservedToken,
   privateData |-> UnobservedToken,
   identitySchemaVersion |-> UnobservedToken,
   directId |-> AbsentToken,
   idSensitive |-> FALSE,
   numericPathIndex |-> NoNumericSensitivity,
   createBeforeDestroy |-> UnobservedToken,
   skipDestroy |-> UnobservedToken,
   instanceStatus |-> UnobservedToken,
   indexedInstances |-> <<>>,
   providerAddresses |-> <<>>,
   providerReferences |-> <<>>,
   providerInstances |-> <<>>]
EmptyStateWireEvidence ==
  [NoWireEvidence EXCEPT !.terraformVersion = AbsentToken, !.resourceEach = AbsentToken]
ModernWireEvidence ==
  [instanceDependencies |-> <<[NoDependencyFields EXCEPT
                                  !.dependencies = DependencyArray(<<StringToken(DependencyAddress)>>)]>>,
   outputs |-> <<>>,
   attributes |-> AbsentAttributes,
   attributesFlat |-> AttributesWire("object", StringToken("b-sensitive-id")),
   terraformVersion |-> StringToken("1.10.0"),
   resourceEach |-> AbsentToken,
   privateData |-> StringToken("YWJj"),
   identitySchemaVersion |-> IntegerToken(1),
   directId |-> AbsentToken,
   idSensitive |-> FALSE,
   numericPathIndex |-> NoNumericSensitivity,
   createBeforeDestroy |-> BooleanToken(TRUE),
   skipDestroy |-> BooleanToken(TRUE),
   instanceStatus |-> StringToken(""),
   indexedInstances |-> <<>>,
   providerAddresses |-> <<"registry.terraform.io/hashicorp/aws", "hashicorp/aws.west">>,
   providerReferences |-> <<ProviderBinding("resource-A", "resource",
                                              TerraformProviderSource,
                                              TerraformProviderSource, "default", "none"),
                            ProviderBinding("resource-B", "resource",
                                            TerraformProviderSource,
                                            TerraformProviderSource, "west", "none")>>,
   providerInstances |-> <<>>]
LegacyWriterWireEvidence ==
  [ModernWireEvidence EXCEPT !.terraformVersion = StringToken(""),
                            !.attributesFlat.values.id = StringToken("a-sensitive-id"),
                            !.identitySchemaVersion = AbsentToken,
                            !.createBeforeDestroy = AbsentToken,
                            !.skipDestroy = AbsentToken,
                            !.instanceStatus = AbsentToken,
                            !.providerAddresses = <<"provider.aws",
                                                    "module.child.provider.aws.west">>,
                            !.providerReferences = <<ProviderBinding("resource-A", "resource",
                                                                      TerraformProviderSource,
                                                                      TerraformProviderSource,
                                                                      "default", "none"),
                                                    ProviderBinding("module-child-resource", "resource",
                                                                    TerraformProviderSource,
                                                                    TerraformProviderSource,
                                                                    "west", "none")>>]
SparseWireEvidence ==
  [ModernWireEvidence EXCEPT !.terraformVersion = AbsentToken,
                            !.attributesFlat.values.id = StringToken("sparse-public-id"),
                            !.privateData = AbsentToken,
                            !.identitySchemaVersion = AbsentToken,
                            !.createBeforeDestroy = BooleanToken(FALSE),
                            !.skipDestroy = BooleanToken(FALSE),
                            !.instanceStatus = StringToken("tainted"),
                            !.providerAddresses = <<"registry.terraform.io/hashicorp/aws">>,
                            !.providerReferences =
                              <<ProviderBinding("resource-A", "resource",
                                                TerraformProviderSource,
                                                TerraformProviderSource, "default", "none")>>]
ProviderPairWireEvidence ==
  [ModernWireEvidence EXCEPT
    !.providerAddresses = <<"registry.terraform.io/hashicorp/aws.west",
                            "registry.opentofu.org/hashicorp/aws.west">>,
    !.providerReferences =
      <<ProviderBinding("resource-A", "resource", TerraformProviderSource,
                        TerraformProviderSource, "west", "none"),
        ProviderBinding("resource-B", "resource", OpenTofuProviderSource,
                        OpenTofuProviderSource, "west", "none")>>]
ProviderOverrideWireEvidence ==
  [ModernWireEvidence EXCEPT
    !.providerAddresses = <<>>,
    !.providerReferences = ProviderOverrideReferences,
    !.providerInstances = ProviderOverrideInstances]
SkipDestroyNullWireEvidence ==
  [ModernWireEvidence EXCEPT !.skipDestroy = NullToken]

WireFaults ==
  [flatMap |-> [ModernWireEvidence EXCEPT
                  !.attributesFlat.values.id = IntegerToken(42)],
   versionString |-> [ModernWireEvidence EXCEPT
                        !.terraformVersion = StringToken("1.10.0garbage")],
   versionType |-> [ModernWireEvidence EXCEPT
                      !.terraformVersion = BooleanToken(FALSE)],
   privateEncoding |-> [ModernWireEvidence EXCEPT !.privateData = StringToken("!")],
   privateType |-> [ModernWireEvidence EXCEPT !.privateData = BooleanToken(FALSE)],
   identitySchemaType |-> [ModernWireEvidence EXCEPT
                             !.identitySchemaVersion = StringToken("1")],
   identitySchemaNegative |-> [ModernWireEvidence EXCEPT
                                 !.identitySchemaVersion = IntegerToken(-1)],
   createBeforeDestroy |-> [ModernWireEvidence EXCEPT
                             !.createBeforeDestroy = IntegerToken(42)],
   skipDestroy |-> [ModernWireEvidence EXCEPT !.skipDestroy = IntegerToken(42)],
   instanceStatus |-> [ModernWireEvidence EXCEPT
                        !.instanceStatus = StringToken("ready")],
   unrelatedRegistryHost |-> [ModernWireEvidence EXCEPT
                                !.providerAddresses = <<"registry.example.org/-/aws">>],
   unqualifiedLegacyNamespace |-> [ModernWireEvidence EXCEPT
                                      !.providerAddresses = <<"-/aws">>],
   unrelatedProviderReference |-> [ModernWireEvidence EXCEPT
                                     !.providerReferences[1].configuredSource =
                                       ExternalProviderSource],
   terraformReferenceForOpenTofuHost |-> [ModernWireEvidence EXCEPT
                                            !.providerReferences[1].configuredSource =
                                              OpenTofuProviderSource],
   resourceIndexedProvider |-> [ProviderOverrideWireEvidence EXCEPT
                                  !.providerReferences[2].scope = "resource",
                                  !.providerReferences[2].instance = ""],
   providerConfigurationMismatch |-> [ProviderPairWireEvidence EXCEPT
                                         !.providerReferences[2].configuredSource =
                                           TerraformProviderSource],
   sensitiveIdConflict |-> [ModernWireEvidence EXCEPT
                              !.directId = StringToken("direct-id"),
                              !.attributesFlat.values.id = StringToken("nested-id"),
                              !.idSensitive = TRUE],
   sensitiveIdConflictNoRedaction |-> [ModernWireEvidence EXCEPT
                                         !.directId = StringToken("direct-id"),
                                         !.attributesFlat.values.id = StringToken("nested-id"),
                                         !.idSensitive = FALSE]]
WireFaultEvidence == {WireFaults[fault] : fault \in DOMAIN WireFaults}
WireEvidenceDomain == {NoWireEvidence, EmptyStateWireEvidence, ModernWireEvidence,
                       LegacyWriterWireEvidence, SparseWireEvidence,
                       ProviderPairWireEvidence, ProviderOverrideWireEvidence,
                       SkipDestroyNullWireEvidence} \cup WireFaultEvidence

FlatAttributesValid(attributes) ==
  \/ attributes = AbsentAttributes
  \/ /\ attributes.tag = "object"
     /\ attributes.values.id.tag \in {"absent", "null", "string"}
UnkeyedProviderAddressMatches(address, binding) ==
  \/ /\ address = "provider.aws"
     /\ binding.resource = "resource-A"
     /\ binding.scope = "resource"
     /\ binding.referenceSource = TerraformProviderSource
     /\ binding.alias = "default"
  \/ /\ address = "module.child.provider.aws.west"
     /\ binding.resource = "module-child-resource"
     /\ binding.scope = "resource"
     /\ binding.referenceSource = TerraformProviderSource
     /\ binding.alias = "west"
  \/ /\ address = "registry.terraform.io/hashicorp/aws"
     /\ binding.referenceSource = TerraformProviderSource
     /\ binding.alias = "default"
  \/ /\ address = "registry.terraform.io/hashicorp/aws.west"
     /\ binding.referenceSource = TerraformProviderSource
     /\ binding.alias = "west"
  \/ /\ address = "hashicorp/aws.west"
     /\ binding.referenceSource = TerraformProviderSource
     /\ binding.alias = "west"
  \/ /\ address = "registry.opentofu.org/hashicorp/aws"
     /\ binding.referenceSource = OpenTofuProviderSource
     /\ binding.alias = "default"
  \/ /\ address = "registry.opentofu.org/hashicorp/aws.west"
     /\ binding.referenceSource = OpenTofuProviderSource
     /\ binding.alias = "west"
  \/ /\ address = "registry.opentofu.org/hashicorp/aws.regional"
     /\ binding.referenceSource = OpenTofuProviderSource
     /\ binding.alias = "regional"
  \/ /\ address = "registry.example.org/hashicorp/aws"
     /\ binding.referenceSource = ExternalProviderSource
     /\ binding.alias = "default"
ProviderAddressMatches(address, binding) ==
  IF binding.key = "none"
  THEN UnkeyedProviderAddressMatches(address, binding)
  ELSE /\ address # "invalid-provider-address"
       /\ address = KeyedProviderAddress(binding)
ResourceProviderAddressesValid(addresses, references) ==
  /\ Len(addresses) = Len(references)
  /\ \A index \in 1..Len(addresses) :
       ProviderAddressMatches(addresses[index], references[index])
KeyedProviderAliasValid(binding) == binding.key = "none" \/ binding.alias # "default"
ProviderReferencesValid(references) ==
  /\ Len(references) > 0
  /\ \A index \in 1..Len(references) :
       LET binding == references[index] IN
         /\ ProviderBindingValid(binding)
         /\ binding.referenceSource = binding.configuredSource
         /\ (binding.scope = "resource" => binding.key = "none")
         /\ KeyedProviderAliasValid(binding)
         /\ \A priorIndex \in 1..(index - 1) :
              LET prior == references[priorIndex] IN
                prior.resource = binding.resource =>
                  /\ prior.configuredSource = binding.configuredSource
                  /\ prior.alias = binding.alias
ProviderAddressesValid(wire) ==
  IF wire.providerInstances = <<>>
  THEN ResourceProviderAddressesValid(wire.providerAddresses, wire.providerReferences)
  ELSE LET projection == ProviderProjection(wire.providerInstances, wire.providerReferences) IN
         /\ wire.providerAddresses = <<>>
         /\ \A index \in 1..Len(projection) : projection[index] # "invalid-provider-address"
StringIdentity(token) ==
  IF token.tag = "string" /\ token.text # "" THEN token ELSE AbsentToken
ProviderIdentity(wire) ==
  LET attributes == IF wire.attributes = AbsentAttributes
                     THEN wire.attributesFlat ELSE wire.attributes
  IN StringIdentity(attributes.values.id)
InstanceIdentity(wire) ==
  IF wire.directId = AbsentToken THEN ProviderIdentity(wire) ELSE wire.directId
InstanceIdentityValid(wire) ==
  LET nested == ProviderIdentity(wire) IN
    /\ wire.idSensitive \in BOOLEAN
    /\ \/ wire.directId = AbsentToken
       \/ /\ StringIdentity(wire.directId) # AbsentToken
          /\ (nested = AbsentToken \/ wire.directId = nested)
InstanceWireEvidenceValid(wire) ==
  /\ InstanceDependenciesValid(wire.instanceDependencies)
  /\ wire.attributes.tag \in {"absent", "object"}
  /\ FlatAttributesValid(wire.attributesFlat)
  /\ InstanceIdentityValid(wire)
  /\ InstanceIdentityShapesValid(wire)
  /\ NumericPathIndexValid(wire.numericPathIndex)
  /\ \/ wire.privateData.tag \in {"absent", "null"}
     \/ /\ wire.privateData.tag = "string"
        /\ wire.privateData.text \in {"", "YWJj"}
  /\ \/ wire.identitySchemaVersion.tag \in {"absent", "null"}
     \/ /\ wire.identitySchemaVersion.tag = "integer"
        /\ wire.identitySchemaVersion.number >= 0
  /\ wire.createBeforeDestroy.tag \in {"absent", "null", "boolean"}
  /\ wire.skipDestroy.tag \in {"absent", "null", "boolean"}
  /\ \/ wire.instanceStatus.tag = "absent"
     \/ /\ wire.instanceStatus.tag = "string"
        /\ wire.instanceStatus.text \in {"", "tainted"}
  /\ ProviderReferencesValid(wire.providerReferences)
  /\ ProviderAddressesValid(wire)
ResourceEachValid(token) == token.tag \in {"absent", "null", "string"}
WireEvidenceValid(wire, hasInstances) ==
  /\ TerraformVersionValid(wire.terraformVersion)
  /\ ResourceEachValid(wire.resourceEach)
  /\ TypedOutputsValid(wire.outputs)
  /\ IF hasInstances
     THEN InstanceWireEvidenceValid(wire)
     ELSE [wire EXCEPT !.terraformVersion = AbsentToken,
                       !.resourceEach = AbsentToken,
                       !.outputs = <<>>] = EmptyStateWireEvidence
WireEvidenceFor(evidence) ==
  IF evidence.parse = "valid" THEN ModernWireEvidence ELSE NoWireEvidence
MaxBytes == 2
MaxResources == 2
ByteCounts == 0..(MaxBytes + 1)
ResourceCounts == 0..(MaxResources + 1)

ResourceIdsA == <<"a-public-id", "a-sensitive-id">>
SensitiveIdsA == {"a-sensitive-id"}
ResourceIdsB == <<"b-public-id", "b-sensitive-id">>
ExtraResourceId == "sparse-public-id"
ResourceIdsBOverLimit == Append(ResourceIdsB, ExtraResourceId)
SensitiveIdsB == {"b-sensitive-id"}
InvalidSensitiveResourceIds == <<"b-public-id", "b-invalid-sensitive-id">>
InvalidSensitiveIds == {"b-invalid-sensitive-id"}
SparseResourceIds == <<ExtraResourceId>>
DeposedFixtureIds == <<"retired-bucket", "current-bucket">>
ValidResourceIds == {"a-public-id", "a-sensitive-id", "b-public-id",
                     "b-sensitive-id", ExtraResourceId}
                    \cup {EachConsumers[engine].id : engine \in DOMAIN EachConsumers}
                    \cup {DeposedFixtureIds[1], DeposedFixtureIds[2]}

ResourceIdSet(ids) == {ids[index] : index \in 1..Len(ids)}
ResourceIdsValid(ids) == ResourceIdSet(ids) \subseteq ValidResourceIds
ObjectKeys == {"x"}
ObjectValues == {"no-state-value", "a-value", "b-value", "typed-null"}
NoObjectEvidence == [present |-> {}, values |-> [x |-> "no-state-value"]]
DenseObjectEvidenceA == [present |-> ObjectKeys, values |-> [x |-> "a-value"]]
DenseObjectEvidenceB == [present |-> ObjectKeys, values |-> [x |-> "b-value"]]
SparseObjectEvidence == [present |-> {}, values |-> [x |-> "typed-null"]]
ObjectEvidenceDomain == {NoObjectEvidence, DenseObjectEvidenceA,
                         DenseObjectEvidenceB, SparseObjectEvidence}
ObjectEvidenceValid(evidence) ==
  /\ evidence \in ObjectEvidenceDomain
  /\ DOMAIN evidence.values = ObjectKeys
  /\ evidence.present \subseteq ObjectKeys
  /\ \A key \in DOMAIN evidence.values : evidence.values[key] \in ObjectValues
ObjectEvidenceFor(e) ==
  IF e.parse = "valid" THEN DenseObjectEvidenceB ELSE NoObjectEvidence

EvidenceType == [source : Sources,
                  read : ReadResults,
                  parse : ParseResults,
                  serial : SerialEvidence,
                  lineage : LineageEvidence,
                  bytes : ByteCounts,
                  resources : ResourceCounts]

NoEvidence == [source |-> "not-supplied",
               read |-> "not-attempted",
               parse |-> "not-attempted",
               serial |-> "serial-unknown",
               lineage |-> "unknown",
               bytes |-> 0,
               resources |-> 0]
ReadFailure == [source |-> "present",
                read |-> "unreadable",
                parse |-> "not-attempted",
                serial |-> "serial-unknown",
                lineage |-> "unknown",
                bytes |-> 0,
                resources |-> 0]
ParseFailure == [source |-> "present",
                 read |-> "readable",
                 parse |-> "invalid",
                 serial |-> "serial-unknown",
                 lineage |-> "unknown",
                 bytes |-> 1,
                 resources |-> 0]
MissingSerial == [source |-> "present",
                  read |-> "readable",
                  parse |-> "valid",
                  serial |-> "serial-missing",
                  lineage |-> "lineage-B",
                  bytes |-> 1,
                  resources |-> 2]
MissingLineage == [source |-> "present",
                   read |-> "readable",
                   parse |-> "valid",
                   serial |-> "serial-0",
                   lineage |-> "missing",
                   bytes |-> 1,
                   resources |-> 2]
ByteLimitExceeded == [source |-> "present",
                      read |-> "readable",
                      parse |-> "valid",
                      serial |-> "serial-1",
                      lineage |-> "lineage-B",
                      bytes |-> MaxBytes + 1,
                      resources |-> 2]
ResourceLimitExceeded == [source |-> "present",
                          read |-> "readable",
                          parse |-> "valid",
                          serial |-> "serial-1",
                          lineage |-> "lineage-B",
                          bytes |-> MaxBytes,
                          resources |-> MaxResources + 1]
AdverseEvidence == {ReadFailure, ParseFailure, MissingSerial, MissingLineage,
                    ByteLimitExceeded, ResourceLimitExceeded}

FileAbsentEvidence == [source |-> "absent",
                       read |-> "not-attempted",
                       parse |-> "not-attempted",
                       serial |-> "serial-unknown",
                       lineage |-> "unknown",
                       bytes |-> 0,
                       resources |-> 0]
ValidStateEvidenceA == [source |-> "present",
                        read |-> "readable",
                        parse |-> "valid",
                        serial |-> "serial-0",
                        lineage |-> "lineage-A",
                        bytes |-> MaxBytes,
                        resources |-> 2]
ValidStateEvidenceB == [source |-> "present",
                        read |-> "readable",
                        parse |-> "valid",
                        serial |-> "serial-1",
                        lineage |-> "lineage-B",
                        bytes |-> MaxBytes,
                        resources |-> 2]
ValidSparseStateEvidence == [source |-> "present",
                             read |-> "readable",
                             parse |-> "valid",
                             serial |-> "serial-2",
                             lineage |-> "lineage-sparse",
                             bytes |-> 1,
                             resources |-> 1]
ValidEmptyStateEvidence == [ValidSparseStateEvidence EXCEPT
                             !.serial = "serial-0",
                             !.lineage = "lineage-empty",
                             !.resources = 0]
ValidProviderPairStateEvidence == [ValidStateEvidenceB EXCEPT
                                    !.lineage = "lineage-provider-pair"]

ResourceIdsFor(e) ==
  IF e.parse = "valid"
  THEN IF e.resources = MaxResources + 1
       THEN ResourceIdsBOverLimit
       ELSE ResourceIdsB
  ELSE <<>>
SensitiveIdsFor(e) ==
  IF e.parse = "valid" THEN SensitiveIdsB ELSE {}
AdverseInput(e) == [artifact |-> "state-B",
                    evidence |-> e,
                    resourceIds |-> ResourceIdsFor(e),
                    sensitiveIds |-> SensitiveIdsFor(e),
                    objectEvidence |-> ObjectEvidenceFor(e),
                    wire |-> WireEvidenceFor(e)]

NoInput == [artifact |-> "none",
            evidence |-> NoEvidence,
            resourceIds |-> <<>>,
            sensitiveIds |-> {},
            objectEvidence |-> NoObjectEvidence,
            wire |-> NoWireEvidence]
FileAbsentInput == [artifact |-> "none",
                    evidence |-> FileAbsentEvidence,
                    resourceIds |-> <<>>,
                    sensitiveIds |-> {},
                    objectEvidence |-> NoObjectEvidence,
                    wire |-> NoWireEvidence]
ValidStateA == [artifact |-> "state-A",
                evidence |-> ValidStateEvidenceA,
                resourceIds |-> ResourceIdsA,
                sensitiveIds |-> SensitiveIdsA,
                objectEvidence |-> DenseObjectEvidenceA,
                wire |-> LegacyWriterWireEvidence]
ValidStateB == [artifact |-> "state-B",
                evidence |-> ValidStateEvidenceB,
                resourceIds |-> ResourceIdsB,
                sensitiveIds |-> SensitiveIdsB,
                objectEvidence |-> DenseObjectEvidenceB,
                wire |-> ModernWireEvidence]
ValidSparseState == [artifact |-> "state-sparse",
                     evidence |-> ValidSparseStateEvidence,
                     resourceIds |-> SparseResourceIds,
                     sensitiveIds |-> {},
                     objectEvidence |-> SparseObjectEvidence,
                     wire |-> SparseWireEvidence]
ValidEmptyState == [artifact |-> "state-empty",
                    evidence |-> ValidEmptyStateEvidence,
                    resourceIds |-> <<>>,
                    sensitiveIds |-> {},
                    objectEvidence |-> NoObjectEvidence,
                    wire |-> EmptyStateWireEvidence]
ValidProviderPairState == [artifact |-> "state-provider-pair",
                            evidence |-> ValidProviderPairStateEvidence,
                            resourceIds |-> ResourceIdsB,
                            sensitiveIds |-> SensitiveIdsB,
                            objectEvidence |-> DenseObjectEvidenceB,
                            wire |-> ProviderPairWireEvidence]
ValidProviderOverrideState == [ValidProviderPairState EXCEPT
                                  !.artifact = "state-provider-override",
                                  !.evidence.lineage = "lineage-provider-override",
                                  !.wire = ProviderOverrideWireEvidence]
ValidSkipDestroyNullState == [ValidStateB EXCEPT
                                !.artifact = "state-skip-destroy-null",
                                !.evidence.lineage = "lineage-skip-destroy-null",
                                !.wire = SkipDestroyNullWireEvidence]
BadRedactedIdInput == [artifact |-> "state-B",
                       evidence |-> ValidStateEvidenceB,
                       resourceIds |-> InvalidSensitiveResourceIds,
                       sensitiveIds |-> InvalidSensitiveIds,
                       objectEvidence |-> DenseObjectEvidenceB,
                       wire |-> ModernWireEvidence]
WireFaultInput(fault) == [ValidStateB EXCEPT !.wire = WireFaults[fault]]
WireFaultInputs == {WireFaultInput(fault) : fault \in DOMAIN WireFaults}
AdverseInputs == {AdverseInput(e) : e \in AdverseEvidence}
                 \cup {BadRedactedIdInput} \cup WireFaultInputs
ValidInputs == {ValidStateA, ValidStateB, ValidSparseState, ValidEmptyState,
                ValidProviderPairState, ValidProviderOverrideState, ValidSkipDestroyNullState}
InputDomain == ValidInputs \cup AdverseInputs \cup {NoInput, FileAbsentInput}

ObjectEvidenceMatches(i) ==
  /\ i.artifact \in StateArtifacts
  /\ i.objectEvidence \in ObjectEvidenceDomain
  /\ (i.artifact = "state-A" => i.objectEvidence = DenseObjectEvidenceA)
  /\ (i.artifact = "state-B" => i.objectEvidence = DenseObjectEvidenceB)
  /\ (i.artifact = "state-sparse" => i.objectEvidence = SparseObjectEvidence)
  /\ (i.artifact \in {"state-empty", "state-deposed"} \cup DOMAIN EachConsumers =>
       i.objectEvidence = NoObjectEvidence)
  /\ (i.artifact = "state-provider-pair" =>
       i.objectEvidence = DenseObjectEvidenceB)
  /\ (i.artifact \in {"state-provider-override", "state-skip-destroy-null"} =>
       i.objectEvidence = DenseObjectEvidenceB)
StateEvidenceValidExceptResourceLimit(i) ==
  /\ i.artifact \in StateArtifacts
  /\ i.evidence.source = "present"
  /\ i.evidence.read = "readable"
  /\ i.evidence.parse = "valid"
  /\ i.evidence.serial \in SerialValues
  /\ i.evidence.lineage \in LineageIds
  /\ i.evidence.bytes \leq MaxBytes
  /\ i.evidence.resources = Len(i.resourceIds)
  /\ ResourceIdsValid(i.resourceIds)
  /\ i.sensitiveIds \subseteq ResourceIdSet(i.resourceIds)
  /\ WireEvidenceValid(i.wire, Len(i.resourceIds) > 0)
  /\ Len(i.wire.instanceDependencies) <= i.evidence.resources
  /\ IndexedInstancesValid(i.wire, Len(i.resourceIds))
  /\ (i.wire.providerInstances # <<>> =>
       i.resourceIds = [index \in 1..Len(i.wire.providerInstances) |->
                          i.wire.providerInstances[index].id])
  /\ ObjectEvidenceValid(i.objectEvidence)
  /\ ObjectEvidenceMatches(i)
StateEvidenceComplete(i) ==
  /\ i.evidence.resources \leq MaxResources
  /\ StateEvidenceValidExceptResourceLimit(i)

PreviewId(i, index) ==
  IF index < Len(i.resourceIds)
  THEN IF i.resourceIds[index] \in i.sensitiveIds THEN "" ELSE i.resourceIds[index]
  ELSE LET modeledId == InstanceIdentity(i.wire) IN
         IF modeledId = AbsentToken \/ modeledId.text \in i.sensitiveIds \/ i.wire.idSensitive
         THEN "" ELSE modeledId.text
PreviewIds(i, excluded) ==
  LET ids == [index \in 1..Len(i.resourceIds) |->
                IF index \in excluded THEN "" ELSE PreviewId(i, index)]
  IN SelectSeq(ids, LAMBDA id: id # "")
PreviewProviders(wire, identities) ==
  IF identities # <<>>
  THEN [index \in 1..Len(identities) |-> wire.providerAddresses[1]]
  ELSE IF wire.providerInstances # <<>>
       THEN ProviderProjection(wire.providerInstances, wire.providerReferences)
       ELSE wire.providerAddresses
CompleteResultFor(i) ==
  LET visibleIds == PreviewIds(i, {})
      identities == IndexedIdentities(i.wire)
      deposedRows == {index \in 1..Len(identities) : identities[index][2] # AbsentToken}
  IN [coverage |-> "complete",
      failureKind |-> "none",
      unobservedReason |-> "none",
      preview |-> [tag |-> "published",
                   artifact |-> i.artifact,
                   lineageSerial |-> <<i.evidence.lineage, CaptureSerial(i)>>,
                   resources |-> i.evidence.resources,
                   instanceIdentities |-> identities,
                   lookupIds |-> IF deposedRows = {} THEN visibleIds ELSE PreviewIds(i, deposedRows),
                   debugIds |-> visibleIds,
                   providerAddresses |-> PreviewProviders(i.wire, identities)]]
ExactProviderPairResult == CompleteResultFor(ValidProviderPairState)
ExactRecoveryResult ==
  [coverage |-> "complete",
   failureKind |-> "none",
   unobservedReason |-> "none",
   preview |-> [tag |-> "published",
                artifact |-> "state-B",
                lineageSerial |-> <<"lineage-B", 1>>,
                resources |-> 2,
                instanceIdentities |-> <<>>,
                lookupIds |-> <<"b-public-id">>,
                debugIds |-> <<"b-public-id">>,
                providerAddresses |-> <<"registry.terraform.io/hashicorp/aws",
                                        "hashicorp/aws.west">>]]
CompleteResults == {CompleteResultFor(i) : i \in ValidInputs}
NoPreview == [tag |-> "absent",
              artifact |-> "none",
              lineageSerial |-> <<"unknown", 0>>,
              resources |-> 0,
              instanceIdentities |-> <<>>,
              lookupIds |-> <<>>,
              debugIds |-> <<>>,
              providerAddresses |-> <<>>]
ExactEmptyResult ==
  [coverage |-> "complete",
   failureKind |-> "none",
   unobservedReason |-> "none",
   preview |-> [tag |-> "published",
                artifact |-> "state-empty",
                lineageSerial |-> <<"lineage-empty", 0>>,
                resources |-> 0,
                instanceIdentities |-> <<>>,
                lookupIds |-> <<>>,
                debugIds |-> <<>>,
                providerAddresses |-> <<>>]]
FailedResult ==
  [coverage |-> "failed", failureKind |-> "unspecified",
   unobservedReason |-> "none", preview |-> NoPreview]
MalformedStateResult == [FailedResult EXCEPT !.failureKind = "malformed-state"]
InvalidIdentityResult == [FailedResult EXCEPT !.failureKind = "invalid-identity"]
UnobservedResult(reason) ==
  [coverage |-> "unobserved", failureKind |-> "none",
   unobservedReason |-> reason, preview |-> NoPreview]
NotSuppliedResult == UnobservedResult("not-supplied")
FileAbsentResult == UnobservedResult("file-absent")
ResultDomain == CompleteResults \cup {FailedResult, MalformedStateResult,
                                    NotSuppliedResult, FileAbsentResult}

RejectionFor(i) ==
  CASE i.evidence.parse = "valid" /\ (\/ ~TerraformVersionValid(i.wire.terraformVersion)
                                      \/ ~ResourceEachValid(i.wire.resourceEach)
                                      \/ ~TypedOutputsValid(i.wire.outputs)
                                      \/ ~InstanceIdentityShapesValid(i.wire)
                                      \/ ~InstanceDependenciesValid(i.wire.instanceDependencies)
                                      \/ ~NumericPathIndexValid(i.wire.numericPathIndex)) ->
         MalformedStateResult
    [] ~IndexedInstancesValid(i.wire, Len(i.resourceIds)) -> InvalidIdentityResult
    [] (\E index \in 1..Len(i.wire.providerReferences) :
          ~KeyedProviderAliasValid(i.wire.providerReferences[index])) -> InvalidIdentityResult
    [] OTHER -> FailedResult

ResultFor(i) ==
  CASE i.evidence.source = "not-supplied" -> NotSuppliedResult
    [] i.evidence.source = "absent" -> FileAbsentResult
    [] OTHER -> IF StateEvidenceComplete(i)
                THEN CompleteResultFor(i)
                ELSE RejectionFor(i)

Call(i) == [input |-> i, output |-> ResultFor(i)]
SuccessCallA == Call(ValidStateA)
SuccessCallB == Call(ValidStateB)
SuccessCallSparse == Call(ValidSparseState)

VARIABLES phase, input, output, history

vars == <<phase, input, output, history>>

Init ==
  /\ phase = 0
  /\ input = NoInput
  /\ output = NotSuppliedResult
  /\ history = <<>>

AcceptFirst ==
  /\ phase = 0
  /\ phase' = 1
  /\ input' = ValidStateA
  /\ output' = ResultFor(ValidStateA)
  /\ history' = Append(history, SuccessCallA)

AcceptRepeat ==
  /\ phase = 1
  /\ phase' = 2
  /\ input' = ValidStateA
  /\ output' = ResultFor(ValidStateA)
  /\ history' = Append(history, SuccessCallA)

RejectAfterSuccess ==
  /\ phase = 2
  /\ phase' = 3
  /\ \E nextInput \in AdverseInputs :
       LET call == Call(nextInput) IN
         /\ input' = nextInput
         /\ output' = call.output
         /\ history' = Append(history, call)

RecoverAfterRejection ==
  /\ phase = 3
  /\ phase' = 4
  /\ input' = ValidStateB
  /\ output' = ResultFor(ValidStateB)
  /\ history' = Append(history, SuccessCallB)

BoundaryAbsent ==
  /\ phase = 4
  /\ phase' = 5
  /\ input' = NoInput
  /\ output' = ResultFor(NoInput)
  /\ history' = Append(history, Call(NoInput))

BoundaryFileAbsent ==
  /\ phase = 5
  /\ phase' = 6
  /\ input' = FileAbsentInput
  /\ output' = ResultFor(FileAbsentInput)
  /\ history' = Append(history, Call(FileAbsentInput))

AcceptSparseState ==
  /\ phase = 6
  /\ phase' = 7
  /\ input' = ValidSparseState
  /\ output' = ResultFor(ValidSparseState)
  /\ history' = Append(history, SuccessCallSparse)

AcceptEmptyState ==
  /\ phase = 7
  /\ phase' = 8
  /\ input' = ValidEmptyState
  /\ output' = ResultFor(ValidEmptyState)
  /\ history' = Append(history, Call(ValidEmptyState))

AcceptProviderPair ==
  /\ phase = 8
  /\ phase' = 9
  /\ input' = ValidProviderPairState
  /\ output' = ResultFor(ValidProviderPairState)
  /\ history' = Append(history, Call(ValidProviderPairState))

AcceptProviderOverride ==
  /\ phase = 9
  /\ phase' = 10
  /\ input' = ValidProviderOverrideState
  /\ output' = ResultFor(ValidProviderOverrideState)
  /\ history' = Append(history, Call(ValidProviderOverrideState))

AcceptSkipDestroyNull ==
  /\ phase = 10
  /\ phase' = 11
  /\ input' = ValidSkipDestroyNullState
  /\ output' = ResultFor(ValidSkipDestroyNullState)
  /\ history' = Append(history, Call(ValidSkipDestroyNullState))

Terminal ==
  /\ phase = 11
  /\ UNCHANGED vars

Next == AcceptFirst \/ AcceptRepeat \/ RejectAfterSuccess \/ RecoverAfterRejection
        \/ BoundaryAbsent         \/ BoundaryFileAbsent \/ AcceptSparseState \/ AcceptEmptyState
        \/ AcceptProviderPair \/ AcceptProviderOverride \/ AcceptSkipDestroyNull
        \/ Terminal
Spec == Init /\ [][Next]_vars

CallRecords == {Call(i) : i \in InputDomain}

TypeOK ==
  /\ phase \in Phases
  /\ input \in InputDomain
  /\ output \in ResultDomain
  /\ Len(history) \in Phases
  /\ \A index \in 1..Len(history) : history[index] \in CallRecords

EvidenceConsistent(e) ==
  /\ e \in EvidenceType
  /\ (e.source \in {"not-supplied", "absent"} =>
       /\ e.read = "not-attempted"
       /\ e.parse = "not-attempted"
       /\ e.serial = "serial-unknown"
       /\ e.lineage = "unknown"
       /\ e.bytes = 0
       /\ e.resources = 0)
  /\ (e.source = "not-supplied" => e.read = "not-attempted")
  /\ (e.source = "present" => e.read \in {"unreadable", "readable"})
  /\ (e.read = "unreadable" =>
       /\ e.parse = "not-attempted"
       /\ e.serial = "serial-unknown"
       /\ e.lineage = "unknown"
       /\ e.bytes = 0
       /\ e.resources = 0)
  /\ (e.read = "readable" =>
       /\ e.source = "present"
       /\ e.parse \in {"invalid", "valid"})
  /\ (e.source = "present" /\ e.parse = "not-attempted"
       => e.read = "unreadable")
  /\ (e.parse = "invalid" =>
       /\ e.read = "readable"
       /\ e.serial = "serial-unknown"
       /\ e.lineage = "unknown"
       /\ e.resources = 0)
  /\ (e.parse = "valid" =>
       /\ e.read = "readable"
       /\ e.serial \in {"serial-missing"} \cup SerialValues
       /\ e.lineage \in {"missing"} \cup LineageIds)

InputEvidenceConsistent ==
  /\ (input.artifact = "none" => input.evidence \in {NoEvidence, FileAbsentEvidence})
  /\ (input.artifact # "none" => input.evidence.source = "present")
  /\ EvidenceConsistent(input.evidence)

WireEvidenceMatchesInput ==
  /\ input.wire \in WireEvidenceDomain
  /\ (input.artifact = "none" => input.wire = NoWireEvidence)
  /\ (input.artifact = "state-A" => input.wire = LegacyWriterWireEvidence)
  /\ (input.artifact = "state-sparse" => input.wire = SparseWireEvidence)
  /\ (input.artifact = "state-empty" => input.wire = EmptyStateWireEvidence)
  /\ (input.artifact = "state-provider-pair" =>
       input.wire = ProviderPairWireEvidence)
  /\ (input.artifact = "state-provider-override" =>
       input.wire = ProviderOverrideWireEvidence)
  /\ (input.artifact = "state-skip-destroy-null" =>
       input.wire = SkipDestroyNullWireEvidence)
  /\ (input.artifact = "state-B" =>
       IF input \in WireFaultInputs
       THEN input.wire \in WireFaultEvidence
       ELSE input.wire = WireEvidenceFor(input.evidence))

InputPayloadConsistent ==
  /\ input.objectEvidence \in ObjectEvidenceDomain
  /\ (input.artifact \in {"none", "state-empty"} =>
       /\ input.resourceIds = <<>>
       /\ input.sensitiveIds = {}
       /\ input.objectEvidence = NoObjectEvidence)
  /\ (input.artifact = "state-A" =>
       /\ input.resourceIds = ResourceIdsA
       /\ input.sensitiveIds = SensitiveIdsA
       /\ input.objectEvidence = DenseObjectEvidenceA)
  /\ (input.artifact = "state-B" =>
       /\ input.objectEvidence = ObjectEvidenceFor(input.evidence)
       /\ (IF input = BadRedactedIdInput
          THEN /\ input.resourceIds = InvalidSensitiveResourceIds
               /\ input.sensitiveIds = InvalidSensitiveIds
          ELSE /\ input.resourceIds = ResourceIdsFor(input.evidence)
               /\ input.sensitiveIds = SensitiveIdsFor(input.evidence)))
  /\ (input.artifact = "state-sparse" =>
       /\ input.resourceIds = SparseResourceIds
       /\ input.sensitiveIds = {}
       /\ input.objectEvidence = SparseObjectEvidence)
  /\ (input.artifact = "state-provider-pair" =>
       /\ input.evidence = ValidProviderPairStateEvidence
       /\ input.resourceIds = ResourceIdsB
       /\ input.sensitiveIds = SensitiveIdsB
       /\ input.objectEvidence = DenseObjectEvidenceB)
  /\ (input.artifact = "state-provider-override" =>
       /\ input.evidence = [ValidProviderPairStateEvidence EXCEPT
                               !.lineage = "lineage-provider-override"]
       /\ input.resourceIds = ResourceIdsB
       /\ input.resourceIds[1] = ProviderOverrideInstances[1].id
       /\ input.resourceIds[2] = ProviderOverrideInstances[2].id
       /\ input.sensitiveIds = SensitiveIdsB
       /\ input.objectEvidence = DenseObjectEvidenceB)
  /\ (input.artifact = "state-skip-destroy-null" =>
       /\ input.evidence = [ValidStateEvidenceB EXCEPT
                               !.lineage = "lineage-skip-destroy-null"]
       /\ input.resourceIds = ResourceIdsB
       /\ input.sensitiveIds = SensitiveIdsB
       /\ input.objectEvidence = DenseObjectEvidenceB)
  /\ input.sensitiveIds \subseteq ResourceIdSet(input.resourceIds)

SourceCoverageContract ==
  LET evidence == input.evidence IN
    /\ (evidence.source = "not-supplied" => output = NotSuppliedResult)
    /\ (evidence.source = "absent" => output = FileAbsentResult)
    /\ (evidence.source = "present" => output.coverage \in {"complete", "failed"})
    /\ (evidence.source = "present" /\
          (\/ evidence.read = "unreadable"
           \/ evidence.parse = "invalid"
           \/ evidence.serial = "serial-missing"
           \/ evidence.lineage = "missing"
           \/ evidence.bytes > MaxBytes
           \/ evidence.resources > MaxResources) => output.coverage = "failed")
    /\ (output.coverage = "complete" =>
          /\ evidence.source = "present"
          /\ evidence.read = "readable"
          /\ evidence.parse = "valid"
          /\ evidence.serial \in SerialValues
          /\ evidence.lineage \in LineageIds
          /\ output.failureKind = "none"
          /\ output.unobservedReason = "none"
          /\ output.preview.tag = "published"
          /\ output.preview.artifact = input.artifact
          /\ output.preview.lineageSerial = <<evidence.lineage, CaptureSerial(input)>>
          /\ output.preview.resources = evidence.resources)

BaselineCoverageContract ==
  /\ (input \in ValidInputs => output.coverage = "complete")
  /\ (input \in AdverseInputs => output.coverage = "failed")

NoUnverifiedPreview ==
  output.coverage # "complete" => output.preview = NoPreview

SparseInputValidated ==
  input.artifact = "state-sparse" =>
    /\ ObjectEvidenceValid(input.objectEvidence)
    /\ WireEvidenceValid(input.wire, TRUE)

SensitiveIdentityOmitted ==
  output.coverage = "complete" =>
    /\ ResourceIdSet(output.preview.lookupIds) \cap input.sensitiveIds = {}
    /\ ResourceIdSet(output.preview.debugIds) \cap input.sensitiveIds = {}

HistorySensitiveIdentityOmitted ==
  \A index \in 1..Len(history) :
    history[index].output.coverage = "complete" =>
      /\ ResourceIdSet(history[index].output.preview.lookupIds)
           \cap history[index].input.sensitiveIds = {}
      /\ ResourceIdSet(history[index].output.preview.debugIds)
           \cap history[index].input.sensitiveIds = {}

SensitiveBeforeRejection ==
  IF phase >= 2
  THEN /\ history[1].output.preview.artifact = "state-A"
       /\ history[1].output.preview.resources = 2
       /\ history[1].output.preview.lookupIds = <<"a-public-id">>
       /\ history[1].output.preview.debugIds = <<"a-public-id">>
       /\ "a-sensitive-id" \notin ResourceIdSet(history[1].output.preview.lookupIds)
       /\ "a-sensitive-id" \notin ResourceIdSet(history[1].output.preview.debugIds)
       /\ history[2].output.preview.artifact = "state-A"
       /\ history[2].output.preview.lookupIds = <<"a-public-id">>
       /\ history[2].output.preview.debugIds = <<"a-public-id">>
       /\ "a-sensitive-id" \notin ResourceIdSet(history[2].output.preview.lookupIds)
       /\ "a-sensitive-id" \notin ResourceIdSet(history[2].output.preview.debugIds)
  ELSE TRUE

SensitiveAtRejection ==
  IF phase >= 3
  THEN /\ history[3].input.artifact = "state-B"
       /\ history[3].input \in AdverseInputs
       /\ (IF history[3].input = BadRedactedIdInput
          THEN /\ history[3].input.resourceIds = InvalidSensitiveResourceIds
               /\ history[3].input.sensitiveIds = InvalidSensitiveIds
          ELSE /\ history[3].input.resourceIds = ResourceIdsFor(history[3].input.evidence)
               /\ history[3].input.sensitiveIds = SensitiveIdsFor(history[3].input.evidence))
       /\ history[3].output.coverage = "failed"
       /\ history[3].output.preview = NoPreview
       /\ history[3].output # history[2].output
  ELSE TRUE

SensitiveAtRecovery ==
  IF phase >= 4
  THEN /\ history[4].input.artifact = "state-B"
       /\ history[4].output.coverage = "complete"
       /\ history[4].output.preview.artifact = "state-B"
       /\ history[4].output.preview.resources = 2
       /\ history[4].output.preview.lineageSerial = <<"lineage-B", 1>>
       /\ history[4].output.preview.lookupIds = <<"b-public-id">>
       /\ history[4].output.preview.debugIds = <<"b-public-id">>
       /\ "b-sensitive-id" \notin ResourceIdSet(history[4].output.preview.lookupIds)
       /\ "b-sensitive-id" \notin ResourceIdSet(history[4].output.preview.debugIds)
  ELSE TRUE

HistoryMatchesCurrent ==
  /\ Len(history) = phase
  /\ IF phase = 0 THEN TRUE
     ELSE /\ history[phase].input = input
          /\ history[phase].output = output

LegacyWriterAccepted(call) ==
  /\ call.input.wire.terraformVersion = StringToken("")
  /\ call.input.wire.providerAddresses = <<"provider.aws", "module.child.provider.aws.west">>
  /\ call.output.coverage = "complete"
  /\ call.output.preview.providerAddresses = <<"provider.aws", "module.child.provider.aws.west">>

RepeatedSuccessHistory ==
  IF Len(history) >= 2
  THEN /\ history[1] = SuccessCallA
       /\ history[2] = SuccessCallA
       /\ LegacyWriterAccepted(history[1])
       /\ LegacyWriterAccepted(history[2])
       /\ history[1].output.preview.artifact = "state-A"
       /\ history[1].output.preview.resources = 2
       /\ history[1].output.preview.lookupIds = <<"a-public-id">>
       /\ history[1].output.preview.debugIds = <<"a-public-id">>
       /\ history[2].output.preview.artifact = "state-A"
       /\ history[2].output.preview.lookupIds = <<"a-public-id">>
       /\ history[2].output.preview.debugIds = <<"a-public-id">>
  ELSE FALSE

ExpectedAdverseResult(i) ==
  IF i \in {WireFaultInput("versionString"), WireFaultInput("versionType")}
  THEN MalformedStateResult ELSE FailedResult

AdverseImmediatelyAfterRepeat ==
  IF Len(history) >= 3
  THEN /\ RepeatedSuccessHistory
       /\ history[3].input \in AdverseInputs
       /\ history[3].output = ExpectedAdverseResult(history[3].input)
       /\ history[3].output.preview = NoPreview
  ELSE FALSE

RecoveryAfterRejectionHistory ==
  IF Len(history) >= 4
  THEN /\ AdverseImmediatelyAfterRepeat
       /\ history[4].input = ValidStateB
       /\ history[4].output = ExactRecoveryResult
  ELSE FALSE

BoundaryHistory ==
  IF phase >= 6
  THEN /\ history[5] = [input |-> NoInput, output |-> NotSuppliedResult]
       /\ history[6] = [input |-> FileAbsentInput, output |-> FileAbsentResult]
  ELSE FALSE

ProviderOverridePublished(result, i) ==
  /\ result.coverage = "complete"
  /\ result.preview.providerAddresses =
       <<"registry.opentofu.org/hashicorp/aws.regional[\"east\"]",
         "registry.example.org/hashicorp/aws">>
  /\ Len(result.preview.providerAddresses) = Len(i.resourceIds)

ScenarioInvariant ==
  /\ (phase = 0 =>
       /\ input = NoInput
       /\ output = NotSuppliedResult
       /\ history = <<>>)
  /\ (phase = 1 =>
       /\ input = ValidStateA
       /\ output = SuccessCallA.output
       /\ history = <<SuccessCallA>>
       /\ LegacyWriterAccepted(history[1]))
  /\ (phase = 2 =>
       /\ input = ValidStateA
       /\ output = SuccessCallA.output
       /\ history = <<SuccessCallA, SuccessCallA>>
       /\ RepeatedSuccessHistory)
  /\ (phase = 3 =>
       /\ input \in AdverseInputs
       /\ AdverseImmediatelyAfterRepeat)
  /\ (phase >= 4 => RecoveryAfterRejectionHistory)
  /\ (phase = 4 =>
       /\ input = ValidStateB
       /\ output = ExactRecoveryResult)
  /\ (phase = 5 =>
       /\ input = NoInput
       /\ output = NotSuppliedResult)
  /\ (phase >= 6 => BoundaryHistory)
  /\ (phase = 7 =>
       /\ input = ValidSparseState
       /\ output = SuccessCallSparse.output
       /\ Len(history) = 7
       /\ history[7] = SuccessCallSparse
       /\ history[7].output.coverage = "complete"
       /\ history[7].input.objectEvidence = SparseObjectEvidence
       /\ ObjectEvidenceValid(history[7].input.objectEvidence)
       /\ history[7].output.preview.artifact = "state-sparse"
       /\ history[7].output.preview.lineageSerial = <<"lineage-sparse", 2>>
       /\ history[7].output.preview.resources = 1
       /\ history[7].output.preview.lookupIds = <<"sparse-public-id">>
       /\ history[7].output.preview.debugIds = <<"sparse-public-id">>)
  /\ (phase = 8 =>
       /\ input = ValidEmptyState
       /\ output = ExactEmptyResult)
  /\ (phase = 9 =>
       /\ input = ValidProviderPairState
       /\ output = ExactProviderPairResult
       /\ history[9] = Call(ValidProviderPairState))
  /\ (phase = 10 =>
       /\ input = ValidProviderOverrideState
       /\ ProviderOverridePublished(output, input)
       /\ input.wire.providerReferences[1].scope = "resource"
       /\ input.wire.providerReferences[1].key = "none"
       /\ input.wire.providerReferences[2].scope = "instance"
       /\ input.wire.providerReferences[2].key = "east"
       /\ input.wire.providerReferences[1].resource = "resource-A"
       /\ input.wire.providerReferences[2].resource = "resource-A"
       /\ input.wire.providerReferences[1].configuredSource =
            OpenTofuProviderSource
       /\ input.wire.providerReferences[2].configuredSource =
            OpenTofuProviderSource
       /\ input.wire.providerReferences[2].referenceSource =
            OpenTofuProviderSource
       /\ input.wire.providerReferences[3].configuredSource =
            ExternalProviderSource
       /\ input.wire.providerReferences[3].referenceSource =
            ExternalProviderSource
       /\ history[10] = Call(ValidProviderOverrideState))
  /\ (phase = 11 =>
       /\ input = ValidSkipDestroyNullState
       /\ input.wire.skipDestroy = NullToken
       /\ output.coverage = "complete"
       /\ ProviderOverridePublished(history[10].output, history[10].input)
       /\ history[11] = Call(ValidSkipDestroyNullState))

AdversePathsEnabled ==
  /\ (phase = 2 =>
       \A badInput \in AdverseInputs :
         ENABLED (Next /\ phase' = 3 /\ input' = badInput))
  /\ (phase = 3 => ENABLED (Next /\ phase' = 4))

Safety ==
  /\ TypeOK
  /\ InputEvidenceConsistent
  /\ InputPayloadConsistent
  /\ WireEvidenceMatchesInput
  /\ SparseInputValidated
  /\ SourceCoverageContract
  /\ BaselineCoverageContract
  /\ NoUnverifiedPreview
  /\ SensitiveIdentityOmitted
  /\ HistorySensitiveIdentityOmitted
  /\ HistoryMatchesCurrent
  /\ ScenarioInvariant
  /\ AdversePathsEnabled
  /\ SensitiveBeforeRejection
  /\ SensitiveAtRejection
  /\ SensitiveAtRecovery

NumericInput(step, ids, serial, idMarked) ==
  [ValidStateB EXCEPT !.evidence.serial = serial,
                      !.resourceIds = ids,
                      !.sensitiveIds = {},
                      !.wire.attributesFlat.values.id = StringToken(ids[2]),
                      !.wire.directId = StringToken(ids[2]),
                      !.wire.idSensitive = idMarked,
                      !.wire.numericPathIndex = step]
NumericScenario(form, idMarked) ==
  LET before == NumericInput(NumericSensitivity(form, 1, 646456992), ResourceIdsB,
                             "serial-1", idMarked)
      neighbor == [before EXCEPT !.wire.numericPathIndex.mantissa = 8]
      rejected == [neighbor EXCEPT !.wire.numericPathIndex.mantissa = 9]
      freshIds == <<ResourceIdsB[1], ExtraResourceId>>
      recovered == NumericInput(NumericSensitivity(form, 0, 1000000000), freshIds,
                                "serial-2", idMarked)
      capture(serial, ids) ==
        LET visible == IF idMarked THEN <<"b-public-id">> ELSE ids IN
          [ExactRecoveryResult EXCEPT !.preview.lineageSerial = <<"lineage-B", serial>>,
                                      !.preview.lookupIds = visible,
                                      !.preview.debugIds = visible]
  IN [inputs |-> <<before, neighbor, rejected, recovered>>,
      outputs |-> <<capture(1, ResourceIdsB), capture(1, ResourceIdsB),
                    MalformedStateResult, capture(2, freshIds)>>]

ProviderFallbackScenario ==
  LET withFallback == [ValidProviderOverrideState EXCEPT
                        !.wire.providerInstances[2].resource = "resource-A",
                        !.wire.providerReferences = SubSeq(@, 1, 2)]
      capture == [ExactRecoveryResult EXCEPT
                    !.preview.artifact = "state-provider-override",
                    !.preview.lineageSerial = <<"lineage-provider-override", 1>>,
                    !.preview.providerAddresses =
                      <<"registry.opentofu.org/hashicorp/aws.regional[\"east\"]",
                        "registry.opentofu.org/hashicorp/aws.regional">>]
  IN [inputs |-> <<withFallback, withFallback>>, outputs |-> <<capture, capture>>]

InstanceOnlyProviderInstances ==
  <<[id |-> "b-public-id", resource |-> "resource-A"],
    [id |-> "b-sensitive-id", resource |-> "resource-A"]>>
InstanceOnlyProviderBefore(source) ==
  [ValidStateB EXCEPT
    !.wire.providerAddresses = <<>>,
    !.wire.providerInstances = InstanceOnlyProviderInstances,
    !.wire.providerReferences =
      <<InstanceProviderBinding(InstanceOnlyProviderInstances[1], source, "regional", "west"),
        InstanceProviderBinding(InstanceOnlyProviderInstances[2], source, "regional", "east")>>]
InstanceOnlyProviderRecovery(source) ==
  LET instance == [id |-> ExtraResourceId, resource |-> "resource-A"] IN
    [ValidStateB EXCEPT
      !.evidence.serial = "serial-2", !.evidence.resources = 1,
      !.resourceIds = <<instance.id>>, !.sensitiveIds = {},
      !.wire.attributesFlat.values.id = StringToken(instance.id),
      !.wire.providerAddresses = <<>>,
      !.wire.providerInstances = <<instance>>,
      !.wire.providerReferences = <<InstanceProviderBinding(instance, source, "regional", "index0")>>]
AliaslessProviderFaultKeys == [aliaslessKey |-> "index0", aliaslessStringKey |-> "east"]
InstanceOnlyProviderScenario(source, fault) ==
  LET before == InstanceOnlyProviderBefore(source)
      recovered == InstanceOnlyProviderRecovery(source)
      aliasless == fault \in DOMAIN AliaslessProviderFaultKeys
      rejected == CASE fault = "mismatchedConfiguration" ->
                         [before EXCEPT !.wire.providerReferences[2].alias = "other"]
                     [] fault = "missingInstance" ->
                         [before EXCEPT !.wire.providerReferences = SubSeq(@, 1, 1)]
                     [] aliasless ->
                         [recovered EXCEPT !.wire.providerReferences[1].alias = "default",
                                           !.wire.providerReferences[1].key = AliaslessProviderFaultKeys[fault]]
      beforeResult == [ExactRecoveryResult EXCEPT
                         !.preview.providerAddresses =
                           <<source \o ".regional[\"west\"]", source \o ".regional[\"east\"]">>]
      recoveryResult == [ExactRecoveryResult EXCEPT
                           !.preview.lineageSerial = <<"lineage-B", 2>>,
                           !.preview.resources = 1,
                           !.preview.lookupIds = <<"sparse-public-id">>,
                           !.preview.debugIds = <<"sparse-public-id">>,
                           !.preview.providerAddresses = <<source \o ".regional[0]">>]
      failure == IF aliasless THEN InvalidIdentityResult ELSE FailedResult
  IN [inputs |-> <<before, rejected, recovered>>,
      outputs |-> <<beforeResult, failure, recoveryResult>>]

IdentityReplayCases == {"explicit-null", "numeric-provider-id", "modern-without-id"}
IdentityReplayInput(before, kind) ==
  CASE kind = "explicit-null" ->
         [before EXCEPT !.wire.attributes =
                          AttributesWire("object", StringToken("b-sensitive-id"))]
    [] kind = "numeric-provider-id" ->
         [before EXCEPT !.wire.attributes = AttributesWire("object", IntegerToken(42)),
                        !.wire.attributesFlat = AbsentAttributes]
    [] kind = "modern-without-id" ->
         [before EXCEPT !.wire.attributes = AttributesWire("object", AbsentToken)]
IdentityReplayResult(serial, ids) ==
  [ExactRecoveryResult EXCEPT !.preview.lineageSerial = <<"lineage-B", serial>>,
                              !.preview.lookupIds = ids,
                              !.preview.debugIds = ids]
IdentityReplayScenario(kind, sensitive) ==
  LET baseline == [ValidStateB EXCEPT !.sensitiveIds = {}, !.wire.idSensitive = sensitive]
      accepted == IdentityReplayInput(baseline, kind)
      rejected == IF kind = "modern-without-id"
                  THEN [accepted EXCEPT !.wire.attributesFlat.values.id = IntegerToken(42)]
                  ELSE [accepted EXCEPT !.wire.directId = NullToken]
      recoveredId == StringToken("sparse-public-id")
      recovered == [baseline EXCEPT !.evidence.serial = "serial-2",
                                    !.resourceIds = <<"a-public-id", "sparse-public-id">>,
                                    !.wire.attributes = AttributesWire("object", recoveredId),
                                    !.wire.directId = IF sensitive THEN recoveredId ELSE AbsentToken]
      publicOnly == <<"b-public-id">>
      beforeIds == IF sensitive THEN publicOnly ELSE ResourceIdsB
      acceptedIds == IF kind = "explicit-null" THEN beforeIds ELSE publicOnly
      recoveryIds == IF sensitive THEN <<"a-public-id">> ELSE <<"a-public-id", "sparse-public-id">>
  IN [inputs |-> <<[baseline EXCEPT !.evidence.serial = "serial-0"],
                   accepted, rejected, recovered>>,
      outputs |-> <<IdentityReplayResult(0, beforeIds), IdentityReplayResult(1, acceptedIds),
                    FailedResult, IdentityReplayResult(2, recoveryIds)>>]

AssetsAddress == "aws_s3_bucket.assets[0]"
LaterAssetsAddress == "aws_s3_bucket.assets[1]"
SingleResourceWire(provider, id, rows) ==
  [SparseWireEvidence EXCEPT
    !.instanceDependencies = <<>>,
    !.attributes = AttributesWire("object", StringToken(id)),
    !.attributesFlat = AbsentAttributes,
    !.createBeforeDestroy = AbsentToken,
    !.skipDestroy = AbsentToken,
    !.instanceStatus = AbsentToken,
    !.indexedInstances = rows,
    !.providerAddresses = <<provider>>,
    !.providerReferences = <<ProviderBinding("resource-A", "resource", provider,
                                             provider, "default", "none")>>]
ExactIndexedCapture(artifact, lineage, serial, providers, ids, lookupIds, identities) ==
  [ExactRecoveryResult EXCEPT
    !.preview.artifact = artifact,
    !.preview.lineageSerial = <<lineage, serial>>,
    !.preview.resources = Len(ids),
    !.preview.instanceIdentities = identities,
    !.preview.lookupIds = lookupIds,
    !.preview.debugIds = ids,
    !.preview.providerAddresses = providers]

DependencyReplayFaults ==
  LET scalar == DependencyWire("integer", <<>>, 42)
      mixed == DependencyArray(<<StringToken(DependencyAddress), BooleanToken(FALSE)>>)
      nonResource == DependencyArray(<<StringToken(IndexedDependencyAddress),
                                       StringToken("module.child.output.endpoint")>>)
      resourceSelected == DependencyArray(<<StringToken(ResourceSelectedDependencyAddress)>>)
      overflow == DependencyArray(<<StringToken(IndexedDependencyAddress),
                                    StringToken(SignedOverflowDependencyAddress)>>)
  IN [scalar |-> [dependencies |-> scalar, depends_on |-> scalar],
      mixed |-> [dependencies |-> mixed, depends_on |-> mixed],
      address |-> [dependencies |-> resourceSelected, depends_on |-> nonResource],
      signedIndex |-> [dependencies |-> resourceSelected, depends_on |-> overflow],
      terraformNull |-> [dependencies |-> NullDependency, depends_on |-> nonResource]]
DependencyReplay(field, lineage, fault) ==
  LET terraform == field = "dependencies"
      provider == IF terraform THEN TerraformProviderSource ELSE OpenTofuProviderSource
      rows == <<IndexedInstance(AssetsAddress, AbsentToken),
                IndexedInstance(LaterAssetsAddress, AbsentToken)>>
      configured == [NoDependencyFields EXCEPT
                       !.dependencies = DependencyArray(<<StringToken(DependencyAddress)>>)]
      moduleSelected == [configured EXCEPT
                           !.dependencies = DependencyArray(<<StringToken(ModuleSelectedDependencyAddress)>>)]
      early == [configured EXCEPT !.depends_on = DependencyArray(<<StringToken(DependencyAddress)>>)]
      late == [moduleSelected EXCEPT
                !.depends_on = DependencyArray(<<StringToken(IndexedDependencyAddress),
                                                  StringToken(SignedMaxDependencyAddress)>>)]
      dependencies == IF terraform THEN <<configured, moduleSelected>> ELSE <<early, late>>
      wire == [SingleResourceWire(provider, ResourceIdsB[2], rows) EXCEPT
                 !.instanceDependencies = dependencies]
      before == [ValidStateB EXCEPT !.evidence.serial = "serial-0",
                                    !.evidence.lineage = lineage,
                                    !.sensitiveIds = {},
                                    !.wire = wire]
      rejected == [before EXCEPT !.wire.instanceDependencies[2][field] = fault]
      recoveredIds == <<ResourceIdsB[1], ExtraResourceId>>
      recoveredField == IF field = "dependencies" THEN DependencyArray(<<>>) ELSE NullDependency
      recovered == [before EXCEPT !.evidence.serial = "serial-1",
                                   !.resourceIds = recoveredIds,
                                   !.wire.attributes.values.id = StringToken(recoveredIds[2]),
                                   !.wire.instanceDependencies[2][field] = recoveredField]
      capture(serial, ids) ==
        ExactIndexedCapture("state-B", lineage, serial, <<provider, provider>>, ids, ids,
                            << <<AssetsAddress, AbsentToken>>, <<LaterAssetsAddress, AbsentToken>> >>)
  IN [inputs |-> <<before, rejected, recovered>>,
      outputs |-> <<capture(0, ResourceIdsB), MalformedStateResult, capture(1, recoveredIds)>>]
DependencyReplayScenario(faults) ==
  LET terraform == DependencyReplay("dependencies", "lineage-terraform-dependencies", faults.dependencies)
      opentofu == DependencyReplay("depends_on", "lineage-opentofu-dependencies", faults.depends_on)
  IN [inputs |-> terraform.inputs \o opentofu.inputs,
      outputs |-> terraform.outputs \o opentofu.outputs]

EachReplayScenario(engine) ==
  LET fixture == EachConsumers[engine]
      provider == IF engine = "terraform" THEN TerraformProviderSource ELSE OpenTofuProviderSource
      ids == <<fixture.id>>
      row == IndexedInstance(AssetsAddress, AbsentToken)
      start == [ValidSparseState EXCEPT !.artifact = engine,
                                        !.resourceIds = ids,
                                        !.objectEvidence = NoObjectEvidence,
                                        !.wire = SingleResourceWire(provider, fixture.id, <<row>>)]
      serials == <<"serial-0", "serial-1", "serial-2", "serial-3">>
      eachTokens == <<StringToken("each-key"), IntegerToken(42), NullToken, AbsentToken>>
      inputs == [step \in 1..4 |->
                   [start EXCEPT !.evidence.serial = serials[step],
                                 !.evidence.lineage = fixture.lineages[step],
                                 !.wire.resourceEach = eachTokens[step],
                                 !.wire.privateData = IF step >= 3 THEN NullToken ELSE AbsentToken,
                                 !.wire.identitySchemaVersion = IF step >= 3 THEN NullToken ELSE AbsentToken,
                                 !.wire.createBeforeDestroy = IF step >= 3 THEN NullToken ELSE AbsentToken]]
      capture(step) == ExactIndexedCapture(engine, fixture.lineages[step], fixture.baseSerial + step - 1,
                                           <<provider>>, ids, ids, << <<AssetsAddress, AbsentToken>> >>)
  IN [inputs |-> inputs,
      outputs |-> <<capture(1), MalformedStateResult, capture(3), capture(4)>>]

DeposedInput(serial, ids, rows) ==
  [ValidStateB EXCEPT !.artifact = "state-deposed",
                      !.evidence.serial = serial,
                      !.evidence.lineage = "lineage-deposed",
                      !.evidence.resources = Len(ids),
                      !.resourceIds = ids,
                      !.sensitiveIds = {},
                      !.objectEvidence = NoObjectEvidence,
                      !.wire = SingleResourceWire(TerraformProviderSource, ids[Len(ids)], rows)]
OpaqueDeposedKey == DeposedStringToken("zzzzzzzz", 8)
ShortDeposedKey == DeposedStringToken("zzzzzzz", 7)
DeposedReplayScenario(rejectedToken) ==
  LET provider == TerraformProviderSource
      lineage == "lineage-deposed"
      retired == IndexedInstance(AssetsAddress, OpaqueDeposedKey)
      current == IndexedInstance(AssetsAddress, DeposedStringToken("", 0))
      before == DeposedInput("serial-0", DeposedFixtureIds, <<retired, current>>)
      rejected == [before EXCEPT !.evidence.serial = "serial-1",
                                  !.wire.indexedInstances[1].deposed = rejectedToken]
      recovered == [before EXCEPT !.evidence.serial = "serial-2",
                                   !.wire.indexedInstances[2].deposed = NullToken]
      retiredIds == <<DeposedFixtureIds[1]>>
      retiredOnly == DeposedInput("serial-3", retiredIds, <<retired>>)
      retainedRetired == <<AssetsAddress, StringToken("zzzzzzzz")>>
      capture(serial) == ExactIndexedCapture("state-deposed", lineage, serial, <<provider, provider>>,
                                             DeposedFixtureIds, <<"current-bucket">>,
                                             <<retainedRetired, <<AssetsAddress, AbsentToken>> >>)
      retiredCapture == ExactIndexedCapture("state-deposed", lineage, 3, <<provider>>, retiredIds,
                                            <<>>, <<retainedRetired>>)
  IN [inputs |-> <<before, rejected, recovered, retiredOnly>>,
      outputs |-> <<capture(0), InvalidIdentityResult, capture(2), retiredCapture>>]

DistinctDeposedAddressScenario ==
  LET provider == TerraformProviderSource
      first == IndexedInstance(AssetsAddress, OpaqueDeposedKey)
      second == IndexedInstance(LaterAssetsAddress, OpaqueDeposedKey)
      before == DeposedInput("serial-0", ResourceIdsB, <<first, second>>)
      rejected == [before EXCEPT !.evidence.serial = "serial-1",
                                  !.wire.indexedInstances[2].address = AssetsAddress]
      freshIds == <<ResourceIdsB[1], ExtraResourceId>>
      recovered == DeposedInput("serial-2", freshIds, <<first, second>>)
      capture(serial, ids) ==
        ExactIndexedCapture("state-deposed", "lineage-deposed", serial,
                            <<provider, provider>>, ids, <<>>,
                            << <<AssetsAddress, StringToken("zzzzzzzz")>>,
                               <<LaterAssetsAddress, StringToken("zzzzzzzz")>> >>)
  IN [inputs |-> <<before, rejected, recovered>>,
      outputs |-> <<capture(0, ResourceIdsB), InvalidIdentityResult, capture(2, freshIds)>>]

MalformedIdentityShapes == {"number", "boolean", "string", "array"}
LateIdentityShapeScenario(malformed) ==
  LET provider == TerraformProviderSource
      first == [IndexedInstance(AssetsAddress, AbsentToken) EXCEPT !.identityShape = "object"]
      late == IndexedInstance(LaterAssetsAddress, AbsentToken)
      recoveredIds == <<ResourceIdsB[1], ExtraResourceId>>
      withShape(serial, shape, ids) ==
        [ValidStateB EXCEPT !.evidence.serial = serial,
                            !.resourceIds = ids,
                            !.sensitiveIds = {},
                            !.wire = SingleResourceWire(provider, ids[2],
                                      <<first, [late EXCEPT !.identityShape = shape]>>)]
      capture(serial, ids) ==
        ExactIndexedCapture("state-B", "lineage-B", serial, <<provider, provider>>, ids, ids,
                            << <<AssetsAddress, AbsentToken>>, <<LaterAssetsAddress, AbsentToken>> >>)
  IN [inputs |-> <<withShape("serial-0", "object", ResourceIdsB),
                   withShape("serial-1", malformed, ResourceIdsB),
                   withShape("serial-2", "null", recoveredIds),
                   withShape("serial-3", "absent", recoveredIds)>>,
      outputs |-> <<capture(0, ResourceIdsB), MalformedStateResult,
                    capture(2, recoveredIds), capture(3, recoveredIds)>>]

NullableVersionScenario ==
  LET rejected == [ValidStateB EXCEPT !.wire.terraformVersion = BooleanToken(FALSE)]
      recovered == [ValidStateB EXCEPT !.wire.terraformVersion = NullToken,
                                      !.evidence.serial = "serial-2"]
      capture == [ExactRecoveryResult EXCEPT !.preview.lineageSerial = <<"lineage-B", 2>>]
  IN [inputs |-> <<ValidStateB, rejected, recovered>>,
      outputs |-> <<ExactRecoveryResult, MalformedStateResult, capture>>]

FreshPublicationInput ==
  [ValidStateB EXCEPT !.evidence.serial = "serial-2", !.resourceIds[1] = ExtraResourceId]
ExactFreshPublication ==
  [ExactRecoveryResult EXCEPT !.preview.lineageSerial = <<"lineage-B", 2>>,
                              !.preview.lookupIds = <<ExtraResourceId>>,
                              !.preview.debugIds = <<ExtraResourceId>>]

SignedVersionReplayScenario(position) ==
  LET before == [ValidStateB EXCEPT
                   !.wire.terraformVersion = StringToken(SignedBoundaryVersion(position, 0))]
      rejected == [before EXCEPT
                     !.wire.terraformVersion = StringToken(SignedBoundaryVersion(position, 1))]
  IN [inputs |-> <<before, rejected, FreshPublicationInput>>,
      outputs |-> <<ExactRecoveryResult, MalformedStateResult, ExactFreshPublication>>]

CoercibleOutputs ==
  <<TypedOutput("string", BooleanToken(FALSE)),
    TypedOutput("string", NumberToken("1e646456993")),
    TypedOutput("bool", BooleanToken(TRUE)),
    TypedOutput("bool", StringToken("true")),
    TypedOutput("bool", StringToken("false")),
    TypedOutput("bool", StringToken("1")),
    TypedOutput("bool", StringToken("0")),
    TypedOutput("number", NumberToken("1e400")),
    TypedOutput("number", StringToken("1e400")),
    TypedOutput("number", StringToken("+.1e+401")),
    TypedOutput("number", StringToken("01."))>>
TypedOutputFault(descriptor, accepted, rejected) ==
  [accepted |-> TypedOutput(descriptor, accepted), rejected |-> TypedOutput(descriptor, rejected)]
TypedOutputReplayFaults ==
  [objectString |-> TypedOutputFault("string", BooleanToken(TRUE), WireToken("object", "", 0, FALSE)),
   arrayString |-> TypedOutputFault("string", IntegerToken(1), WireToken("array", "", 0, FALSE)),
   boolNumber |-> TypedOutputFault("bool", StringToken("1"), IntegerToken(1)),
   boolText |-> TypedOutputFault("bool", StringToken("true"), StringToken("TRUE")),
   quotedOverflow |-> TypedOutputFault("number", StringToken("8e646456992"), StringToken("9e646456992")),
   quotedSyntax |-> TypedOutputFault("number", StringToken("1e400"), StringToken("1e"))]
TypedOutputReplayScenario(fault, empty) ==
  LET accepted == Append(CoercibleOutputs, fault.accepted)
      initial == IF empty THEN ValidEmptyState ELSE ValidStateB
      before == [initial EXCEPT !.wire.outputs = accepted]
      rejected == [before EXCEPT !.wire.outputs[Len(accepted)] = fault.rejected]
      fresh == IF empty THEN [initial EXCEPT !.evidence.serial = "serial-2"]
               ELSE FreshPublicationInput
      recovered == [fresh EXCEPT !.wire.outputs = accepted]
      initialResult == IF empty THEN ExactEmptyResult ELSE ExactRecoveryResult
      recoveryResult == IF empty THEN [ExactEmptyResult EXCEPT !.preview.lineageSerial = <<"lineage-empty", 2>>]
                        ELSE ExactFreshPublication
  IN [inputs |-> <<before, rejected, recovered>>,
      outputs |-> <<initialResult, MalformedStateResult, recoveryResult>>]

FocusedScenarios ==
  {NumericScenario(pair[1], pair[2]) : pair \in NumericSensitivityForms \X BOOLEAN}
    \cup {SignedVersionReplayScenario(position) : position \in 1..3}
    \cup {TypedOutputReplayScenario(TypedOutputReplayFaults[fault], FALSE) : fault \in DOMAIN TypedOutputReplayFaults}
    \cup {TypedOutputReplayScenario(TypedOutputReplayFaults.objectString, TRUE)}
    \cup {InstanceOnlyProviderScenario(OpenTofuProviderSource, fault) :
            fault \in {"mismatchedConfiguration", "missingInstance"}}
    \cup {InstanceOnlyProviderScenario(pair[1], pair[2]) :
            pair \in ProviderSources \X (DOMAIN AliaslessProviderFaultKeys)}
    \cup {LateIdentityShapeScenario(shape) : shape \in MalformedIdentityShapes}
    \cup {IdentityReplayScenario(pair[1], pair[2]) : pair \in IdentityReplayCases \X BOOLEAN}
    \cup {EachReplayScenario(engine) : engine \in DOMAIN EachConsumers}
    \cup {DeposedReplayScenario(token) : token \in {NullToken, ShortDeposedKey}}
    \cup {DependencyReplayScenario(DependencyReplayFaults[fault]) : fault \in DOMAIN DependencyReplayFaults}
    \cup {NullableVersionScenario, ProviderFallbackScenario, DistinctDeposedAddressScenario}
FocusedInputPrefix(scenario) ==
  IF phase > Len(scenario.inputs) THEN FALSE
  ELSE \A index \in 1..phase : history[index].input = scenario.inputs[index]
FocusedOutputPrefix(scenario) ==
  \A index \in 1..phase : history[index].output = scenario.outputs[index]
FocusedAdvance ==
  \E scenario \in FocusedScenarios :
    /\ phase < Len(scenario.inputs)
    /\ FocusedInputPrefix(scenario)
    /\ LET call == Call(scenario.inputs[phase + 1]) IN
         /\ phase' = phase + 1
         /\ input' = call.input
         /\ output' = call.output
         /\ history' = Append(history, call)
FocusedTerminal ==
  /\ \E scenario \in FocusedScenarios :
       /\ phase = Len(scenario.inputs)
       /\ FocusedInputPrefix(scenario)
  /\ UNCHANGED vars
FocusedNext == FocusedAdvance \/ FocusedTerminal
FocusedSpec == Init /\ [][FocusedNext]_vars
FocusedSafety ==
  /\ phase \in 0..6
  /\ HistoryMatchesCurrent
  /\ InputEvidenceConsistent
  /\ SourceCoverageContract
  /\ NoUnverifiedPreview
  /\ \E scenario \in FocusedScenarios :
       /\ FocusedInputPrefix(scenario)
       /\ FocusedOutputPrefix(scenario)
FocusedRecoveryWitness(scenario) ==
  /\ phase = Len(scenario.inputs)
  /\ FocusedInputPrefix(scenario)
  /\ FocusedOutputPrefix(scenario)
  /\ history[phase - 2].output # history[phase].output
NotReachedBareNumericSensitivity == ~FocusedRecoveryWitness(NumericScenario("bare-number", FALSE))
NotReachedTypedNumericSensitivity == ~FocusedRecoveryWitness(NumericScenario("typed-number", FALSE))
NotReachedTypedNumericStringSensitivity ==
  ~FocusedRecoveryWitness(NumericScenario("typed-number-string", FALSE))
NotReachedIdPrefixedNumericSensitivity ==
  ~FocusedRecoveryWitness(NumericScenario("typed-number-string", TRUE))
NotReachedInstanceOnlyProviderMismatch ==
  ~FocusedRecoveryWitness(InstanceOnlyProviderScenario(OpenTofuProviderSource, "mismatchedConfiguration"))
NotReachedInstanceOnlyProviderMissing ==
  ~FocusedRecoveryWitness(InstanceOnlyProviderScenario(OpenTofuProviderSource, "missingInstance"))
NotReachedInstanceOnlyProviderAliasless ==
  ~FocusedRecoveryWitness(InstanceOnlyProviderScenario(OpenTofuProviderSource, "aliaslessKey"))
NotReachedTerraformRegistryProviderAliasless ==
  ~FocusedRecoveryWitness(InstanceOnlyProviderScenario(TerraformProviderSource, "aliaslessStringKey"))
NotReachedExternalRegistryProviderAliasless ==
  ~FocusedRecoveryWitness(InstanceOnlyProviderScenario(ExternalProviderSource, "aliaslessStringKey"))
NotReachedLateMalformedIdentity == ~FocusedRecoveryWitness(LateIdentityShapeScenario("number"))
NotReachedMalformedDependencies == ~FocusedRecoveryWitness(DependencyReplayScenario(DependencyReplayFaults.scalar))
NotReachedDependencyAddressBoundaries ==
  ~FocusedRecoveryWitness(DependencyReplayScenario(DependencyReplayFaults.signedIndex))
ProviderFallbackWitness ==
  /\ phase = 2
  /\ FocusedInputPrefix(ProviderFallbackScenario)
  /\ FocusedOutputPrefix(ProviderFallbackScenario)
NotReachedProviderFallback == ~ProviderFallbackWitness
NotReachedExplicitNullId == ~FocusedRecoveryWitness(IdentityReplayScenario("explicit-null", FALSE))
NotReachedSensitiveExplicitNullId ==
  ~FocusedRecoveryWitness(IdentityReplayScenario("explicit-null", TRUE))
NotReachedNumericProviderId ==
  ~FocusedRecoveryWitness(IdentityReplayScenario("numeric-provider-id", FALSE))
NotReachedSensitiveNumericProviderId ==
  ~FocusedRecoveryWitness(IdentityReplayScenario("numeric-provider-id", TRUE))
NotReachedModernWithoutId ==
  ~FocusedRecoveryWitness(IdentityReplayScenario("modern-without-id", FALSE))
NotReachedSensitiveModernWithoutId ==
  ~FocusedRecoveryWitness(IdentityReplayScenario("modern-without-id", TRUE))
NullableWireAcceptanceWitness ==
  /\ phase = 3
  /\ FocusedInputPrefix(EachReplayScenario("terraform"))
  /\ FocusedOutputPrefix(EachReplayScenario("terraform"))
NotReachedNullableWireAcceptance == ~NullableWireAcceptanceWitness
NotReachedLegacyEachRecovery == ~FocusedRecoveryWitness(EachReplayScenario("terraform"))
NotReachedOpenTofuEachRecovery == ~FocusedRecoveryWitness(EachReplayScenario("opentofu"))
NotReachedDeposedIdentityReplay == ~FocusedRecoveryWitness(DeposedReplayScenario(NullToken))
NotReachedMalformedDeposedKey == ~FocusedRecoveryWitness(DeposedReplayScenario(ShortDeposedKey))
NotReachedDistinctDeposedAddresses == ~FocusedRecoveryWitness(DistinctDeposedAddressScenario)
NotReachedTypedOutputCoercion ==
  ~FocusedRecoveryWitness(TypedOutputReplayScenario(TypedOutputReplayFaults.objectString, TRUE))
NotReachedQuotedNumberOutputOverflow ==
  ~FocusedRecoveryWitness(TypedOutputReplayScenario(TypedOutputReplayFaults.quotedOverflow, FALSE))
NotReachedNullableTerraformVersion == ~FocusedRecoveryWitness(NullableVersionScenario)
NotReachedSignedTerraformVersionOverflow == ~FocusedRecoveryWitness(SignedVersionReplayScenario(1))

HappyWitness ==
  /\ phase = 2
  /\ RepeatedSuccessHistory
  /\ input = ValidStateA
  /\ output = SuccessCallA.output
  /\ output.coverage = "complete"
  /\ output.preview.artifact = "state-A"
  /\ output.preview.resources = 2
  /\ output.preview.lineageSerial = <<"lineage-A", 0>>
  /\ output.preview.lookupIds = <<"a-public-id">>
  /\ output.preview.debugIds = <<"a-public-id">>
  /\ "a-sensitive-id" \notin ResourceIdSet(output.preview.lookupIds)
  /\ "a-sensitive-id" \notin ResourceIdSet(output.preview.debugIds)

FailureWitness ==
  /\ phase = 3
  /\ AdverseImmediatelyAfterRepeat
  /\ output.coverage = "failed"

AdverseFaultWitness(e) ==
  /\ phase = 3
  /\ AdverseImmediatelyAfterRepeat
  /\ input = AdverseInput(e)
  /\ history[3].input = AdverseInput(e)
  /\ output = FailedResult
  /\ output.preview = NoPreview

ReadFailureWitness == AdverseFaultWitness(ReadFailure)
ParseFailureWitness == AdverseFaultWitness(ParseFailure)
MissingSerialWitness == AdverseFaultWitness(MissingSerial)
MissingLineageWitness == AdverseFaultWitness(MissingLineage)
ByteLimitWitness == AdverseFaultWitness(ByteLimitExceeded)
ResourceLimitWitness ==
  IF phase = 7
  THEN LET overLimit == history[3].input IN
         /\ RecoveryAfterRejectionHistory
         /\ overLimit = AdverseInput(ResourceLimitExceeded)
         /\ overLimit.evidence.resources = MaxResources + 1
         /\ StateEvidenceValidExceptResourceLimit(overLimit)
         /\ ExtraResourceId \in ResourceIdSet(overLimit.resourceIds)
         /\ input = ValidSparseState
         /\ output.coverage = "complete"
         /\ output.preview.lookupIds = <<ExtraResourceId>>
         /\ output.preview.debugIds = <<ExtraResourceId>>
  ELSE FALSE
BadRedactedIdWitness ==
  /\ phase = 3
  /\ AdverseImmediatelyAfterRepeat
  /\ input = BadRedactedIdInput
  /\ "b-invalid-sensitive-id" \in input.sensitiveIds
  /\ "b-invalid-sensitive-id" \in ResourceIdSet(input.resourceIds)
  /\ "b-invalid-sensitive-id" \notin ValidResourceIds
  /\ output = FailedResult
  /\ output.preview = NoPreview

RecoveryWitness ==
  /\ phase = 4
  /\ RecoveryAfterRejectionHistory
  /\ input = ValidStateB
  /\ output = ExactRecoveryResult

WireFaultRecoveryWitness(fault) ==
  /\ RecoveryWitness
  /\ history[3].input = WireFaultInput(fault)

EdgeWitness ==
  /\ phase = 8
  /\ BoundaryHistory
  /\ input = ValidEmptyState
  /\ output = ExactEmptyResult
ProviderPairWitness ==
  /\ phase = 9
  /\ input = ValidProviderPairState
  /\ input.wire.providerReferences[1].configuredSource = TerraformProviderSource
  /\ input.wire.providerReferences[1].referenceSource = TerraformProviderSource
  /\ input.wire.providerReferences[2].configuredSource = OpenTofuProviderSource
  /\ input.wire.providerReferences[2].referenceSource = OpenTofuProviderSource
  /\ WireEvidenceValid(input.wire, TRUE)
  /\ output = ExactProviderPairResult
  /\ output.coverage = "complete"
  /\ output.preview.providerAddresses =
       <<"registry.terraform.io/hashicorp/aws.west",
         "registry.opentofu.org/hashicorp/aws.west">>
ProviderOverrideWitness ==
  /\ phase = 10
  /\ input = ValidProviderOverrideState
  /\ WireEvidenceValid(input.wire, TRUE)
  /\ input.wire.providerReferences[1].resource = "resource-A"
  /\ input.wire.providerReferences[1].scope = "resource"
  /\ input.wire.providerReferences[1].key = "none"
  /\ input.wire.providerReferences[2].resource = "resource-A"
  /\ input.wire.providerReferences[2].scope = "instance"
  /\ input.wire.providerReferences[2].key = "east"
  /\ input.wire.providerReferences[1].configuredSource = OpenTofuProviderSource
  /\ input.wire.providerReferences[2].configuredSource = OpenTofuProviderSource
  /\ input.wire.providerReferences[2].referenceSource = OpenTofuProviderSource
  /\ input.wire.providerReferences[3].configuredSource = ExternalProviderSource
  /\ input.wire.providerReferences[3].referenceSource = ExternalProviderSource
  /\ ProviderOverridePublished(output, input)
SkipDestroyNullWitness ==
  /\ phase = 11
  /\ input = ValidSkipDestroyNullState
  /\ input.wire.skipDestroy = NullToken
  /\ WireEvidenceValid(input.wire, TRUE)
  /\ output.coverage = "complete"
NotReachedProviderOverride == ~ProviderOverrideWitness
NotReachedSkipDestroyNull == ~SkipDestroyNullWitness

FileAbsentWitness ==
  /\ phase = 6
  /\ input = FileAbsentInput
  /\ input.evidence = FileAbsentEvidence
  /\ output = FileAbsentResult
  /\ output.coverage = "unobserved"
  /\ output.preview = NoPreview
  /\ history[6] = Call(FileAbsentInput)

SensitiveBeforeWitness ==
  /\ phase = 2
  /\ SensitiveBeforeRejection

SensitiveRejectionWitness ==
  /\ phase = 3
  /\ SensitiveAtRejection



SensitiveRecoveryWitness ==
  /\ phase = 4
  /\ SensitiveAtRecovery

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedReadFailure == ~ReadFailureWitness
NotReachedParseFailure == ~ParseFailureWitness
NotReachedMissingSerial == ~MissingSerialWitness
NotReachedMissingLineage == ~MissingLineageWitness
NotReachedByteLimit == ~ByteLimitWitness
NotReachedResourceLimit == ~ResourceLimitWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedEdge == ~EdgeWitness
NotReachedFileAbsent == ~FileAbsentWitness
NotReachedSensitiveBefore == ~SensitiveBeforeWitness
NotReachedSensitiveRejection == ~SensitiveRejectionWitness
NotReachedSensitiveRecovery == ~SensitiveRecoveryWitness
SparseStateWitness ==
  /\ phase = 7
  /\ input = ValidSparseState
  /\ ObjectEvidenceValid(input.objectEvidence)
  /\ input.objectEvidence = SparseObjectEvidence
  /\ input.objectEvidence.present = {}
  /\ input.objectEvidence.values = [x |-> "typed-null"]
  /\ output = SuccessCallSparse.output
  /\ output.coverage = "complete"
  /\ output.preview.artifact = "state-sparse"
  /\ history[7] = SuccessCallSparse
  /\ history[7].input.objectEvidence = SparseObjectEvidence
  /\ ObjectEvidenceValid(history[7].input.objectEvidence)

NotReachedBadRedactedId == ~BadRedactedIdWitness
NotReachedSparseState == ~SparseStateWitness
NotReachedFlatStringMap == ~WireFaultRecoveryWitness("flatMap")
UnrelatedRegistryHostWitness == WireFaultRecoveryWitness("unrelatedRegistryHost")
UnqualifiedLegacyNamespaceWitness == WireFaultRecoveryWitness("unqualifiedLegacyNamespace")
UnrelatedProviderReferenceWitness == WireFaultRecoveryWitness("unrelatedProviderReference")
TerraformReferenceForOpenTofuHostWitness ==
  WireFaultRecoveryWitness("terraformReferenceForOpenTofuHost")
SensitiveIdConflictWitness ==
  /\ WireFaultRecoveryWitness("sensitiveIdConflict")
  /\ LET wire == history[3].input.wire IN
       /\ wire.idSensitive
       /\ wire.directId.text # wire.attributesFlat.values.id.text
       /\ ~InstanceIdentityValid(wire)
       /\ ~InstanceIdentityValid([wire EXCEPT !.idSensitive = FALSE])
       /\ ~WireEvidenceValid([wire EXCEPT !.idSensitive = FALSE], TRUE)
       /\ ResultFor(WireFaultInput("sensitiveIdConflictNoRedaction")) = FailedResult
       /\ WireEvidenceValid(
            [WireFaultInput("sensitiveIdConflictNoRedaction").wire
               EXCEPT !.idSensitive = FALSE], TRUE) = FALSE
SensitiveIdConflictNoRedactionWitness ==
  /\ WireFaultRecoveryWitness("sensitiveIdConflictNoRedaction")
  /\ history[3].output = FailedResult
  /\ LET wire == history[3].input.wire IN
       /\ ~wire.idSensitive
       /\ wire.directId.text # wire.attributesFlat.values.id.text
       /\ ~InstanceIdentityValid(wire)
NotReachedSensitiveIdConflict == ~SensitiveIdConflictWitness
NotReachedSensitiveIdConflictNoRedaction == ~SensitiveIdConflictNoRedactionWitness
NotReachedUnrelatedRegistryHost == ~UnrelatedRegistryHostWitness
NotReachedUnqualifiedLegacyNamespace == ~UnqualifiedLegacyNamespaceWitness
NotReachedProviderPair == ~ProviderPairWitness
NotReachedUnrelatedProviderReference == ~UnrelatedProviderReferenceWitness
NotReachedTerraformReferenceForOpenTofuHost == ~TerraformReferenceForOpenTofuHostWitness
ProviderConfigurationMismatchWitness ==
  /\ WireFaultRecoveryWitness("providerConfigurationMismatch")
  /\ LET wire == history[3].input.wire IN
       /\ ProviderAddressesValid(wire)
       /\ wire.providerReferences[2].configuredSource = TerraformProviderSource
       /\ wire.providerReferences[2].referenceSource = OpenTofuProviderSource
ResourceIndexedProviderWitness ==
  /\ WireFaultRecoveryWitness("resourceIndexedProvider")
  /\ LET wire == history[3].input.wire IN
       /\ KeyedProviderAddress(wire.providerReferences[2]) =
            "registry.opentofu.org/hashicorp/aws.regional[\"east\"]"
       /\ ~ProviderReferencesValid(wire.providerReferences)
       /\ wire.providerReferences[2].scope = "resource"
       /\ wire.providerReferences[2].key = "east"
NotReachedProviderConfigurationMismatch == ~ProviderConfigurationMismatchWitness
NotReachedResourceIndexedProvider == ~ResourceIndexedProviderWitness
====
