---- MODULE AssessmentWbalancing03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"target", "capacity", "failure"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbalancing03"
ConsumerID == "aws-inventory-v2-aitsavings"
TargetID == "aiwbalancing03.unattached_target_group"
CapacityID == "aiwbalancing03.unused_capacity_reservation"
Checks == {TargetID, CapacityID}
Kinds == {"target", "capacity", "other"}
Sources == {"elb", "ec2", "other"}
Units == {"target-hours", "instance-hours", "other"}
DefaultAccount == "123456789012"
OtherAccount == "210987654321"
Accounts == {DefaultAccount, OtherAccount}
DefaultResource == "tg-0abc123"
OtherResource == "tg-0abc124"
Resources == {DefaultResource, OtherResource}
EvidenceReferences == {17, 18}
Protections == {"none", "delete", "retention"}
Classifications == {"none", "priced", "unpriced", "unknown", "no-match"}
Subjects == {0, 11, 21}
Scopes == {77, 78}
Regions == {1, 2}
\* Production stores SCALE units per USD: one scale unit is 10^-10 USD and
\* MicroUSD scale units make one micro-USD. TLC integers represent the production
\* values directly, so the publication divisor remains exact and nonzero.
Scale == 10000000000
MicroUSD == 1000000
ScaledPerMicro == Scale \div MicroUSD
TargetThreshold == 24 * Scale
CapacityThreshold == Scale
LookbackQuantity == 168 * Scale
Quantities == {0, 1, Scale - 1, Scale, Scale + 1,
    TargetThreshold - 1, TargetThreshold, TargetThreshold + 1,
    LookbackQuantity, LookbackQuantity + Scale,
    4 * LookbackQuantity, 4 * LookbackQuantity + Scale}
InstanceCounts == {0, 1, 4, 5}

ExpectedKind(check) == IF check = TargetID THEN "target" ELSE "capacity"
ExpectedSource(check) == IF check = TargetID THEN "elb" ELSE "ec2"
ExpectedUnit(check) == IF check = TargetID THEN "target-hours" ELSE "instance-hours"
Threshold(check) == IF check = TargetID THEN TargetThreshold ELSE CapacityThreshold
MaximumQuantity(input) ==
    IF input.check = TargetID THEN LookbackQuantity ELSE input.peak * LookbackQuantity

CapacityCountsValid(input) ==
    input.check # CapacityID \/ (input.total_instances > 0 /\ input.peak <= input.total_instances)
SubjectID(check) == IF check = TargetID THEN 11 ELSE 21
RegionName(region) == IF region = 1 THEN "us-east-1" ELSE "us-west-2"
CanonicalSubjectKey(input) ==
    input.subject_account \o "|" \o RegionName(input.subject_region) \o "|" \o
        input.subject_kind \o "|" \o input.subject_resource

Input(check, quantity, peak, amount) ==
    [check |-> check,
     subject_present |-> TRUE, subject_id |-> SubjectID(check), subject_kind |-> ExpectedKind(check),
     subject_scope |-> 77, subject_region |-> 1,
     subject_account |-> DefaultAccount, subject_resource |-> DefaultResource,
     interval_present |-> TRUE, interval_complete |-> TRUE, interval_lookback |-> TRUE,
     interval_start |-> 1000, interval_end |-> 2000, interval_is_complete |-> TRUE,
     source_present |-> TRUE, source |-> ExpectedSource(check),
     unit_present |-> TRUE, unit |-> ExpectedUnit(check),
     provenance_present |-> TRUE, provenance_valid |-> TRUE,
     api_observation |-> IF check = TargetID THEN 41 ELSE 42,
     scope_present |-> TRUE, scope_complete |-> TRUE, scope_match |-> TRUE,
     signal_present |-> TRUE, quantity_present |-> TRUE, peak_present |-> TRUE,
     total_instances |-> IF check = CapacityID THEN 4 ELSE 0,
     instance_type_present |-> TRUE, platform_present |-> TRUE, tenancy_present |-> TRUE,
     instance_type |-> "m5.large", platform |-> "linux", tenancy |-> "shared",
     quantity |-> quantity, peak |-> peak, protection |-> "none",
     price_present |-> TRUE, price_provenance_valid |-> TRUE,
     price_check |-> check, price_subject |-> SubjectID(check), price_scope |-> 77,
     price_source |-> ExpectedSource(check), price_unit |-> ExpectedUnit(check),
     price_region |-> 1, price_account |-> DefaultAccount, price_resource |-> DefaultResource,
     price_quantity |-> quantity, amount |-> amount,
     price_instance_type |-> "m5.large", price_platform |-> "linux", price_tenancy |-> "shared",
     price_interval_start |-> 1000, price_interval_end |-> 2000,
     price_interval_is_complete |-> TRUE,
     price_api_observation |-> IF check = TargetID THEN 41 ELSE 42,
     price_evidence_reference |-> 17,
     price_evidence_provenance_kind |-> "aws-api",
     projection_identity_match |-> TRUE,
     evidence_reference |-> 17, projected_evidence_reference |-> 17,
     publication_evidence_reference |-> 17]

TargetInput == Input(TargetID, LookbackQuantity, 0, LookbackQuantity)
CapacityInput == Input(CapacityID, 24 * Scale, 1, 12 * Scale)
TargetBelow == Input(TargetID, TargetThreshold - 1, 0, 1)
TargetAt == Input(TargetID, TargetThreshold, 0, 1)
TargetAbove == Input(TargetID, TargetThreshold + 1, 0, 1)
CapacityBelow == Input(CapacityID, CapacityThreshold - 1, 1, 1)
CapacityAt == Input(CapacityID, CapacityThreshold, 1, 1)
CapacityAbove == Input(CapacityID, CapacityThreshold + 1, 1, 1)
CapacityAtAvailableMaximum == Input(CapacityID, LookbackQuantity, 1, 1)
ExcessiveCapacity == Input(CapacityID, 4 * LookbackQuantity, 1, 1)
ZeroTotalCapacity == [CapacityInput EXCEPT !.total_instances = 0]
AvailableExceedsTotalCapacity == [CapacityInput EXCEPT !.peak = 5]
NoInterval == [TargetInput EXCEPT !.interval_present = FALSE]
NoSubject == [TargetInput EXCEPT !.subject_present = FALSE]
NoScope == [CapacityInput EXCEPT !.scope_present = FALSE]
ActiveTarget == Input(TargetID, 0, 1, LookbackQuantity)
ActiveCapacity == Input(CapacityID, 0, 0, 12 * Scale)
ZeroTarget == Input(TargetID, 0, 0, 0)
ConflictCapacity == Input(CapacityID, 0, 1, 1)
ZeroAvailablePositiveHours == [CapacityInput EXCEPT
    !.total_instances = 1, !.peak = 0, !.quantity = Scale, !.price_quantity = Scale]
ProtectedTarget == [TargetAt EXCEPT !.protection = "retention"]
WrongKind == [TargetAt EXCEPT !.subject_kind = "capacity"]
MissingPrice == [TargetAt EXCEPT !.price_present = FALSE]
BadQuote == [TargetAt EXCEPT !.price_region = 2]
BadAccount == [TargetAt EXCEPT !.price_account = OtherAccount]
BadResource == [TargetAt EXCEPT !.price_resource = OtherResource]
BadPriceQuantity == [TargetAt EXCEPT !.price_quantity = TargetThreshold + 1]
BadInstanceType == [CapacityInput EXCEPT !.price_instance_type = "m7i.large"]
BadPlatform == [CapacityInput EXCEPT !.price_platform = "windows"]
BadTenancy == [CapacityInput EXCEPT !.price_tenancy = "dedicated"]
NoInstanceType == [CapacityInput EXCEPT !.instance_type_present = FALSE]
NoPlatform == [CapacityInput EXCEPT !.platform_present = FALSE]
NoTenancy == [CapacityInput EXCEPT !.tenancy_present = FALSE]
BadObservationInterval == [CapacityInput EXCEPT !.price_interval_start = 1001]
BadApiProvenance == [CapacityInput EXCEPT !.price_api_observation = 43]
BadEvidenceProvenanceKind == [CapacityInput EXCEPT !.price_evidence_provenance_kind = "estimated"]
BadSourceEvidenceReference == [CapacityInput EXCEPT !.price_evidence_reference = 18]
BadTargetInterval == [TargetInput EXCEPT !.price_interval_end = 2001]
BadTargetApiProvenance == [TargetInput EXCEPT !.price_api_observation = 43]
BadTargetEvidenceReference == [TargetInput EXCEPT !.price_evidence_reference = 18]
BadProjectionIdentity == [TargetInput EXCEPT !.projection_identity_match = FALSE]
BadEvidenceReference == [TargetInput EXCEPT !.projected_evidence_reference = 18]
ForeignEvidenceReference == [TargetInput EXCEPT !.publication_evidence_reference = 18]
FractionalTarget == [TargetInput EXCEPT !.amount = 24 * Scale]
CrossAccountTarget == [TargetInput EXCEPT
    !.subject_account = OtherAccount, !.price_account = OtherAccount]
NonUnitTarget == Input(TargetID, LookbackQuantity, 0, 3 * LookbackQuantity)
ZeroAmount == [TargetAt EXCEPT !.amount = 0]

AllInputs == {TargetInput, CapacityInput, TargetBelow, TargetAt, TargetAbove,
    CapacityBelow, CapacityAt, CapacityAbove, CapacityAtAvailableMaximum, ExcessiveCapacity,
    NoInterval, NoSubject, NoScope, ActiveTarget, ActiveCapacity, ZeroTarget, ConflictCapacity,
    ZeroAvailablePositiveHours, ProtectedTarget, WrongKind, MissingPrice, BadQuote, BadAccount, BadResource,
    BadPriceQuantity, BadInstanceType, BadPlatform, BadTenancy,
    NoInstanceType, NoPlatform, NoTenancy,
    BadObservationInterval, BadApiProvenance, BadSourceEvidenceReference,
    BadEvidenceProvenanceKind,
    BadTargetInterval, BadTargetApiProvenance, BadTargetEvidenceReference,
    BadProjectionIdentity, BadEvidenceReference, ForeignEvidenceReference,
    CrossAccountTarget, NonUnitTarget, FractionalTarget, ZeroAmount,
    ZeroTotalCapacity, AvailableExceedsTotalCapacity}
Amounts == {0} \cup {input.amount : input \in AllInputs}

RequiredPresent(input) ==
    /\ input.subject_present
    /\ input.interval_present
    /\ input.source_present
    /\ input.unit_present
    /\ input.provenance_present
    /\ input.scope_present
    /\ input.signal_present
     /\ input.quantity_present
        /\ input.peak_present
        /\ input.total_instances \in InstanceCounts
     /\ (input.check # CapacityID \/
         (input.instance_type_present /\ input.platform_present /\ input.tenancy_present))

Eligible(input) ==
    /\ input.subject_kind = ExpectedKind(input.check)
    /\ input.source = ExpectedSource(input.check)
    /\ input.unit = ExpectedUnit(input.check)

ScopeValid(input) == input.scope_complete /\ input.scope_match
IntervalValid(input) == input.interval_complete /\ input.interval_lookback
PriceIdentityMatches(input) ==
    /\ input.price_check = input.check
    /\ input.price_subject = input.subject_id
    /\ input.price_scope = input.subject_scope
    /\ input.price_source = input.source
    /\ input.price_unit = input.unit
     /\ input.price_region = input.subject_region
     /\ input.price_account = input.subject_account
     /\ input.price_resource = input.subject_resource
     /\ input.price_quantity = input.quantity
     /\ input.price_interval_start = input.interval_start
     /\ input.price_interval_end = input.interval_end
     /\ input.price_interval_is_complete = input.interval_is_complete
     /\ input.price_api_observation = input.api_observation
     /\ input.price_evidence_provenance_kind = "aws-api"
     /\ input.price_evidence_reference = input.evidence_reference
     /\ (input.check # CapacityID \/
         (input.price_instance_type = input.instance_type
          /\ input.price_platform = input.platform
          /\ input.price_tenancy = input.tenancy))
PriceValid(input) ==
    /\ input.price_present
    /\ input.price_provenance_valid
    /\ PriceIdentityMatches(input)
    /\ input.amount > 0

Decision(input) ==
    IF ~RequiredPresent(input) THEN [classification |-> "unknown", reason |-> "missing"]
    ELSE IF ~Eligible(input) THEN [classification |-> "no-match", reason |-> "not-eligible"]
    ELSE IF ~input.provenance_valid THEN [classification |-> "unknown", reason |-> "provenance"]
    ELSE IF ~ScopeValid(input) THEN [classification |-> "unknown", reason |-> "scope"]
    ELSE IF ~IntervalValid(input) THEN [classification |-> "unknown", reason |-> "interval"]
    ELSE IF ~CapacityCountsValid(input)
         THEN [classification |-> "unknown", reason |-> "invalid-quantity"]
    ELSE IF input.quantity < 0
         THEN [classification |-> "unknown", reason |-> "invalid-quantity"]
    ELSE IF input.check = CapacityID /\ ((input.peak = 0) # (input.quantity = 0))
         THEN [classification |-> "unknown", reason |-> "conflict"]
    ELSE IF input.quantity > MaximumQuantity(input)
         THEN [classification |-> "unknown", reason |-> "invalid-quantity"]
    ELSE IF input.check = TargetID /\ input.peak > 0
         THEN [classification |-> "no-match", reason |-> "active"]
    ELSE IF input.check = TargetID /\ input.quantity = 0
         THEN [classification |-> "no-match", reason |-> "credible-zero"]
    ELSE IF input.check = CapacityID /\ input.peak = 0
         THEN [classification |-> "no-match", reason |-> "active"]
    ELSE IF input.quantity < Threshold(input.check)
         THEN [classification |-> "no-match", reason |-> "below"]
    ELSE IF input.protection # "none"
         THEN [classification |-> "unpriced", reason |-> "protection"]
    ELSE IF ~PriceValid(input)
         THEN [classification |-> "unpriced", reason |-> "price"]
    ELSE [classification |-> "priced", reason |-> "priced"]

Remediation(input) ==
    IF Decision(input).classification \in {"unknown", "no-match"} THEN "none"
    ELSE IF input.protection # "none" THEN "blocked"
    ELSE IF input.check = TargetID THEN "review-delete"
    ELSE "review-release"

Result(input) ==
    [classification |-> Decision(input).classification,
     reason |-> Decision(input).reason,
     savings |-> IF Decision(input).classification = "priced" THEN input.amount ELSE 0,
     id |-> input.check,
     subject |-> IF input.subject_present THEN input.subject_id ELSE 0,
     subject_key |-> IF input.subject_present THEN CanonicalSubjectKey(input) ELSE "",
     evidence_reference |-> input.evidence_reference,
     remediation |-> Remediation(input),
     input |-> input]

NoResult ==
    [classification |-> "none", reason |-> "none", savings |-> 0,
     id |-> "", subject |-> 0, subject_key |-> "", evidence_reference |-> 0,
     remediation |-> "none", input |-> TargetInput]

Calls ==
    CASE Scenario = "target" -> <<TargetInput, TargetInput>>
      [] Scenario = "capacity" -> <<CapacityInput, CapacityInput>>
      [] Scenario = "failure" -> <<TargetInput, NoInterval, ActiveCapacity>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}
PublicationFor(result) ==
    IF result.classification = "priced" /\ result.savings % ScaledPerMicro = 0 /\
        result.input.projection_identity_match /\
        result.input.projected_evidence_reference = result.evidence_reference /\
        result.input.publication_evidence_reference = result.evidence_reference
    THEN {[id |-> result.id, finding_id |-> result.subject_key, subject |-> result.subject,
           scaled_usd |-> result.savings,
           micros |-> result.savings \\div ScaledPerMicro,
           period |-> "weekly",
           account |-> result.input.subject_account, resource |-> result.input.subject_resource,
           evidence_reference |-> result.evidence_reference,
           scope |-> result.input.subject_scope, source |-> result.input.source,
           unit |-> result.input.unit, region |-> result.input.subject_region]}
    ELSE {}
Publications == { {} } \cup (UNION {PublicationFor(result) : result \in ResultDomain})

ConsumerSavingsFor(assessment) ==
    IF assessment.classification = "priced" /\ assessment.savings % ScaledPerMicro = 0 /\
        assessment.input.projection_identity_match /\
        assessment.input.projected_evidence_reference = assessment.evidence_reference /\
        assessment.input.publication_evidence_reference = assessment.evidence_reference
    THEN {[id |-> assessment.id,
           finding_id |-> assessment.subject_key,
           subject |-> assessment.subject,
           scaled_usd |-> assessment.savings,
           micros |-> assessment.savings \\div ScaledPerMicro,
           period |-> "weekly",
           account |-> assessment.input.subject_account,
           resource |-> assessment.input.subject_resource,
           evidence_reference |-> assessment.evidence_reference,
           scope |-> assessment.input.subject_scope,
           source |-> assessment.input.source,
           unit |-> assessment.input.unit,
           region |-> assessment.input.subject_region]}
    ELSE {}

ConsumerOutput(input) ==
    LET assessment == Result(input)
        savings_output == ConsumerSavingsFor(assessment)
    IN [assessment |-> assessment,
        publications |-> savings_output,
        status |-> IF assessment.classification = "priced" /\ savings_output = {}
            THEN "publication-error" ELSE "ok"]
ConsumerNoResult == [assessment |-> NoResult, publications |-> {}, status |-> "none"]
ConsumerOutputDomain == {ConsumerNoResult} \cup {ConsumerOutput(input) : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = {}

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = ConsumerOutput(Calls[call])
          /\ history' = Append(history, result)
          /\ publication' = ConsumerSavingsFor(result)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ \A index \in 1..Len(Calls) : Calls[index] \in AllInputs
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerOutputDomain
    /\ \A index \in 1..Len(history) : history[index] \in ResultDomain
    /\ Len(history) <= CallLimit
    /\ publication \in Publications

EvidenceTypes ==
    /\ \A input \in AllInputs :
        /\ input.check \in Checks
        /\ input.subject_kind \in Kinds
        /\ input.source \in Sources
        /\ input.unit \in Units
        /\ input.quantity \in Quantities
        /\ input.protection \in Protections
        /\ input.subject_id \in Subjects
        /\ input.subject_scope \in Scopes
        /\ input.subject_region \in Regions
        /\ input.subject_account \in Accounts
        /\ input.subject_resource \in Resources
        /\ input.total_instances \in InstanceCounts
        /\ input.evidence_reference \in EvidenceReferences
        /\ input.projected_evidence_reference \in EvidenceReferences
        /\ input.publication_evidence_reference \in EvidenceReferences
        /\ input.price_check \in Checks
        /\ input.price_subject \in Subjects
        /\ input.price_scope \in Scopes
        /\ input.price_source \in Sources
        /\ input.price_unit \in Units
        /\ input.price_region \in Regions
        /\ input.price_account \in Accounts
        /\ input.price_resource \in Resources
        /\ input.price_quantity \in Quantities
        /\ input.instance_type \in STRING
        /\ input.platform \in STRING
        /\ input.tenancy \in STRING
        /\ input.price_instance_type \in STRING
        /\ input.price_platform \in STRING
        /\ input.price_tenancy \in STRING
        /\ input.interval_start \in Nat
        /\ input.interval_end \in Nat
        /\ input.price_interval_start \in Nat
        /\ input.price_interval_end \in Nat
        /\ input.api_observation \in Nat
        /\ input.price_api_observation \in Nat
        /\ input.price_evidence_reference \in EvidenceReferences
        /\ input.amount \in Amounts
    /\ Quantities \subseteq Int

EligibilityIsolatesCheck ==
    /\ Decision(TargetInput).classification = "priced"
    /\ Decision(CapacityInput).classification = "priced"
    /\ Decision(WrongKind).classification = "no-match"
    /\ \A input \in AllInputs :
        Decision(input).classification = "priced" =>
            /\ Eligible(input)
            /\ Result(input).id = input.check
            /\ Result(input).subject = input.subject_id

ThresholdEitherSide ==
    /\ Decision(TargetBelow).reason = "below"
    /\ Decision(TargetAt).classification = "priced"
    /\ Decision(TargetAbove).classification = "priced"
    /\ Decision(CapacityBelow).reason = "below"
    /\ Decision(CapacityAt).classification = "priced"
    /\ Decision(CapacityAbove).classification = "priced"

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
        Decision(input).classification \in {"unknown", "no-match", "unpriced"} =>
            Result(input).savings = 0
    /\ Result(NoInterval).classification = "unknown"
    /\ Result(NoScope).classification = "unknown"
    /\ Result(ActiveCapacity).classification = "no-match"
    /\ Result(ZeroTarget).reason = "credible-zero"
    /\ Result(ConflictCapacity).reason = "conflict"
    /\ Result(ZeroAvailablePositiveHours).reason = "conflict"

PricedSavingsEqualsQuote ==
    /\ \A input \in AllInputs :
        Decision(input).classification = "priced" =>
            /\ PriceValid(input)
            /\ Result(input).savings = input.amount
            /\ Result(input).savings > 0

AvailableHoursBound ==
    /\ Decision(ExcessiveCapacity).reason = "invalid-quantity"
    /\ Decision(ZeroTotalCapacity).reason = "invalid-quantity"
    /\ Decision(AvailableExceedsTotalCapacity).reason = "invalid-quantity"
    /\ Decision(CapacityAtAvailableMaximum).classification = "priced"
    /\ \A input \in AllInputs :
        (Decision(input).classification = "priced" /\ input.check = CapacityID) =>
            input.quantity <= input.peak * LookbackQuantity

PriceIdentityBound ==
    /\ Decision(BadQuote).classification = "unpriced"
    /\ Decision(BadAccount).classification = "unpriced"
    /\ Decision(BadResource).classification = "unpriced"
    /\ Decision(BadPriceQuantity).classification = "unpriced"
    /\ Decision(BadInstanceType).classification = "unpriced"
    /\ Decision(BadPlatform).classification = "unpriced"
    /\ Decision(BadTenancy).classification = "unpriced"
    /\ Decision(BadObservationInterval).classification = "unpriced"
    /\ Decision(BadApiProvenance).classification = "unpriced"
    /\ Decision(BadEvidenceProvenanceKind).classification = "unpriced"
    /\ Decision(BadSourceEvidenceReference).classification = "unpriced"
    /\ Decision(BadTargetInterval).classification = "unpriced"
    /\ Decision(BadTargetApiProvenance).classification = "unpriced"
    /\ Decision(BadTargetEvidenceReference).classification = "unpriced"
    /\ Decision(NoInstanceType).classification = "unknown"
    /\ Decision(NoPlatform).classification = "unknown"
    /\ Decision(NoTenancy).classification = "unknown"
    /\ \A input \in AllInputs :
        Decision(input).classification = "priced" => PriceIdentityMatches(input)

ProtectionBlocksGuidance ==
    /\ Result(ProtectedTarget).classification = "unpriced"
    /\ Result(ProtectedTarget).reason = "protection"
    /\ Result(ProtectedTarget).remediation = "blocked"
    /\ Result(ProtectedTarget).savings = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A index \in 1..Len(history) : history[index] = Result(Calls[index])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result.assessment = public_result
    /\ consumer_result.publications = publication
    /\ publication = ConsumerSavingsFor(public_result)
    /\ (Len(history) > 0 => consumer_result.assessment = history[Len(history)])
    /\ (consumer_result.status = "publication-error" => consumer_result.publications = {})
    /\ (consumer_result.status = "ok" /\ public_result.classification = "priced" =>
        /\ consumer_result.publications = PublicationFor(public_result)
        /\ \A item \in consumer_result.publications :
            /\ item.id = public_result.id
            /\ item.evidence_reference = public_result.evidence_reference
            /\ item.finding_id = public_result.subject_key)
    /\ (consumer_result.status = "ok" /\ public_result.classification # "priced" =>
        consumer_result.publications = {})

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = {})
    /\ (public_result.classification = "priced" => publication = ConsumerSavingsFor(public_result))
    /\ Cardinality(publication) <= 1
    /\ (phase = "ready" /\ call = 1 => publication = {})
    /\ PublicationFor(Result(TargetAt)) = {}
    /\ Decision(BadProjectionIdentity).classification = "priced"
    /\ Decision(BadEvidenceReference).classification = "priced"
    /\ Decision(ForeignEvidenceReference).classification = "priced"
    /\ PublicationFor(Result(BadProjectionIdentity)) = {}
    /\ PublicationFor(Result(BadEvidenceReference)) = {}
    /\ PublicationFor(Result(ForeignEvidenceReference)) = {}
    /\ Decision(NonUnitTarget).classification = "priced"
    /\ PublicationFor(Result(NonUnitTarget)) # {}
    /\ \A item \in PublicationFor(Result(NonUnitTarget)) :
        item.scaled_usd = 3 * 168 * Scale /\ item.micros = 3 * 168 * MicroUSD
    /\ Decision(FractionalTarget).classification = "priced"
    /\ PublicationFor(Result(FractionalTarget)) # {}
    /\ \A item \in PublicationFor(Result(FractionalTarget)) :
        item.scaled_usd = 24 * Scale /\ item.micros = 24 * MicroUSD
    /\ Decision(CrossAccountTarget).classification = "priced"
    /\ PublicationFor(Result(TargetInput)) # {}
    /\ PublicationFor(Result(CrossAccountTarget)) # {}
    /\ Result(TargetInput).subject_key # Result(CrossAccountTarget).subject_key
    /\ \A left \in PublicationFor(Result(TargetInput)) :
        \A right \in PublicationFor(Result(CrossAccountTarget)) :
            left.finding_id # right.finding_id /\ left.resource = right.resource

WeeklyBillingPeriod ==
    \A item \in publication : item.period = "weekly"

NoDoubleCounting ==
    /\ Cardinality(publication) <= 1
    /\ (Scenario = "target" /\ phase = "done" =>
        /\ history[1] = history[2]
        /\ Cardinality(publication) = 1)

NoStaleSuccessfulResult ==
    (Scenario = "failure" /\ phase = "done") =>
        /\ history[1].classification = "priced"
        /\ history[2].classification = "unknown"
        /\ history[2].savings = 0
        /\ history[3].classification = "no-match"
        /\ history[3].reason = "active"
        /\ history[3].savings = 0
        /\ public_result = history[3]
        /\ consumer_result.assessment = history[3]
        /\ consumer_result.publications = {}
        /\ consumer_result.status = "ok"
        /\ publication = {}

TargetWitness ==
    /\ Scenario = "target"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(TargetInput)
    /\ history[2] = Result(TargetInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = LookbackQuantity
    /\ public_result = history[2]
    /\ consumer_result.assessment = history[2]
    /\ consumer_result.status = "ok"
    /\ Cardinality(consumer_result.publications) = 1
    /\ Cardinality(publication) = 1
    /\ \A item \in publication :
        /\ item.scaled_usd = LookbackQuantity
        /\ item.micros = 168 * MicroUSD

CapacityWitness ==
    /\ Scenario = "capacity"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(CapacityInput)
    /\ history[2] = Result(CapacityInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 12 * Scale
    /\ public_result = history[2]
    /\ consumer_result.assessment = history[2]
    /\ consumer_result.status = "ok"
    /\ Cardinality(consumer_result.publications) = 1
    /\ Cardinality(publication) = 1
    /\ \A item \in publication :
        /\ item.scaled_usd = 12 * Scale
        /\ item.micros = 12 * MicroUSD

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(TargetInput)
    /\ history[2] = Result(NoInterval)
    /\ history[3] = Result(ActiveCapacity)
    /\ history[2].classification = "unknown"
    /\ history[3].classification = "no-match"
    /\ history[3].reason = "active"
    /\ public_result = history[3]
    /\ consumer_result.assessment = history[3]
    /\ consumer_result.publications = {}
    /\ consumer_result.status = "ok"
    /\ publication = {}

NotReachedTarget == ~TargetWitness
NotReachedCapacity == ~CapacityWitness
NotReachedFailure == ~FailureWitness
====
