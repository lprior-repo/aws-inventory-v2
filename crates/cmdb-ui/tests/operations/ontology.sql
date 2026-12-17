-- Ontology demo fixture. Load after fixture.sql with -v items=60 -v dense_map=off.
-- Adds 40 kinds in 23 services across 2 accounts and 3 Regions. Each kind is
-- registered in inventory.kinds with its own kind_N table. Records carry only
-- the fields the deployment rule (crates/deployment/src/rules.rs) reads, so the
-- rows classify as deployed. Relation labels and (from_kind, relation, to_kind)
-- triples are authored in crates/catalog-tool/src/kind_map/. Hub: vpc-hub (111111111111,
-- us-east-1) is the target of IN_VPC from every resource in its cell. Cycle:
-- role-a <-> role-b (ASSUMES_ROLE); a handful of other role-to-role links. Record keys are written in sorted order: the reader rejects other orders.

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
    ('AWS::EC2::VPC', 24, 'vpc-', 'checkout-vpc', 'kind_3'),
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
    ('AWS::IAM::User', 6, 'user-', 'checkout-deploy', 'kind_39'),
    ('AWS::EC2::RouteTable', 36, 'rtb-', 'checkout-routes', 'kind_40'),
    ('AWS::EC2::InternetGateway', 24, 'igw-', 'checkout-igw', 'kind_41');

-- Cells are the 6 (account, Region) pairs; instances 1-600 fill cell 0 so the
-- hub VPC there gets 600 IN_VPC neighbours. Each cell holds one VPC.
CREATE TEMP TABLE ont_base AS
SELECT k.kind, k.idp, k.nprefix, n::int AS n,
       CASE WHEN k.kind = 'AWS::EC2::Instance' AND n <= 600 THEN 0
            WHEN k.kind = 'AWS::EC2::Instance' THEN 1 + (n - 601) % 5
            WHEN k.kind IN ('AWS::EC2::VPC', 'AWS::EC2::InternetGateway') THEN CASE WHEN n = 1 THEN 0 ELSE 1 + (n - 2) % 5 END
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
           END AS name,
           CASE
               WHEN kind = 'AWS::EC2::RouteTable' AND cell = 0 THEN 'vpc-hub'
               WHEN kind = 'AWS::EC2::RouteTable' THEN 'vpc-' || lpad((2 + (cell - 1) + 5 * (((n - 1) / 6) % 4))::text, 8, '0')
               WHEN kind = 'AWS::EC2::InternetGateway' AND n = 1 THEN 'vpc-hub'
               WHEN kind = 'AWS::EC2::InternetGateway' THEN 'vpc-' || lpad(n::text, 8, '0')
           END AS parent_vpc
    FROM keyed y
)
SELECT z.*,
       CASE
           WHEN kind = 'AWS::EC2::Instance' THEN decode('a1655374617465a1644e616d656772756e6e696e67', 'hex')
           WHEN kind = 'AWS::EC2::NetworkInterface' THEN decode('a1705265717565737465724d616e61676564f4', 'hex')
           WHEN kind = 'AWS::EC2::Subnet' THEN decode('a16c44656661756c74466f72417af4', 'hex')
           WHEN kind = 'AWS::EC2::VPC' THEN decode('a269497344656661756c74f4', 'hex') || pg_temp.cbor_text('VpcId') || pg_temp.cbor_text(id)
           WHEN kind = 'AWS::EC2::InternetGateway' THEN decode('a1', 'hex') || pg_temp.cbor_text('Attachments') || decode('81', 'hex') || decode('a1', 'hex') || pg_temp.cbor_text('VpcId') || pg_temp.cbor_text(parent_vpc)
           WHEN kind = 'AWS::EC2::RouteTable' THEN decode('a2', 'hex') || pg_temp.cbor_text('Associations') || decode('81a1', 'hex') || pg_temp.cbor_text('Main') || decode('f4', 'hex') || pg_temp.cbor_text('VpcId') || pg_temp.cbor_text(parent_vpc)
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
-- Labels are the uppercase relation names authored in crates/catalog-tool/src/kind_map/.
-- LogGroups take no part in any triple: they are the 40 edge-less resources.
CREATE TEMP TABLE ont_triples(src text, rel text, tgt text);
INSERT INTO ont_triples VALUES
    ('AWS::EC2::Instance', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::EC2::Instance', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::Instance', 'USES_NETWORK_INTERFACE', 'AWS::EC2::NetworkInterface'),
    ('AWS::EC2::Instance', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::EC2::Instance', 'USES_INSTANCE_PROFILE', 'AWS::IAM::InstanceProfile'),
    ('AWS::EC2::NetworkInterface', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::EC2::NetworkInterface', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::NetworkInterface', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::EC2::Subnet', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::SecurityGroup', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::Volume', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::EC2::Volume', 'ATTACHED_TO', 'AWS::EC2::Instance'),
    ('AWS::EC2::NatGateway', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::EC2::NatGateway', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::EC2::EIP', 'ATTACHED_TO', 'AWS::EC2::NetworkInterface'),
    ('AWS::ElasticLoadBalancingV2::LoadBalancer', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::ElasticLoadBalancingV2::LoadBalancer', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::ElasticLoadBalancingV2::TargetGroup', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::ElasticLoadBalancingV2::TargetGroup', 'USES_INSTANCE', 'AWS::EC2::Instance'),
    ('AWS::ElasticLoadBalancingV2::Listener', 'IN_LOAD_BALANCER', 'AWS::ElasticLoadBalancingV2::LoadBalancer'),
    ('AWS::ElasticLoadBalancingV2::Listener', 'USES_TARGET_GROUP', 'AWS::ElasticLoadBalancingV2::TargetGroup'),
    ('AWS::ElasticLoadBalancingV2::Listener', 'USES_CERTIFICATE', 'AWS::CertificateManager::Certificate'),
    ('AWS::Lambda::Function', 'ASSUMES_ROLE', 'AWS::IAM::Role'),
    ('AWS::Lambda::Function', 'IN_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::Lambda::Function', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::Lambda::Function', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::Lambda::Function', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::Lambda::Function', 'IN_TARGET_GROUP', 'AWS::ElasticLoadBalancingV2::TargetGroup'),
    ('AWS::RDS::DBInstance', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::RDS::DBInstance', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::RDS::DBInstance', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::RDS::DBInstance', 'USES_SECRET', 'AWS::SecretsManager::Secret'),
    ('AWS::RDS::DBInstance', 'IN_CLUSTER', 'AWS::RDS::DBCluster'),
    ('AWS::RDS::DBCluster', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::RDS::DBCluster', 'USES_SECRET', 'AWS::SecretsManager::Secret'),
    ('AWS::RDS::DBCluster', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::SNS::Topic', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::SNS::Topic', 'DELIVERS_TO', 'AWS::SQS::Queue'),
    ('AWS::SecretsManager::Secret', 'USES_KEY', 'AWS::KMS::Key'),
    ('AWS::Cognito::UserPool', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::Cognito::UserPool', 'ASSUMES_ROLE', 'AWS::IAM::Role'),
    ('AWS::SQS::Queue', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::IAM::Role', 'USES_POLICY', 'AWS::IAM::ManagedPolicy'),
    ('AWS::IAM::ManagedPolicy', 'POLICY_OF', 'AWS::IAM::Role'),
    ('AWS::IAM::InstanceProfile', 'USES_ROLE', 'AWS::IAM::Role'),
    ('AWS::IAM::User', 'MEMBER_OF', 'AWS::IAM::Group'),
    ('AWS::IAM::User', 'IN_GROUP', 'AWS::IAM::Group'),
    ('AWS::IAM::Group', 'USES_POLICY', 'AWS::IAM::ManagedPolicy'),
    ('AWS::DynamoDB::Table', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::S3::Bucket', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::S3::Bucket', 'LOGS_TO', 'AWS::S3::Bucket'),
    ('AWS::S3::Bucket', 'NOTIFIES_TOPIC', 'AWS::SNS::Topic'),
    ('AWS::ECS::Cluster', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::ECS::Service', 'IN_CLUSTER', 'AWS::ECS::Cluster'),
    ('AWS::ECS::Service', 'USES_LOAD_BALANCER', 'AWS::ElasticLoadBalancingV2::LoadBalancer'),
    ('AWS::ECS::Service', 'USES_SECURITY_GROUP', 'AWS::EC2::SecurityGroup'),
    ('AWS::ECS::Service', 'USES_SUBNET', 'AWS::EC2::Subnet'),
    ('AWS::ECS::Service', 'CONFIGURES', 'AWS::ECS::TaskDefinition'),
    ('AWS::ECS::TaskDefinition', 'ASSUMES_ROLE', 'AWS::IAM::Role'),
    ('AWS::ECS::TaskDefinition', 'USES_SECRET', 'AWS::SecretsManager::Secret'),
    ('AWS::CloudFront::Distribution', 'USES_CERTIFICATE', 'AWS::CertificateManager::Certificate'),
    ('AWS::CloudFront::Distribution', 'FOR_WEB_ACL', 'AWS::WAFv2::WebACL'),
    ('AWS::CloudFront::Distribution', 'CONNECTS_TO', 'AWS::S3::Bucket'),
    ('AWS::CertificateManager::Certificate', 'FOR_HOSTED_ZONE', 'AWS::Route53::HostedZone'),
    ('AWS::Route53::HostedZone', 'IN_VPC', 'AWS::EC2::VPC'),
    ('AWS::ECR::Repository', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::CloudWatch::Alarm', 'USES_TOPIC', 'AWS::SNS::Topic'),
    ('AWS::StepFunctions::StateMachine', 'USES_ROLE', 'AWS::IAM::Role'),
    ('AWS::StepFunctions::StateMachine', 'CONNECTS_TO', 'AWS::Lambda::Function'),
    ('AWS::SSM::Parameter', 'ENCRYPTED_BY', 'AWS::KMS::Key'),
    ('AWS::Scheduler::Schedule', 'USES_ROLE', 'AWS::IAM::Role'),
    ('AWS::Scheduler::Schedule', 'CONNECTS_TO', 'AWS::StepFunctions::StateMachine'),
    ('AWS::EC2::Subnet', 'USES_ROUTE_TABLE', 'AWS::EC2::RouteTable');

INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT a.account, a.region, a.kind, a.id, b.account, b.region, b.kind, b.id, t.rel,
       CASE a.ord % 3 WHEN 0 THEN 'model' WHEN 1 THEN 'reviewed-rule' ELSE 'inferred-exact' END
FROM ont_triples t
JOIN ont_res a ON a.kind = t.src
JOIN ont_res b ON b.kind = t.tgt AND b.account = a.account AND b.region = a.region
              AND b.ord = 1 + (a.ord - 1 + CASE WHEN a.kind = b.kind THEN 1 ELSE 0 END) % b.cnt
WHERE NOT (a.kind = b.kind AND a.id = b.id);

-- Each internet gateway is attached to the VPC its record names; each route table sits in its VPC.
INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT a.account, a.region, a.kind, a.id, b.account, b.region, b.kind, b.id,
       CASE a.kind WHEN 'AWS::EC2::InternetGateway' THEN 'ATTACHED_TO' ELSE 'IN_VPC' END,
       CASE a.ord % 3 WHEN 0 THEN 'model' WHEN 1 THEN 'reviewed-rule' ELSE 'inferred-exact' END
FROM ont_res a JOIN ont_res b ON b.kind = 'AWS::EC2::VPC' AND b.account = a.account AND b.region = a.region
                             AND b.id = a.parent_vpc
WHERE a.kind IN ('AWS::EC2::InternetGateway', 'AWS::EC2::RouteTable');

-- Role cycle (role-a <-> role-b) and a handful of role-to-role links (Role chain), both ASSUMES_ROLE.
INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT a.account, a.region, a.kind, a.id, b.account, b.region, b.kind, b.id, 'ASSUMES_ROLE', 'model'
FROM ont_res a JOIN ont_res b ON b.kind = a.kind
WHERE a.kind = 'AWS::IAM::Role'
  AND ((a.id = 'role-a' AND b.id = 'role-b') OR (a.id = 'role-b' AND b.id = 'role-a')
       OR (a.n BETWEEN 3 AND 7 AND b.n = a.n + 1));

-- Fixture instances with no edge yet (all but the few fixture.sql wires) get a
-- subnet and VPC in their own account and Region, so the fixture's 60 rows are
-- connected too. Only the fixture's rows (ids i-0000xx) are touched.
CREATE TEMP TABLE ont_fixture_free AS
SELECT r.account, r.region, r.id, row_number() OVER (PARTITION BY r.account, r.region ORDER BY r.id) AS ord
FROM inventory.resources r
WHERE r.kind = 'AWS::EC2::Instance' AND r.id LIKE 'i-0000%'
  AND NOT EXISTS (SELECT 1 FROM inventory.edges e
                  WHERE (e.from_account, e.from_region, e.from_kind, e.from_id) = (r.account, r.region, r.kind, r.id)
                     OR (e.to_account, e.to_region, e.to_kind, e.to_id) = (r.account, r.region, r.kind, r.id));
INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT f.account, f.region, 'AWS::EC2::Instance', f.id, b.account, b.region, b.kind, b.id, 'IN_SUBNET', 'model'
FROM ont_fixture_free f
JOIN ont_res b ON b.kind = 'AWS::EC2::Subnet' AND b.account = f.account AND b.region = f.region
              AND b.ord = 1 + (f.ord - 1) % b.cnt;
INSERT INTO inventory.edges(from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation, source)
SELECT f.account, f.region, 'AWS::EC2::Instance', f.id, b.account, b.region, b.kind, b.id, 'IN_VPC', 'reviewed-rule'
FROM ont_fixture_free f
JOIN ont_res b ON b.kind = 'AWS::EC2::VPC' AND b.account = f.account AND b.region = f.region
              AND b.ord = 1 + (f.ord - 1) % b.cnt;

DROP TABLE ont_fixture_free, ont_triples, ont_res, ont_stage, ont_base, ont_kinds;

-- Sanity: no edge may join a resource to itself, and every endpoint must be a stored resource.
DO $$
DECLARE bad bigint;
BEGIN
    SELECT count(*) INTO bad FROM inventory.edges
    WHERE (from_account, from_region, from_kind, from_id) = (to_account, to_region, to_kind, to_id);
    IF bad > 0 THEN RAISE EXCEPTION 'ontology.sql: % self-loop edges', bad; END IF;
    SELECT count(*) INTO bad FROM inventory.edges e
    WHERE NOT EXISTS (SELECT 1 FROM inventory.resources r
                      WHERE (r.account, r.region, r.kind, r.id) = (e.from_account, e.from_region, e.from_kind, e.from_id))
       OR NOT EXISTS (SELECT 1 FROM inventory.resources r
                      WHERE (r.account, r.region, r.kind, r.id) = (e.to_account, e.to_region, e.to_kind, e.to_id));
    IF bad > 0 THEN RAISE EXCEPTION 'ontology.sql: % edges with a missing endpoint', bad; END IF;
END
$$;

-- Totals (psql after loading onto fixture.sql; fixture rows included in resources and edges):
--   resources: 2,986 (60 from fixture.sql, 2,926 added); all deployed
--   kinds: 41 (fixture's EC2 Instance plus 40 added, including EC2 RouteTable and InternetGateway); 23 services
--   edges: 8,819 added here (model, reviewed-rule and inferred-exact, rotated by row), plus 4 fixture edges
--   relation labels added: 32 distinct, all uppercase names from crates/catalog-tool/src/kind_map/
--   (from_kind, relation, to_kind) triples added: 76 distinct, one of them the Role ASSUMES_ROLE Role link
--   self-loops: 0 (checked by the final statement, which raises if any edge joins a resource to itself)
--   edge-less resources: 40 (exactly the LogGroups, which take part in no triple)
--   hub: vpc-hub is the IN_VPC target of 760 resources (600 instances plus the rest of its cell)
--   tags on about 71% of resources; about 5% of resources changed within the past 3 days; 6 non-ASCII names
