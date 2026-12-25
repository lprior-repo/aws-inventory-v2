---- MODULE AssessmentWother03 ----
EXTENDS Naturals, FiniteSets

\* A model value keeps missing optional measurements distinct from numbers and
\* strings during TLC fingerprinting and comparison.
CONSTANT Missing

Ids == {"other.stale_fsx_capacity", "other.empty_kinesis_stream"}
Kinds == {"AWS::FSx::FileSystem", "AWS::Kinesis::Stream"}
Sources == {"fsx.free-storage-capacity", "kinesis.incoming"}
Modes == {"provisioned", "on_demand", "not_kinesis"}
ShardsPositive(shardCount) == IF shardCount = Missing THEN FALSE ELSE shardCount > 0
Outcomes == {"observed", "unknown", "not_matched"}
Reasons == {"none", "missing_price", "unsupported_dimension", "missing_field", "incomplete_interval", "incomplete_scope", "wrong_binding"}

Classifier(id, kind, source, binding, interval, scope, fsxFreePct,
           fsxReplica, fsxSnapshots, fsxPerfFloor,
           bytes, records, shards, mode, consumers, protected, retention, producerOutage) ==
  IF ~binding THEN <<"unknown", "wrong_binding">>
  ELSE IF ~interval THEN <<"unknown", "incomplete_interval">>
  ELSE IF ~scope THEN <<"unknown", "incomplete_scope">>
  ELSE IF id = "other.stale_fsx_capacity"
       THEN IF kind # "AWS::FSx::FileSystem" \/ source # "fsx.free-storage-capacity"
            THEN <<"unknown", "wrong_binding">>
            ELSE IF fsxFreePct = Missing THEN <<"unknown", "missing_field">>
                 ELSE IF protected = Missing \/ fsxReplica = Missing \/ fsxSnapshots = Missing \/ fsxPerfFloor = Missing THEN <<"unknown", "missing_field">>
                      ELSE IF protected \/ fsxReplica \/ fsxSnapshots \/ fsxPerfFloor THEN <<"not_matched", "none">>
                           ELSE IF fsxFreePct >= 80 THEN <<"observed", "none">>
                                ELSE <<"not_matched", "none">>
  ELSE IF id = "other.empty_kinesis_stream"
       THEN IF kind # "AWS::Kinesis::Stream" \/ source # "kinesis.incoming"
            THEN <<"unknown", "wrong_binding">>
            ELSE IF bytes = Missing \/ records = Missing \/ mode \notin {"provisioned", "on_demand"}
                      \/ consumers = Missing \/ protected = Missing \/ retention = Missing
                      \/ producerOutage = Missing \/ (mode = "provisioned" /\ shards = Missing)
                 THEN <<"unknown", "missing_field">>
                 ELSE IF producerOutage THEN <<"not_matched", "none">>
                      ELSE IF bytes = 0 /\ records = 0 /\ consumers = 0 /\ ~protected
                           /\ retention <= 24 /\ (mode = "on_demand" \/ ShardsPositive(shards))
                      THEN <<"observed", IF mode = "provisioned" THEN "missing_price" ELSE "unsupported_dimension">>
                      ELSE <<"not_matched", "none">>
  ELSE <<"unknown", "wrong_binding">>

VARIABLES id, kind, source, binding, interval, scope, fsxFreePct,
          fsxReplica, fsxSnapshots, fsxPerfFloor,
          bytes, records, shards, mode, consumers, protected, retention, producerOutage,
          outcome, reason, amount, reportedShards
vars == <<id, kind, source, binding, interval, scope, fsxFreePct,
          fsxReplica, fsxSnapshots, fsxPerfFloor,
          bytes, records, shards, mode, consumers, protected, retention, producerOutage,
          outcome, reason, amount, reportedShards>>

IsFsxCheck == id = "other.stale_fsx_capacity"
IsKinesisCheck == id = "other.empty_kinesis_stream"

\* Each check reads only its own resource fields, so the other resource's fields
\* are pinned to one value. Every field a check reads keeps its full domain, and
\* the initial-state set stays small enough for TLC under the CI heap limit.
Init ==
  /\ id \in Ids
  /\ fsxReplica \in IF IsFsxCheck THEN {TRUE, FALSE, Missing} ELSE {FALSE}
  /\ fsxSnapshots \in IF IsFsxCheck THEN {TRUE, FALSE, Missing} ELSE {FALSE}
  /\ fsxPerfFloor \in IF IsFsxCheck THEN {TRUE, FALSE, Missing} ELSE {FALSE}
  /\ producerOutage \in IF IsKinesisCheck THEN {TRUE, FALSE, Missing} ELSE {FALSE}
  /\ kind \in Kinds
  /\ source \in Sources
  /\ binding \in {TRUE, FALSE}
  /\ interval \in {TRUE, FALSE}
  /\ scope \in {TRUE, FALSE}
  /\ fsxFreePct \in IF IsFsxCheck THEN {79, 80, Missing} ELSE {80}
  /\ bytes \in IF IsKinesisCheck THEN {0, 1, Missing} ELSE {0}
  /\ records \in IF IsKinesisCheck THEN {0, 1, Missing} ELSE {0}
  /\ shards \in IF IsKinesisCheck THEN {0, 1, 3, Missing} ELSE {0}
  /\ mode \in IF IsKinesisCheck THEN Modes ELSE {"not_kinesis"}
  /\ consumers \in IF IsKinesisCheck THEN {0, 1, Missing} ELSE {0}
  /\ protected \in {TRUE, FALSE, Missing}
  /\ retention \in IF IsKinesisCheck THEN {24, 25, Missing} ELSE {24}
  /\ outcome = "input"
  /\ reason = "none"
  /\ amount = "none"
  /\ reportedShards = Missing

Classify ==
  /\ outcome = "input"
  /\ LET result == Classifier(id, kind, source, binding, interval, scope,
                              fsxFreePct, fsxReplica, fsxSnapshots, fsxPerfFloor,
                              bytes, records, shards, mode, consumers, protected, retention, producerOutage)
     IN         /\ outcome' = result[1]
        /\ reason' = result[2]
        /\ amount' = "none"
        /\ reportedShards' = IF result[1] = "observed" /\ id = "other.empty_kinesis_stream"
                             THEN IF mode = "on_demand" THEN 0 ELSE shards
                             ELSE Missing
  /\ UNCHANGED <<id, kind, source, binding, interval, scope, fsxFreePct,
                 fsxReplica, fsxSnapshots, fsxPerfFloor,
                 bytes, records, shards, mode, consumers, protected, retention, producerOutage>>
Next == Classify \/ (outcome \in Outcomes /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ id \in Ids
  /\ fsxReplica \in {TRUE, FALSE, Missing}
  /\ fsxSnapshots \in {TRUE, FALSE, Missing}
  /\ fsxPerfFloor \in {TRUE, FALSE, Missing}
  /\ producerOutage \in {TRUE, FALSE, Missing}
  /\ kind \in Kinds
  /\ source \in Sources
  /\ binding \in {TRUE, FALSE}
  /\ interval \in {TRUE, FALSE}
  /\ scope \in {TRUE, FALSE}
  /\ fsxFreePct \in {79, 80, Missing}
  /\ bytes \in {0, 1, Missing}
  /\ records \in {0, 1, Missing}
  /\ shards \in {0, 1, 3, Missing}
  /\ mode \in Modes
  /\ consumers \in {0, 1, Missing}
  /\ protected \in {TRUE, FALSE, Missing}
  /\ retention \in {24, 25, Missing}
  /\ outcome \in (Outcomes \cup {"input"})
  /\ reason \in Reasons
  /\ amount = "none"
  /\ reportedShards \in {0, 1, 3, Missing}

NoFalsePositive ==
  outcome = "observed" =>
    /\ binding /\ interval /\ scope
    /\ IF id = "other.stale_fsx_capacity"
       THEN kind = "AWS::FSx::FileSystem" /\ source = "fsx.free-storage-capacity"
            /\ fsxFreePct >= 80 /\ ~protected
            /\ fsxReplica = FALSE /\ fsxSnapshots = FALSE /\ fsxPerfFloor = FALSE
       ELSE kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
            /\ bytes = 0 /\ records = 0 /\ consumers = 0 /\ ~protected
            /\ retention <= 24 /\ producerOutage = FALSE
            /\ (mode = "on_demand" \/ ShardsPositive(shards))
ObservedKinesisIsUnpriced == outcome = "observed" /\ id = "other.empty_kinesis_stream" =>
  IF mode = "provisioned" THEN reason = "missing_price" ELSE reason = "unsupported_dimension"
UnpricedHasNoAmount == outcome = "observed" /\ id = "other.empty_kinesis_stream" => amount = "none"
ObservedKinesisPreservesModeShardRule ==
  outcome = "observed" /\ id = "other.empty_kinesis_stream" =>
    reportedShards = IF mode = "on_demand" THEN 0 ELSE shards
ReachedFsxBoundary ==
  /\ id = "other.stale_fsx_capacity"
  /\ kind = "AWS::FSx::FileSystem"
  /\ source = "fsx.free-storage-capacity"
  /\ binding /\ interval /\ scope
  /\ fsxFreePct = 80 /\ protected = FALSE
  /\ fsxReplica = FALSE /\ fsxSnapshots = FALSE /\ fsxPerfFloor = FALSE
  /\ outcome = "observed" /\ reason = "none"
ReachedFsxExcluded ==
  /\ id = "other.stale_fsx_capacity"
  /\ kind = "AWS::FSx::FileSystem"
  /\ source = "fsx.free-storage-capacity"
  /\ binding /\ interval /\ scope
  /\ fsxFreePct = 80 /\ protected = FALSE
  /\ fsxReplica = TRUE /\ fsxSnapshots = FALSE /\ fsxPerfFloor = FALSE
  /\ outcome = "not_matched" /\ reason = "none"
ReachedFsxMissingExclusion ==
  /\ id = "other.stale_fsx_capacity"
  /\ kind = "AWS::FSx::FileSystem"
  /\ source = "fsx.free-storage-capacity"
  /\ binding /\ interval /\ scope
  /\ fsxFreePct = 80 /\ protected = FALSE
  /\ fsxReplica = FALSE /\ fsxSnapshots = Missing /\ fsxPerfFloor = FALSE
  /\ outcome = "unknown" /\ reason = "missing_field"
ReachedKinesisOutage ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ producerOutage = TRUE
  /\ outcome = "not_matched" /\ reason = "none"
ReachedKinesisMissingProducerHealth ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ producerOutage = Missing
  /\ outcome = "unknown" /\ reason = "missing_field"
ReachedKinesisMissingRequiredMetric ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = Missing /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ producerOutage = FALSE
  /\ outcome = "unknown" /\ reason = "missing_field"
ReachedKinesisHappy ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ producerOutage = FALSE
  /\ outcome = "observed" /\ reason = "missing_price"
ReachedOnDemand ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ mode = "on_demand"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ outcome = "observed" /\ reason = "unsupported_dimension"
ReachedIncompleteInterval ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ ~interval /\ scope
  /\ outcome = "unknown" /\ reason = "incomplete_interval"
ReachedIncompleteScope ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ ~scope
  /\ outcome = "unknown" /\ reason = "incomplete_scope"
ReachedMissingField ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = Missing /\ mode = "provisioned"
  /\ outcome = "unknown" /\ reason = "missing_field"
ReachedActiveCounterexample ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 1 /\ protected = FALSE /\ retention = 24
  /\ outcome = "not_matched" /\ reason = "none"
ReachedWrongBinding ==
  /\ id = "other.empty_kinesis_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ ~binding /\ interval /\ scope
  /\ outcome = "unknown" /\ reason = "wrong_binding"
NotReachedFsxBoundary == ~ReachedFsxBoundary
NotReachedFsxExcluded == ~ReachedFsxExcluded
NotReachedFsxMissingExclusion == ~ReachedFsxMissingExclusion
NotReachedKinesisOutage == ~ReachedKinesisOutage
NotReachedKinesisMissingProducerHealth == ~ReachedKinesisMissingProducerHealth
NotReachedKinesisMissingRequiredMetric == ~ReachedKinesisMissingRequiredMetric
NotReachedMissingField == ~ReachedMissingField
NotReachedKinesisHappy == ~ReachedKinesisHappy
NotReachedIncompleteInterval == ~ReachedIncompleteInterval
NotReachedIncompleteScope == ~ReachedIncompleteScope
NotReachedActiveCounterexample == ~ReachedActiveCounterexample
NotReachedWrongBinding == ~ReachedWrongBinding
====
