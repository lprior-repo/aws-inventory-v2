---- MODULE CloudIdentity ----
EXTENDS Naturals, FiniteSets
VARIABLES phase, provider, partition, scope, location, kind, id, accepted, hasPublished, visible, savedVisible
vars == <<phase, provider, partition, scope, location, kind, id, accepted, hasPublished, visible, savedVisible>>
Providers == {"missing", "aws", "azure", "gcp", "unknown"}
Partitions == {"aws", "aws-cn", "aws-us-gov"}
Scopes == {"valid-aws", "valid-azure", "valid-gcp", "invalid"}
Locations == {"valid-aws", "valid-aws-cn", "valid-aws-us-gov", "valid-azure", "valid-gcp", "global", "invalid"}
Kinds == {"valid-aws", "valid-azure", "valid-gcp", "invalid"}
Ids == {"same", "empty", "control", "max", "over-max"}
AwsPartitionLocations == {
    <<"aws", "valid-aws">>, <<"aws", "global">>,
    <<"aws-cn", "valid-aws-cn">>, <<"aws-cn", "global">>,
    <<"aws-us-gov", "valid-aws-us-gov">>, <<"aws-us-gov", "global">>
}
GlobalAwsKeys == {<<"aws", p, "valid-aws", "global", "valid-aws", "same">> : p \in Partitions}
DistinctGlobalAwsKeys == Cardinality(GlobalAwsKeys) = Cardinality(Partitions)
ValidAwsPartitionLocation == <<partition, location>> \in AwsPartitionLocations
OldVisible == <<"old", "old", "old", "old", "old", "old">>
VisibleKeys == Providers \X Partitions \X Scopes \X Locations \X Kinds \X Ids
VisibleValues == VisibleKeys \cup {OldVisible}
ProviderKeyAws == <<"aws", "same-scope", "same-location", "same-kind", "same-id">>
ProviderKeyAzure == <<"azure", "same-scope", "same-location", "same-kind", "same-id">>
ProviderKeyGcp == <<"gcp", "same-scope", "same-location", "same-kind", "same-id">>
DistinctProviderKeys == ProviderKeyAws # ProviderKeyAzure
    /\ ProviderKeyAzure # ProviderKeyGcp
    /\ ProviderKeyAws # ProviderKeyGcp
Init ==
    /\ phase = "ready"
    /\ provider \in Providers
    /\ partition \in Partitions
    /\ scope \in Scopes
    /\ location \in Locations
    /\ kind \in Kinds
    /\ id \in Ids
    /\ accepted = FALSE
    /\ hasPublished = FALSE
    /\ visible = OldVisible
    /\ savedVisible = OldVisible
ValidInput ==
    \/ provider = "aws" /\ scope = "valid-aws" /\ ValidAwsPartitionLocation /\ kind = "valid-aws" /\ id \in {"same", "max"}
    \/ provider = "azure" /\ scope = "valid-azure" /\ location \in {"valid-azure", "global"} /\ kind = "valid-azure" /\ id \in {"same", "max"}
    \/ provider = "gcp" /\ scope = "valid-gcp" /\ location \in {"valid-gcp", "global"} /\ kind = "valid-gcp" /\ id \in {"same", "max"}
Accept ==
    /\ phase = "ready" /\ ValidInput
    /\ phase' = "published" /\ accepted' = TRUE /\ hasPublished' = TRUE
    /\ visible' = <<provider, partition, scope, location, kind, id>>
    /\ savedVisible' = visible'
    /\ UNCHANGED <<provider, partition, scope, location, kind, id>>
RejectMissingProvider ==
    /\ phase = "published" /\ hasPublished /\ accepted
    /\ phase' = "rejected" /\ provider' = "missing" /\ accepted' = FALSE
    /\ visible' = visible /\ savedVisible' = visible
    /\ UNCHANGED <<partition, scope, location, kind, id, hasPublished>>
RejectInvalid ==
    /\ phase = "ready" /\ ~ValidInput
    /\ phase' = "rejected" /\ accepted' = FALSE
    /\ visible' = visible /\ savedVisible' = visible
    /\ UNCHANGED <<provider, partition, scope, location, kind, id, hasPublished>>
Recover ==
    /\ phase = "rejected" /\ hasPublished /\ provider = "missing" /\ ~accepted
    /\ phase' = "recovered" /\ provider' = "aws" /\ partition' = "aws"
    /\ scope' = "valid-aws" /\ location' = "valid-aws" /\ kind' = "valid-aws" /\ id' = "same"
    /\ accepted' = TRUE /\ hasPublished' = TRUE
    /\ visible' = <<"aws", "aws", "valid-aws", "valid-aws", "valid-aws", "same">>
    /\ savedVisible' = visible'
Retry ==
    /\ phase \in {"rejected", "recovered"}
    /\ phase' = "ready" /\ accepted' = FALSE
    /\ UNCHANGED <<provider, partition, scope, location, kind, id, hasPublished, visible, savedVisible>>
Next == Accept \/ RejectMissingProvider \/ RejectInvalid \/ Recover \/ Retry
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "published", "rejected", "recovered"}
    /\ provider \in Providers /\ partition \in Partitions
    /\ scope \in Scopes /\ location \in Locations
    /\ kind \in Kinds /\ id \in Ids
    /\ accepted \in BOOLEAN /\ hasPublished \in BOOLEAN
    /\ visible \in VisibleValues /\ savedVisible \in VisibleValues
NoMissingProviderSuccess == provider = "missing" => ~accepted
NoCrossPartitionGlobalBinding == accepted /\ provider = "aws" /\ location = "global" => visible[2] = partition
NoInvalidPartitionRegion == accepted /\ provider = "aws" => ValidAwsPartitionLocation
GlobalKeysAreDistinct == location = "global" => DistinctGlobalAwsKeys
ProviderKeysAreDistinct ==
    provider \in {"aws", "azure", "gcp"} => DistinctProviderKeys
NoCrossPartitionAlias == accepted /\ provider = "aws" /\ location = "global" =>
    visible = <<"aws", partition, scope, location, kind, id>>
NoInvalidPublication ==
    /\ (accepted => (ValidInput /\ visible = <<provider, partition, scope, location, kind, id>>))
    /\ (~hasPublished => visible = OldVisible)
    /\ (phase = "rejected" => visible = savedVisible)
    /\ hasPublished => visible /= OldVisible
AcceptedHasTypedNamespace == accepted => visible = <<provider, partition, scope, location, kind, id>>
NotReachedHappy == ~(phase = "published" /\ accepted /\ provider = "aws" /\ partition = "aws" /\ scope = "valid-aws" /\ location = "valid-aws" /\ kind = "valid-aws" /\ id = "same")
NotReachedFailure == ~(phase = "rejected" /\ provider = "missing" /\ ~accepted /\ hasPublished /\ visible = savedVisible)
NotReachedFailurePreservesPublication == ~(phase = "rejected" /\ provider = "missing" /\ ~accepted /\ hasPublished /\ visible = savedVisible /\ savedVisible /= OldVisible)
NotReachedRecovery == ~(phase = "recovered" /\ provider = "aws" /\ accepted /\ hasPublished)
NotReachedEdge == ~(phase = "published" /\ accepted /\ provider = "aws" /\ partition = "aws-cn" /\ scope = "valid-aws" /\ location = "global" /\ kind = "valid-aws" /\ id = "same")
====
