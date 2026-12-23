---- MODULE AssessmentWother03 ----
EXTENDS Naturals, FiniteSets

\* A model value keeps missing optional measurements distinct from numbers and
\* strings during TLC fingerprinting and comparison.
CONSTANT Missing

Ids == {"wother03.fsx_stale_capacity", "wother03.kinesis_empty_stream"}
Kinds == {"AWS::FSx::FileSystem", "AWS::Kinesis::Stream"}
Sources == {"fsx.free-storage-capacity", "kinesis.incoming"}
Modes == {"provisioned", "on_demand", "not_kinesis"}
ShardsPositive(shardCount) == IF shardCount = Missing THEN FALSE ELSE shardCount > 0
Outcomes == {"observed", "unknown", "not_matched"}
Reasons == {"none", "missing_price", "unsupported_dimension", "missing_field", "incomplete_interval", "incomplete_scope", "wrong_binding"}

Classifier(id, kind, source, binding, interval, scope, fsxFreePct,
           bytes, records, shards, mode, consumers, protected, retention) ==
  IF ~binding THEN <<"unknown", "wrong_binding">>
  ELSE IF ~interval THEN <<"unknown", "incomplete_interval">>
  ELSE IF ~scope THEN <<"unknown", "incomplete_scope">>
  ELSE IF id = "wother03.fsx_stale_capacity"
       THEN IF kind # "AWS::FSx::FileSystem" \/ source # "fsx.free-storage-capacity"
            THEN <<"unknown", "wrong_binding">>
            ELSE IF fsxFreePct = Missing THEN <<"unknown", "missing_field">>
                 ELSE IF protected = Missing THEN <<"unknown", "missing_field">>
                      ELSE IF protected THEN <<"not_matched", "none">>
                           ELSE IF fsxFreePct >= 80 THEN <<"observed", "none">>
                                ELSE <<"not_matched", "none">>
  ELSE IF id = "wother03.kinesis_empty_stream"
       THEN IF kind # "AWS::Kinesis::Stream" \/ source # "kinesis.incoming"
            THEN <<"unknown", "wrong_binding">>
            ELSE IF bytes = Missing \/ records = Missing \/ mode \notin {"provisioned", "on_demand"}
                      \/ consumers = Missing \/ protected = Missing \/ retention = Missing
                      \/ (mode = "provisioned" /\ shards = Missing)
                 THEN <<"unknown", "missing_field">>
                 ELSE IF bytes = 0 /\ records = 0 /\ consumers = 0 /\ ~protected
                           /\ retention <= 24 /\ (mode = "on_demand" \/ ShardsPositive(shards))
                      THEN <<"observed", IF mode = "provisioned" THEN "missing_price" ELSE "unsupported_dimension">>
                      ELSE <<"not_matched", "none">>
  ELSE <<"unknown", "wrong_binding">>

VARIABLES id, kind, source, binding, interval, scope, fsxFreePct,
          bytes, records, shards, mode, consumers, protected, retention,
          outcome, reason, amount, reportedShards
vars == <<id, kind, source, binding, interval, scope, fsxFreePct,
          bytes, records, shards, mode, consumers, protected, retention,
          outcome, reason, amount, reportedShards>>

Init ==
  /\ id \in Ids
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
  /\ outcome = "input"
  /\ reason = "none"
  /\ amount = "none"
  /\ reportedShards = "none"

Classify ==
  /\ outcome = "input"
  /\ LET result == Classifier(id, kind, source, binding, interval, scope,
                              fsxFreePct, bytes, records, shards, mode,
                              consumers, protected, retention)
     IN         /\ outcome' = result[1]
        /\ reason' = result[2]
        /\ amount' = "none"
        /\ reportedShards' = IF result[1] = "observed" /\ id = "wother03.kinesis_empty_stream"
                             THEN IF mode = "on_demand" THEN 0 ELSE shards
                             ELSE "none"
  /\ UNCHANGED <<id, kind, source, binding, interval, scope, fsxFreePct,
                 bytes, records, shards, mode, consumers, protected, retention>>
Next == Classify \/ (outcome \in Outcomes /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ id \in Ids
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
  /\ outcome \in Outcomes \/ {"input"}
  /\ reason \in Reasons
  /\ amount = "none"
  /\ reportedShards \in {"none", 0, 1, 3, Missing}

NoFalsePositive ==
  outcome = "observed" =>
    /\ binding /\ interval /\ scope
    /\ IF id = "wother03.fsx_stale_capacity"
       THEN kind = "AWS::FSx::FileSystem" /\ source = "fsx.free-storage-capacity"
            /\ fsxFreePct >= 80 /\ ~protected
       ELSE kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
            /\ bytes = 0 /\ records = 0 /\ consumers = 0 /\ ~protected
            /\ retention <= 24 /\ (mode = "on_demand" \/ ShardsPositive(shards))
ObservedKinesisIsUnpriced == outcome = "observed" /\ id = "wother03.kinesis_empty_stream" =>
  IF mode = "provisioned" THEN reason = "missing_price" ELSE reason = "unsupported_dimension"
UnpricedHasNoAmount == outcome = "observed" /\ id = "wother03.kinesis_empty_stream" => amount = "none"
ObservedKinesisPreservesModeShardRule ==
  outcome = "observed" /\ id = "wother03.kinesis_empty_stream" =>
    reportedShards = IF mode = "on_demand" THEN 0 ELSE shards
ReachedFsxBoundary ==
  /\ id = "wother03.fsx_stale_capacity"
  /\ kind = "AWS::FSx::FileSystem"
  /\ source = "fsx.free-storage-capacity"
  /\ binding /\ interval /\ scope
  /\ fsxFreePct = 80 /\ protected = FALSE
  /\ outcome = "observed" /\ reason = "none"
ReachedKinesisHappy ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ outcome = "observed" /\ reason = "missing_price"
ReachedOnDemand ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream"
  /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ mode = "on_demand"
  /\ consumers = 0 /\ protected = FALSE /\ retention = 24
  /\ outcome = "observed" /\ reason = "unsupported_dimension"
ReachedIncompleteInterval ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ ~interval /\ scope
  /\ outcome = "unknown" /\ reason = "incomplete_interval"
ReachedIncompleteScope ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ ~scope
  /\ outcome = "unknown" /\ reason = "incomplete_scope"
ReachedMissingField ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = Missing /\ mode = "provisioned"
  /\ outcome = "unknown" /\ reason = "missing_field"
ReachedActiveCounterexample ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ binding /\ interval /\ scope
  /\ bytes = 0 /\ records = 0 /\ shards = 3 /\ mode = "provisioned"
  /\ consumers = 1 /\ protected = FALSE /\ retention = 24
  /\ outcome = "not_matched" /\ reason = "none"
ReachedWrongBinding ==
  /\ id = "wother03.kinesis_empty_stream"
  /\ kind = "AWS::Kinesis::Stream" /\ source = "kinesis.incoming"
  /\ ~binding /\ interval /\ scope
  /\ outcome = "unknown" /\ reason = "wrong_binding"
NotReachedFsxBoundary == ~ReachedFsxBoundary
NotReachedKinesisHappy == ~ReachedKinesisHappy
NotReachedIncompleteInterval == ~ReachedIncompleteInterval
NotReachedIncompleteScope == ~ReachedIncompleteScope
NotReachedActiveCounterexample == ~ReachedActiveCounterexample
NotReachedWrongBinding == ~ReachedWrongBinding
====
