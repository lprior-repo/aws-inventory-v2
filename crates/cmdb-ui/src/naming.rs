//! Plain-language presentation of AWS identities: the short name people use
//! for a resource, a readable resource kind and grouped counts.

/// The name a person would call a resource: its recorded name, unless that
/// is empty or an ARN, else the meaningful tail of its ARN id
/// (`backstage-portal-task` from `…:task-definition/backstage-portal-task:3`).
/// Ids that are not ARNs (`vpc-064b…`, `Budget`) are already short.
pub fn short_name<'a>(name: &'a str, id: &'a str) -> &'a str {
    let name = name.trim();
    let source = if name.is_empty() { id } else { name };
    arn_tail(source).unwrap_or(source)
}

/// The resource part of an ARN reduced to its last meaningful segment, or
/// `None` when `value` is not an ARN.
fn arn_tail(value: &str) -> Option<&str> {
    let resource = value.strip_prefix("arn:")?.splitn(5, ':').nth(4)?;
    let resource = resource.strip_suffix(":*").unwrap_or(resource);
    let resource = resource.trim_end_matches('/');
    // A trailing `:3` is a revision (task definitions, layers), not a name.
    let resource = match resource.rsplit_once(':') {
        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => resource,
    };
    let mut segments = resource.rsplit('/').filter(|segment| !segment.is_empty());
    let last = segments.next().unwrap_or(resource);
    // `targetgroup/WPServers/c3ad263fa3834948`: a generated hex suffix says
    // less than the segment before it.
    let last = match segments.next() {
        Some(previous) if generated_hex(last) => previous,
        _ => last,
    };
    let tail = last
        .rsplit(':')
        .find(|part| !part.is_empty())
        .unwrap_or(last);
    Some(if tail.is_empty() { resource } else { tail })
}

fn generated_hex(value: &str) -> bool {
    value.len() >= 12
        && value.bytes().all(|b| b.is_ascii_hexdigit())
        && value.bytes().any(|b| b.is_ascii_digit())
        && value.bytes().any(|b| b.is_ascii_alphabetic())
}

/// Writes `IAM · Managed policy` for `AWS::IAM::ManagedPolicy` (and
/// `Bedrock · Agent` for `AWS::ApiOnly::Bedrock::Agent`) into `out`,
/// replacing its contents. Kinds without a namespace are humanised whole.
pub fn write_friendly_kind(kind: &str, out: &mut String) {
    out.clear();
    let short = kind
        .strip_prefix("AWS::ApiOnly::")
        .or_else(|| kind.strip_prefix("AWS::"))
        .unwrap_or(kind);
    match short.split_once("::") {
        Some((service, rest)) if !service.is_empty() && !rest.is_empty() => {
            out.push_str(service);
            out.push_str(" · ");
            humanise(rest, out);
        }
        _ => humanise(short, out),
    }
}

/// `ManagedPolicy` → `Managed policy`, `DBInstance` → `DB instance`,
/// `VPC` → `VPC`; `::` between parts reads as a space. Word breaks fall
/// before a capital that follows a lower-case letter or digit, or that ends
/// an upper-case run and starts a lower-case word.
fn humanise(camel: &str, out: &mut String) {
    if !camel.is_ascii() {
        out.push_str(camel);
        return;
    }
    let bytes = camel.as_bytes();
    let mut pending_space = false;
    for (index, &byte) in bytes.iter().enumerate() {
        if matches!(byte, b':' | b'_' | b' ') {
            pending_space = !out.is_empty();
            continue;
        }
        let previous = index.checked_sub(1).and_then(|at| bytes.get(at)).copied();
        let next_lower = bytes
            .get(index.saturating_add(1))
            .is_some_and(u8::is_ascii_lowercase);
        let upper = byte.is_ascii_uppercase();
        let starts_word = upper
            && previous.is_some_and(|previous| {
                previous.is_ascii_lowercase()
                    || previous.is_ascii_digit()
                    || (previous.is_ascii_uppercase() && next_lower)
            });
        if (starts_word || pending_space) && !out.is_empty() {
            out.push(' ');
        }
        let word_start = starts_word || pending_space;
        pending_space = false;
        if word_start && upper && next_lower {
            out.push(char::from(byte.to_ascii_lowercase()));
        } else {
            out.push(char::from(byte));
        }
    }
}

/// `11,910` from `11910`.
pub fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len().saturating_sub(index)) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `1 account`, `4 Regions`: a grouped count and its noun, plural unless one.
pub fn counted(count: u64, one: &str, many: &str) -> String {
    let mut text = grouped(count);
    text.push(' ');
    text.push_str(if count == 1 { one } else { many });
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(value: &str) -> String {
        let mut out = String::new();
        write_friendly_kind(value, &mut out);
        out
    }

    #[test]
    fn arn_ids_shorten_to_the_name_people_use() {
        for (id, expected) in [
            (
                "arn:aws:ecs:us-east-1:294022175841:task-definition/backstage-portal-task:3",
                "backstage-portal-task",
            ),
            (
                "arn:aws:iam::294022175841:policy/backstage-e2e-workload-boundary",
                "backstage-e2e-workload-boundary",
            ),
            (
                "arn:aws:cloudwatch:us-east-1:294022175841:alarm:backstage-e2e-alb-5xx",
                "backstage-e2e-alb-5xx",
            ),
            (
                "arn:aws:elasticloadbalancing:us-east-1:294022175841:targetgroup/WPServers/c3ad263fa3834948",
                "WPServers",
            ),
            (
                "arn:aws:logs:us-east-1:294022175841:log-group:/aws/apigateway/forge-e2e:*",
                "forge-e2e",
            ),
            (
                "arn:aws:s3:::lambda-python-terraform-state-dev",
                "lambda-python-terraform-state-dev",
            ),
            (
                "arn:aws:lambda:us-east-1:294022175841:function:basicFunction",
                "basicFunction",
            ),
            (
                "arn:aws:organizations::294022175841:account/o-ytp452cksy/049665378316",
                "049665378316",
            ),
            ("vpc-064bd2491f61f83ed", "vpc-064bd2491f61f83ed"),
            (
                "19:backstage-flow-logs|36:terraform",
                "19:backstage-flow-logs|36:terraform",
            ),
        ] {
            assert_eq!(short_name("", id), expected, "{id}");
            assert_eq!(short_name(id, id), expected, "{id}");
        }
        assert_eq!(short_name(" portal ", "arn:aws:s3:::bucket"), "portal");
    }

    #[test]
    fn kinds_read_as_service_and_plain_words() {
        assert_eq!(kind("AWS::IAM::ManagedPolicy"), "IAM · Managed policy");
        assert_eq!(kind("AWS::EC2::VPC"), "EC2 · VPC");
        assert_eq!(kind("AWS::RDS::DBInstance"), "RDS · DB instance");
        assert_eq!(kind("AWS::ApiOnly::Bedrock::Agent"), "Bedrock · Agent");
        assert_eq!(kind("AWS::Logs::LogGroup"), "Logs · Log group");
        assert_eq!(
            kind("AWS::ApiOnly::Ec2SecurityGroupRule"),
            "Ec2 security group rule"
        );
        assert_eq!(kind("Custom"), "Custom");
    }

    #[test]
    fn counts_group_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(11_910), "11,910");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(counted(1, "account", "accounts"), "1 account");
        assert_eq!(counted(1_201, "resource", "resources"), "1,201 resources");
    }

    #[test]
    fn short_name_uses_the_recorded_name_unless_it_is_empty() {
        assert_eq!(short_name("portal", "arn:aws:s3:::bucket"), "portal");
        assert_eq!(short_name("  ", "arn:aws:s3:::bucket"), "bucket");
        assert_eq!(short_name("Budget", "Budget"), "Budget");
        assert_eq!(short_name("", ""), "");
        assert_eq!(short_name("arn:aws:s3:::bucket", "ignored-id"), "bucket");
    }

    #[test]
    fn friendly_kinds_handle_odd_and_malformed_input() {
        for (value, expected) in [
            ("AWS::S3::Bucket", "S3 · Bucket"),
            ("AWS::ApiOnly::ServiceQuotas", "Service quotas"),
            ("AWS::", ""),
            ("AWS::::", ""),
            ("", ""),
            ("AWS::EC2::", "EC2"),
            ("AWS::EC2::NetworkAcl_Entry", "EC2 · Network acl entry"),
            ("Ä::Thing", "Ä · Thing"),
        ] {
            assert_eq!(kind(value), expected, "{value:?}");
        }
    }

    #[test]
    fn grouped_covers_every_digit_length() {
        for (count, expected) in [
            (0, "0"),
            (1, "1"),
            (10, "10"),
            (100, "100"),
            (999, "999"),
            (1_000, "1,000"),
            (1_000_000, "1,000,000"),
            (1_000_000_000, "1,000,000,000"),
            (u64::MAX, "18,446,744,073,709,551,615"),
        ] {
            assert_eq!(grouped(count), expected, "{count}");
        }
    }
}
