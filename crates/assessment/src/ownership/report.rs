use super::app::ServiceId;
use super::u02::OwnerId;
use super::u05::{classify, coverage_asset_admitted};
use crate::maps::inherited_ownership::InheritedOwnershipView;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageClass {
    Known,
    Inferred,
    Conflicting,
    Unmapped,
    Unavailable,
    NotAssigned,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub denominator: usize,
    pub known: usize,
    pub inferred: usize,
    pub conflicting: usize,
    pub unmapped: usize,
    pub unavailable: usize,
    pub not_assigned: usize,
}

impl Counts {
    fn add(&mut self, class: CoverageClass) {
        // A slice cannot contain more than usize::MAX elements.
        self.denominator = self.denominator.saturating_add(1);
        let count = match class {
            CoverageClass::Known => &mut self.known,
            CoverageClass::Inferred => &mut self.inferred,
            CoverageClass::Conflicting => &mut self.conflicting,
            CoverageClass::Unmapped => &mut self.unmapped,
            CoverageClass::Unavailable => &mut self.unavailable,
            CoverageClass::NotAssigned => &mut self.not_assigned,
        };
        // Both counts are bounded by the input slice length, so saturation is unreachable.
        *count = count.saturating_add(1);
    }

    pub fn rate(&self, class: CoverageClass) -> Option<Rate> {
        (self.denominator != 0).then_some(Rate {
            numerator: match class {
                CoverageClass::Known => self.known,
                CoverageClass::Inferred => self.inferred,
                CoverageClass::Conflicting => self.conflicting,
                CoverageClass::Unmapped => self.unmapped,
                CoverageClass::Unavailable => self.unavailable,
                CoverageClass::NotAssigned => self.not_assigned,
            },
            denominator: self.denominator,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub numerator: usize,
    pub denominator: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceCoverage {
    pub service: ServiceId,
    pub counts: Counts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamCoverage {
    pub team: OwnerId,
    pub counts: Counts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageReport {
    pub total: Counts,
    pub services: Vec<ServiceCoverage>,
    pub teams: Vec<TeamCoverage>,
}

/// One deployed inventory asset and its already-resolved ownership evidence.
/// `None` means ownership was not observed; it is never treated as unowned.
#[derive(Clone, Copy)]
pub struct CoverageAsset<'a> {
    pub service: &'a ServiceId,
    pub deployed: bool,
    pub eligible: bool,
    pub ownership: Option<&'a InheritedOwnershipView>,
}

/// Deterministic ownership report for deployed, eligible inventory assets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnershipReport {
    coverage: CoverageReport,
}

impl OwnershipReport {
    /// Compute total, service and team coverage from resolved deployed assets.
    /// Group ordering is lexical; non-deployed and ineligible assets are ignored.
    pub fn from_assets(assets: &[CoverageAsset<'_>]) -> Self {
        let mut total = Counts::default();
        let mut services = BTreeMap::<ServiceId, Counts>::new();
        let mut teams = BTreeMap::<OwnerId, Counts>::new();
        for asset in assets
            .iter()
            .filter(|asset| coverage_asset_admitted(asset.eligible, asset.deployed))
        {
            let (class, team) = classify(asset.ownership);
            total.add(class);
            services
                .entry(asset.service.clone())
                .or_default()
                .add(class);
            if let Some(team) = team {
                teams.entry(team).or_default().add(class);
            }
        }
        Self {
            coverage: CoverageReport {
                total,
                services: services
                    .into_iter()
                    .map(|(service, counts)| ServiceCoverage { service, counts })
                    .collect(),
                teams: teams
                    .into_iter()
                    .map(|(team, counts)| TeamCoverage { team, counts })
                    .collect(),
            },
        }
    }

    pub fn coverage(&self) -> &CoverageReport {
        &self.coverage
    }

    /// Stable, offline-friendly tabular output. Empty denominators render N/A.
    pub fn render(&self) -> String {
        let mut output = String::from("ownership-coverage-v1\n");
        render_counts(&mut output, "total", "all", &self.coverage.total);
        for row in &self.coverage.services {
            render_counts(&mut output, "service", row.service.as_str(), &row.counts);
        }
        for row in &self.coverage.teams {
            render_counts(&mut output, "team", row.team.as_str(), &row.counts);
        }
        output
    }

    pub(crate) fn render_with_labels<E>(
        &self,
        mut label: impl FnMut(&str) -> Result<String, E>,
    ) -> Result<String, E> {
        let mut output = String::from("ownership-coverage-v1\n");
        render_counts(&mut output, "total", "all", &self.coverage.total);
        for row in &self.coverage.services {
            let name = label(row.service.as_str())?;
            render_counts(&mut output, "service", &name, &row.counts);
        }
        for row in &self.coverage.teams {
            let name = label(row.team.as_str())?;
            render_counts(&mut output, "team", &name, &row.counts);
        }
        Ok(output)
    }
}

fn render_counts(output: &mut String, group: &str, name: &str, counts: &Counts) {
    output.push_str(&format!(
        "{group}\t{name:?}\tdenominator={}\tknown={}\tinferred={}\tconflicting={}\tunmapped={}\tunavailable={}\tnot_assigned={}\n",
        counts.denominator,
        render_rate(counts.rate(CoverageClass::Known)),
        render_rate(counts.rate(CoverageClass::Inferred)),
        render_rate(counts.rate(CoverageClass::Conflicting)),
        render_rate(counts.rate(CoverageClass::Unmapped)),
        render_rate(counts.rate(CoverageClass::Unavailable)),
        render_rate(counts.rate(CoverageClass::NotAssigned)),
    ));
}

fn render_rate(rate: Option<Rate>) -> String {
    let Some(rate) = rate else {
        return "N/A".to_owned();
    };
    let Ok(numerator) = u128::try_from(rate.numerator) else {
        return "N/A".to_owned();
    };
    let Ok(denominator) = u128::try_from(rate.denominator) else {
        return "N/A".to_owned();
    };
    let Some(hundredths) = numerator
        .checked_mul(10_000)
        .and_then(|scaled| scaled.checked_div(denominator))
    else {
        return "N/A".to_owned();
    };
    format!(
        "{}/{}({}.{:02}%)",
        rate.numerator,
        rate.denominator,
        hundredths / 100,
        hundredths % 100
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::redaction::{RedactionPolicy, RedactionTracker, redact_ownership_label};

    #[test]
    fn shared_labels_are_redacted_before_debug_escaping() -> Result<(), Box<dyn std::error::Error>>
    {
        let sensitive = "team-\"private\"\\path";
        let contacts = [sensitive];
        let service = crate::ownership::app::ServiceId::parse("payments")?;
        let resources = [inventory_core::inventory::ResourceId::parse("payments")?];
        let policy = RedactionPolicy::new(&[], &resources, &contacts);
        let report = OwnershipReport {
            coverage: CoverageReport {
                total: Counts::default(),
                services: vec![ServiceCoverage {
                    service,
                    counts: Counts::default(),
                }],
                teams: vec![TeamCoverage {
                    team: OwnerId::parse(sensitive)?,
                    counts: Counts::default(),
                }],
            },
        };
        let mut tracker = RedactionTracker::new(&policy);
        let rendered =
            report.render_with_labels(|label| redact_ownership_label(label, &mut tracker))?;
        assert!(!rendered.contains("private"));
        assert!(rendered.contains("service\t\"[redacted]\""));
        assert!(rendered.contains("team\t\"[redacted]\""));
        assert!(report.render().contains("service\t\"payments\""));
        assert!(report.render().contains("private"));
        Ok(())
    }

    #[test]
    fn ownership_label_rejects_configured_escape_residue() {
        let policy = RedactionPolicy::new(&[], &[], &["\\"]);
        let mut tracker = RedactionTracker::new(&policy);
        assert!(matches!(
            redact_ownership_label("team-\"private\"", &mut tracker),
            Err(crate::report::redaction::RedactionError::ReportEncoding)
        ));
    }
}
