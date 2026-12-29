#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::Case;

pub const SCALAR_CASES: &[Case] = &[
    (
        "Everything",
        "<Result><Scalars><Text>a &lt;b&gt; &amp; &#x41;&#66; &quot;q&apos;</Text><Flag>true</Flag><Tiny>-128</Tiny><Small>32767</Small><Number>-2147483648</Number><Big>9223372036854775807</Big><Ratio>1.5</Ratio><Precise>-2.25e3</Precise><Data>aGVsbG8=</Data><When>2024-03-05T10:20:30.25Z</When><Mode>FUTURE_VALUE</Mode><Level>3</Level><Epoch>1700000000.5</Epoch><Http>Tue, 29 Apr 2014 18:30:38 GMT</Http><Local>2024-03-05T12:20:30+02:00</Local><Nothing/><Unknown><Deep>x</Deep></Unknown></Scalars></Result>",
        r#"{Scalars={Big=9223372036854775807,Data=b[104, 101, 108, 108, 111],Epoch=t1700000000.500000000,Flag=true,Http=t1398796238.0,Level=3,Local=t1709634030.0,Mode="FUTURE_VALUE",Nothing=null,Number=-2147483648,Precise=f-2250,Ratio=f1.5,Small=32767,Text="a <b> & AB \"q'",Tiny=-128,When=t1709634030.250000000}}"#,
    ),
    (
        "Everything",
        "<Result><Scalars><Text></Text><Mode/></Scalars></Result>",
        r#"{Scalars={Mode="",Text=""}}"#,
    ),
    (
        "Everything",
        "<Result><Scalars><Ratio>NaN</Ratio><Precise>-Infinity</Precise></Scalars></Result>",
        "{Scalars={Precise=f-inf,Ratio=fNaN}}",
    ),
    (
        "Everything",
        "<Result><Scalars><Ratio>0.1</Ratio><Flag>false</Flag></Scalars></Result>",
        "{Scalars={Flag=false,Ratio=f0.10000000149011612}}",
    ),
    (
        "Everything",
        r#"<Result id="root-7" version="12" other="x"><id>element</id></Result>"#,
        r#"{Id="root-7",Version=12}"#,
    ),
    (
        "Everything",
        r#"<x:Result xmlns:x="urn:x"><x:renamedValue>5</x:renamedValue><x:Names><x:member>p</x:member></x:Names></x:Result>"#,
        r#"{Names=["p"],Renamed=5}"#,
    ),
    (
        "Everything",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Result xmlns=\"urn:doc\">\n  <renamedValue>8</renamedValue>\n  <Header>h</Header>\n</Result>\n",
        "{Renamed=8}",
    ),
];

pub const COLLECTION_CASES: &[Case] = &[
    (
        "Everything",
        "<Result><Names><member>a</member><other>x</other><member></member><member/></Names></Result>",
        r#"{Names=["a","",""]}"#,
    ),
    ("Everything", "<Result><Names/></Result>", "{Names=[]}"),
    (
        "Everything",
        "<Result><Names></Names><Tags/></Result>",
        "{Names=[],Tags=<>}",
    ),
    (
        "Everything",
        "<Result><Names><member>a</member></Names><Names><member>b</member></Names></Result>",
        r#"{Names=["b"]}"#,
    ),
    (
        "Everything",
        "<Result><Items><item><Name>n</Name><Count>4</Count></item><item/><member><Name>skipped</Name></member></Items></Result>",
        r#"{Items=[{Count=4,Kind="no value was set",Name="n"},{Count=0,Kind="no value was set"}]}"#,
    ),
    (
        "Everything",
        "<Result><Tags><entry><key>k1</key><value>v1</value></entry><entry><value>v2</value><key>k2</key></entry><other/></Tags></Result>",
        r#"{Tags=<k1:"v1",k2:"v2">}"#,
    ),
    (
        "Everything",
        "<Result><Custom><entry><Attr>a</Attr><Val>1</Val><key>z</key></entry></Custom></Result>",
        "{Custom=<a:1>}",
    ),
    (
        "Everything",
        "<Result><FlatName>a</FlatName><renamedValue>7</renamedValue><FlatName>b</FlatName><FlatTag><Attr>x</Attr><Val>1</Val></FlatTag><FlatTag><Attr>y</Attr><Val>2</Val></FlatTag><Renamed>9</Renamed></Result>",
        r#"{FlatNames=["a","b"],FlatTags=<x:1,y:2>,Renamed=7}"#,
    ),
    (
        "Everything",
        "<Result><Stamps><member>1</member><member>2.5</member></Stamps></Result>",
        "{Stamps=[t1.0,t2.500000000]}",
    ),
];

pub const STRUCTURE_CASES: &[Case] = &[
    (
        "Everything",
        "<Result><Leaf/></Result>",
        r#"{Leaf={Count=0,Kind="no value was set"}}"#,
    ),
    (
        "Everything",
        "<Result><Leaf><Kind>K</Kind><Count>2</Count><Count>3</Count></Leaf></Result>",
        r#"{Leaf={Count=3,Kind="K"}}"#,
    ),
    (
        "Everything",
        "<Result><Header>h</Header><renamedValue>1</renamedValue><Renamed>9</Renamed></Result>",
        "{Renamed=1}",
    ),
    ("Everything", "<Result/>", "{}"),
    (
        "Everything",
        "<Result><Node><Label>a</Label><Next><Label>b</Label></Next></Node></Result>",
        r#"{Node={Label="a",Next={Label="b"}}}"#,
    ),
];

pub const UNION_CASES: &[Case] = &[
    (
        "Everything",
        "<Result><Choice><Text>t</Text></Choice></Result>",
        r#"{Choice={Text="t"}}"#,
    ),
    (
        "Everything",
        "<Result><Choice><Nested><Nested><Leaf><Name>n</Name></Leaf></Nested></Nested></Choice></Result>",
        r#"{Choice={Nested={Nested={Leaf={Count=0,Kind="no value was set",Name="n"}}}}}"#,
    ),
    (
        "Everything",
        "<Result><Choice><Nothing/></Choice></Result>",
        "{Choice={Nothing=null}}",
    ),
    (
        "Everything",
        "<Result><Choice><Text>a</Text><Leaf/></Choice></Result>",
        r#"{Choice={Leaf={Count=0,Kind="no value was set"}}}"#,
    ),
    (
        "Everything",
        "<Result><Choice><Future>1</Future><Text>t</Text></Choice></Result>",
        r#"{Choice={Text="t"}}"#,
    ),
    (
        "Everything",
        "<Result><Choice><Future>1</Future></Choice></Result>",
        "ERR unknown union variant in Choice",
    ),
    (
        "Everything",
        "<Result><Choice><Text>t</Text><Future>1</Future></Choice></Result>",
        "ERR unknown union variant in Choice",
    ),
    (
        "Everything",
        "<Result><Choice/></Result>",
        "ERR error parsing XML: expected union, got nothing",
    ),
];

pub const ERROR_CASES: &[Case] = &[
    (
        "Everything",
        "<Result><Scalars><Number></Number></Scalars></Result>",
        "ERR error parsing XML: expected (integer: `Integer`)",
    ),
    (
        "Everything",
        r#"<Result version="x"/>"#,
        "ERR error parsing XML: expected (integer: `Integer`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Flag>True</Flag></Scalars></Result>",
        "ERR error parsing XML: expected (boolean: `Boolean`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Tiny>128</Tiny></Scalars></Result>",
        "ERR error parsing XML: expected (byte: `Byte`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Small>40000</Small></Scalars></Result>",
        "ERR error parsing XML: expected (short: `Short`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Big>1.0</Big></Scalars></Result>",
        "ERR error parsing XML: expected (long: `Long`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Level>x</Level></Scalars></Result>",
        "ERR error parsing XML: expected (intEnum: `Level`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Ratio>abc</Ratio></Scalars></Result>",
        "ERR error parsing XML: expected (float: `Float`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Precise/></Scalars></Result>",
        "ERR error parsing XML: expected (double: `Double`)",
    ),
    (
        "Everything",
        "<Result><Scalars><When>yesterday</When></Scalars></Result>",
        "ERR error parsing XML: expected (timestamp: `Timestamp`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Epoch>2024-03-05T10:20:30Z</Epoch></Scalars></Result>",
        "ERR error parsing XML: expected (timestamp: `Epoch`)",
    ),
    (
        "Everything",
        "<Result><Scalars><Data>!!</Data></Scalars></Result>",
        "ERR error parsing XML: invalid base64: DecodeError(\"Base64Error\")",
    ),
    (
        "Everything",
        "<Result><Doc>1</Doc></Result>",
        "ERR unsupported output shape Document of kind document",
    ),
    (
        "Everything",
        "<Result><Huge>1</Huge></Result>",
        "ERR unsupported output shape BigInteger of kind bigInteger",
    ),
    (
        "Everything",
        "<Result><Tags><entry><value>v</value></entry></Tags></Result>",
        "ERR error parsing XML: missing key map entry",
    ),
    (
        "Everything",
        "<Result><Tags><entry><key>k</key></entry></Tags></Result>",
        "ERR error parsing XML: missing value map entry",
    ),
    (
        "Everything",
        "<Result><FlatTag><Attr>k</Attr></FlatTag></Result>",
        "ERR error parsing XML: missing value map entry",
    ),
    (
        "Everything",
        "<Result><Scalars><Text>&bogus;</Text></Scalars></Result>",
        "ERR invalid XML escape: bogus",
    ),
    ("Everything", "<Result><Names</Result>", "{}"),
    ("Everything", "", "ERR error parsing XML: no root element"),
];

pub const EXCLUSION_CASES: &[Case] = &[(
    "Everything",
    r#"<Result id="x" version="3"><renamedValue>bad</renamedValue><Names><member>a</member></Names><Leaf><Name>n</Name></Leaf><Choice><Text>t</Text></Choice><Items><item><Name>q</Name><Count>broken</Count></item></Items></Result>"#,
    r#"{Choice={},Items=[{Kind="no value was set"}],Leaf={Kind="no value was set"},Version=3}"#,
)];

pub const AWS_QUERY_CASES: &[Case] = &[
    (
        "Everything",
        r#"<EverythingResponse xmlns="urn:query"><EverythingResult><renamedValue>1</renamedValue><Header>h</Header></EverythingResult><ResponseMetadata><RequestId>r</RequestId><renamedValue>2</renamedValue></ResponseMetadata></EverythingResponse>"#,
        r#"{Header="h",Renamed=1}"#,
    ),
    (
        "Everything",
        "<Nope></Nope>",
        r#"ERR error parsing XML: invalid root, expected EverythingResponse got StartEl { name: Name { prefix: "", local: "Nope" }, attributes: [], closed: false, depth: 0 }"#,
    ),
    (
        "Everything",
        "<EverythingResponse><ResponseMetadata></ResponseMetadata><EverythingResult></EverythingResult></EverythingResponse>",
        r#"ERR error parsing XML: invalid result, expected EverythingResult got StartEl { name: Name { prefix: "", local: "ResponseMetadata" }, attributes: [], closed: false, depth: 1 }"#,
    ),
    (
        "Everything",
        "<EverythingResponse/>",
        "ERR error parsing XML: expected EverythingResult tag",
    ),
];

pub const EC2_QUERY_CASES: &[Case] = &[
    (
        "Everything",
        r#"<EverythingResponse xmlns="urn:ec2"><requestId>r</requestId><renamedValue>3</renamedValue><Names><member>a</member></Names></EverythingResponse>"#,
        r#"{Names=["a"],Renamed=3}"#,
    ),
    (
        "Everything",
        "<Nope></Nope>",
        r#"ERR error parsing XML: invalid root, expected EverythingResponse got StartEl { name: Name { prefix: "", local: "Nope" }, attributes: [], closed: false, depth: 0 }"#,
    ),
];

pub const ROOT_CASES: &[Case] = &[
    (
        "Everything",
        "<Other></Other>",
        r#"ERR error parsing XML: encountered invalid XML root: expected Result but got StartEl { name: Name { prefix: "", local: "Other" }, attributes: [], closed: false, depth: 0 }. This is likely a bug in the SDK."#,
    ),
    (
        "CreateSession",
        "<Whatever><renamedValue>2</renamedValue></Whatever>",
        r#"ERR error parsing XML: encountered invalid XML root: expected Result but got StartEl { name: Name { prefix: "", local: "Whatever" }, attributes: [], closed: false, depth: 0 }. This is likely a bug in the SDK."#,
    ),
    ("Headers", "not xml", "{}"),
    ("Payload", "", "{}"),
    (
        "Locate",
        r#"<Location xmlns="urn:s3">eu-west-1</Location>"#,
        r#"{Location="eu-west-1"}"#,
    ),
    ("Locate", "<Location/>", r#"{Location=""}"#),
    (
        "Locate",
        "<Other/>",
        "ERR error parsing XML: expected Location tag",
    ),
];

pub const S3_ROOT_CASES: &[Case] = &[
    (
        "CreateSession",
        "<Whatever><renamedValue>2</renamedValue></Whatever>",
        "{Renamed=2}",
    ),
    (
        "Everything",
        "<Whatever><renamedValue>2</renamedValue></Whatever>",
        r#"ERR error parsing XML: encountered invalid XML root: expected Result but got StartEl { name: Name { prefix: "", local: "Whatever" }, attributes: [], closed: false, depth: 0 }. This is likely a bug in the SDK."#,
    ),
];

pub const FOREIGN_CASES: &[Case] = &[(
    "Everything",
    "<Result/>",
    "ERR service example does not answer with an XML body",
)];

pub const PAYLOAD_CASES: &[Case] = &[
    ("Body", "", "NONE"),
    (
        "Body",
        "<Leaf><Name>n</Name></Leaf>",
        r#"{Count=0,Kind="no value was set",Name="n"}"#,
    ),
    (
        "Body",
        "<Other></Other>",
        r#"ERR error parsing XML: invalid root, expected Leaf got StartEl { name: Name { prefix: "", local: "Other" }, attributes: [], closed: false, depth: 0 }"#,
    ),
    ("Pick", "<Picked><Text>t</Text></Picked>", r#"{Text="t"}"#),
    (
        "Pick",
        "<Choice><Text>t</Text></Choice>",
        r#"ERR error parsing XML: invalid root, expected Picked got StartEl { name: Name { prefix: "", local: "Choice" }, attributes: [], closed: false, depth: 0 }"#,
    ),
    (
        "Raw",
        "<Raw>x</Raw>",
        "ERR unsupported output shape String of kind string",
    ),
];

pub const SCHEMA_CASES: &[Case] = &[
    (
        "Everything",
        "<Anything><Names><a>1</a><b>2</b></Names></Anything>",
        r#"{Names=["1","2"]}"#,
    ),
    (
        "Everything",
        "<Result><Tags><entry><key>k</key></entry><pair><key>a</key><value>b</value></pair></Tags></Result>",
        r#"{Tags=<a:"b">}"#,
    ),
    (
        "Everything",
        "<Result><Choice><Future/><Text>t</Text></Choice></Result>",
        r#"{Choice={Text="t"}}"#,
    ),
    (
        "Everything",
        "<Result><Choice><Text>t</Text><Leaf/></Choice></Result>",
        "ERR invalid input: encountered mixed variants in union",
    ),
    (
        "Everything",
        "<Result><Choice/></Result>",
        "ERR expected a union variant",
    ),
    (
        "Everything",
        "<Result><Choice><Future>1</Future></Choice></Result>",
        "ERR unknown union variant in Choice",
    ),
    (
        "Everything",
        "<Result><Scalars><Precise>1e3</Precise><Ratio>Infinity</Ratio></Scalars></Result>",
        "{Scalars={Precise=f1000,Ratio=finf}}",
    ),
    (
        "Everything",
        "<Result><id>from element</id></Result>",
        r#"{Id="from element"}"#,
    ),
    (
        "Everything",
        r#"<Result id="from attribute"><id>from element</id></Result>"#,
        r#"{Id="from attribute"}"#,
    ),
    (
        "Everything",
        "<Result><Scalars><Precise>inf</Precise></Scalars></Result>",
        "ERR invalid float: inf",
    ),
    (
        "Everything",
        "<Result><Scalars><Ratio>nan</Ratio></Scalars></Result>",
        "ERR invalid float: nan",
    ),
    (
        "Everything",
        "<Result><Scalars><Ratio>1e39</Ratio></Scalars></Result>",
        "ERR invalid float: 1e39",
    ),
    (
        "Everything",
        "<Result><Scalars><Flag>True</Flag></Scalars></Result>",
        "ERR invalid boolean: True",
    ),
    (
        "Everything",
        "<Result><Scalars><Number></Number></Scalars></Result>",
        "ERR cannot parse integer from empty string",
    ),
    (
        "Everything",
        "<Result><Scalars><Tiny>128</Tiny></Scalars></Result>",
        "ERR number too large to fit in target type",
    ),
    (
        "Everything",
        "<Result><Scalars><Ratio>abc</Ratio></Scalars></Result>",
        "ERR invalid float literal",
    ),
    (
        "Everything",
        "<Result><Scalars><Data>!!</Data></Scalars></Result>",
        "ERR failed to decode base64",
    ),
    (
        "Everything",
        "<Result><Scalars><When>yesterday</When></Scalars></Result>",
        "ERR invalid date-time: invalid RFC-3339 date-time: the 'year' component could not be parsed",
    ),
    ("Everything", "", "ERR error parsing XML: no root element"),
];

pub const SCHEMA_PAYLOAD_CASES: &[Case] = &[(
    "Body",
    "<Anything><Name>n</Name></Anything>",
    r#"{Count=0,Kind="no value was set",Name="n"}"#,
)];

pub const EC2_INSTANCES_BODY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<DescribeInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
    <requestId>8f7724cf-496f-496e-8fe3-example</requestId>
    <reservationSet>
        <item>
            <reservationId>r-1234567890abcdef0</reservationId>
            <ownerId>123456789012</ownerId>
            <groupSet/>
            <instancesSet>
                <item>
                    <instanceId>i-1234567890abcdef0</instanceId>
                    <imageId>ami-bff32ccc</imageId>
                    <instanceState>
                        <code>16</code>
                        <name>running</name>
                    </instanceState>
                    <privateDnsName>ip-192-168-1-88.eu-west-1.compute.internal</privateDnsName>
                    <dnsName/>
                    <amiLaunchIndex>0</amiLaunchIndex>
                    <instanceType>t2.micro</instanceType>
                    <launchTime>2018-05-08T16:46:19.000Z</launchTime>
                    <placement>
                        <availabilityZone>eu-west-1c</availabilityZone>
                        <groupName/>
                        <tenancy>default</tenancy>
                    </placement>
                    <monitoring>
                        <state>disabled</state>
                    </monitoring>
                    <sourceDestCheck>true</sourceDestCheck>
                    <ebsOptimized>false</ebsOptimized>
                    <groupSet>
                        <item>
                            <groupId>sg-e4076980</groupId>
                            <groupName>SecurityGroup1</groupName>
                        </item>
                    </groupSet>
                    <blockDeviceMapping>
                        <item>
                            <deviceName>/dev/xvda</deviceName>
                            <ebs>
                                <volumeId>vol-1234567890abcdef0</volumeId>
                                <status>attached</status>
                                <attachTime>2015-12-22T10:44:09.000Z</attachTime>
                                <deleteOnTermination>true</deleteOnTermination>
                            </ebs>
                        </item>
                    </blockDeviceMapping>
                    <tagSet>
                        <item>
                            <key>Name</key>
                            <value>Server &amp; 1</value>
                        </item>
                        <item>
                            <key>env</key>
                            <value/>
                        </item>
                    </tagSet>
                    <cpuOptions>
                        <coreCount>1</coreCount>
                        <threadsPerCore>1</threadsPerCore>
                    </cpuOptions>
                </item>
            </instancesSet>
        </item>
    </reservationSet>
    <nextToken>tok</nextToken>
</DescribeInstancesResponse>"#;

pub const EC2_NEXT_TOKEN: &str = r#"NextToken="tok","#;

pub const EC2_TAGS: &str = r#",Tags=[{Key="Name",Value="Server & 1"},{Key="env",Value=""}]"#;

pub const EC2_INSTANCES: &str = r#"{NextToken="tok",Reservations=[{Groups=[],Instances=[{AmiLaunchIndex=0,BlockDeviceMappings=[{DeviceName="/dev/xvda",Ebs={AttachTime=t1450781049.0,DeleteOnTermination=true,Status="attached",VolumeId="vol-1234567890abcdef0"}}],CpuOptions={CoreCount=1,ThreadsPerCore=1},EbsOptimized=false,ImageId="ami-bff32ccc",InstanceId="i-1234567890abcdef0",InstanceType="t2.micro",LaunchTime=t1525797979.0,Monitoring={State="disabled"},Placement={AvailabilityZone="eu-west-1c",GroupName="",Tenancy="default"},PrivateDnsName="ip-192-168-1-88.eu-west-1.compute.internal",PublicDnsName="",SecurityGroups=[{GroupId="sg-e4076980",GroupName="SecurityGroup1"}],SourceDestCheck=true,State={Code=16,Name="running"},Tags=[{Key="Name",Value="Server & 1"},{Key="env",Value=""}]}],OwnerId="123456789012",ReservationId="r-1234567890abcdef0"}]}"#;

const EC2_VPCS_BODY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<DescribeVpcsResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
    <requestId>7a62c49f-347e-4fc4-9331-6e8eEXAMPLE</requestId>
    <vpcSet>
        <item>
            <vpcId>vpc-1a2b3c4d</vpcId>
            <state>available</state>
            <cidrBlock>10.0.0.0/23</cidrBlock>
            <cidrBlockAssociationSet>
                <item>
                    <cidrBlock>10.0.0.0/23</cidrBlock>
                    <associationId>vpc-cidr-assoc-1</associationId>
                    <cidrBlockState>
                        <state>associated</state>
                    </cidrBlockState>
                </item>
            </cidrBlockAssociationSet>
            <dhcpOptionsId>dopt-7a8b9c2d</dhcpOptionsId>
            <tagSet>
                <item>
                    <key>Name</key>
                    <value>main</value>
                </item>
            </tagSet>
            <instanceTenancy>default</instanceTenancy>
            <isDefault>false</isDefault>
            <ownerId>123456789012</ownerId>
        </item>
    </vpcSet>
</DescribeVpcsResponse>"#;

const EC2_VPCS: &str = r#"{Vpcs=[{CidrBlock="10.0.0.0/23",CidrBlockAssociationSet=[{AssociationId="vpc-cidr-assoc-1",CidrBlock="10.0.0.0/23",CidrBlockState={State="associated"}}],DhcpOptionsId="dopt-7a8b9c2d",InstanceTenancy="default",IsDefault=false,OwnerId="123456789012",State="available",Tags=[{Key="Name",Value="main"}],VpcId="vpc-1a2b3c4d"}]}"#;

const IAM_ROLES_BODY: &str = r#"<ListRolesResponse xmlns="https://iam.amazonaws.com/doc/2010-05-08/">
  <ListRolesResult>
    <IsTruncated>false</IsTruncated>
    <Roles>
      <member>
        <Path>/application_abc/component_xyz/</Path>
        <Arn>arn:aws:iam::123456789012:role/application_abc/component_xyz/S3Access</Arn>
        <RoleName>S3Access</RoleName>
        <AssumeRolePolicyDocument>%7B%22Version%22%3A%222012-10-17%22%7D</AssumeRolePolicyDocument>
        <CreateDate>2012-05-09T15:45:35Z</CreateDate>
        <RoleId>AROACVSVTSZYEXAMPLEYK</RoleId>
        <MaxSessionDuration>3600</MaxSessionDuration>
      </member>
    </Roles>
  </ListRolesResult>
  <ResponseMetadata>
    <RequestId>20f7279f-c819-11e1-9de1-ebf6a4ad2c11</RequestId>
  </ResponseMetadata>
</ListRolesResponse>"#;

const IAM_ROLES: &str = r#"{IsTruncated=false,Roles=[{Arn="arn:aws:iam::123456789012:role/application_abc/component_xyz/S3Access",AssumeRolePolicyDocument="%7B%22Version%22%3A%222012-10-17%22%7D",CreateDate=t1336578335.0,MaxSessionDuration=3600,Path="/application_abc/component_xyz/",RoleId="AROACVSVTSZYEXAMPLEYK",RoleName="S3Access"}]}"#;

const STS_IDENTITY_BODY: &str = r#"<GetCallerIdentityResponse xmlns="https://sts.amazonaws.com/doc/2011-06-15/">
  <GetCallerIdentityResult>
    <Arn>arn:aws:iam::123456789012:user/Alice</Arn>
    <UserId>AIDACKCEVSQ6C2EXAMPLE</UserId>
    <Account>123456789012</Account>
  </GetCallerIdentityResult>
  <ResponseMetadata>
    <RequestId>01234567-89ab-cdef-0123-456789abcdef</RequestId>
  </ResponseMetadata>
</GetCallerIdentityResponse>"#;

const STS_IDENTITY: &str = r#"{Account="123456789012",Arn="arn:aws:iam::123456789012:user/Alice",UserId="AIDACKCEVSQ6C2EXAMPLE"}"#;

const RDS_INSTANCES_BODY: &str = r#"<DescribeDBInstancesResponse xmlns="http://rds.amazonaws.com/doc/2014-10-31/">
  <DescribeDBInstancesResult>
    <DBInstances>
      <DBInstance>
        <DBInstanceIdentifier>mysqldb</DBInstanceIdentifier>
        <DBInstanceClass>db.t3.micro</DBInstanceClass>
        <Engine>mysql</Engine>
        <DBInstanceStatus>available</DBInstanceStatus>
        <AllocatedStorage>20</AllocatedStorage>
        <InstanceCreateTime>2014-01-29T22:58:24.231Z</InstanceCreateTime>
        <MultiAZ>false</MultiAZ>
        <Endpoint>
          <Address>mysqldb.cg034hpkmmjt.us-east-1.rds.amazonaws.com</Address>
          <Port>3306</Port>
          <HostedZoneId>Z2R2ITUGPM61AM</HostedZoneId>
        </Endpoint>
        <VpcSecurityGroups>
          <VpcSecurityGroupMembership>
            <VpcSecurityGroupId>sg-0123</VpcSecurityGroupId>
            <Status>active</Status>
          </VpcSecurityGroupMembership>
        </VpcSecurityGroups>
        <ReadReplicaDBInstanceIdentifiers/>
        <TagList>
          <Tag>
            <Key>team</Key>
            <Value>data</Value>
          </Tag>
        </TagList>
        <StorageEncrypted>true</StorageEncrypted>
      </DBInstance>
    </DBInstances>
    <Marker>m1</Marker>
  </DescribeDBInstancesResult>
  <ResponseMetadata>
    <RequestId>01b2685a-b978-11d3-f272-7cd6cce12cc5</RequestId>
  </ResponseMetadata>
</DescribeDBInstancesResponse>"#;

const RDS_INSTANCES: &str = r#"{DBInstances=[{AllocatedStorage=20,DBInstanceClass="db.t3.micro",DBInstanceIdentifier="mysqldb",DBInstanceStatus="available",Endpoint={Address="mysqldb.cg034hpkmmjt.us-east-1.rds.amazonaws.com",HostedZoneId="Z2R2ITUGPM61AM",Port=3306},Engine="mysql",InstanceCreateTime=t1391036304.231000000,MultiAZ=false,ReadReplicaDBInstanceIdentifiers=[],StorageEncrypted=true,TagList=[{Key="team",Value="data"}],VpcSecurityGroups=[{Status="active",VpcSecurityGroupId="sg-0123"}]}],Marker="m1"}"#;

const S3_BUCKETS_BODY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListAllMyBucketsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Owner><ID>abc123</ID><DisplayName>owner-name</DisplayName></Owner><Buckets><Bucket><Name>alpha</Name><CreationDate>2019-12-11T23:32:47.000Z</CreationDate><BucketRegion>us-west-2</BucketRegion></Bucket><Bucket><Name>beta</Name><CreationDate>2019-11-10T23:32:13+00:00</CreationDate></Bucket></Buckets><ContinuationToken>next</ContinuationToken></ListAllMyBucketsResult>"#;

const S3_BUCKETS: &str = r#"{Buckets=[{BucketRegion="us-west-2",CreationDate=t1576107167.0,Name="alpha"},{CreationDate=t1573428733.0,Name="beta"}],ContinuationToken="next",Owner={DisplayName="owner-name",ID="abc123"}}"#;

const S3_LOCATION_BODY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<LocationConstraint xmlns="http://s3.amazonaws.com/doc/2006-03-01/">eu-west-1</LocationConstraint>"#;

const ROUTE53_ZONES_BODY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListHostedZonesResponse xmlns="https://route53.amazonaws.com/doc/2013-04-01/"><HostedZones><HostedZone><Id>/hostedzone/Z111111QQQQQQQ</Id><Name>example.com.</Name><CallerReference>ref-1</CallerReference><Config><Comment>primary &lt;zone&gt;</Comment><PrivateZone>true</PrivateZone></Config><ResourceRecordSetCount>42</ResourceRecordSetCount></HostedZone><HostedZone><Id>/hostedzone/Z222222QQQQQQQ</Id><Name>internal.example.</Name><CallerReference>ref-2</CallerReference><Config/></HostedZone></HostedZones><IsTruncated>false</IsTruncated><MaxItems>100</MaxItems></ListHostedZonesResponse>"#;

const ROUTE53_ZONES: &str = r#"{HostedZones=[{CallerReference="ref-1",Config={Comment="primary <zone>",PrivateZone=true},Id="/hostedzone/Z111111QQQQQQQ",Name="example.com.",ResourceRecordSetCount=42},{CallerReference="ref-2",Config={PrivateZone=false},Id="/hostedzone/Z222222QQQQQQQ",Name="internal.example."}],IsTruncated=false,MaxItems=100}"#;

pub const REAL_CASES: &[(&str, &str, &str, &str)] = &[
    (
        "ec2",
        "DescribeInstances",
        EC2_INSTANCES_BODY,
        EC2_INSTANCES,
    ),
    ("ec2", "DescribeVpcs", EC2_VPCS_BODY, EC2_VPCS),
    ("iam", "ListRoles", IAM_ROLES_BODY, IAM_ROLES),
    ("sts", "GetCallerIdentity", STS_IDENTITY_BODY, STS_IDENTITY),
    (
        "rds",
        "DescribeDBInstances",
        RDS_INSTANCES_BODY,
        RDS_INSTANCES,
    ),
    ("s3", "ListBuckets", S3_BUCKETS_BODY, S3_BUCKETS),
    (
        "s3",
        "GetBucketLocation",
        S3_LOCATION_BODY,
        r#"{LocationConstraint="eu-west-1"}"#,
    ),
    (
        "route-53",
        "ListHostedZones",
        ROUTE53_ZONES_BODY,
        ROUTE53_ZONES,
    ),
];

pub const CLOUDFRONT_BODY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<DistributionList xmlns="http://cloudfront.amazonaws.com/doc/2020-05-31/"><Marker></Marker><MaxItems>100</MaxItems><IsTruncated>false</IsTruncated><Quantity>1</Quantity><Items><DistributionSummary><Id>EDFDVBD6EXAMPLE</Id><ARN>arn:aws:cloudfront::123456789012:distribution/EDFDVBD6EXAMPLE</ARN><Status>Deployed</Status><LastModifiedTime>2019-12-04T23:35:41.433Z</LastModifiedTime><DomainName>d111111abcdef8.cloudfront.net</DomainName><Aliases><Quantity>1</Quantity><Items><CNAME>www.example.com</CNAME></Items></Aliases><Enabled>true</Enabled></DistributionSummary></Items></DistributionList>"#;

pub const CLOUDFRONT_FRAGMENTS: &[&str] = &[
    "IsTruncated=false",
    r#"Marker="""#,
    "MaxItems=100",
    r#"ARN="arn:aws:cloudfront::123456789012:distribution/EDFDVBD6EXAMPLE""#,
    r#"Aliases={Items=["www.example.com"],Quantity=1}"#,
    r#"DomainName="d111111abcdef8.cloudfront.net""#,
    "Enabled=true",
    r#"Id="EDFDVBD6EXAMPLE""#,
    "LastModifiedTime=t1575502541.433000000",
    r#"Status="Deployed""#,
];
