---- MODULE AssessmentAib03 ----
EXTENDS Naturals, Sequences, FiniteSets

VARIABLES phase, raw, fresh, visible, visiblePrice, committed, prior, accepted, rejected, calls, ledger, baseline, completed

vars == <<phase, raw, fresh, visible, visiblePrice, committed, prior, accepted, rejected, calls, ledger, baseline, completed>>

NO_INPUT == [tag |-> "noInput"]
NO_RESULT == [tag |-> "noResult"]
UnknownResult == [tag |-> "unknown"]
BilledRegions == {"us-east-1", "us-west-2", "global"}

FixturePrice == [tag |-> "priced", usageScaledUnits |-> "25000000000",
                 amountScaledUnits |-> "234500000000"]
PriceOf(inp) == IF "price" \in DOMAIN inp THEN inp.price ELSE NO_RESULT

KnownId == [tag |-> "input", usageAccountId |-> "111111111111",
            payerAccountId |-> "999999999999", service |-> "s3",
            region |-> "us-east-1", resource |-> "bucket/Orders", price |-> FixturePrice]
CaseId == [tag |-> "input", usageAccountId |-> "111111111111",
           payerAccountId |-> "999999999999", service |-> "s3",
           region |-> "us-east-1", resource |-> "bucket/orders"]
RegionId == [tag |-> "input", usageAccountId |-> "111111111111",
             payerAccountId |-> "999999999999", service |-> "s3",
             region |-> "us-west-2", resource |-> "bucket/Orders"]
AliasId == [tag |-> "input", usageAccountId |-> "210987654321",
            payerAccountId |-> "999999999999", service |-> "AmazonES",
            region |-> "us-east-1",
            resource |-> "arn:aws:es:us-east-1:210987654321:domain/Orders"]
AliasNegativeId == [tag |-> "input", usageAccountId |-> "210987654321",
                    payerAccountId |-> "999999999999", service |-> "AmazonESx",
                    region |-> "us-east-1",
                    resource |-> "arn:aws:es:us-east-1:210987654321:domain/Orders"]
ListenerRuleId(arn) ==
  [tag |-> "input", usageAccountId |-> "111111111111",
   payerAccountId |-> "999999999999", service |-> "elasticloadbalancing",
   region |-> "us-east-1", resource |-> arn, price |-> FixturePrice]
ListenerHexId == ListenerRuleId(
  "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/aabbccdd11223344")
ListenerAlbIndexedId == ListenerRuleId(
  "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/1")
ListenerAlbIndexedMalformedId == [ListenerAlbIndexedId EXCEPT !.resource =
  "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/1x"]
ListenerDefaultId == ListenerRuleId(
  "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/default")
ListenerMalformedId == [ListenerDefaultId EXCEPT !.resource =
  "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/defaultx"]
BlankId == [KnownId EXCEPT !.resource = ""]
MissingId == [tag |-> "input", usageAccountId |-> "111111111111",
              payerAccountId |-> "999999999999", service |-> "s3",
              region |-> "us-east-1", price |-> FixturePrice, adapter |-> "CUR2"]
Cur2Id(resource) == [tag |-> "input", usageAccountId |-> "111111111111",
                    payerAccountId |-> "999999999999", service |-> "s3",
                    region |-> "us-east-1", resource |-> resource,
                    price |-> FixturePrice, adapter |-> "CUR2"]
Cur2KnownId == Cur2Id(KnownId.resource)
Cur2BlankId == Cur2Id("  ")
Cur2TabId == Cur2Id("\t")

RdsArn == "arn:aws:rds:us-east-1:123456789012:db:ProdDB"
RdsArnId(arn) ==
  [tag |-> "input", usageAccountId |-> "123456789012",
   payerAccountId |-> "999999999999", service |-> "AmazonRDS",
   region |-> "us-east-1", resource |-> arn, price |-> FixturePrice, adapter |-> "CUR2"]
RdsControlId == RdsArnId(RdsArn)
RdsMismatchId == [RdsControlId EXCEPT !.service = "AmazonES"]
RdsNamelessId == [RdsControlId EXCEPT !.resource = "arn:aws:rds:us-east-1:123456789012::"]
RdsMissingDbNameId == [RdsControlId EXCEPT !.resource = "arn:aws:rds:us-east-1:123456789012:db:"]
RdsNamedRecoveryId == [RdsControlId EXCEPT !.resource = "arn:aws:rds:us-east-1:123456789012:db:RecoveryDB"]
RdsNamedSnapshotId == RdsArnId("arn:aws:rds:us-east-1:123456789012:snapshot:rds:Orders-2026-01-01")
RdsMissingSnapshotNameId == [RdsNamedSnapshotId EXCEPT !.resource = "arn:aws:rds:us-east-1:123456789012:snapshot:rds:"]
RdsExtraSnapshotNameId == [RdsNamedSnapshotId EXCEPT !.resource =
  "arn:aws:rds:us-east-1:123456789012:snapshot:rds:Orders-2026-01-01:extra"]
RdsBackupSnapshotId == RdsArnId("arn:aws:rds:us-east-1:123456789012:snapshot:awsbackup:job-Orders")
RdsMissingBackupNameId == RdsArnId("arn:aws:rds:us-east-1:123456789012:snapshot:awsbackup:")
RdsTenantSnapshotId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:final-snap-test:tdb-Orders")
RdsMissingTenantNameId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:final-snap-test:")
RdsDefaultOptionGroupId == RdsArnId("arn:aws:rds:us-east-1:123456789012:og:default:oracle-ee-19")
RdsTenantGrammarArn ==
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example"
RdsTenantGrammarId == RdsArnId(RdsTenantGrammarArn)
RdsTenantMissingIdComponentId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders")
RdsTenantMissingSnapshotNameId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database::tdb-Example")
RdsTenantExtraComponentId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example:extra")
RdsTenantEmptyIdId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:")
RdsTenantWhitespaceIdId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders: ")
RdsTenantTabId == RdsArnId(
  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:\t")
RdsTenantWrongRegionId == RdsArnId(
  "arn:aws:rds:us-west-2:123456789012:snapshot-tenant-database:Orders:tdb-Example")
RdsTenantWrongAccountId == RdsArnId(
  "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders:tdb-Example")
RdsTenantMissingRegionId == RdsArnId(
  "arn:aws:rds::123456789012:snapshot-tenant-database:Orders:tdb-Example")
RdsTenantMissingAccountId == RdsArnId(
  "arn:aws:rds:us-east-1::snapshot-tenant-database:Orders:tdb-Example")
S3ExpressArnId(arn) ==
  [tag |-> "input", usageAccountId |-> "123456789012",
   payerAccountId |-> "999999999999", service |-> "s3",
   region |-> "us-east-1", resource |-> arn, resourceKind |-> "accesspoint",
   price |-> FixturePrice]
S3ExpressArnIdInRegion(arn, region) ==
  [S3ExpressArnId(arn) EXCEPT !.region = region]
S3ExpressAccessPointArn ==
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3"
S3ExpressBareAccessPointId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/example")
S3ExpressAccessPointId == S3ExpressArnId(S3ExpressAccessPointArn)
S3ExpressDirectoryBucketArn ==
  "arn:aws:s3express:us-east-1:123456789012:bucket/finance--use1-az1--x-s3"
S3ExpressDirectoryBucketId == S3ExpressArnId(S3ExpressDirectoryBucketArn)
S3ExpressDirectoryBucketAz4Arn ==
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az4--x-s3"
S3ExpressDirectoryBucketAz4Id == S3ExpressArnId(S3ExpressDirectoryBucketAz4Arn)
S3ExpressDirectoryBucketAz10Arn ==
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az10--x-s3"
S3ExpressDirectoryBucketAz10Id == S3ExpressArnId(S3ExpressDirectoryBucketAz10Arn)
S3ExpressDirectoryXnPrefixId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/xn--owned--use1-az1--x-s3")
S3ExpressDirectorySthreePrefixId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/sthree-owned--use1-az1--x-s3")
S3ExpressDirectoryAmznDemoPrefixId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/amzn-s3-demo-owned--use1-az1--x-s3")
S3ExpressDirectoryPrefixRecoveryId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/recovered--use1-az1--x-s3")
S3ExpressAccessPointXnPrefixId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/xn--owned--use1-az1--xa-s3")
S3ExpressAccessPointSthreePrefixId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/sthree-owned--use1-az1--xa-s3")
S3ExpressAccessPointAmznDemoPrefixId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/amzn-s3-demo-owned--use1-az1--xa-s3")
S3ExpressLocalZoneArn ==
  "arn:aws:s3express:us-west-2:123456789012:bucket/owned-a--usw2-lax1-az1--x-s3"
S3ExpressLocalZoneId == S3ExpressArnIdInRegion(S3ExpressLocalZoneArn, "us-west-2")
S3ExpressUsWestZoneArn ==
  "arn:aws:s3express:us-west-2:123456789012:bucket/owned-a--usw2-az10--x-s3"
S3ExpressUsWestZoneId == S3ExpressArnIdInRegion(S3ExpressUsWestZoneArn, "us-west-2")
S3ExpressWrongZonePrefixId == S3ExpressArnIdInRegion(
  "arn:aws:s3express:us-west-2:123456789012:bucket/owned-a--use1-az4--x-s3",
  "us-west-2")
S3ExpressBadBaseHyphensId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a---use1-az4--x-s3")
S3ExpressBadZoneHyphensId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az4---x-s3")
S3ExpressTrailingHyphenId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az4--x-s3-")
S3ExpressLeadingHyphenId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/-owned-a--use1-az4--x-s3")
S3ExpressBadRegionId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--bad-az4--x-s3")
S3ExpressMissingZoneNumberId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az--x-s3")
S3ExpressZeroZoneNumberId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az0--x-s3")
S3ExpressUppercaseRegionId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--Use1-az4--x-s3")
S3ExpressExtraRegionSeparatorId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1--az4--x-s3")
S3ExpressBareBucketId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/finance")
S3ExpressShortBucketId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:bucket/example")
S3ExpressEmptyAccessPointId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/")
S3ExpressExtraPathId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3/extra")
S3ExpressColonAccessPointId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint:example--use1-az4--xa-s3")
S3ExpressMissingAccountId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1::accesspoint/example--use1-az4--xa-s3")
S3ExpressMissingRegionId == S3ExpressArnId(
  "arn:aws:s3express::123456789012:accesspoint/example--use1-az4--xa-s3")
S3ExpressWrongRegionId == [S3ExpressAccessPointId EXCEPT
  !.resource = "arn:aws:s3express:us-west-2:123456789012:accesspoint/example--usw2-az4--xa-s3"]
S3ExpressWrongZoneAccessPointId == S3ExpressArnId(
  "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--usw2-az4--xa-s3")
S3ExpressWrongAccountId == [S3ExpressAccessPointId EXCEPT
  !.resource = "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3"]
S3ExpressAccessPointKey == [tag |-> "key", accountId |-> "123456789012",
                            service |-> "s3", region |-> "us-east-1",
                            resource |-> S3ExpressAccessPointArn, domain |-> "CUR"]
S3ExpressDirectoryBucketKey == [S3ExpressAccessPointKey EXCEPT
                                 !.resource = S3ExpressDirectoryBucketArn]
S3ExpressKey(arn, region) == [S3ExpressAccessPointKey EXCEPT
                               !.region = region, !.resource = arn]
S3ExpressDirectoryBucketAz4Key ==
  S3ExpressKey(S3ExpressDirectoryBucketAz4Arn, "us-east-1")
S3ExpressDirectoryBucketAz10Key ==
  S3ExpressKey(S3ExpressDirectoryBucketAz10Arn, "us-east-1")
S3ExpressDirectoryPrefixRecoveryKey ==
  S3ExpressKey(S3ExpressDirectoryPrefixRecoveryId.resource, "us-east-1")
S3ExpressAccessPointXnPrefixKey ==
  S3ExpressKey(S3ExpressAccessPointXnPrefixId.resource, "us-east-1")
S3ExpressAccessPointSthreePrefixKey ==
  S3ExpressKey(S3ExpressAccessPointSthreePrefixId.resource, "us-east-1")
S3ExpressAccessPointAmznDemoPrefixKey ==
  S3ExpressKey(S3ExpressAccessPointAmznDemoPrefixId.resource, "us-east-1")
S3ExpressLocalZoneBucketKey ==
  S3ExpressKey(S3ExpressLocalZoneArn, "us-west-2")
S3ExpressUsWestZoneBucketKey ==
  S3ExpressKey(S3ExpressUsWestZoneArn, "us-west-2")
RdsMissingEngineId == RdsArnId("arn:aws:rds:us-east-1:123456789012:og:default:")
RdsEmptyOptionGroupSegmentId == RdsArnId("arn:aws:rds:us-east-1:123456789012:og:default::oracle-ee-19")
RdsRepeatedDefaultId == RdsArnId("arn:aws:rds:us-east-1:123456789012:og:default:default:oracle-ee-19")
RdsRepeatedEngineId == RdsArnId("arn:aws:rds:us-east-1:123456789012:og:default:oracle-ee-19:oracle-ee-19")
RdsFalseGlobalMatchId == [RdsControlId EXCEPT !.resource = "arn:aws:rds:global:123456789012:db:ProdDB",
                                            !.region = "global"]
CloudFormationArn == "arn:aws:cloudformation:us-east-1:111111111111:stack/worker/first"
CloudFormationId == [tag |-> "input", usageAccountId |-> "111111111111",
                     payerAccountId |-> "999999999999", service |-> "AmazonRDS",
                     region |-> "us-east-1", resource |-> CloudFormationArn]
MissingPartitionArn == "arn::cloudformation:us-east-1:111111111111:stack/worker/first"
MissingPartitionId == [tag |-> "input", usageAccountId |-> "111111111111",
                       payerAccountId |-> "999999999999", service |-> "AmazonRDS",
                       region |-> "us-east-1", resource |-> MissingPartitionArn]
S3ArnId(arn, kind) ==
  [tag |-> "input", usageAccountId |-> "111111111111",
   payerAccountId |-> "999999999999", service |-> "s3",
   region |-> "us-east-1", resource |-> arn, resourceKind |-> kind]
S3AccessPointId == S3ArnId("arn:aws:s3:us-east-1:111111111111:accesspoint/example", "accesspoint")
S3AccessPointMissingScopeId == S3ArnId("arn:aws:s3:::accesspoint/example", "accesspoint")
S3BucketId == S3ArnId("arn:aws:s3:::cost-data", "bucket")
S3ObjectId == S3ArnId("arn:aws:s3:::cost-data/CurReport.csv", "object")
S3MrapId == S3ArnId("arn:aws:s3::111111111111:accesspoint/example.mrap", "mrap")
S3MrapMissingOwnerId == S3ArnId("arn:aws:s3:::accesspoint/example.mrap", "mrap")
RdsGlobalClusterArn == "arn:aws:rds::123456789012:global-cluster:orders"
RdsGlobalClusterId == RdsArnId(RdsGlobalClusterArn)
RdsMissingGlobalNameId == [RdsGlobalClusterId EXCEPT !.resource = "arn:aws:rds::123456789012:global-cluster:"]
RdsBlankGlobalNameId == [RdsGlobalClusterId EXCEPT !.resource = "arn:aws:rds::123456789012:global-cluster: "]
RdsExtraGlobalNameId == [RdsGlobalClusterId EXCEPT !.resource = "arn:aws:rds::123456789012:global-cluster:orders:extra"]
RegionlessRdsDbArn == "arn:aws:rds::123456789012:db:ProdDB"
RegionlessRdsDbId == RdsArnId(RegionlessRdsDbArn)
OpaqueRawId == [tag |-> "input", usageAccountId |-> "111111111111",
                payerAccountId |-> "999999999999", service |-> "s3",
                region |-> "us-east-1", resource |-> "opaque:raw/Orders"]

Slice(text, first, last) == IF first > last THEN "" ELSE SubSeq(text, first, last)
Digits == {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9"}
Lowercase == {"a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
              "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z"}
EndsWith(text, suffix) ==
  IF Len(text) < Len(suffix) THEN FALSE
  ELSE Slice(text, Len(text) - Len(suffix) + 1, Len(text)) = suffix
StartsWith(text, prefix) ==
  IF Len(text) < Len(prefix) THEN FALSE ELSE Slice(text, 1, Len(prefix)) = prefix
CharsIn(text, allowed) == \A i \in 1..Len(text) : Slice(text, i, i) \in allowed
PrintableAscii ==
  LET alphabet == " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
  IN {Slice(alphabet, i, i) : i \in 1..Len(alphabet)}
BlankText(text) == CharsIn(text, {" ", "\t", "\n", "\r"})
OutsidePrintableAscii(text) == ~CharsIn(text, PrintableAscii)
Delimiters(text, separators) ==
  SelectSeq([i \in 1..Len(text) |-> i], LAMBDA i : Slice(text, i, i) \in separators)

ArnOf(text) ==
  IF ~StartsWith(text, "arn:") THEN [tag |-> "opaque"]
  ELSE LET cuts == Delimiters(text, {":"})
       IN IF Len(cuts) < 5 THEN [tag |-> "malformed"]
          ELSE [tag |-> "arn", partition |-> Slice(text, cuts[1] + 1, cuts[2] - 1),
                namespace |-> Slice(text, cuts[2] + 1, cuts[3] - 1),
                region |-> Slice(text, cuts[3] + 1, cuts[4] - 1),
                accountId |-> Slice(text, cuts[4] + 1, cuts[5] - 1),
                tail |-> Slice(text, cuts[5] + 1, Len(text))]

ResourceArn(inp) == ArnOf(IF "resource" \in DOMAIN inp THEN inp.resource ELSE "")
Namespace(arn) == IF arn.tag = "arn" THEN arn.namespace ELSE ""
ResourceArnService(inp) == Namespace(ResourceArn(inp))
HasMissingPartitionArn(inp) ==
  LET arn == ResourceArn(inp)
  IN IF arn.tag = "arn" THEN arn.partition = "" ELSE FALSE

RdsScopeMatches(inp, arn) ==
  /\ arn.partition = "aws"
  /\ arn.accountId = inp.usageAccountId
  /\ IF arn.region = ""
     THEN StartsWith(arn.tail, "global-cluster:")
     ELSE inp.region # "global" /\ arn.region = inp.region

RdsArnScopeMatches(inp) ==
  LET arn == ResourceArn(inp)
  IN IF Namespace(arn) = "rds" THEN RdsScopeMatches(inp, arn) ELSE FALSE

RdsSnapshotKinds == {"snapshot", "cluster-snapshot"}
NativeSeparators == {":", "/"}

ResourcePath(text) ==
  LET cuts == Delimiters(text, NativeSeparators)
  IN IF Len(cuts) = 0 THEN [kind |-> text, separator |-> "", name |-> ""]
     ELSE [kind |-> Slice(text, 1, cuts[1] - 1),
           separator |-> Slice(text, cuts[1], cuts[1]),
           name |-> Slice(text, cuts[1] + 1, Len(text))]

RdsNameSegment(name) ==
  /\ ~BlankText(name)
  /\ \A i \in 1..Len(name) : Slice(name, i, i) \notin NativeSeparators

ValidRdsName(tail) ==
  LET path == ResourcePath(tail)
      snapshot == path.kind \in RdsSnapshotKinds
      qualifier == CASE snapshot /\ StartsWith(path.name, "rds:") -> "rds:"
                     [] snapshot /\ StartsWith(path.name, "awsbackup:") -> "awsbackup:"
                     [] path.kind = "og" /\ StartsWith(path.name, "default:") -> "default:"
                     [] OTHER -> ""
  IN /\ path.separator = ":"
     /\ ~BlankText(path.kind)
     /\ IF path.kind = "snapshot-tenant-database"
        THEN LET tenant == ResourcePath(path.name)
             IN /\ tenant.separator = ":"
                /\ ~BlankText(tenant.kind)
                /\ RdsNameSegment(tenant.kind)
                /\ RdsNameSegment(tenant.name)
        ELSE RdsNameSegment(IF qualifier = "" THEN path.name
                            ELSE Slice(path.name, Len(qualifier) + 1, Len(path.name)))

S3ExpressDirectoryBaseNameValid(name, accessPoint) ==
  IF Len(name) \in 3..(IF accessPoint THEN 50 ELSE 63)
  THEN /\ Slice(name, 1, 1) \in Lowercase \cup Digits
       /\ Slice(name, Len(name), Len(name)) \in Lowercase \cup Digits
       /\ CharsIn(name, Lowercase \cup Digits \cup {"-"})
       /\ (accessPoint \/ ~\E i \in 1..(Len(name) - 1) : Slice(name, i, i + 1) = "--")
  ELSE FALSE

S3ExpressDirectoryReservedPrefix(name) ==
  StartsWith(name, "xn--") \/ StartsWith(name, "sthree-") \/ StartsWith(name, "amzn-s3-demo-")

S3ExpressRegionCodeValid(region) ==
  IF Len(region) >= 4
  THEN /\ Slice(region, 1, 1) \in Lowercase
       /\ Slice(region, 2, 2) \in Lowercase
       /\ Slice(region, Len(region), Len(region)) \in Digits
       /\ CharsIn(region, Lowercase \cup Digits \cup {"-"})
       /\ ~\E i \in 1..(Len(region) - 1) : Slice(region, i, i + 1) = "--"
  ELSE FALSE

S3ExpressRegionZonePrefixes ==
  [region \in {"us-east-1", "us-west-2"} |->
    IF region = "us-east-1" THEN {"use1"} ELSE {"usw2", "usw2-lax1"}]

S3ExpressZoneNameValid(zone, region) ==
  LET separators ==
        SelectSeq([i \in 1..(Len(zone) - 2) |-> i],
                  LAMBDA i : Slice(zone, i, i + 2) = "-az")
  IN IF Len(separators) = 0 THEN FALSE
     ELSE LET separator == separators[1]
              zoneRegion == Slice(zone, 1, separator - 1)
              zoneNumber == Slice(zone, separator + 3, Len(zone))
          IN IF region \in DOMAIN S3ExpressRegionZonePrefixes
             THEN /\ S3ExpressRegionCodeValid(zoneRegion)
                  /\ zoneRegion \in S3ExpressRegionZonePrefixes[region]
                  /\ IF Len(zoneNumber) = 0
                     THEN FALSE
                     ELSE /\ Slice(zoneNumber, 1, 1) \in Digits \ {"0"}
                          /\ CharsIn(zoneNumber, Digits)
             ELSE FALSE

S3ExpressResourceNameValid(tail, region) ==
  LET path == ResourcePath(tail)
      name == path.name
      accessPoint == path.kind = "accesspoint"
      suffix == IF accessPoint THEN "--xa-s3" ELSE "--x-s3"
  IN /\ path.kind \in {"bucket", "accesspoint"}
     /\ path.separator = "/"
     /\ IF (accessPoint \/ Len(name) <= 63) /\ EndsWith(name, suffix)
        THEN LET prefix == Slice(name, 1, Len(name) - Len(suffix))
                 separators ==
                   SelectSeq([i \in 1..(Len(prefix) - 1) |-> i],
                             LAMBDA i : Slice(prefix, i, i + 1) = "--")
             IN IF Len(separators) = 0 THEN FALSE
                ELSE LET separator == separators[Len(separators)]
                         base == Slice(prefix, 1, separator - 1)
                         zone == Slice(prefix, separator + 2, Len(prefix))
                     IN S3ExpressDirectoryBaseNameValid(base, accessPoint)
                        /\ (accessPoint \/ ~S3ExpressDirectoryReservedPrefix(base))
                        /\ S3ExpressZoneNameValid(zone, region)
        ELSE FALSE

S3ExpressDirectoryBucketNameValid(tail, region) ==
  LET path == ResourcePath(tail)
  IN path.kind = "bucket" /\ S3ExpressResourceNameValid(tail, region)

S3ExpressScopeMatches(inp, arn) ==
  /\ arn.partition = "aws"
  /\ arn.region = inp.region
  /\ arn.accountId = inp.usageAccountId
  /\ S3ExpressResourceNameValid(arn.tail, inp.region)

S3ScopeMatches(inp, arn) ==
  LET bucketOrObject == inp.resourceKind \in {"bucket", "object"}
      omitsRegion == arn.region = ""
      omitsOwner == arn.accountId = ""
  IN /\ inp.resourceKind \in {"bucket", "object", "accesspoint", "mrap"}
     /\ arn.partition = "aws"
     /\ IF omitsOwner THEN bucketOrObject /\ omitsRegion
        ELSE arn.accountId = inp.usageAccountId
     /\ IF omitsRegion THEN inp.resourceKind = "mrap" \/ (bucketOrObject /\ omitsOwner)
        ELSE arn.region = inp.region

S3ArnScopeMatches(inp) ==
  LET arn == ResourceArn(inp)
  IN IF Namespace(arn) = "s3" THEN S3ScopeMatches(inp, arn) ELSE FALSE

UsageServiceMatches(inp, arn) ==
  IF arn.tag # "arn" THEN arn.tag = "opaque"
  ELSE IF arn.partition = "" THEN FALSE
  ELSE CASE arn.namespace = "rds" -> inp.service = "AmazonRDS" /\ RdsScopeMatches(inp, arn)
         [] arn.namespace = "es" -> inp.service = "AmazonES"
         [] arn.namespace = "s3" -> inp.service = "s3" /\ S3ScopeMatches(inp, arn)
         [] arn.namespace = "s3express" -> inp.service = "s3" /\ S3ExpressScopeMatches(inp, arn)
         [] arn.namespace = "elasticloadbalancing" -> inp.service = "elasticloadbalancing"
         [] OTHER -> FALSE

ArnUsageServiceMatches(inp) == UsageServiceMatches(inp, ResourceArn(inp))

KnownKey == [tag |-> "key", accountId |-> "111111111111",
             service |-> "s3", region |-> "us-east-1",
             resource |-> "bucket/Orders", domain |-> "CUR"]
CaseKey == [tag |-> "key", accountId |-> "111111111111",
            service |-> "s3", region |-> "us-east-1",
            resource |-> "bucket/orders", domain |-> "CUR"]
RegionKey == [tag |-> "key", accountId |-> "111111111111",
              service |-> "s3", region |-> "us-west-2",
              resource |-> "bucket/Orders", domain |-> "CUR"]
AliasKey == [tag |-> "key", accountId |-> "210987654321",
             service |-> "opensearch", region |-> "us-east-1",
             resource |-> "arn:aws:es:us-east-1:210987654321:domain/Orders",
             domain |-> "CUR"]
RdsArnKey(arn) == [tag |-> "key", accountId |-> "123456789012",
                  service |-> "rds", region |-> "us-east-1",
                  resource |-> arn, domain |-> "CUR"]
RdsTenantGrammarKey == RdsArnKey(RdsTenantGrammarArn)
RdsKey == RdsArnKey(RdsArn)
RdsNamedRecoveryKey == RdsArnKey("arn:aws:rds:us-east-1:123456789012:db:RecoveryDB")
RdsNamedSnapshotKey == RdsArnKey("arn:aws:rds:us-east-1:123456789012:snapshot:rds:Orders-2026-01-01")
RdsBackupSnapshotKey == RdsArnKey(RdsBackupSnapshotId.resource)
RdsTenantSnapshotKey == RdsArnKey(RdsTenantSnapshotId.resource)
RdsDefaultOptionGroupKey == RdsArnKey(RdsDefaultOptionGroupId.resource)
OpaqueRawKey == [tag |-> "key", accountId |-> "111111111111",
                 service |-> "s3", region |-> "us-east-1",
                 resource |-> "opaque:raw/Orders", domain |-> "CUR"]
S3ArnKey(arn) == [tag |-> "key", accountId |-> "111111111111",
                  service |-> "s3", region |-> "us-east-1",
                  resource |-> arn, domain |-> "CUR"]
S3AccessPointKey == S3ArnKey(S3AccessPointId.resource)
S3BucketKey == S3ArnKey(S3BucketId.resource)
S3ObjectKey == S3ArnKey(S3ObjectId.resource)
S3MrapKey == S3ArnKey(S3MrapId.resource)
RdsGlobalClusterKey == RdsArnKey(RdsGlobalClusterArn)
BlankResult == [tag |-> "unmatched", reason |-> "BlankResourceId"]
MissingResult == [tag |-> "unmatched", reason |-> "MissingResourceId"]
RejectedResult == [tag |-> "rejected"]
ListenerHexKey == [tag |-> "key", accountId |-> "111111111111",
                   service |-> "elastic-load-balancing-v2", region |-> "us-east-1",
                   resource |-> ListenerHexId.resource, domain |-> "CUR"]
ListenerDefaultKey == [tag |-> "key", accountId |-> "111111111111",
                       service |-> "elastic-load-balancing-v2", region |-> "us-east-1",
                       resource |-> ListenerDefaultId.resource, domain |-> "CUR"]
ListenerAlbIndexedKey == [ListenerDefaultKey EXCEPT
                           !.resource = ListenerAlbIndexedId.resource]

Uppercase == {"A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
              "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"}
HexId(text) == Len(text) = 16 /\ CharsIn(text, Digits \cup {"a", "b", "c", "d", "e", "f", "A", "B", "C", "D", "E", "F"})
ListenerName(text) ==
  /\ Len(text) \in 1..32
  /\ Slice(text, 1, 1) # "-"
  /\ Slice(text, Len(text), Len(text)) # "-"
  /\ CharsIn(text, Digits \cup Uppercase \cup Lowercase \cup {"-"})

ListenerPathMatches(tail) ==
  LET cuts == Delimiters(tail, {"/"})
  IN IF Len(cuts) # 5 THEN FALSE
     ELSE LET kind == Slice(tail, cuts[1] + 1, cuts[2] - 1)
              rule == Slice(tail, cuts[5] + 1, Len(tail))
          IN /\ Slice(tail, 1, cuts[1] - 1) = "listener-rule"
             /\ kind \in {"app", "net"}
             /\ ListenerName(Slice(tail, cuts[2] + 1, cuts[3] - 1))
             /\ HexId(Slice(tail, cuts[3] + 1, cuts[4] - 1))
             /\ HexId(Slice(tail, cuts[4] + 1, cuts[5] - 1))
             /\ (HexId(rule) \/ <<kind, rule>> \in {<<"app", "1">>, <<"net", "default">>})

ValidListenerRule(inp, arn) ==
  IF Namespace(arn) = "elasticloadbalancing"
  THEN /\ arn.partition = "aws"
       /\ arn.region = inp.region
       /\ arn.accountId = inp.usageAccountId
       /\ ListenerPathMatches(arn.tail)
  ELSE FALSE

ScopedService(inp, arn) ==
  IF UsageServiceMatches(inp, arn)
  THEN CASE inp.service = "s3" -> "s3"
         [] inp.service = "AmazonES" -> "opensearch"
         [] inp.service = "AmazonRDS" -> "rds"
         [] inp.service = "elasticloadbalancing" /\ ValidListenerRule(inp, arn) ->
              "elastic-load-balancing-v2"
         [] OTHER -> ""
  ELSE ""

CanonicalService(inp) == ScopedService(inp, ResourceArn(inp))

Normalize(inp) ==
  IF "resource" \notin DOMAIN inp THEN MissingResult
  ELSE IF BlankText(inp.resource) THEN BlankResult
  ELSE IF OutsidePrintableAscii(inp.resource) THEN RejectedResult
  ELSE LET arn == ResourceArn(inp)
           service == ScopedService(inp, arn)
           nameOK == IF Namespace(arn) = "rds" THEN ValidRdsName(arn.tail) ELSE TRUE
       IN IF service = "" \/ ~nameOK THEN RejectedResult
          ELSE [tag |-> "key", accountId |-> inp.usageAccountId,
                service |-> service, region |-> inp.region,
                resource |-> inp.resource, domain |-> "CUR"]

InputForNormalization(inp) ==
  IF "adapter" \in DOMAIN inp /\ "resource" \in DOMAIN inp
  THEN IF inp.adapter = "CUR2" /\ BlankText(inp.resource) /\ ~OutsidePrintableAscii(inp.resource)
       THEN [field \in DOMAIN inp \ {"resource"} |-> inp[field]]
       ELSE inp
  ELSE inp

NormalizeCall(inp) ==
  IF "adapter" \in DOMAIN inp /\ "resource" \in DOMAIN inp
     /\ inp.adapter = "CUR2" /\ OutsidePrintableAscii(inp.resource)
  THEN RejectedResult
  ELSE Normalize(InputForNormalization(inp))

ExactKey(inp, key) ==
  key = [tag |-> "key", accountId |-> inp.usageAccountId,
         service |-> CanonicalService(inp), region |-> inp.region,
         resource |-> inp.resource, domain |-> "CUR"]

S3OmissionCases == <<[input |-> S3BucketId, result |-> S3BucketKey],
                     [input |-> S3ObjectId, result |-> S3ObjectKey],
                     [input |-> S3MrapId, result |-> S3MrapKey],
                     [input |-> S3MrapMissingOwnerId, result |-> RejectedResult]>>
S3OmissionStart == 22
S3OmissionEnd == S3OmissionStart + Len(S3OmissionCases)

RdsNameCases == <<[input |-> RdsNamelessId, result |-> RejectedResult],
                  [input |-> RdsControlId, result |-> RdsKey],
                  [input |-> RdsMissingDbNameId, result |-> RejectedResult],
                  [input |-> RdsNamedRecoveryId, result |-> RdsNamedRecoveryKey],
                  [input |-> RdsMissingGlobalNameId, result |-> RejectedResult],
                  [input |-> RdsFalseGlobalMatchId, result |-> RejectedResult],
                  [input |-> RdsGlobalClusterId, result |-> RdsGlobalClusterKey],
                  [input |-> RdsExtraGlobalNameId, result |-> RejectedResult],
                  [input |-> RdsGlobalClusterId, result |-> RdsGlobalClusterKey],
                  [input |-> RdsBlankGlobalNameId, result |-> RejectedResult],
                  [input |-> RdsGlobalClusterId, result |-> RdsGlobalClusterKey],
                  [input |-> RdsNamedSnapshotId, result |-> RdsNamedSnapshotKey],
                  [input |-> RdsMissingSnapshotNameId, result |-> RejectedResult],
                  [input |-> RdsNamedSnapshotId, result |-> RdsNamedSnapshotKey],
                  [input |-> RdsExtraSnapshotNameId, result |-> RejectedResult],
                  [input |-> RdsNamedSnapshotId, result |-> RdsNamedSnapshotKey],
                  [input |-> RdsBackupSnapshotId, result |-> RdsBackupSnapshotKey],
                  [input |-> RdsMissingBackupNameId, result |-> RejectedResult],
                  [input |-> RdsBackupSnapshotId, result |-> RdsBackupSnapshotKey],
                  [input |-> RdsTenantSnapshotId, result |-> RdsTenantSnapshotKey],
                  [input |-> RdsMissingTenantNameId, result |-> RejectedResult],
                  [input |-> RdsTenantSnapshotId, result |-> RdsTenantSnapshotKey],
                  [input |-> RdsArnId("arn:aws:rds:us-east-1:123456789012:unlisted:Orders:"),
                   result |-> RejectedResult],
                  [input |-> RdsDefaultOptionGroupId, result |-> RdsDefaultOptionGroupKey],
                  [input |-> RdsMissingEngineId, result |-> RejectedResult],
                  [input |-> RdsDefaultOptionGroupId, result |-> RdsDefaultOptionGroupKey],
                  [input |-> RdsEmptyOptionGroupSegmentId, result |-> RejectedResult],
                  [input |-> RdsDefaultOptionGroupId, result |-> RdsDefaultOptionGroupKey],
                  [input |-> RdsRepeatedDefaultId, result |-> RejectedResult],
                  [input |-> RdsDefaultOptionGroupId, result |-> RdsDefaultOptionGroupKey],
                  [input |-> RdsRepeatedEngineId, result |-> RejectedResult],
                  [input |-> RdsDefaultOptionGroupId, result |-> RdsDefaultOptionGroupKey]>>
RdsNameStart == 14
RdsNameEnd == RdsNameStart + Len(RdsNameCases)
RdsTenantGrammarCases == <<
  [input |-> RdsTenantGrammarId, result |-> RdsTenantGrammarKey],
  [input |-> RdsTenantMissingIdComponentId, result |-> RejectedResult],
  [input |-> RdsTenantMissingSnapshotNameId, result |-> RejectedResult],
  [input |-> RdsTenantExtraComponentId, result |-> RejectedResult],
  [input |-> RdsTenantEmptyIdId, result |-> RejectedResult],
  [input |-> RdsTenantWhitespaceIdId, result |-> RejectedResult],
  [input |-> RdsTenantWrongRegionId, result |-> RejectedResult],
  [input |-> RdsTenantWrongAccountId, result |-> RejectedResult],
  [input |-> RdsTenantMissingRegionId, result |-> RejectedResult],
  [input |-> RdsTenantMissingAccountId, result |-> RejectedResult],
  [input |-> RdsTenantGrammarId, result |-> RdsTenantGrammarKey]>>
RdsTenantGrammarStart == RdsNameEnd
RdsTenantGrammarEnd == RdsTenantGrammarStart + Len(RdsTenantGrammarCases)
S3ExpressCases == <<
  [input |-> S3ExpressAccessPointId, result |-> S3ExpressAccessPointKey],
  [input |-> S3ExpressEmptyAccessPointId, result |-> RejectedResult],
  [input |-> S3ExpressExtraPathId, result |-> RejectedResult],
  [input |-> S3ExpressColonAccessPointId, result |-> RejectedResult],
  [input |-> S3ExpressMissingAccountId, result |-> RejectedResult],
  [input |-> S3ExpressMissingRegionId, result |-> RejectedResult],
  [input |-> S3ExpressWrongRegionId, result |-> RejectedResult],
  [input |-> S3ExpressWrongAccountId, result |-> RejectedResult],
  [input |-> S3ExpressAccessPointId, result |-> S3ExpressAccessPointKey]>>
S3ExpressStart == RdsTenantGrammarEnd
S3ExpressEnd == S3ExpressStart + Len(S3ExpressCases)
S3ExpressDirectoryBucketCases == <<
  [input |-> S3ExpressDirectoryBucketAz10Id, result |-> S3ExpressDirectoryBucketAz10Key],
  [input |-> S3ExpressLocalZoneId, result |-> S3ExpressLocalZoneBucketKey],
  [input |-> S3ExpressWrongZonePrefixId, result |-> RejectedResult],
  [input |-> S3ExpressBadZoneHyphensId, result |-> RejectedResult],
  [input |-> S3ExpressTrailingHyphenId, result |-> RejectedResult],
  [input |-> S3ExpressLeadingHyphenId, result |-> RejectedResult],
  [input |-> S3ExpressBadRegionId, result |-> RejectedResult],
  [input |-> S3ExpressMissingZoneNumberId, result |-> RejectedResult],
  [input |-> S3ExpressZeroZoneNumberId, result |-> RejectedResult],
  [input |-> S3ExpressUppercaseRegionId, result |-> RejectedResult],
  [input |-> S3ExpressExtraRegionSeparatorId, result |-> RejectedResult],
  [input |-> S3ExpressUsWestZoneId, result |-> S3ExpressUsWestZoneBucketKey],
  [input |-> S3ExpressBadBaseHyphensId, result |-> RejectedResult],
  [input |-> S3ExpressDirectoryXnPrefixId, result |-> RejectedResult],
  [input |-> S3ExpressDirectorySthreePrefixId, result |-> RejectedResult],
  [input |-> S3ExpressDirectoryAmznDemoPrefixId, result |-> RejectedResult]>>
S3ExpressPrefixRecoveryCases == <<
  [input |-> S3ExpressAccessPointXnPrefixId, result |-> S3ExpressAccessPointXnPrefixKey],
  [input |-> S3ExpressAccessPointSthreePrefixId, result |-> S3ExpressAccessPointSthreePrefixKey],
  [input |-> S3ExpressAccessPointAmznDemoPrefixId, result |-> S3ExpressAccessPointAmznDemoPrefixKey],
  [input |-> S3ExpressDirectoryPrefixRecoveryId,
   result |-> S3ExpressDirectoryPrefixRecoveryKey]>>
IndependentCases == <<
  [input |-> ListenerAlbIndexedId, result |-> ListenerAlbIndexedKey],
  [input |-> ListenerAlbIndexedMalformedId, result |-> RejectedResult],
  [input |-> S3ExpressDirectoryBucketId, result |-> S3ExpressDirectoryBucketKey],
  [input |-> S3ExpressShortBucketId, result |-> RejectedResult],
  [input |-> S3ExpressBareBucketId, result |-> RejectedResult]>>
  \o S3ExpressDirectoryBucketCases
  \o S3ExpressPrefixRecoveryCases
IndependentStart == S3ExpressEnd
IndependentEnd == IndependentStart + Len(IndependentCases)
MaxCalls == IndependentEnd
MaxAccepted == 40
MaxRejected == 51

AbsenceCases == <<[input |-> Cur2KnownId, result |-> KnownKey],
                  [input |-> MissingId, result |-> MissingResult],
                  [input |-> Cur2KnownId, result |-> KnownKey],
                  [input |-> Cur2BlankId, result |-> MissingResult],
                  [input |-> Cur2KnownId, result |-> KnownKey]>>
AbsenceStart == 3
AbsenceEnd == AbsenceStart + Len(AbsenceCases)

Inputs == {KnownId, CaseId, RegionId, AliasId, AliasNegativeId, BlankId,
           ListenerHexId, ListenerDefaultId, ListenerMalformedId,
           RdsMismatchId, RdsControlId, CloudFormationId, OpaqueRawId,
           MissingPartitionId, S3AccessPointId, S3AccessPointMissingScopeId,
           RdsGlobalClusterId, RegionlessRdsDbId}
          \cup {S3OmissionCases[i].input : i \in DOMAIN S3OmissionCases}
          \cup {RdsNameCases[i].input : i \in DOMAIN RdsNameCases}
          \cup {RdsTenantGrammarCases[i].input : i \in DOMAIN RdsTenantGrammarCases}
          \cup {S3ExpressCases[i].input : i \in DOMAIN S3ExpressCases}
          \cup {IndependentCases[i].input : i \in DOMAIN IndependentCases}
          \cup {AbsenceCases[i].input : i \in DOMAIN AbsenceCases}
Keys == {KnownKey, CaseKey, RegionKey, AliasKey, ListenerHexKey,
         ListenerDefaultKey, RdsKey, OpaqueRawKey, S3AccessPointKey,
         RdsGlobalClusterKey, S3BucketKey, S3ObjectKey, S3MrapKey,
         RdsNamedRecoveryKey, RdsNamedSnapshotKey, RdsBackupSnapshotKey,
         RdsTenantSnapshotKey, RdsDefaultOptionGroupKey, RdsTenantGrammarKey,
         S3ExpressAccessPointKey, S3ExpressDirectoryBucketKey,
         S3ExpressDirectoryBucketAz10Key, S3ExpressDirectoryPrefixRecoveryKey,
         S3ExpressAccessPointXnPrefixKey, S3ExpressAccessPointSthreePrefixKey,
         S3ExpressAccessPointAmznDemoPrefixKey,
         S3ExpressLocalZoneBucketKey, S3ExpressUsWestZoneBucketKey,
         ListenerAlbIndexedKey}
Results == Keys \cup {BlankResult, MissingResult, RejectedResult, UnknownResult, NO_RESULT}
Phases == {"ready", "firstFresh", "firstAccepted", "repeatFresh", "stable",
           "blankFresh", "rejected", "edgeFresh", "edgeAccepted",
           "regionFresh", "regionAccepted", "aliasFresh", "aliasAccepted",
           "aliasNegativeFresh", "aliasRejected", "aliasRecoveryFresh",
           "aliasRecovered", "aliasRepeatFresh", "aliasStable",
           "listenerHexFresh", "listenerHexAccepted", "listenerDefaultFresh",
           "listenerDefaultAccepted", "listenerMalformedFresh",
           "listenerMalformedRejected", "rdsMismatchFresh",
           "rdsMismatchRejected", "rdsControlFresh", "rdsRecovered",
           "cloudFormationFresh", "cloudFormationRejected", "opaqueRawFresh",
           "opaqueRawAccepted", "s3AccessPointFresh", "s3AccessPointAccepted",
           "s3AccessPointMissingScopeFresh", "s3AccessPointMissingScopeRejected",
           "rdsGlobalClusterFresh", "rdsGlobalClusterRecovered",
           "regionlessRdsDbFresh", "regionlessRdsDbRejected",
           "missingPartitionFresh", "missingPartitionRejected",
           "rdsGlobalClusterReplayFresh", "rdsGlobalClusterReplayed", "unknownOutcome",
           "s3OmissionFresh", "s3OmissionAccepted", "s3OmissionRejected",
           "rdsNameFresh", "rdsNameConsumed", "absenceFresh", "absenceConsumed",
           "listenerReplayFresh", "listenerReplayed",
           "rdsTenantGrammarFresh", "rdsTenantGrammarConsumed",
           "s3ExpressFresh", "s3ExpressConsumed", "independentFresh",
           "independentConsumed"}
KnownPhases == {"firstFresh", "firstAccepted", "repeatFresh", "stable"}
BlankPhases == {"blankFresh", "rejected"}
EdgePhases == {"edgeFresh", "edgeAccepted"}
RegionPhases == {"regionFresh", "regionAccepted"}
AliasPhases == {"aliasFresh", "aliasAccepted", "aliasNegativeFresh",
               "aliasRejected", "aliasRecoveryFresh", "aliasRecovered",
               "aliasRepeatFresh", "aliasStable"}
AliasPositivePhases == {"aliasFresh", "aliasAccepted", "aliasRecoveryFresh",
                        "aliasRecovered", "aliasRepeatFresh", "aliasStable"}
ListenerHexPhases == {"listenerHexFresh", "listenerHexAccepted"}
ListenerDefaultPhases == {"listenerDefaultFresh", "listenerDefaultAccepted"}
ListenerMalformedPhases == {"listenerMalformedFresh", "listenerMalformedRejected"}
RdsMismatchPhases == {"rdsMismatchFresh", "rdsMismatchRejected"}
RdsControlPhases == {"rdsControlFresh", "rdsRecovered"}
FreshPhases == {"firstFresh", "repeatFresh", "blankFresh", "edgeFresh",
                "regionFresh", "aliasFresh", "aliasNegativeFresh",
                "aliasRecoveryFresh", "aliasRepeatFresh", "listenerHexFresh",
                 "listenerDefaultFresh", "listenerMalformedFresh",
                 "rdsMismatchFresh", "rdsControlFresh", "cloudFormationFresh",
                 "opaqueRawFresh", "s3AccessPointFresh",
                 "s3AccessPointMissingScopeFresh", "rdsGlobalClusterFresh",
                 "regionlessRdsDbFresh", "missingPartitionFresh",
                 "rdsGlobalClusterReplayFresh", "s3OmissionFresh", "rdsNameFresh",
                  "absenceFresh", "listenerReplayFresh", "rdsTenantGrammarFresh",
                  "s3ExpressFresh", "independentFresh"}
SuccessPhases == {"firstAccepted", "stable", "edgeAccepted", "regionAccepted",
                   "aliasAccepted", "aliasRecovered", "aliasStable",
                    "listenerHexAccepted", "listenerDefaultAccepted", "rdsRecovered",
                    "opaqueRawAccepted", "s3AccessPointAccepted",
                    "rdsGlobalClusterRecovered", "rdsGlobalClusterReplayed", "s3OmissionAccepted",
                    "listenerReplayed"}
MixedResultPhases == {"rdsTenantGrammarConsumed", "s3ExpressConsumed", "independentConsumed"}
CompletePhases == {"firstAccepted", "stable", "rejected", "edgeAccepted",
                   "regionAccepted", "aliasAccepted", "aliasRejected",
                   "aliasRecovered", "aliasStable", "listenerHexAccepted",
                   "listenerDefaultAccepted", "listenerMalformedRejected",
                   "rdsMismatchRejected", "rdsRecovered", "cloudFormationRejected",
                    "opaqueRawAccepted", "s3AccessPointAccepted",
                    "s3AccessPointMissingScopeRejected", "rdsGlobalClusterRecovered",
                    "regionlessRdsDbRejected", "missingPartitionRejected",
                    "rdsGlobalClusterReplayed", "s3OmissionAccepted", "s3OmissionRejected",
                    "rdsNameConsumed", "absenceConsumed", "listenerReplayed",
                    "rdsTenantGrammarConsumed", "s3ExpressConsumed",
                    "independentConsumed"}

Ledger == [reconciliation |-> "CUR", usageAccountId |-> "111111111111",
           payerAccountId |-> "999999999999", unallocated |-> 7,
           commitments |-> 5, netSavings |-> 2, unitCost |-> 3, aiCost |-> 1]
LedgerAlternative == [reconciliation |-> "CUR", usageAccountId |-> "111111111111",
                      payerAccountId |-> "999999999999", unallocated |-> 11,
                      commitments |-> 7, netSavings |-> 4, unitCost |-> 6, aiCost |-> 2]
FinanceLedgers == {Ledger, LedgerAlternative}

Init ==
  /\ phase = "ready"
  /\ raw = NO_INPUT
  /\ fresh = NO_RESULT
  /\ visible = NO_RESULT
  /\ visiblePrice = NO_RESULT
  /\ committed = NO_RESULT
  /\ prior = NO_RESULT
  /\            accepted = 0
  /\ rejected = 0
  /\ calls = 0
  /\ ledger \in FinanceLedgers
  /\ baseline = ledger
  /\ completed = FALSE

Call(fromPhase, toPhase, inp) ==
  /\ phase = fromPhase
  /\ inp.region \in BilledRegions
  /\ phase' = toPhase
  /\ raw' = inp
  /\ fresh' = NormalizeCall(inp)
  /\ visible' = NO_RESULT
  /\ visiblePrice' = NO_RESULT
  /\ calls' = calls + 1
  /\ completed' = FALSE
  /\ UNCHANGED <<committed, prior, accepted, rejected, ledger, baseline>>

Accept(fromPhase, toPhase, key) ==
  /\ phase = fromPhase
  /\ fresh = key
  /\ phase' = toPhase
  /\ visible' = fresh
  /\ visiblePrice' = PriceOf(raw)
  /\ committed' = fresh
  /\ prior' = committed
  /\ accepted' = accepted + 1
  /\ completed' = TRUE
  /\ UNCHANGED <<raw, fresh, rejected, calls, ledger, baseline>>

Reject(fromPhase, toPhase, result) ==
  /\ phase = fromPhase
  /\ fresh = result
  /\ phase' = toPhase
  /\ visible' = fresh
  /\ visiblePrice' = PriceOf(raw)
  /\ rejected' = rejected + 1
  /\ completed' = TRUE
  /\ UNCHANGED <<raw, fresh, committed, prior, accepted, calls, ledger, baseline>>

CallKnownFirst == Call("ready", "firstFresh", KnownId)
ConsumeKnownFirst == Accept("firstFresh", "firstAccepted", KnownKey)
CallKnownRepeat == Call("firstAccepted", "repeatFresh", KnownId)
ConsumeKnownRepeat == Accept("repeatFresh", "stable", KnownKey)
CallBlankImmediate == Call("stable", "blankFresh", BlankId)
ConsumeBlankRejected == Reject("blankFresh", "rejected", BlankResult)

CallAbsence ==
  /\ phase \in {"rejected", "absenceConsumed"}
  /\ calls \in AbsenceStart..(AbsenceEnd - 1)
  /\ Call(phase, "absenceFresh", AbsenceCases[calls - AbsenceStart + 1].input)

ConsumeAbsence ==
  /\ phase = "absenceFresh"
  /\ IF fresh.tag = "key"
     THEN Accept("absenceFresh", "absenceConsumed", fresh)
     ELSE Reject("absenceFresh", "absenceConsumed", MissingResult)
CallCaseBoundary == Call("rejected", "edgeFresh", CaseId)
ConsumeCaseBoundary == Accept("edgeFresh", "edgeAccepted", CaseKey)
CallRegionBoundary == Call("edgeAccepted", "regionFresh", RegionId)
ConsumeRegionBoundary == Accept("regionFresh", "regionAccepted", RegionKey)
CallAlias == Call("regionAccepted", "aliasFresh", AliasId)
ConsumeAlias == Accept("aliasFresh", "aliasAccepted", AliasKey)
CallAliasNegative == Call("aliasAccepted", "aliasNegativeFresh", AliasNegativeId)
ConsumeAliasNegative == Reject("aliasNegativeFresh", "aliasRejected", RejectedResult)
CallAliasRecovery == Call("aliasRejected", "aliasRecoveryFresh", AliasId)
ConsumeAliasRecovery == Accept("aliasRecoveryFresh", "aliasRecovered", AliasKey)
CallAliasRepeat == Call("aliasRecovered", "aliasRepeatFresh", AliasId)
ConsumeAliasRepeat == Accept("aliasRepeatFresh", "aliasStable", AliasKey)
CallListenerHex == Call("aliasStable", "listenerHexFresh", ListenerHexId)
ConsumeListenerHex == Accept("listenerHexFresh", "listenerHexAccepted", ListenerHexKey)
CallListenerDefault == Call("listenerHexAccepted", "listenerDefaultFresh", ListenerDefaultId)
ConsumeListenerDefault == Accept("listenerDefaultFresh", "listenerDefaultAccepted", ListenerDefaultKey)
CallListenerMalformed == Call("listenerDefaultAccepted", "listenerMalformedFresh", ListenerMalformedId)
ConsumeListenerMalformed == Reject("listenerMalformedFresh", "listenerMalformedRejected", RejectedResult)
CallListenerReplay == Call("listenerMalformedRejected", "listenerReplayFresh", ListenerDefaultId)
ConsumeListenerReplay == Accept("listenerReplayFresh", "listenerReplayed", ListenerDefaultKey)
CallRdsMismatch == Call("listenerMalformedRejected", "rdsMismatchFresh", RdsMismatchId)
ConsumeRdsMismatch == Reject("rdsMismatchFresh", "rdsMismatchRejected", RejectedResult)
CallRdsControl == Call("rdsMismatchRejected", "rdsControlFresh", RdsControlId)
ConsumeRdsControl == Accept("rdsControlFresh", "rdsRecovered", RdsKey)
CallCloudFormation == Call("rdsRecovered", "cloudFormationFresh", CloudFormationId)
ConsumeCloudFormation == Reject("cloudFormationFresh", "cloudFormationRejected", RejectedResult)
CallOpaqueRaw == Call("cloudFormationRejected", "opaqueRawFresh", OpaqueRawId)
ConsumeOpaqueRaw == Accept("opaqueRawFresh", "opaqueRawAccepted", OpaqueRawKey)
CallS3AccessPoint == Call("opaqueRawAccepted", "s3AccessPointFresh", S3AccessPointId)
ConsumeS3AccessPoint == Accept("s3AccessPointFresh", "s3AccessPointAccepted", S3AccessPointKey)
CallS3AccessPointMissingScope ==
  Call("s3AccessPointAccepted", "s3AccessPointMissingScopeFresh", S3AccessPointMissingScopeId)
RejectS3AccessPointMissingScope ==
  Reject("s3AccessPointMissingScopeFresh", "s3AccessPointMissingScopeRejected", RejectedResult)
CallRdsGlobalCluster ==
  Call("s3AccessPointMissingScopeRejected", "rdsGlobalClusterFresh", RdsGlobalClusterId)
ConsumeRdsGlobalCluster ==
  Accept("rdsGlobalClusterFresh", "rdsGlobalClusterRecovered", RdsGlobalClusterKey)
CallRegionlessRdsDb ==
  Call("rdsGlobalClusterRecovered", "regionlessRdsDbFresh", RegionlessRdsDbId)
RejectRegionlessRdsDb ==
  Reject("regionlessRdsDbFresh", "regionlessRdsDbRejected", RejectedResult)
CallMissingPartition ==
  Call("regionlessRdsDbRejected", "missingPartitionFresh", MissingPartitionId)
RejectMissingPartition ==
  Reject("missingPartitionFresh", "missingPartitionRejected", RejectedResult)
CallRdsGlobalClusterReplay ==
  Call("missingPartitionRejected", "rdsGlobalClusterReplayFresh", RdsGlobalClusterId)
ConsumeRdsGlobalClusterReplay ==
  Accept("rdsGlobalClusterReplayFresh", "rdsGlobalClusterReplayed", RdsGlobalClusterKey)

CallS3Omission ==
  /\ phase \in {"rdsGlobalClusterReplayed", "s3OmissionAccepted"}
  /\ calls \in S3OmissionStart..(S3OmissionEnd - 1)
  /\ Call(phase, "s3OmissionFresh", S3OmissionCases[calls - S3OmissionStart + 1].input)

ConsumeS3Omission ==
  /\ phase = "s3OmissionFresh"
  /\ LET result == S3OmissionCases[calls - S3OmissionStart].result
     IN IF result = RejectedResult
        THEN Reject("s3OmissionFresh", "s3OmissionRejected", result)
        ELSE Accept("s3OmissionFresh", "s3OmissionAccepted", result)

CallRdsName ==
  /\ phase \in {"rdsRecovered", "rdsNameConsumed"}
  /\ calls \in RdsNameStart..(RdsNameEnd - 1)
  /\ Call(phase, "rdsNameFresh", RdsNameCases[calls - RdsNameStart + 1].input)

ConsumeRdsName ==
  /\ phase = "rdsNameFresh"
  /\ IF fresh.tag = "key"
     THEN Accept("rdsNameFresh", "rdsNameConsumed", fresh)
     ELSE Reject("rdsNameFresh", "rdsNameConsumed", RejectedResult)

CallRdsTenantGrammar ==
  /\ phase \in {"rdsNameConsumed", "rdsTenantGrammarConsumed"}
  /\ calls \in RdsTenantGrammarStart..(RdsTenantGrammarEnd - 1)
  /\ Call(phase, "rdsTenantGrammarFresh",
          RdsTenantGrammarCases[calls - RdsTenantGrammarStart + 1].input)

ConsumeRdsTenantGrammar ==
  /\ phase = "rdsTenantGrammarFresh"
  /\ IF fresh.tag = "key"
     THEN Accept("rdsTenantGrammarFresh", "rdsTenantGrammarConsumed", fresh)
     ELSE Reject("rdsTenantGrammarFresh", "rdsTenantGrammarConsumed", RejectedResult)

CallS3Express ==
  /\ phase \in {"rdsTenantGrammarConsumed", "s3ExpressConsumed"}
  /\ calls \in S3ExpressStart..(S3ExpressEnd - 1)
  /\ Call(phase, "s3ExpressFresh", S3ExpressCases[calls - S3ExpressStart + 1].input)

ConsumeS3Express ==
  /\ phase = "s3ExpressFresh"
  /\ IF fresh.tag = "key"
     THEN Accept("s3ExpressFresh", "s3ExpressConsumed", fresh)
     ELSE Reject("s3ExpressFresh", "s3ExpressConsumed", RejectedResult)
CallIndependentCases ==
  /\ phase \in {"s3ExpressConsumed", "independentConsumed"}
  /\ calls \in IndependentStart..(IndependentEnd - 1)
  /\ Call(phase, "independentFresh",
          IndependentCases[calls - IndependentStart + 1].input)

ConsumeIndependentCases ==
  /\ phase = "independentFresh"
  /\ IF fresh.tag = "key"
     THEN Accept("independentFresh", "independentConsumed", fresh)
     ELSE Reject("independentFresh", "independentConsumed", RejectedResult)

CallUnknownOutcome ==
  /\ phase = "stable"
  /\ phase' = "unknownOutcome"
  /\ raw' = KnownId
  /\ fresh' = UnknownResult
  /\ visible' = UnknownResult
  /\ visiblePrice' = NO_RESULT
  /\ calls' = calls + 1
  /\ completed' = FALSE
  /\ UNCHANGED <<committed, prior, accepted, rejected, ledger, baseline>>

Terminal ==
  /\ phase = "rdsRecovered"
  /\ UNCHANGED vars
TerminalOpaqueRaw ==
  /\ phase = "opaqueRawAccepted"
  /\ UNCHANGED vars

TerminalArnRecovery ==
  /\ phase = "rdsGlobalClusterReplayed"
  /\ UNCHANGED vars

TerminalS3Omission ==
  /\ phase = "s3OmissionRejected"
  /\ UNCHANGED vars

TerminalRdsName ==
  /\ phase = "rdsNameConsumed"
  /\ calls = RdsNameEnd
  /\ UNCHANGED vars
TerminalRdsTenantGrammar ==
  /\ phase = "rdsTenantGrammarConsumed"
  /\ calls = RdsTenantGrammarEnd
  /\ UNCHANGED vars

TerminalS3Express ==
  /\ phase = "s3ExpressConsumed"
  /\ calls = S3ExpressEnd
  /\ UNCHANGED vars
TerminalIndependentCases ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentEnd
  /\ UNCHANGED vars

TerminalAbsence ==
  /\ phase = "absenceConsumed"
  /\ calls = AbsenceEnd
  /\ UNCHANGED vars

TerminalListenerReplay ==
  /\ phase = "listenerReplayed"
  /\ UNCHANGED vars

TerminalUnknown ==
  /\ phase = "unknownOutcome"
  /\ UNCHANGED vars

Next ==
  \/ CallKnownFirst
  \/ ConsumeKnownFirst
  \/ CallKnownRepeat
  \/ ConsumeKnownRepeat
  \/ CallBlankImmediate
  \/ ConsumeBlankRejected
  \/ CallAbsence
  \/ ConsumeAbsence
  \/ CallCaseBoundary
  \/ ConsumeCaseBoundary
  \/ CallRegionBoundary
  \/ ConsumeRegionBoundary
  \/ CallAlias
  \/ ConsumeAlias
  \/ CallAliasNegative
  \/ ConsumeAliasNegative
  \/ CallAliasRecovery
  \/ ConsumeAliasRecovery
  \/ CallAliasRepeat
  \/ ConsumeAliasRepeat
  \/ CallListenerHex
  \/ ConsumeListenerHex
  \/ CallListenerDefault
  \/ ConsumeListenerDefault
  \/ CallListenerMalformed
  \/ ConsumeListenerMalformed
  \/ CallListenerReplay
  \/ ConsumeListenerReplay
  \/ CallRdsMismatch
  \/ ConsumeRdsMismatch
  \/ CallRdsControl
  \/ ConsumeRdsControl
  \/ CallCloudFormation
  \/ ConsumeCloudFormation
  \/ CallOpaqueRaw
  \/ ConsumeOpaqueRaw
  \/ CallS3AccessPoint
  \/ ConsumeS3AccessPoint
  \/ CallS3AccessPointMissingScope
  \/ RejectS3AccessPointMissingScope
  \/ CallRdsGlobalCluster
  \/ ConsumeRdsGlobalCluster
  \/ CallRegionlessRdsDb
  \/ RejectRegionlessRdsDb
  \/ CallMissingPartition
  \/ RejectMissingPartition
  \/ CallRdsGlobalClusterReplay
  \/ ConsumeRdsGlobalClusterReplay
  \/ CallS3Omission
  \/ ConsumeS3Omission
  \/ CallRdsName
  \/ ConsumeRdsName
  \/ CallRdsTenantGrammar
  \/ ConsumeRdsTenantGrammar
  \/ CallS3Express
  \/ ConsumeS3Express
  \/ CallIndependentCases
  \/ ConsumeIndependentCases
  \/ CallUnknownOutcome
  \/ Terminal
  \/ TerminalOpaqueRaw
  \/ TerminalArnRecovery
  \/ TerminalS3Omission
  \/ TerminalRdsName
  \/ TerminalRdsTenantGrammar
  \/ TerminalS3Express
  \/ TerminalIndependentCases
  \/ TerminalAbsence
  \/ TerminalListenerReplay
  \/ TerminalUnknown

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ raw \in Inputs \cup {NO_INPUT}
  /\ fresh \in Results
  /\ visible \in Results
  /\ visiblePrice \in {NO_RESULT, FixturePrice}
  /\ committed \in Keys \cup {NO_RESULT}
  /\ prior \in Keys \cup {NO_RESULT}
  /\ accepted \in 0..MaxAccepted
  /\ rejected \in 0..MaxRejected
  /\ calls \in 0..MaxCalls
  /\ accepted + rejected <= calls
  /\ ledger \in FinanceLedgers
  /\ baseline \in FinanceLedgers
  /\ completed \in BOOLEAN

RetentionOK ==
  /\ (phase = "firstAccepted" => committed = KnownKey /\ prior = NO_RESULT)
  /\ (phase = "repeatFresh" => committed = KnownKey /\ prior = NO_RESULT)
  /\ (phase \in {"stable", "blankFresh", "rejected", "edgeFresh"} =>
       committed = KnownKey /\ prior = KnownKey)
  /\ (phase = "edgeAccepted" => committed = CaseKey /\ prior = KnownKey)
  /\ (phase = "regionFresh" => committed = CaseKey /\ prior = KnownKey)
  /\ (phase = "regionAccepted" => committed = RegionKey /\ prior = CaseKey)
  /\ (phase = "aliasFresh" => committed = RegionKey /\ prior = CaseKey)
  /\ (phase = "aliasAccepted" => committed = AliasKey /\ prior = RegionKey)
  /\ (phase \in {"aliasNegativeFresh", "aliasRejected", "aliasRecoveryFresh"} =>
       committed = AliasKey /\ prior = RegionKey)
  /\ (phase \in {"aliasRecovered", "aliasRepeatFresh", "aliasStable"} =>
       committed = AliasKey /\ prior = AliasKey)
  /\ (phase = "listenerHexFresh" => committed = AliasKey /\ prior = AliasKey)
  /\ (phase = "listenerHexAccepted" => committed = ListenerHexKey /\ prior = AliasKey)
  /\ (phase = "listenerDefaultFresh" => committed = ListenerHexKey /\ prior = AliasKey)
  /\ (phase = "listenerDefaultAccepted" =>
       committed = ListenerDefaultKey /\ prior = ListenerHexKey)
  /\ (phase \in ListenerMalformedPhases =>
       committed = ListenerDefaultKey /\ prior = ListenerHexKey)
  /\ (phase \in {"rdsMismatchFresh", "rdsMismatchRejected", "rdsControlFresh"} =>
       committed = ListenerDefaultKey /\ prior = ListenerHexKey)
  /\ (phase = "rdsRecovered" => committed = RdsKey /\ prior = ListenerDefaultKey)
  /\ (phase \in {"cloudFormationFresh", "cloudFormationRejected", "opaqueRawFresh"} =>
       committed = RdsKey /\ prior = ListenerDefaultKey)
  /\ (phase = "opaqueRawAccepted" => committed = OpaqueRawKey /\ prior = RdsKey)
  /\ (phase = "s3AccessPointFresh" => committed = OpaqueRawKey /\ prior = RdsKey)
  /\ (phase = "s3AccessPointAccepted" => committed = S3AccessPointKey /\ prior = OpaqueRawKey)
  /\ (phase \in {"s3AccessPointMissingScopeFresh", "s3AccessPointMissingScopeRejected",
                 "rdsGlobalClusterFresh"} =>
       committed = S3AccessPointKey /\ prior = OpaqueRawKey)
  /\ (phase = "rdsGlobalClusterRecovered" =>
       committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)
  /\ (phase \in {"regionlessRdsDbFresh", "regionlessRdsDbRejected",
                 "missingPartitionFresh", "missingPartitionRejected"} =>
       committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)
  /\ (phase = "rdsGlobalClusterReplayFresh" =>
       committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)
  /\ (phase = "rdsGlobalClusterReplayed" =>
       committed = RdsGlobalClusterKey /\ prior = RdsGlobalClusterKey)
  /\ (phase = "unknownOutcome" => committed = KnownKey /\ prior = KnownKey)

RejectionOK ==
  /\ (phase = "blankFresh" =>
       /\ raw = BlankId
       /\ fresh = BlankResult
       /\ visible = NO_RESULT
       /\ committed = KnownKey
       /\ prior = KnownKey
       /\ accepted = 2
       /\ rejected = 0
       /\ calls = 3)
  /\ (phase = "rejected" =>
       /\ raw = BlankId
       /\ fresh = BlankResult
       /\ visible = BlankResult
       /\ visiblePrice = FixturePrice
       /\ committed = KnownKey
       /\ prior = KnownKey
       /\ accepted = 2
       /\ rejected = 1
       /\ calls = 3)

NoStaleOK ==
  /\ (visible = NO_RESULT \/ visible = fresh)
  /\ (phase \in FreshPhases => visible = NO_RESULT)
  /\ (phase \in BlankPhases => fresh = BlankResult)
  /\ (phase = "rdsMismatchFresh" => fresh = RejectedResult)
  /\ (phase = "rdsMismatchRejected" => visible = RejectedResult)
  /\ (phase = "cloudFormationFresh" => fresh = RejectedResult /\ visible = NO_RESULT)
  /\ (phase = "cloudFormationRejected" => visible = RejectedResult)
  /\ (phase = "s3AccessPointMissingScopeFresh" =>
       fresh = RejectedResult /\ visible = NO_RESULT)
  /\ (phase = "s3AccessPointMissingScopeRejected" => visible = RejectedResult)
  /\ (phase = "regionlessRdsDbFresh" => fresh = RejectedResult /\ visible = NO_RESULT)
  /\ (phase = "regionlessRdsDbRejected" => visible = RejectedResult)
  /\ (phase = "missingPartitionFresh" => fresh = RejectedResult /\ visible = NO_RESULT)
  /\ (phase = "missingPartitionRejected" => visible = RejectedResult)
  /\ (phase = "rdsGlobalClusterReplayFresh" =>
       fresh = RdsGlobalClusterKey /\ visible = NO_RESULT)
  /\ (phase = "rdsGlobalClusterReplayed" => visible = RdsGlobalClusterKey)

BoundsOK ==
  /\ calls <= MaxCalls
  /\ accepted <= MaxAccepted
  /\ rejected <= MaxRejected
  /\ accepted + rejected <= calls
  /\ (phase = "blankFresh" => visible = NO_RESULT /\ committed = KnownKey)
  /\ (phase = "rejected" => visible = BlankResult /\ committed = KnownKey)
  /\ (phase = "aliasNegativeFresh" => visible = NO_RESULT /\ committed = AliasKey)
  /\ (phase = "aliasRejected" => visible = RejectedResult /\ committed = AliasKey)
  /\ (phase = "aliasRecoveryFresh" => visible = NO_RESULT /\ committed = AliasKey)
  /\ (phase = "aliasRecovered" => visible = AliasKey /\ committed = AliasKey)
  /\ (phase = "aliasRepeatFresh" => visible = NO_RESULT /\ committed = AliasKey)
  /\ (phase = "aliasStable" => visible = AliasKey /\ committed = AliasKey)
  /\ (phase = "listenerHexFresh" => visible = NO_RESULT /\ committed = AliasKey)
  /\ (phase = "listenerHexAccepted" => visible = ListenerHexKey)
  /\ (phase = "listenerDefaultFresh" => visible = NO_RESULT /\ committed = ListenerHexKey)
  /\ (phase = "listenerDefaultAccepted" => visible = ListenerDefaultKey)
  /\ (phase = "listenerMalformedFresh" => visible = NO_RESULT /\ committed = ListenerDefaultKey)
  /\ (phase = "listenerMalformedRejected" => visible = RejectedResult /\ committed = ListenerDefaultKey)
  /\ (phase = "rdsMismatchFresh" => visible = NO_RESULT /\ committed = ListenerDefaultKey)
  /\ (phase = "rdsMismatchRejected" => visible = RejectedResult /\ committed = ListenerDefaultKey)
  /\ (phase = "rdsControlFresh" => visible = NO_RESULT /\ committed = ListenerDefaultKey)
  /\ (phase = "rdsRecovered" => visible = RdsKey /\ committed = RdsKey)
  /\ (phase = "cloudFormationFresh" =>
       calls = 15 /\ accepted = 10 /\ rejected = 4 /\ fresh = RejectedResult)
  /\ (phase = "cloudFormationRejected" =>
       calls = 15 /\ accepted = 10 /\ rejected = 5 /\ visible = RejectedResult)
  /\ (phase = "opaqueRawFresh" =>
       calls = 16 /\ accepted = 10 /\ rejected = 5 /\ visible = NO_RESULT)
  /\ (phase = "opaqueRawAccepted" =>
       calls = 16 /\ accepted = 11 /\ rejected = 5 /\ visible = OpaqueRawKey)
  /\ (phase = "s3AccessPointFresh" =>
       calls = 17 /\ accepted = 11 /\ rejected = 5 /\ visible = NO_RESULT /\ fresh = S3AccessPointKey)
  /\ (phase = "s3AccessPointAccepted" =>
       calls = 17 /\ accepted = 12 /\ rejected = 5 /\ visible = S3AccessPointKey)
  /\ (phase = "s3AccessPointMissingScopeFresh" =>
       calls = 18 /\ accepted = 12 /\ rejected = 5 /\ visible = NO_RESULT /\ fresh = RejectedResult)
  /\ (phase = "s3AccessPointMissingScopeRejected" =>
       calls = 18 /\ accepted = 12 /\ rejected = 6 /\ visible = RejectedResult)
  /\ (phase = "rdsGlobalClusterFresh" =>
       calls = 19 /\ accepted = 12 /\ rejected = 6 /\ visible = NO_RESULT /\ fresh = RdsGlobalClusterKey)
  /\ (phase = "rdsGlobalClusterRecovered" =>
       calls = 19 /\ accepted = 13 /\ rejected = 6 /\ visible = RdsGlobalClusterKey)
  /\ (phase = "regionlessRdsDbFresh" =>
       calls = 20 /\ accepted = 13 /\ rejected = 6 /\ visible = NO_RESULT /\ fresh = RejectedResult)
  /\ (phase = "regionlessRdsDbRejected" =>
       calls = 20 /\ accepted = 13 /\ rejected = 7 /\ visible = RejectedResult)
  /\ (phase = "missingPartitionFresh" =>
       calls = 21 /\ accepted = 13 /\ rejected = 7 /\ visible = NO_RESULT /\ fresh = RejectedResult)
  /\ (phase = "missingPartitionRejected" =>
       calls = 21 /\ accepted = 13 /\ rejected = 8 /\ visible = RejectedResult)
  /\ (phase = "rdsGlobalClusterReplayFresh" =>
       calls = 22 /\ accepted = 13 /\ rejected = 8 /\ visible = NO_RESULT /\ fresh = RdsGlobalClusterKey)
  /\ (phase = "rdsGlobalClusterReplayed" =>
       calls = 22 /\ accepted = 14 /\ rejected = 8 /\ visible = RdsGlobalClusterKey)
  /\ (phase = "rejected" => calls = 3 /\ accepted = 2 /\ rejected = 1)
  /\ (phase = "edgeAccepted" => calls = 4 /\ accepted = 3 /\ rejected = 1)
  /\ (phase = "regionFresh" => calls = 5 /\ accepted = 3 /\ rejected = 1)
  /\ (phase = "regionAccepted" => calls = 5 /\ accepted = 4 /\ rejected = 1)
  /\ (phase = "aliasFresh" => calls = 6 /\ accepted = 4 /\ rejected = 1)
  /\ (phase = "aliasAccepted" => calls = 6 /\ accepted = 5 /\ rejected = 1)
  /\ (phase = "aliasNegativeFresh" => calls = 7 /\ accepted = 5 /\ rejected = 1)
  /\ (phase = "aliasRejected" => calls = 7 /\ accepted = 5 /\ rejected = 2)
  /\ (phase = "aliasRecoveryFresh" => calls = 8 /\ accepted = 5 /\ rejected = 2)
  /\ (phase = "aliasRecovered" => calls = 8 /\ accepted = 6 /\ rejected = 2)
  /\ (phase = "aliasRepeatFresh" => calls = 9 /\ accepted = 6 /\ rejected = 2)
  /\ (phase = "aliasStable" => calls = 9 /\ accepted = 7 /\ rejected = 2)
  /\ (phase = "listenerHexFresh" => calls = 10 /\ accepted = 7 /\ rejected = 2)
  /\ (phase = "listenerHexAccepted" => calls = 10 /\ accepted = 8 /\ rejected = 2)
  /\ (phase = "listenerDefaultFresh" => calls = 11 /\ accepted = 8 /\ rejected = 2)
  /\ (phase = "listenerDefaultAccepted" => calls = 11 /\ accepted = 9 /\ rejected = 2)
  /\ (phase = "listenerMalformedFresh" => calls = 12 /\ accepted = 9 /\ rejected = 2)
  /\ (phase = "listenerMalformedRejected" => calls = 12 /\ accepted = 9 /\ rejected = 3)
  /\ (phase = "rdsMismatchFresh" => calls = 13 /\ accepted = 9 /\ rejected = 3)
  /\ (phase = "rdsMismatchRejected" => calls = 13 /\ accepted = 9 /\ rejected = 4)
  /\ (phase = "rdsControlFresh" => calls = 14 /\ accepted = 9 /\ rejected = 4)
  /\ (phase = "rdsRecovered" => calls = 14 /\ accepted = 10 /\ rejected = 4)
  /\ (phase = "unknownOutcome" => calls = 3 /\ accepted = 2 /\ rejected = 0)

BilledRegionOK ==
  /\ \A inp \in Inputs : inp.region \in BilledRegions
  /\ \A result \in {fresh, visible, committed, prior} :
       IF result.tag = "key" THEN result.region \in BilledRegions ELSE TRUE

OriginOK ==
  /\ (IF fresh.tag = "key"
      THEN /\ raw /= NO_INPUT
           /\ fresh.accountId = raw.usageAccountId
           /\ fresh.service = CanonicalService(raw)
           /\ fresh.region = raw.region
           /\ fresh.resource = raw.resource
           /\ fresh.domain = "CUR"
      ELSE TRUE)
  /\ (IF visible.tag = "key"
      THEN /\ raw /= NO_INPUT
           /\ visible = fresh
           /\ visible.accountId = raw.usageAccountId
           /\ visible.service = CanonicalService(raw)
           /\ visible.region = raw.region
           /\ visible.resource = raw.resource
           /\ visible.domain = "CUR"
      ELSE TRUE)

IdentityOracleOK ==
  /\ KnownKey = [tag |-> "key", accountId |-> "111111111111",
                 service |-> "s3", region |-> "us-east-1",
                 resource |-> "bucket/Orders", domain |-> "CUR"]
  /\ CaseKey = [tag |-> "key", accountId |-> "111111111111",
                service |-> "s3", region |-> "us-east-1",
                resource |-> "bucket/orders", domain |-> "CUR"]
  /\ RegionKey = [tag |-> "key", accountId |-> "111111111111",
                  service |-> "s3", region |-> "us-west-2",
                  resource |-> "bucket/Orders", domain |-> "CUR"]
  /\ RdsKey = [tag |-> "key", accountId |-> "123456789012",
               service |-> "rds", region |-> "us-east-1",
               resource |-> "arn:aws:rds:us-east-1:123456789012:db:ProdDB",
               domain |-> "CUR"]
  /\ KnownKey.accountId = KnownId.usageAccountId
  /\ KnownKey.accountId /= KnownId.payerAccountId
  /\ CaseKey.accountId = CaseId.usageAccountId
  /\ CaseKey.accountId /= CaseId.payerAccountId
  /\ RegionKey.accountId = RegionId.usageAccountId
  /\ RegionKey.accountId /= RegionId.payerAccountId
  /\ (phase \in KnownPhases => raw = KnownId /\ fresh = KnownKey)
  /\ (phase \in BlankPhases => raw = BlankId /\ fresh = BlankResult)
  /\ (phase \in EdgePhases => raw = CaseId /\ fresh = CaseKey)
  /\ (phase \in RegionPhases => raw = RegionId /\ fresh = RegionKey)
  /\ (phase = "aliasFresh" \/ phase = "aliasAccepted" \/
      phase = "aliasRecoveryFresh" \/ phase = "aliasRecovered" \/
      phase = "aliasRepeatFresh" \/ phase = "aliasStable" =>
       raw = AliasId /\ fresh = AliasKey)
  /\ (phase = "aliasNegativeFresh" \/ phase = "aliasRejected" =>
       raw = AliasNegativeId /\ fresh = RejectedResult)
  /\ (phase \in ListenerHexPhases => raw = ListenerHexId /\ fresh = ListenerHexKey)
  /\ (phase \in ListenerDefaultPhases => raw = ListenerDefaultId /\ fresh = ListenerDefaultKey)
  /\ (phase \in ListenerMalformedPhases => raw = ListenerMalformedId /\ fresh = RejectedResult)
  /\ (phase \in RdsMismatchPhases => raw = RdsMismatchId /\ fresh = RejectedResult)
  /\ (phase \in RdsControlPhases => raw = RdsControlId /\ fresh = RdsKey)
  /\ (phase = "unknownOutcome" => raw = KnownId /\ fresh = UnknownResult)

ExactKeyOK ==
  /\ (phase \in KnownPhases => ExactKey(raw, fresh))
  /\ (phase \in EdgePhases => ExactKey(raw, fresh))
  /\ (phase \in RegionPhases => ExactKey(raw, fresh))
  /\ (phase \in AliasPositivePhases => ExactKey(raw, fresh))
  /\ (phase \in ListenerHexPhases => ExactKey(raw, fresh))
  /\ (phase \in ListenerDefaultPhases => ExactKey(raw, fresh))
  /\ (phase \in RdsControlPhases => ExactKey(raw, fresh))
  /\ (phase = "opaqueRawAccepted" => ExactKey(raw, fresh))
  /\ (phase = "s3AccessPointFresh" \/ phase = "s3AccessPointAccepted" =>
       ExactKey(raw, fresh))
  /\ (phase = "rdsGlobalClusterFresh" \/ phase = "rdsGlobalClusterRecovered" \/
      phase = "rdsGlobalClusterReplayFresh" \/ phase = "rdsGlobalClusterReplayed" =>
       ExactKey(raw, fresh))
  /\ (phase \in {"rdsTenantGrammarFresh", "rdsTenantGrammarConsumed",
                  "s3ExpressFresh", "s3ExpressConsumed"} /\ fresh.tag = "key"
       => ExactKey(raw, fresh))

AliasHandlingOK ==
  /\ (phase \in AliasPositivePhases =>
       /\ raw = AliasId
       /\ fresh = AliasKey
       /\ fresh.accountId = AliasId.usageAccountId
       /\ fresh.accountId /= AliasId.payerAccountId
       /\ fresh.service = "opensearch"
       /\ fresh.service # AliasId.service
       /\ fresh.region = AliasId.region
       /\ fresh.resource = AliasId.resource
       /\ fresh.domain = "CUR")
  /\ (phase = "aliasAccepted" => visible = AliasKey /\ committed = AliasKey)
  /\ (phase = "aliasRejected" =>
       raw = AliasNegativeId /\ fresh = RejectedResult /\ visible = RejectedResult /\ committed = AliasKey)
  /\ (phase = "aliasRecovered" => raw = AliasId /\ visible = AliasKey /\ committed = AliasKey)
  /\ (phase = "aliasStable" => raw = AliasId /\ visible = AliasKey /\ committed = AliasKey)

ListenerRuleOK ==
  /\ Normalize([ListenerHexId EXCEPT !.usageAccountId = ListenerHexId.payerAccountId])
       = RejectedResult
  /\ Normalize([ListenerHexId EXCEPT !.region = RegionId.region]) = RejectedResult
  /\ \A text \in {ListenerMalformedId.resource,
          "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/Default",
          "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/default/",
          "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/aabbccdd1122334g",
          "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/default"} :
       Normalize([ListenerDefaultId EXCEPT !.resource = text]) = RejectedResult
  /\ \A text \in {
          "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/0123456789aBcDeF",
          "arn:aws:elasticloadbalancing:us-east-1:111111111111:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/1"} :
       Normalize([ListenerDefaultId EXCEPT !.resource = text]) = [ListenerDefaultKey EXCEPT !.resource = text]
  /\ (phase = "listenerHexAccepted" => visible = ListenerHexKey /\ visiblePrice = FixturePrice)
  /\ (phase = "listenerDefaultAccepted" => visible = ListenerDefaultKey /\ visiblePrice = FixturePrice)
  /\ (phase = "listenerMalformedRejected" => visible = RejectedResult /\ visiblePrice = FixturePrice)
  /\ (phase \in {"listenerReplayFresh", "listenerReplayed"} =>
       /\ raw = ListenerDefaultId
       /\ fresh = ListenerDefaultKey
       /\ committed = ListenerDefaultKey
       /\ calls = 13
       /\ rejected = 3
       /\ (IF phase = "listenerReplayed"
           THEN visible = ListenerDefaultKey /\ prior = ListenerDefaultKey /\ accepted = 10
           ELSE visible = NO_RESULT /\ prior = ListenerHexKey /\ accepted = 9))

CloudFormationAndOpaqueRawOK ==
  /\ CloudFormationId.service = "AmazonRDS"
  /\ CloudFormationId.usageAccountId = "111111111111"
  /\ CloudFormationId.region = "us-east-1"
  /\ CloudFormationId.resource =
       "arn:aws:cloudformation:us-east-1:111111111111:stack/worker/first"
  /\ ResourceArnService(CloudFormationId) = "cloudformation"
  /\ ~ArnUsageServiceMatches(CloudFormationId)
  /\ CanonicalService(CloudFormationId) = ""
  /\ Normalize(CloudFormationId) = RejectedResult
  /\ OpaqueRawId.service = "s3"
  /\ OpaqueRawId.resource = "opaque:raw/Orders"
  /\ ResourceArnService(OpaqueRawId) = ""
  /\ CanonicalService(OpaqueRawId) = "s3"
  /\ Normalize(OpaqueRawId) = OpaqueRawKey
  /\ (phase \in {"cloudFormationFresh", "cloudFormationRejected"} =>
       raw = CloudFormationId /\ fresh = RejectedResult)
  /\ (phase = "cloudFormationRejected" =>
       /\ visible = RejectedResult
       /\ committed = RdsKey
       /\ prior = ListenerDefaultKey
       /\ accepted = 10
       /\ rejected = 5
       /\ calls = 15
       /\ ledger = baseline)
  /\ (phase \in {"opaqueRawFresh", "opaqueRawAccepted"} =>
       raw = OpaqueRawId /\ fresh = OpaqueRawKey)
  /\ (phase = "opaqueRawAccepted" =>
       /\ visible = OpaqueRawKey
       /\ committed = OpaqueRawKey
       /\ prior = RdsKey
       /\ accepted = 11
       /\ rejected = 5
       /\ calls = 16
       /\ ledger = baseline)

RdsScopeOK ==
  /\ RdsArn = "arn:aws:rds:us-east-1:123456789012:db:ProdDB"
  /\ RdsGlobalClusterArn = "arn:aws:rds::123456789012:global-cluster:orders"
  /\ RdsMismatchId.service = "AmazonES"
  /\ RdsMismatchId.usageAccountId = "123456789012"
  /\ RdsMismatchId.resource = RdsArn
  /\ ResourceArnService(RdsMismatchId) = "rds"
  /\ ~ArnUsageServiceMatches(RdsMismatchId)
  /\ CanonicalService(RdsMismatchId) = ""
  /\ Normalize(RdsMismatchId) = RejectedResult
  /\ RdsControlId.service = "AmazonRDS"
  /\ RdsControlId.usageAccountId = "123456789012"
  /\ RdsControlId.resource = RdsArn
  /\ RdsArnScopeMatches(RdsControlId)
  /\ ArnUsageServiceMatches(RdsControlId)
  /\ CanonicalService(RdsControlId) = "rds"
  /\ Normalize(RdsControlId) = RdsKey
  /\ (phase \in RdsMismatchPhases => raw = RdsMismatchId /\ fresh = RejectedResult)
  /\ (phase \in RdsControlPhases => raw = RdsControlId /\ fresh = RdsKey)
  /\ (phase = "rdsMismatchRejected" => visible = RejectedResult /\ committed = ListenerDefaultKey)
  /\ (phase = "rdsRecovered" => visible = RdsKey /\ committed = RdsKey /\ prior = ListenerDefaultKey)
  /\ RdsArnScopeMatches(RdsGlobalClusterId)
  /\ Normalize(RdsGlobalClusterId) = RdsGlobalClusterKey
  /\ Normalize([RdsGlobalClusterId EXCEPT !.usageAccountId = RdsGlobalClusterId.payerAccountId])
       = RejectedResult
  /\ Normalize([RdsGlobalClusterId EXCEPT
                 !.resource = "arn:aws-cn:rds::123456789012:global-cluster:orders"]) = RejectedResult
  /\ RegionlessRdsDbId.region = RdsGlobalClusterId.region
  /\ ResourceArn(RegionlessRdsDbId).region = ResourceArn(RdsGlobalClusterId).region
  /\ ResourceArn(RegionlessRdsDbId).accountId = ResourceArn(RdsGlobalClusterId).accountId
  /\ ~RdsArnScopeMatches(RegionlessRdsDbId)
  /\ Normalize(RegionlessRdsDbId) = RejectedResult

FirstAcceptanceOK ==
  /\ (phase = "firstAccepted" =>
       /\ raw = KnownId
       /\ fresh = KnownKey
       /\ visible = KnownKey
       /\ committed = KnownKey
       /\ accepted = 1
       /\ rejected = 0
       /\ calls = 1
       /\ completed = TRUE)

AwsArnScopeExceptionsOK ==
  /\ S3ArnScopeMatches(S3AccessPointId)
  /\ ArnUsageServiceMatches(S3AccessPointId)
  /\ CanonicalService(S3AccessPointId) = "s3"
  /\ Normalize(S3AccessPointId) = S3AccessPointKey
  /\ ResourceArn(S3AccessPointMissingScopeId).region = ""
  /\ ResourceArn(S3AccessPointMissingScopeId).accountId = ""
  /\ ~S3ArnScopeMatches(S3AccessPointMissingScopeId)
  /\ ~ArnUsageServiceMatches(S3AccessPointMissingScopeId)
  /\ Normalize(S3AccessPointMissingScopeId) = RejectedResult
  /\ (phase \in {"s3AccessPointFresh", "s3AccessPointAccepted"} =>
       raw = S3AccessPointId /\ fresh = S3AccessPointKey)
  /\ (phase = "s3AccessPointAccepted" =>
       visible = S3AccessPointKey /\ committed = S3AccessPointKey)
  /\ (phase \in {"s3AccessPointMissingScopeFresh", "s3AccessPointMissingScopeRejected"} =>
       raw = S3AccessPointMissingScopeId /\ fresh = RejectedResult)
  /\ (phase = "s3AccessPointMissingScopeRejected" =>
       visible = RejectedResult /\ committed = S3AccessPointKey /\ prior = OpaqueRawKey)
  /\ RdsGlobalClusterKey.region = RdsGlobalClusterId.region
  /\ ResourceArn(RdsGlobalClusterId).region = ""
  /\ ResourceArn(RdsGlobalClusterId).accountId = RdsGlobalClusterId.usageAccountId
  /\ RdsArnScopeMatches(RdsGlobalClusterId)
  /\ Normalize(RdsGlobalClusterId) = RdsGlobalClusterKey
  /\ (phase \in {"rdsGlobalClusterFresh", "rdsGlobalClusterRecovered",
                 "rdsGlobalClusterReplayFresh", "rdsGlobalClusterReplayed"} =>
       raw = RdsGlobalClusterId /\ fresh = RdsGlobalClusterKey)
  /\ (phase = "missingPartitionFresh" =>
       raw = MissingPartitionId /\ fresh = RejectedResult)
  /\ (phase = "missingPartitionRejected" =>
       raw = MissingPartitionId /\ fresh = RejectedResult)
  /\ (phase = "rdsGlobalClusterRecovered" =>
       visible = RdsGlobalClusterKey /\ committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)
  /\ (phase = "rdsGlobalClusterReplayFresh" =>
       visible = NO_RESULT /\ committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)
  /\ (phase = "rdsGlobalClusterReplayed" =>
       visible = RdsGlobalClusterKey /\ committed = RdsGlobalClusterKey /\ prior = RdsGlobalClusterKey)
  /\ (phase \in {"regionlessRdsDbFresh", "regionlessRdsDbRejected"} =>
       raw = RegionlessRdsDbId /\ fresh = RejectedResult)
  /\ (phase = "regionlessRdsDbRejected" =>
       visible = RejectedResult /\ committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)

S3OmissionOK ==
  /\ Normalize(S3ArnId("arn:aws:s3:us-east-1::accesspoint/example", "accesspoint")) = RejectedResult
  /\ Normalize(S3ArnId("arn:aws:s3::111111111111:accesspoint/example", "accesspoint")) = RejectedResult
  /\ \A i \in DOMAIN S3OmissionCases :
       LET fixture == S3OmissionCases[i]
       IN /\ ResourceArn(fixture.input).region = ""
          /\ Normalize(fixture.input) = fixture.result
  /\ (phase \in {"s3OmissionFresh", "s3OmissionAccepted", "s3OmissionRejected"} =>
       /\ calls \in (S3OmissionStart + 1)..S3OmissionEnd
       /\ LET i == calls - S3OmissionStart
              fixture == S3OmissionCases[i]
              latest == IF phase = "s3OmissionAccepted" THEN i ELSE i - 1
          IN /\ raw = fixture.input
             /\ fresh = fixture.result
             /\ committed = IF latest = 0 THEN RdsGlobalClusterKey ELSE S3OmissionCases[latest].result
             /\ prior = IF latest <= 1 THEN RdsGlobalClusterKey ELSE S3OmissionCases[latest - 1].result
             /\ accepted = 14 + latest
             /\ (IF phase = "s3OmissionRejected"
                 THEN /\ calls = S3OmissionEnd
                      /\ visible = RejectedResult
                      /\ rejected = 9
                 ELSE rejected = 8))

MissingPartitionArnOK ==
  /\ MissingPartitionId.resource = "arn::cloudformation:us-east-1:111111111111:stack/worker/first"
  /\ ResourceArn(MissingPartitionId).partition = ""
  /\ HasMissingPartitionArn(MissingPartitionId)
  /\ ResourceArnService(MissingPartitionId) = "cloudformation"
  /\ ~ArnUsageServiceMatches(MissingPartitionId)
  /\ CanonicalService(MissingPartitionId) = ""
  /\ Normalize(MissingPartitionId) = RejectedResult
  /\ (phase \in {"missingPartitionFresh", "missingPartitionRejected"} =>
       raw = MissingPartitionId /\ fresh = RejectedResult)
  /\ (phase = "missingPartitionRejected" =>
       visible = RejectedResult /\ committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey)
  /\ (phase = "missingPartitionFresh" =>
       committed = RdsGlobalClusterKey /\ prior = S3AccessPointKey /\ visible = NO_RESULT)

CanonicalSuccessOK ==
  /\ (phase \in MixedResultPhases /\ NormalizeCall(raw) = RejectedResult =>
       /\ fresh = RejectedResult
       /\ visible = RejectedResult
       /\ completed)
  /\ (phase \in SuccessPhases \/ (phase \in MixedResultPhases /\ NormalizeCall(raw).tag = "key") =>
       /\ fresh = Normalize(raw)
       /\ fresh.tag = "key"
       /\ fresh.service = CanonicalService(raw)
       /\ fresh.region = raw.region
       /\ visible = fresh
       /\ visible.service = CanonicalService(raw)
       /\ visible.region = raw.region
       /\ committed = fresh
       /\ completed = TRUE)
  /\ (phase = "stable" => visible = KnownKey)

BoundaryPreserved ==
  /\ (phase \in EdgePhases =>
       /\ raw = CaseId
       /\ fresh = CaseKey
       /\ fresh.accountId = CaseId.usageAccountId
       /\ fresh.accountId /= CaseId.payerAccountId
       /\ fresh.resource = CaseId.resource
       /\ fresh.resource /= KnownKey.resource)
  /\ (phase = "edgeAccepted" => visible = CaseKey)

RegionPreserved ==
  /\ (phase \in RegionPhases =>
       /\ raw = RegionId
       /\ fresh = RegionKey
       /\ fresh.region = RegionId.region
       /\ fresh.region # KnownKey.region)
  /\ (phase = "regionAccepted" => visible = RegionKey)

CompletionOK ==
  /\ (phase \in CompletePhases => completed = TRUE)
  /\ (phase \in FreshPhases => completed = FALSE)
  /\ (phase = "ready" => completed = FALSE)
  /\ (phase = "unknownOutcome" => completed = FALSE)

UnknownOutcomeOK ==
  /\ (phase = "unknownOutcome" =>
       /\ raw = KnownId
       /\ fresh = UnknownResult
       /\ visible = UnknownResult
       /\ committed = KnownKey
       /\ prior = KnownKey
       /\ accepted = 2
       /\ rejected = 0
       /\ calls = 3
       /\ ledger = baseline
       /\ completed = FALSE)

PricedLedgerImmutable == ledger = baseline

PriceVisibilityOK ==
  visiblePrice = IF phase \in CompletePhases THEN PriceOf(raw) ELSE NO_RESULT

RdsNamedArnPolicyOK ==
  /\ \A i \in DOMAIN RdsNameCases :
       LET fixture == RdsNameCases[i] IN NormalizeCall(fixture.input) = fixture.result
  /\ \A text \in {"arn:aws:rds:us-east-1:123456789012:db",
                  "arn:aws:rds:us-east-1:123456789012:db/ProdDB",
                  "arn:aws:rds:us-east-1:123456789012:db: ",
                  "arn:aws:rds:us-east-1:123456789012:db:ProdDB:extra",
                  "arn:aws:rds:us-east-1:123456789012:cluster:Orders/extra",
                  "arn:aws:rds:us-east-1:123456789012:snapshot:rds: ",
                  "arn:aws:rds:us-east-1:123456789012:cluster-snapshot:rds::later",
                  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database::tdb-Orders",
                  "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:final-snap-test:tdb-Orders:extra",
                  "arn:aws:rds:us-east-1:123456789012:og:Default:oracle-ee-19",
                  "arn:aws:rds:us-east-1:123456789012:og:default: ",
                  "arn:aws:rds:us-east-1:123456789012:og:default:oracle-ee-19/extra"} :
       LET inp == [RdsControlId EXCEPT !.resource = text]
       IN ArnUsageServiceMatches(inp) /\ Normalize(inp) = RejectedResult
  /\ \A text \in {"arn:aws:rds:us-east-1:123456789012:snapshot:rds",
                  "arn:aws:rds:us-east-1:123456789012:snapshot:Orders",
                  "arn:aws:rds:us-east-1:123456789012:cluster-snapshot:rds:Orders",
                  "arn:aws:rds:us-east-1:123456789012:cluster-snapshot:awsbackup:job-Orders",
                  "arn:aws:rds:us-east-1:123456789012:og:Orders",
                  "arn:aws:rds:us-east-1:123456789012:unlisted:Orders"} :
       Normalize([RdsControlId EXCEPT !.resource = text]) = RdsArnKey(text)
  /\ Normalize([RdsGlobalClusterId EXCEPT !.resource = RegionlessRdsDbArn]) = RejectedResult
  /\ RdsFalseGlobalMatchId.region = "global"
  /\ ResourceArn(RdsFalseGlobalMatchId).region = RdsFalseGlobalMatchId.region
  /\ ResourceArn(RdsFalseGlobalMatchId).accountId = RdsFalseGlobalMatchId.usageAccountId
  /\ ~RdsArnScopeMatches(RdsFalseGlobalMatchId)
  /\ Normalize([RdsGlobalClusterId EXCEPT !.region = "global"]) =
       [RdsGlobalClusterKey EXCEPT !.region = "global"]
  /\ RdsNamedRecoveryKey # RdsKey

ResourceAbsenceOK ==
  /\ Normalize(MissingId) = MissingResult
  /\ Normalize(BlankId) = BlankResult
  /\ Normalize(Cur2BlankId) = BlankResult
  /\ InputForNormalization(Cur2BlankId) = MissingId
  /\ InputForNormalization(Cur2KnownId) = Cur2KnownId
  /\ NormalizeCall(Cur2BlankId) = MissingResult
  /\ Normalize(Cur2TabId) = BlankResult
  /\ NormalizeCall(Cur2TabId) = RejectedResult
  /\ NormalizeCall(Cur2Id(" \t")) = RejectedResult
  /\ NormalizeCall([Cur2BlankId EXCEPT !.resource = ""]) = MissingResult
  /\ (phase \in {"absenceFresh", "absenceConsumed"} =>
       /\ calls \in (AbsenceStart + 1)..AbsenceEnd
       /\ LET i == calls - AbsenceStart
              step == AbsenceCases[i]
              consumed == phase = "absenceConsumed"
              through == IF consumed THEN i ELSE i - 1
              failures == through \div 2
          IN /\ raw = step.input
             /\ fresh = step.result
             /\ visible = IF consumed THEN step.result ELSE NO_RESULT
             /\ visiblePrice = IF consumed THEN FixturePrice ELSE NO_RESULT
             /\ committed = KnownKey /\ prior = KnownKey
             /\ accepted = 2 + through - failures
             /\ rejected = 1 + failures)

RdsTenantGrammarWorkflowOK ==
  /\ \A i \in DOMAIN RdsTenantGrammarCases :
       LET fixture == RdsTenantGrammarCases[i]
       IN NormalizeCall(fixture.input) = fixture.result
  /\ RdsTenantGrammarCases[1].input.resource = RdsTenantGrammarArn
  /\ RdsTenantGrammarCases[1].result = RdsTenantGrammarKey
  /\ NormalizeCall(RdsTenantGrammarId) = RdsTenantGrammarKey
  /\ NormalizeCall(RdsTenantWhitespaceIdId) = RejectedResult
  /\ ~ValidRdsName("snapshot-tenant-database:Orders:\t")
  /\ Normalize(RdsTenantTabId) = RejectedResult
  /\ NormalizeCall(RdsTenantTabId) = RejectedResult
  /\ \A input \in {RdsTenantWrongRegionId, RdsTenantWrongAccountId,
                    RdsTenantMissingRegionId, RdsTenantMissingAccountId} :
       NormalizeCall(input) = RejectedResult
  /\ (phase \in {"rdsTenantGrammarFresh", "rdsTenantGrammarConsumed"} =>
       /\ calls \in (RdsTenantGrammarStart + 1)..RdsTenantGrammarEnd
       /\ LET i == calls - RdsTenantGrammarStart
              step == RdsTenantGrammarCases[i]
              consumed == phase = "rdsTenantGrammarConsumed"
              through == IF consumed THEN i ELSE i - 1
              matched == SelectSeq(SubSeq(RdsTenantGrammarCases, 1, through),
                                   LAMBDA fixture : fixture.result.tag = "key")
              matches == Len(matched)
          IN /\ raw = step.input
             /\ fresh = step.result
             /\ visible = IF consumed THEN step.result ELSE NO_RESULT
             /\ visiblePrice = IF consumed THEN FixturePrice ELSE NO_RESULT
             /\ committed = IF matches = 0 THEN RdsDefaultOptionGroupKey
                           ELSE matched[matches].result
             /\ prior = CASE matches = 0 -> RdsDefaultOptionGroupKey
                           [] matches = 1 -> RdsDefaultOptionGroupKey
                           [] OTHER -> matched[matches - 1].result
             /\ accepted = 27 + matches
             /\ rejected = 19 + through - matches
             /\ completed = consumed
             /\ ledger = baseline)

IndependentBlackaib03Pre765 ==
  /\ ListenerPathMatches(ResourceArn(ListenerAlbIndexedId).tail)
  /\ NormalizeCall(ListenerAlbIndexedId) = ListenerAlbIndexedKey
  /\ ~ListenerPathMatches(ResourceArn(ListenerAlbIndexedMalformedId).tail)
  /\ NormalizeCall(ListenerAlbIndexedMalformedId) = RejectedResult

IndependentTestsaib03Pre765 ==
  /\ S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressDirectoryBucketId).tail, S3ExpressDirectoryBucketId.region)
  /\ NormalizeCall(S3ExpressDirectoryBucketId) = S3ExpressDirectoryBucketKey
  /\ ~S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressShortBucketId).tail, S3ExpressShortBucketId.region)
  /\ NormalizeCall(S3ExpressShortBucketId) = RejectedResult
  /\ ~S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressBareBucketId).tail, S3ExpressBareBucketId.region)
  /\ NormalizeCall(S3ExpressBareBucketId) = RejectedResult

S3ExpressDirectoryReservedPrefixesRejected ==
  /\ \A i \in 14..16 :
       LET fixture == S3ExpressDirectoryBucketCases[i]
           arn == ResourceArn(fixture.input)
           base == CASE i = 14 -> "xn--owned"
                      [] i = 15 -> "sthree-owned"
                      [] OTHER -> "amzn-s3-demo-owned"
       IN /\ ResourcePath(arn.tail).kind = "bucket"
          /\ fixture.result = RejectedResult
          /\ S3ExpressDirectoryReservedPrefix(base)
          /\ ~S3ExpressDirectoryBucketNameValid(arn.tail, fixture.input.region)
          /\ NormalizeCall(fixture.input) = RejectedResult
  /\ S3ExpressDirectoryReservedPrefix("xn--owned")
  /\ S3ExpressDirectoryReservedPrefix("sthree-owned")
  /\ S3ExpressDirectoryReservedPrefix("amzn-s3-demo-owned")

S3ExpressAccessPointReservedPrefixesAccepted ==
  /\ NormalizeCall(S3ExpressAccessPointXnPrefixId) = S3ExpressAccessPointXnPrefixKey
  /\ NormalizeCall(S3ExpressAccessPointSthreePrefixId) = S3ExpressAccessPointSthreePrefixKey
  /\ NormalizeCall(S3ExpressAccessPointAmznDemoPrefixId) = S3ExpressAccessPointAmznDemoPrefixKey
  /\ \A input \in {S3ExpressAccessPointXnPrefixId,
                     S3ExpressAccessPointSthreePrefixId,
                     S3ExpressAccessPointAmznDemoPrefixId} :
       /\ ResourcePath(ResourceArn(input).tail).kind = "accesspoint"
       /\ S3ExpressResourceNameValid(ResourceArn(input).tail, input.region)

S3ExpressDirectoryBucketGrammarOK ==
  /\ S3ExpressDirectoryReservedPrefixesRejected
  /\ S3ExpressAccessPointReservedPrefixesAccepted
  /\ S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressDirectoryPrefixRecoveryId).tail,
       S3ExpressDirectoryPrefixRecoveryId.region)
  /\ NormalizeCall(S3ExpressDirectoryPrefixRecoveryId) =
       S3ExpressDirectoryPrefixRecoveryKey
  /\ \A input \in {S3ExpressAccessPointXnPrefixId,
                     S3ExpressAccessPointSthreePrefixId,
                     S3ExpressAccessPointAmznDemoPrefixId} :
       /\ ResourcePath(ResourceArn(input).tail).kind = "accesspoint"
       /\ S3ExpressResourceNameValid(ResourceArn(input).tail, input.region)
       /\ NormalizeCall(input) =
            CASE input = S3ExpressAccessPointXnPrefixId -> S3ExpressAccessPointXnPrefixKey
                 [] input = S3ExpressAccessPointSthreePrefixId -> S3ExpressAccessPointSthreePrefixKey
                 [] OTHER -> S3ExpressAccessPointAmznDemoPrefixKey
  /\ \A i \in DOMAIN S3ExpressPrefixRecoveryCases :
       LET fixture == S3ExpressPrefixRecoveryCases[i]
       IN NormalizeCall(fixture.input) = fixture.result
  /\ \A i \in DOMAIN S3ExpressDirectoryBucketCases :
       LET fixture == S3ExpressDirectoryBucketCases[i]
       IN NormalizeCall(fixture.input) = fixture.result
  /\ S3ExpressScopeMatches(S3ExpressDirectoryBucketAz4Id,
                           ResourceArn(S3ExpressDirectoryBucketAz4Id))
  /\ S3ExpressScopeMatches(S3ExpressLocalZoneId,
                           ResourceArn(S3ExpressLocalZoneId))
  /\ S3ExpressScopeMatches(S3ExpressUsWestZoneId,
                           ResourceArn(S3ExpressUsWestZoneId))
  /\ S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressDirectoryBucketAz4Id).tail, S3ExpressDirectoryBucketAz4Id.region)
  /\ S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressLocalZoneId).tail, S3ExpressLocalZoneId.region)
  /\ NormalizeCall(S3ExpressDirectoryBucketAz4Id) = S3ExpressDirectoryBucketAz4Key
  /\ NormalizeCall(S3ExpressLocalZoneId) = S3ExpressLocalZoneBucketKey
  /\ S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressUsWestZoneId).tail, S3ExpressUsWestZoneId.region)
  /\ NormalizeCall(S3ExpressUsWestZoneId) = S3ExpressUsWestZoneBucketKey
  /\ ResourceArn(S3ExpressWrongZonePrefixId).region = S3ExpressWrongZonePrefixId.region
  /\ ~S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressWrongZonePrefixId).tail, S3ExpressWrongZonePrefixId.region)
  /\ NormalizeCall(S3ExpressWrongZonePrefixId) = RejectedResult
  /\ \A i \in DOMAIN S3ExpressDirectoryBucketCases :
       LET fixture == S3ExpressDirectoryBucketCases[i]
       IN fixture.result = RejectedResult =>
          ~S3ExpressDirectoryBucketNameValid(
             ResourceArn(fixture.input).tail, fixture.input.region)

ReachedIndependentShortBucketAudit779 ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 4
  /\ raw = S3ExpressShortBucketId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = S3ExpressDirectoryBucketKey
  /\ prior = ListenerAlbIndexedKey
  /\ accepted = 33
  /\ rejected = 37
  /\ completed = TRUE
  /\ ledger = baseline
  /\ S3ExpressDirectoryBucketNameValid(
       ResourceArn(S3ExpressDirectoryBucketId).tail, S3ExpressDirectoryBucketId.region)
  /\ NormalizeCall(S3ExpressDirectoryBucketId) = S3ExpressDirectoryBucketKey

NotReachedIndependentShortBucketAudit779 ==
  ~ReachedIndependentShortBucketAudit779

S3ExpressIndependentWorkflowOK ==
  /\ \A i \in DOMAIN IndependentCases :
       LET fixture == IndependentCases[i]
       IN NormalizeCall(fixture.input) = fixture.result
  /\ (phase \in {"independentFresh", "independentConsumed"} =>
       /\ calls \in (IndependentStart + 1)..IndependentEnd
       /\ LET i == calls - IndependentStart
              step == IndependentCases[i]
              consumed == phase = "independentConsumed"
              through == IF consumed THEN i ELSE i - 1
              matched == SelectSeq(SubSeq(IndependentCases, 1, through),
                                   LAMBDA fixture : fixture.result.tag = "key")
              matches == Len(matched)
          IN /\ raw = step.input
             /\ fresh = step.result
             /\ visible = IF consumed THEN step.result ELSE NO_RESULT
             /\ visiblePrice = IF consumed THEN FixturePrice ELSE NO_RESULT
             /\ committed = IF matches = 0 THEN S3ExpressAccessPointKey
                           ELSE matched[matches].result
             /\ prior = CASE matches = 0 -> S3ExpressAccessPointKey
                           [] matches = 1 -> S3ExpressAccessPointKey
                           [] OTHER -> matched[matches - 1].result
             /\ accepted = 31 + matches
             /\ rejected = 35 + through - matches
             /\ completed = consumed
             /\ ledger = baseline)

S3ExpressAccessPointPolicyOK ==
  /\ \A i \in DOMAIN S3ExpressCases :
       LET fixture == S3ExpressCases[i]
       IN NormalizeCall(fixture.input) = fixture.result
  /\ S3ExpressScopeMatches(S3ExpressAccessPointId,
                           ResourceArn(S3ExpressAccessPointId))
  /\ NormalizeCall(S3ExpressAccessPointId) = S3ExpressAccessPointKey
  /\ ResourceArn(S3ExpressAccessPointId).namespace = "s3express"
  /\ ResourceArn(S3ExpressAccessPointId).tail = "accesspoint/example--use1-az4--xa-s3"
  /\ NormalizeCall(S3ExpressBareAccessPointId) = RejectedResult
  /\ S3ExpressResourceNameValid(
       "accesspoint/one--two--usw2-lax1-az1--xa-s3", "us-west-2")
  /\ S3ExpressDirectoryReservedPrefix("xn--owned")
  /\ S3ExpressDirectoryReservedPrefix("sthree-owned")
  /\ S3ExpressDirectoryReservedPrefix("amzn-s3-demo-owned")
  /\ ~S3ExpressResourceNameValid("accesspoint/abc--use1-az4--x-s3", "us-east-1")
  /\ ~S3ExpressResourceNameValid("accesspoint/ab--use1-az4--xa-s3", "us-east-1")
  /\ ~S3ExpressResourceNameValid(
       ResourceArn(S3ExpressWrongZoneAccessPointId).tail,
       S3ExpressWrongZoneAccessPointId.region)
  /\ ~S3ExpressScopeMatches(S3ExpressWrongZoneAccessPointId,
                             ResourceArn(S3ExpressWrongZoneAccessPointId))
  /\ NormalizeCall(S3ExpressWrongZoneAccessPointId) = RejectedResult
  /\ CanonicalService(S3ExpressAccessPointId) = "s3"
  /\ \A input \in {S3ExpressEmptyAccessPointId, S3ExpressExtraPathId,
                    S3ExpressColonAccessPointId, S3ExpressMissingAccountId,
                    S3ExpressMissingRegionId, S3ExpressWrongRegionId,
                    S3ExpressWrongAccountId} :
       NormalizeCall(input) = RejectedResult
  /\ (phase \in {"s3ExpressFresh", "s3ExpressConsumed"} =>
       /\ calls \in (S3ExpressStart + 1)..S3ExpressEnd
       /\ LET i == calls - S3ExpressStart
              step == S3ExpressCases[i]
              consumed == phase = "s3ExpressConsumed"
              through == IF consumed THEN i ELSE i - 1
              matched == SelectSeq(SubSeq(S3ExpressCases, 1, through),
                                   LAMBDA fixture : fixture.result.tag = "key")
              matches == Len(matched)
          IN /\ raw = step.input
             /\ fresh = step.result
             /\ visible = IF consumed THEN step.result ELSE NO_RESULT
             /\ visiblePrice = IF consumed THEN FixturePrice ELSE NO_RESULT
             /\ committed = IF matches = 0 THEN RdsTenantGrammarKey
                           ELSE matched[matches].result
             /\ prior = CASE matches = 0 -> RdsTenantGrammarKey
                           [] matches = 1 -> RdsTenantGrammarKey
                           [] OTHER -> matched[matches - 1].result
             /\ accepted = 29 + matches
             /\ rejected = 28 + through - matches
             /\ completed = consumed
             /\ ledger = baseline)
RdsNamedArnWorkflowOK ==
  (phase \in {"rdsNameFresh", "rdsNameConsumed"}) =>
    /\ calls \in (RdsNameStart + 1)..RdsNameEnd
    /\ LET i == calls - RdsNameStart
           step == RdsNameCases[i]
           consumed == (phase = "rdsNameConsumed")
           through == IF consumed THEN i ELSE i - 1
           matched == SelectSeq(SubSeq(RdsNameCases, 1, through), LAMBDA fixture : fixture.result.tag = "key")
           matches == Len(matched)
       IN /\ raw = step.input
          /\ fresh = step.result
          /\ visible = IF consumed THEN step.result ELSE NO_RESULT
          /\ visiblePrice = IF consumed THEN FixturePrice ELSE NO_RESULT
          /\ committed = IF matches = 0 THEN RdsKey ELSE matched[matches].result
          /\ prior = CASE matches = 0 -> ListenerDefaultKey
                        [] matches = 1 -> RdsKey
                        [] OTHER -> matched[matches - 1].result
          /\ accepted = 10 + matches
          /\ rejected = 4 + through - matches

RdsRetryPreservesPricedFields ==
  /\ RdsMismatchId.usageAccountId = RdsControlId.usageAccountId
  /\ RdsMismatchId.region = RdsControlId.region
  /\ RdsMismatchId.resource = RdsControlId.resource
  /\ RdsMismatchId.payerAccountId = RdsControlId.payerAccountId
  /\ RdsMismatchId.service = "AmazonES"
  /\ RdsControlId.service = "AmazonRDS"
  /\ RdsMismatchId.service # RdsControlId.service
  /\ (phase \in {"rdsMismatchFresh", "rdsMismatchRejected",
                 "rdsControlFresh", "rdsRecovered"} =>
       /\ ledger = baseline
       /\ (phase = "rdsMismatchFresh" =>
            /\ visible = NO_RESULT
            /\ committed = ListenerDefaultKey
            /\ prior = ListenerHexKey)
       /\ (phase = "rdsMismatchRejected" =>
            /\ visible = RejectedResult
            /\ committed = ListenerDefaultKey
            /\ prior = ListenerHexKey)
       /\ (phase = "rdsControlFresh" =>
            /\ visible = NO_RESULT
            /\ committed = ListenerDefaultKey
            /\ prior = ListenerHexKey)
       /\ (phase = "rdsRecovered" =>
            /\ visible = RdsKey
            /\ visiblePrice = FixturePrice
            /\ committed = RdsKey
            /\ prior = ListenerDefaultKey
            /\ accepted = 10
            /\ rejected = 4
            /\ calls = 14))

Safety ==
  /\ TypeOK
  /\ RetentionOK
  /\ RejectionOK
  /\ NoStaleOK
  /\ BoundsOK
  /\ OriginOK
  /\ BilledRegionOK
  /\ IdentityOracleOK
  /\ ExactKeyOK
  /\ AliasHandlingOK
  /\ ListenerRuleOK
  /\ RdsScopeOK
  /\ RdsNamedArnPolicyOK
  /\ RdsNamedArnWorkflowOK
  /\ RdsTenantGrammarWorkflowOK
  /\ S3ExpressAccessPointPolicyOK
  /\ IndependentBlackaib03Pre765
  /\ IndependentTestsaib03Pre765
  /\ S3ExpressDirectoryBucketGrammarOK
  /\ S3ExpressIndependentWorkflowOK
  /\ ResourceAbsenceOK
  /\ AwsArnScopeExceptionsOK
  /\ S3OmissionOK
  /\ MissingPartitionArnOK
  /\ CloudFormationAndOpaqueRawOK
  /\ RdsRetryPreservesPricedFields
  /\ FirstAcceptanceOK
  /\ BoundaryPreserved
  /\ RegionPreserved
  /\ CompletionOK
  /\ CanonicalSuccessOK
  /\ UnknownOutcomeOK
  /\ PricedLedgerImmutable
  /\ PriceVisibilityOK

ReachedStableVisibility ==
  /\ phase = "stable"
  /\ raw = KnownId
  /\ fresh = KnownKey
  /\ visible = KnownKey
  /\ committed = KnownKey
  /\ prior = KnownKey
  /\ accepted = 2
  /\ rejected = 0
  /\ calls = 2
  /\ completed = TRUE
ReachedHappy == ReachedStableVisibility
ReachedFailure ==
  /\ phase = "rejected"
  /\ raw = BlankId
  /\ fresh = BlankResult
  /\ visible = BlankResult
  /\ visiblePrice = FixturePrice
  /\ ledger = baseline
  /\ committed = KnownKey
  /\ prior = KnownKey
  /\ accepted = 2
  /\ rejected = 1
  /\ calls = 3
  /\ completed = TRUE
ReachedEdge ==
  /\ phase = "edgeAccepted"
  /\ raw = CaseId
  /\ fresh = CaseKey
  /\ visible = CaseKey
  /\ committed = CaseKey
  /\ prior = KnownKey
  /\ accepted = 3
  /\ rejected = 1
  /\ calls = 4
  /\ completed = TRUE
ReachedFirstAcceptance ==
  /\ phase = "firstAccepted"
  /\ raw = KnownId
  /\ fresh = KnownKey
  /\ visible = KnownKey
  /\ committed = KnownKey
  /\ accepted = 1
  /\ rejected = 0
  /\ calls = 1
  /\ completed = TRUE
ReachedRegion ==
  /\ phase = "regionAccepted"
  /\ raw = RegionId
  /\ fresh = RegionKey
  /\ visible = RegionKey
  /\ committed = RegionKey
  /\ prior = CaseKey
  /\ accepted = 4
  /\ rejected = 1
  /\ calls = 5
  /\ completed = TRUE
ReachedAlias ==
  /\ phase = "aliasAccepted"
  /\ raw = AliasId
  /\ fresh = AliasKey
  /\ visible = AliasKey
  /\ committed = AliasKey
  /\ prior = RegionKey
  /\ accepted = 5
  /\ rejected = 1
  /\ calls = 6
  /\ completed = TRUE
ReachedAliasNegative ==
  /\ phase = "aliasRejected"
  /\ raw = AliasNegativeId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = AliasKey
  /\ prior = RegionKey
  /\ accepted = 5
  /\ rejected = 2
  /\ calls = 7
  /\ completed = TRUE
ReachedAliasRecovery ==
  /\ phase = "aliasStable"
  /\ raw = AliasId
  /\ fresh = AliasKey
  /\ visible = AliasKey
  /\ committed = AliasKey
  /\ prior = AliasKey
  /\ accepted = 7
  /\ rejected = 2
  /\ calls = 9
  /\ completed = TRUE
ReachedListenerHex ==
  /\ phase = "listenerHexAccepted"
  /\ raw = ListenerHexId
  /\ fresh = ListenerHexKey
  /\ visible = ListenerHexKey
  /\ committed = ListenerHexKey
  /\ prior = AliasKey
  /\ accepted = 8
  /\ rejected = 2
  /\ calls = 10
  /\ completed = TRUE
ReachedListenerDefault ==
  /\ phase = "listenerDefaultAccepted"
  /\ raw = ListenerDefaultId
  /\ fresh = ListenerDefaultKey
  /\ visible = ListenerDefaultKey
  /\ committed = ListenerDefaultKey
  /\ prior = ListenerHexKey
  /\ accepted = 9
  /\ rejected = 2
  /\ calls = 11
  /\ completed = TRUE
ReachedListenerMalformedRejected ==
  /\ phase = "listenerMalformedRejected"
  /\ raw = ListenerMalformedId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = ListenerDefaultKey
  /\ prior = ListenerHexKey
  /\ accepted = 9
  /\ rejected = 3
  /\ calls = 12
  /\ completed = TRUE
ReachedRdsMismatch ==
  /\ phase = "rdsMismatchRejected"
  /\ raw = RdsMismatchId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = ListenerDefaultKey
  /\ prior = ListenerHexKey
  /\ accepted = 9
  /\ rejected = 4
  /\ calls = 13
  /\ completed = TRUE
ReachedRdsRecovery ==
  /\ phase = "rdsRecovered"
  /\ raw = RdsControlId
  /\ fresh = RdsKey
  /\ visible = RdsKey
  /\ committed = RdsKey
  /\ prior = ListenerDefaultKey
  /\ accepted = 10
  /\ rejected = 4
  /\ calls = 14
  /\ completed = TRUE
ReachedUnknownOutcome ==
  /\ phase = "unknownOutcome"
  /\ raw = KnownId
  /\ fresh = UnknownResult
  /\ visible = UnknownResult
  /\ committed = KnownKey
  /\ prior = KnownKey
  /\ accepted = 2
  /\ rejected = 0
  /\ calls = 3
  /\ completed = FALSE

NotReachedUnknownOutcome == ~ReachedUnknownOutcome
NotReachedStableVisibility == ~ReachedStableVisibility
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedFirstAcceptance == ~ReachedFirstAcceptance
NotReachedRegion == ~ReachedRegion
NotReachedAlias == ~ReachedAlias
NotReachedAliasNegative == ~ReachedAliasNegative
NotReachedAliasRecovery == ~ReachedAliasRecovery
NotReachedListenerHex == ~ReachedListenerHex
NotReachedListenerDefault == ~ReachedListenerDefault
NotReachedListenerMalformedRejected == ~ReachedListenerMalformedRejected
NotReachedRdsMismatch == ~ReachedRdsMismatch
ReachedCloudFormationRejection ==
  /\ phase = "cloudFormationRejected"
  /\ raw = CloudFormationId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = RdsKey
  /\ prior = ListenerDefaultKey
  /\ accepted = 10
  /\ rejected = 5
  /\ calls = 15
  /\ completed = TRUE
ReachedOpaqueRaw ==
  /\ phase = "opaqueRawAccepted"
  /\ raw = OpaqueRawId
  /\ fresh = OpaqueRawKey
  /\ visible = OpaqueRawKey
  /\ committed = OpaqueRawKey
  /\ prior = RdsKey
  /\ accepted = 11
  /\ rejected = 5
  /\ calls = 16
  /\ completed = TRUE
ReachedS3AccessPoint ==
  /\ phase = "s3AccessPointAccepted"
  /\ raw = S3AccessPointId
  /\ fresh = S3AccessPointKey
  /\ visible = S3AccessPointKey
  /\ committed = S3AccessPointKey
  /\ prior = OpaqueRawKey
  /\ accepted = 12
  /\ rejected = 5
  /\ calls = 17
  /\ completed = TRUE
ReachedS3AccessPointMissingScope ==
  /\ phase = "s3AccessPointMissingScopeRejected"
  /\ raw = S3AccessPointMissingScopeId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = S3AccessPointKey
  /\ prior = OpaqueRawKey
  /\ accepted = 12
  /\ rejected = 6
  /\ calls = 18
  /\ completed = TRUE
ReachedRdsGlobalCluster ==
  /\ phase = "rdsGlobalClusterRecovered"
  /\ raw = RdsGlobalClusterId
  /\ fresh = RdsGlobalClusterKey
  /\ visible = RdsGlobalClusterKey
  /\ committed = RdsGlobalClusterKey
  /\ prior = S3AccessPointKey
  /\ accepted = 13
  /\ rejected = 6
  /\ calls = 19
  /\ completed = TRUE
ReachedRegionlessRdsDbRejection ==
  /\ phase = "regionlessRdsDbRejected"
  /\ raw = RegionlessRdsDbId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = RdsGlobalClusterKey
  /\ prior = S3AccessPointKey
  /\ accepted = 13
  /\ rejected = 7
  /\ calls = 20
  /\ completed = TRUE
ReachedMissingPartitionRejection ==
  /\ phase = "missingPartitionRejected"
  /\ raw = MissingPartitionId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = RdsGlobalClusterKey
  /\ prior = S3AccessPointKey
  /\ accepted = 13
  /\ rejected = 8
  /\ calls = 21
  /\ completed = TRUE
ReachedRdsGlobalClusterReplay ==
  /\ phase = "rdsGlobalClusterReplayed"
  /\ raw = RdsGlobalClusterId
  /\ fresh = RdsGlobalClusterKey
  /\ visible = RdsGlobalClusterKey
  /\ committed = RdsGlobalClusterKey
  /\ prior = RdsGlobalClusterKey
  /\ accepted = 14
  /\ rejected = 8
  /\ calls = 22
  /\ completed = TRUE
ReachedS3Omission ==
  /\ phase = "s3OmissionRejected"
  /\ raw = S3MrapMissingOwnerId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = S3MrapKey
  /\ prior = S3ObjectKey
  /\ accepted = 17
  /\ rejected = 9
  /\ calls = S3OmissionEnd
  /\ completed = TRUE
NotReachedS3Omission == ~ReachedS3Omission
NotReachedRdsGlobalClusterReplay == ~ReachedRdsGlobalClusterReplay
NotReachedS3AccessPoint == ~ReachedS3AccessPoint
NotReachedS3AccessPointMissingScope == ~ReachedS3AccessPointMissingScope
NotReachedRdsGlobalCluster == ~ReachedRdsGlobalCluster
NotReachedRegionlessRdsDbRejection == ~ReachedRegionlessRdsDbRejection
NotReachedMissingPartitionRejection == ~ReachedMissingPartitionRejection
NotReachedRdsRecovery == ~ReachedRdsRecovery
NotReachedCloudFormationRejection == ~ReachedCloudFormationRejection
NotReachedOpaqueRaw == ~ReachedOpaqueRaw

ReachedResourceAbsenceReplay ==
  /\ phase = "absenceConsumed"
  /\ calls = AbsenceEnd
  /\ raw = Cur2KnownId
  /\ fresh = KnownKey
  /\ visible = KnownKey
  /\ visiblePrice = FixturePrice
  /\ committed = KnownKey
  /\ prior = KnownKey
  /\ accepted = 5
  /\ rejected = 3
  /\ completed = TRUE
  /\ ledger = baseline
NotReachedResourceAbsenceReplay == ~ReachedResourceAbsenceReplay

ControlNext ==
  \/ Call("ready", "valid", Cur2KnownId)
  \/ Accept("valid", "published", KnownKey)
  \/ \E bad \in {Cur2TabId, RdsTenantTabId} : Call("published", "invalid", bad)
  \/ /\ phase = "invalid"
     /\ fresh = RejectedResult
     /\ phase' = "refused"
     /\ rejected' = rejected + 1
     /\ UNCHANGED <<raw, fresh, visible, visiblePrice, committed, prior,
                    accepted, calls, ledger, baseline, completed>>
  \/ Call("refused", "retry", Cur2KnownId)
  \/ Accept("retry", "recovered", KnownKey)
  \/ (phase = "recovered" /\ UNCHANGED vars)

ControlSpec == Init /\ [][ControlNext]_vars
ControlSafety ==
  /\ ledger = baseline
  /\ Cardinality(PrintableAscii) = 95
  /\ (phase \in {"invalid", "refused"} =>
      /\ fresh = RejectedResult
      /\ visible = NO_RESULT /\ visiblePrice = NO_RESULT
      /\ ~completed /\ committed = KnownKey /\ accepted = 1)
  /\ (phase = "recovered" =>
      /\ visible = KnownKey /\ visiblePrice = FixturePrice
      /\ completed /\ accepted = 2 /\ rejected = 1 /\ calls = 3)

NotReachedTabRejection == ~(phase = "refused" /\ raw = Cur2TabId)
NotReachedTenantTabRejection == ~(phase = "refused" /\ raw = RdsTenantTabId)
NotReachedControlRecovery == ~(phase = "recovered")

ReachedListenerReplay ==
  /\ phase = "listenerReplayed"
  /\ raw = ListenerDefaultId
  /\ fresh = ListenerDefaultKey
  /\ visible = ListenerDefaultKey
  /\ visiblePrice = FixturePrice
  /\ committed = ListenerDefaultKey
  /\ prior = ListenerDefaultKey
  /\ accepted = 10
  /\ rejected = 3
  /\ calls = 13
  /\ completed = TRUE
  /\ ledger = baseline
NotReachedListenerReplay == ~ReachedListenerReplay

ReachedRdsNamedArnRecovery ==
  /\ phase = "rdsNameConsumed"
  /\ calls = RdsNameEnd
  /\ raw = RdsDefaultOptionGroupId
  /\ fresh = RdsDefaultOptionGroupKey
  /\ visible = RdsDefaultOptionGroupKey
  /\ visiblePrice = FixturePrice
  /\ committed = RdsDefaultOptionGroupKey
  /\ prior = RdsDefaultOptionGroupKey
  /\ accepted = 27
  /\ rejected = 19
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedRdsNamedArnRecovery == ~ReachedRdsNamedArnRecovery

ReachedRdsTenantGrammarAdverse ==
  /\ phase = "rdsTenantGrammarConsumed"
  /\ calls = RdsTenantGrammarStart + 2
  /\ raw = RdsTenantMissingIdComponentId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ visiblePrice = FixturePrice
  /\ committed = RdsTenantGrammarKey
  /\ prior = RdsDefaultOptionGroupKey
  /\ accepted = 28
  /\ rejected = 20
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedRdsTenantGrammarAdverse == ~ReachedRdsTenantGrammarAdverse

ReachedRdsTenantGrammarPositive ==
  /\ phase = "rdsTenantGrammarConsumed"
  /\ calls = RdsTenantGrammarEnd
  /\ raw = RdsTenantGrammarId
  /\ fresh = RdsTenantGrammarKey
  /\ visible = RdsTenantGrammarKey
  /\ visiblePrice = FixturePrice
  /\ committed = RdsTenantGrammarKey
  /\ prior = RdsTenantGrammarKey
  /\ accepted = 29
  /\ rejected = 28
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedRdsTenantGrammarPositive == ~ReachedRdsTenantGrammarPositive

ReachedS3ExpressAdverse ==
  /\ phase = "s3ExpressConsumed"
  /\ calls = S3ExpressStart + 3
  /\ raw = S3ExpressExtraPathId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressAccessPointKey
  /\ prior = RdsTenantGrammarKey
  /\ accepted = 30
  /\ rejected = 30
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedS3ExpressAdverse == ~ReachedS3ExpressAdverse

ReachedS3ExpressPositive ==
  /\ phase = "s3ExpressConsumed"
  /\ calls = S3ExpressEnd
  /\ raw = S3ExpressAccessPointId
  /\ fresh = S3ExpressAccessPointKey
  /\ visible = S3ExpressAccessPointKey
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressAccessPointKey
  /\ prior = S3ExpressAccessPointKey
  /\ accepted = 31
  /\ rejected = 35
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedS3ExpressPositive == ~ReachedS3ExpressPositive

ReachedIndependentBlackaib03Pre765 ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 2
  /\ raw = ListenerAlbIndexedMalformedId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = ListenerAlbIndexedKey
  /\ prior = S3ExpressAccessPointKey
  /\ accepted = 32
  /\ rejected = 36
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedIndependentBlackaib03Pre765 ==
  ~ReachedIndependentBlackaib03Pre765

ReachedIndependentTestsaib03Pre765 ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 5
  /\ raw = S3ExpressBareBucketId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ committed = S3ExpressDirectoryBucketKey
  /\ prior = ListenerAlbIndexedKey
  /\ accepted = 33
  /\ rejected = 38
  /\ completed = TRUE
  /\ ledger = baseline

NotReachedIndependentTestsaib03Pre765 ==
  ~ReachedIndependentTestsaib03Pre765

ReachedS3ExpressDirectoryVariableZone ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 6
  /\ raw = S3ExpressDirectoryBucketAz10Id
  /\ fresh = S3ExpressDirectoryBucketAz10Key
  /\ visible = S3ExpressDirectoryBucketAz10Key
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressDirectoryBucketAz10Key
  /\ prior = S3ExpressDirectoryBucketKey
  /\ accepted = 34
  /\ rejected = 38
  /\ completed = TRUE
  /\ ledger = baseline
NotReachedS3ExpressDirectoryVariableZone == ~ReachedS3ExpressDirectoryVariableZone

ReachedS3ExpressLocalZone ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 7
  /\ raw = S3ExpressLocalZoneId
  /\ fresh = S3ExpressLocalZoneBucketKey
  /\ visible = S3ExpressLocalZoneBucketKey
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressLocalZoneBucketKey
  /\ prior = S3ExpressDirectoryBucketAz10Key
  /\ accepted = 35
  /\ rejected = 38
  /\ completed = TRUE
  /\ ledger = baseline
NotReachedS3ExpressLocalZone == ~ReachedS3ExpressLocalZone

ReachedS3ExpressUsWestZone ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 17
  /\ raw = S3ExpressUsWestZoneId
  /\ fresh = S3ExpressUsWestZoneBucketKey
  /\ visible = S3ExpressUsWestZoneBucketKey
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressUsWestZoneBucketKey
  /\ prior = S3ExpressLocalZoneBucketKey
  /\ accepted = 36
  /\ rejected = 47
  /\ completed = TRUE
  /\ ledger = baseline
NotReachedS3ExpressUsWestZone == ~ReachedS3ExpressUsWestZone

ReachedS3ExpressMalformedAfterUsw2Zone ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 18
  /\ raw = S3ExpressBadBaseHyphensId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressUsWestZoneBucketKey
  /\ prior = S3ExpressUsWestZoneBucketKey
  /\ accepted = 36
  /\ rejected = 48
  /\ completed = TRUE
  /\ ledger = baseline
NotReachedS3ExpressMalformedAfterUsw2Zone == ~ReachedS3ExpressMalformedAfterUsw2Zone

ReachedS3ExpressReservedPrefixRecovery ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 25
  /\ raw = S3ExpressDirectoryPrefixRecoveryId
  /\ fresh = S3ExpressDirectoryPrefixRecoveryKey
  /\ visible = S3ExpressDirectoryPrefixRecoveryKey
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressDirectoryPrefixRecoveryKey
  /\ prior = S3ExpressAccessPointAmznDemoPrefixKey
  /\ accepted = 40
  /\ rejected = 51
  /\ completed = TRUE
  /\ ledger = baseline
  /\ S3ExpressDirectoryReservedPrefixesRejected
  /\ S3ExpressAccessPointReservedPrefixesAccepted
NotReachedS3ExpressReservedPrefixRecovery == ~ReachedS3ExpressReservedPrefixRecovery

ReachedS3ExpressMalformedAfterSuccess ==
  /\ phase = "independentConsumed"
  /\ calls = IndependentStart + 8
  /\ raw = S3ExpressWrongZonePrefixId
  /\ fresh = RejectedResult
  /\ visible = RejectedResult
  /\ visiblePrice = FixturePrice
  /\ committed = S3ExpressLocalZoneBucketKey
  /\ prior = S3ExpressDirectoryBucketAz10Key
  /\ accepted = 35
  /\ rejected = 39
  /\ completed = TRUE
  /\ ledger = baseline
  /\ ResourceArn(raw).region = raw.region
  /\ ~S3ExpressScopeMatches(raw, ResourceArn(raw))
  /\ NormalizeCall(raw) = RejectedResult
NotReachedS3ExpressMalformedAfterSuccess == ~ReachedS3ExpressMalformedAfterSuccess
====
