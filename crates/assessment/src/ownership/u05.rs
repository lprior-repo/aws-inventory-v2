use super::app::ServiceId;
use super::owner::{OperationalOwner, OperationalOwnerStatus};
use super::u02::OwnerId;

mod decision;
use super::u03::CandidateOrigin;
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
        self.denominator = self.denominator.saturating_add(1);
        let count = match class {
            CoverageClass::Known => &mut self.known,
            CoverageClass::Inferred => &mut self.inferred,
            CoverageClass::Conflicting => &mut self.conflicting,
            CoverageClass::Unmapped => &mut self.unmapped,
            CoverageClass::Unavailable => &mut self.unavailable,
            CoverageClass::NotAssigned => &mut self.not_assigned,
        };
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
        });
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

/// One inventory asset and its already-resolved ownership evidence. `None`
/// means ownership was not observed; it is never treated as unowned.
#[derive(Clone, Copy)]
pub struct CoverageAsset<'a> {
    pub service: &'a ServiceId,
    pub deployed: bool,
    pub eligible: bool,
    pub ownership: Option<&'a InheritedOwnershipView>,
}

impl CoverageReport {
    /// Pure projection over deployed, eligible inventory assets. Group ordering
    /// is lexical, independent of input order; non-eligible assets are ignored.
    pub fn compute(assets: &[CoverageAsset<'_>]) -> Self {
        let mut total = Counts::default();
        let mut services = BTreeMap::<ServiceId, Counts>::new();
        let mut teams = BTreeMap::<OwnerId, Counts>::new();
        for asset in assets
            .iter()
            .filter(|asset| decision::coverage_denominator_admitted(asset.eligible, asset.deployed))
        {
            let (class, team) = classify(asset.ownership);
            total.add(class);
            services.entry(asset.service.clone()).or_default().add(class);
            if let Some(team) = team {
                teams.entry(team).or_default().add(class);
            }
        }
        Self {
            total,
            services: services.into_iter().map(|(service, counts)| ServiceCoverage { service, counts }).collect(),
            teams: teams.into_iter().map(|(team, counts)| TeamCoverage { team, counts }).collect(),
        }
    }

    /// Stable, offline-friendly tabular rendering. Empty denominators render N/A.
    pub fn render(&self) -> String {
        let mut output = String::from("ownership-coverage-v1\n");
        render_counts(&mut output, "total", "all", &self.total);
        for row in &self.services {
            render_counts(&mut output, "service", row.service.as_str(), &row.counts);
        }
        for row in &self.teams {
            render_counts(&mut output, "team", row.team.as_str(), &row.counts);
        }
        output
    }
}

fn classify(view: Option<&InheritedOwnershipView>) -> (CoverageClass, Option<OwnerId>) {
    let Some(view) = view else {
        return (CoverageClass::Unavailable, None);
    };
    let owner = OperationalOwner::new(view.outcome());
    match owner.status() {
        OperationalOwnerStatus::Assigned => {
            let Some(selected) = owner.selected() else {
                return (CoverageClass::Unavailable, None);
            };
            let direct = selected.origin() == CandidateOrigin::Direct;
            let code = decision::coverage_class_code(decision::OPERATIONAL_ASSIGNED, direct);
            if decision::coverage_team_group_admitted(code) {
                (class_from_code(code), Some(selected.owner().to_owned()))
            } else {
                (CoverageClass::Unavailable, None)
            }
        }
        OperationalOwnerStatus::Unowned => (class_from_code(decision::coverage_class_code(decision::OPERATIONAL_UNOWNED, false)), None),
        OperationalOwnerStatus::Conflicting => (class_from_code(decision::coverage_class_code(decision::OPERATIONAL_CONFLICTING, false)), None),
        OperationalOwnerStatus::NotAssigned => (class_from_code(decision::coverage_class_code(decision::OPERATIONAL_NOT_ASSIGNED, false)), None),
        OperationalOwnerStatus::Unknown => (class_from_code(decision::coverage_class_code(decision::OPERATIONAL_UNKNOWN, false)), None),
    }
}

fn class_from_code(code: u8) -> CoverageClass {
    match code {
        decision::COVERAGE_KNOWN => CoverageClass::Known,
        decision::COVERAGE_INFERRED => CoverageClass::Inferred,
        decision::COVERAGE_CONFLICTING => CoverageClass::Conflicting,
        decision::COVERAGE_UNMAPPED => CoverageClass::Unmapped,
        decision::COVERAGE_UNAVAILABLE => CoverageClass::Unavailable,
        decision::COVERAGE_NOT_ASSIGNED => CoverageClass::NotAssigned,
        _ => CoverageClass::Unavailable,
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
    let Some(rate) = rate else { return "N/A".to_owned() };
    // Integer percentage to two decimal places, without floating-point drift.
    let numerator = u128::from(rate.numerator);
    let denominator = u128::from(rate.denominator);
    let hundredths = numerator
        .checked_mul(10_000)
        .and_then(|scaled| scaled.checked_div(denominator))
        .expect("non-empty coverage rate is representable");
    let hundredths = usize::try_from(hundredths).expect("percentage fits in usize");
    format!("{}/{}({}.{:02}%)", rate.numerator, rate.denominator, hundredths / 100, hundredths % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_denominator_is_n_a_and_rates_use_eligible_asset_count() {
        let empty = CoverageReport::compute(&[]);
        assert_eq!(empty.total.rate(CoverageClass::Known), None);
        assert!(empty.render().contains("denominator=0\tknown=N/A"));
    }
}
