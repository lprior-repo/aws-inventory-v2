-- A separate post-baseline fixture for the relationship map. The first three
-- HAL scenarios keep using fixture.sql alone, so their resource-count checks
-- remain stable.
INSERT INTO inventory.kinds(kind,table_name) VALUES
    ('AWS::EC2::NetworkInterface','kind_1'),
    ('AWS::EC2::Subnet','kind_2'),
    ('AWS::EC2::VPC','kind_3'),
    ('AWS::RDS::DBInstance','kind_4'),
    ('AWS::EC2::SecurityGroup','kind_5');

CREATE TABLE inventory.kind_1(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_2(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_3(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_4(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));
CREATE TABLE inventory.kind_5(account text,region text,id text,record bytea,content_hash bytea,PRIMARY KEY(account,region,id));

INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES
    ('111111111111','us-east-1','AWS::EC2::NetworkInterface','eni-0aa001','checkout-app-primary ENI',decode(repeat('bb',32),'hex'),1764700000000,1764709000000),
    ('111111111111','us-east-1','AWS::EC2::Subnet','subnet-0bb002','checkout-private-a',decode(repeat('cc',32),'hex'),1764700000000,1764709000000),
    ('111111111111','us-east-1','AWS::EC2::VPC','vpc-0cc003','checkout-prod-vpc',decode(repeat('dd',32),'hex'),1764700000000,1764709000000),
    ('111111111111','us-east-1','AWS::RDS::DBInstance','db-0dd004','checkout-primary-db',decode(repeat('ee',32),'hex'),1764700000000,1764709000000),
    ('111111111111','us-east-1','AWS::EC2::SecurityGroup','sg-0ee005','checkout-db-access',decode(repeat('ff',32),'hex'),1764700000000,1764709000000);

INSERT INTO inventory.kind_1 SELECT account,region,id,decode('a1705265717565737465724d616e61676564f4','hex'),content_hash FROM inventory.resources WHERE kind='AWS::EC2::NetworkInterface';
INSERT INTO inventory.kind_2 SELECT account,region,id,decode('a16c44656661756c74466f72417af4','hex'),content_hash FROM inventory.resources WHERE kind='AWS::EC2::Subnet';
INSERT INTO inventory.kind_3 SELECT account,region,id,decode('a169497344656661756c74f4','hex'),content_hash FROM inventory.resources WHERE kind='AWS::EC2::VPC';
INSERT INTO inventory.kind_4 SELECT account,region,id,decode('a0','hex'),content_hash FROM inventory.resources WHERE kind='AWS::RDS::DBInstance';
INSERT INTO inventory.kind_5 SELECT account,region,id,decode('a16947726f75704e616d6572636865636b6f75742d64622d616363657373','hex'),content_hash FROM inventory.resources WHERE kind='AWS::EC2::SecurityGroup';

INSERT INTO inventory.edges(from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source) VALUES
    ('222222222222','us-east-1','AWS::EC2::Instance','i-000001','111111111111','us-east-1','AWS::EC2::NetworkInterface','eni-0aa001','attached_to','aws-config'),
    ('111111111111','us-east-1','AWS::EC2::NetworkInterface','eni-0aa001','111111111111','us-east-1','AWS::EC2::Subnet','subnet-0bb002','in_subnet','aws-config'),
    ('111111111111','us-east-1','AWS::RDS::DBInstance','db-0dd004','111111111111','us-east-1','AWS::EC2::Subnet','subnet-0bb002','in_subnet','aws-config'),
    ('111111111111','us-east-1','AWS::EC2::Subnet','subnet-0bb002','111111111111','us-east-1','AWS::EC2::VPC','vpc-0cc003','in_vpc','aws-config'),
    ('111111111111','us-east-1','AWS::RDS::DBInstance','db-0dd004','111111111111','us-east-1','AWS::EC2::SecurityGroup','sg-0ee005','uses_security_group','aws-config'),
    ('111111111111','us-east-1','AWS::EC2::SecurityGroup','sg-0ee005','111111111111','us-east-1','AWS::EC2::VPC','vpc-0cc003','in_vpc','aws-config');
