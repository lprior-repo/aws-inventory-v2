use std::borrow::Cow;

#[must_use]
pub fn short_name<'a>(name: &'a str, id: &'a str) -> Cow<'a, str> {
    let trimmed_name = name.trim();
    let source = if trimmed_name.is_empty() {
        id
    } else {
        trimmed_name
    };
    if let Some(composite) = composite_name(source) {
        return Cow::Owned(composite);
    }
    Cow::Borrowed(arn_tail(source).unwrap_or(source))
}

fn composite_name(id: &str) -> Option<String> {
    let fields = composite_fields(id)?;
    match fields.as_slice() {
        [instance, _, account, principal, principal_type]
            if instance.starts_with("arn:") && instance.contains(":sso:") =>
        {
            Some(format!(
                "{account} · {} {principal}",
                principal_type.to_ascii_lowercase()
            ))
        }
        [_, _, ..] => Some(
            fields
                .iter()
                .map(|field| arn_tail(field).unwrap_or(field))
                .collect::<Vec<_>>()
                .join(" · "),
        ),
        _ => None,
    }
}

fn composite_fields(id: &str) -> Option<Vec<&str>> {
    if !id.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let mut fields = Vec::new();
    let mut rest = id;
    loop {
        let (length, tail) = rest.split_once(':')?;
        let length = length.parse::<usize>().ok()?;
        fields.push(tail.get(..length)?);
        rest = tail.get(length..)?;
        if rest.is_empty() {
            return Some(fields);
        }
        rest = rest.strip_prefix('|')?;
    }
}

fn arn_tail(value: &str) -> Option<&str> {
    let mut fields = value.strip_prefix("arn:")?.splitn(5, ':');
    let service = fields.nth(1)?;
    let resource = fields.nth(2)?;
    if service == "cloudwatch"
        && let Some(alarm_name) = resource.strip_prefix("alarm:")
        && !alarm_name.is_empty()
    {
        return Some(alarm_name);
    }
    let trimmed_resource = resource
        .strip_suffix(":*")
        .unwrap_or(resource)
        .trim_end_matches('/');
    let inner_resource = match trimmed_resource.rsplit_once(':') {
        Some((head, tail))
            if (head.contains(':') || head.contains('/'))
                && !tail.is_empty()
                && tail.bytes().all(|b| b.is_ascii_digit()) =>
        {
            head
        }
        _ => trimmed_resource,
    };
    let mut segments = inner_resource
        .rsplit('/')
        .filter(|segment| !segment.is_empty());
    let last = segments.next().unwrap_or(inner_resource);
    let inner_last = match segments.next() {
        Some(previous)
            if service == "elasticloadbalancing"
                && (load_balancer_id(inner_resource)
                    || target_group_id(inner_resource)
                    || (!inner_resource.starts_with("loadbalancer/") && generated_hex(last))) =>
        {
            previous
        }
        _ => last,
    };
    let tail = inner_last
        .rsplit(':')
        .find(|part| !part.is_empty())
        .unwrap_or(inner_last);
    Some(if tail.is_empty() {
        inner_resource
    } else {
        tail
    })
}

fn target_group_id(resource: &str) -> bool {
    resource
        .strip_prefix("targetgroup/")
        .and_then(|tail| tail.split_once('/'))
        .is_some_and(|(name, id)| {
            !name.is_empty() && id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

fn load_balancer_id(resource: &str) -> bool {
    resource
        .strip_prefix("loadbalancer/")
        .and_then(|tail| tail.split_once('/'))
        .filter(|(kind, _)| matches!(*kind, "app" | "net" | "gwy"))
        .and_then(|(_, tail)| tail.split_once('/'))
        .is_some_and(|(name, id)| {
            !name.is_empty() && id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

fn generated_hex(value: &str) -> bool {
    value.len() >= 12
        && value.bytes().all(|b| b.is_ascii_hexdigit())
        && value.bytes().any(|b| b.is_ascii_digit())
        && value.bytes().any(|b| b.is_ascii_alphabetic())
}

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
            && previous.is_some_and(|item_previous| {
                item_previous.is_ascii_lowercase()
                    || item_previous.is_ascii_digit()
                    || (item_previous.is_ascii_uppercase() && next_lower)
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

#[must_use]
pub fn elide_middle(name: &str, longest: usize) -> Cow<'_, str> {
    let length = name.chars().count();
    if length <= longest {
        return Cow::Borrowed(name);
    }
    let kept = longest.saturating_sub(1);
    let head = kept / 2;
    let tail = length.saturating_sub(kept.saturating_sub(head));
    let mut short: String = name.chars().take(head).collect();
    short.push('…');
    short.extend(name.chars().skip(tail));
    Cow::Owned(short)
}

#[must_use]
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

#[must_use]
pub fn items(count: usize, one: &str, many: &str) -> String {
    counted(u64::try_from(count).unwrap_or(u64::MAX), one, many)
}

#[must_use]
pub fn counted(count: u64, one: &str, many: &str) -> String {
    let mut text = grouped(count);
    text.push(' ');
    text.push_str(if count == 1 { one } else { many });
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_keep_the_start_and_the_end_that_tells_them_apart() {
        let first = elide_middle("awsi-bench-996b4d3716-state-machine-001", 21);
        let second = elide_middle("awsi-bench-996b4d3716-state-machine-002", 21);
        assert_eq!(first, "awsi-bench…achine-001");
        assert_ne!(first, second);
        assert_eq!(elide_middle("unit-test-activity", 21), "unit-test-activity");
        assert_eq!(elide_middle("ééééé", 3), "é…é");
    }

    fn kind(value: &str) -> String {
        let mut out = String::new();
        write_friendly_kind(value, &mut out);
        out
    }

    #[test]
    fn numeric_and_hex_resource_names_remain_distinct_from_arn_qualifiers() {
        for (arn, expected) in [
            (
                "arn:aws:lambda:us-east-1:123456789012:function:1234",
                "1234",
            ),
            (
                "arn:aws:lambda:us-east-1:123456789012:function:1234:5",
                "1234",
            ),
            (
                "arn:aws:cloudwatch:us-east-1:123456789012:alarm:1234",
                "1234",
            ),
            (
                "arn:aws:iam::123456789012:role/team/abc123def456",
                "abc123def456",
            ),
        ] {
            assert_eq!(short_name("", arn), expected);
        }
    }

    #[test]
    fn target_group_names_do_not_depend_on_hex_identifier_composition() {
        for (arn, expected) in [
            (
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:targetgroup/my-targets/1234567890123456",
                "my-targets",
            ),
            (
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:targetgroup/my-targets/abcdefabcdefabcd",
                "my-targets",
            ),
            (
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:targetgroup/my-targets/73e2d6bc24d8a067",
                "my-targets",
            ),
            (
                "arn:aws:iam::123456789012:role/team/1234567890123456",
                "1234567890123456",
            ),
            (
                "arn:aws:elasticloadbalancing:us-west-2:123456789012:other/name/1234567890123456",
                "1234567890123456",
            ),
        ] {
            assert_eq!(short_name("", arn), expected);
        }
    }

    #[test]
    fn load_balancer_names_do_not_depend_on_hex_identifier_composition() {
        for kind in ["app", "net", "gwy"] {
            for id in ["1234567890123456", "abcdefabcdefabcd", "73e2d6bc24d8a067"] {
                let arn = format!(
                    "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/{kind}/my-balancer/{id}"
                );
                assert_eq!(short_name("", &arn), "my-balancer");
            }
        }
        for name in ["1234567890123456", "abc123def4567890", "abcdefabcdefabcd"] {
            let classic =
                format!("arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/{name}");
            assert_eq!(short_name("", &classic), name);
        }
        let unknown = "arn:aws:elasticloadbalancing:us-west-2:123456789012:loadbalancer/other/name/1234567890123456";
        assert_eq!(short_name("", unknown), "1234567890123456");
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
    fn length_prefixed_ids_read_as_their_parts() {
        for (id, expected) in [
            (
                "46:arn:aws:sso:::instance/ssoins-7223821d38cdac39|71:arn:aws:sso:::permissionSet/ssoins-7223821d38cdac39/ps-d5171c13f27951ba|12:757603959121|36:e498b4d8-80d1-70fb-6817-5334030523fa|4:USER",
                "757603959121 · user e498b4d8-80d1-70fb-6817-5334030523fa",
            ),
            (
                "19:backstage-flow-logs|9:terraform",
                "backstage-flow-logs · terraform",
            ),
            ("3:a|b|1:c", "a|b · c"),
            ("3:abc", "3:abc"),
            ("9:abc|1:d", "9:abc|1:d"),
            ("3:abcd|1:e", "3:abcd|1:e"),
            ("1:é|1:a", "1:é|1:a"),
        ] {
            assert_eq!(short_name("", id), expected, "{id}");
        }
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

#[cfg(test)]
mod cloudwatch_alarm_name_regression {
    use super::short_name;

    #[test]
    fn cloudwatch_alarm_arn_keeps_the_complete_name() {
        assert_eq!(
            short_name(
                "",
                "arn:aws:cloudwatch:us-east-1:123456789012:alarm:app:1234"
            ),
            "app:1234"
        );
        assert_eq!(
            short_name(
                "",
                "arn:aws:cloudwatch:us-east-1:123456789012:alarm:app:warn"
            ),
            "app:warn"
        );
        assert_eq!(
            short_name("", "arn:aws:cloudwatch:us-east-1:123456789012:alarm:1234"),
            "1234"
        );
        assert_eq!(
            short_name(
                "",
                "arn:aws:cloudwatch:us-east-1:123456789012:alarm:app/warn"
            ),
            "app/warn"
        );
        assert_eq!(
            short_name("", "arn:aws:cloudwatch:us-east-1:123456789012:alarm:normal"),
            "normal"
        );
    }
}

#[cfg(test)]
mod invariant_tests;
