-- Ontology demo fixture. Load after fixture.sql with -v items=60 -v dense_map=off.
-- Adds 39 kinds in 23 services across 2 accounts and 3 Regions. Each kind is
-- registered in inventory.kinds with its own kind_N table. Records carry only
-- the fields the deployment rule (crates/deployment/src/rules.rs) reads, so the
-- rows classify as deployed. Relation labels and (from_kind, relation, to_kind)
-- triples come from catalog/relations.generated.tsv. Hub: vpc-hub (111111111111,
-- us-east-1) is the target of IN_VPC from every resource in its cell. Cycle:
-- role-a <-> role-b (REFERENCES). Self-relation: the Role kind REFERENCES Role.

CREATE FUNCTION pg_temp.cbor_text(s text) RETURNS bytea LANGUAGE sql IMMUTABLE AS $$
SELECT CASE WHEN octet_length(s) < 24 THEN decode(to_hex(96 + octet_length(s)), 'hex')
            ELSE decode('78' || lpad(to_hex(octet_length(s)), 2, '0'), 'hex') END
       || convert_to(s, 'UTF8')
$$;

CREATE TEMP TABLE ont_kinds(
    kind text PRIMARY KEY, cnt int NOT NULL, idp text NOT NULL,
    nprefix text NOT NULL, kind_table text NOT NULL UNIQUE
);
INSERT INTO ont_kinds VALUES
    ('AWS::EC2::Instance', 900, 'i-', 'checkout-worker', 'kind_0'),
    ('AWS::EC2::NetworkInterface', 240, 'eni-', 'checkout-eni', 'kind_1'),
    ('AWS::EC2::Subnet', 72, 'subnet-', 'checkout-private', 'kind_2'),
    ('AWS::EC2::VPC', 6, 'vpc-', 'checkout-vpc', 'kind_3'),
    ('AWS::EC2::SecurityGroup', 180, 'sg-', 'checkout-sg', 'kind_4'),
    ('AWS::EC2::Volume', 240, 'vol-', 'checkout-data', 'kind_5'),
    ('AWS::EC2::NatGateway', 24, 'nat-', 'checkout-nat', 'kind_6'),
    ('AWS::EC2::EIP', 60, 'eipalloc-', 'checkout-ip', 'kind_8'),
    ('AWS::ElasticLoadBalancingV2::LoadBalancer', 24, 'lb-', 'checkout-alb', 'kind_9'),
    ('AWS::ElasticLoadBalancingV2::TargetGroup', 48, 'tg-', 'checkout-tg', 'kind_10'),
    ('AWS::ElasticLoadBalancingV2::Listener', 60, 'listener-', 'checkout-https', 'kind_11'),
    ('AWS::Lambda::Function', 150, 'fn-', 'checkout-fn', 'kind_12'),
    ('AWS::RDS::DBInstance', 60, 'db-', 'checkout-db', 'kind_13'),
    ('AWS::RDS::DBCluster', 18, 'aurora-', 'checkout-aurora', 'kind_14'),
    ('AWS::KMS::Key', 60, 'key-', 'checkout-cmk', 'kind_15'),
    ('AWS::CertificateManager::Certificate', 42, 'cert-', 'checkout-tls', 'kind_16'),
    ('AWS::SNS::Topic', 36, 'topic-', 'checkout-events', 'kind_17'),
    ('AWS::SecretsManager::Secret', 48, 'secret-', 'checkout/db', 'kind_18'),
    ('AWS::Cognito::UserPool', 12, 'pool-', 'checkout-users', 'kind_19'),
    ('AWS::IAM::Role', 90, 'role-', 'checkout-role', 'kind_20'),
    ('AWS::IAM::InstanceProfile', 36, 'ip-', 'checkout-profile', 'kind_21'),
    ('AWS::IAM::ManagedPolicy', 36, 'policy-', 'checkout-read', 'kind_22'),
    ('AWS::Logs::LogGroup', 40, 'lg-', '/ecs/checkout', 'kind_23'),
    ('AWS::DynamoDB::Table', 30, 'table-', 'checkout-sessions', 'kind_24'),
    ('AWS::S3::Bucket', 30, 'bucket-', 'checkout-assets', 'kind_25'),
    ('AWS::ECS::Cluster', 6, 'ecs-', 'checkout-ecs', 'kind_26'),
    ('AWS::ECS::Service', 18, 'ecs-svc-', 'checkout-api', 'kind_27'),
    ('AWS::ECS::TaskDefinition', 18, 'ecs-task-', 'checkout-api-task', 'kind_28'),
    ('AWS::SQS::Queue', 24, 'sqs-', 'checkout-retry', 'kind_29'),
    ('AWS::CloudFront::Distribution', 12, 'E', 'checkout-cdn', 'kind_30'),
    ('AWS::Route53::HostedZone', 12, 'Z', 'checkout-zone', 'kind_31'),
    ('AWS::WAFv2::WebACL', 12, 'waf-', 'checkout-acl', 'kind_32'),
    ('AWS::ECR::Repository', 24, 'ecr-', 'checkout-images', 'kind_33'),
    ('AWS::CloudWatch::Alarm', 60, 'alarm-', 'checkout-5xx', 'kind_34'),
    ('AWS::StepFunctions::StateMachine', 24, 'sfn-', 'checkout-saga', 'kind_35'),
    ('AWS::SSM::Parameter', 60, 'param-', '/checkout/config', 'kind_36'),
    ('AWS::Scheduler::Schedule', 24, 'sched-', 'checkout-nightly', 'kind_37'),
    ('AWS::IAM::Group', 6, 'group-', 'checkout-ops', 'kind_38'),
    ('AWS::IAM::User', 6, 'user-', 'checkout-deploy', 'kind_39');

-- Cells are the 6 (account, Region) pairs; instances 1-600 fill cell 0 so the
-- hub VPC there gets 600 IN_VPC neighbours. Each cell holds one VPC.
CREATE TEMP TABLE ont_base AS
SELECT k.kind, k.idp, k.nprefix, n::int AS n,
       CASE WHEN k.kind = 'AWS::EC2::Instance' AND n <= 600 THEN 0
            WHEN k.kind = 'AWS::EC2::Instance' THEN 1 + (n - 601) % 5
            ELSE (n - 1) % 6 END AS cell
FROM ont_kinds k CROSS JOIN LATERAL generate_series(1, k.cnt) AS n;

CREATE TEMP TABLE ont_stage AS
WITH named AS (
    SELECT b.*,
           CASE WHEN b.cell < 3 THEN '111111111111' ELSE '222222222222' END AS account,
           (ARRAY['us-east-1', 'eu-west-1', 'ap-southeast-2'])[b.cell % 3 + 1] AS region
    FROM ont_base b
), keyed AS (
    SELECT x.*,
           CASE
               WHEN kind = 'AWS::EC2::Instance' THEN 'i-' || lpad((1000 + n)::text, 6, '0')
               WHEN kind = 'AWS::EC2::VPC' AND n = 1 THEN 'vpc-hub'
               WHEN kind = 'AWS::IAM::Role' AND n = 1 THEN 'role-a'
               WHEN kind = 'AWS::IAM::Role' AND n = 2 THEN 'role-b'
               WHEN kind = 'AWS::IAM::Role' THEN 'role-' || lpad(n::text, 4, '0')
               ELSE idp || lpad(n::text, 8, '0')
           END AS id
    FROM named x
), named2 AS (
    SELECT y.*,
           CASE
               WHEN kind = 'AWS::EC2::VPC' AND n = 1 THEN 'hub-shared-vpc'
               WHEN kind = 'AWS::IAM::Role' AND n <= 2 THEN id
               WHEN kind = 'AWS::EC2::Instance' AND n % 150 = 7 THEN '製品 · Göteborg ' || n::text
               ELSE nprefix || '-' || n::text
           END AS name
    FROM keyed y
)
SELECT z.*,
       CASE
           WHEN kind = 'AWS::EC2::Instance' THEN decode('a1655374617465a1644e616d656772756e6e696e67', 'hex')
           WHEN kind = 'AWS::EC2::NetworkInterface' THEN decode('a1705265717565737465724d616e61676564f4', 'hex')
           WHEN kind = 'AWS::EC2::Subnet' THEN decode('a16c44656661756c74466f72417af4', 'hex')
           WHEN kind = 'AWS::EC2::VPC' THEN decode('a169497344656661756c74f4', 'hex')
           WHEN kind = 'AWS::EC2::SecurityGroup' THEN decode('a1', 'hex') || pg_temp.cbor_text('GroupName') || pg_temp.cbor_text(name)
           WHEN kind = 'AWS::EC2::NatGateway' THEN decode('a1', 'hex') || pg_temp.cbor_text('State') || pg_temp.cbor_text('available')
           WHEN kind = 'AWS::KMS::Key' THEN decode('a1', 'hex') || pg_temp.cbor_text('KeyManager') || pg_temp.cbor_text('CUSTOMER')
           WHEN kind = 'AWS::IAM::Role' THEN decode('a2', 'hex') || pg_temp.cbor_text('Path') || pg_temp.cbor_text('/') || pg_temp.cbor_text('RoleName') || pg_temp.cbor_text(name)
           WHEN kind = 'AWS::IAM::InstanceProfile' THEN decode('a1', 'hex') || pg_temp.cbor_text('InstanceProfileName') || pg_temp.cbor_text(name)
           WHEN kind = 'AWS::IAM::ManagedPolicy' THEN decode('a1', 'hex') || pg_temp.cbor_text('Arn') || pg_temp.cbor_text('arn:aws:iam::' || account || ':policy/' || name)
           WHEN kind = 'AWS::Logs::LogGroup' THEN decode('a1', 'hex') || pg_temp.cbor_text('logGroupName') || pg_temp.cbor_text(name)
           ELSE decode('a0', 'hex')
       END AS record,
       CASE WHEN n % 20 = 0 THEN (extract(epoch FROM now()) * 1000)::bigint - (n % 3) * 86400000
            ELSE 1764709000000 END AS last_changed
FROM named2 z;

CREATE TEMP TABLE ont_res AS
SELECT s.*,
       sha256(s.record) AS content_hash,
       row_number() OVER (PARTITION BY s.kind, s.account, s.region ORDER BY s.id) AS ord,
       count(*) OVER (PARTITION BY s.kind, s.account, s.region) AS cnt
FROM ont_stage s;

INSERT INTO inventory.kinds(kind, table_name)
SELECT kind, kind_table FROM ont_kinds WHERE kind <> 'AWS::EC2::Instance';

DO $$
DECLARE k record;
BEGIN
    FOR k IN SELECT kind, kind_table FROM ont_kinds WHERE kind_table <> 'kind_0' LOOP
        EXECUTE format('CREATE TABLE inventory.%I(account text, region text, id text, record bytea, content_hash bytea, PRIMARY KEY(account,region,id))', k.kind_table);
    END LOOP;
    FOR k IN SELECT kind, kind_table FROM ont_kinds LOOP
        EXECUTE format('INSERT INTO inventory.%I SELECT account, region, id, record, content_hash FROM ont_res WHERE kind = %L', k.kind_table, k.kind);
    END LOOP;
END
$$;

INSERT INTO inventory.resources(account, region, kind, id, name, content_hash, first_seen, last_changed)
SELECT account, region, kind, id, name, content_hash, 1764700000000, last_changed FROM ont_res;

INSERT INTO inventory.tags(account, region, kind, id, tag_key, tag_value)
SELECT account, region, kind, id, 'Environment',
       CASE WHEN account = '111111111111' THEN 'staging' ELSE 'production' END
FROM ont_res WHERE n % 10 < 7;
INSERT INTO inventory.tags(account, region, kind, id, tag_key, tag_value)
SELECT account, region, kind, id, 'Team', CASE WHEN n % 3 = 0 THEN 'checkout' ELSE 'platform · 基盤' END
FROM ont_res WHERE n % 10 < 7;

INSERT INTO inventory.tag_observations(account, region, kind, id, coverage, observed_at, last_complete_at)
SELECT account, region, kind, id, 'complete', 1764709000000, 1764709000000 FROM ont_res;

-- Source label rotates over exactly model, reviewed-rule and inferred-exact.
CREATE TEMP TABLE ont_triples(src text, rel text, tgt text);
INSERT INTO ont_triples VALUES
    ('AWS::EC2::Instance', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::EC2::Instance', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::Instance', 'USES_NETWORK_INTERFACE', 'AWS::EC2::NetworkInterface'),
    ('AWS::EC2::NetworkInterface', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::EC2::NetworkInterface', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::Subnet', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::SecurityGroup', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::Volume', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::EC2::NatGateway', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::EC2::NatGateway', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::EIP', 'USES_INSTANCE', 'AWS::EC2::Instance'),
    ('AWS::ElasticLoadBalancingV2::LoadBalancer', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::ElasticLoadBalancingV2::TargetGroup', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::ElasticLoadBalancingV2::TargetGroup', 'TARGET_GROUP_OF', 'AWS::ElasticLoadBalancingV2::LoadBalancer'),
    ('AWS::ElasticLoadBalancingV2::Listener', 'REFERENCES', 'AWS::CertificateManager::Certificate'),
    ('AWS::ElasticLoadBalancingV2::Listener', 'USES_LOAD_BALANCER', 'AWS::ElasticLoadBalancingV2::LoadBalancer'),
    ('AWS::ElasticLoadBalancingV2::Listener', 'USES_TARGET_GROUP', 'AWS::ElasticLoadBalancingV2::TargetGroup'),
    ('AWS::Lambda::Function', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::Lambda::Function', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::Lambda::Function', 'USES_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::RDS::DBInstance', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::RDS::DBInstance', 'USES_SECRET', 'AWS::SecretsManager::Secret'),
    ('AWS::RDS::DBCluster', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::RDS::DBCluster', 'USES_SECRET', 'AWS::SecretsManager::Secret'),
    ('AWS::Cognito::UserPool', 'ENCRYPTED_BY', 'AWS::KMS::Key');

INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT a.account, a.region, a.kind, a.id, b.account, b.region, b.kind, b.id, t.rel,
       CASE a.ord % 3 WHEN 0 THEN 'model' WHEN 1 THEN 'reviewed-rule' ELSE 'inferred-exact' END
FROM ont_triples t
JOIN ont_res a ON a.kind = t.src
JOIN ont_res b ON b.kind = t.tgt AND b.account = a.account AND b.region = a.region
              AND b.ord = 1 + (a.ord - 1) % b.cnt;

-- Role cycle (role-a <-> role-b) and a kind related to itself (Role chain).
INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT a.account, a.region, a.kind, a.id, b.account, b.region, b.kind, b.id, 'REFERENCES', 'model'
FROM ont_res a JOIN ont_res b ON b.kind = a.kind
WHERE a.kind = 'AWS::IAM::Role'
  AND ((a.id = 'role-a' AND b.id = 'role-b') OR (a.id = 'role-b' AND b.id = 'role-a')
       OR (a.n BETWEEN 3 AND 89 AND b.n = a.n + 1));

DROP TABLE ont_triples, ont_res, ont_stage, ont_base, ont_kinds;

-- Totals produced by this script (checked with psql after loading onto fixture.sql):
--   resources: 2,848 added, 2,908 in the database (all deployed)
--   kinds: 39 registered (fixture's EC2 Instance plus 38 added), 23 services
--   edges: 4,787 added (model 1,613, reviewed-rule 1,632, inferred-exact 1,542)
--   relation labels: 12 distinct
--   (from_kind, relation, to_kind) triples: 26 distinct, one of them Role REFERENCES Role
--   edge-less resources: 565 added (40 LogGroups plus kinds with no catalogued label)
--   hub: vpc-hub has 694 IN_VPC neighbours; tags on 71.5% of resources;
--   129 resources changed within the past 3 days; 6 non-ASCII names.
