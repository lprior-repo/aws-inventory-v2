CREATE SCHEMA inventory;
CREATE TABLE inventory.metadata(key text PRIMARY KEY,value bytea NOT NULL);
CREATE TABLE inventory.resources(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,name text,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,PRIMARY KEY(account,region,kind,id));
CREATE TABLE inventory.kinds(kind text PRIMARY KEY,table_name text NOT NULL UNIQUE);
CREATE TABLE inventory.tags(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,tag_key text NOT NULL,tag_value text NOT NULL,PRIMARY KEY(account,region,kind,id,tag_key));
CREATE TABLE inventory.tag_observations(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,coverage text NOT NULL CHECK(coverage IN('complete','partial','failed','unobserved')),observed_at bigint NOT NULL CHECK(observed_at>=0),last_complete_at bigint CHECK(last_complete_at>=0),dedicated_sweep text NOT NULL DEFAULT '',dedicated_coverage text NOT NULL DEFAULT '' CHECK(dedicated_coverage IN('','complete','partial','failed','unobserved')),dedicated_scope bytea,observation_scope bytea,observation_sweep text NOT NULL DEFAULT '',inline_sweep text NOT NULL DEFAULT '',selected_source text NOT NULL DEFAULT '' CHECK(selected_source IN('','inline','dedicated')),selected_observed_at bigint,selected_sweep text NOT NULL DEFAULT '',payload_source text NOT NULL DEFAULT '' CHECK(payload_source IN('','inline','dedicated')),payload_sweep text NOT NULL DEFAULT '',dedicated_observed_at bigint CHECK(dedicated_observed_at>=0),dedicated_last_complete_at bigint CHECK(dedicated_last_complete_at>=0),PRIMARY KEY(account,region,kind,id),FOREIGN KEY(account,region,kind,id) REFERENCES inventory.resources(account,region,kind,id) ON DELETE CASCADE);
CREATE TABLE inventory.edges(from_account text NOT NULL,from_region text NOT NULL,from_kind text NOT NULL,from_id text NOT NULL,to_account text NOT NULL,to_region text NOT NULL,to_kind text NOT NULL,to_id text NOT NULL,relation text NOT NULL,source text NOT NULL,PRIMARY KEY(from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source));
INSERT INTO inventory.metadata VALUES ('schema_version', convert_to('14', 'UTF8'));
INSERT INTO inventory.kinds VALUES ('AWS::EC2::Instance','kind_0'),('AWS::S3::Bucket','kind_1'),('AWS::Lambda::Function','kind_2'),('AWS::EC2::VPC','kind_3');
CREATE TABLE inventory.kind_0(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_1(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_2(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_3(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
INSERT INTO inventory.resources VALUES
('111111111111','us-east-1','AWS::EC2::Instance','i-001','instance one',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('111111111111','us-east-1','AWS::EC2::Instance','i-002','instance two',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('111111111111','us-east-1','AWS::EC2::Instance','i-003','instance three',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('111111111111','us-east-1','AWS::S3::Bucket','bucket-1','bucket one',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('111111111111','us-east-1','AWS::Lambda::Function','fn-1','function one',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('111111111111','us-east-1','AWS::Lambda::Function','fn-2','function three',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('111111111111','us-east-1','AWS::EC2::VPC','vpc-2','vpc two',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('222222222222','eu-west-1','AWS::EC2::Instance','i-001','instance four',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('222222222222','eu-west-1','AWS::EC2::Instance','i-004','instance five',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('222222222222','eu-west-1','AWS::S3::Bucket','bucket-2','bucket two',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('222222222222','eu-west-1','AWS::S3::Bucket','bucket-3','bucket three',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('222222222222','eu-west-1','AWS::Lambda::Function','fn-2','function two',decode(repeat('aa',32),'hex'),1764700000000,1764709000000),
('222222222222','eu-west-1','AWS::EC2::VPC','vpc-1','vpc one',decode(repeat('aa',32),'hex'),1764700000000,1764709000000);
INSERT INTO inventory.kind_0 SELECT account,region,id,decode('a1655374617465a1644e616d656772756e6e696e67','hex'),content_hash FROM inventory.resources WHERE kind='AWS::EC2::Instance';
INSERT INTO inventory.kind_1 SELECT account,region,id,decode('a1655374617465a1644e616d656772756e6e696e67','hex'),content_hash FROM inventory.resources WHERE kind='AWS::S3::Bucket';
INSERT INTO inventory.kind_2 SELECT account,region,id,decode('a1655374617465a1644e616d656772756e6e696e67','hex'),content_hash FROM inventory.resources WHERE kind='AWS::Lambda::Function';
INSERT INTO inventory.kind_3 SELECT account,region,id,decode('a1655374617465a1644e616d656772756e6e696e67','hex'),content_hash FROM inventory.resources WHERE kind='AWS::EC2::VPC';
INSERT INTO inventory.tags VALUES
('111111111111','us-east-1','AWS::EC2::Instance','i-001','owner','alice'),
('111111111111','us-east-1','AWS::EC2::Instance','i-001','env','prod'),
('111111111111','us-east-1','AWS::EC2::Instance','i-002','owner','alice'),
('111111111111','us-east-1','AWS::EC2::Instance','i-002','env','prod'),
('111111111111','us-east-1','AWS::EC2::Instance','i-002','team','platform'),
('111111111111','us-east-1','AWS::S3::Bucket','bucket-1','owner','bob'),
('111111111111','us-east-1','AWS::S3::Bucket','bucket-1','env','staging'),
('222222222222','eu-west-1','AWS::EC2::Instance','i-001','owner','alice'),
('222222222222','eu-west-1','AWS::EC2::VPC','vpc-1','owner','carol'),
('222222222222','eu-west-1','AWS::Lambda::Function','fn-2','env',''),
('111111111111','us-east-1','AWS::Lambda::Function','fn-2','owner','alice');
INSERT INTO inventory.tag_observations(account,region,kind,id,coverage,observed_at,last_complete_at) SELECT account,region,kind,id,CASE WHEN id='i-004' THEN 'unobserved' ELSE 'complete' END,1764709000000,CASE WHEN id='i-004' THEN NULL ELSE 1764709000000 END FROM inventory.resources;
INSERT INTO inventory.edges VALUES
('111111111111','us-east-1','AWS::EC2::VPC','vpc-2','111111111111','us-east-1','AWS::EC2::Instance','i-001','contains','catalog'),
('111111111111','us-east-1','AWS::EC2::VPC','vpc-2','111111111111','us-east-1','AWS::EC2::Instance','i-002','contains','catalog'),
('111111111111','us-east-1','AWS::EC2::Instance','i-001','111111111111','us-east-1','AWS::S3::Bucket','bucket-1','contains','catalog'),
('111111111111','us-east-1','AWS::EC2::Instance','i-001','222222222222','eu-west-1','AWS::EC2::Instance','i-001','replica','catalog');
