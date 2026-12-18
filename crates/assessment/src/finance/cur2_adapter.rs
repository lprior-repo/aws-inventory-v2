use crate::finance::cur_line::{CurField, CurLine, CurParseError};
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

mod decision;
mod pipeline;
#[cfg(kani)]
mod proofs;

#[cfg(any(test, kani))]
use decision::valid;
pub use decision::{
    Cur2ExportRow, FieldState, MAX_CUR2_AMOUNT_BYTES, MAX_CUR2_IDENTITY_BYTES,
    MAX_CUR2_INTERVAL_BYTES, RequiredField,
};
use reservation::ReservationArn;

pub const MAX_CUR2_ROWS: usize = 100_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageInterval<'a> {
    start: &'a str,
    end: &'a str,
}

impl<'a> UsageInterval<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.start,))]
    pub const fn start(self) -> &'a str {
        self.start
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.end,))]
    pub const fn end(self) -> &'a str {
        self.end
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2Line<'a> {
    row_number: usize,
    line_item_type: &'a str,
    reservation_arn: Option<ReservationArn<'a>>,
    interval: UsageInterval<'a>,
    usage_amount: DecimalScaled,
    normalized: CurLine<'a>,
}

impl<'a> Cur2Line<'a> {
    pub const fn row_number(self) -> usize {
        self.row_number
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(kind => ensures kind == self.line_item_type,))]
    pub const fn line_item_type(self) -> &'a str {
        self.line_item_type
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(arn => ensures arn.is_some() == self.reservation_arn.is_some(),))]
    pub const fn reservation_arn(&self) -> Option<&'a str> {
        match self.reservation_arn {
            Some(arn) => Some(arn.as_str()),
            None => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(interval => ensures interval == self.interval,))]
    pub const fn usage_interval(self) -> UsageInterval<'a> {
        self.interval
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(amount => ensures amount == self.usage_amount,))]
    pub const fn usage_amount(self) -> DecimalScaled {
        self.usage_amount
    }

    pub const fn normalized(&self) -> &CurLine<'a> {
        &self.normalized
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(id => ensures id == self.resource_projection(),))]
    pub const fn resource_id(&self) -> Option<&'a str> {
        self.normalized.resource_id()
    }

    pub const fn amount(self) -> Money {
        self.normalized.amount()
    }

    pub const fn currency(self) -> Currency {
        self.normalized.amount().currency()
    }
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> Cur2Line<'a> {
        pub closed spec fn resource_projection(&self) -> Option<&'a str> {
            self.normalized.resource_projection()
        }

        proof fn resource_projection_matches(&self)
            ensures self.resource_projection() == self.normalized.resource_projection(),
        {
            assert(self.resource_projection() == self.normalized.resource_projection());
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Cur2AdapterError {
    #[error("CUR2 export has more than {MAX_CUR2_ROWS} rows")]
    TooManyRows,
    #[error("could not reserve space for normalized CUR2 rows")]
    AllocationFailure,
    #[error("CUR2 manifest identity is invalid")]
    InvalidManifestIdentity,
    #[error("CUR2 manifest row count does not match export: expected {expected}, actual {actual}")]
    ManifestRowCountMismatch { expected: usize, actual: usize },
    #[error("CUR2 export content does not match its manifest")]
    ManifestContentMismatch,
    #[error("CUR row number {row_number} occurs more than once in complete export")]
    DuplicateRowNumber { row_number: usize },
    #[error("CUR2 row {row_number} has an invalid {field:?} field ({state:?})")]
    InvalidRequiredField {
        row_number: usize,
        field: RequiredField,
        state: FieldState,
    },
    #[error("CUR2 row {row_number} has an invalid {field:?} value")]
    InvalidValue {
        row_number: usize,
        field: RequiredField,
    },
    #[error("CUR2 row {row_number} has an invalid usage amount: {source}")]
    InvalidUsageAmount {
        row_number: usize,
        source: PriceError,
    },
    #[error("CUR2 row {row_number} has an invalid account ID in {field:?}")]
    InvalidAccount { row_number: usize, field: CurField },
    #[error("CUR2 row {row_number} has an invalid reservation ARN")]
    InvalidReservation { row_number: usize },
    #[error("CUR2 row {row_number} did not retain its resource ID during normalization")]
    ResourceMismatch { row_number: usize },
    #[error("CUR2 row {row_number} could not be normalized: {source}")]
    Normalization {
        row_number: usize,
        source: CurParseError,
    },
}

pub fn adapt_cur2_row<'a>(row: &Cur2ExportRow<'a>) -> Result<Cur2Line<'a>, Cur2AdapterError> {
    pipeline::adapt(row)
}

mod reservation {
    use super::{MAX_CUR2_IDENTITY_BYTES, valid_account_id};
    use inventory_core::inventory::RegionId;
    #[cfg(inventory_verus)]
    use vstd::prelude::*;

    #[cfg_attr(inventory_verus, verus_verify)]
    #[repr(transparent)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct ReservationArn<'a>(&'a str);

    impl<'a> ReservationArn<'a> {
        pub(super) fn parse(arn: &'a str, row_region: &str, row_service: &str) -> Option<Self> {
            if arn.len() > MAX_CUR2_IDENTITY_BYTES {
                return None;
            }
            let mut parts = arn.strip_prefix("arn:")?.splitn(5, ':');
            let partition = parts.next()?;
            let service = parts.next()?;
            let region = parts.next()?;
            let account = parts.next()?;
            let resource = parts.next()?;
            if region != row_region
                || partition_for_region(region) != Some(partition)
                || !valid_account_id(account)
                || !valid_resource(service, row_service, resource)
            {
                return None;
            }
            Some(Self(arn))
        }

        pub(super) const fn as_str(self) -> &'a str {
            self.0
        }
    }

    fn partition_for_region(region: &str) -> Option<&'static str> {
        if !RegionId::is_valid(region) {
            return None;
        }
        let (location, _) = region.rsplit_once('-')?;
        let (area, direction) = location.rsplit_once('-')?;
        if !matches!(
            direction,
            "central"
                | "east"
                | "west"
                | "north"
                | "northeast"
                | "northwest"
                | "south"
                | "southeast"
                | "southwest"
        ) {
            return None;
        }
        match area {
            "af" | "ap" | "ca" | "eu" | "il" | "me" | "mx" | "sa" | "us" => Some("aws"),
            "cn" => Some("aws-cn"),
            "us-gov" => Some("aws-us-gov"),
            "us-iso" => Some("aws-iso"),
            "us-isob" => Some("aws-iso-b"),
            "eu-isoe" => Some("aws-iso-e"),
            "us-isof" => Some("aws-iso-f"),
            "eusc-de" => Some("aws-eusc"),
            _ => None,
        }
    }

    fn valid_resource(arn_service: &str, row_service: &str, resource: &str) -> bool {
        match (arn_service, row_service) {
            (
                "ec2",
                "ec2"
                | "EC2"
                | "AmazonEC2"
                | "Amazon Elastic Compute Cloud"
                | "Amazon Elastic Compute Cloud - Compute",
            ) => {
                resource
                    .strip_prefix("reserved-instances/")
                    .is_some_and(ec2_id)
                    || resource
                        .strip_prefix("reserved-instance-exchange/riex-")
                        .is_some_and(ec2_exchange_id)
            }
            ("rds", "rds" | "AmazonRDS" | "Amazon Relational Database Service") => {
                resource.strip_prefix("ri:").is_some_and(named_id)
            }
            ("elasticache", "elasticache" | "AmazonElastiCache" | "Amazon ElastiCache") => resource
                .strip_prefix("reserved-instance:")
                .is_some_and(named_id),
            ("redshift", "redshift" | "AmazonRedshift" | "Amazon Redshift") => {
                resource.strip_prefix("reservednode:").is_some_and(uuid)
            }
            (
                "es",
                "es"
                | "opensearch"
                | "AmazonES"
                | "Amazon OpenSearch Service"
                | "Amazon Elasticsearch Service",
            ) => resource.strip_prefix("reservedInstance/").is_some_and(uuid),
            _ => false,
        }
    }

    fn ec2_id(id: &str) -> bool {
        match id.strip_prefix("ri-") {
            Some(hex) => {
                (1..=17).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
            }
            None => uuid(id),
        }
    }

    fn ec2_exchange_id(id: &str) -> bool {
        id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                0..=7 => byte.is_ascii_alphanumeric(),
                _ => byte.is_ascii_hexdigit(),
            })
    }

    fn named_id(id: &str) -> bool {
        let Some((first, rest)) = id.as_bytes().split_first() else {
            return false;
        };
        first.is_ascii_alphanumeric()
            && rest.iter().try_fold(false, |hyphen, &byte| match byte {
                b'-' if !hyphen => Some(true),
                byte if byte.is_ascii_alphanumeric() => Some(false),
                _ => None,
            }) == Some(false)
    }

    fn uuid(id: &str) -> bool {
        id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            })
    }

    #[cfg(test)]
    mod tests {
        use super::ReservationArn;

        #[test]
        fn concrete_reservation_ids_keep_the_original_arn() {
            let cases: &[(&str, &[&str], &str)] = &[
                (
                    "us-east-1",
                    &[
                        "ec2",
                        "EC2",
                        "AmazonEC2",
                        "Amazon Elastic Compute Cloud",
                        "Amazon Elastic Compute Cloud - Compute",
                    ],
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123",
                ),
                (
                    "us-gov-west-1",
                    &["ec2"],
                    "arn:aws-us-gov:ec2:us-gov-west-1:123456789012:reserved-instances/\
                     438012d3-4052-4cc7-b2e3-8d3372e0e706",
                ),
                (
                    "eu-west-1",
                    &["ec2", "AmazonEC2"],
                    "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/\
                     riex-examplef-5d71-4215-886f-17a3f64ea972",
                ),
                (
                    "us-west-2",
                    &["rds", "AmazonRDS", "Amazon Relational Database Service"],
                    "arn:aws:rds:us-west-2:123456789012:ri:myreservedinstance",
                ),
                (
                    "cn-north-1",
                    &["elasticache", "AmazonElastiCache", "Amazon ElastiCache"],
                    "arn:aws-cn:elasticache:cn-north-1:123456789012:reserved-instance:\
                     ri-2017-03-27-08-33-25-582",
                ),
                (
                    "eu-west-1",
                    &["redshift", "AmazonRedshift", "Amazon Redshift"],
                    "arn:aws:redshift:eu-west-1:123456789012:reservednode:\
                     438012d3-4052-4cc7-b2e3-8d3372e0e706",
                ),
                (
                    "eu-central-1",
                    &[
                        "es",
                        "opensearch",
                        "AmazonES",
                        "Amazon OpenSearch Service",
                        "Amazon Elasticsearch Service",
                    ],
                    "arn:aws:es:eu-central-1:123456789012:reservedInstance/\
                     438012d3-4052-4cc7-b2e3-8d3372e0e706",
                ),
            ];
            for &(region, services, arn) in cases {
                for &service in services {
                    assert_eq!(
                        ReservationArn::parse(arn, region, service).map(ReservationArn::as_str),
                        Some(arn),
                        "{service}: {arn}"
                    );
                }
            }
        }

        #[test]
        fn scoped_reservation_cannot_use_wildcards_or_cross_service_ids() {
            for (service, arn) in [
                (
                    "ec2",
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/*",
                ),
                (
                    "ec2",
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-xyz",
                ),
                (
                    "ec2",
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instance-exchange/\
                     riex-not-a-valid-exchange-id",
                ),
                (
                    "rds",
                    "arn:aws:rds:us-east-1:123456789012:ri:my?reservation",
                ),
                (
                    "elasticache",
                    "arn:aws:elasticache:us-east-1:123456789012:reserved-instance:group/ri-123",
                ),
                (
                    "redshift",
                    "arn:aws:redshift:us-east-1:123456789012:reservednode:ri-123",
                ),
                (
                    "es",
                    "arn:aws:es:us-east-1:123456789012:reservedInstance/ri-123",
                ),
                (
                    "ec2",
                    "arn:aws-cn:ec2:us-east-1:123456789012:reserved-instances/ri-123",
                ),
                (
                    "ec2",
                    "arn:aws:ec2:us-west-2:123456789012:reserved-instances/ri-123",
                ),
            ] {
                assert_eq!(
                    ReservationArn::parse(arn, "us-east-1", service),
                    None,
                    "{arn}"
                );
            }
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    open spec fn account_id_valid(account: &str) -> bool {
        let bytes = account.spec_bytes();
        bytes.len() == 12 && (forall|i: int| 0 <= i < 12 ==> 48 <= #[trigger] bytes[i] <= 57)
    }

    open spec fn normalized_account_fault(line: &CurLine<'_>) -> Option<CurField> {
        if !account_id_valid(line.payer_projection()) {
            Some(CurField::PayerAccount)
        } else if !account_id_valid(line.usage_account_projection()) {
            Some(CurField::UsageAccount)
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == account_id_valid(account),))]
fn valid_account_id(account: &str) -> bool {
    let bytes = account.as_bytes();
    if bytes.len() != 12 {
        return false;
    }
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(), bytes.len() == 12, bytes@ == account.spec_bytes(),
            forall|i: int| 0 <= i < index ==> 48 <= #[trigger] bytes@[i] <= 57,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        match bytes.get(index) {
            Some(b'0'..=b'9') => {}
            _ => return false,
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(fault => ensures fault == normalized_account_fault(line),))]
fn validate_normalized_accounts(line: &CurLine<'_>) -> Option<CurField> {
    if !valid_account_id(line.payer_account()) {
        Some(CurField::PayerAccount)
    } else if !valid_account_id(line.usage_account()) {
        Some(CurField::UsageAccount)
    } else {
        None
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn adapted_rows_match(
        source_rows: Seq<Cur2ExportRow<'_>>,
        lines: Seq<Cur2Line<'_>>,
    ) -> bool {
        source_rows.len() == lines.len()
            && forall|i: int| 0 <= i < source_rows.len() ==>
                pipeline::adapts_row(&source_rows[i], Ok(lines[i]))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> adapted_rows_match(rows@, result->Ok_0@),
))]
pub fn adapt_cur2_rows<'a>(
    rows: &[Cur2ExportRow<'a>],
) -> Result<Vec<Cur2Line<'a>>, Cur2AdapterError> {
    if rows.len() > MAX_CUR2_ROWS {
        return Err(Cur2AdapterError::TooManyRows);
    }
    let mut output = Vec::new();
    for row in rows {
        let line = adapt_cur2_row(row)?;
        if output.len() == output.capacity() {
            let target = output.len().saturating_mul(2).max(4).min(rows.len());
            output
                .try_reserve_exact(target.saturating_sub(output.len()))
                .map_err(|_| Cur2AdapterError::AllocationFailure)?;
        }
        output.push(line);
    }
    Ok(output)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2ExportManifest<'source> {
    identity: &'source str,
    expected_row_count: usize,
    content_digest: [u8; 32],
}

impl<'source> Cur2ExportManifest<'source> {
    pub fn new(
        identity: &'source str,
        expected_row_count: usize,
        content_digest: [u8; 32],
    ) -> Result<Self, Cur2AdapterError> {
        if identity.trim().is_empty()
            || identity.len() > MAX_CUR2_IDENTITY_BYTES
            || identity.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(Cur2AdapterError::InvalidManifestIdentity);
        }
        if expected_row_count > MAX_CUR2_ROWS {
            return Err(Cur2AdapterError::TooManyRows);
        }
        Ok(Self {
            identity,
            expected_row_count,
            content_digest,
        })
    }

    pub const fn identity(self) -> &'source str {
        self.identity
    }

    pub const fn expected_row_count(self) -> usize {
        self.expected_row_count
    }

    pub const fn content_digest(self) -> [u8; 32] {
        self.content_digest
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedCur2Export<'source, 'data> {
    manifest: Cur2ExportManifest<'source>,
    rows: Vec<Cur2Line<'data>>,
}

impl<'source, 'data> ValidatedCur2Export<'source, 'data> {
    pub const fn manifest(&self) -> Cur2ExportManifest<'source> {
        self.manifest
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.0.expected_row_count == result.1@.len(),
    ))]
    pub fn into_parts(self) -> (Cur2ExportManifest<'source>, Vec<Cur2Line<'data>>) {
        (self.manifest, self.rows)
    }
}

fn update_manifest_length(digest: &mut Sha256, value: usize) {
    digest.update([0_u8; size_of::<u128>() - size_of::<usize>()]);
    digest.update(value.to_be_bytes());
}

fn update_manifest_text(digest: &mut Sha256, value: Option<&str>) {
    match value {
        Some(value) => {
            digest.update([1]);
            update_manifest_length(digest, value.len());
            digest.update(value.as_bytes());
        }
        None => digest.update([0]),
    }
}

fn cur2_export_content_digest(identity: &str, rows: &[Cur2ExportRow<'_>]) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(b"inventory-assessment-cur2-export-v1");
    update_manifest_text(&mut digest, Some(identity));
    update_manifest_length(&mut digest, rows.len());
    for row in rows {
        update_manifest_length(&mut digest, row.row_number);
        update_manifest_text(&mut digest, row.line_item_type);
        update_manifest_text(&mut digest, row.reservation_arn);
        update_manifest_text(&mut digest, row.bill_billing_period_start_date);
        update_manifest_text(&mut digest, row.payer_account);
        update_manifest_text(&mut digest, row.usage_account);
        update_manifest_text(&mut digest, row.region);
        update_manifest_text(&mut digest, row.service);
        update_manifest_text(&mut digest, row.usage);
        update_manifest_text(&mut digest, row.usage_start);
        update_manifest_text(&mut digest, row.usage_end);
        update_manifest_text(&mut digest, row.usage_amount);
        update_manifest_text(&mut digest, row.amount);
        update_manifest_text(&mut digest, row.currency);
        update_manifest_text(&mut digest, row.resource_id);
    }
    digest.finalize().into()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.manifest.expected_row_count == rows@.len(),
    result.is_ok() ==> result->Ok_0.manifest.identity@ == manifest.identity@,
    result.is_ok() ==> result->Ok_0.manifest.content_digest == manifest.content_digest,
    result.is_ok() ==> adapted_rows_match(rows@, result->Ok_0.rows@),
))]
pub fn ingest_complete_cur2_export<'source, 'data>(
    manifest: Cur2ExportManifest<'source>,
    rows: &'source [Cur2ExportRow<'data>],
) -> Result<ValidatedCur2Export<'source, 'data>, Cur2AdapterError> {
    if rows.len() > MAX_CUR2_ROWS {
        return Err(Cur2AdapterError::TooManyRows);
    }
    if rows.len() != manifest.expected_row_count() {
        return Err(Cur2AdapterError::ManifestRowCountMismatch {
            expected: manifest.expected_row_count(),
            actual: rows.len(),
        });
    }
    if cur2_export_content_digest(manifest.identity(), rows) != manifest.content_digest() {
        return Err(Cur2AdapterError::ManifestContentMismatch);
    }
    let mut row_numbers = HashSet::new();
    row_numbers
        .try_reserve(rows.len())
        .map_err(|_| Cur2AdapterError::AllocationFailure)?;
    for row in rows {
        if !row_numbers.insert(row.row_number) {
            return Err(Cur2AdapterError::DuplicateRowNumber {
                row_number: row.row_number,
            });
        }
    }
    Ok(ValidatedCur2Export {
        manifest,
        rows: adapt_cur2_rows(rows)?,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Cur2AdapterError, Cur2ExportRow, CurField, CurParseError, RequiredField, adapt_cur2_row,
        adapt_cur2_rows, valid,
    };
    use crate::finance::charge_category::{ChargeCategory, classify_cur_line};
    use crate::finance::resource_identity::{
        CurResourceIdentity, UnmatchedReason, normalize_cur_line,
    };

    #[test]
    fn opensearch_reservation_and_domain_reach_both_consumers() -> Result<(), Cur2AdapterError> {
        const RESERVATION: &str = "arn:aws:es:us-east-1:123456789012:reservedInstance/\
                                   438012d3-4052-4cc7-b2e3-8d3372e0e706";
        const DOMAIN: &str = "arn:aws:es:us-east-1:123456789012:domain/Orders";
        for service in ["opensearch", "AmazonES"] {
            for (reservation_arn, category) in [
                (Some(RESERVATION), ChargeCategory::Commitment),
                (None, ChargeCategory::Fee),
            ] {
                let row = Cur2ExportRow {
                    line_item_type: Some("Fee"),
                    service: Some(service),
                    reservation_arn,
                    ..valid(Some(DOMAIN))
                };
                let line = adapt_cur2_row(&row)?;
                assert_eq!(line.reservation_arn(), reservation_arn);
                assert_eq!(classify_cur_line(&line).category(), category);
                assert!(matches!(
                    normalize_cur_line(line.normalized()),
                    CurResourceIdentity::Matched(key)
                        if key.service().as_str() == "opensearch"
                            && key.account().as_str() == "123456789012"
                            && key.region().as_str() == "us-east-1"
                            && key.resource_id().as_str() == DOMAIN
                ));
            }
        }
        Ok(())
    }

    #[test]
    fn usage_intervals_distinguish_gregorian_century_years() -> Result<(), Cur2AdapterError> {
        let leap = Cur2ExportRow {
            bill_billing_period_start_date: Some("2000-02-01T00:00:00Z"),
            usage_start: Some("2000-02-28T23:00:00Z"),
            usage_end: Some("2000-02-29T00:00:00Z"),
            ..valid(None)
        };
        let line = adapt_cur2_row(&leap)?;
        assert_eq!(line.normalized().period(), "2000-02");
        assert_eq!(line.usage_interval().end(), "2000-02-29T00:00:00Z");
        let non_leap = Cur2ExportRow {
            row_number: 92,
            bill_billing_period_start_date: Some("1900-02-01T00:00:00Z"),
            usage_start: Some("1900-02-28T23:00:00Z"),
            usage_end: Some("1900-02-29T00:00:00Z"),
            ..leap
        };
        assert_eq!(
            adapt_cur2_row(&non_leap),
            Err(Cur2AdapterError::InvalidValue {
                row_number: 92,
                field: RequiredField::UsageEnd,
            }),
        );
        Ok(())
    }

    #[test]
    fn dynamodb_resource_and_charge_evidence_are_independent() -> Result<(), Cur2AdapterError> {
        const TABLE: &str = "arn:aws:dynamodb:us-east-1:123456789012:table/Orders";
        for service in ["dynamodb", "AmazonDynamoDB", "Amazon DynamoDB"] {
            for (kind, resource, category) in [
                ("Usage", Some(TABLE), ChargeCategory::Usage),
                (
                    "DiscountedUsage",
                    Some("table/Orders"),
                    ChargeCategory::Usage,
                ),
                ("RIFee", None, ChargeCategory::Commitment),
                ("Fee", None, ChargeCategory::Fee),
            ] {
                let row = Cur2ExportRow {
                    line_item_type: Some(kind),
                    service: Some(service),
                    usage: Some("ReadCapacityUnit-Hrs"),
                    ..valid(resource)
                };
                let line = adapt_cur2_row(&row)?;
                assert_eq!(line.normalized().resource_id(), resource);
                assert_eq!(line.reservation_arn(), None);
                let charge = classify_cur_line(&line);
                assert_eq!(charge.category(), category);
                assert_eq!(charge.line().amount().scaled_units(), 2_500_000_000);
                if let Some(resource) = resource {
                    assert!(matches!(
                        normalize_cur_line(line.normalized()),
                        CurResourceIdentity::Matched(key)
                            if key.service().as_str() == "dynamodb"
                                && key.account().as_str() == "123456789012"
                                && key.region().as_str() == "us-east-1"
                                && key.resource_id().as_str() == resource
                    ));
                }
            }
            let invalid = Cur2ExportRow {
                line_item_type: Some("RIFee"),
                service: Some(service),
                reservation_arn: Some(TABLE),
                ..valid(None)
            };
            assert_eq!(
                adapt_cur2_row(&invalid),
                Err(Cur2AdapterError::InvalidReservation {
                    row_number: invalid.row_number,
                })
            );
        }
        Ok(())
    }

    #[test]
    fn reservation_mismatch_rejects_row_and_batch_before_valid_replay()
    -> Result<(), Cur2AdapterError> {
        const EC2_ARN: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123";
        const RDS_ARN: &str = "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance";
        let row = Cur2ExportRow {
            line_item_type: Some("Fee"),
            reservation_arn: Some(EC2_ARN),
            ..valid(None)
        };
        let first = adapt_cur2_row(&row)?;
        assert_eq!(first.reservation_arn(), Some(EC2_ARN));
        for (service, arn) in [
            ("AmazonEC2", RDS_ARN),
            ("AmazonS3", EC2_ARN),
            ("AmazonEC2x", EC2_ARN),
            ("amazonec2", EC2_ARN),
            ("AmazonEC2 ", EC2_ARN),
            ("EBS", EC2_ARN),
        ] {
            let invalid = Cur2ExportRow {
                row_number: 92,
                service: Some(service),
                reservation_arn: Some(arn),
                ..row
            };
            let expected = Cur2AdapterError::InvalidReservation { row_number: 92 };
            assert_eq!(adapt_cur2_row(&invalid), Err(expected), "{service}: {arn}");
            assert_eq!(adapt_cur2_rows(&[row, invalid]), Err(expected));
        }
        assert_eq!(adapt_cur2_rows(&[row])?.as_slice(), &[first]);
        Ok(())
    }

    #[test]
    fn same_source_instantaneous_fee_recovers_with_new_resource_and_cost()
    -> Result<(), Cur2AdapterError> {
        const RESOURCE: &str = "i-0123456789abcdef0";
        let usage = Cur2ExportRow {
            row_number: 20,
            ..valid(Some("i-0123456789abcdef1"))
        };
        let accepted = Cur2ExportRow {
            row_number: 77,
            line_item_type: Some("Fee"),
            usage_end: usage.usage_start,
            amount: Some("0.01"),
            ..valid(None)
        };
        let usage_line = adapt_cur2_row(&usage)?;
        assert_eq!(usage_line.row_number(), 20);
        let original = adapt_cur2_row(&accepted)?;
        assert_instantaneous_fee(&original, None, 100_000_000);
        assert_eq!(adapt_cur2_rows(&[usage, accepted])?, [usage_line, original]);

        let missing = Cur2ExportRow {
            line_item_type: Some("Usage"),
            amount: None,
            ..accepted
        };
        let rejection = Cur2AdapterError::InvalidRequiredField {
            row_number: 77,
            field: RequiredField::Amount,
            state: super::FieldState::Missing,
        };
        for _ in 0..2 {
            assert_eq!(adapt_cur2_row(&missing), Err(rejection));
            assert_eq!(adapt_cur2_rows(&[accepted, missing]), Err(rejection));
        }

        let corrected = Cur2ExportRow {
            resource_id: Some(RESOURCE),
            amount: Some("0.02"),
            ..accepted
        };
        let recovered = adapt_cur2_row(&corrected)?;
        assert_instantaneous_fee(&recovered, Some(RESOURCE), 200_000_000);
        assert_eq!(
            adapt_cur2_rows(&[usage, corrected])?,
            [usage_line, recovered]
        );
        Ok(())
    }

    fn assert_instantaneous_fee(line: &super::Cur2Line<'_>, resource: Option<&str>, units: i128) {
        assert_eq!(line.row_number(), 77);
        assert_eq!(line.usage_interval().start(), "2026-01-05T12:00:00Z");
        assert_eq!(line.usage_interval().end(), "2026-01-05T12:00:00Z");
        assert_eq!(line.usage_amount().scaled_units(), 10_000_000_000);
        assert_eq!(line.resource_id(), resource);
        let charge = classify_cur_line(line);
        assert_eq!(charge.category(), ChargeCategory::Fee);
        assert_eq!(charge.line().amount().scaled_units(), units);
        let identity = normalize_cur_line(charge.line().normalized());
        match resource {
            None => assert_eq!(
                identity,
                CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
            ),
            Some(resource) => assert!(matches!(
                identity,
                CurResourceIdentity::Matched(key)
                    if key.resource_id().as_str() == resource
                        && key.account().as_str() == "123456789012"
                        && key.region().as_str() == "us-east-1"
                        && key.service().as_str() == "ec2"
            )),
        }
    }

    #[test]
    fn billing_period_start_must_be_midnight_on_the_first_day() -> Result<(), Cur2AdapterError> {
        let valid_row = valid(Some("i-123"));
        let accepted = adapt_cur2_row(&valid_row)?;
        for timestamp in ["2026-01-01T00:00:01Z", "2026-01-01T00:00:00.0001Z"] {
            let row = Cur2ExportRow {
                row_number: 92,
                bill_billing_period_start_date: Some(timestamp),
                ..valid_row
            };
            let rejection = Cur2AdapterError::InvalidValue {
                row_number: 92,
                field: RequiredField::BillingPeriodStartDate,
            };
            assert_eq!(adapt_cur2_row(&row), Err(rejection));
            assert_eq!(adapt_cur2_rows(&[valid_row, row]), Err(rejection));
        }
        assert_eq!(adapt_cur2_rows(&[valid_row])?.as_slice(), &[accepted]);
        Ok(())
    }

    #[test]
    fn malformed_currency_precedes_an_earlier_cur_identity_failure() {
        let row = Cur2ExportRow {
            payer_account: Some(""),
            ..valid(None)
        };
        assert_eq!(
            adapt_cur2_row(&row),
            Err(Cur2AdapterError::Normalization {
                row_number: row.row_number,
                source: CurParseError::EmptyField(CurField::PayerAccount),
            }),
        );
        let malformed = Cur2ExportRow {
            currency: Some("US1"),
            ..row
        };
        assert_eq!(
            adapt_cur2_row(&malformed),
            Err(Cur2AdapterError::InvalidValue {
                row_number: row.row_number,
                field: RequiredField::Currency,
            }),
        );
    }

    #[test]
    fn invalid_accounts_reject_row_and_batch_with_the_affected_field()
    -> Result<(), Cur2AdapterError> {
        let row = Cur2ExportRow {
            usage_account: Some("012345678901"),
            ..valid(None)
        };
        let first = adapt_cur2_row(&row)?;
        assert_eq!(first.normalized().payer_account(), "123456789012");
        assert_eq!(first.normalized().usage_account(), "012345678901");
        for account in [
            "12345678901",
            "1234567890123",
            "1234567890é",
            "12345678901 ",
        ] {
            let row_number = 92;
            for (invalid, field) in [
                (
                    Cur2ExportRow {
                        row_number,
                        payer_account: Some(account),
                        ..row
                    },
                    CurField::PayerAccount,
                ),
                (
                    Cur2ExportRow {
                        row_number,
                        usage_account: Some(account),
                        ..row
                    },
                    CurField::UsageAccount,
                ),
            ] {
                let expected = Cur2AdapterError::InvalidAccount { row_number, field };
                assert_eq!(adapt_cur2_row(&invalid), Err(expected), "{account:?}");
                assert_eq!(adapt_cur2_rows(&[row, invalid]), Err(expected));
            }
        }
        assert_eq!(adapt_cur2_row(&row), Ok(first));
        Ok(())
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{Cur2AdapterError, Cur2ExportRow, adapt_cur2_row, valid};

    #[kani::proof]
    #[kani::unwind(80)]
    fn reservation_evidence_is_retained_or_rejected_at_the_row_boundary() {
        let choice: u8 = kani::any();
        let arn = match choice {
            0 => "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123",
            1 => "arn:aws:ec2:us-east-1:123456789012:reserved-instances/*",
            2 => "arn:aws:rds:us-east-1:123456789012:ri:myreservation?",
            3 => "arn:aws-cn:ec2:us-east-1:123456789012:reserved-instances/ri-123",
            4 => "arn:aws:ec2:us-west-2:123456789012:reserved-instances/ri-123",
            5 => "arn:aws:ec2:us-east-1:123456789012:reserved-instances/not-a-reservation-id",
            6 | 7 => "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance",
            _ => "",
        };
        let row_number = kani::any();
        let resource = if kani::any() { Some("i-123") } else { None };
        let row = Cur2ExportRow {
            row_number,
            line_item_type: Some("Fee"),
            reservation_arn: Some(arn),
            service: Some(if matches!(choice, 2 | 7) {
                "AmazonRDS"
            } else {
                "AmazonEC2"
            }),
            ..valid(resource)
        };
        match choice {
            1..=6 => {
                const VALID_ARN: &str =
                    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-1";
                let valid_row = Cur2ExportRow {
                    reservation_arn: Some(VALID_ARN),
                    service: Some("AmazonEC2"),
                    ..row
                };
                let first = adapt_cur2_row(&valid_row);
                assert_eq!(
                    first.map(|line| line.reservation_arn()),
                    Ok(Some(VALID_ARN))
                );
                assert_eq!(
                    adapt_cur2_row(&row),
                    Err(Cur2AdapterError::InvalidReservation { row_number })
                );
                assert_eq!(adapt_cur2_row(&valid_row), first);
            }
            _ => assert_eq!(
                adapt_cur2_row(&row).map(|line| (
                    line.row_number(),
                    line.reservation_arn(),
                    line.normalized().resource_id(),
                )),
                Ok((row_number, (!arn.is_empty()).then_some(arn), resource)),
            ),
        }
        kani::cover!(choice == 0, "concrete EC2 reservation is retained");
        kani::cover!(
            choice == 0 && resource.is_some(),
            "reservation retains a resource"
        );
        kani::cover!(
            choice == 0 && resource.is_none(),
            "reservation keeps an unallocated line"
        );
        kani::cover!(choice == 1, "wildcard resource is rejected");
        kani::cover!(choice == 2, "wildcard in a named ID is rejected");
        kani::cover!(choice == 3, "partition mismatch is rejected");
        kani::cover!(choice == 4, "row region mismatch is rejected");
        kani::cover!(choice == 5, "wrong EC2 ID grammar is rejected");
        kani::cover!(
            choice == 6,
            "valid RDS reservation cannot evidence an EC2 fee"
        );
        kani::cover!(
            choice == 7,
            "valid RDS reservation is retained for an RDS fee"
        );
        kani::cover!(choice == 8, "empty reservation is absence");
    }
}
