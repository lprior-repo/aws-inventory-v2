use super::app::ServiceId;
use super::u02::OwnerId;
use super::u05::{classify, coverage_asset_admitted};
use crate::maps::inherited_ownership::InheritedOwnershipView;
use std::collections::BTreeMap;
use std::fmt::Write as _;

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
        self.denominator = self
            .denominator
            .checked_add(1)
            .expect("asset slice length bounds the denominator");
        let count = match class {
            CoverageClass::Known => &mut self.known,
            CoverageClass::Inferred => &mut self.inferred,
            CoverageClass::Conflicting => &mut self.conflicting,
            CoverageClass::Unmapped => &mut self.unmapped,
            CoverageClass::Unavailable => &mut self.unavailable,
            CoverageClass::NotAssigned => &mut self.not_assigned,
        };
        *count = count
            .checked_add(1)
            .expect("class count is bounded by the denominator");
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
}

fn render_counts(output: &mut String, group: &str, name: &str, counts: &Counts) {
    writeln!(
        output,
        "{group}\t{name:?}\tdenominator={}\tknown={}\tinferred={}\tconflicting={}\tunmapped={}\tunavailable={}\tnot_assigned={}",
        counts.denominator,
        render_rate(counts.rate(CoverageClass::Known)),
        render_rate(counts.rate(CoverageClass::Inferred)),
        render_rate(counts.rate(CoverageClass::Conflicting)),
        render_rate(counts.rate(CoverageClass::Unmapped)),
        render_rate(counts.rate(CoverageClass::Unavailable)),
        render_rate(counts.rate(CoverageClass::NotAssigned)),
    )
    .expect("writing to a String is infallible");
}

fn render_rate(rate: Option<Rate>) -> String {
    let Some(rate) = rate else {
        return "N/A".to_owned();
    };
    let numerator = u128::try_from(rate.numerator).expect("usize fits in u128");
    let denominator = u128::try_from(rate.denominator).expect("usize fits in u128");
    let hundredths = numerator
        .checked_mul(10_000)
        .and_then(|scaled| scaled.checked_div(denominator))
        .expect("non-empty coverage rate is representable");
    format!(
        "{}/{}({}.{:02}%)",
        rate.numerator,
        rate.denominator,
        hundredths / 100,
        hundredths % 100
    )
}
