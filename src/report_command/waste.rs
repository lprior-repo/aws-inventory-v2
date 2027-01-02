use super::decision::{Reason, Refusal, refuse};
use inventory_assessment::{
    evidence::{
        fact::{
            AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference,
            FindingLog, MAX_LOG_ENTRIES, ObservationInput, ReasonCode,
        },
        view::{
            FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
            ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
        },
    },
    waste::registry::{CHECKS, Check, Context, Disposition, Runner, SECTION, SavingsClaim},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Region, ResourceKey, ScopeOutcome},
    record::Record,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const SOURCE: &[u8] = b"inventory-snapshot";

pub(crate) fn context<'a>(
    catalog: &'a RuntimeCatalog<'a>,
    records: &'a [(ResourceKey, Record)],
    scopes: &'a [super::scopes::ScopeRow],
    observed_at_ms: i64,
) -> Context<'a> {
    let mut complete = BTreeMap::new();
    for row in scopes {
        let key = (
            row.service.as_str(),
            row.account.as_str(),
            row.region.as_str(),
            row.operation.as_str(),
        );
        let observed = row.outcome == ScopeOutcome::Complete;
        complete
            .entry(key)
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
struct ResultRow<'a> {
    check: &'static Check,
    resource: Option<&'a ResourceKey>,
    disposition: Disposition,
}

#[derive(Debug, Default)]
struct ScopedLog<'a> {
    log: FindingLog,
    subjects: BTreeMap<(&'static [u8], &'a [u8]), &'a ResourceKey>,
}

struct SnapshotRun<'r, 'a> {
    context: &'r Context<'a>,
    account: Option<&'r AccountId>,
    observed_at_ms: u64,
}

#[derive(Debug)]
pub(crate) struct Waste<'a> {
    rows: Vec<ResultRow<'a>>,
    logs: BTreeMap<(&'a AccountId, &'a Region), ScopedLog<'a>>,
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

impl<'a> Waste<'a> {
    #[cfg(test)]
    pub(crate) const EMPTY: Self = Self {
        rows: Vec::new(),
        logs: BTreeMap::new(),
    };

    pub(crate) fn assess(
        context: &Context<'a>,
        account: Option<&AccountId>,
        observed_at_ms: u64,
    ) -> anyhow::Result<Result<Self, Refusal>> {
        let run = SnapshotRun {
            context,
            account,
            observed_at_ms,
        };
        let mut waste = Self {
            rows: Vec::new(),
            logs: BTreeMap::new(),
        };
        let mut claims = Claims::default();
        for check in CHECKS {
            if let Some(refusal) = waste.assess_check(&run, check, &mut claims)? {
                return Ok(Err(refusal));
            }
        }
        Ok(Ok(waste))
    }

    fn assess_check(
        &mut self,
        run: &SnapshotRun<'_, 'a>,
        check: &'static Check,
        claims: &mut Claims<'a>,
    ) -> anyhow::Result<Option<Refusal>> {
        match check.runner {
            Runner::Unavailable(reason) => {
                self.rows.push(ResultRow {
                    check,
                    resource: None,
                    disposition: Disposition::NotAssessed(reason),
                });
                Ok(None)
            }
            Runner::Snapshot(evaluate) => self.assess_snapshot(run, check, evaluate, claims),
        }
    }

    fn assess_snapshot(
        &mut self,
        run: &SnapshotRun<'_, 'a>,
        check: &'static Check,
        evaluate: for<'b> fn(&Context<'b>, &ResourceKey, &Record) -> Disposition,
        claims: &mut Claims<'a>,
    ) -> anyhow::Result<Option<Refusal>> {
        let context = run.context;
        let account = run.account;
        let before = self.rows.len();
        let matching = context.records.iter().filter(|(key, _)| {
            account.is_none_or(|item_account| *item_account == key.account)
                && check.kinds.contains(&key.kind.as_str())
        });
        for item in matching {
            if let Some(refusal) = self.assess_record(run, check, evaluate, claims, item)? {
                return Ok(Some(refusal));
            }
        }
        if self.rows.len() == before {
            self.rows.push(ResultRow {
                check,
                resource: None,
                disposition: Disposition::NotAssessed(
                    "no matching resource record in the report selection",
                ),
            });
        }
        Ok(None)
    }

    fn assess_record(
        &mut self,
        run: &SnapshotRun<'_, 'a>,
        check: &'static Check,
        evaluate: for<'b> fn(&Context<'b>, &ResourceKey, &Record) -> Disposition,
        claims: &mut Claims<'a>,
        item: &'a (ResourceKey, Record),
    ) -> anyhow::Result<Option<Refusal>> {
        let (resource, record) = item;
        let mut disposition = evaluate(run.context, resource, record);
        if let Disposition::Finding { savings, .. } = &mut disposition {
            claims.admit_finding(resource, savings);
            if let Err(refusal) = self.publish(check, item, run.observed_at_ms, savings.as_ref())? {
                return Ok(Some(refusal));
            }
        }
        self.rows.push(ResultRow {
            check,
            resource: Some(resource),
            disposition,
        });
        Ok(None)
    }

    fn publish(
        &mut self,
        check: &'static Check,
        (resource, record): &'a (ResourceKey, Record),
        observed_at_ms: u64,
        savings: Option<&SavingsClaim>,
    ) -> anyhow::Result<Result<(), Refusal>> {
        let entry = self
            .logs
            .entry((&resource.account, &resource.region))
            .or_default();
        if entry.log.len() >= MAX_LOG_ENTRIES {
            return Ok(Err(refuse(
                Reason::SectionTooLarge,
                format!(
                    "more than {MAX_LOG_ENTRIES} waste findings for account {} in region {}; the report refuses rather than truncate",
                    resource.account.as_str(),
                    resource.region.as_str()
                ),
            )));
        }
        let subject_key = resource.id.as_str().as_bytes();
        let rule_id = check.id.as_bytes();
        anyhow::ensure!(
            entry
                .subjects
                .insert((rule_id, subject_key), resource)
                .is_none(),
            "duplicate waste observation: {} for {}",
            check.id,
            resource.id.as_str()
        );
        let content = record.content_hash(&inventory_core::record::Exclusions::none())?;
        let scope = format!(
            "aws/{}/{}",
            resource.account.as_str(),
            resource.region.as_str()
        );
        entry.log.record_observation(ObservationInput {
            rule_id,
            rule_version: b"1",
            subject_key,
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes(*content.as_bytes()),
            period: savings.map_or(observed_at_ms, |claim| {
                let (year, month) = claim.month();
                (u64::from(year) << 8) | u64::from(month)
            }),
            context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms,
            confidence_permille: 1000,
            amount_basis: savings.map_or(AmountBasis::Uncertain { usd_micros: 0 }, |claim| {
                AmountBasis::Incremental {
                    usd_micros: claim.usd_micros.get(),
                }
            }),
        })?;
        Ok(Ok(()))
    }

    pub(crate) fn add_section(
        &'a self,
        builder: &mut ViewBuilder<'a>,
        observed_at_ms: u64,
    ) -> anyhow::Result<()> {
        let mut bindings = Vec::new();
        for entry in self.logs.values() {
            for finding in entry.log.entries() {
                let resource = entry
                    .subjects
                    .get(&(finding.rule_id(), finding.subject_key()))
                    .ok_or_else(|| anyhow::anyhow!("unbound waste finding"))?;
                bindings.push(FindingResourceBinding::new(finding, resource));
            }
        }
        let findings: Vec<_> = bindings
            .iter()
            .map(FindingResourceBinding::finding)
            .collect();
        let mut resources = BTreeMap::new();
        for row in &self.rows {
            if let Some(resource) = row.resource {
                let observed = !matches!(row.disposition, Disposition::NotAssessed(_));
                resources
                    .entry(resource)
                    .and_modify(|value| *value |= observed)
                    .or_insert(observed);
            }
        }
        let coverage = resources
            .iter()
            .map(|(resource, observed)| {
                ResourceCoverageEvidence::new(resource, Eligibility::Eligible, *observed, SOURCE)
            })
            .collect::<Vec<_>>();
        let links = resources
            .keys()
            .map(|resource| (*resource, SOURCE))
            .collect::<Vec<_>>();
        builder.add_section_with_finding_resources(
            SectionInput {
                id: SECTION,
                status: SectionStatus::Partial,
                findings: &findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: u32::try_from(resources.len())?,
                    observed: u32::try_from(resources.values().filter(|value| **value).count())?,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Unknown,
                scope_outcomes: &[],
                source_links: &links,
                scope_explanations: &[],
                observed_at_ms,
            },
            &bindings,
        )?;
        Ok(())
    }

    pub(crate) fn json(&self) -> Value {
        json!(self.rows.iter().map(|row| {
            let (disposition, reason, age) = row.outcome();
            json!({
                "check_id": row.check.id, "resource_kinds": row.check.kinds,
                "required_evidence": row.check.required_evidence,
                "resource": row.resource.map(|resource| json!({
                    "account": resource.account.as_str(), "region": resource.region.as_str(),
                    "kind": resource.kind.as_str(), "id": resource.id.as_str(),
                })),
                "disposition": disposition, "reason": reason, "age_days": age,
                "savings": row.savings().map(|claim| json!({
                    "dimension": claim.dimension, "billing_month": month_text(claim),
                    "usd_micros": claim.usd_micros.get(),
                })),
            })
        }).collect::<Vec<_>>())
    }

    pub(crate) fn csv_rows(&self) -> impl Iterator<Item = Vec<String>> + '_ {
        self.rows.iter().map(|row| {
            let (disposition, reason, age) = row.outcome();
            let fields = row.resource.map_or([""; 4], |key| {
                [
                    key.account.as_str(),
                    key.region.as_str(),
                    key.kind.as_str(),
                    key.id.as_str(),
                ]
            });
            let mut values = vec![row.check.id.to_owned()];
            values.extend(fields.map(str::to_owned));
            values.extend([
                disposition.to_owned(),
                match reason {
                    Some(reason) => reason.to_owned(),
                    None => String::new(),
                },
                age.map_or_else(String::new, |item_age| item_age.to_string()),
            ]);
            values.extend(row.savings().map_or_else(
                || [String::new(), String::new(), String::new()],
                |claim| {
                    [
                        claim.dimension.to_owned(),
                        month_text(claim),
                        claim.usd_micros.to_string(),
                    ]
                },
            ));
            values
        })
    }

    pub(crate) fn pdf_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.rows.iter().filter_map(|row| {
            let (disposition, reason, age) = row.outcome();
            let resolved_reason = reason?;
            let subject = row.resource.map_or_else(String::new, |key| {
                format!(
                    " {} {} {} {}",
                    key.account.as_str(),
                    key.region.as_str(),
                    key.kind.as_str(),
                    super::render::pdf_value(key.id.as_str())
                )
            });
            let inner_age = age.map_or_else(String::new, |days| format!(" ({days} days)"));
            let savings = row.savings().map_or_else(String::new, |claim| {
                format!(
                    "; {} micro-USD ({}, {})",
                    claim.usd_micros,
                    claim.dimension,
                    month_text(claim)
                )
            });
            Some(format!(
                "{}{subject}: {disposition}: {resolved_reason}{inner_age}{savings}",
                row.check.id
            ))
        })
    }
}

fn month_text(claim: &SavingsClaim) -> String {
    let (year, month) = claim.month();
    format!("{year:04}-{month:02}")
}

impl ResultRow<'_> {
    fn savings(&self) -> Option<&SavingsClaim> {
        match &self.disposition {
            Disposition::Finding { savings, .. } => savings.as_ref(),
            Disposition::NoFinding | Disposition::NotAssessed(_) => None,
        }
    }

    fn outcome(&self) -> (&'static str, Option<&'static str>, Option<i64>) {
        match self.disposition {
            Disposition::Finding {
                reason, age_days, ..
            } => ("Finding", Some(reason), age_days),
            Disposition::NoFinding => ("NoFinding", None, None),
            Disposition::NotAssessed(reason) => ("NotAssessed", Some(reason), None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_assessment::finance::cur_line::BillingPeriod;
    use inventory_core::inventory::{Kind, ResourceId};
    use std::num::NonZeroU64;

    #[test]
    fn newly_registered_checks_report_unavailable_without_findings_or_duplicate_dispatch()
    -> anyhow::Result<()> {
        let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
        let records = [];
        let scopes = [];
        let context = context(&catalog, &records, &scopes, 1);
        let waste = Waste::assess(&context, None, 1)??;
        let rows = waste.json();
        let inner_rows = rows.as_array().expect("waste report rows");

        for id in [
            "ebs.stopped_instance_retention",
            "ebs.unclaimed_kubernetes_disk",
            "ec2.legacy_generation_price_gap",
            "ec2.burstable_credit_premium",
            "ec2.off_hours_nonproduction_runtime",
            "ec2.unmatched_reserved_instance",
            "ml.gpu_inference_headroom",
            "ml.idle_async_endpoint",
        ] {
            let matching: Vec<_> = inner_rows
                .iter()
                .filter(|row| row["check_id"] == id)
                .collect();
            assert_eq!(matching.len(), 1, "one report dispatch for {id}");
            assert_eq!(matching[0]["disposition"], "NotAssessed");
            assert!(
                matching[0]["reason"]
                    .as_str()
                    .is_some_and(|reason| !reason.is_empty())
            );
            assert!(matching[0]["savings"].is_null());
        }
        Ok(())
    }

    #[test]
    fn counts_one_claim_per_resource_dimension_and_billing_month() -> anyhow::Result<()> {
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
