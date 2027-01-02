use super::{CHECKS, Check, Context, Disposition, Runner, SavingsClaim, ebs, kinds};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, ResourceKey, ScopeOutcome},
    record::Record,
};
use std::collections::{BTreeMap, BTreeSet};

pub const SCOPE_OPERATIONS: [(&str, &str); 5] = [
    ("ec2", ebs::REQUIRED_SCOPES[0]),
    ("ec2", ebs::REQUIRED_SCOPES[1]),
    ("ec2", ebs::REQUIRED_SCOPES[2]),
    ("ec2", ebs::REQUIRED_SCOPES[3]),
    ("rds", "DescribeDBSnapshots"),
];

const SUPPORTING_KINDS: [&str; 3] = [
    kinds::EC2_VOLUME,
    kinds::API_ONLY_EC2_IMAGE,
    kinds::API_ONLY_EC2_SNAPSHOT_LOCK,
];

#[must_use]
pub fn reads_kind(kind: &str) -> bool {
    SUPPORTING_KINDS.contains(&kind)
        || CHECKS
            .iter()
            .any(|check| matches!(check.runner, Runner::Snapshot(_)) && check.kinds.contains(&kind))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeEvidence<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub service: &'a str,
    pub operation: &'a str,
    pub outcome: ScopeOutcome,
}

pub fn context<'a>(
    catalog: &'a RuntimeCatalog<'a>,
    records: &'a [(ResourceKey, Record)],
    scopes: impl IntoIterator<Item = ScopeEvidence<'a>>,
    observed_at_ms: i64,
) -> Context<'a> {
    let mut complete = BTreeMap::new();
    for scope in scopes {
        let observed = scope.outcome == ScopeOutcome::Complete;
        complete
            .entry((scope.service, scope.account, scope.region, scope.operation))
            .and_modify(|all| *all &= observed)
            .or_insert(observed);
    }
    Context::new(
        catalog,
        records,
        observed_at_ms,
        move |resource, service, operation| {
            complete.get(&(
                service,
                resource.account.as_str(),
                resource.region.as_str(),
                operation,
            )) == Some(&true)
        },
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Assessment<'a> {
    pub check: &'static Check,
    pub item: Option<&'a (ResourceKey, Record)>,
    pub disposition: Disposition,
}

#[derive(Default)]
struct Claims<'a>(BTreeSet<(&'a ResourceKey, &'static str, (u16, u8))>);

impl<'a> Claims<'a> {
    fn admit(&mut self, resource: &'a ResourceKey, claim: &SavingsClaim) -> bool {
        self.0.insert((resource, claim.dimension, claim.month()))
    }

    fn admit_finding(&mut self, resource: &'a ResourceKey, savings: &mut Option<SavingsClaim>) {
        if let Some(claim) = savings
            && !self.admit(resource, claim)
        {
            *savings = None;
        }
    }
}

#[must_use]
pub fn assess<'a>(context: &Context<'a>, account: Option<&AccountId>) -> Vec<Assessment<'a>> {
    let mut rows = Vec::with_capacity(CHECKS.len());
    let mut claims = Claims::default();
    for check in CHECKS {
        match check.runner {
            Runner::Unavailable(reason) => rows.push(not_assessed(check, reason)),
            Runner::Snapshot(evaluate) => {
                let before = rows.len();
                let matching = context.records.iter().filter(|(key, _)| {
                    account.is_none_or(|selected| *selected == key.account)
                        && check.kinds.contains(&key.kind.as_str())
                });
                for item in matching {
                    let (resource, record) = item;
                    let mut disposition = evaluate(context, resource, record);
                    if let Disposition::Finding { savings, .. } = &mut disposition {
                        claims.admit_finding(resource, savings);
                    }
                    rows.push(Assessment {
                        check,
                        item: Some(item),
                        disposition,
                    });
                }
                if rows.len() == before {
                    rows.push(not_assessed(
                        check,
                        "at least one matching resource in the collected inventory",
                    ));
                }
            }
        }
    }
    rows
}

const fn not_assessed(check: &'static Check, reason: &'static str) -> Assessment<'static> {
    Assessment {
        check,
        item: None,
        disposition: Disposition::NotAssessed(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finance::cur_line::BillingPeriod;
    use inventory_core::inventory::{Kind, Region, ResourceId};
    use std::num::NonZeroU64;

    #[test]
    fn counts_one_claim_per_resource_dimension_and_billing_month()
    -> Result<(), Box<dyn std::error::Error>> {
        let resource = ResourceKey {
            account: AccountId::parse("111111111111")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::Volume")?,
            id: ResourceId::parse("vol-test")?,
        };
        let other = ResourceKey {
            region: Region::parse("us-west-2")?,
            ..resource.clone()
        };
        let mut claims = Claims::default();
        let jan = BillingPeriod::parse("2026-01")?;
        let feb = BillingPeriod::parse("2026-02")?;
        let storage = SavingsClaim::for_billing_month("ebs.storage", jan, NonZeroU64::MIN);
        assert!(claims.admit(&resource, &storage));
        assert!(!claims.admit(&resource, &storage));
        assert!(claims.admit(&other, &storage));
        assert!(claims.admit(
            &resource,
            &SavingsClaim::for_billing_month("ebs.storage", feb, NonZeroU64::MIN)
        ));
        assert!(claims.admit(
            &resource,
            &SavingsClaim::for_billing_month("ebs.iops", jan, NonZeroU64::MIN)
        ));
        Ok(())
    }
}
