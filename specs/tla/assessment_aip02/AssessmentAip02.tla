---- MODULE AssessmentAip02 ----
EXTENDS Integers, FiniteSets, Sequences

MaxIndex == 8
MaxAttempts == 8
MaxTermSkus == 100000

RequestedRegion == "us-east-1"
OtherRegion == "us-east-2"
InvalidRegion == "not-a-region"
ForeignRegion == "cn-north-1"
Partitions == {"aws"}
ProductRegions == {RequestedRegion, OtherRegion, "us-west-2"}
SourceRegions == ProductRegions \cup {ForeignRegion}
PublicationTimestamp == "2026-03-01T12:30:45Z"
PublicationDate == "2026-03-01"
Sku == "M5-LINUX-ONDEMAND"
LambdaSku == "LAMBDA-REQUESTS"
RevisionSku == "REVISION-SKU"
DottedSku == "S.X"
DottedLeaf == <<"S", "XX", "hourly">>
ControlTermCode == "VALID"
RepeatedOwnerTermCode == "t1"
LongerCompetingTermCode == "t1.X"
CompetingSku == "X"
CompetingTermCode == "t2"
WrongOuterSku == "OTHER-SKU"
WrongShortPair == <<"wrong-sku", "WRONG-TERM">>
DimensionIdentity == <<"m5", "large-Hrs">>
VersionedIdentity == <<"rate", "v2">>
PatchedIdentity == VersionedIdentity \o <<"patch">>
CompoundIdentity == <<"SharedRate">>
UndeclaredIdentity == <<CompetingSku, CompetingTermCode, "hourly">>
EarlyTermCode == "ABCDJRTCKXETXFAB"
LateTermCode == "EFGHJRTCKXETXFAB"
DuplicateTermCode == "GHIJRTCKXETXFAB"
EuroTermCode == "IJKLJRTCKXETXFAB"
RevisionTermCode == "MNOPJRTCKXETXFAB"
FamilyLinuxEarlyTermCode == "OPQRLINUXONDEMAND"
FamilyLinuxLateTermCode == "STUVLINUXONDEMAND"
FamilyLinuxAlternateEarlyTermCode == "CDEFLINUXONDEMAND"
FamilyLinuxAlternateLateTermCode == "GHIJLINUXONDEMAND"
FamilyReservedEarlyTermCode == "EFGHRESERVEDLINUX"
FamilyReservedLateTermCode == "IJKLRESERVEDLINUX"
FamilyWindowsEarlyTermCode == "MNOPWINDOWSONDEMAND"
FamilyWindowsLateTermCode == "QRSTWINDOWSONDEMAND"
FamilyTermCodes == {FamilyLinuxEarlyTermCode, FamilyLinuxLateTermCode,
  FamilyLinuxAlternateEarlyTermCode, FamilyLinuxAlternateLateTermCode,
  FamilyReservedEarlyTermCode, FamilyReservedLateTermCode,
  FamilyWindowsEarlyTermCode, FamilyWindowsLateTermCode}
TermAttributes == {<<"operation", "">>}
AlternateTermAttributes == {<<"operation", "RunInstances">>}
ReservedTermAttributes == {<<"leaseContractLength", "1yr">>,
  <<"offeringClass", "standard">>, <<"purchaseOption", "No Upfront">>}
UpfrontTermAttributes == {<<"leaseContractLength", "1yr">>,
  <<"offeringClass", "standard">>, <<"purchaseOption", "All Upfront">>}
TermAttributeValues == {TermAttributes, AlternateTermAttributes, ReservedTermAttributes, UpfrontTermAttributes}
SupportedTermTypes == {"OnDemand", "Reserved"}
RestrictedFeeAppliesTo == <<"other">>
ApplicabilityValues == {<<>>, <<"Linux", "Shared">>, <<"Windows", "Shared">>, RestrictedFeeAppliesTo}
ScalarSourceUnits == {"Hrs", "Hours", "GB-Mo", "Requests", "Bytes"}
IndexUnits == ScalarSourceUnits \cup {"GB-Hrs", "GB", "Quantity"}
AppliesTo == <<"Linux", "Shared">>
EarlyAmount == 960000000
LateAmount == 1040000000
EarlyEuroAmount == 1
LateEuroAmount == 1234567891
Currencies == {"USD", "EUR"}

BeforeSecondCutover == "2026-02-01T22:33:18Z"
SecondCutover == "2026-02-01T22:33:19Z"
AfterSecondCutover == "2026-02-01T22:33:20Z"
CutoverSeconds == {BeforeSecondCutover, SecondCutover, AfterSecondCutover}

EffectiveInstant(timestamp) ==
  CASE timestamp = "2026-01-01T00:00:00Z" -> "2026-01-01"
    [] timestamp = "2026-02-01T00:00:00Z" -> "2026-02-01"
    [] timestamp \in {"2026-01-01", "2026-01-15", "2026-02-01", "2026-02-15"} \cup CutoverSeconds -> timestamp
    [] OTHER -> "invalid"

InstantRank(instant) ==
  CASE instant = "2025-12-31" -> 0
    [] instant = "2026-01-01" -> 1
    [] instant = "2026-01-15" -> 2
    [] instant = "2026-01-31" -> 3
    [] instant = "2026-02-01" -> 4
    [] instant = BeforeSecondCutover -> 5
    [] instant = SecondCutover -> 6
    [] instant = AfterSecondCutover -> 7
    [] instant = "2026-02-15" -> 8
    [] instant = "infinity" -> 9

CalendarDate(instant) == IF instant \in CutoverSeconds THEN "2026-02-01" ELSE instant

ProductDimensions(region) ==
  {<<"instanceType", "m5.large">>,
   <<"operatingSystem", "Linux">>,
   <<"regionCode", region>>,
   <<"tenancy", "Shared">>,
   <<"operation", "">>}

Outbound == "InterRegion Outbound"
Inbound == "InterRegion Inbound"

TransferDimensions(origin, destination, direction) ==
  {<<"fromRegionCode", origin>>, <<"toRegionCode", destination>>, <<"transferType", direction>>}

SharedDimensions == {<<"regionCode", "">>, <<"location", "Any">>}
LambdaAnyDimensions == SharedDimensions \cup {<<"group", "AWSLambda">>, <<"servicecode", "AWSLambda">>}
SharedScopeAttributes == {"regionCode", "location", "fromRegionCode", "toRegionCode", "transferType"}
HasSharedScope(dimensions) ==
  /\ SharedDimensions \subseteq dimensions
  /\ \A attribute \in dimensions :
       attribute[1] \in SharedScopeAttributes => attribute \in SharedDimensions
GlobalDimensions == {<<"regionCode", "global">>}
RegionalDimensions == {ProductDimensions(region) : region \in SourceRegions}
TransferPairs == {pair \in SourceRegions \X SourceRegions : pair[1] # pair[2]}
OutboundDimensions ==
  {TransferDimensions(pair[1], pair[2], Outbound) : pair \in TransferPairs}
InboundDimensions ==
  {TransferDimensions(pair[1], pair[2], Inbound) : pair \in TransferPairs}

ScopeRegions(dimensions) ==
  {region \in SourceRegions :
    \E key \in {"regionCode", "fromRegionCode", "toRegionCode"} : <<key, region>> \in dimensions}

ProductScope(dimensions) ==
  CASE HasSharedScope(dimensions) -> "shared"
    [] dimensions = GlobalDimensions -> "global-miss"
    [] dimensions \in RegionalDimensions -> "regional"
    [] dimensions \in OutboundDimensions -> "transfer-from"
    [] dimensions \in InboundDimensions -> "transfer-to"
    [] OTHER -> "invalid"

ProductAppliesIn(dimensions, region) ==
  LET scope == ProductScope(dimensions)
  IN /\ region \in ProductRegions
     /\ CASE scope = "shared" -> TRUE
          [] scope = "regional" -> <<"regionCode", region>> \in dimensions
          [] scope = "transfer-from" -> <<"fromRegionCode", region>> \in dimensions
          [] scope = "transfer-to" -> <<"toRegionCode", region>> \in dimensions
          [] OTHER -> FALSE

TermKey(sku, code) == <<sku, code>>
SkuParts(sku) == IF sku = DottedSku THEN <<"S", "X">> ELSE <<sku>>

TermCodeParts(code) ==
  CASE code = LongerCompetingTermCode -> <<RepeatedOwnerTermCode, "X">>
    [] code = ".t1" -> <<"", RepeatedOwnerTermCode>>
    [] code = "t1..X" -> <<RepeatedOwnerTermCode, "", "X">>
    [] code = "t1." -> <<RepeatedOwnerTermCode, "">>
    [] code = "t1.X!" -> <<RepeatedOwnerTermCode, "X!">>
    [] OTHER -> <<code>>

WireTermPrefix(sku, code) == SkuParts(sku) \o TermCodeParts(code)
WireDimensionKey(sku, code, suffix) == WireTermPrefix(sku, code) \o suffix

SixteenByteParts == {EarlyTermCode, LateTermCode, DuplicateTermCode, EuroTermCode, RevisionTermCode}
HyphenatedParts == {Sku, RevisionSku, WrongOuterSku, "wrong-sku", "WRONG-TERM", "large-Hrs"}
AwsTermParts == SixteenByteParts \cup HyphenatedParts \cup FamilyTermCodes \cup
  {ControlTermCode, RepeatedOwnerTermCode, CompetingSku, CompetingTermCode,
   "x", "m5", "rate", "v2", "patch", "SharedRate", "hourly"}
AsciiCaseClasses == {{CompetingSku, "x"}, {"S", "s"}}

ValidTermCode(code) ==
  LET parts == TermCodeParts(code)
  IN \A i \in DOMAIN parts : parts[i] \in AwsTermParts

SameAsciiComponent(a, b) ==
  a = b \/ \E spellings \in AsciiCaseClasses : {a, b} \subseteq spellings

HasPrefix(key, prefix) ==
  IF Len(key) < Len(prefix) THEN FALSE ELSE SubSeq(key, 1, Len(prefix)) = prefix

HasInnerTermPrefix(suffix, code) ==
  LET parts == TermCodeParts(code)
  IN IF Len(suffix) <= Len(parts) THEN FALSE
     ELSE \A i \in DOMAIN parts : SameAsciiComponent(suffix[i + 1], parts[i])

HasCompetingPrefix(suffix, sku, code, admittedKeys) ==
  LET skuParts == SkuParts(sku)
  IN IF Len(suffix) < 2 THEN FALSE
     ELSE \/ /\ Len(suffix) > Len(skuParts)
             /\ \A i \in DOMAIN skuParts : SameAsciiComponent(suffix[i], skuParts[i])
          \/ HasInnerTermPrefix(suffix, code)
          \/ /\ suffix[1] \in SixteenByteParts \cup HyphenatedParts
             /\ suffix[2] \in AwsTermParts
          \/ \E key \in admittedKeys : HasPrefix(suffix, key)

HasLongerAdmittedPrefix(key, owner, admittedKeys) ==
  \E prefix \in admittedKeys : Len(prefix) > Len(owner) /\ HasPrefix(key, prefix)

WireIdentity(key, sku, code, admittedKeys) ==
  LET owner == WireTermPrefix(sku, code)
  IN IF Len(key) <= Len(owner) \/ ~HasPrefix(key, owner) \/
       HasLongerAdmittedPrefix(key, owner, admittedKeys)
     THEN <<>>
     ELSE LET suffix == SubSeq(key, Len(owner) + 1, Len(key))
              repeated == Len(suffix) > Len(owner) /\ HasPrefix(suffix, owner)
          IN IF repeated /\ HasLongerAdmittedPrefix(suffix, owner, admittedKeys)
             THEN <<>>
             ELSE LET identity == IF repeated THEN SubSeq(suffix, Len(owner) + 1, Len(suffix)) ELSE suffix
                  IN IF HasCompetingPrefix(identity, sku, code, admittedKeys) \/
                        (\E part \in DOMAIN identity : identity[part] = "")
                     THEN <<>> ELSE identity

RawRateIdentity(r, admittedKeys) ==
  WireIdentity(r.dimensionCode, r.sku, r.termCode, admittedKeys[r.term])

RateIdentity(r, admittedKeys) ==
  IF "dimensionIdentity" \in DOMAIN r THEN r.dimensionIdentity ELSE RawRateIdentity(r, admittedKeys)

WithWireKey(r, key) ==
  [r EXCEPT !.dimensionCode = key, !.rateCode = key, !.dimensionKey = key]

RateFor(sku, termCode, suffix, effectiveTimestamp, tier, currency, amount) ==
  LET wireKey == WireDimensionKey(sku, termCode, suffix)
  IN [ sku |-> sku,
       term |-> "OnDemand",
       termCode |-> termCode,
       termKey |-> TermKey(sku, termCode),
       dimensionCode |-> wireKey,
       rateCode |-> wireKey,
       dimensionKey |-> wireKey,
       termAttributes |-> TermAttributes,
       unit |-> "Hrs",
       beginRange |-> tier[1],
       endRange |-> tier[2],
       appliesTo |-> AppliesTo,
       currency |-> currency,
       effectiveTimestamp |-> effectiveTimestamp,
       amount |-> amount ]

Rate(termCode, effectiveTimestamp, tier, currency, amount) ==
  RateFor(Sku, termCode, DimensionIdentity, effectiveTimestamp, tier, currency, amount)

FamilyRate(termCode, effectiveTimestamp, tier, amount, term, termAttributes, appliesTo) ==
  [Rate(termCode, effectiveTimestamp, tier, "USD", amount)
    EXCEPT !.term = term, !.termAttributes = termAttributes, !.appliesTo = appliesTo]

TermSkuMapBoundary(prefix, nextEntry) == [prefix |-> prefix, nextEntry |-> nextEntry]

TermSkuDecodeReason(boundary) ==
  IF boundary.nextEntry = "end" THEN ""
  ELSE IF boundary.prefix = MaxTermSkus THEN "too-many-entries"
       ELSE IF boundary.nextEntry = "malformed-value" THEN "malformed" ELSE ""

Nil ==
  [ present |-> FALSE,
    partition |-> "aws",
    publication |-> PublicationTimestamp,
    sku |-> Sku,
    additionalProducts |-> [sku \in {} |-> {}],
    productDimensions |-> ProductDimensions(RequestedRegion),
    termSkuMapBoundary |-> TermSkuMapBoundary(0, "end"),
    rates |-> {} ]

EarlyRate == Rate(EarlyTermCode, "2026-01-01T00:00:00Z", <<"0", "10">>, "USD", EarlyAmount)
LateRate == Rate(LateTermCode, "2026-02-01", <<"00", "010">>, "USD", LateAmount)
DateEvolutionRate == Rate(DuplicateTermCode, "2026-02-15", <<"00", "010">>, "USD", 1120000000)
FamilyLinuxEarlyRate ==
  FamilyRate(FamilyLinuxEarlyTermCode, "2026-01-01", <<"00", "Inf">>, 1200000000,
    "OnDemand", TermAttributes, <<"Linux", "Shared">>)
FamilyLinuxLateRate ==
  FamilyRate(FamilyLinuxLateTermCode, "2026-02-01", <<"00", "Inf">>, 1300000000,
    "OnDemand", TermAttributes, <<"Linux", "Shared">>)
FamilyLinuxAlternateEarlyRate ==
  FamilyRate(FamilyLinuxAlternateEarlyTermCode, "2026-01-15", <<"00", "Inf">>, 1400000000,
    "OnDemand", AlternateTermAttributes, <<"Linux", "Shared">>)
FamilyLinuxAlternateLateRate ==
  FamilyRate(FamilyLinuxAlternateLateTermCode, "2026-02-15", <<"00", "Inf">>, 1500000000,
    "OnDemand", AlternateTermAttributes, <<"Linux", "Shared">>)
FamilyReservedEarlyRate ==
  FamilyRate(FamilyReservedEarlyTermCode, "2026-01-01", <<"00", "Inf">>, 1600000000,
    "Reserved", TermAttributes, <<"Linux", "Shared">>)
FamilyReservedLateRate ==
  FamilyRate(FamilyReservedLateTermCode, "2026-02-15", <<"00", "Inf">>, 1700000000,
    "Reserved", TermAttributes, <<"Linux", "Shared">>)
FamilyWindowsEarlyRate ==
  FamilyRate(FamilyWindowsEarlyTermCode, "2026-01-01", <<"00", "Inf">>, 1800000000,
    "OnDemand", TermAttributes, <<"Windows", "Shared">>)
FamilyWindowsLateRate ==
  FamilyRate(FamilyWindowsLateTermCode, "2026-02-15", <<"00", "Inf">>, 1900000000,
    "OnDemand", TermAttributes, <<"Windows", "Shared">>)
EarlyEuroRate == [EarlyRate EXCEPT !.currency = "EUR", !.amount = EarlyEuroAmount]
LateEuroRate == Rate(EuroTermCode, "2026-02-15", <<"00", "010">>, "EUR", LateEuroAmount)

ValidFile == [Nil EXCEPT !.present = TRUE, !.rates = {EarlyRate, LateRate}]
TermSkuLimitFile == [ValidFile EXCEPT !.termSkuMapBoundary = TermSkuMapBoundary(MaxTermSkus - 1, "valid-value")]
TermSkuOverflowFile == [ValidFile EXCEPT !.termSkuMapBoundary = TermSkuMapBoundary(MaxTermSkus, "malformed-value")]
TermSkuDecodeFiles == {TermSkuLimitFile, TermSkuOverflowFile}
MissingTermsFile == [ValidFile EXCEPT !.rates = {}]
EmptyProductsTermsFile == [MissingTermsFile EXCEPT !.sku = ""]
DateEvolutionFile == [ValidFile EXCEPT !.rates = {EarlyRate, LateRate, DateEvolutionRate}]
FamilyEvolutionFile ==
  [ValidFile EXCEPT !.rates =
    {FamilyLinuxEarlyRate, FamilyLinuxLateRate,
     FamilyLinuxAlternateEarlyRate, FamilyLinuxAlternateLateRate,
     FamilyReservedEarlyRate, FamilyReservedLateRate,
     FamilyWindowsEarlyRate, FamilyWindowsLateRate}]
CurrencyFile == [ValidFile EXCEPT !.rates = @ \cup {EarlyEuroRate, LateEuroRate}]

ScalarEarlyRate == [EarlyRate EXCEPT !.endRange = "Inf", !.appliesTo = <<>>]
ScalarLateRate == [LateRate EXCEPT !.unit = "Hours", !.endRange = "Inf", !.appliesTo = <<>>]
ScalarEarlyEuroAmount == 960000001
ScalarLateEuroAmount == 1040000002
ScalarEarlyEuroRate == [ScalarEarlyRate EXCEPT !.currency = "EUR", !.amount = ScalarEarlyEuroAmount]
ScalarLateEuroRate == [ScalarLateRate EXCEPT !.currency = "EUR", !.amount = ScalarLateEuroAmount]
ExtraSourceUnits == {"GB-Mo", "Requests", "Bytes", "GB-Hrs"}
ExtraUnitRate(unit) ==
  [RateFor(Sku, EarlyTermCode, <<unit>>, "2026-01-01", <<"0", "Inf">>, "USD", 3)
    EXCEPT !.unit = unit, !.appliesTo = <<>>]
ScalarFile ==
  [ValidFile EXCEPT !.rates =
    {ScalarEarlyRate, ScalarLateRate, ScalarEarlyEuroRate, ScalarLateEuroRate} \cup
    {ExtraUnitRate(unit) : unit \in ExtraSourceUnits}]
AliasDuplicateFile ==
  [ValidFile EXCEPT !.rates =
    {ScalarEarlyRate, [ScalarLateRate EXCEPT !.effectiveTimestamp = "2026-01-01"]}]

BadEuroRate == [LateEuroRate EXCEPT !.amount = -1]
BadEuroFile ==
  [CurrencyFile EXCEPT !.rates =
    {EarlyRate, [LateRate EXCEPT !.amount = EarlyAmount], EarlyEuroRate, BadEuroRate}]

UnmatchedRegionFile ==
  [ValidFile EXCEPT !.productDimensions = ProductDimensions(OtherRegion)]

TransferRate == [ScalarEarlyRate EXCEPT !.unit = "GB"]
TransferFile ==
  [ValidFile EXCEPT !.productDimensions = TransferDimensions(RequestedRegion, OtherRegion, Outbound),
                    !.rates = {TransferRate}]
InboundTransferFile ==
  [TransferFile EXCEPT !.productDimensions = TransferDimensions(OtherRegion, RequestedRegion, Inbound),
                       !.rates = {[TransferRate EXCEPT !.amount = LateAmount]}]
TransferMissFile ==
  [TransferFile EXCEPT !.productDimensions = TransferDimensions(RequestedRegion, OtherRegion, Inbound)]
PartialTransferFile ==
  [TransferFile EXCEPT !.productDimensions =
    {<<"fromRegionCode", RequestedRegion>>, <<"transferType", Outbound>>}]
SharedOnlyFile ==
  [ValidFile EXCEPT !.productDimensions = SharedDimensions, !.rates = {ScalarEarlyRate}]

SameEndpointTransferFile ==
  [TransferFile EXCEPT !.productDimensions = TransferDimensions(RequestedRegion, RequestedRegion, Outbound)]

DuplicateRate(amount) ==
  Rate(DuplicateTermCode, "2026-01-01", <<"00", "Inf">>, "USD", amount)

CorruptFile ==
  [UnmatchedRegionFile EXCEPT !.rates =
    {[EarlyRate EXCEPT !.endRange = "Inf"], DuplicateRate(LateAmount)}]

IdenticalPriceDuplicateFile ==
  [ValidFile EXCEPT !.rates =
    {[EarlyRate EXCEPT !.endRange = "Inf"], DuplicateRate(EarlyAmount)}]

TouchingRate ==
  [LateRate EXCEPT !.effectiveTimestamp = "2026-01-01", !.beginRange = "010", !.endRange = "Inf"]

TouchingTierFile == [ValidFile EXCEPT !.rates = {EarlyRate, TouchingRate}]
OverlapFile ==
  [ValidFile EXCEPT !.rates = {EarlyRate, [TouchingRate EXCEPT !.beginRange = "09"]}]

SplitLowerRate ==
  Rate(RevisionTermCode, "2026-02-01T00:00:00Z", <<"00", "09">>, "USD", EarlyAmount)
SplitUpperRate == [LateRate EXCEPT !.beginRange = "09", !.endRange = "Inf"]
LaterUpperRate ==
  Rate(DuplicateTermCode, "2026-02-15", <<"09", "Inf">>, "USD", EarlyAmount)
SplitRevisionFile ==
  [ValidFile EXCEPT !.rates = {EarlyRate, SplitLowerRate, SplitUpperRate, LaterUpperRate}]

MergeUpperRate == [LateRate EXCEPT !.beginRange = "010", !.endRange = "20"]
MergedRate == Rate(RevisionTermCode, "2026-02-15", <<"00", "20">>, "USD", LateAmount)
MergeRevisionFile == [ValidFile EXCEPT !.rates = {EarlyRate, MergeUpperRate, MergedRate}]

MissingScopeFile ==
  [ValidFile EXCEPT !.productDimensions = @ \ {<<"regionCode", RequestedRegion>>}]
MalformedScopeFile ==
  [ValidFile EXCEPT !.productDimensions = ProductDimensions(InvalidRegion)]

BadDateFile ==
  [ValidFile EXCEPT !.rates =
    {EarlyRate, [LateRate EXCEPT !.effectiveTimestamp = "2026-02-01T24:00:00Z"]}]
BadTierFile ==
  [ValidFile EXCEPT !.rates = {[EarlyRate EXCEPT !.beginRange = "20"]}]
BadTermKeyFile ==
  [ValidFile EXCEPT !.rates = {[EarlyRate EXCEPT !.termKey = TermKey(Sku, LateTermCode)]}]
BadDimensionKeyFile ==
  [ValidFile EXCEPT !.rates =
    {[EarlyRate EXCEPT !.dimensionKey = WireDimensionKey(Sku, LateTermCode, DimensionIdentity)]}]
WrongNestedSkuRate ==
  WithWireKey(EarlyRate,
    WireDimensionKey(Sku, EarlyTermCode, <<"wrong-sku", EarlyTermCode>> \o DimensionIdentity))
WrongNestedSkuFile ==
  [ValidFile EXCEPT !.rates = {WrongNestedSkuRate, LateRate}]

WrongOuterSkuRate ==
  RateFor(WrongOuterSku, EarlyTermCode, DimensionIdentity, "2026-01-01T00:00:00Z",
    <<"0", "10">>, "USD", EarlyAmount)
WrongOuterSkuFile ==
  [ValidFile EXCEPT !.rates = {WrongOuterSkuRate, LateRate}]

WrongNestedTermKey == TermKey(Sku, LateTermCode)
WrongNestedTermRate == [EarlyRate EXCEPT !.termKey = WrongNestedTermKey]
WrongNestedTermFile ==
  [ValidFile EXCEPT !.rates = {WrongNestedTermRate, LateRate}]

WrongNestedDimensionTermRate ==
  WithWireKey(EarlyRate,
    WireDimensionKey(Sku, EarlyTermCode, <<Sku, LateTermCode>> \o DimensionIdentity))
WrongNestedDimensionTermFile ==
  [ValidFile EXCEPT !.rates = {WrongNestedDimensionTermRate, LateRate}]

ControlRate(suffix, amount) ==
  RateFor(RevisionSku, ControlTermCode, suffix, "2026-01-01", <<"0", "10">>, "USD", amount)

ControlCompoundAmount == 1120000000
ControlPatchedAmount == 1200000000
ControlUndeclaredAmount == 1300000000
ControlHrsRate == ControlRate(DimensionIdentity, EarlyAmount)
ControlVersionedRate == ControlRate(VersionedIdentity, LateAmount)
ControlPatchedRate == ControlRate(PatchedIdentity, ControlPatchedAmount)
ControlUndeclaredRate == ControlRate(UndeclaredIdentity, ControlUndeclaredAmount)
ControlCompoundRate ==
  ControlRate(TermKey(RevisionSku, ControlTermCode) \o CompoundIdentity, ControlCompoundAmount)
RateKeyControlFile ==
  [ValidFile EXCEPT !.sku = RevisionSku,
    !.rates = {ControlHrsRate, ControlVersionedRate, ControlPatchedRate, ControlCompoundRate, ControlUndeclaredRate}]

CompetingRate ==
  RateFor(CompetingSku, CompetingTermCode, CompoundIdentity, "2026-01-01",
    <<"0", "10">>, "USD", EarlyAmount)
LambdaEarlyRate == RateFor(LambdaSku, EarlyTermCode, DimensionIdentity,
  "2026-01-01T00:00:00Z", <<"0", "10">>, "USD", EarlyAmount)
LambdaLateRate == RateFor(LambdaSku, LateTermCode, DimensionIdentity,
  "2026-02-01", <<"00", "010">>, "USD", LateAmount)
LambdaAnyFile ==
  [ValidFile EXCEPT !.sku = LambdaSku, !.productDimensions = LambdaAnyDimensions,
    !.additionalProducts = [sku \in {CompetingSku} |-> ProductDimensions(OtherRegion)],
    !.rates = {LambdaEarlyRate, LambdaLateRate, CompetingRate}]

SharedWithAnchor(dimensions) ==
  [SharedOnlyFile EXCEPT !.additionalProducts = [sku \in {CompetingSku} |-> dimensions],
                         !.rates = @ \cup {CompetingRate}]
SharedFile == SharedWithAnchor(ProductDimensions(OtherRegion))
TransferAnchoredSharedFile == SharedWithAnchor(TransferDimensions(RequestedRegion, OtherRegion, Inbound))
SharedForeignAnchorFile == SharedWithAnchor(ProductDimensions(ForeignRegion))
AnchoredSharedFiles == {SharedFile, TransferAnchoredSharedFile}
SharedProvenanceFiles == AnchoredSharedFiles \cup {SharedOnlyFile, SharedForeignAnchorFile}

DeclaredShortCompoundFile ==
  [RateKeyControlFile EXCEPT
    !.additionalProducts = [sku \in {CompetingSku} |-> ProductDimensions(RequestedRegion)],
    !.rates = @ \cup {CompetingRate}]
MixedMissingTermsFile ==
  [ValidFile EXCEPT
    !.additionalProducts = [sku \in {CompetingSku} |-> ProductDimensions(OtherRegion)],
    !.rates = {CompetingRate}]

WrongShortSuffixRate ==
  WithWireKey(ControlCompoundRate,
    WireDimensionKey(RevisionSku, ControlTermCode, WrongShortPair \o CompoundIdentity))
WrongShortSuffixFile ==
  [RateKeyControlFile EXCEPT !.rates = (@ \ {ControlCompoundRate}) \cup {WrongShortSuffixRate}]

WrongLeaflessSuffixRate ==
  WithWireKey(ControlCompoundRate, WireDimensionKey(RevisionSku, ControlTermCode, WrongShortPair))
WrongLeaflessSuffixFile ==
  [RateKeyControlFile EXCEPT !.rates = (@ \ {ControlCompoundRate}) \cup {WrongLeaflessSuffixRate}]

RepeatedTermSuffixRate ==
  WithWireKey(ControlVersionedRate, WireDimensionKey(RevisionSku, ControlTermCode, <<"x", ControlTermCode>>))
RepeatedTermSuffixFile ==
  [RateKeyControlFile EXCEPT !.rates = (@ \ {ControlVersionedRate}) \cup {RepeatedTermSuffixRate}]

RepeatedOwnerSuffixRate ==
  RateFor(RevisionSku, RepeatedOwnerTermCode,
    <<RevisionSku, RepeatedOwnerTermCode, "X", "hourly">>,
    "2026-01-01", <<"0", "10">>, "USD", EarlyAmount)
RepeatedOwnerRate ==
  RateFor(RevisionSku, RepeatedOwnerTermCode, <<"X", "hourly">>,
    "2026-01-01", <<"0", "10">>, "USD", EarlyAmount)
LongerCompetingRate ==
  RateFor(RevisionSku, LongerCompetingTermCode, <<"hourly">>,
    "2026-02-01", <<"0", "10">>, "USD", LateAmount)
RepeatedOwnerControlFile ==
  [RateKeyControlFile EXCEPT !.rates = {RepeatedOwnerSuffixRate}]
RepeatedOwnerCompetingFile ==
  [RepeatedOwnerControlFile EXCEPT !.rates = {RepeatedOwnerRate, LongerCompetingRate}]

ShorterDeclaredRate ==
  RateFor(Sku, RepeatedOwnerTermCode, <<"hourly">>,
    "2026-01-01", <<"0", "10">>, "USD", EarlyAmount)
LongerRepeatedOwnerRate ==
  RateFor(Sku, LongerCompetingTermCode, <<Sku, RepeatedOwnerTermCode, "X", "hourly">>,
    "2026-02-01", <<"0", "10">>, "USD", LateAmount)
LongerOwnerControlFile ==
  [ValidFile EXCEPT !.rates = {ShorterDeclaredRate, LongerRepeatedOwnerRate}]

RepeatedOwnerForeignRate ==
  WithWireKey(ShorterDeclaredRate,
    WireDimensionKey(Sku, RepeatedOwnerTermCode,
      <<Sku, RepeatedOwnerTermCode, Sku, CompetingTermCode, "hourly">>))
ForeignOwnerRate ==
  RateFor(Sku, CompetingTermCode, <<"hourly">>, "2026-02-01", <<"0", "10">>, "USD", LateAmount)
RepeatedOwnerForeignFile ==
  [ValidFile EXCEPT !.rates = {RepeatedOwnerForeignRate, ForeignOwnerRate}]

DottedInnerRate(innerComponent) ==
  WithWireKey(LongerRepeatedOwnerRate,
    WireDimensionKey(Sku, LongerCompetingTermCode, <<"Y", "t1", innerComponent, "hourly">>))
DottedInnerFile(innerComponent) ==
  [LongerOwnerControlFile EXCEPT !.rates = {ShorterDeclaredRate, DottedInnerRate(innerComponent)}]
WrongDottedInnerSkuFile == DottedInnerFile("X")

DottedSkuRate(code, suffix, date, amount) ==
  RateFor(DottedSku, code, suffix, date, <<"0", "10">>, "USD", amount)

DottedSkuEarlyRate == DottedSkuRate("t1", DottedLeaf, "2026-01-01", EarlyAmount)
DottedSkuControlFile == [ValidFile EXCEPT !.sku = DottedSku, !.rates = {DottedSkuEarlyRate}]
DottedSiblingSuffix == <<"S", "X", "t2", "hourly">>
DottedSiblingRate == DottedSkuRate("t1", DottedSiblingSuffix, "2026-01-01", LateAmount)
RepeatedDottedSiblingRate ==
  DottedSkuRate("t1", <<"S", "X", "t1">> \o DottedSiblingSuffix, "2026-02-01", LateAmount)
DottedSkuBadFile ==
  [DottedSkuControlFile EXCEPT !.rates = {DottedSiblingRate, RepeatedDottedSiblingRate}]
DottedSkuRecoveryFile ==
  [DottedSkuControlFile EXCEPT !.rates =
    {DottedSkuRate("t1", <<"S", "X", "t1">> \o DottedLeaf, "2026-01-15", ControlPatchedAmount),
     DottedSkuRate(ControlTermCode, DottedLeaf, "2026-02-01", ControlUndeclaredAmount)}]

MalformedTermRate(code) ==
  RateFor(Sku, code, <<"hourly">>, "2026-02-01", <<"0", "10">>, "USD", LateAmount)
MalformedTermFile(code) ==
  [LongerOwnerControlFile EXCEPT !.rates = {ShorterDeclaredRate, MalformedTermRate(code)}]
EmptyTermComponentFile == MalformedTermFile(".t1")
MalformedTermCodes == {".t1", "t1..X", "t1.", "t1.X!"}

AbsentBound == "<absent>"
SameDayEarlyRate == [ScalarEarlyRate EXCEPT !.effectiveTimestamp = "2026-02-01"]
SameDayLateRate == [ScalarLateRate EXCEPT !.effectiveTimestamp = SecondCutover]
UpfrontFeeRate ==
  [RateFor(Sku, LateTermCode, <<"upfront">>, SecondCutover, <<AbsentBound, AbsentBound>>,
    "USD", 341640000) EXCEPT !.term = "Reserved", !.unit = "Quantity",
    !.termAttributes = UpfrontTermAttributes, !.appliesTo = <<>>]
SameDayFile == [ValidFile EXCEPT !.rates = {SameDayEarlyRate, SameDayLateRate, UpfrontFeeRate}]
RestrictedFeeRate == [UpfrontFeeRate EXCEPT !.appliesTo = RestrictedFeeAppliesTo]
RestrictedFeeFile == [ValidFile EXCEPT !.rates = {RestrictedFeeRate}]
SharedFeeFile ==
  [SharedFile EXCEPT !.rates = (SharedFile.rates \ {ScalarEarlyRate}) \cup {UpfrontFeeRate}]
UnsupportedTermRate ==
  [ScalarEarlyRate EXCEPT !.term = "SavingsPlan", !.termAttributes = AlternateTermAttributes]
UnsupportedFixedFeeRate ==
  [UpfrontFeeRate EXCEPT !.term = "SavingsPlan", !.beginRange = "0", !.endRange = "Inf"]
UnsupportedTermFile ==
  [ValidFile EXCEPT !.rates = {ScalarEarlyRate, UnsupportedTermRate, UnsupportedFixedFeeRate}]
RestrictedFeeFiles == {RestrictedFeeFile, SharedFeeFile}
FixedFeeFiles == RestrictedFeeFiles \cup {SameDayFile}
BeginOnlyFee == [UpfrontFeeRate EXCEPT !.beginRange = "0"]
EndOnlyFee == [UpfrontFeeRate EXCEPT !.endRange = "Inf"]
BeginOnlyFeeFile == [SameDayFile EXCEPT !.rates = (@ \ {UpfrontFeeRate}) \cup {BeginOnlyFee}]
EndOnlyFeeFile == [SameDayFile EXCEPT !.rates = (@ \ {UpfrontFeeRate}) \cup {EndOnlyFee}]

CrossTypeRate == [LongerCompetingRate EXCEPT !.term = "Reserved"]
CrossTypeFile == [RepeatedOwnerCompetingFile EXCEPT !.rates = {RepeatedOwnerRate, CrossTypeRate}]
CompatibilityFiles == {SameDayFile, BeginOnlyFeeFile, EndOnlyFeeFile, CrossTypeFile}

ScopeFailures == {MissingScopeFile, MalformedScopeFile, PartialTransferFile, SharedOnlyFile,
  SharedForeignAnchorFile, SameEndpointTransferFile}
SkuFailures ==
  {BadTermKeyFile, BadDimensionKeyFile, WrongNestedSkuFile, WrongOuterSkuFile, WrongNestedTermFile,
   WrongNestedDimensionTermFile, WrongShortSuffixFile, WrongLeaflessSuffixFile, DeclaredShortCompoundFile,
   RepeatedTermSuffixFile, RepeatedOwnerCompetingFile, RepeatedOwnerForeignFile, EmptyTermComponentFile,
   WrongDottedInnerSkuFile, DottedSkuBadFile}
InvalidFiles ==
  ScopeFailures \cup SkuFailures \cup
  {CorruptFile, MissingTermsFile, EmptyProductsTermsFile, MixedMissingTermsFile,
   IdenticalPriceDuplicateFile, AliasDuplicateFile, OverlapFile,
   BadDateFile, BadTierFile, BadEuroFile, BeginOnlyFeeFile, EndOnlyFeeFile, TermSkuOverflowFile}
AcceptedFiles ==
  {ValidFile, UnmatchedRegionFile, LambdaAnyFile, UnsupportedTermFile, TouchingTierFile, CurrencyFile,
   SplitRevisionFile, MergeRevisionFile, DateEvolutionFile, FamilyEvolutionFile, RateKeyControlFile,
   RepeatedOwnerControlFile, LongerOwnerControlFile, ScalarFile, TransferFile, InboundTransferFile,
   TransferMissFile, DottedSkuControlFile, DottedSkuRecoveryFile, SameDayFile, CrossTypeFile, TermSkuLimitFile} \cup
  RestrictedFeeFiles \cup AnchoredSharedFiles
Files == InvalidFiles \cup AcceptedFiles
AllRates == UNION {f.rates : f \in Files}
TermTypes == {"OnDemand", "Reserved", "SavingsPlan"}

ProductSkus(f) == (IF f.sku = "" THEN {} ELSE {f.sku}) \cup DOMAIN f.additionalProducts

DimensionsFor(f, sku) ==
  IF sku = f.sku THEN f.productDimensions ELSE f.additionalProducts[sku]

SelectedSkus(f) ==
  {sku \in ProductSkus(f) : ProductAppliesIn(DimensionsFor(f, sku), RequestedRegion)}

AllDeclaredSkusHaveRates(f) == ProductSkus(f) \subseteq {r.sku : r \in f.rates}

DeclaredTerm(r, f) ==
  /\ r.sku \in ProductSkus(f)
  /\ r.termKey = TermKey(r.sku, r.termCode)
  /\ ValidTermCode(r.termCode)

AdmittedTermKeys(f) ==
  [term \in TermTypes |->
    {WireTermPrefix(r.sku, r.termCode) : r \in {q \in f.rates : q.term = term /\ DeclaredTerm(q, f)}}]

TierBounds == {"0", "00", "09", "10", "010", "20", "Inf"}
TierBound(raw) ==
  CASE raw \in {"0", "00"} -> 0
    [] raw = "09" -> 9
    [] raw \in {"10", "010"} -> 10
    [] raw = "20" -> 20
    [] raw = "Inf" -> 21

IsFixedFee(r) ==
  LET noBound == IF "from" \in DOMAIN r THEN "" ELSE AbsentBound
  IN /\ r.term = "Reserved"
     /\ r.unit = "Quantity"
     /\ r.beginRange = noBound
     /\ r.endRange = noBound

Tier(r) ==
  IF IsFixedFee(r) THEN <<0, 21>>
  ELSE IF r.beginRange \in TierBounds \ {"Inf"} /\ r.endRange \in TierBounds
       THEN LET begin == TierBound(r.beginRange)
                end == TierBound(r.endRange)
            IN IF begin < end THEN <<begin, end>> ELSE <<>>
       ELSE <<>>

EffectiveStart(r) == IF "from" \in DOMAIN r THEN r.from ELSE EffectiveInstant(r.effectiveTimestamp)

FamilyUnit(unit) == IF unit = "Hours" THEN "Hrs" ELSE unit

ScalarUnit(unit) ==
  LET family == FamilyUnit(unit)
  IN CASE family = "Hrs" -> "Hours"
       [] family = "GB-Mo" -> "GBMonth"
       [] family = "Requests" -> "Requests"
       [] family = "Bytes" -> "Bytes"
       [] OTHER -> "none"

ScalarValue(unit, currency, amount, date) ==
  [unit |-> unit, currency |-> currency, amount |-> amount, rateDate |-> date]

NoScalar == ScalarValue("none", "", 0, "")

IsSharedRow(r) == IF "productScope" \in DOMAIN r THEN r.productScope = "shared" ELSE FALSE

FixedFees(rows) ==
  {<<r.currency, r.amountScaled>> :
     r \in {fee \in rows : fee.term \in SupportedTermTypes /\ IsFixedFee(fee) /\
       ~IsSharedRow(fee) /\ fee.appliesTo = <<>>}}

AsRate(r) ==
  LET unit == ScalarUnit(r.unit)
  IN IF r.term \in SupportedTermTypes /\ ~IsSharedRow(r) /\ Tier(r) = <<0, 21>> /\
        r.appliesTo = <<>> /\ unit # "none"
     THEN LET amount == IF "amountScaled" \in DOMAIN r THEN r.amountScaled ELSE r.amount
          IN ScalarValue(unit, r.currency, amount, CalendarDate(EffectiveStart(r)))
     ELSE NoScalar

PriceTwo(rate, usageUnit) ==
  IF rate = NoScalar \/ rate.unit # usageUnit THEN NoScalar
  ELSE [rate EXCEPT !.amount = 2 * @]

ScalarPrices(hits) ==
  {PriceTwo(AsRate(row), ScalarUnit(row.unit)) : row \in hits} \ {NoScalar}

SameRateFamily(r1, r2, admittedKeys) ==
  /\ r1.sku = r2.sku
  /\ RateIdentity(r1, admittedKeys) = RateIdentity(r2, admittedKeys)
  /\ r1.term = r2.term
  /\ r1.termAttributes = r2.termAttributes
  /\ FamilyUnit(r1.unit) = FamilyUnit(r2.unit)
  /\ r1.appliesTo = r2.appliesTo
  /\ r1.currency = r2.currency

SameRateExceptTerm(r1, r2, admittedKeys) ==
  /\ r1.sku = r2.sku
  /\ RateIdentity(r1, admittedKeys) = RateIdentity(r2, admittedKeys)
  /\ r1.termAttributes = r2.termAttributes
  /\ FamilyUnit(r1.unit) = FamilyUnit(r2.unit)
  /\ r1.appliesTo = r2.appliesTo
  /\ r1.currency = r2.currency

TiersOverlap(r1, r2) ==
  LET t1 == Tier(r1)
      t2 == Tier(r2)
  IN IF t1 = <<>> \/ t2 = <<>> THEN FALSE ELSE t1[1] < t2[2] /\ t2[1] < t1[2]

TierConflict(r1, r2) ==
  EffectiveStart(r1) = EffectiveStart(r2) /\ TiersOverlap(r1, r2)

NoRateConflicts(rates, admittedKeys) ==
  \A r1, r2 \in rates :
    (r1 # r2 /\ SameRateFamily(r1, r2, admittedKeys)) => ~TierConflict(r1, r2)

HasDuplicateRates(rates, admittedKeys) ==
  \E r1, r2 \in rates :
    /\ r1 # r2
    /\ SameRateFamily(r1, r2, admittedKeys)
    /\ EffectiveStart(r1) = EffectiveStart(r2)
    /\ Tier(r1) # <<>>
    /\ Tier(r1) = Tier(r2)

CrossTermSameDayBounds(rates, admittedKeys) ==
  /\ NoRateConflicts(rates, admittedKeys)
  /\ \E r1, r2 \in rates :
       /\ r1 # r2
       /\ r1.term # r2.term
       /\ SameRateExceptTerm(r1, r2, admittedKeys)
       /\ EffectiveStart(r1) = EffectiveStart(r2)
       /\ Tier(r1) = Tier(r2)
       /\ ~SameRateFamily(r1, r2, admittedKeys)

EffectiveEnd(rates, r, admittedKeys) ==
  LET startRank == InstantRank(EffectiveStart(r))
      later == {n \in rates :
        /\ InstantRank(EffectiveStart(n)) > startRank
        /\ SameRateFamily(n, r, admittedKeys)
        /\ TiersOverlap(n, r)}
  IN IF later = {}
     THEN "infinity"
     ELSE EffectiveStart(CHOOSE n \in later :
            \A following \in later : InstantRank(EffectiveStart(n)) <= InstantRank(EffectiveStart(following)))

EarliestSuccessor(rates, r, admittedKeys) ==
  LET later == {n \in rates :
        /\ InstantRank(EffectiveStart(n)) > InstantRank(EffectiveStart(r))
        /\ SameRateFamily(n, r, admittedKeys)
        /\ TiersOverlap(n, r)}
      result == EffectiveEnd(rates, r, admittedKeys)
  IN IF later = {}
     THEN result = "infinity"
     ELSE /\ result \in {EffectiveStart(n) : n \in later}
          /\ \A n \in later : InstantRank(result) <= InstantRank(EffectiveStart(n))

Transform(f, r, admittedKeys) ==
  [ partition |-> f.partition,
    region |-> RequestedRegion,
    publication |-> f.publication,
    sourceDate |-> PublicationDate,
    productSku |-> r.sku,
    productDimensions |-> DimensionsFor(f, r.sku),
    productScope |-> ProductScope(DimensionsFor(f, r.sku)),
    sku |-> r.sku,
    term |-> r.term,
    termCode |-> r.termCode,
    termKey |-> r.termKey,
    dimensionCode |-> r.dimensionCode,
    rateCode |-> r.rateCode,
    dimensionKey |-> r.dimensionKey,
    dimensionIdentity |-> RateIdentity(r, admittedKeys),
    termAttributes |-> r.termAttributes,
    unit |-> r.unit,
    beginRange |-> IF r.beginRange = AbsentBound THEN "" ELSE r.beginRange,
    endRange |-> IF r.endRange = AbsentBound THEN "" ELSE r.endRange,
    appliesTo |-> r.appliesTo,
    currency |-> r.currency,
    from |-> EffectiveStart(r),
    to |-> EffectiveEnd(f.rates, r, admittedKeys),
    amountScaled |-> r.amount ]

TransformSet(f) ==
  LET admittedKeys == AdmittedTermKeys(f)
      selected == SelectedSkus(f)
  IN {Transform(f, r, admittedKeys) : r \in {row \in f.rates : row.sku \in selected}}

RequestedSku == [sku |-> Sku, dimensions |-> ProductDimensions(RequestedRegion)]
QueryOn(date) == [sku |-> RequestedSku.sku, dimensions |-> RequestedSku.dimensions, asOf |-> date]
QueryJan == QueryOn("2026-01-15")
LambdaAnyQuery == [QueryJan EXCEPT !.sku = LambdaSku, !.dimensions = LambdaAnyDimensions]
LambdaPartialQuery == [QueryJan EXCEPT !.sku = LambdaSku, !.dimensions = SharedDimensions]
UnsupportedTermQuery == QueryOn(AfterSecondCutover)
QueryAtCutover == QueryOn("2026-02-01")
QueryAtLateCutover == QueryOn("2026-02-15")
QueryRateKeys == [QueryJan EXCEPT !.sku = RevisionSku]
TransferQuery == [QueryJan EXCEPT !.dimensions = TransferDimensions(RequestedRegion, OtherRegion, Outbound)]
ReversedTransferQuery == [QueryJan EXCEPT !.dimensions = TransferDimensions(OtherRegion, RequestedRegion, Outbound)]
InboundTransferQuery == [QueryJan EXCEPT !.dimensions = TransferDimensions(OtherRegion, RequestedRegion, Inbound)]
TransferMissQuery == [QueryJan EXCEPT !.dimensions = TransferDimensions(RequestedRegion, OtherRegion, Inbound)]
SharedQuery == [QueryJan EXCEPT !.dimensions = SharedDimensions]
DottedQueryJan == [QueryJan EXCEPT !.sku = DottedSku]
DottedQueryCutover == [QueryAtCutover EXCEPT !.sku = DottedSku]
QueryBeforeSecond == QueryOn(BeforeSecondCutover)
QueryAtSecond == QueryOn(SecondCutover)
SharedFeeQuery == [SharedQuery EXCEPT !.asOf = SecondCutover]
QueryAfterSecond == QueryOn(AfterSecondCutover)
CrossTypeQueryLate == [QueryAtCutover EXCEPT !.sku = RevisionSku]

RegionalQueries ==
  {QueryOn("2025-12-31"), QueryJan, QueryOn("2026-01-31"), QueryAtCutover,
   QueryAtLateCutover, QueryRateKeys, [QueryJan EXCEPT !.dimensions = ProductDimensions(OtherRegion)]}

QueriesFor(f) ==
  CASE f = TransferFile -> {TransferQuery, ReversedTransferQuery, TransferMissQuery}
    [] f = InboundTransferFile -> {InboundTransferQuery, ReversedTransferQuery}
    [] f = TransferMissFile -> {TransferMissQuery}
    [] f \in AnchoredSharedFiles -> {SharedQuery, QueryJan}
    [] f = UnmatchedRegionFile -> RegionalQueries \cup {SharedQuery}
    [] f \in {DottedSkuControlFile, DottedSkuRecoveryFile} -> {DottedQueryJan, DottedQueryCutover}
    [] f = SameDayFile -> {QueryAtCutover, QueryBeforeSecond, QueryAtSecond, QueryAfterSecond}
    [] f = RestrictedFeeFile -> {QueryAtSecond}
    [] f = SharedFeeFile -> {SharedFeeQuery}
    [] f = CrossTypeFile -> {QueryRateKeys, CrossTypeQueryLate}
    [] OTHER -> RegionalQueries

HitsIn(idx, q) ==
  {e \in idx :
    /\ e.sku = q.sku
    /\ e.productDimensions = q.dimensions
    /\ InstantRank(e.from) <= InstantRank(q.asOf)
    /\ InstantRank(q.asOf) < InstantRank(e.to)}

NoObs ==
  [kind |-> "none", sku |-> "", dimensions |-> {}, asOf |-> "",
   rates |-> {}, prices |-> {}, fixedFees |-> {}, kept |-> {}, reason |-> ""]

Resolve(q, idx) ==
  LET hits == HitsIn(idx, q)
  IN [NoObs EXCEPT !.kind = IF hits = {} THEN "unpriced" ELSE "lookup-hit",
                   !.sku = q.sku, !.dimensions = q.dimensions, !.asOf = q.asOf,
                   !.rates = hits, !.prices = ScalarPrices(hits), !.fixedFees = FixedFees(hits),
                   !.reason = IF hits = {} THEN "no-entry" ELSE ""]

AcceptedObs(newIndex) == [NoObs EXCEPT !.kind = "accepted", !.rates = newIndex]

RejectedObs(priorIndex, reason) ==
  [NoObs EXCEPT !.kind = "rejected", !.kept = priorIndex, !.reason = reason]

ValidScope(f) ==
  LET dimensions == {DimensionsFor(f, sku) : sku \in ProductSkus(f)}
  IN /\ f.partition \in Partitions
     /\ \A d \in dimensions :
          /\ ProductScope(d) # "invalid"
          /\ ScopeRegions(d) \subseteq ProductRegions
     /\ (\E d \in dimensions : HasSharedScope(d)) =>
          \E d \in dimensions : ProductScope(d) \in {"regional", "transfer-from", "transfer-to"}

ConsistentSku(r, f, admittedKeys) ==
  /\ DeclaredTerm(r, f)
  /\ RawRateIdentity(r, admittedKeys) # <<>>
  /\ r.rateCode = r.dimensionCode
  /\ r.dimensionKey = r.dimensionCode

ValidRate(r, f, admittedKeys) ==
  /\ ConsistentSku(r, f, admittedKeys)
  /\ r.termAttributes \in TermAttributeValues
  /\ r.term \in TermTypes
  /\ r.unit \in IndexUnits
  /\ r.appliesTo \in ApplicabilityValues
  /\ r.currency \in Currencies
  /\ r.amount \in Nat
  /\ EffectiveStart(r) # "invalid"
  /\ Tier(r) # <<>>

WellFormed(f) ==
  /\ f.present
  /\ TermSkuDecodeReason(f.termSkuMapBoundary) = ""
  /\ ValidScope(f)
  /\ f.publication = PublicationTimestamp
  /\ f.sku \in {"", Sku, LambdaSku, RevisionSku, DottedSku}
  /\ DOMAIN f.additionalProducts \subseteq {CompetingSku}
  /\ ProductSkus(f) # {}
  /\ f.rates # {}
  /\ AllDeclaredSkusHaveRates(f)
  /\ Cardinality(f.rates) <= MaxIndex
  /\ LET admittedKeys == AdmittedTermKeys(f)
     IN /\ \A r \in f.rates : ValidRate(r, f, admittedKeys)
        /\ NoRateConflicts(f.rates, admittedKeys)

ValidatedFiles == {f \in Files : WellFormed(f)}
CandidateIndexes == [f \in ValidatedFiles |-> TransformSet(f)]

RejectionReason(f) ==
  LET decodeReason == TermSkuDecodeReason(f.termSkuMapBoundary)
  IN IF decodeReason # "" THEN decodeReason
     ELSE IF ~ValidScope(f) THEN "invalid-scope"
     ELSE LET keys == AdmittedTermKeys(f)
          IN IF \E r \in f.rates : ~ConsistentSku(r, f, keys)
             THEN "inconsistent-sku"
             ELSE IF \E r \in f.rates : r.amount < 0 THEN "negative-price"
                  ELSE IF (\A r \in f.rates : ValidRate(r, f, keys)) /\ ~NoRateConflicts(f.rates, keys)
                       THEN IF HasDuplicateRates(f.rates, keys) THEN "duplicate-rate" ELSE "invalid-range"
                       ELSE "malformed"

RateProjection(rows) ==
  {<<r.termCode, r.from, r.to, r.beginRange, r.endRange, r.amountScaled, r.unit, r.currency>> : r \in rows}

FamilyProjection(rows) ==
  {<<r.termCode, r.from, r.to, r.term, r.termAttributes, r.appliesTo,
    r.beginRange, r.endRange, r.amountScaled, r.unit, r.currency>> : r \in rows}

ExpectedEarly == <<EarlyTermCode, "2026-01-01", "2026-02-01", "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedLate == <<LateTermCode, "2026-02-01", "infinity", "00", "010", LateAmount, "Hrs", "USD">>
ExpectedEarlyEuro == <<EarlyTermCode, "2026-01-01", "2026-02-15", "0", "10", EarlyEuroAmount, "Hrs", "EUR">>
ExpectedLateEuro == <<EuroTermCode, "2026-02-15", "infinity", "00", "010", LateEuroAmount, "Hrs", "EUR">>
ExpectedCurrencyRows == {ExpectedEarly, ExpectedLate, ExpectedEarlyEuro, ExpectedLateEuro}
ExpectedScalarEarlyRows ==
  {<<EarlyTermCode, "2026-01-01", "2026-02-01", "0", "Inf", EarlyAmount, "Hrs", "USD">>,
   <<EarlyTermCode, "2026-01-01", "2026-02-01", "0", "Inf", ScalarEarlyEuroAmount, "Hrs", "EUR">>}
ExpectedScalarLateRows ==
  {<<LateTermCode, "2026-02-01", "infinity", "00", "Inf", LateAmount, "Hours", "USD">>,
   <<LateTermCode, "2026-02-01", "infinity", "00", "Inf", ScalarLateEuroAmount, "Hours", "EUR">>}
ExpectedExtraScalarRows ==
  {<<EarlyTermCode, "2026-01-01", "infinity", "0", "Inf", 3, unit, "USD">> : unit \in ExtraSourceUnits}
ExpectedScalarRows == ExpectedScalarEarlyRows \cup ExpectedScalarLateRows \cup ExpectedExtraScalarRows

ExpectedScalarPrices(date) ==
  {ScalarValue("GBMonth", "USD", 6, "2026-01-01"),
   ScalarValue("Requests", "USD", 6, "2026-01-01"),
   ScalarValue("Bytes", "USD", 6, "2026-01-01")} \cup
  (IF date \in {"2026-01-15", "2026-01-31"}
   THEN {ScalarValue("Hours", "USD", 1920000000, "2026-01-01"),
         ScalarValue("Hours", "EUR", 1920000002, "2026-01-01")}
   ELSE {ScalarValue("Hours", "USD", 2080000000, "2026-02-01"),
         ScalarValue("Hours", "EUR", 2080000004, "2026-02-01")})
ExpectedTouching ==
  {<<EarlyTermCode, "2026-01-01", "infinity", "0", "10", EarlyAmount, "Hrs", "USD">>,
   <<LateTermCode, "2026-01-01", "infinity", "010", "Inf", LateAmount, "Hrs", "USD">>}
ExpectedSplitLower ==
  <<RevisionTermCode, "2026-02-01", "infinity", "00", "09", EarlyAmount, "Hrs", "USD">>
ExpectedSplitUpper ==
  <<LateTermCode, "2026-02-01", "2026-02-15", "09", "Inf", LateAmount, "Hrs", "USD">>
ExpectedLaterUpper ==
  <<DuplicateTermCode, "2026-02-15", "infinity", "09", "Inf", EarlyAmount, "Hrs", "USD">>
ExpectedSplitRows == {ExpectedEarly, ExpectedSplitLower, ExpectedSplitUpper, ExpectedLaterUpper}

ExpectedMergeEarly ==
  <<EarlyTermCode, "2026-01-01", "2026-02-15", "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedMergeUpper ==
  <<LateTermCode, "2026-02-01", "2026-02-15", "010", "20", LateAmount, "Hrs", "USD">>
ExpectedMerged ==
  <<RevisionTermCode, "2026-02-15", "infinity", "00", "20", LateAmount, "Hrs", "USD">>
ExpectedMergeRows == {ExpectedMergeEarly, ExpectedMergeUpper, ExpectedMerged}
ExpectedDateEvolutionEarly ==
  <<EarlyTermCode, "2026-01-01", "2026-02-01", "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedDateEvolutionMiddle ==
  <<LateTermCode, "2026-02-01", "2026-02-15", "00", "010", LateAmount, "Hrs", "USD">>
ExpectedDateEvolutionLate ==
  <<DuplicateTermCode, "2026-02-15", "infinity", "00", "010", 1120000000, "Hrs", "USD">>
ExpectedDateEvolutionRows ==
  {ExpectedDateEvolutionEarly, ExpectedDateEvolutionMiddle, ExpectedDateEvolutionLate}
ExpectedFamilyLinuxEarly ==
  <<FamilyLinuxEarlyTermCode, "2026-01-01", "2026-02-01", "OnDemand", TermAttributes,
    <<"Linux", "Shared">>, "00", "Inf", 1200000000, "Hrs", "USD">>
ExpectedFamilyLinuxLate ==
  <<FamilyLinuxLateTermCode, "2026-02-01", "infinity", "OnDemand", TermAttributes,
    <<"Linux", "Shared">>, "00", "Inf", 1300000000, "Hrs", "USD">>
ExpectedFamilyLinuxAlternateEarly ==
  <<FamilyLinuxAlternateEarlyTermCode, "2026-01-15", "2026-02-15", "OnDemand", AlternateTermAttributes,
    <<"Linux", "Shared">>, "00", "Inf", 1400000000, "Hrs", "USD">>
ExpectedFamilyLinuxAlternateLate ==
  <<FamilyLinuxAlternateLateTermCode, "2026-02-15", "infinity", "OnDemand", AlternateTermAttributes,
    <<"Linux", "Shared">>, "00", "Inf", 1500000000, "Hrs", "USD">>
ExpectedFamilyReservedEarly ==
  <<FamilyReservedEarlyTermCode, "2026-01-01", "2026-02-15", "Reserved", TermAttributes,
    <<"Linux", "Shared">>, "00", "Inf", 1600000000, "Hrs", "USD">>
ExpectedFamilyReservedLate ==
  <<FamilyReservedLateTermCode, "2026-02-15", "infinity", "Reserved", TermAttributes,
    <<"Linux", "Shared">>, "00", "Inf", 1700000000, "Hrs", "USD">>
ExpectedFamilyWindowsEarly ==
  <<FamilyWindowsEarlyTermCode, "2026-01-01", "2026-02-15", "OnDemand", TermAttributes,
    <<"Windows", "Shared">>, "00", "Inf", 1800000000, "Hrs", "USD">>
ExpectedFamilyWindowsLate ==
  <<FamilyWindowsLateTermCode, "2026-02-15", "infinity", "OnDemand", TermAttributes,
    <<"Windows", "Shared">>, "00", "Inf", 1900000000, "Hrs", "USD">>
ExpectedFamilyEarlyRows ==
  {ExpectedFamilyLinuxEarly, ExpectedFamilyLinuxAlternateEarly, ExpectedFamilyReservedEarly,
   ExpectedFamilyWindowsEarly}
ExpectedFamilyCutoverRows ==
  {ExpectedFamilyLinuxLate, ExpectedFamilyLinuxAlternateEarly, ExpectedFamilyReservedEarly,
   ExpectedFamilyWindowsEarly}
ExpectedFamilyLateRows ==
  {ExpectedFamilyLinuxLate, ExpectedFamilyLinuxAlternateLate, ExpectedFamilyReservedLate,
   ExpectedFamilyWindowsLate}
ExpectedFamilyEvolutionRows == ExpectedFamilyEarlyRows \cup ExpectedFamilyLateRows
ExpectedKeyControlRows ==
  {<<ControlTermCode, "2026-01-01", "infinity", "0", "10", amount, "Hrs", "USD">> :
    amount \in {EarlyAmount, LateAmount, ControlCompoundAmount, ControlPatchedAmount, ControlUndeclaredAmount}}
ExpectedRepeatedOwnerRows ==
  {<<RepeatedOwnerTermCode, "2026-01-01", "infinity", "0", "10", EarlyAmount, "Hrs", "USD">>}
ExpectedRepeatedOwnerIdentity == <<"X", "hourly">>
ExpectedShorterDeclared == <<"t1", "2026-01-01", "2026-02-01", "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedLongerRepeated == <<"t1.X", "2026-02-01", "infinity", "0", "10", LateAmount, "Hrs", "USD">>
ExpectedLongerOwnerRows == {ExpectedShorterDeclared, ExpectedLongerRepeated}
ExpectedLongerOwnerMetadata ==
  {<<"t1", <<Sku, "t1", "hourly">>, <<"hourly">>>>,
   <<"t1.X", <<Sku, "t1", "X", Sku, "t1", "X", "hourly">>, <<"hourly">>>>}
ExpectedKeyControlMetadata ==
  {<<EarlyAmount, ControlHrsRate.dimensionCode, DimensionIdentity>>,
   <<LateAmount, ControlVersionedRate.dimensionCode, VersionedIdentity>>,
   <<ControlCompoundAmount, ControlCompoundRate.dimensionCode, CompoundIdentity>>,
   <<ControlPatchedAmount, ControlPatchedRate.dimensionCode, <<"rate", "v2", "patch">>>>,
   <<ControlUndeclaredAmount, ControlUndeclaredRate.dimensionCode, <<"X", "t2", "hourly">>>>}

ExpectedTransferRow == <<EarlyTermCode, "2026-01-01", "infinity", "0", "Inf", EarlyAmount, "GB", "USD">>
ExpectedInboundRow == <<EarlyTermCode, "2026-01-01", "infinity", "0", "Inf", LateAmount, "GB", "USD">>
ExpectedSharedRow == <<EarlyTermCode, "2026-01-01", "infinity", "0", "Inf", EarlyAmount, "Hrs", "USD">>
ExpectedDottedControl == <<"t1", "2026-01-01", "infinity", "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedDottedEarly == <<"t1", "2026-01-15", "2026-02-01", "0", "10", ControlPatchedAmount, "Hrs", "USD">>
ExpectedDottedLate == <<"VALID", "2026-02-01", "infinity", "0", "10", ControlUndeclaredAmount, "Hrs", "USD">>

ExpectedSameDayEarly ==
  <<EarlyTermCode, "2026-02-01", SecondCutover, "OnDemand", TermAttributes,
    <<>>, "0", "Inf", EarlyAmount, "Hrs", "USD">>
ExpectedSameDayLate ==
  <<LateTermCode, SecondCutover, "infinity", "OnDemand", TermAttributes,
    <<>>, "00", "Inf", LateAmount, "Hours", "USD">>
ExpectedUpfrontFee(appliesTo) ==
  <<LateTermCode, SecondCutover, "infinity", "Reserved", UpfrontTermAttributes,
    appliesTo, "", "", 341640000, "Quantity", "USD">>
ExpectedUnsupportedTermHourlyRows ==
  {<<EarlyTermCode, "2026-01-01", "infinity", "OnDemand", TermAttributes,
      <<>>, "0", "Inf", EarlyAmount, "Hrs", "USD">>,
   <<EarlyTermCode, "2026-01-01", "infinity", "SavingsPlan", AlternateTermAttributes,
      <<>>, "0", "Inf", EarlyAmount, "Hrs", "USD">>}
ExpectedUnsupportedTermFeeRows ==
  {<<LateTermCode, SecondCutover, "infinity", "SavingsPlan", UpfrontTermAttributes,
      <<>>, "0", "Inf", 341640000, "Quantity", "USD">>}
ExpectedUnsupportedTermRows == ExpectedUnsupportedTermHourlyRows \cup ExpectedUnsupportedTermFeeRows

ExpectedUnsupportedTermLookup(date) ==
  IF InstantRank(date) < InstantRank(SecondCutover)
  THEN ExpectedUnsupportedTermHourlyRows
  ELSE ExpectedUnsupportedTermRows
ExpectedFeeMoney == {<<"USD", 341640000>>}
ExpectedSameDayAtOrAfter == {ExpectedSameDayLate, ExpectedUpfrontFee(<<>>)}
ExpectedSameDayRows == ExpectedSameDayAtOrAfter \cup {ExpectedSameDayEarly}
ExpectedCrossTypeEarly ==
  <<"t1", "2026-01-01", "infinity", "OnDemand", TermAttributes,
    AppliesTo, "0", "10", EarlyAmount, "Hrs", "USD">>
ExpectedCrossTypeLate ==
  <<"t1.X", "2026-02-01", "infinity", "Reserved", TermAttributes,
    AppliesTo, "0", "10", LateAmount, "Hrs", "USD">>
ExpectedCrossTypeRows == {ExpectedCrossTypeEarly, ExpectedCrossTypeLate}

FamilyProjectionFiles == {FamilyEvolutionFile, CrossTypeFile, UnsupportedTermFile} \cup FixedFeeFiles

ExpectedFamilyRows(f) ==
  CASE f = FamilyEvolutionFile -> ExpectedFamilyEvolutionRows
    [] f = SameDayFile -> ExpectedSameDayRows
    [] f = RestrictedFeeFile -> {ExpectedUpfrontFee(<<"other">>)}
    [] f = SharedFeeFile -> {ExpectedUpfrontFee(<<>>)}
    [] f = UnsupportedTermFile -> ExpectedUnsupportedTermRows
    [] f = CrossTypeFile -> ExpectedCrossTypeRows

AtOrAfterSecondCutover(date) == date \in {SecondCutover, AfterSecondCutover}

ExpectedRows(f) ==
  CASE f \in {ValidFile, TermSkuLimitFile, LambdaAnyFile} -> {ExpectedEarly, ExpectedLate}
    [] f = UnsupportedTermFile -> ExpectedUnsupportedTermRows
    [] f = CurrencyFile -> ExpectedCurrencyRows
    [] f = ScalarFile -> ExpectedScalarRows
    [] f = TouchingTierFile -> ExpectedTouching
    [] f = SplitRevisionFile -> ExpectedSplitRows
    [] f = MergeRevisionFile -> ExpectedMergeRows
    [] f = DateEvolutionFile -> ExpectedDateEvolutionRows
    [] f = RateKeyControlFile -> ExpectedKeyControlRows
    [] f = RepeatedOwnerControlFile -> ExpectedRepeatedOwnerRows
    [] f = LongerOwnerControlFile -> ExpectedLongerOwnerRows
    [] f = TransferFile -> {ExpectedTransferRow}
    [] f = InboundTransferFile -> {ExpectedInboundRow}
    [] f \in AnchoredSharedFiles -> {ExpectedSharedRow}
    [] f = DottedSkuControlFile -> {ExpectedDottedControl}
    [] f = DottedSkuRecoveryFile -> {ExpectedDottedEarly, ExpectedDottedLate}
    [] OTHER -> {}

ExpectedSplitLookup(date) ==
  CASE date = "2026-02-01" -> {ExpectedSplitLower, ExpectedSplitUpper}
    [] date = "2026-02-15" -> {ExpectedSplitLower, ExpectedLaterUpper}
    [] OTHER -> {ExpectedEarly}

ExpectedMergeLookup(date) ==
  CASE date = "2026-02-01" -> {ExpectedMergeEarly, ExpectedMergeUpper}
    [] date = "2026-02-15" -> {ExpectedMerged}
    [] OTHER -> {ExpectedMergeEarly}

ExpectedDateEvolutionLookup(date) ==
  CASE date \in {"2026-01-15", "2026-01-31"} -> {ExpectedDateEvolutionEarly}
    [] date = "2026-02-01" -> {ExpectedDateEvolutionMiddle}
    [] date = "2026-02-15" -> {ExpectedDateEvolutionLate}
    [] OTHER -> {}

ExpectedFamilyLookup(date) ==
  CASE date \in {"2026-01-15", "2026-01-31"} -> ExpectedFamilyEarlyRows
    [] date = "2026-02-01" -> ExpectedFamilyCutoverRows
    [] date = "2026-02-15" -> ExpectedFamilyLateRows
    [] OTHER -> {}

ExpectedLookup(f, q) ==
  IF q.sku # f.sku \/ q.dimensions # f.productDimensions \/ q.asOf = "2025-12-31"
  THEN {}
  ELSE LET usd == IF q.asOf \in {"2026-01-15", "2026-01-31"} THEN ExpectedEarly ELSE ExpectedLate
           eur == IF q.asOf = "2026-02-15" THEN ExpectedLateEuro ELSE ExpectedEarlyEuro
       IN CASE f = TransferFile -> {ExpectedTransferRow}
             [] f = InboundTransferFile -> {ExpectedInboundRow}
             [] f \in AnchoredSharedFiles -> {ExpectedSharedRow}
             [] f = LambdaAnyFile -> {ExpectedEarly}
             [] f = UnsupportedTermFile -> ExpectedUnsupportedTermLookup(q.asOf)
             [] f = DottedSkuControlFile -> {ExpectedDottedControl}
             [] f = DottedSkuRecoveryFile ->
                  IF q.asOf = "2026-01-15" THEN {ExpectedDottedEarly} ELSE {ExpectedDottedLate}
             [] f = TouchingTierFile -> ExpectedTouching
             [] f \in {ValidFile, TermSkuLimitFile} -> {usd}
             [] f = CurrencyFile -> {usd, eur}
             [] f = ScalarFile -> ExpectedExtraScalarRows \cup
                  (IF q.asOf \in {"2026-01-15", "2026-01-31"}
                   THEN ExpectedScalarEarlyRows ELSE ExpectedScalarLateRows)
             [] f = SplitRevisionFile -> ExpectedSplitLookup(q.asOf)
             [] f = MergeRevisionFile -> ExpectedMergeLookup(q.asOf)
             [] f = DateEvolutionFile -> ExpectedDateEvolutionLookup(q.asOf)
             [] f = FamilyEvolutionFile -> ExpectedFamilyLookup(q.asOf)
             [] f = SameDayFile ->
                  IF AtOrAfterSecondCutover(q.asOf) THEN ExpectedSameDayAtOrAfter ELSE {ExpectedSameDayEarly}
             [] f \in RestrictedFeeFiles -> ExpectedFamilyRows(f)
             [] f = CrossTypeFile ->
                  IF q = CrossTypeQueryLate THEN ExpectedCrossTypeRows ELSE {ExpectedCrossTypeEarly}
             [] f = RateKeyControlFile -> ExpectedKeyControlRows
             [] f = RepeatedOwnerControlFile -> ExpectedRepeatedOwnerRows
             [] f = LongerOwnerControlFile ->
                  IF q.asOf \in {"2026-01-15", "2026-01-31"}
                  THEN {ExpectedShorterDeclared} ELSE {ExpectedLongerRepeated}
             [] OTHER -> {}

MatchesRows(rows, expected) ==
  /\ RateProjection(rows) = expected
  /\ Cardinality(rows) = Cardinality(expected)

MatchesFamilyRows(rows, expected) ==
  /\ FamilyProjection(rows) = expected
  /\ Cardinality(rows) = Cardinality(expected)

LookupAs(result, q, expected) ==
  /\ result.kind = "lookup-hit"
  /\ result.sku = q.sku
  /\ result.dimensions = q.dimensions
  /\ result.asOf = q.asOf
  /\ result.reason = ""
  /\ MatchesRows(result.rates, expected)

VARIABLES src, index, published, acceptedFile, rejectedFile,
          observed, postRejectionRejection, postRejectionEarlyLookup, postRejectionCutoverLookup,
          priorKind, happyStep, evolutionStep, familyStep, ownerStep, attempts

FamilyLookupAs(result, q, expected) ==
  /\ result.kind = "lookup-hit"
  /\ result.sku = q.sku
  /\ result.dimensions = q.dimensions
  /\ result.asOf = q.asOf
  /\ result.reason = ""
  /\ MatchesFamilyRows(result.rates, expected)
  /\ result.rates \subseteq published

AdvanceDateEvolution(step, f, result) ==
  CASE f = DateEvolutionFile /\ result.kind = "accepted" /\ MatchesRows(result.rates, ExpectedDateEvolutionRows) ->
         IF step = 0 THEN 1 ELSE step
    [] step = 1 /\ LookupAs(result, QueryJan, {ExpectedDateEvolutionEarly}) -> 2
    [] step = 2 /\ LookupAs(result, QueryAtCutover, {ExpectedDateEvolutionMiddle}) -> 3
    [] step = 3 /\ LookupAs(result, QueryAtLateCutover, {ExpectedDateEvolutionLate}) -> 4
    [] OTHER -> 0

AdvanceFamilyEvolution(step, f, result) ==
  CASE f = FamilyEvolutionFile /\ result.kind = "accepted" /\ MatchesFamilyRows(result.rates, ExpectedFamilyEvolutionRows) ->
         IF step = 0 THEN 1 ELSE step
    [] step = 1 /\ FamilyLookupAs(result, QueryJan, ExpectedFamilyEarlyRows) -> 2
    [] step = 2 /\ FamilyLookupAs(result, QueryAtCutover, ExpectedFamilyCutoverRows) -> 3
    [] step = 3 /\ FamilyLookupAs(result, QueryAtLateCutover, ExpectedFamilyLateRows) -> 4
    [] OTHER -> 0

HappyLookupAs(result, q) ==
  /\ LookupAs(result, q, ExpectedLookup(acceptedFile, q))
  /\ result.prices = (IF acceptedFile = ScalarFile THEN ExpectedScalarPrices(q.asOf) ELSE {})

AdvanceHappy(step, f, result) ==
  IF result.kind = "accepted"
  THEN IF f \in {ValidFile, ScalarFile} /\ MatchesRows(result.rates, ExpectedRows(f))
       THEN IF step = 3 /\ f = acceptedFile THEN 4 ELSE 1
       ELSE 0
  ELSE IF acceptedFile \notin {ValidFile, ScalarFile} THEN 0
       ELSE CASE step = 1 /\ HappyLookupAs(result, QueryJan) -> 2
              [] step = 2 /\ HappyLookupAs(result, QueryAtCutover) -> 3
              [] step = 4 /\ HappyLookupAs(result, QueryJan) -> 5
              [] step = 5 /\ HappyLookupAs(result, QueryAtCutover) -> 6
              [] OTHER -> 0

RetainedRejection(result, f, expected, reason) ==
  /\ acceptedFile = f
  /\ result = RejectedObs(published, reason)
  /\ index = published
  /\ MatchesRows(published, expected)

RetainedOwnerRejection(result, f, expected) == RetainedRejection(result, f, expected, "inconsistent-sku")

RetainedFeeRejection(result) ==
  /\ acceptedFile = SameDayFile
  /\ result = RejectedObs(published, "malformed")
  /\ index = published
  /\ MatchesFamilyRows(published, ExpectedSameDayRows)
  /\ FixedFees(published) = ExpectedFeeMoney

MissAs(result, q) ==
  /\ result.kind = "unpriced"
  /\ result.sku = q.sku
  /\ result.dimensions = q.dimensions
  /\ result.asOf = q.asOf
  /\ result.reason = "no-entry"
  /\ result.rates = {}
  /\ result.prices = {}
  /\ result.fixedFees = {}

AdvanceOwnerValidation(step, f, result) ==
  CASE step = 0 /\ f = DottedSkuControlFile /\ result.kind = "accepted" /\
         MatchesRows(result.rates, {ExpectedDottedControl}) -> 14
    [] step = 14 /\ f = DottedSkuBadFile /\
         RetainedRejection(result, DottedSkuControlFile, {ExpectedDottedControl}, "inconsistent-sku") -> 15
    [] step = 15 /\ f = DottedSkuRecoveryFile /\ result.kind = "accepted" /\
         MatchesRows(result.rates, {ExpectedDottedEarly, ExpectedDottedLate}) -> 16
    [] step = 16 /\ f = Nil /\ LookupAs(result, DottedQueryJan, {ExpectedDottedEarly}) -> 17
    [] step = 17 /\ f = Nil /\ LookupAs(result, DottedQueryCutover, {ExpectedDottedLate}) -> 18
    [] step \in {0, 2} /\ f = RepeatedOwnerControlFile /\ result.kind = "accepted" /\
         MatchesRows(result.rates, ExpectedRepeatedOwnerRows) -> step + 1
    [] step = 2 /\ f = LongerOwnerControlFile /\ result.kind = "accepted" /\
         MatchesRows(result.rates, ExpectedLongerOwnerRows) -> 11
    [] step = 11 /\ f = Nil /\ LookupAs(result, QueryJan, {ExpectedShorterDeclared}) -> 12
    [] step = 12 /\ f = Nil /\ LookupAs(result, QueryAtCutover, {ExpectedLongerRepeated}) -> 13
    [] step \in {1, 3} /\ f = RepeatedOwnerCompetingFile /\
         RetainedOwnerRejection(result, RepeatedOwnerControlFile, ExpectedRepeatedOwnerRows) ->
         IF step = 1 THEN 2 ELSE 5
    [] step = 3 /\ f = Nil /\ LookupAs(result, QueryRateKeys, ExpectedRepeatedOwnerRows) -> 4
    [] step \in {0, 7} /\ f = LongerOwnerControlFile /\ result.kind = "accepted" /\
         MatchesRows(result.rates, ExpectedLongerOwnerRows) -> IF step = 0 THEN 6 ELSE 8
    [] step = 6 /\ f = EmptyTermComponentFile /\
         RetainedOwnerRejection(result, LongerOwnerControlFile, ExpectedLongerOwnerRows) -> 7
    [] step = 8 /\ f = Nil /\ LookupAs(result, QueryJan, {ExpectedShorterDeclared}) -> 9
    [] step = 9 /\ f = Nil /\ LookupAs(result, QueryAtCutover, {ExpectedLongerRepeated}) -> 10
    [] step = 0 /\ f = TransferFile /\ result.kind = "accepted" -> 19
    [] step = 19 /\ f = Nil /\ LookupAs(result, TransferQuery, {ExpectedTransferRow}) -> 20
    [] step = 20 /\ f = Nil /\ MissAs(result, ReversedTransferQuery) -> 21
    [] step = 21 /\ f = InboundTransferFile /\ result.kind = "accepted" -> 22
    [] step = 22 /\ f = Nil /\ LookupAs(result, InboundTransferQuery, {ExpectedInboundRow}) -> 23
    [] step = 0 /\ f = SharedFile /\ result.kind = "accepted" -> 24
    [] step = 24 /\ f = Nil /\ LookupAs(result, SharedQuery, {ExpectedSharedRow}) /\
         (\A row \in result.rates : row.appliesTo = <<>>) /\ result.prices = {} -> 25
    [] step = 25 /\ f = UnmatchedRegionFile /\ result.kind = "accepted" /\ result.rates = {} -> 26
    [] step = 26 /\ f = Nil /\ MissAs(result, SharedQuery) -> 27
    [] step = 0 /\ f = SameDayFile /\ result.kind = "accepted" /\
         MatchesFamilyRows(result.rates, ExpectedSameDayRows) -> 28
    [] step = 28 /\ f = Nil /\ FamilyLookupAs(result, QueryAtCutover, {ExpectedSameDayEarly}) -> 29
    [] step = 29 /\ f = Nil /\ FamilyLookupAs(result, QueryBeforeSecond, {ExpectedSameDayEarly}) -> 30
    [] step = 30 /\ f = Nil /\ FamilyLookupAs(result, QueryAtSecond, ExpectedSameDayAtOrAfter) -> 31
    [] step = 31 /\ f = Nil /\ FamilyLookupAs(result, QueryAfterSecond, ExpectedSameDayAtOrAfter) -> 32
    [] step = 28 /\ f = BeginOnlyFeeFile /\ RetainedFeeRejection(result) -> 33
    [] step = 33 /\ f = EndOnlyFeeFile /\ RetainedFeeRejection(result) -> 34
    [] step = 34 /\ f = Nil /\ FamilyLookupAs(result, QueryAtSecond, ExpectedSameDayAtOrAfter) -> 35
    [] step = 0 /\ f = CrossTypeFile /\ result.kind = "accepted" /\
         MatchesFamilyRows(result.rates, ExpectedCrossTypeRows) -> 36
    [] step = 36 /\ f = Nil /\ FamilyLookupAs(result, QueryRateKeys, {ExpectedCrossTypeEarly}) -> 37
    [] step = 37 /\ f = Nil /\ FamilyLookupAs(result, CrossTypeQueryLate, ExpectedCrossTypeRows) -> 38
    [] step = 0 /\ f = LambdaAnyFile /\ result.kind = "accepted" -> 39
    [] step = 39 /\ f = Nil /\ LookupAs(result, LambdaAnyQuery, {ExpectedEarly}) -> 40
    [] step = 40 /\ f = Nil /\ MissAs(result, LambdaPartialQuery) -> 41
    [] OTHER -> 0

vars == <<src, index, published, acceptedFile, rejectedFile,
          observed, postRejectionRejection, postRejectionEarlyLookup, postRejectionCutoverLookup,
          priorKind, happyStep, evolutionStep, familyStep, ownerStep, attempts>>

Init ==
  /\ src = Nil
  /\ index = {}
  /\ published = {}
  /\ acceptedFile = Nil
  /\ rejectedFile = Nil
  /\ observed = NoObs
  /\ postRejectionRejection = NoObs
  /\ postRejectionEarlyLookup = NoObs
  /\ postRejectionCutoverLookup = NoObs
  /\ priorKind = "none"
  /\ happyStep = 0
  /\ evolutionStep = 0
  /\ familyStep = 0
  /\ ownerStep = 0
  /\ attempts = 0

Receive(f) ==
  /\ ~src.present
  /\ attempts < MaxAttempts - 1
  /\ src' = f
  /\ attempts' = attempts + 1
  /\ UNCHANGED <<index, published, acceptedFile, rejectedFile,
                  observed, postRejectionRejection, postRejectionEarlyLookup,
                  postRejectionCutoverLookup, priorKind, happyStep,
                  evolutionStep, familyStep, ownerStep>>

Observe(f, result) ==
  /\ observed' = result
  /\ postRejectionRejection' =
       IF f = CorruptFile /\ acceptedFile = ValidFile /\ result.kind = "rejected"
       THEN result ELSE postRejectionRejection
  /\ postRejectionEarlyLookup' =
       IF rejectedFile = CorruptFile /\ acceptedFile = ValidFile /\
          LookupAs(result, QueryJan, {ExpectedEarly})
       THEN result ELSE postRejectionEarlyLookup
  /\ postRejectionCutoverLookup' =
       IF rejectedFile = CorruptFile /\ acceptedFile = ValidFile /\
          LookupAs(result, QueryAtCutover, {ExpectedLate})
       THEN result ELSE postRejectionCutoverLookup
  /\ priorKind' = observed.kind
  /\ happyStep' = AdvanceHappy(happyStep, f, result)
  /\ evolutionStep' = AdvanceDateEvolution(evolutionStep, f, result)
  /\ familyStep' = AdvanceFamilyEvolution(familyStep, f, result)
  /\ ownerStep' = AdvanceOwnerValidation(ownerStep, f, result)
  /\ attempts' = attempts + 1

Activate ==
  /\ src \in ValidatedFiles
  /\ attempts < MaxAttempts
  /\ LET newIndex == CandidateIndexes[src]
     IN /\ index' = newIndex
        /\ published' = newIndex
        /\ Observe(src, AcceptedObs(newIndex))
  /\ acceptedFile' = src
  /\ src' = Nil
  /\ UNCHANGED rejectedFile

Discard ==
  /\ src.present
  /\ src \notin ValidatedFiles
  /\ attempts < MaxAttempts
  /\ Observe(src, RejectedObs(index, RejectionReason(src)))
  /\ rejectedFile' = src
  /\ src' = Nil
  /\ UNCHANGED <<index, published, acceptedFile>>

Query ==
  /\ ~src.present
  /\ attempts < MaxAttempts
  /\ \E q \in QueriesFor(acceptedFile) : Observe(Nil, Resolve(q, published))
  /\ UNCHANGED <<src, index, published, acceptedFile, rejectedFile>>

Terminal ==
  /\ attempts = MaxAttempts
  /\ UNCHANGED vars

NextFrom(files) ==
  \/ \E f \in files : Receive(f)
  \/ Activate
  \/ Discard
  \/ Query
  \/ Terminal

EligibilityFiles == {ValidFile, MixedMissingTermsFile, UnsupportedTermFile} \cup RestrictedFeeFiles

Next ==
  NextFrom(Files \ (CompatibilityFiles \cup {MixedMissingTermsFile} \cup RestrictedFeeFiles \cup
    (SharedProvenanceFiles \ {SharedFile}) \cup TermSkuDecodeFiles))
Spec == Init /\ [][Next]_vars

CompatibilitySpec == Init /\ [][NextFrom(CompatibilityFiles)]_vars
EligibilitySpec == Init /\ [][NextFrom(EligibilityFiles)]_vars

MissingTermsSpec == Init /\ [][NextFrom({ValidFile, MissingTermsFile, EmptyProductsTermsFile})]_vars
TierRejectionSpec == Init /\ [][NextFrom({ScalarFile, AliasDuplicateFile, OverlapFile})]_vars

RepeatedOwnerSpec ==
  Init /\ [][NextFrom({RepeatedOwnerControlFile, RepeatedOwnerCompetingFile})]_vars
RepeatedOwnerRecoverySpec ==
  Init /\ [][NextFrom({RepeatedOwnerControlFile, RepeatedOwnerCompetingFile,
    LongerOwnerControlFile})]_vars
RepeatedOwnerForeignSpec == Init /\ [][NextFrom({LongerOwnerControlFile, RepeatedOwnerForeignFile})]_vars
TermComponentSpec ==
  Init /\ [][NextFrom({LongerOwnerControlFile, EmptyTermComponentFile})]_vars

ScalarPricingSpec == Init /\ [][NextFrom({ScalarFile, FamilyEvolutionFile})]_vars

ScopeApplicabilitySpec ==
  Init /\ [][NextFrom({TransferFile, InboundTransferFile, TransferMissFile,
    SharedFile, LambdaAnyFile, SameEndpointTransferFile, PartialTransferFile, UnmatchedRegionFile})]_vars
LambdaAnySpec == Init /\ [][NextFrom({LambdaAnyFile})]_vars
UnsupportedTermSpec == Init /\ [][NextFrom({UnsupportedTermFile})]_vars
SameEndpointTransferSpec == Init /\ [][NextFrom({ValidFile, SameEndpointTransferFile})]_vars
SharedProvenanceSpec == Init /\ [][NextFrom(SharedProvenanceFiles)]_vars
TermSkuDecodeSpec == Init /\ [][NextFrom(TermSkuDecodeFiles)]_vars
DottedSkuSpec == Init /\ [][NextFrom({DottedSkuControlFile, DottedSkuBadFile, DottedSkuRecoveryFile})]_vars

ResultKinds == {"none", "accepted", "rejected", "lookup-hit", "unpriced"}

TypeOK ==
  /\ src \in {Nil} \cup Files
  /\ acceptedFile \in {Nil} \cup AcceptedFiles
  /\ rejectedFile \in {Nil} \cup InvalidFiles
  /\ observed.kind \in ResultKinds
  /\ postRejectionRejection.kind \in ResultKinds
  /\ postRejectionEarlyLookup.kind \in ResultKinds
  /\ postRejectionCutoverLookup.kind \in ResultKinds
  /\ priorKind \in ResultKinds
  /\ happyStep \in 0..6
  /\ evolutionStep \in 0..4
  /\ familyStep \in 0..4
  /\ ownerStep \in 0..41
  /\ attempts \in 0..MaxAttempts
  /\ Cardinality(index) <= MaxIndex
  /\ Cardinality(published) <= MaxIndex
  /\ Cardinality(observed.rates) <= MaxIndex
  /\ Cardinality(observed.prices) <= MaxIndex
  /\ Cardinality(observed.fixedFees) <= MaxIndex
  /\ Cardinality(observed.kept) <= MaxIndex
  /\ Cardinality(postRejectionRejection.rates) <= MaxIndex
  /\ Cardinality(postRejectionRejection.prices) <= MaxIndex
  /\ Cardinality(postRejectionRejection.fixedFees) <= MaxIndex
  /\ Cardinality(postRejectionRejection.kept) <= MaxIndex
  /\ Cardinality(postRejectionEarlyLookup.rates) <= MaxIndex
  /\ Cardinality(postRejectionEarlyLookup.prices) <= MaxIndex
  /\ Cardinality(postRejectionEarlyLookup.fixedFees) <= MaxIndex
  /\ Cardinality(postRejectionEarlyLookup.kept) <= MaxIndex
  /\ Cardinality(postRejectionCutoverLookup.rates) <= MaxIndex
  /\ Cardinality(postRejectionCutoverLookup.prices) <= MaxIndex
  /\ Cardinality(postRejectionCutoverLookup.fixedFees) <= MaxIndex
  /\ Cardinality(postRejectionCutoverLookup.kept) <= MaxIndex

EntryMetadata(e, f) ==
  /\ e.partition = "aws"
  /\ e.region = RequestedRegion
  /\ e.publication = PublicationTimestamp
  /\ e.sourceDate = "2026-03-01"
  /\ e.productSku \in ProductSkus(f)
  /\ e.productDimensions = DimensionsFor(f, e.productSku)
  /\ ProductAppliesIn(e.productDimensions, e.region)
  /\ e.productScope =
       CASE f = TransferFile -> "transfer-from"
         [] f = InboundTransferFile -> "transfer-to"
         [] f \in AnchoredSharedFiles \cup {SharedFeeFile, LambdaAnyFile} -> "shared"
         [] OTHER -> "regional"
  /\ e.sku = e.productSku
  /\ e.term \in TermTypes
  /\ e.termAttributes \in TermAttributeValues
  /\ e.appliesTo \in ApplicabilityValues
  /\ e.termKey = TermKey(e.sku, e.termCode)
  /\ e.rateCode = e.dimensionCode
  /\ e.dimensionKey = e.dimensionCode

Retention ==
  /\ index = published
  /\ IF acceptedFile \in FamilyProjectionFiles
     THEN MatchesFamilyRows(index, ExpectedFamilyRows(acceptedFile))
     ELSE MatchesRows(index, ExpectedRows(acceptedFile))
  /\ \A e \in index : EntryMetadata(e, acceptedFile)
  /\ CASE acceptedFile = RateKeyControlFile ->
            {<<e.amountScaled, e.dimensionCode, e.dimensionIdentity>> : e \in index} = ExpectedKeyControlMetadata
       [] acceptedFile = RepeatedOwnerControlFile ->
            \A e \in index :
              /\ e.dimensionCode = RepeatedOwnerSuffixRate.dimensionCode
              /\ e.dimensionIdentity = ExpectedRepeatedOwnerIdentity
       [] acceptedFile = LongerOwnerControlFile ->
            {<<e.termCode, e.dimensionCode, e.dimensionIdentity>> : e \in index} = ExpectedLongerOwnerMetadata
       [] acceptedFile \in {DottedSkuControlFile, DottedSkuRecoveryFile} ->
            \A e \in index :
              /\ e.dimensionIdentity = <<"S", "XX", "hourly">>
              /\ e.dimensionCode =
                   CASE acceptedFile = DottedSkuControlFile -> <<"S", "X", "t1", "S", "XX", "hourly">>
                     [] e.termCode = "t1" -> <<"S", "X", "t1", "S", "X", "t1", "S", "XX", "hourly">>
                     [] OTHER -> <<"S", "X", "VALID", "S", "XX", "hourly">>
       [] acceptedFile = CrossTypeFile ->
            {<<e.term, e.dimensionCode, e.dimensionIdentity>> : e \in index} =
              {<<"OnDemand", <<RevisionSku, "t1", "X", "hourly">>, <<"X", "hourly">>>>,
               <<"Reserved", <<RevisionSku, "t1", "X", "hourly">>, <<"hourly">>>>}
       [] acceptedFile = UnsupportedTermFile ->
            \A e \in index :
              /\ e.dimensionIdentity = RawRateIdentity(e, AdmittedTermKeys(acceptedFile))
              /\ e.dimensionCode = WireDimensionKey(Sku, e.termCode, e.dimensionIdentity)
       [] acceptedFile \in FixedFeeFiles ->
            /\ FixedFees(index) = (IF acceptedFile = SameDayFile THEN ExpectedFeeMoney ELSE {})
            /\ \A e \in index :
                 LET identity == IF e.term = "Reserved" THEN <<"upfront">> ELSE DimensionIdentity
                 IN /\ e.dimensionIdentity = identity
                    /\ e.dimensionCode = WireDimensionKey(Sku, e.termCode, identity)
       [] acceptedFile = ScalarFile ->
            \A e \in index :
              /\ e.appliesTo = <<>>
              /\ e.dimensionIdentity = (IF e.unit \in {"Hrs", "Hours"} THEN DimensionIdentity ELSE <<e.unit>>)
              /\ e.dimensionCode = WireDimensionKey(Sku, e.termCode, e.dimensionIdentity)
       [] OTHER ->
            \A e \in index :
              /\ e.dimensionCode = WireDimensionKey(e.sku, e.termCode, DimensionIdentity)
              /\ e.dimensionIdentity = DimensionIdentity

AcceptedSound ==
  observed.kind = "accepted" =>
    /\ acceptedFile \in AcceptedFiles
    /\ observed.rates = published
    /\ observed.prices = {}
    /\ observed.fixedFees = {}
    /\ observed.reason = ""

RejectionSound ==
  observed.kind = "rejected" =>
    /\ rejectedFile \in InvalidFiles
    /\ observed.reason =
         CASE rejectedFile \in ScopeFailures -> "invalid-scope"
           [] rejectedFile = TermSkuOverflowFile -> "too-many-entries"
           [] rejectedFile = BadEuroFile -> "negative-price"
           [] rejectedFile \in SkuFailures -> "inconsistent-sku"
           [] rejectedFile \in {CorruptFile, IdenticalPriceDuplicateFile, AliasDuplicateFile} -> "duplicate-rate"
           [] rejectedFile = OverlapFile -> "invalid-range"
           [] OTHER -> "malformed"
    /\ observed.rates = {}
    /\ observed.prices = {}
    /\ observed.fixedFees = {}
    /\ observed.kept = published

ObservedQuery == [sku |-> observed.sku, dimensions |-> observed.dimensions, asOf |-> observed.asOf]

ExpectedLookupPrices(f, date) ==
  CASE f = ScalarFile -> ExpectedScalarPrices(date)
    [] f = UnsupportedTermFile ->
         {ScalarValue("Hours", "USD", 2 * EarlyAmount, "2026-01-01")}
    [] f = SameDayFile ->
         {ScalarValue("Hours", "USD", IF AtOrAfterSecondCutover(date) THEN 2080000000 ELSE 1920000000, "2026-02-01")}
    [] OTHER -> {}

LookupSound ==
  observed.kind \in {"lookup-hit", "unpriced"} =>
    LET expected == ExpectedLookup(acceptedFile, ObservedQuery)
    IN /\ ObservedQuery \in QueriesFor(acceptedFile)
       /\ IF expected = {}
          THEN MissAs(observed, ObservedQuery)
          ELSE IF acceptedFile \in FamilyProjectionFiles
               THEN FamilyLookupAs(observed, ObservedQuery, expected)
               ELSE /\ LookupAs(observed, ObservedQuery, expected)
                    /\ observed.rates \subseteq published
       /\ observed.prices =
            (IF expected # {} THEN ExpectedLookupPrices(acceptedFile, observed.asOf) ELSE {})
       /\ observed.fixedFees =
            (IF expected # {} /\ acceptedFile = SameDayFile /\ AtOrAfterSecondCutover(observed.asOf)
             THEN ExpectedFeeMoney ELSE {})

InvalidRates(f) ==
  LET admittedKeys == AdmittedTermKeys(f)
  IN {r \in f.rates : ~ValidRate(r, f, admittedKeys)}

FixtureClassification ==
  /\ ValidatedFiles = AcceptedFiles
  /\ LET global == [ValidFile EXCEPT !.productDimensions = GlobalDimensions]
     IN /\ WellFormed(global)
        /\ TransformSet(global) = {}
  /\ \A f \in AnchoredSharedFiles :
       /\ SelectedSkus(f) = {Sku}
       /\ CandidateIndexes[f] = TransformSet(SharedFile)
  /\ LET globalOnlyAnchor == SharedWithAnchor(GlobalDimensions)
     IN /\ ~ValidScope(globalOnlyAnchor)
        /\ RejectionReason(globalOnlyAnchor) = "invalid-scope"
  /\ ProductScope(DimensionsFor(SharedForeignAnchorFile, CompetingSku)) = "regional"
  /\ ScopeRegions(DimensionsFor(SharedForeignAnchorFile, CompetingSku)) = {ForeignRegion}
  /\ LET foreignEndpoint == SharedWithAnchor(TransferDimensions(RequestedRegion, ForeignRegion, Outbound))
     IN /\ ProductAppliesIn(DimensionsFor(foreignEndpoint, CompetingSku), RequestedRegion)
        /\ RejectionReason(foreignEndpoint) = "invalid-scope"
  /\ TermSkuDecodeReason(TermSkuMapBoundary(MaxTermSkus, "end")) = ""
  /\ TermSkuDecodeReason(TermSkuMapBoundary(MaxTermSkus - 1, "malformed-value")) = "malformed"
  /\ TermSkuDecodeReason(TermSkuMapBoundary(MaxTermSkus, "valid-value")) = "too-many-entries"
  /\ RejectionReason(TermSkuOverflowFile) = "too-many-entries"
  /\ AdmittedTermKeys(DottedSkuBadFile)["OnDemand"] = {<<"S", "X", "t1">>}
  /\ InvalidRates(DottedSkuBadFile) = {DottedSiblingRate, RepeatedDottedSiblingRate}
  /\ NoRateConflicts(DottedSkuBadFile.rates, AdmittedTermKeys(DottedSkuBadFile))
  /\ \A origin, destination \in ProductRegions :
       \A region \in ProductRegions :
         /\ ProductAppliesIn(TransferDimensions(origin, destination, Outbound), region) =
              (origin # destination /\ region = origin)
         /\ ProductAppliesIn(TransferDimensions(origin, destination, Inbound), region) =
              (origin # destination /\ region = destination)
  /\ \A region \in ProductRegions :
       /\ ~ProductAppliesIn(TransferDimensions(region, region, Outbound), region)
       /\ ~ProductAppliesIn(TransferDimensions(region, region, Inbound), region)
  /\ ~ValidScope([TransferFile EXCEPT
       !.productDimensions = TransferDimensions(RequestedRegion, RequestedRegion, Outbound)])
  /\ RejectionReason(SameEndpointTransferFile) = "invalid-scope"
  /\ \A region \in ProductRegions :
       /\ ProductAppliesIn(SharedDimensions, region)
       /\ ProductAppliesIn(LambdaAnyDimensions, region)
       /\ ~ProductAppliesIn(GlobalDimensions, region)
  /\ ProductSkus(LambdaAnyFile) = {LambdaSku, CompetingSku}
  /\ SelectedSkus(LambdaAnyFile) = {LambdaSku}
  /\ AllDeclaredSkusHaveRates(LambdaAnyFile)
  /\ LambdaAnyFile.productDimensions = LambdaAnyDimensions
  /\ {r.sku : r \in LambdaAnyFile.rates} = ProductSkus(LambdaAnyFile)
  /\ LookupAs(Resolve(LambdaAnyQuery, CandidateIndexes[LambdaAnyFile]), LambdaAnyQuery, {ExpectedEarly})
  /\ MissAs(Resolve(LambdaPartialQuery, CandidateIndexes[LambdaAnyFile]), LambdaPartialQuery)
  /\ ProductSkus(EmptyProductsTermsFile) = {}
  /\ ProductSkus(MissingTermsFile) = {Sku}
  /\ \A f \in {EmptyProductsTermsFile, MissingTermsFile} :
       /\ f.rates = {}
       /\ RejectionReason(f) = "malformed"
  /\ ProductSkus(UnmatchedRegionFile) = {Sku}
  /\ UnmatchedRegionFile.rates # {}
  /\ SelectedSkus(UnmatchedRegionFile) = {}
  /\ CandidateIndexes[UnmatchedRegionFile] = {}
  /\ ~ProductAppliesIn(TransferMissFile.productDimensions, RequestedRegion)
  /\ LET mixed == MixedMissingTermsFile
     IN /\ ProductSkus(mixed) = {Sku, CompetingSku}
        /\ SelectedSkus(mixed) = {Sku}
        /\ mixed.rates # {}
        /\ {r.sku : r \in mixed.rates} = {CompetingSku}
        /\ InvalidRates(mixed) = {}
        /\ ~AllDeclaredSkusHaveRates(mixed)
        /\ RejectionReason(mixed) = "malformed"
  /\ ~ValidScope([TransferFile EXCEPT !.productDimensions = TransferDimensions(RequestedRegion, InvalidRegion, Outbound)])
  /\ ~ValidScope([TransferFile EXCEPT !.productDimensions = TransferDimensions(RequestedRegion, OtherRegion, "unknown")])
  /\ ~ValidScope([TransferFile EXCEPT !.productDimensions = @ \cup {<<"regionCode", RequestedRegion>>}])
  /\ ~ValidScope([SharedFile EXCEPT !.productDimensions = {<<"regionCode", "">>}])
  /\ ~ValidScope([ValidFile EXCEPT !.productDimensions = @ \cup {<<"location", "Any">>}])
  /\ ~ValidScope([SharedFile EXCEPT !.productDimensions = {<<"location", "Any">>}])
  /\ InvalidRates(DeclaredShortCompoundFile) = {ControlUndeclaredRate}
  /\ InvalidRates(WrongLeaflessSuffixFile) = {WrongLeaflessSuffixRate}
  /\ InvalidRates(RepeatedOwnerCompetingFile) = {RepeatedOwnerRate}
  /\ RepeatedOwnerRate.dimensionCode = LongerCompetingRate.dimensionCode
  /\ RepeatedOwnerSuffixRate.dimensionCode # LongerCompetingRate.dimensionCode
  /\ RateIdentity(RepeatedOwnerRate, AdmittedTermKeys(RepeatedOwnerCompetingFile)) = <<>>
  /\ RateIdentity(RepeatedOwnerRate, AdmittedTermKeys(RepeatedOwnerControlFile)) = ExpectedRepeatedOwnerIdentity
  /\ RateIdentity(RepeatedOwnerSuffixRate, AdmittedTermKeys(RepeatedOwnerControlFile)) = ExpectedRepeatedOwnerIdentity
  /\ NoRateConflicts(RepeatedOwnerCompetingFile.rates, AdmittedTermKeys(RepeatedOwnerCompetingFile))
  /\ RejectionReason(RepeatedOwnerCompetingFile) = "inconsistent-sku"
  /\ LET repeated == [RepeatedOwnerCompetingFile EXCEPT !.rates = {RepeatedOwnerSuffixRate, LongerCompetingRate}]
     IN /\ InvalidRates(repeated) = {RepeatedOwnerSuffixRate}
        /\ RejectionReason(repeated) = "inconsistent-sku"
  /\ InvalidRates(RepeatedOwnerForeignFile) = {RepeatedOwnerForeignRate}
  /\ NoRateConflicts(RepeatedOwnerForeignFile.rates, AdmittedTermKeys(RepeatedOwnerForeignFile))
  /\ \A code \in MalformedTermCodes :
       LET f == MalformedTermFile(code)
           keys == AdmittedTermKeys(f)
       IN /\ keys["OnDemand"] = {<<Sku, "t1">>}
          /\ InvalidRates(f) = {MalformedTermRate(code)}
          /\ RateIdentity(MalformedTermRate(code), keys) = <<"hourly">>
          /\ NoRateConflicts(f.rates, keys)
          /\ ~WellFormed(f)
  /\ LET keys == AdmittedTermKeys(CrossTypeFile)
     IN /\ keys["OnDemand"] = {<<RevisionSku, "t1">>}
        /\ keys["Reserved"] = {<<RevisionSku, "t1", "X">>}
        /\ RepeatedOwnerRate.dimensionCode = CrossTypeRate.dimensionCode
        /\ RateIdentity(RepeatedOwnerRate, keys) = <<"X", "hourly">>
        /\ RateIdentity(CrossTypeRate, keys) = <<"hourly">>
  /\ InvalidRates(BeginOnlyFeeFile) = {BeginOnlyFee}
  /\ InvalidRates(EndOnlyFeeFile) = {EndOnlyFee}
  /\ LET wrongTerm == [UpfrontFeeRate EXCEPT !.term = "OnDemand"]
         wrongUnit == [UpfrontFeeRate EXCEPT !.unit = "Hrs"]
         emptyBounds == [UpfrontFeeRate EXCEPT !.beginRange = "", !.endRange = ""]
     IN \A invalid \in {wrongTerm, wrongUnit, emptyBounds} :
          ~WellFormed([SameDayFile EXCEPT !.rates = {invalid}])
  /\ AsRate(UpfrontFeeRate) = NoScalar
  /\ AsRate(UnsupportedTermRate) = NoScalar
  /\ ~IsFixedFee(UnsupportedFixedFeeRate)
  /\ AsRate(UnsupportedFixedFeeRate) = NoScalar
  /\ FixedFees({UnsupportedFixedFeeRate}) = {}
  /\ FixedFees(TransformSet(UnsupportedTermFile)) = {}
  /\ InvalidRates(BadEuroFile) = {BadEuroRate}
  /\ InvalidRates(WrongDottedInnerSkuFile) = {DottedInnerRate("X")}
  /\ WellFormed(DottedInnerFile("XX"))
  /\ RateIdentity(DottedInnerRate("XX"), AdmittedTermKeys(DottedInnerFile("XX"))) = <<"Y", "t1", "XX", "hourly">>
  /\ AsRate(FamilyLinuxEarlyRate) = NoScalar
  /\ AsRate([FamilyLinuxEarlyRate EXCEPT !.appliesTo = <<>>]) =
       ScalarValue("Hours", "USD", 1200000000, "2026-01-01")
  /\ AsRate(EarlyRate) = NoScalar
  /\ AsRate(TouchingRate) = NoScalar
  /\ AsRate([EarlyRate EXCEPT !.appliesTo = <<>>]) = NoScalar
  /\ AsRate([TouchingRate EXCEPT !.appliesTo = <<>>]) = NoScalar
  /\ AsRate(ExtraUnitRate("GB-Hrs")) = NoScalar
  /\ PriceTwo(AsRate(ScalarEarlyRate), "Bytes") = NoScalar
  /\ NoRateConflicts(BadEuroFile.rates, AdmittedTermKeys(BadEuroFile))
  /\ \A f \in {CorruptFile, IdenticalPriceDuplicateFile, AliasDuplicateFile} :
       /\ InvalidRates(f) = {}
       /\ ~NoRateConflicts(f.rates, AdmittedTermKeys(f))
       /\ RejectionReason(f) = "duplicate-rate"
  /\ LET keys == AdmittedTermKeys(OverlapFile)
     IN /\ InvalidRates(OverlapFile) = {}
        /\ ~HasDuplicateRates(OverlapFile.rates, keys)
        /\ ~NoRateConflicts(OverlapFile.rates, keys)
        /\ RejectionReason(OverlapFile) = "invalid-range"

ScalarEligibilitySound(r) ==
  (AsRate(r) # NoScalar) <=>
    (r.term \in SupportedTermTypes /\ ~IsSharedRow(r) /\ Tier(r) = <<0, 21>> /\
      r.appliesTo = <<>> /\ r.unit \in ScalarSourceUnits)

Safety ==
  /\ TypeOK
  /\ \A r \in AllRates : ScalarEligibilitySound(r)
  /\ \A e \in published : ScalarEligibilitySound(e)
  /\ FixtureClassification
  /\ Retention
  /\ AcceptedSound
  /\ RejectionSound
  /\ LookupSound

PublicationStep ==
  /\ IF src.present /\ src' = Nil
     THEN IF src \in ValidatedFiles
          THEN /\ acceptedFile' = src
               /\ observed'.kind = "accepted"
          ELSE /\ rejectedFile' = src
               /\ observed'.kind = "rejected"
               /\ observed'.rates = {}
               /\ observed'.prices = {}
               /\ observed'.fixedFees = {}
               /\ observed'.kept = published
     ELSE TRUE
  /\ (src \notin ValidatedFiles \/ src' # Nil) => UNCHANGED <<index, published, acceptedFile>>

PublicationAtomicity == [][PublicationStep]_vars

HappyWitness == happyStep = 6 /\ acceptedFile = ValidFile

ScalarRepeatWitness == happyStep = 6 /\ acceptedFile = ScalarFile

RepeatedOwnerControlWitness ==
  /\ attempts = 2
  /\ ownerStep = 1
  /\ acceptedFile = RepeatedOwnerControlFile
  /\ observed.kind = "accepted"
  /\ published = TransformSet(RepeatedOwnerControlFile)
  /\ index = published
  /\ MatchesRows(published, ExpectedRepeatedOwnerRows)

RepeatedOwnerRejectWitness ==
  /\ attempts = 4
  /\ ownerStep = 2
  /\ acceptedFile = RepeatedOwnerControlFile
  /\ rejectedFile = RepeatedOwnerCompetingFile
  /\ observed.kind = "rejected"
  /\ observed.reason = "inconsistent-sku"
  /\ observed.rates = {}
  /\ observed.kept = published
  /\ published = TransformSet(RepeatedOwnerControlFile)
  /\ index = published
  /\ MatchesRows(published, ExpectedRepeatedOwnerRows)

RepeatedOwnerRollbackWitness ==
  /\ attempts = 4
  /\ ownerStep = 2
  /\ acceptedFile = RepeatedOwnerControlFile
  /\ rejectedFile = RepeatedOwnerCompetingFile
  /\ observed.kind = "rejected"
  /\ observed.reason = "inconsistent-sku"
  /\ observed.kept = published
  /\ published = TransformSet(RepeatedOwnerControlFile)
  /\ index = published
  /\ MatchesRows(published, ExpectedRepeatedOwnerRows)

RepeatedOwnerRecoveryWitness ==
  /\ attempts = 7
  /\ ownerStep = 4
  /\ acceptedFile = RepeatedOwnerControlFile
  /\ rejectedFile = RepeatedOwnerCompetingFile
  /\ priorKind = "accepted"
  /\ LookupAs(observed, QueryRateKeys, ExpectedRepeatedOwnerRows)
  /\ published = TransformSet(RepeatedOwnerControlFile)
  /\ index = published
  /\ MatchesRows(published, ExpectedRepeatedOwnerRows)

RepeatedOwnerRepeatWitness ==
  /\ attempts = 8
  /\ ownerStep = 5
  /\ rejectedFile = RepeatedOwnerCompetingFile
  /\ priorKind = "accepted"
  /\ RetainedOwnerRejection(observed, RepeatedOwnerControlFile, ExpectedRepeatedOwnerRows)

LongerOwnerControlWitness ==
  /\ attempts = 3
  /\ acceptedFile = LongerOwnerControlFile
  /\ priorKind = "accepted"
  /\ MatchesRows(published, ExpectedLongerOwnerRows)
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLongerRepeated})

EmptyTermComponentRecoveryWitness ==
  /\ attempts = 8
  /\ ownerStep = 10
  /\ acceptedFile = LongerOwnerControlFile
  /\ rejectedFile = EmptyTermComponentFile
  /\ priorKind = "lookup-hit"
  /\ MatchesRows(published, ExpectedLongerOwnerRows)
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLongerRepeated})

AmbiguousOwnerRecoveryWitness ==
  /\ attempts = 8
  /\ ownerStep = 13
  /\ acceptedFile = LongerOwnerControlFile
  /\ rejectedFile = RepeatedOwnerCompetingFile
  /\ priorKind = "lookup-hit"
  /\ MatchesRows(published, ExpectedLongerOwnerRows)
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLongerRepeated})

RejectionAfterSuccessWitness ==
  /\ attempts = 6
  /\ acceptedFile = ValidFile
  /\ rejectedFile = CorruptFile
  /\ priorKind = "lookup-hit"
  /\ index = published
  /\ published = CandidateIndexes[ValidFile]
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})
  /\ RetainedRejection(postRejectionRejection, ValidFile,
       {ExpectedEarly, ExpectedLate}, "duplicate-rate")
  /\ LookupAs(postRejectionEarlyLookup, QueryJan, {ExpectedEarly})
  /\ LookupAs(postRejectionCutoverLookup, QueryAtCutover, {ExpectedLate})
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLate})

EvidenceFreeRollbackWitness(f) ==
  /\ attempts = 4
  /\ rejectedFile = f
  /\ priorKind = "accepted"
  /\ RetainedRejection(observed, ValidFile, ExpectedRows(ValidFile), "malformed")

MissingTermsRollbackWitness == EvidenceFreeRollbackWitness(MissingTermsFile)
EmptyProductsTermsRollbackWitness == EvidenceFreeRollbackWitness(EmptyProductsTermsFile)

TierRollbackWitness(f, reason) ==
  /\ attempts = 4
  /\ rejectedFile = f
  /\ priorKind = "accepted"
  /\ RetainedRejection(observed, ScalarFile, ExpectedScalarRows, reason)

AliasDuplicateRollbackWitness == TierRollbackWitness(AliasDuplicateFile, "duplicate-rate")
OverlapRollbackWitness == TierRollbackWitness(OverlapFile, "invalid-range")

MixedMissingTermsRollbackWitness ==
  /\ attempts = 5
  /\ acceptedFile = ValidFile
  /\ rejectedFile = MixedMissingTermsFile
  /\ priorKind = "rejected"
  /\ index = published
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLate})

WrongKeyRejectionWitness(f, priorFile) ==
  /\ attempts = 4
  /\ acceptedFile = priorFile
  /\ rejectedFile = f
  /\ priorKind = "accepted"
  /\ observed = RejectedObs(published, "inconsistent-sku")
  /\ index = published
  /\ MatchesRows(published, ExpectedRows(priorFile))

DottedSkuRollbackWitness ==
  /\ attempts = 4
  /\ ownerStep = 15
  /\ rejectedFile = DottedSkuBadFile
  /\ priorKind = "accepted"
  /\ RetainedRejection(observed, DottedSkuControlFile, {ExpectedDottedControl}, "inconsistent-sku")

DottedSkuRecoveryWitness ==
  /\ attempts = 8
  /\ ownerStep = 18
  /\ acceptedFile = DottedSkuRecoveryFile
  /\ rejectedFile = DottedSkuBadFile
  /\ priorKind = "lookup-hit"
  /\ LookupAs(observed, DottedQueryCutover, {ExpectedDottedLate})

RepeatedOwnerForeignWitness ==
  /\ WrongKeyRejectionWitness(RepeatedOwnerForeignFile, LongerOwnerControlFile)
  /\ published = CandidateIndexes[LongerOwnerControlFile]

WrongNestedSkuWitness == WrongKeyRejectionWitness(WrongNestedSkuFile, ValidFile)
WrongOuterSkuWitness == WrongKeyRejectionWitness(WrongOuterSkuFile, ValidFile)
WrongNestedTermWitness == WrongKeyRejectionWitness(WrongNestedTermFile, ValidFile)
WrongNestedDimensionTermWitness == WrongKeyRejectionWitness(WrongNestedDimensionTermFile, ValidFile)
WrongShortSuffixWitness == WrongKeyRejectionWitness(WrongShortSuffixFile, RateKeyControlFile)
WrongLeaflessSuffixWitness == WrongKeyRejectionWitness(WrongLeaflessSuffixFile, RateKeyControlFile)

RateKeyRetentionWitness(f) ==
  /\ attempts = 5
  /\ acceptedFile = RateKeyControlFile
  /\ rejectedFile = f
  /\ priorKind = "rejected"
  /\ MatchesRows(published, ExpectedKeyControlRows)
  /\ LookupAs(observed, QueryRateKeys, ExpectedKeyControlRows)

DeclaredShortCompoundWitness == RateKeyRetentionWitness(DeclaredShortCompoundFile)
RepeatedTermSuffixWitness == RateKeyRetentionWitness(RepeatedTermSuffixFile)

FailureWitness ==
  /\ attempts = 5
  /\ acceptedFile = ValidFile
  /\ rejectedFile = CorruptFile
  /\ priorKind = "rejected"
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLate})

CurrencyRejectionWitness ==
  /\ attempts = 5
  /\ acceptedFile = CurrencyFile
  /\ rejectedFile = BadEuroFile
  /\ priorKind = "rejected"
  /\ MatchesRows(published, ExpectedCurrencyRows)
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLate, ExpectedEarlyEuro})

SplitRevisionWitness ==
  /\ attempts = 3
  /\ acceptedFile = SplitRevisionFile
  /\ priorKind = "accepted"
  /\ MatchesRows(published, ExpectedSplitRows)
  /\ LookupAs(observed, QueryAtCutover, {ExpectedSplitLower, ExpectedSplitUpper})

MergeRevisionWitness ==
  /\ attempts = 3
  /\ acceptedFile = MergeRevisionFile
  /\ priorKind = "accepted"
  /\ MatchesRows(published, ExpectedMergeRows)
  /\ LookupAs(observed, QueryAtLateCutover, {ExpectedMerged})

DateEvolutionWitness ==
  /\ attempts = 5
  /\ acceptedFile = DateEvolutionFile
  /\ priorKind = "lookup-hit"
  /\ evolutionStep = 4
  /\ MatchesRows(published, ExpectedDateEvolutionRows)
  /\ LET admittedKeys == AdmittedTermKeys(DateEvolutionFile)
     IN /\ EarliestSuccessor(DateEvolutionFile.rates, EarlyRate, admittedKeys)
        /\ EarliestSuccessor(DateEvolutionFile.rates, LateRate, admittedKeys)
  /\ LookupAs(observed, QueryAtLateCutover, {ExpectedDateEvolutionLate})

FamilyEvolutionWitness ==
  /\ attempts = 5
  /\ acceptedFile = FamilyEvolutionFile
  /\ priorKind = "lookup-hit"
  /\ familyStep = 4
  /\ MatchesFamilyRows(published, ExpectedFamilyEvolutionRows)
  /\ LET admittedKeys == AdmittedTermKeys(FamilyEvolutionFile)
     IN /\ CrossTermSameDayBounds(FamilyEvolutionFile.rates, admittedKeys)
        /\ CrossTermSameDayBounds(published, admittedKeys)
        /\ EarliestSuccessor(FamilyEvolutionFile.rates, FamilyLinuxEarlyRate, admittedKeys)
        /\ EarliestSuccessor(FamilyEvolutionFile.rates, FamilyLinuxAlternateEarlyRate, admittedKeys)
        /\ EarliestSuccessor(FamilyEvolutionFile.rates, FamilyReservedEarlyRate, admittedKeys)
        /\ EarliestSuccessor(FamilyEvolutionFile.rates, FamilyWindowsEarlyRate, admittedKeys)
  /\ FamilyLookupAs(observed, QueryAtLateCutover, ExpectedFamilyLateRows)

LinuxRestrictedWitness ==
  /\ attempts = 4
  /\ acceptedFile = FamilyEvolutionFile
  /\ familyStep = 3
  /\ FamilyLookupAs(observed, QueryAtCutover, ExpectedFamilyCutoverRows)
  /\ observed.prices = {}

EdgeWitness ==
  /\ attempts = 3
  /\ acceptedFile = UnmatchedRegionFile
  /\ priorKind = "accepted"
  /\ published = {}
  /\ ObservedQuery = QueryJan
  /\ observed.kind = "unpriced"
  /\ observed.reason = "no-entry"
  /\ observed.rates = {}
  /\ observed.prices = {}

DirectionalTransferWitness ==
  /\ attempts = 7
  /\ ownerStep = 23
  /\ acceptedFile = InboundTransferFile
  /\ priorKind = "accepted"
  /\ LookupAs(observed, InboundTransferQuery, {ExpectedInboundRow})

TransferMissWitness ==
  /\ attempts = 3
  /\ acceptedFile = TransferMissFile
  /\ priorKind = "accepted"
  /\ published = {}
  /\ MissAs(observed, TransferMissQuery)

PartialTransferWitness ==
  /\ attempts = 4
  /\ rejectedFile = PartialTransferFile
  /\ priorKind = "accepted"
  /\ RetainedRejection(observed, TransferFile, {ExpectedTransferRow}, "invalid-scope")

SameEndpointTransferRollbackWitness ==
  /\ attempts = 4
  /\ acceptedFile = ValidFile
  /\ rejectedFile = SameEndpointTransferFile
  /\ priorKind = "accepted"
  /\ RetainedRejection(observed, ValidFile, ExpectedRows(ValidFile), "invalid-scope")

SharedApplicabilityWitness ==
  /\ attempts = 6
  /\ ownerStep = 27
  /\ acceptedFile = UnmatchedRegionFile
  /\ priorKind = "accepted"
  /\ published = {}
  /\ MissAs(observed, SharedQuery)

SharedScopeRollbackWitness(accepted, rejected) ==
  /\ attempts = 5
  /\ acceptedFile = accepted
  /\ rejectedFile = rejected
  /\ priorKind = "rejected"
  /\ index = published
  /\ MatchesRows(published, {ExpectedSharedRow})
  /\ LookupAs(observed, SharedQuery, {ExpectedSharedRow})
  /\ observed.prices = {}

TermSkuDecodeRollbackWitness ==
  /\ attempts = 5
  /\ acceptedFile = TermSkuLimitFile
  /\ rejectedFile = TermSkuOverflowFile
  /\ priorKind = "rejected"
  /\ index = published
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})
  /\ LookupAs(observed, QueryAtCutover, {ExpectedLate})

SameDayCutoverWitness ==
  /\ attempts = 6
  /\ ownerStep = 32
  /\ acceptedFile = SameDayFile
  /\ priorKind = "lookup-hit"
  /\ MatchesFamilyRows(published, ExpectedSameDayRows)
  /\ FamilyLookupAs(observed, QueryAfterSecond, ExpectedSameDayAtOrAfter)
  /\ observed.prices = {ScalarValue("Hours", "USD", 2080000000, "2026-02-01")}
  /\ observed.fixedFees = ExpectedFeeMoney

ReservedQuantityRollbackWitness ==
  /\ attempts = 7
  /\ ownerStep = 35
  /\ acceptedFile = SameDayFile
  /\ rejectedFile = EndOnlyFeeFile
  /\ priorKind = "rejected"
  /\ MatchesFamilyRows(published, ExpectedSameDayRows)
  /\ FamilyLookupAs(observed, QueryAtSecond, ExpectedSameDayAtOrAfter)
  /\ observed.fixedFees = ExpectedFeeMoney

SuppressedFeeWitness(f, q) ==
  /\ attempts = 3
  /\ acceptedFile = f
  /\ priorKind = "accepted"
  /\ FamilyLookupAs(observed, q, ExpectedFamilyRows(f))
  /\ observed.fixedFees = {}

RestrictedFeeWitness == SuppressedFeeWitness(RestrictedFeeFile, QueryAtSecond)
SharedFeeWitness == SuppressedFeeWitness(SharedFeeFile, SharedFeeQuery)

TermTypePrefixWitness ==
  /\ attempts = 4
  /\ ownerStep = 38
  /\ acceptedFile = CrossTypeFile
  /\ priorKind = "lookup-hit"
  /\ FamilyLookupAs(observed, CrossTypeQueryLate, ExpectedCrossTypeRows)

LambdaAnyWitness ==
  /\ attempts = 4
  /\ ownerStep = 41
  /\ acceptedFile = LambdaAnyFile
  /\ priorKind = "lookup-hit"
  /\ published = CandidateIndexes[LambdaAnyFile]
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})
  /\ \A entry \in published :
       /\ entry.productDimensions = LambdaAnyDimensions
       /\ entry.productScope = "shared"
  /\ MissAs(observed, LambdaPartialQuery)

UnsupportedTermWitness ==
  /\ attempts = 3
  /\ acceptedFile = UnsupportedTermFile
  /\ priorKind = "accepted"
  /\ FamilyLookupAs(observed, UnsupportedTermQuery, ExpectedUnsupportedTermRows)
  /\ observed.prices = {ScalarValue("Hours", "USD", 2 * EarlyAmount, "2026-01-01")}
  /\ observed.fixedFees = {}

InvalidScopeWitness ==
  /\ attempts = 4
  /\ acceptedFile = ValidFile
  /\ rejectedFile = MalformedScopeFile
  /\ observed.kind = "rejected"
  /\ observed.reason = "invalid-scope"
  /\ observed.rates = {}
  /\ observed.kept = published
  /\ MatchesRows(published, {ExpectedEarly, ExpectedLate})

NotReachedHappy == ~HappyWitness
NotReachedScalarRepeat == ~ScalarRepeatWitness
NotReachedLinuxRestricted == ~LinuxRestrictedWitness
NotReachedFailure == ~FailureWitness
NotReachedRejectionAfterSuccess == ~RejectionAfterSuccessWitness
NotReachedMissingTermsRollback == ~MissingTermsRollbackWitness
NotReachedEmptyProductsTermsRollback == ~EmptyProductsTermsRollbackWitness
NotReachedAliasDuplicateRollback == ~AliasDuplicateRollbackWitness
NotReachedOverlapRollback == ~OverlapRollbackWitness
NotReachedMixedMissingTermsRollback == ~MixedMissingTermsRollbackWitness
NotReachedEdge == ~EdgeWitness
NotReachedInvalidScope == ~InvalidScopeWitness
NotReachedCurrencyRejection == ~CurrencyRejectionWitness
NotReachedSplitRevision == ~SplitRevisionWitness
NotReachedMergeRevision == ~MergeRevisionWitness
NotReachedDateEvolution == ~DateEvolutionWitness
NotReachedFamilyEvolution == ~FamilyEvolutionWitness
NotReachedWrongNestedSku == ~WrongNestedSkuWitness
NotReachedWrongOuterSku == ~WrongOuterSkuWitness
NotReachedWrongNestedTerm == ~WrongNestedTermWitness
NotReachedWrongNestedDimensionTerm == ~WrongNestedDimensionTermWitness
NotReachedWrongShortSuffix == ~WrongShortSuffixWitness
NotReachedWrongLeaflessSuffix == ~WrongLeaflessSuffixWitness
NotReachedDeclaredShortCompound == ~DeclaredShortCompoundWitness
NotReachedRepeatedTermSuffix == ~RepeatedTermSuffixWitness
NotReachedRepeatedOwnerControl == ~RepeatedOwnerControlWitness
NotReachedRepeatedOwnerReject == ~RepeatedOwnerRejectWitness
NotReachedRepeatedOwnerRollback == ~RepeatedOwnerRollbackWitness
NotReachedRepeatedOwnerRecovery == ~RepeatedOwnerRecoveryWitness
NotReachedRepeatedOwnerRepeat == ~RepeatedOwnerRepeatWitness
NotReachedRepeatedOwnerForeign == ~RepeatedOwnerForeignWitness
NotReachedLongerOwnerControl == ~LongerOwnerControlWitness
NotReachedEmptyTermComponentRecovery == ~EmptyTermComponentRecoveryWitness
NotReachedAmbiguousOwnerRecovery == ~AmbiguousOwnerRecoveryWitness
NotReachedDottedSkuRollback == ~DottedSkuRollbackWitness
NotReachedDottedSkuRecovery == ~DottedSkuRecoveryWitness
NotReachedDirectionalTransfer == ~DirectionalTransferWitness
NotReachedTransferMiss == ~TransferMissWitness
NotReachedPartialTransfer == ~PartialTransferWitness
NotReachedSharedApplicability == ~SharedApplicabilityWitness
NotReachedSharedOnlyRollback == ~SharedScopeRollbackWitness(SharedFile, SharedOnlyFile)
NotReachedLambdaAny == ~LambdaAnyWitness
NotReachedUnsupportedTerm == ~UnsupportedTermWitness
NotReachedSameEndpointTransferRollback == ~SameEndpointTransferRollbackWitness
NotReachedSharedForeignAnchorRollback == ~SharedScopeRollbackWitness(TransferAnchoredSharedFile, SharedForeignAnchorFile)
NotReachedTermSkuDecodeRollback == ~TermSkuDecodeRollbackWitness
NotReachedSameDayCutover == ~SameDayCutoverWitness
NotReachedReservedQuantityRollback == ~ReservedQuantityRollbackWitness
NotReachedRestrictedFee == ~RestrictedFeeWitness
NotReachedSharedFee == ~SharedFeeWitness
NotReachedTermTypePrefix == ~TermTypePrefixWitness
====
