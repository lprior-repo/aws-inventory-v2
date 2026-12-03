//! Deterministic Resource Explorer response fixtures shared by the mock
//! server and the benchmark. Bodies are compact JSON as AWS sends them and
//! deliberately include escapes, missing members, empty lists and nested
//! documents so every decoder path is exercised.

use std::fmt::Write as _;

pub const ACCOUNT: &str = "123456789012";
pub const PAGES: usize = 4;

/// Opaque continuation token for page `page` (1-based for the next page).
pub fn token(op: &str, items: usize, page: usize) -> String {
    // Real tokens are long opaque base64; keep the length and alphabet realistic.
    let mut t = format!("p{page}.{op}.{items}.");
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ (page as u64) ^ ((items as u64) << 20);
    while t.len() < 160 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        t.push(alphabet[(x % 64) as usize] as char);
    }
    t.push_str("==");
    t
}

/// Parse the page index out of a request token (`p{n}.`), or 0 for the first page.
pub fn page_of(token: Option<&[u8]>) -> usize {
    let Some(t) = token else { return 0 };
    let digits = t.iter().skip(1).take_while(|c| c.is_ascii_digit());
    digits.fold(0usize, |acc, d| acc * 10 + (d - b'0') as usize)
}

fn timestamp(i: usize, page: usize) -> String {
    let mut ms = (i * 37 + page * 11) % 900 + 101;
    if ms % 10 == 0 {
        ms += 1;
    }
    format!(
        "2026-11-{:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        1 + (i % 28),
        (i * 7) % 24,
        (i * 13) % 60,
        (i * 17 + page) % 60
    )
}

pub fn list_views(items: usize, page: usize) -> String {
    let mut s = String::with_capacity(items * 100 + 256);
    s.push_str("{\"Views\":[");
    for i in 0..items {
        if i > 0 {
            s.push(',');
        }
        let n = page * items + i;
        write!(s, "\"arn:aws:resource-explorer-2:us-east-1:{ACCOUNT}:view/view-{n}/{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}\"", n * 2_654_435_761 % 0xffff_ffff, n % 0xffff, n % 0xfff, (n * 7) % 0xfff, n * 48_271).ok();
    }
    s.push(']');
    if page + 1 < PAGES {
        write!(
            s,
            ",\"NextToken\":\"{}\"",
            token("ListViews", items, page + 1)
        )
        .ok();
    }
    s.push('}');
    s
}

const KINDS: &[(&str, &str, &str)] = &[
    ("ec2", "ec2:instance", "AWS::EC2::Instance"),
    ("s3", "s3:bucket", "AWS::S3::Bucket"),
    ("lambda", "lambda:function", "AWS::Lambda::Function"),
    ("iam", "iam:role", "AWS::IAM::Role"),
    ("rds", "rds:db", "AWS::RDS::DBInstance"),
];
const REGIONS: &[&str] = &["us-east-1", "eu-west-1", "ap-southeast-2", "us-west-2"];

pub fn list_resources(items: usize, page: usize) -> String {
    let mut s = String::with_capacity(items * 700 + 512);
    s.push_str("{\"Resources\":[");
    for i in 0..items {
        let n = page * items + i;
        let (service, rtype, cfn) = KINDS[n % KINDS.len()];
        let region = if service == "iam" {
            "global"
        } else {
            REGIONS[n % REGIONS.len()]
        };
        if i > 0 {
            s.push(',');
        }
        s.push('{');
        // Every 13th ARN uses an escaped solidus so text columns hit the unescape path.
        let slash = if n % 13 == 0 { "\\/" } else { "/" };
        write!(s, "\"Arn\":\"arn:aws:{service}:{region}:{ACCOUNT}:{rtype}{slash}res-{n:08x}{slash}{:016x}\"", (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).ok();
        if n % 7 != 0 {
            write!(s, ",\"CfnResourceType\":\"{cfn}\"").ok();
        }
        write!(s, ",\"LastReportedAt\":\"{}\"", timestamp(n, page)).ok();
        write!(s, ",\"OwningAccountId\":\"{ACCOUNT}\"").ok();
        s.push_str(",\"Properties\":[");
        if n % 11 != 0 {
            write!(s, "{{\"Data\":[{{\"Key\":\"Name\",\"Value\":\"{service}-{n}\"}},{{\"Key\":\"env\",\"Value\":\"{}\"}},{{\"Key\":\"team\",\"Value\":\"platform-{}\"}}", if n % 2 == 0 { "prod" } else { "staging" }, n % 9).ok();
            if n % 5 == 0 {
                s.push_str(",{\"Key\":\"note\",\"Value\":\"quote \\\" back\\\\slash caf\\u00e9 \\ud83d\\ude80\"}");
            }
            write!(
                s,
                "],\"LastReportedAt\":\"{}\",\"Name\":\"tags\"}}",
                timestamp(n + 3, page)
            )
            .ok();
        }
        s.push(']');
        write!(
            s,
            ",\"Region\":\"{region}\",\"ResourceType\":\"{rtype}\",\"Service\":\"{service}\"}}"
        )
        .ok();
    }
    s.push(']');
    if page + 1 < PAGES {
        write!(
            s,
            ",\"NextToken\":\"{}\"",
            token("ListResources", items, page + 1)
        )
        .ok();
    }
    s.push_str(",\"ViewArn\":\"arn:aws:resource-explorer-2:us-east-1:123456789012:view/default/0f0e0d0c-0b0a-4908-a706-050403020100\"}");
    s
}

pub fn body(op: &str, items: usize, page: usize) -> Option<String> {
    match op {
        "ListViews" => Some(list_views(items, page)),
        "ListResources" => Some(list_resources(items, page)),
        _ => None,
    }
}

/// Full HTTP/1.1 response bytes as the mock server sends them.
pub fn http_response(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nDate: Mon, 30 Nov 2026 12:00:00 GMT\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\nx-amzn-RequestId: 6a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

// ---------------------------------------------------------------- XML (IAM, EC2)

/// Pretty-printed XML writer matching AWS's indentation style.
struct Xml {
    s: String,
    depth: usize,
}

impl Xml {
    fn new(root: &str, ns: &str) -> Self {
        let mut s = String::with_capacity(1 << 16);
        s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        write!(s, "<{root} xmlns=\"{ns}\">\n").ok();
        Self { s, depth: 1 }
    }
    fn pad(&mut self) {
        for _ in 0..self.depth {
            self.s.push_str("    ");
        }
    }
    fn open(&mut self, n: &str) -> &mut Self {
        self.pad();
        write!(self.s, "<{n}>\n").ok();
        self.depth += 1;
        self
    }
    fn close(&mut self, n: &str) -> &mut Self {
        self.depth -= 1;
        self.pad();
        write!(self.s, "</{n}>\n").ok();
        self
    }
    /// `v` must already be XML-escaped.
    fn leaf(&mut self, n: &str, v: &str) -> &mut Self {
        self.pad();
        write!(self.s, "<{n}>{v}</{n}>\n").ok();
        self
    }
    fn empty(&mut self, n: &str) -> &mut Self {
        self.pad();
        write!(self.s, "<{n}/>\n").ok();
        self
    }
    fn finish(mut self, root: &str) -> String {
        write!(self.s, "</{root}>\n").ok();
        self.s
    }
}

fn ts(n: usize, salt: usize) -> String {
    let ms = (n * 37 + salt * 11) % 1000;
    format!(
        "2026-{:02}-{:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        1 + n % 12,
        1 + (n + salt) % 28,
        (n * 7) % 24,
        (n * 13 + salt) % 60,
        (n * 17) % 60
    )
}

pub fn list_roles(items: usize, page: usize) -> String {
    let mut x = Xml::new(
        "ListRolesResponse",
        "https://iam.amazonaws.com/doc/2010-05-08/",
    );
    x.open("ListRolesResult");
    if page + 1 < PAGES {
        x.leaf("IsTruncated", "true");
        x.leaf("Marker", &token("ListRoles", items, page + 1));
    } else {
        x.leaf("IsTruncated", "false");
    }
    x.open("Roles");
    for i in 0..items {
        let n = page * items + i;
        let path = if n % 3 == 0 { "/service-role/" } else { "/" };
        let name = format!("role-{n}-{}", ["app", "ci", "lambda", "ecs"][n % 4]);
        x.open("member");
        x.leaf("Path", path);
        x.leaf("RoleName", &name);
        x.leaf(
            "RoleId",
            &format!(
                "AROA{:016X}",
                (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 4
            ),
        );
        x.leaf("Arn", &format!("arn:aws:iam::{ACCOUNT}:role{path}{name}"));
        x.leaf("CreateDate", &ts(n, 1));
        x.leaf(
            "AssumeRolePolicyDocument",
            "%7B%22Version%22%3A%222012-10-17%22%2C%22Statement%22%3A%5B%7B%22Effect%22%3A%22Allow%22%2C%22Principal%22%3A%7B%22Service%22%3A%22lambda.amazonaws.com%22%7D%2C%22Action%22%3A%22sts%3AAssumeRole%22%7D%5D%7D",
        );
        match n % 4 {
            0 => {}
            1 => {
                x.leaf("Description", "Allows Lambda functions to call AWS services &amp; write logs &lt;prod&gt; &#x2713;");
            }
            2 => {
                x.empty("Description");
            }
            _ => {
                x.leaf("Description", &format!("role for team {}", n % 9));
            }
        }
        x.leaf(
            "MaxSessionDuration",
            if n % 2 == 0 { "3600" } else { "43200" },
        );
        if n % 5 == 0 {
            x.open("PermissionsBoundary");
            x.leaf("PermissionsBoundaryType", "Policy");
            x.leaf(
                "PermissionsBoundaryArn",
                &format!("arn:aws:iam::{ACCOUNT}:policy/boundary-{}", n % 7),
            );
            x.close("PermissionsBoundary");
        }
        if n % 3 != 2 {
            x.open("Tags");
            for (k, v) in [
                ("env", if n % 2 == 0 { "prod" } else { "dev" }),
                ("owner", "platform &amp; infra"),
                ("cost-center", "cc-42"),
            ]
            .iter()
            .take(1 + n % 3)
            {
                x.open("member")
                    .leaf("Key", k)
                    .leaf("Value", v)
                    .close("member");
            }
            x.close("Tags");
        }
        match n % 3 {
            0 => {
                x.open("RoleLastUsed")
                    .leaf("LastUsedDate", &ts(n, 5))
                    .leaf("Region", REGIONS[n % REGIONS.len()])
                    .close("RoleLastUsed");
            }
            1 => {
                x.empty("RoleLastUsed");
            }
            _ => {}
        }
        x.close("member");
    }
    x.close("Roles");
    x.close("ListRolesResult");
    x.open("ResponseMetadata")
        .leaf("RequestId", "4a91bc6e-7d2f-4b8f-9c3e-5d6a7b8c9d0e")
        .close("ResponseMetadata");
    x.finish("ListRolesResponse")
}

fn instance(x: &mut Xml, n: usize, k: usize) {
    let id = format!("i-{:017x}", (n * 4 + k) as u64 * 0x1_0003);
    let az = ["us-east-1a", "us-east-1b", "us-east-1c"][(n + k) % 3];
    let ip = format!("10.{}.{}.{}", n % 250, (n / 250) % 250, 10 + k);
    x.open("item");
    x.leaf("instanceId", &id);
    x.leaf("imageId", &format!("ami-{:017x}", n % 97));
    x.open("instanceState")
        .leaf("code", if (n + k) % 5 == 0 { "80" } else { "16" })
        .leaf(
            "name",
            if (n + k) % 5 == 0 {
                "stopped"
            } else {
                "running"
            },
        )
        .close("instanceState");
    x.leaf(
        "privateDnsName",
        &format!("ip-{}.ec2.internal", ip.replace('.', "-")),
    );
    x.leaf(
        "dnsName",
        if k == 0 {
            "ec2-54-0-0-1.compute-1.amazonaws.com"
        } else {
            ""
        },
    );
    if (n + k) % 5 == 0 {
        x.leaf("reason", "User initiated (2026-11-30 12:00:00 GMT)");
    } else {
        x.empty("reason");
    }
    x.leaf("keyName", "deploy-key");
    x.leaf("amiLaunchIndex", &k.to_string());
    x.empty("productCodes");
    x.leaf(
        "instanceType",
        ["m7i.large", "c7g.xlarge", "t3.micro", "r7i.2xlarge"][(n + k) % 4],
    );
    x.leaf("launchTime", &ts(n, k));
    x.open("placement")
        .leaf("availabilityZoneId", "use1-az4")
        .leaf("availabilityZone", az)
        .empty("groupName")
        .leaf("tenancy", "default")
        .close("placement");
    x.open("monitoring")
        .leaf("state", if n % 2 == 0 { "enabled" } else { "disabled" })
        .close("monitoring");
    x.leaf("subnetId", &format!("subnet-{:017x}", n % 11));
    x.leaf("vpcId", &format!("vpc-{:017x}", n % 3));
    x.leaf("privateIpAddress", &ip);
    if k == 0 {
        x.leaf(
            "ipAddress",
            &format!("54.{}.{}.{}", n % 200, k, 1 + n % 250),
        );
    }
    x.leaf("sourceDestCheck", "true");
    x.open("groupSet");
    for g in 0..1 + n % 2 {
        x.open("item")
            .leaf("groupId", &format!("sg-{:017x}", n % 13 + g))
            .leaf(
                "groupName",
                if g == 0 { "default" } else { "web &amp; api" },
            )
            .close("item");
    }
    x.close("groupSet");
    x.leaf(
        "architecture",
        if (n + k) % 4 == 1 { "arm64" } else { "x86_64" },
    );
    x.leaf("rootDeviceType", "ebs");
    x.leaf("rootDeviceName", "/dev/xvda");
    x.open("blockDeviceMapping");
    for d in 0..1 + (n + k) % 3 {
        x.open("item");
        x.leaf("deviceName", ["/dev/xvda", "/dev/sdf", "/dev/sdg"][d]);
        x.open("ebs")
            .leaf("volumeId", &format!("vol-{:017x}", n * 8 + k * 3 + d))
            .leaf("status", "attached")
            .leaf("attachTime", &ts(n, d))
            .leaf("deleteOnTermination", if d == 0 { "true" } else { "false" })
            .close("ebs");
        x.close("item");
    }
    x.close("blockDeviceMapping");
    x.leaf("virtualizationType", "hvm");
    x.leaf("clientToken", &format!("{:08x}-ct", n));
    x.open("tagSet");
    x.open("item")
        .leaf("key", "Name")
        .leaf("value", &format!("web-{n}-{k}"))
        .close("item");
    x.open("item")
        .leaf("key", "env")
        .leaf("value", if n % 2 == 0 { "prod" } else { "staging" })
        .close("item");
    if n % 4 == 0 {
        x.open("item")
            .leaf("key", "note")
            .leaf("value", "a &lt; b &amp; c &quot;q&quot; &#233;")
            .close("item");
    }
    x.close("tagSet");
    x.leaf("hypervisor", "xen");
    x.open("networkInterfaceSet");
    for nic in 0..1 + (n + k) % 2 {
        let nip = format!("10.{}.{}.{}", n % 250, 100 + nic, 10 + k);
        x.open("item");
        x.leaf(
            "networkInterfaceId",
            &format!("eni-{:017x}", n * 8 + k * 2 + nic),
        );
        x.leaf("subnetId", &format!("subnet-{:017x}", n % 11));
        x.leaf("vpcId", &format!("vpc-{:017x}", n % 3));
        x.leaf("description", if nic == 0 { "" } else { "secondary" });
        x.leaf("ownerId", ACCOUNT);
        x.leaf("status", "in-use");
        x.leaf(
            "macAddress",
            &format!(
                "0e:{:02x}:{:02x}:{:02x}:00:{:02x}",
                n % 256,
                k,
                nic,
                (n / 256) % 256
            ),
        );
        x.leaf("privateIpAddress", &nip);
        x.leaf(
            "privateDnsName",
            &format!("ip-{}.ec2.internal", nip.replace('.', "-")),
        );
        x.leaf("sourceDestCheck", "true");
        x.open("groupSet")
            .open("item")
            .leaf("groupId", &format!("sg-{:017x}", n % 13))
            .leaf("groupName", "default")
            .close("item")
            .close("groupSet");
        x.open("attachment")
            .leaf("attachmentId", &format!("eni-attach-{:017x}", n * 8 + nic))
            .leaf("deviceIndex", &nic.to_string())
            .leaf("status", "attached")
            .leaf("attachTime", &ts(n, 9))
            .leaf("deleteOnTermination", "true")
            .leaf("networkCardIndex", "0")
            .close("attachment");
        if k == 0 && nic == 0 {
            x.open("association")
                .leaf("publicIp", "54.0.0.1")
                .leaf("publicDnsName", "ec2-54-0-0-1.compute-1.amazonaws.com")
                .leaf("ipOwnerId", "amazon")
                .close("association");
        }
        x.open("privateIpAddressesSet");
        for a in 0..1 + nic {
            x.open("item")
                .leaf(
                    "privateIpAddress",
                    &format!(
                        "{nip}{}",
                        if a == 0 {
                            String::new()
                        } else {
                            format!("{a}")
                        }
                    ),
                )
                .leaf("privateDnsName", "ip.ec2.internal")
                .leaf("primary", if a == 0 { "true" } else { "false" })
                .close("item");
        }
        x.close("privateIpAddressesSet");
        x.empty("ipv6AddressesSet");
        x.leaf("interfaceType", "interface");
        x.close("item");
    }
    x.close("networkInterfaceSet");
    x.open("iamInstanceProfile")
        .leaf(
            "arn",
            &format!("arn:aws:iam::{ACCOUNT}:instance-profile/app-{}", n % 5),
        )
        .leaf("id", &format!("AIPA{:016X}", n))
        .close("iamInstanceProfile");
    x.leaf("ebsOptimized", if n % 2 == 0 { "true" } else { "false" });
    x.leaf("enaSupport", "true");
    x.open("cpuOptions")
        .leaf("coreCount", &(1 << (n % 3)).to_string())
        .leaf("threadsPerCore", "2")
        .close("cpuOptions");
    x.open("capacityReservationSpecification")
        .leaf("capacityReservationPreference", "open")
        .close("capacityReservationSpecification");
    x.open("hibernationOptions")
        .leaf("configured", "false")
        .close("hibernationOptions");
    x.open("metadataOptions")
        .leaf("state", "applied")
        .leaf(
            "httpTokens",
            if n % 3 == 0 { "optional" } else { "required" },
        )
        .leaf("httpPutResponseHopLimit", "2")
        .leaf("httpEndpoint", "enabled")
        .leaf("httpProtocolIpv6", "disabled")
        .leaf("instanceMetadataTags", "disabled")
        .close("metadataOptions");
    x.open("enclaveOptions")
        .leaf("enabled", "false")
        .close("enclaveOptions");
    x.leaf("bootMode", "uefi-preferred");
    x.leaf("platformDetails", "Linux/UNIX");
    x.leaf("usageOperation", "RunInstances");
    x.leaf("usageOperationUpdateTime", &ts(n, 2));
    x.open("privateDnsNameOptions")
        .leaf("hostnameType", "ip-name")
        .leaf("enableResourceNameDnsARecord", "false")
        .leaf("enableResourceNameDnsAAAARecord", "false")
        .close("privateDnsNameOptions");
    x.open("maintenanceOptions")
        .leaf("autoRecovery", "default")
        .close("maintenanceOptions");
    x.leaf("currentInstanceBootMode", "legacy-bios");
    x.close("item");
}

/// `items` reservations per page, each with 1-2 instances.
pub fn describe_instances(items: usize, page: usize) -> String {
    let mut x = Xml::new(
        "DescribeInstancesResponse",
        "http://ec2.amazonaws.com/doc/2016-11-15/",
    );
    x.leaf("requestId", "8f7e6d5c-4b3a-4291-8f7e-6d5c4b3a2910");
    x.open("reservationSet");
    for i in 0..items {
        let n = page * items + i;
        x.open("item");
        x.leaf("reservationId", &format!("r-{:017x}", n));
        x.leaf("ownerId", ACCOUNT);
        if n % 4 == 0 {
            x.leaf("requesterId", "940372691376");
        }
        x.empty("groupSet");
        x.open("instancesSet");
        for k in 0..1 + n % 2 {
            instance(&mut x, n, k);
        }
        x.close("instancesSet");
        x.close("item");
    }
    x.close("reservationSet");
    if page + 1 < PAGES {
        x.leaf("nextToken", &token("DescribeInstances", items, page + 1));
    }
    x.finish("DescribeInstancesResponse")
}

pub fn xml_body(op: &str, items: usize, page: usize) -> Option<String> {
    match op {
        "ListRoles" => Some(list_roles(items, page)),
        "DescribeInstances" => Some(describe_instances(items, page)),
        _ => None,
    }
}

pub fn http_response_xml(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nx-amzn-RequestId: 6a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nDate: Mon, 30 Nov 2026 12:00:00 GMT\r\nServer: AmazonEC2\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}
