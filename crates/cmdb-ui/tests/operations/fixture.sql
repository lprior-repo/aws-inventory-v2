\if :{?items}
\else
\set items 1201
\endif
\if :{?dense_map}
\else
\set dense_map off
\endif
CREATE SCHEMA inventory;
CREATE TABLE inventory.metadata(key text PRIMARY KEY,value bytea NOT NULL);
CREATE TABLE inventory.resources(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,name text,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,PRIMARY KEY(account,region,kind,id));
CREATE TABLE inventory.kinds(kind text PRIMARY KEY,table_name text NOT NULL UNIQUE);
CREATE TABLE inventory.tags(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,tag_key text NOT NULL,tag_value text NOT NULL,PRIMARY KEY(account,region,kind,id,tag_key),FOREIGN KEY(account,region,kind,id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE);
CREATE TABLE inventory.tag_observations(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,coverage text NOT NULL CHECK(coverage IN('complete','partial','failed','unobserved')),observed_at bigint NOT NULL CHECK(observed_at>=0),last_complete_at bigint CHECK(last_complete_at>=0),dedicated_sweep text NOT NULL DEFAULT '',dedicated_coverage text NOT NULL DEFAULT '' CHECK(dedicated_coverage IN('','complete','partial','failed','unobserved')),dedicated_scope bytea,observation_scope bytea,observation_sweep text NOT NULL DEFAULT '',inline_sweep text NOT NULL DEFAULT '',selected_source text NOT NULL DEFAULT '' CHECK(selected_source IN('','inline','dedicated')),selected_observed_at bigint,selected_sweep text NOT NULL DEFAULT '',payload_source text NOT NULL DEFAULT '' CHECK(payload_source IN('','inline','dedicated')),payload_sweep text NOT NULL DEFAULT '',dedicated_observed_at bigint CHECK(dedicated_observed_at>=0),dedicated_last_complete_at bigint CHECK(dedicated_last_complete_at>=0),PRIMARY KEY(account,region,kind,id),FOREIGN KEY(account,region,kind,id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE);
CREATE TABLE inventory.edges(from_account text NOT NULL,from_region text NOT NULL,from_kind text NOT NULL,from_id text NOT NULL,to_account text NOT NULL,to_region text NOT NULL,to_kind text NOT NULL,to_id text NOT NULL,relation text NOT NULL,source text NOT NULL,PRIMARY KEY(from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source),FOREIGN KEY(from_account,from_region,from_kind,from_id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE,FOREIGN KEY(to_account,to_region,to_kind,to_id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE);
CREATE TABLE inventory.resource_parents(parent_account text NOT NULL,parent_region text NOT NULL,parent_kind text NOT NULL,parent_id text NOT NULL,child_account text NOT NULL,child_region text NOT NULL,child_kind text NOT NULL,child_id text NOT NULL,scope_key bytea NOT NULL,PRIMARY KEY(parent_account,parent_region,parent_kind,parent_id,child_account,child_region,child_kind,child_id,scope_key),FOREIGN KEY(parent_account,parent_region,parent_kind,parent_id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE,FOREIGN KEY(child_account,child_region,child_kind,child_id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE);
INSERT INTO inventory.metadata VALUES ('schema_version', convert_to('14', 'UTF8'));
INSERT INTO inventory.metadata VALUES ('reviewed_catalog', decode('a501040267666978747572650380184840184940','hex'));
INSERT INTO inventory.metadata SELECT 'catalog_digest', sha256(value) FROM inventory.metadata WHERE key='reviewed_catalog';
INSERT INTO inventory.kinds VALUES ('AWS::EC2::Instance','kind_0');
CREATE TABLE inventory.kind_0(account text, region text, id text, record bytea, content_hash bytea, PRIMARY KEY(account,region,id));
INSERT INTO inventory.resources
SELECT CASE WHEN i%2=0 THEN '111111111111' ELSE '222222222222' END,
       CASE WHEN i%3=0 THEN 'eu-west-1' ELSE 'us-east-1' END,
       'AWS::EC2::Instance', 'i-' || lpad(i::text,6,'0'), 'Checkout worker ' || i,
       decode(repeat('aa',32),'hex'), 1764700000000, 1764709000000
FROM generate_series(1, :items) AS i;
INSERT INTO inventory.kind_0 SELECT account,region,id,decode('a1655374617465a1644e616d656772756e6e696e67','hex'),content_hash FROM inventory.resources;
UPDATE inventory.kind_0 SET record=decode('a2655374617465a1644e616d656772756e6e696e6761785a00a80000' || repeat('00',11010048),'hex') WHERE id='i-000001';
INSERT INTO inventory.tags SELECT account,region,kind,id,'Environment', CASE WHEN account='111111111111' THEN 'staging' ELSE 'production' END FROM inventory.resources;
INSERT INTO inventory.tag_observations(account,region,kind,id,coverage,observed_at,last_complete_at)
SELECT account,region,kind,id,'complete',1764709000000,1764709000000 FROM inventory.resources;
INSERT INTO inventory.edges
SELECT a.account,a.region,a.kind,a.id,b.account,b.region,b.kind,b.id,'depends_on','catalog'
FROM inventory.resources a JOIN inventory.resources b ON b.id IN ('i-000002','i-000003') WHERE a.id='i-000001';
INSERT INTO inventory.tags
SELECT r.account,r.region,r.kind,r.id,'label-' || lpad(i::text,2,'0'),
       CASE i WHEN 12 THEN '製品 · Göteborg' ELSE 'fixture-' || i END
FROM inventory.resources r CROSS JOIN generate_series(1,12) AS i
WHERE r.id='i-000006';
CREATE TABLE inventory.sweeps(
    sweep_id text PRIMARY KEY, account text NOT NULL, partition text NOT NULL DEFAULT 'aws',
    started_at bigint NOT NULL, ended_at bigint NOT NULL DEFAULT 0,
    completed bigint NOT NULL DEFAULT 0
);
CREATE TABLE inventory.scope_outcomes(
    sweep_id text NOT NULL, scope_key bytea NOT NULL, outcome text NOT NULL,
    observed_at bigint NOT NULL, detail text, PRIMARY KEY(sweep_id,scope_key)
);
CREATE TABLE inventory.retained_sweep_lineages(
    account text NOT NULL, partition text NOT NULL, last_sequence bigint NOT NULL,
    history_trusted boolean NOT NULL DEFAULT false, PRIMARY KEY(account,partition)
);
CREATE TABLE inventory.retained_sweeps(
    sweep_id text PRIMARY KEY REFERENCES inventory.sweeps(sweep_id) ON DELETE CASCADE,
    account text NOT NULL, partition text NOT NULL, sequence bigint NOT NULL
);
WITH sample(account, region, service, operation, outcome, age_offset, sweep_id) AS (
  VALUES
    ('111111111111','us-east-1','ec2','DescribeInstances','partial',100000,'sweep-26'),
    ('111111111111','us-east-1','ec2','DescribeInstances','complete',7600000,'sweep-23'),
    ('111111111111','eu-west-1','ec2','DescribeInstances','complete',30000,'sweep-26'),
    ('222222222222','eu-west-1','ec2','DescribeInstances','failed',910000,'sweep-24'),
    ('222222222222','us-east-1','ec2','DescribeInstances','inaccessible',410000,'sweep-24'),
    ('222222222222','us-east-1','rds','DescribeDBInstances','unsupported',700000000,'sweep-24'),
    ('222222222222','eu-west-1','lambda','ListFunctions','unobserved',510000,'sweep-24'),
    ('222222222222','us-east-1','lambda','ListEventSourceMappings','unobserved',120000,'sweep-24')
)
INSERT INTO inventory.scope_outcomes
SELECT sweep_id, int4send(length(account)) || convert_to(account,'UTF8')
              || int4send(length(region)) || convert_to(region,'UTF8')
              || int4send(length(service)) || convert_to(service,'UTF8')
              || int4send(length(operation)) || convert_to(operation,'UTF8') || decode('00','hex'),
       outcome, extract(epoch from transaction_timestamp())::bigint*1000 - age_offset,
       CASE
         WHEN outcome='failed' THEN 'other: API executor error: permanent API failure: HTTP 404 Not Found: hidden-sentinel'
         WHEN operation='ListFunctions' THEN 'AWS service has no reviewed endpoint in this Region'
         WHEN operation='ListEventSourceMappings' THEN 'The system resolver returned no address for the AWS service endpoint'
       END
FROM sample;
INSERT INTO inventory.retained_sweep_lineages(account,partition,last_sequence,history_trusted)
VALUES ('111111111111','aws',2,true),('222222222222','aws',1,true);
INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at,ended_at,completed)
VALUES ('sweep-23','111111111111','aws',1764700000000,1764709000000,1),
       ('sweep-26','111111111111','aws',1764700000000,1764709000000,1),
       ('sweep-24','222222222222','aws',1764700000000,1764709000000,1);
INSERT INTO inventory.retained_sweeps(sweep_id,account,partition,sequence)
VALUES ('sweep-23','111111111111','aws',1),('sweep-26','111111111111','aws',2),
       ('sweep-24','222222222222','aws',1);
INSERT INTO inventory.edges
SELECT a.account,a.region,a.kind,a.id,b.account,b.region,b.kind,b.id,'routes_to','fixture'
FROM inventory.resources a CROSS JOIN inventory.resources b
WHERE a.id='i-000003' AND b.id='i-000004';
\if :dense_map
\else
INSERT INTO inventory.edges
SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,'fixture-secondary'
FROM inventory.edges WHERE from_id='i-000003' AND to_id='i-000004';
INSERT INTO inventory.edges
SELECT a.account,a.region,a.kind,a.id,b.account,b.region,b.kind,b.id,'connects_to','fixture'
FROM inventory.resources a CROSS JOIN inventory.resources b
WHERE a.id BETWEEN 'i-000150' AND 'i-000214' AND b.id='i-000100';
\endif
UPDATE inventory.kind_0 SET record=decode('a4655374617465a1644e616d656772756e6e696e676d636f6e66696775726174696f6ea369656e63727970746564f56c696e7374616e636554797065696d37672e6c61726765687265706c6963617303676e6574776f726ba2677375626e657473826b7375626e65742d626c75656c7375626e65742d677265656e637670636c7670632d636f6d6d65726365656f776e65726b506c6174666f726d20cea9','hex') WHERE id='i-000002';
UPDATE inventory.kind_0 SET record=decode('a4655374617465a1644e616d656772756e6e696e676d636f6e66696775726174696f6ea369656e63727970746564f56c696e7374616e636554797065696d37672e6c61726765687265706c6963617305676e6574776f726ba2677375626e657473826b7375626e65742d626c75656c7375626e65742d616d626572637670636c7670632d636f6d6d65726365656f776e6572f6','hex') WHERE id='i-000006';
UPDATE inventory.resources SET content_hash=decode(repeat('bb',32),'hex') WHERE id='i-000006';
UPDATE inventory.kind_0 SET content_hash=decode(repeat('bb',32),'hex') WHERE id='i-000006';

CREATE INDEX edges_to_ordered_endpoint ON inventory.edges(
    to_account COLLATE "C", to_region COLLATE "C", to_kind COLLATE "C", to_id COLLATE "C",
    from_account COLLATE "C", from_region COLLATE "C", from_kind COLLATE "C", from_id COLLATE "C",
    relation COLLATE "C", source COLLATE "C"
);
