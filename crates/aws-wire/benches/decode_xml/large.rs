//! Large XML bodies shaped like real EC2, IAM and S3 list responses, compiled
//! against the real Smithy models in `.local/aws-models`.
//!
//! Each instance keeps 30 elements (nesting `blockDeviceMapping`, `tagSet`,
//! `networkInterfaceSet` and `privateIpAddressesSet`). The `description`
//! padding per interface is synthetic text that brings the body to the size of
//! a large real page. The 2,000-instance page is the largest DescribeInstances
//! page the collector requests (MaxResults 1000 per reservation page is far
//! below it), and it stays under the 16 MiB response body limit.

use aws_wire::request::Protocol;

const EC2_PER_RESERVATION: usize = 20;
const IAM_ROLES: usize = 1_000;
const S3_VERSIONS: usize = 1_000;

pub struct LargeCase {
    pub name: &'static str,
    /// Path to the Smithy JSON AST that defines the service.
    pub model: &'static str,
    pub service_id: &'static str,
    pub operation: &'static str,
    pub protocol: Protocol,
    pub body: String,
    pub iterations: usize,
}

pub fn cases() -> Vec<LargeCase> {
    vec![
        ec2_describe_instances("ec2 DescribeInstances 700", 700, 7_800),
        ec2_describe_instances("ec2 DescribeInstances 2000", 2_000, 7_000),
        iam_list_roles(),
        s3_list_object_versions(),
    ]
}

fn ec2_describe_instances(name: &'static str, instances: usize, pad: usize) -> LargeCase {
    let mut body = String::from(
        r#"<DescribeInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/"><requestId>bench-request</requestId><reservationSet>"#,
    );
    let numbers: Vec<usize> = (0..instances).collect();
    for (reservation, group) in numbers.chunks(EC2_PER_RESERVATION).enumerate() {
        body.push_str(&format!(
            "<item><reservationId>r-{reservation:017x}</reservationId><ownerId>123456789012</ownerId><groupSet><item><groupId>sg-{reservation:08x}</groupId><groupName>group-{reservation}</groupName></item></groupSet><instancesSet>"
        ));
        for &n in group {
            push_instance(&mut body, n, pad);
        }
        body.push_str("</instancesSet></item>");
    }
    body.push_str("</reservationSet></DescribeInstancesResponse>");
    LargeCase {
        name,
        model: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.local/aws-models/models/ec2/service/2016-11-15/ec2-2016-11-15.json"
        ),
        service_id: "com.amazonaws.ec2#AmazonEC2",
        operation: "DescribeInstances",
        protocol: Protocol::Ec2Query,
        body,
        iterations: 10,
    }
}

fn push_instance(body: &mut String, n: usize, pad: usize) {
    let [lo, hi, ..] = n.to_le_bytes();
    let pad = "x".repeat(pad);
    body.push_str(&format!(
        "<item><instanceId>i-{n:017x}</instanceId><imageId>ami-{n:08x}</imageId><instanceState><code>16</code><name>running</name></instanceState><privateIpAddress>10.0.{hi}.{lo}</privateIpAddress><instanceType>m7i.large</instanceType><vpcId>vpc-0abc1234</vpcId><subnetId>subnet-{n:08x}</subnetId><blockDeviceMapping><item><deviceName>/dev/xvda</deviceName><ebs><volumeId>vol-{n:017x}</volumeId><status>attached</status><deleteOnTermination>true</deleteOnTermination></ebs></item></blockDeviceMapping><tagSet><item><key>Name</key><value>instance-{n}</value></item></tagSet><networkInterfaceSet><item><networkInterfaceId>eni-{n:017x}</networkInterfaceId><privateIpAddress>10.1.{hi}.{lo}</privateIpAddress><status>in-use</status><description>{pad}</description><privateIpAddressesSet><item><privateIpAddress>10.1.{hi}.{lo}</privateIpAddress></item></privateIpAddressesSet></item></networkInterfaceSet></item>"
    ));
}

fn iam_list_roles() -> LargeCase {
    const POLICY: &str = "%7B%22Version%22%3A%222012-10-17%22%2C%22Statement%22%3A%5B%7B%22Effect%22%3A%22Allow%22%2C%22Principal%22%3A%7B%22Service%22%3A%5B%22ec2.amazonaws.com%22%2C%22lambda.amazonaws.com%22%5D%7D%2C%22Action%22%3A%22sts%3AAssumeRole%22%7D%5D%7D";
    let mut body = String::from(
        r#"<ListRolesResponse xmlns="https://iam.amazonaws.com/doc/2010-05-08/"><ListRolesResult><IsTruncated>false</IsTruncated><Roles>"#,
    );
    for n in 0..IAM_ROLES {
        body.push_str(&format!(
            "<member><Path>/service-role/</Path><RoleName>bench-role-{n:04}</RoleName><RoleId>AROA{n:017X}</RoleId><Arn>arn:aws:iam::123456789012:role/service-role/bench-role-{n:04}</Arn><CreateDate>2026-01-01T00:00:00Z</CreateDate><AssumeRolePolicyDocument>{POLICY}</AssumeRolePolicyDocument><Description>bench role {n}</Description><MaxSessionDuration>3600</MaxSessionDuration><RoleLastUsed><LastUsedDate>2026-11-01T00:00:00Z</LastUsedDate><Region>us-east-1</Region></RoleLastUsed><Tags><member><Key>team</Key><Value>platform</Value></member><member><Key>cost-center</Key><Value>{n}</Value></member></Tags></member>"
        ));
    }
    body.push_str("</Roles></ListRolesResult><ResponseMetadata><RequestId>bench-request</RequestId></ResponseMetadata></ListRolesResponse>");
    LargeCase {
        name: "iam ListRoles",
        model: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.local/aws-models/models/iam/service/2010-05-08/iam-2010-05-08.json"
        ),
        service_id: "com.amazonaws.iam#AWSIdentityManagementV20100508",
        operation: "ListRoles",
        protocol: Protocol::AwsQuery,
        body,
        iterations: 200,
    }
}

fn s3_list_object_versions() -> LargeCase {
    const OWNER: &str = "<Owner><ID>79a59df900b949e55d96a1e698fbacedfd6e09d98eacf8f8d5218e7cd47ef2be</ID><DisplayName>bench-owner</DisplayName></Owner>";
    let mut body = String::from(
        r#"<ListVersionsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Name>bench-bucket</Name><Prefix>logs/</Prefix><KeyMarker></KeyMarker><VersionIdMarker></VersionIdMarker><MaxKeys>1000</MaxKeys><IsTruncated>true</IsTruncated><NextKeyMarker>logs/object-001000.bin</NextKeyMarker><NextVersionIdMarker>v000003e8</NextVersionIdMarker>"#,
    );
    // Version and DeleteMarker entries interleave, so the flattened lists are
    // not contiguous in the body.
    for n in 0..S3_VERSIONS {
        let key = format!("logs/object-{n:06}.bin");
        let version = format!("v{n:08x}");
        let latest = if n.is_multiple_of(2) { "true" } else { "false" };
        if n.is_multiple_of(3) {
            body.push_str(&format!(
                "<DeleteMarker><Key>{key}</Key><VersionId>{version}</VersionId><IsLatest>{latest}</IsLatest><LastModified>2026-11-01T00:00:00.000Z</LastModified>{OWNER}</DeleteMarker>"
            ));
        } else {
            body.push_str(&format!(
                "<Version><Key>{key}</Key><VersionId>{version}</VersionId><IsLatest>{latest}</IsLatest><LastModified>2026-11-01T00:00:00.000Z</LastModified><ETag>&quot;{n:032x}&quot;</ETag><Size>{n}</Size><StorageClass>STANDARD</StorageClass>{OWNER}</Version>"
            ));
        }
    }
    body.push_str("</ListVersionsResult>");
    LargeCase {
        name: "s3 ListObjectVersions",
        model: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.local/aws-models/models/s3/service/2006-03-01/s3-2006-03-01.json"
        ),
        service_id: "com.amazonaws.s3#AmazonS3",
        operation: "ListObjectVersions",
        protocol: Protocol::RestXml,
        body,
        iterations: 200,
    }
}
