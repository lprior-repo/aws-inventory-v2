use super::super::region;
use super::peer;
use aws_sdk_ec2::types::SecurityGroupRule;
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn groups_xml(ids: &[String], next: Option<&str>) -> String {
    let items = ids
        .iter()
        .map(|id| format!("<item><groupId>{id}</groupId></item>"))
        .collect::<String>();
    let token = next.map_or_else(String::new, |value| {
        format!("<nextToken>{value}</nextToken>")
    });
    format!(
        "<DescribeSecurityGroupsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><securityGroupInfo>{items}</securityGroupInfo>{token}</DescribeSecurityGroupsResponse>"
    )
}

fn rules_xml(id: Option<&str>, next: Option<&str>) -> String {
    let item = id.map_or_else(String::new, |id| {
        let rule_id = format!("sgr-{id}");
        format!("<item><groupId>{id}</groupId><groupOwnerId>123456789012</groupOwnerId><isEgress>false</isEgress><ipProtocol>tcp</ipProtocol><fromPort>443</fromPort><toPort>443</toPort><cidrIpv4>192.0.2.0/24</cidrIpv4><description>wire-rule-{id}</description><securityGroupRuleId>{rule_id}</securityGroupRuleId></item>")
    });
    let token = next.map_or_else(String::new, |value| {
        format!("<nextToken>{value}</nextToken>")
    });
    format!(
        "<DescribeSecurityGroupRulesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><securityGroupRuleSet>{item}</securityGroupRuleSet>{token}</DescribeSecurityGroupRulesResponse>"
    )
}

fn requested_group(body: &str, groups: &[String]) -> Result<String, Box<dyn std::error::Error>> {
    if !body.contains("Action=DescribeSecurityGroupRules")
        || !body.contains("Filter.1.Name=group-id")
    {
        return Err("expected DescribeSecurityGroupRules with group-id filter".into());
    }
    let value = body
        .split('&')
        .find_map(|part| part.strip_prefix("Filter.1.Value.1="))
        .ok_or("request omitted its group id")?;
    if body.contains("Filter.1.Value.2=") || body.contains("Filter.2.") {
        return Err("request contains more than one test group id".into());
    }
    let id = groups
        .iter()
        .find(|id| id.as_str() == value)
        .ok_or("request group id is outside the fixture")?;
    Ok(id.clone())
}

fn expected_rule(id: &str) -> SecurityGroupRule {
    SecurityGroupRule::builder()
        .security_group_rule_id(format!("sgr-{id}"))
        .group_id(id)
        .group_owner_id("123456789012")
        .is_egress(false)
        .ip_protocol("tcp")
        .from_port(443)
        .to_port(443)
        .cidr_ipv4("192.0.2.0/24")
        .description(format!("wire-rule-{id}"))
        .build()
}

#[tokio::test]
async fn exact_group_shards_overlap_and_keep_empty_page_tokens_scoped() -> TestResult {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let (api, mut peer) = peer::start().await?;
        let groups = (0..16)
            .map(|index| format!("sg-{index:017x}"))
            .collect::<Vec<_>>();
        let job = tokio::spawn(region(api, 16));

        let discovery = peer.next().await?;
        if !discovery.body.contains("Action=DescribeSecurityGroups") {
            return Err("expected DescribeSecurityGroups discovery request".into());
        }
        discovery
            .respond(&groups_xml(&[], Some("groups-next")))
            .await?;
        let discovery = peer.next().await?;
        if !discovery.body.contains("Action=DescribeSecurityGroups")
            || !discovery.body.contains("NextToken=groups-next")
        {
            return Err("group discovery did not continue with its own token".into());
        }
        discovery.respond(&groups_xml(&groups, None)).await?;

        // Do not release any shard until all sixteen independent requests have
        // reached the peer. This proves the configured fanout is actually active.
        let mut first_pages = BTreeMap::new();
        for _ in 0..16 {
            let pending = peer.next().await?;
            let id = requested_group(&pending.body, &groups)?;
            if first_pages.insert(id, pending).is_some() {
                return Err("duplicate group shard request".into());
            }
        }
        if first_pages.len() != 16 {
            return Err("did not submit all sixteen group shards".into());
        }
        for (id, pending) in first_pages {
            pending
                .respond(&rules_xml(None, Some(&format!("rule-next-{id}"))))
                .await?;
        }

        // Each empty first rule page carries a distinct continuation. Collect all
        // resumed requests before replying, then verify token/filter association.
        let mut second_pages = BTreeMap::new();
        for _ in 0..16 {
            let pending = peer.next().await?;
            let id = requested_group(&pending.body, &groups)?;
            let token = format!("NextToken=rule-next-{id}");
            if !pending.body.contains(&token) {
                return Err("rule continuation token crossed group shards".into());
            }
            if second_pages.insert(id, pending).is_some() {
                return Err("duplicate resumed group shard request".into());
            }
        }
        if second_pages.len() != 16 {
            return Err("did not resume all sixteen group shards".into());
        }
        for (id, pending) in second_pages {
            pending.respond(&rules_xml(Some(&id), None)).await?;
        }

        let walk = peer::finish(job).await??;
        if walk.chains != 16 || walk.requests != 34 || walk.empty_continuations != 17 {
            return Err(format!(
                "unexpected walk totals: chains={}, requests={}, empty_continuations={}",
                walk.chains, walk.requests, walk.empty_continuations
            )
            .into());
        }
        if walk.rules.len() != 16 {
            return Err(format!("expected 16 rules, got {}", walk.rules.len()).into());
        }
        for id in groups {
            let rule = walk.rules.get(&format!("sgr-{id}"));
            if rule != Some(&expected_rule(&id)) {
                return Err(format!("modeled payload mismatch for group {id}").into());
            }
        }
        Ok(())
    })
    .await?
}
