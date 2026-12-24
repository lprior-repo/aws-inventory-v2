#[cfg(inventory_verus)]
use super::{Classification, MlEvidence};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyBoundary {
    pub(crate) year: u16,
    pub(crate) month: u8,
    pub(crate) day: u8,
    pub(crate) hour: u8,
    pub(crate) minute: u8,
    pub(crate) second: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyEvidence {
    pub(crate) deployed_resource_digest: [u8; 32],
    pub(crate) billed_resource_digest: [u8; 32],
    pub(crate) billed_owner_digest: [u8; 32],
    pub(crate) period_year: u16,
    pub(crate) period_month: u8,
    pub(crate) range_start: MonthlyBoundary,
    pub(crate) range_end: MonthlyBoundary,
    pub(crate) usage_rate_usd_micros: i128,
    pub(crate) monthly_spend_usd_micros: i128,
    pub(crate) source_checksum: [u8; 32],
    pub(crate) source_row_number: usize,
    pub(crate) source_row_digest: [u8; 32],
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn notebook_usage_encoding_matches_spec(
    usage_is_timed_storage: bool,
    has_region_prefix: bool,
    prefix_matches_region: bool,
) -> bool {
    usage_is_timed_storage && (!has_region_prefix || prefix_matches_region)
}

pub open spec fn notebook_billing_row_matches_spec(
    usage_line: bool,
    quantity_matches: bool,
    resource_matches: bool,
    service_matches: bool,
    region_matches: bool,
    account_matches: bool,
    usage_matches: bool,
) -> bool {
    usage_line && quantity_matches && resource_matches && service_matches
        && region_matches && account_matches && usage_matches
}

pub open spec fn digests_equal_spec(left: [u8; 32], right: [u8; 32]) -> bool {
    super::digest_equal_spec(left, right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == notebook_usage_encoding_matches_spec(
        usage_is_timed_storage, has_region_prefix, prefix_matches_region,
    ),
))]
pub(crate) fn notebook_usage_encoding_matches(
    usage_is_timed_storage: bool,
    has_region_prefix: bool,
    prefix_matches_region: bool,
) -> bool {
    super::flux_core::notebook_usage_matches(
        usage_is_timed_storage,
        has_region_prefix,
        prefix_matches_region,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == notebook_billing_row_matches_spec(
        usage_line, quantity_matches, resource_matches, service_matches,
        region_matches, account_matches, usage_matches,
    ),
))]
pub(crate) fn notebook_billing_row_matches(
    usage_line: bool,
    quantity_matches: bool,
    resource_matches: bool,
    service_matches: bool,
    region_matches: bool,
    account_matches: bool,
    usage_matches: bool,
) -> bool {
    super::flux_core::notebook_billing_row_matches(
        usage_line,
        quantity_matches,
        resource_matches,
        service_matches,
        region_matches,
        account_matches,
        usage_matches,
    )
}

pub open spec fn digest_is_nonzero_spec(digest: [u8; 32]) -> bool {
    exists|index: int| 0 <= index < 32 && digest[index] != 0
}
pub open spec fn zero_digest_32_spec() -> [u8; 32] {
    [
        0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]
}

impl MonthlyBoundary {
    pub(crate) open spec fn parts(self) -> (u16, u8, u8, u8, u8, u8) {
        (self.year, self.month, self.day, self.hour, self.minute, self.second)
    }

    pub(crate) open spec fn from_parts_spec(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Self {
        Self { year, month, day, hour, minute, second }
    }

    proof fn projections(self)
        ensures
            self.parts() == (self.year, self.month, self.day, self.hour, self.minute, self.second),
    {
    }
    pub(crate) proof fn from_parts_projections(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    )
        ensures
            Self::from_parts_spec(year, month, day, hour, minute, second).parts() == (
                year,
                month,
                day,
                hour,
                minute,
                second,
            ),
    {
    }
}

impl MonthlyEvidence {
    pub(crate) open spec fn parts(self) -> (
        [u8; 32],
        [u8; 32],
        [u8; 32],
        u16,
        u8,
        MonthlyBoundary,
        MonthlyBoundary,
        i128,
        i128,
        [u8; 32],
        usize,
        [u8; 32],
    ) {
        (
            self.deployed_resource_digest,
            self.billed_resource_digest,
            self.billed_owner_digest,
            self.period_year,
            self.period_month,
            self.range_start,
            self.range_end,
            self.usage_rate_usd_micros,
            self.monthly_spend_usd_micros,
            self.source_checksum,
            self.source_row_number,
            self.source_row_digest,
        )
    }

    pub(crate) open spec fn from_parts_spec(
        deployed_resource_digest: [u8; 32],
        billed_resource_digest: [u8; 32],
        billed_owner_digest: [u8; 32],
        period_year: u16,
        period_month: u8,
        range_start: MonthlyBoundary,
        range_end: MonthlyBoundary,
        usage_rate_usd_micros: i128,
        monthly_spend_usd_micros: i128,
        source_checksum: [u8; 32],
        source_row_number: usize,
        source_row_digest: [u8; 32],
    ) -> Self {
        Self {
            deployed_resource_digest,
            billed_resource_digest,
            billed_owner_digest,
            period_year,
            period_month,
            range_start,
            range_end,
            usage_rate_usd_micros,
            monthly_spend_usd_micros,
            source_checksum,
            source_row_number,
            source_row_digest,
        }
    }

    proof fn projections(self)
        ensures
            self.parts() == (
                self.deployed_resource_digest,
                self.billed_resource_digest,
                self.billed_owner_digest,
                self.period_year,
                self.period_month,
                self.range_start,
                self.range_end,
                self.usage_rate_usd_micros,
                self.monthly_spend_usd_micros,
                self.source_checksum,
                self.source_row_number,
                self.source_row_digest,
            ),
    {
    }
    pub(crate) proof fn from_parts_projections(
        deployed_resource_digest: [u8; 32],
        billed_resource_digest: [u8; 32],
        billed_owner_digest: [u8; 32],
        period_year: u16,
        period_month: u8,
        range_start: MonthlyBoundary,
        range_end: MonthlyBoundary,
        usage_rate_usd_micros: i128,
        monthly_spend_usd_micros: i128,
        source_checksum: [u8; 32],
        source_row_number: usize,
        source_row_digest: [u8; 32],
    )
        ensures
            Self::from_parts_spec(
                deployed_resource_digest,
                billed_resource_digest,
                billed_owner_digest,
                period_year,
                period_month,
                range_start,
                range_end,
                usage_rate_usd_micros,
                monthly_spend_usd_micros,
                source_checksum,
                source_row_number,
                source_row_digest,
            ).parts() == (
                deployed_resource_digest,
                billed_resource_digest,
                billed_owner_digest,
                period_year,
                period_month,
                range_start,
                range_end,
                usage_rate_usd_micros,
                monthly_spend_usd_micros,
                source_checksum,
                source_row_number,
                source_row_digest,
            ),
    {
    }
}

pub open spec fn finding_period_matches_spec(finding_period: u64, year: u16, month: u8) -> bool {
    year > 0
        && year <= 9999
        && month > 0
        && month <= 12
        && finding_period == (year as u64) * 100 + month as u64
}

pub(crate) open spec fn monthly_boundary_valid_spec(boundary: MonthlyBoundary) -> bool {
    let parts = boundary.parts();
    parts.0 > 0 && parts.0 <= 9999 && 1 <= parts.1 <= 12 && parts.2 == 1 && parts.3 == 0 && parts.4
        == 0 && parts.5 == 0
}

pub(crate) open spec fn monthly_range_valid_spec(monthly: MonthlyEvidence) -> bool {
    let parts = monthly.parts();
    let start = parts.5.parts();
    let end = parts.6.parts();
    monthly_boundary_valid_spec(parts.5) && monthly_boundary_valid_spec(parts.6) && start.0
        == parts.3 && start.1 == parts.4 && if start.1 < 12 {
        end.0 == start.0 && end.1 == start.1 + 1
    } else {
        start.0 < 9999 && end.0 == start.0 + 1 && end.1 == 1
    }
}

pub open spec fn digest_matches_spec(
    left: [u8; 32],
    right: [u8; 32],
) -> bool {
    digests_equal_spec(left, right)
}

pub(crate) open spec fn candidate_quantity_spec(
    classification: Classification,
    evidence: MlEvidence,
    finding_quantity: i128,
    finding_period: u64,
    monthly: Option<MonthlyEvidence>,
) -> Option<i128> {
    match (classification, monthly) {
        (Classification::Candidate { lookback_spend_usd_micros }, Some(monthly)) => {
            let parts = monthly.parts();
            match (evidence.committed_spend_usd_micros, evidence.deployed_resource_digest) {
                (Some(quantity), Some(digest)) => {
                    if quantity > 0
                        && lookback_spend_usd_micros == quantity
                        && finding_quantity == lookback_spend_usd_micros
                        && parts.3 <= 9999
                        && 1 <= parts.4 <= 12
                        && parts.10 > 0
                        && digests_equal_spec(parts.0, digest)
                        && digest_is_nonzero_spec(parts.1)
                        && digest_is_nonzero_spec(parts.2)
                        && digests_equal_spec(parts.2, digest)
                        && (match evidence.kind {
                            super::MlKind::SageMakerNotebook => {
                                super::option_digest_equal_spec(
                                    evidence.attached_storage_owner_digest,
                                    Some(digest),
                                )
                            }
                            super::MlKind::BedrockProvisionedThroughput => true,
                            super::MlKind::Other => false,
                        })
                        && (match (evidence.kind, evidence.attached_storage_resource_digest) {
                            (super::MlKind::BedrockProvisionedThroughput, _) => {
                                quantity == parts.8 && digests_equal_spec(parts.1, digest)
                            }
                            (super::MlKind::SageMakerNotebook, Some(storage_digest)) => {
                                quantity == parts.8
                                    && digests_equal_spec(parts.1, storage_digest)
                                    && !digests_equal_spec(storage_digest, digest)
                            }
                            _ => false,
                        })
                        && monthly_range_valid_spec(monthly)
                        && parts.7 > 0
                        && parts.8 > 0
                        && parts.10 > 0
                        && digest_is_nonzero_spec(parts.11)
                        && digest_is_nonzero_spec(parts.9)
                        && finding_period_matches_spec(finding_period, parts.3, parts.4) {
                        Some(parts.8)
                    } else {
                        None
                    }
                },
                _ => None,
            }
        },
        _ => None,
    }
}

}
#[cfg(not(inventory_verus))]
use super::{CheckId, Classification, MlEvidence, assess_batch};
#[cfg(not(inventory_verus))]
use crate::evidence::fact::{AmountBasis, EvidenceReference};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::finance::bill::BillFile;
#[cfg(not(inventory_verus))]
use crate::prices::p01::Currency;
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    SavingsRecommendationInput, encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct MlSignal<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub evidence: MlEvidence,
    pub monthly_evidence: Option<MonthlyEvidence>,
    pub source: &'view [u8],
    pub period: u64,
    pub evidence_reference: EvidenceReference,
}

#[cfg(not(inventory_verus))]
fn deployed_kind_matches(check: CheckId, kind: &str) -> bool {
    match check {
        CheckId::UnusedProvisionedBedrockThroughput => {
            kind == "AWS::Bedrock::ProvisionedThroughput"
        }
        CheckId::InactiveNotebook => kind == "AWS::SageMaker::NotebookInstance",
    }
}

#[cfg(not(inventory_verus))]
fn source_service_matches(check: CheckId, service: &str) -> bool {
    match check {
        CheckId::UnusedProvisionedBedrockThroughput => {
            matches!(service, "AmazonBedrock" | "Amazon Bedrock" | "Bedrock")
        }
        CheckId::InactiveNotebook => matches!(service, "Amazon SageMaker" | "AmazonSageMaker"),
    }
}

#[cfg(not(inventory_verus))]
fn has_usage_region_prefix(prefix: &str, region: &str) -> bool {
    matches!(
        (prefix, region),
        ("USE1", "us-east-1")
            | ("USE2", "us-east-2")
            | ("USW1", "us-west-1")
            | ("USW2", "us-west-2")
            | ("AFS1", "af-south-1")
            | ("APE1", "ap-east-1")
            | ("APE2", "ap-east-2")
            | ("APN1", "ap-northeast-1")
            | ("APN2", "ap-northeast-2")
            | ("APN3", "ap-northeast-3")
            | ("APS1", "ap-southeast-1")
            | ("APS2", "ap-southeast-2")
            | ("APS3", "ap-south-1")
            | ("APS4", "ap-southeast-3")
            | ("APS5", "ap-south-2")
            | ("APS6", "ap-southeast-4")
            | ("APS7", "ap-southeast-5")
            | ("APS8", "ap-southeast-6")
            | ("APS9", "ap-southeast-7")
            | ("CAN1", "ca-central-1")
            | ("CAN2", "ca-west-1")
            | ("CNN1", "cn-north-1")
            | ("CNN2", "cn-northwest-1")
            | ("EUC1", "eu-central-1")
            | ("EUC2", "eu-central-2")
            | ("EUN1", "eu-north-1")
            | ("EUS1", "eu-south-1")
            | ("EUS2", "eu-south-2")
            | ("EUW1", "eu-west-1")
            | ("EUW2", "eu-west-2")
            | ("EUW3", "eu-west-3")
            | ("ILC1", "il-central-1")
            | ("MEC1", "me-central-1")
            | ("MES1", "me-south-1")
            | ("MXC1", "mx-central-1")
            | ("SAE1", "sa-east-1")
            | ("UGW1", "us-gov-west-1")
            | ("UGE1", "us-gov-east-1")
    )
}

#[cfg(not(inventory_verus))]
fn is_region_code(prefix: &str) -> bool {
    let bytes = prefix.as_bytes();
    bytes.len() == 4
        && bytes
            .get(..3)
            .is_some_and(|prefix| prefix.iter().all(u8::is_ascii_uppercase))
        && bytes.get(3).is_some_and(u8::is_ascii_digit)
}

#[cfg(not(inventory_verus))]
fn notebook_usage_encoding_matches(
    usage_is_timed_storage: bool,
    has_region_prefix: bool,
    prefix_matches_region: bool,
) -> bool {
    super::flux_core::notebook_usage_matches(
        usage_is_timed_storage,
        has_region_prefix,
        prefix_matches_region,
    )
}

#[cfg(not(inventory_verus))]
fn notebook_billing_row_matches(
    usage_line: bool,
    quantity_matches: bool,
    resource_matches: bool,
    service_matches: bool,
    region_matches: bool,
    account_matches: bool,
    usage_matches: bool,
) -> bool {
    super::flux_core::notebook_billing_row_matches(
        usage_line,
        quantity_matches,
        resource_matches,
        service_matches,
        region_matches,
        account_matches,
        usage_matches,
    )
}

#[cfg(not(inventory_verus))]
fn source_usage_matches(check: CheckId, usage: &str, region: &str) -> bool {
    let (usage, has_region_prefix, prefix_matches_region) = match usage.split_once('-') {
        Some((prefix, suffix)) if has_usage_region_prefix(prefix, region) => (suffix, true, true),
        Some((prefix, _)) if is_region_code(prefix) => ("", true, false),
        _ => (usage, false, false),
    };
    match check {
        CheckId::UnusedProvisionedBedrockThroughput => usage == "ProvisionedModelUnits",
        CheckId::InactiveNotebook => notebook_usage_encoding_matches(
            usage == "TimedStorage-ByteHrs",
            has_region_prefix,
            prefix_matches_region,
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == digests_equal_spec(left, right),
))]
fn digests_equal(left: [u8; 32], right: [u8; 32]) -> bool {
    super::digest_equal(left, right)
}

#[cfg(inventory_verus)]
use vstd::prelude::{proof, verus_exec_expr};

#[cfg(inventory_verus)]
macro_rules! consumer_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        verus_exec_expr! {
            while $($condition)*
                invariant $($invariant)*
                decreases $($decreases)*
            { $($body)* }
        }
    };
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == digest_is_nonzero_spec(digest),
))]
#[cfg(not(inventory_verus))]
fn digest_is_nonzero(digest: [u8; 32]) -> bool {
    digest.iter().any(|byte| *byte != 0)
}

#[cfg(inventory_verus)]
#[verus_verify]
#[verus_spec(result => ensures result == digest_is_nonzero_spec(digest),)]
fn digest_is_nonzero(digest: [u8; 32]) -> bool {
    let mut index = 0usize;
    consumer_loop!((index < 32), [
        index <= 32,
        forall|i: int| 0 <= i < index ==> digest[i] == 0,
    ], [32 - index], {
        if digest[index] != 0 {
            proof! {
                assert(0 <= index < 32);
                assert(exists|i: int| 0 <= i < 32 && digest[i] != 0);
            }
            return true;
        }
        index += 1;
    });
    proof! {
        assert(!exists|i: int| 0 <= i < 32 && digest[i] != 0);
    }
    false
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == finding_period_matches_spec(finding_period, year, month),
))]
fn finding_period_matches(finding_period: u64, year: u16, month: u8) -> bool {
    if year == 0 || year > 9999 || month == 0 || month > 12 {
        return false;
    }
    let period_year = finding_period / 100;
    let period_month = finding_period % 100;
    period_year == u64::from(year) && period_month == u64::from(month)
}

#[cfg(not(inventory_verus))]
fn source_row_digest(
    file: &BillFile<'_, '_>,
    line: &crate::finance::cur2_adapter::Cur2Line<'_>,
) -> Result<[u8; 32], SavingsProjectionError> {
    let normalized = line.normalized();
    let mut hasher = Sha256::new();
    hasher.update(b"inventory-assessment-wml02-cur-row-v1");
    hasher.update(file.content_checksum());
    hasher.update(line.row_number().to_le_bytes());
    for field in [
        Some(line.line_item_type()),
        line.reservation_arn(),
        Some(line.usage_interval().start()),
        Some(line.usage_interval().end()),
        Some(normalized.payer_account()),
        normalized.usage_account(),
        Some(normalized.region()),
        Some(normalized.service()),
        Some(normalized.usage()),
        Some(normalized.period()),
        line.resource_id(),
    ] {
        match field {
            Some(value) => {
                hasher.update([1]);
                hasher.update(
                    u64::try_from(value.len())
                        .map_err(|_| SavingsProjectionError::EvidenceBindingMismatch)?
                        .to_le_bytes(),
                );
                hasher.update(value.as_bytes());
            }
            None => hasher.update([0]),
        }
    }
    hasher.update(line.usage_amount().scaled_units().to_le_bytes());
    hasher.update(line.amount().scaled_units().to_le_bytes());
    Ok(hasher.finalize().into())
}

#[cfg(not(inventory_verus))]
fn next_month(year: u16, month: u8) -> Option<(u16, u8)> {
    if month == 12 {
        year.checked_add(1)
            .filter(|year| *year <= 9999)
            .map(|year| (year, 1))
    } else if (1..=11).contains(&month) {
        month.checked_add(1).map(|month| (year, month))
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == monthly_boundary_valid_spec(boundary),
))]
fn boundary_valid(boundary: MonthlyBoundary) -> bool {
    boundary.year > 0
        && boundary.year <= 9999
        && (1..=12).contains(&boundary.month)
        && boundary.day == 1
        && boundary.hour == 0
        && boundary.minute == 0
        && boundary.second == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == monthly_range_valid_spec(monthly),
))]
fn monthly_range_valid(monthly: MonthlyEvidence) -> bool {
    if !boundary_valid(monthly.range_start)
        || !boundary_valid(monthly.range_end)
        || monthly.range_start.year != monthly.period_year
        || monthly.range_start.month != monthly.period_month
    {
        return false;
    }
    if monthly.range_start.month < 12 {
        monthly.range_end.year == monthly.range_start.year
            && monthly.range_start.month.checked_add(1) == Some(monthly.range_end.month)
    } else {
        monthly.range_start.year < 9999
            && monthly.range_start.year.checked_add(1) == Some(monthly.range_end.year)
            && monthly.range_end.month == 1
    }
}

#[cfg(not(inventory_verus))]
impl MonthlyEvidence {
    pub fn from_bill_line(
        file: &BillFile<'_, '_>,
        row_index: usize,
        check: CheckId,
        finding: FindingView<'_>,
    ) -> Result<Self, SavingsProjectionError> {
        if check == CheckId::InactiveNotebook {
            return Err(SavingsProjectionError::EvidenceBindingMismatch);
        }
        let resource_digest = *finding.resource().digest().as_bytes();
        Self::from_bill_line_for_resource(
            file,
            row_index,
            check,
            finding,
            finding.resource().id.as_str(),
            resource_digest,
            resource_digest,
        )
    }

    fn from_bill_line_for_resource(
        file: &BillFile<'_, '_>,
        row_index: usize,
        check: CheckId,
        finding: FindingView<'_>,
        billed_resource_id: &str,
        billed_resource_digest: [u8; 32],
        billed_owner_digest: [u8; 32],
    ) -> Result<Self, SavingsProjectionError> {
        let line = file
            .lines()
            .get(row_index)
            .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
        if line.row_number() == 0 || !file.source_row_numbers().contains(&line.row_number()) {
            return Err(SavingsProjectionError::EvidenceBindingMismatch);
        }
        let normalized = line.normalized();
        let usage_account = normalized
            .usage_account()
            .unwrap_or_else(|| normalized.payer_account());
        let subject = finding.resource().id.as_str();
        let row_digest = source_row_digest(file, line)?;
        if finding.finding().subject_key() != subject.as_bytes()
            || line.resource_id() != Some(billed_resource_id)
            || normalized.region() != finding.resource().region.as_str()
            || usage_account != finding.resource().account.as_str()
            || !deployed_kind_matches(check, finding.resource().kind.as_str())
            || !source_service_matches(check, normalized.service())
            || !source_usage_matches(check, normalized.usage(), normalized.region())
        {
            return Err(SavingsProjectionError::EvidenceBindingMismatch);
        }
        if line.line_item_type() != "Usage" {
            return Err(SavingsProjectionError::MonthlyQuantityNotEstablished);
        }
        let period = normalized.billing_period();
        if !finding_period_matches(finding.finding().period(), period.year, period.month) {
            return Err(SavingsProjectionError::EvidenceBindingMismatch);
        }
        let (end_year, end_month) = next_month(period.year, period.month)
            .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
        let expected_start = format!("{}-01T00:00:00Z", period.raw);
        let expected_end = format!("{end_year:04}-{end_month:02}-01T00:00:00Z");
        if line.usage_interval().start() != expected_start.as_str()
            || line.usage_interval().end() != expected_end.as_str()
        {
            return Err(SavingsProjectionError::MonthlyQuantityNotEstablished);
        }
        let amount = line.amount();
        let scaled_amount = amount.scaled_units();
        let scaled_usage = line.usage_amount().scaled_units();
        if amount.currency() != Currency::USD
            || scaled_amount <= 0
            || scaled_usage <= 0
            || scaled_amount % 10_000 != 0
        {
            return Err(SavingsProjectionError::MonthlyQuantityNotEstablished);
        }
        let monthly_spend_usd_micros = super::flux_core::monthly_spend_usd_micros(scaled_amount)
            .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
        let usage_rate_usd_micros =
            super::flux_core::usage_rate_usd_micros(scaled_amount, scaled_usage)
                .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
        if monthly_spend_usd_micros <= 0 {
            return Err(SavingsProjectionError::MonthlyQuantityNotEstablished);
        }
        Ok(Self {
            deployed_resource_digest: *finding.resource().digest().as_bytes(),
            billed_resource_digest,
            billed_owner_digest,
            period_year: period.year,
            period_month: period.month,
            range_start: MonthlyBoundary {
                year: period.year,
                month: period.month,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
            range_end: MonthlyBoundary {
                year: end_year,
                month: end_month,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
            usage_rate_usd_micros,
            monthly_spend_usd_micros,
            source_checksum: file.content_checksum(),
            source_row_number: line.row_number(),
            source_row_digest: row_digest,
        })
    }

    pub fn from_notebook_storage_bill_line(
        file: &BillFile<'_, '_>,
        row_index: usize,
        finding: FindingView<'_>,
        notebook: &ResourceKey,
        storage: &ResourceKey,
        evidence: super::MlEvidence,
    ) -> Result<Self, SavingsProjectionError> {
        let notebook_digest = *notebook.digest().as_bytes();
        let storage_digest = *storage.digest().as_bytes();
        if evidence.kind != super::MlKind::SageMakerNotebook
            || evidence.notebook_stopped != Some(true)
            || evidence.deployed_resource_digest != Some(notebook_digest)
            || evidence.attached_storage_resource_digest != Some(storage_digest)
            || storage_digest == notebook_digest
            || evidence.attached_storage_owner_digest != Some(notebook_digest)
            || evidence
                .attached_storage_byte_hours
                .is_none_or(|hours| hours <= 0)
            || notebook.kind.as_str() != "AWS::SageMaker::NotebookInstance"
            || storage.kind.as_str() != "AWS::EC2::Volume"
            || notebook.account != storage.account
            || notebook.region != storage.region
            || notebook.digest().as_bytes() != finding.resource().digest().as_bytes()
        {
            return Err(SavingsProjectionError::EvidenceBindingMismatch);
        }
        let line = file
            .lines()
            .get(row_index)
            .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
        let normalized = line.normalized();
        let expected_byte_hours = evidence
            .attached_storage_byte_hours
            .and_then(|hours| hours.checked_mul(10_000_000_000));
        let billing_row_matches = notebook_billing_row_matches(
            line.line_item_type() == "Usage",
            expected_byte_hours == Some(line.usage_amount().scaled_units()),
            line.resource_id() == Some(storage.id.as_str()),
            matches!(normalized.service(), "Amazon SageMaker" | "AmazonSageMaker"),
            normalized.region() == storage.region.as_str(),
            normalized
                .usage_account()
                .unwrap_or_else(|| normalized.payer_account())
                == storage.account.as_str(),
            source_usage_matches(
                CheckId::InactiveNotebook,
                normalized.usage(),
                storage.region.as_str(),
            ),
        );
        if !billing_row_matches {
            return Err(SavingsProjectionError::EvidenceBindingMismatch);
        }
        Self::from_bill_line_for_resource(
            file,
            row_index,
            CheckId::InactiveNotebook,
            finding,
            storage.id.as_str(),
            *storage.digest().as_bytes(),
            *notebook.digest().as_bytes(),
        )
    }

    pub const fn monthly_spend_usd_micros(self) -> i128 {
        self.monthly_spend_usd_micros
    }

    pub const fn usage_rate_usd_micros(self) -> i128 {
        self.usage_rate_usd_micros
    }

    pub const fn source_checksum(self) -> [u8; 32] {
        self.source_checksum
    }
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(Classification),
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected ML check")]
    FindingRuleMismatch,
    #[error("signal subject, source, period or evidence reference does not match its finding")]
    EvidenceBindingMismatch,
    #[error("candidate quantity does not match the immutable gross finding amount")]
    QuantityMismatch,
    #[error("source-bound monthly quantity is not independently established")]
    MonthlyQuantityNotEstablished,
    #[error("duplicate ML savings binding in batch")]
    DuplicateBinding,
    #[error("classifier returned an unexpected batch shape")]
    AssessmentBindingMismatch,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error("unable to allocate savings projection")]
    Allocation,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == candidate_quantity_spec(classification, evidence, finding_quantity, finding_period, monthly),
))]
pub(crate) fn candidate_quantity(
    classification: Classification,
    evidence: MlEvidence,
    finding_quantity: i128,
    finding_period: u64,
    monthly: Option<MonthlyEvidence>,
) -> Option<i128> {
    let result = match (classification, monthly) {
        (
            Classification::Candidate {
                lookback_spend_usd_micros,
            },
            Some(monthly),
        ) => {
            match (
                evidence.committed_spend_usd_micros,
                evidence.deployed_resource_digest,
            ) {
                (Some(quantity), Some(digest)) => {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(MonthlyEvidence::parts);
                        reveal(MonthlyBoundary::parts);
                        monthly.projections();
                        monthly.range_start.projections();
                        monthly.range_end.projections();
                    }
                    let range_valid = monthly_range_valid(monthly);
                    let period_valid = finding_period_matches(
                        finding_period,
                        monthly.period_year,
                        monthly.period_month,
                    );
                    if quantity > 0
                        && lookback_spend_usd_micros == quantity
                        && finding_quantity == lookback_spend_usd_micros
                        && digests_equal(monthly.deployed_resource_digest, digest)
                        && digest_is_nonzero(monthly.billed_resource_digest)
                        && digest_is_nonzero(monthly.billed_owner_digest)
                        && digests_equal(monthly.billed_owner_digest, digest)
                        && match evidence.kind {
                            super::MlKind::BedrockProvisionedThroughput => {
                                quantity == monthly.monthly_spend_usd_micros
                                    && digests_equal(monthly.billed_resource_digest, digest)
                            }
                            super::MlKind::SageMakerNotebook => {
                                quantity == monthly.monthly_spend_usd_micros
                                    && super::option_digest_equal(
                                        evidence.attached_storage_owner_digest,
                                        Some(digest),
                                    )
                                    && match evidence.attached_storage_resource_digest {
                                        Some(storage_digest) => {
                                            digests_equal(
                                                monthly.billed_resource_digest,
                                                storage_digest,
                                            ) && !digests_equal(storage_digest, digest)
                                        }
                                        None => false,
                                    }
                            }
                            super::MlKind::Other => false,
                        }
                        && range_valid
                        && monthly.usage_rate_usd_micros > 0
                        && monthly.monthly_spend_usd_micros > 0
                        && monthly.source_row_number > 0
                        && digest_is_nonzero(monthly.source_row_digest)
                        && digest_is_nonzero(monthly.source_checksum)
                        && period_valid
                    {
                        Some(monthly.monthly_spend_usd_micros)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        _ => None,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(MonthlyEvidence::from_parts_spec);
        reveal(MonthlyBoundary::from_parts_spec);
        reveal(candidate_quantity_spec);
        reveal(monthly_range_valid_spec);
        reveal(monthly_boundary_valid_spec);
        reveal(finding_period_matches_spec);
        reveal(MonthlyEvidence::parts);
        reveal(MonthlyBoundary::parts);
        reveal(digests_equal_spec);
        reveal(digest_is_nonzero_spec);
        reveal(zero_digest_32_spec);
        assert(result == candidate_quantity_spec(
            classification,
            evidence,
            finding_quantity,
            finding_period,
            monthly,
        ));
    }
    result
}

#[cfg(not(inventory_verus))]
fn current_finding_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

#[cfg(not(inventory_verus))]
fn validate_finding(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    signal: &MlSignal<'_>,
) -> Result<u32, SavingsProjectionError> {
    let finding = signal.finding;
    let ordinal =
        current_finding_ordinal(view, finding).ok_or(SavingsProjectionError::NotCurrentFinding)?;
    if is_historical(view, &finding) {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    if finding.finding().rule_id() != signal.check.finding_rule_id() {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    if !deployed_kind_matches(signal.check, finding.resource().kind.as_str()) {
        return Err(SavingsProjectionError::EvidenceBindingMismatch);
    }
    let selected = finding.finding().selected_provenance();
    if finding.resource().id.as_str().as_bytes() != finding.finding().subject_key()
        || signal.evidence.deployed_resource_digest != Some(*finding.resource().digest().as_bytes())
        || signal.source != finding.finding().evidence_source()
        || signal.period != finding.finding().period()
        || signal.evidence_reference != selected.evidence_reference()
    {
        return Err(SavingsProjectionError::EvidenceBindingMismatch);
    }
    let section = view
        .sections()
        .iter()
        .find(|section| section.findings().contains(&finding))
        .ok_or(SavingsProjectionError::NotCurrentFinding)?;
    if !source_link_matches(section, &finding, signal.source)
        || !safe_report.finding_matches(
            ordinal,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        )
    {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    Ok(ordinal)
}

#[cfg(not(inventory_verus))]
fn project_one(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    signal: MlSignal<'_>,
) -> Result<String, SavingsProjectionError> {
    validate_finding(view, safe_report, &signal)?;
    let rows = [(signal.check, signal.evidence)];
    let assessment = assess_batch(&rows);
    let [(check, classification)] = assessment.items() else {
        return Err(SavingsProjectionError::AssessmentBindingMismatch);
    };
    if *check != signal.check {
        return Err(SavingsProjectionError::AssessmentBindingMismatch);
    }
    let Classification::Candidate { .. } = classification else {
        return Err(SavingsProjectionError::NotPriced(*classification));
    };
    let monthly = signal
        .monthly_evidence
        .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
    let finding_quantity = match signal.finding.amount_basis() {
        AmountBasis::Gross { usd_micros } => i128::from(usd_micros),
        _ => return Err(SavingsProjectionError::QuantityMismatch),
    };
    if candidate_quantity(
        *classification,
        signal.evidence,
        finding_quantity,
        signal.finding.finding().period(),
        Some(monthly),
    )
    .is_none()
    {
        return Err(SavingsProjectionError::QuantityMismatch);
    }
    let recommendation =
        SavingsRecommendationInput::new(signal.finding, None, "USD", BillingPeriod::Monthly)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(SavingsProjectionError::Projection)
}

#[cfg(not(inventory_verus))]
pub fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    signals: &[MlSignal<'_>],
) -> Result<String, SavingsProjectionError> {
    if signals.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut seen: Vec<[u8; 32]> = Vec::new();
    seen.try_reserve_exact(signals.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for signal in signals {
        if let Some(digest) = signal.evidence.deployed_resource_digest {
            if seen.contains(&digest) {
                return Err(SavingsProjectionError::DuplicateBinding);
            }
            seen.push(digest);
        }
    }
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for signal in signals {
        let document = project_one(view, safe_report, *signal)?;
        let body = document
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let next_len = csv
            .len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        let additional = next_len
            .checked_sub(csv.len())
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(additional)
            .map_err(|_| SavingsProjectionError::Allocation)?;
        csv.push_str(body);
    }
    Ok(csv)
}

#[cfg(not(inventory_verus))]
pub fn project_savings_row(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    signal: MlSignal<'_>,
) -> Result<String, SavingsProjectionError> {
    project_one(view, safe_report, signal)
}
