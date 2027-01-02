use crate::palette::{contains_search, search_key};
use inventory_assessment::waste::registry::{Assessment, Check, Disposition, Runner, SavingsClaim};
use inventory_core::inventory::ResourceKey;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum State {
    Finding,
    NoFinding,
    NotAssessed,
}

impl State {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Finding => "Findings",
            Self::NoFinding => "Passed",
            Self::NotAssessed => "Not checked",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub state: State,
    pub check_id: &'static str,
    pub title: String,
    pub area: String,
    pub detail: String,
    pub amount: String,
    pub resource: Option<ResourceKey>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub checks: usize,
    pub with_findings: usize,
    pub clear: usize,
    pub not_assessed: usize,
    pub findings: usize,
    pub usd_micros: u64,
    pub unpriced: usize,
    pub ran: usize,
}

impl Counts {
    pub(crate) fn savings(&self) -> Option<String> {
        let known = self.usd_micros > 0
            || (self.checks > 0 && self.not_assessed == 0 && self.unpriced == 0);
        known.then(|| dollars(self.usd_micros))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CostReport {
    pub entries: Vec<Entry>,
    pub counts: Counts,
    pub missing: BTreeMap<&'static str, usize>,
}

impl CostReport {
    pub(crate) fn not_assessed_reason(&self) -> String {
        if self.missing.is_empty() {
            return String::new();
        }
        let reasons = self
            .missing
            .iter()
            .map(|(reason, count)| format!("{reason} ({})", super::number(*count)))
            .collect::<Vec<_>>()
            .join("; ");
        format!("Not checked: {reasons}.")
    }
}

#[derive(Default)]
struct Group<'a> {
    findings: usize,
    clear: usize,
    missing: BTreeMap<&'static str, usize>,
    check: Option<&'a Check>,
}

pub(crate) fn build_report(rows: &[Assessment<'_>]) -> CostReport {
    let mut report = CostReport::default();
    let mut groups: BTreeMap<&str, Group<'_>> = BTreeMap::new();
    for row in rows {
        let group = groups.entry(row.check.id).or_default();
        group.check = Some(row.check);
        match row.disposition {
            Disposition::Finding {
                reason,
                age_days,
                savings,
            } => {
                group.findings = group.findings.saturating_add(1);
                match savings {
                    Some(claim) => {
                        report.counts.usd_micros = report
                            .counts
                            .usd_micros
                            .saturating_add(claim.usd_micros.get());
                    }
                    None => report.counts.unpriced = report.counts.unpriced.saturating_add(1),
                }
                let age = age_days.map_or_else(String::new, |days| format!(" · {days} days old"));
                report.entries.push(Entry {
                    detail: format!("{reason}{age}"),
                    amount: savings
                        .as_ref()
                        .map_or_else(|| "No price".to_owned(), amount),
                    resource: row.item.map(|(key, _)| key.clone()),
                    ..entry(row.check, State::Finding)
                });
            }
            Disposition::NoFinding => group.clear = group.clear.saturating_add(1),
            Disposition::NotAssessed(reason) => {
                let count = group.missing.entry(reason).or_default();
                *count = count.saturating_add(usize::from(row.item.is_some()));
            }
        }
    }
    for group in groups.values() {
        add_group(&mut report, group);
        for &reason in group.missing.keys() {
            let total = report.missing.entry(reason).or_default();
            *total = total.saturating_add(1);
        }
    }
    report.entries.sort_by(|a, b| {
        a.state
            .cmp(&b.state)
            .then_with(|| a.area.cmp(&b.area))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.resource.cmp(&b.resource))
            .then_with(|| a.detail.cmp(&b.detail))
    });
    report
}

fn add_group(report: &mut CostReport, group: &Group<'_>) {
    let Some(check) = group.check else {
        return;
    };
    let counts = &mut report.counts;
    counts.checks = counts.checks.saturating_add(1);
    if group.findings > 0 || group.clear > 0 {
        counts.ran = counts.ran.saturating_add(1);
    }
    counts.findings = counts.findings.saturating_add(group.findings);
    let bucket = if group.findings > 0 {
        &mut counts.with_findings
    } else if group.missing.is_empty() {
        &mut counts.clear
    } else {
        &mut counts.not_assessed
    };
    *bucket = bucket.saturating_add(1);
    if group.clear > 0 {
        report.entries.push(Entry {
            detail: format!("{} passed", resources(group.clear)),
            ..entry(check, State::NoFinding)
        });
    }
    for (reason, count) in &group.missing {
        let detail = if *count > 0 {
            format!("Needs {reason} · {}", resources(*count))
        } else if matches!(check.runner, Runner::Snapshot(_)) {
            "No matching resources in this inventory".to_owned()
        } else {
            format!("Needs {reason}")
        };
        report.entries.push(Entry {
            detail,
            ..entry(check, State::NotAssessed)
        });
    }
}

fn resources(count: usize) -> String {
    cmdb_ui::naming::items(count, "resource", "resources")
}

fn entry(check: &Check, state: State) -> Entry {
    let (area, name) = check.id.split_once('.').unwrap_or(("", check.id));
    Entry {
        state,
        check_id: check.id,
        title: words(name),
        area: words(area),
        detail: String::new(),
        amount: String::new(),
        resource: None,
    }
}

fn words(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for word in value.split('_') {
        if !out.is_empty() {
            out.push(' ');
        }
        if let Some(name) = service_name(word) {
            out.push_str(name);
        } else if out.is_empty() {
            let mut letters = word.chars();
            out.extend(letters.next().map(|first| first.to_ascii_uppercase()));
            out.push_str(letters.as_str());
        } else {
            out.push_str(word);
        }
    }
    out
}

fn service_name(word: &str) -> Option<&'static str> {
    Some(match word {
        "ami" => "AMI",
        "asg" => "ASG",
        "az" => "AZ",
        "cloudfront" => "CloudFront",
        "cloudwatch" => "CloudWatch",
        "cpu" => "CPU",
        "db" => "DB",
        "dns" => "DNS",
        "dynamodb" => "DynamoDB",
        "ebs" => "EBS",
        "ec2" => "EC2",
        "ecr" => "ECR",
        "ecs" => "ECS",
        "efs" => "EFS",
        "eip" => "EIP",
        "eks" => "EKS",
        "fargate" => "Fargate",
        "gp2" => "gp2",
        "gp3" => "gp3",
        "gpu" => "GPU",
        "ia" => "IA",
        "iops" => "IOPS",
        "ip" => "IP",
        "ipv4" => "IPv4",
        "kubernetes" => "Kubernetes",
        "lb" => "load balancer",
        "ml" => "ML",
        "nat" => "NAT",
        "nonprod" => "non-production",
        "rds" => "RDS",
        "s3" => "S3",
        "vpc" => "VPC",
        _ => return None,
    })
}

fn amount(claim: &SavingsClaim) -> String {
    let (year, month) = claim.month();
    format!("{} · {year:04}-{month:02}", dollars(claim.usd_micros.get()))
}

pub(crate) fn dollars(usd_micros: u64) -> String {
    if usd_micros > 0 && usd_micros < 10_000 {
        return "under $0.01".to_owned();
    }
    format!(
        "${}.{:02}",
        cmdb_ui::naming::grouped(usd_micros / 1_000_000),
        usd_micros % 1_000_000 / 10_000
    )
}

pub(crate) fn matching(entries: &[Entry], query: &str, state: Option<State>) -> Vec<usize> {
    let needle = search_key(query.trim());
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            state.is_none_or(|selected| entry.state == selected)
                && (contains_search(&entry.title, &needle)
                    || contains_search(&entry.area, &needle)
                    || contains_search(entry.check_id, &needle)
                    || contains_search(&entry.detail, &needle)
                    || entry.resource.as_ref().is_some_and(|key| {
                        contains_search(key.id.as_str(), &needle)
                            || contains_search(key.account.as_str(), &needle)
                            || contains_search(key.region.as_str(), &needle)
                    }))
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_assessment::waste::registry::CHECKS;

    fn missing() -> Vec<Assessment<'static>> {
        CHECKS
            .iter()
            .map(|check| Assessment {
                check,
                item: None,
                disposition: Disposition::NotAssessed("billing data"),
            })
            .collect()
    }

    #[test]
    fn checks_without_evidence_are_all_listed_and_never_counted_clear() {
        let report = build_report(&missing());
        assert_eq!(report.entries.len(), CHECKS.len());
        assert_eq!(report.counts.not_assessed, CHECKS.len());
        assert_eq!(report.counts.clear, 0);
        assert_eq!(report.counts.ran, 0);
        assert!(
            report
                .entries
                .iter()
                .all(|entry| entry.state == State::NotAssessed)
        );
    }

    #[test]
    fn savings_stay_unknown_until_money_is_found_or_every_check_ran() {
        let counts = |checks, usd_micros, not_assessed, unpriced| Counts {
            checks,
            usd_micros,
            not_assessed,
            unpriced,
            ..Counts::default()
        };
        assert_eq!(counts(0, 0, 0, 0).savings(), None);
        assert_eq!(counts(160, 0, 159, 0).savings(), None);
        assert_eq!(counts(160, 0, 0, 1).savings(), None);
        assert_eq!(counts(160, 0, 0, 0).savings(), Some(dollars(0)));
        assert_eq!(
            counts(160, 5_000_000, 159, 1).savings(),
            Some(dollars(5_000_000))
        );
    }

    #[test]
    fn a_partly_checked_rule_is_not_reported_as_clear() {
        let check = CHECKS.first().expect("registered check");
        let row = |disposition| Assessment {
            check,
            item: None,
            disposition,
        };
        let report = build_report(&[
            row(Disposition::NoFinding),
            row(Disposition::NotAssessed("tags")),
        ]);
        assert_eq!(report.counts.clear, 0);
        assert_eq!(report.counts.not_assessed, 1);
        assert_eq!(report.counts.ran, 1);
        assert_eq!(report.entries.len(), 2);
    }

    #[test]
    fn findings_come_first_and_an_unpriced_finding_shows_no_amount() {
        let mut rows = missing();
        rows[3].disposition = Disposition::Finding {
            reason: "old",
            age_days: Some(400),
            savings: None,
        };
        let report = build_report(&rows);
        let first = report.entries.first().expect("an entry");
        assert_eq!(first.state, State::Finding);
        assert_eq!(first.detail, "old · 400 days old");
        assert_eq!(first.amount, "No price");
        assert_eq!(report.counts.usd_micros, 0);
        assert_eq!(report.counts.unpriced, 1);
    }

    #[test]
    fn not_assessed_reasons_name_the_missing_data() {
        let report = build_report(&missing());
        assert_eq!(
            report.not_assessed_reason(),
            format!("Not checked: billing data ({}).", CHECKS.len())
        );
        let check = CHECKS.first().expect("registered check");
        let report = build_report(&[Assessment {
            check,
            item: None,
            disposition: Disposition::NoFinding,
        }]);
        assert_eq!(report.not_assessed_reason(), "");
    }

    #[test]
    fn search_and_state_narrow_the_list_together() {
        let report = build_report(&missing());
        let all = matching(&report.entries, "", None).len();
        let snapshots = matching(&report.entries, "snapshot", None).len();
        assert_eq!(all, CHECKS.len());
        assert!(snapshots > 0 && snapshots < all);
        assert!(matching(&report.entries, "snapshot", Some(State::Finding)).is_empty());
    }

    #[test]
    fn titles_and_amounts_read_as_plain_text() {
        assert_eq!(words("old_manual_db_snapshot"), "Old manual DB snapshot");
        assert_eq!(words("ebs"), "EBS");
        assert_eq!(words("cold_ia_objects"), "Cold IA objects");
        assert_eq!(
            words("overprovisioned_asg_floor"),
            "Overprovisioned ASG floor"
        );
        assert_eq!(dollars(1_234_560_000), "$1,234.56");
        assert_eq!(dollars(9_999), "under $0.01");
    }

    #[test]
    fn search_matches_displayed_account_and_region() -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

        let row = Entry {
            state: State::Finding,
            check_id: "example.check",
            title: "Example check".to_owned(),
            area: "Example".to_owned(),
            detail: "Synthetic finding".to_owned(),
            amount: String::new(),
            resource: Some(ResourceKey {
                account: AccountId::parse("111111111111")?,
                region: Region::parse("us-east-1")?,
                kind: Kind::parse("AWS::Example::Thing")?,
                id: ResourceId::parse("example-resource")?,
            }),
        };
        let mut without_resource = row.clone();
        without_resource.state = State::NotAssessed;
        without_resource.resource = None;
        let rows = [row, without_resource];

        assert_eq!(matching(&rows, "111111111111", None), vec![0]);
        assert_eq!(matching(&rows, " US-EAST-1 ", None), vec![0]);
        assert_eq!(matching(&rows, "example-resource", None), vec![0]);
        assert_eq!(matching(&rows, "us-east-1", Some(State::Finding)), vec![0]);
        assert!(matching(&rows, "us-east-1", Some(State::NotAssessed)).is_empty());
        assert!(matching(&rows, "us-west-2", None).is_empty());
        assert_eq!(matching(&rows, "", None), vec![0, 1]);
        Ok(())
    }
}
