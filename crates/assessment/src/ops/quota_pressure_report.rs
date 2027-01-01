use super::o26::{
    Confidence, QuotaPressureInput, QuotaRankingError, RankedQuota, compare_pressure,
    rank_quota_pressure,
};

pub type QuotaPressureReportInput<'a> = QuotaPressureInput<'a>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaPressureReport<'a> {
    rows: Vec<RankedQuota<'a>>,
}

impl<'a> QuotaPressureReport<'a> {
    #[must_use]
    pub fn rows(&self) -> &[RankedQuota<'a>] {
        &self.rows
    }

    #[must_use]
    pub fn highest_pressure(&self) -> Option<&RankedQuota<'a>> {
        let first_quota = self.rows.first()?.quota()?;
        if self.rows.iter().any(|row| {
            row.confidence() != Confidence::Verified
                || row.quota().is_none_or(|quota| {
                    quota.region != first_quota.region
                        || quota.code != first_quota.code
                        || quota.unit != first_quota.unit
                })
        }) {
            return None;
        }
        self.rows
            .iter()
            .max_by(|left, right| compare_pressure(left, right))
    }
}

pub fn build_quota_pressure_report<'a>(
    inputs: &[QuotaPressureReportInput<'a>],
) -> Result<QuotaPressureReport<'a>, QuotaPressureReportError> {
    let rows = rank_quota_pressure(inputs)?;
    Ok(QuotaPressureReport { rows })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QuotaPressureReportError {
    #[error(transparent)]
    Ranking(#[from] QuotaRankingError),
}
