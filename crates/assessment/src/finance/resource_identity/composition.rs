use super::decision::{
    CanonicalService, ElbGeneration, IdentityParts, KeyFields, UnmatchedReason, canonical_service,
    check_region_size, elb_generation, has_arn_prefix, identity_decision, is_shared_elb_label,
    require_elb_scope, resolve_service, resource_or_scope_fault, scoped_elb_generation, typed_key,
    typed_resource, validate_scope,
};
#[cfg(inventory_verus)]
use super::decision::{blank_identifier, has_identifier};
use super::{MAX_REGION_BYTES, MAX_RESOURCE_ID_BYTES};
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod arn_regressions {
    use super::super::{CurResourceIdentity, normalize_cur_line, normalize_cur_resource_identity};
    use super::UnmatchedReason;
    use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, adapt_cur2_row};

    #[test]
    fn priced_rds_snapshots_preserve_exact_names_and_replay() -> Result<(), Cur2AdapterError> {
        const ACCOUNT: &str = "123456789012";
        const REGION: &str = "us-east-1";
        const SERVICE: &str = "AmazonRDS";
        const ID: &str = "arn:aws:rds:us-east-1:123456789012:snapshot:rds:Orders-2026-01-01";
        let row = Cur2ExportRow {
            row_number: 1,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("210987654321"),
            usage_account: Some(ACCOUNT),
            region: Some(REGION),
            service: Some(SERVICE),
            usage: Some("BackupUsage"),
            usage_start: Some("2026-01-05T12:30:00Z"),
            usage_end: Some("2026-01-05T13:30:00Z"),
            usage_amount: Some("2.5"),
            amount: Some("23.45"),
            currency: Some("USD"),
            resource_id: Some(ID),
            bedrock_model: None,
        };
        let priced = adapt_cur2_row(&row)?;
        let matched = normalize_cur_line(priced.normalized());
        assert_eq!(priced.amount().scaled_units(), 234_500_000_000);
        assert_eq!(priced.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(
            matched,
            normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(ID)),
        );
        for id in [
            ID,
            "arn:aws:rds:us-east-1:123456789012:cluster:Orders",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds",
            "arn:aws:rds:us-east-1:123456789012:cluster-snapshot:rds:Orders-2026-01-01",
            "arn:aws:rds:us-east-1:123456789012:snapshot:awsbackup:job-Orders",
            "arn:aws:rds:us-east-1:123456789012:db-proxy:prx-0123456789abcdef0",
            "arn:aws:rds:us-east-1:123456789012:ri:Orders",
            "arn:aws:rds:us-east-1:123456789012:unlisted:Orders",
            "arn:aws:rds::123456789012:global-cluster:Orders",
        ] {
            let identity = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(id));
            assert!(
                matches!(identity, CurResourceIdentity::Matched(key)
                    if key.account().as_str() == ACCOUNT
                        && key.region().as_str() == REGION
                        && key.service().as_str() == "rds"
                        && key.resource_id().as_str() == id),
                "{id}",
            );
        }
        for id in [
            "arn:aws:rds:us-east-1:123456789012::",
            "arn:aws:rds:us-east-1:123456789012::Orders",
            "arn:aws:rds:us-east-1:123456789012:\u{2003}:Orders",
            "arn:aws:rds:us-east-1:123456789012:unlisted:",
            "arn:aws:rds:us-east-1:123456789012:unlisted:\u{2003}",
            "arn:aws:rds:us-east-1:123456789012:unlisted",
            "arn:aws:rds:us-east-1:123456789012:db/Orders",
            "arn:aws:rds:us-east-1:123456789012:db:Orders:other",
            "arn:aws:rds:us-east-1:123456789012:cluster",
            "arn:aws:rds:us-east-1:123456789012:cluster:Orders/extra",
            "arn:aws:rds::123456789012:global-cluster:Orders:extra",
            "arn:aws:rds:us-east-1:123456789012:snapshot",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds:",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds:\u{2003}",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds::later",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds:/later",
            "arn:aws:rds:us-east-1:123456789012:snapshot:rds:Orders:extra",
            "arn:aws:rds:us-east-1:123456789012:snapshot:vendor:Orders",
            "arn:aws:rds:us-east-1:123456789012:snapshot:awsbackup:job-Orders/extra",
            "arn:aws:rds:us-east-1:123456789012:cluster-snapshot:rds:",
            "arn:aws:rds:us-east-1:123456789012:db-proxy",
        ] {
            let malformed = adapt_cur2_row(&Cur2ExportRow {
                resource_id: Some(id),
                ..row
            })?;
            let unmatched = CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService);
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(id)),
                unmatched,
                "{id}",
            );
            assert_eq!(
                normalize_cur_line(malformed.normalized()),
                unmatched,
                "{id}"
            );
            assert_eq!(malformed.amount(), priced.amount());
            assert_eq!(malformed.usage_amount(), priced.usage_amount());
            let replay = adapt_cur2_row(&row)?;
            assert_eq!(replay, priced);
            assert_eq!(normalize_cur_line(replay.normalized()), matched);
        }
        Ok(())
    }

    #[test]
    fn native_arns_keep_opaque_object_keys_but_reject_malformed_structural_segments() {
        const ACCOUNT: &str = "123456789012";
        const REGION: &str = "us-east-1";
        for (service, id) in [
            ("AmazonS3", "arn:aws:s3:::Example/Path//Mixed:Key/"),
            (
                "AmazonS3",
                "arn:aws:s3:us-east-1:123456789012:accesspoint/Example/object/Path//Mixed:Key/",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:function:Example:Prod",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:function:Example:$LATEST",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:layer:Example:7",
            ),
        ] {
            let identity = normalize_cur_resource_identity(ACCOUNT, REGION, service, Some(id));
            let actual = match identity {
                CurResourceIdentity::Matched(ref key) => Some(key.resource_id().as_str()),
                CurResourceIdentity::Unmatched(_) => None,
            };
            assert_eq!(actual, Some(id));
        }
        for (service, id) in [
            ("AmazonEC2", "arn:aws:ec2:us-east-1:123456789012:/instance"),
            (
                "AmazonEC2",
                "arn:aws:ec2:us-east-1:123456789012:other/\u{2003}",
            ),
            (
                "AmazonEC2",
                "arn:aws:ec2:us-east-1:123456789012:other//name",
            ),
            (
                "AmazonEC2",
                "arn:aws:ec2:us-east-1:123456789012:instance/i-Example:extra",
            ),
            ("AmazonS3", "arn:aws:s3:::Example/"),
            (
                "AmazonS3",
                "arn:aws:s3:us-east-1:123456789012:accesspoint/Example/other/Key",
            ),
            (
                "AmazonS3",
                "arn:aws:s3:us-east-1:123456789012:accesspoint/Example/object/",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:function:Example:",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:function:Example:Prod:extra",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:function:Example:Prod extra",
            ),
            (
                "AWSLambda",
                "arn:aws:lambda:us-east-1:123456789012:layer:Example:Prod",
            ),
        ] {
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, service, Some(id)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "{id}",
            );
        }
    }

    #[test]
    fn rds_tenant_snapshot_requires_exact_nonblank_segments() -> Result<(), Cur2AdapterError> {
        const ACCOUNT: &str = "123456789012";
        const REGION: &str = "us-east-1";
        const SERVICE: &str = "AmazonRDS";
        const ID: &str =
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example";
        let row = Cur2ExportRow {
            row_number: 1,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("210987654321"),
            usage_account: Some(ACCOUNT),
            region: Some(REGION),
            service: Some(SERVICE),
            usage: Some("BackupUsage"),
            usage_start: Some("2026-01-05T12:30:00Z"),
            usage_end: Some("2026-01-05T13:30:00Z"),
            usage_amount: Some("2.5"),
            amount: Some("23.45"),
            currency: Some("USD"),
            resource_id: Some(ID),
            bedrock_model: None,
        };
        let priced = adapt_cur2_row(&row)?;
        let matched = normalize_cur_line(priced.normalized());
        assert_eq!(priced.amount().scaled_units(), 234_500_000_000);
        assert_eq!(priced.usage_amount().scaled_units(), 25_000_000_000);
        assert!(matches!(
            matched,
            CurResourceIdentity::Matched(ref key)
                if key.account().as_str() == ACCOUNT
                    && key.region().as_str() == REGION
                    && key.service().as_str() == "rds"
                    && key.resource_id().as_str() == ID
        ));
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(ID)),
            matched,
        );

        let adjacent_kind =
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database-extra:Orders";
        let adjacent_fields = super::BorrowedKey {
            account: ACCOUNT,
            region: REGION,
            service: "rds",
            resource_id: adjacent_kind,
        };
        assert!(matches!(
            super::inspect_arn(&adjacent_fields, Some(super::CanonicalService::Rds)),
            super::ArnScope::Native(super::NativeScope {
                name_present: true,
                ..
            })
        ));
        assert!(!super::malformed_rds_tenant_snapshot(
            "snapshot-tenant-database-extra:Orders"
        ));
        assert!(matches!(
            normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(adjacent_kind)),
            CurResourceIdentity::Matched(ref key)
                if key.resource_id().as_str() == adjacent_kind
        ));

        for id in [
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database::tdb-Example",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:\u{2003}:tdb-Example",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example:extra",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders/extra:tdb-Example",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database/Orders:tdb-Example",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example-extra:third",
        ] {
            let fields = super::BorrowedKey {
                account: ACCOUNT,
                region: REGION,
                service: "rds",
                resource_id: id,
            };
            assert!(matches!(
                super::inspect_arn(&fields, Some(super::CanonicalService::Rds)),
                super::ArnScope::Malformed
            ));
            let malformed = adapt_cur2_row(&Cur2ExportRow {
                resource_id: Some(id),
                ..row
            })?;
            let unmatched = CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService);
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(id)),
                unmatched,
                "{id}",
            );
            assert_eq!(
                normalize_cur_line(malformed.normalized()),
                unmatched,
                "{id}"
            );
            assert_eq!(malformed.amount(), priced.amount());
            assert_eq!(malformed.usage_amount(), priced.usage_amount());
            let replay = adapt_cur2_row(&row)?;
            assert_eq!(replay, priced);
            assert_eq!(normalize_cur_line(replay.normalized()), matched);
        }

        for (account, region) in [("000000000000", REGION), (ACCOUNT, "us-west-2")] {
            assert_eq!(
                normalize_cur_resource_identity(account, region, SERVICE, Some(ID)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
            let exported = adapt_cur2_row(&Cur2ExportRow {
                usage_account: Some(account),
                region: Some(region),
                ..row
            })?;
            assert_eq!(exported.resource_id(), Some(ID));
            assert_eq!(exported.amount(), priced.amount());
            assert_eq!(exported.usage_amount(), priced.usage_amount());
            assert_eq!(
                normalize_cur_line(exported.normalized()),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
        }
        Ok(())
    }

    #[test]
    fn s3express_access_points_require_exact_resource_and_scope() -> Result<(), Cur2AdapterError> {
        const ACCOUNT: &str = "123456789012";
        const REGION: &str = "us-east-1";
        const SERVICE: &str = "AmazonS3";
        const ID: &str =
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3";
        let row = Cur2ExportRow {
            row_number: 1,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("210987654321"),
            usage_account: Some(ACCOUNT),
            region: Some(REGION),
            service: Some(SERVICE),
            usage: Some("TimedStorage-ByteHrs"),
            usage_start: Some("2026-01-05T12:30:00Z"),
            usage_end: Some("2026-01-05T13:30:00Z"),
            usage_amount: Some("2.5"),
            amount: Some("23.45"),
            currency: Some("USD"),
            resource_id: Some(ID),
            bedrock_model: None,
        };
        let priced = adapt_cur2_row(&row)?;
        let matched = normalize_cur_line(priced.normalized());
        assert_eq!(priced.amount().scaled_units(), 234_500_000_000);
        assert_eq!(priced.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(priced.resource_id(), Some(ID));
        assert!(matches!(
            &matched,
            CurResourceIdentity::Matched(key)
                if key.account().as_str() == ACCOUNT
                    && key.region().as_str() == REGION
                    && key.service().as_str() == "s3"
                    && key.resource_id().as_str() == ID
        ));
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(ID)),
            matched,
        );

        for (id, region) in [
            (ID, REGION),
            (
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/abc--use1-az4--xa-s3",
                REGION,
            ),
            (
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/owned--a--use1-az4--xa-s3",
                REGION,
            ),
            (
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az10--xa-s3",
                REGION,
            ),
            (
                "arn:aws:s3express:us-west-2:123456789012:accesspoint/owned--a--usw2-lax1-az1--xa-s3",
                "us-west-2",
            ),
        ] {
            let expected = normalize_cur_resource_identity(ACCOUNT, region, SERVICE, Some(id));
            assert!(
                matches!(
                    &expected,
                    CurResourceIdentity::Matched(key)
                        if key.account().as_str() == ACCOUNT
                            && key.region().as_str() == region
                            && key.service().as_str() == "s3"
                            && key.resource_id().as_str() == id
                ),
                "{id}"
            );
            let exported = adapt_cur2_row(&Cur2ExportRow {
                region: Some(region),
                resource_id: Some(id),
                ..row
            })?;
            assert_eq!(exported.resource_id(), Some(id));
            assert_eq!(exported.amount(), priced.amount());
            assert_eq!(exported.usage_amount(), priced.usage_amount());
            assert_eq!(normalize_cur_line(exported.normalized()), expected);
        }

        for (base_length, accepted) in [(3, true), (50, true), (2, false), (51, false)] {
            let base = "a".repeat(base_length);
            let id = format!(
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/{base}--use1-az4--xa-s3"
            );
            let expected = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(&id));
            if accepted {
                assert!(matches!(
                    &expected,
                    CurResourceIdentity::Matched(key)
                        if key.account().as_str() == ACCOUNT
                            && key.region().as_str() == REGION
                            && key.service().as_str() == "s3"
                            && key.resource_id().as_str() == id
                ));
            } else {
                assert_eq!(
                    expected,
                    CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                );
            }
            let exported = adapt_cur2_row(&Cur2ExportRow {
                resource_id: Some(&id),
                ..row
            })?;
            assert_eq!(exported.resource_id(), Some(id.as_str()));
            assert_eq!(exported.amount(), priced.amount());
            assert_eq!(exported.usage_amount(), priced.usage_amount());
            assert_eq!(normalize_cur_line(exported.normalized()), expected);
        }

        for id in [
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--x-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/ab--use1-az4--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/-abc--use1-az4--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--bad-az4--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az0--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az00--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/Example--use1-az4--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example_name--use1-az4--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example---use1-az4--xa-s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3/object/key",
        ] {
            let expected = CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService);
            assert_eq!(
                normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(id)),
                expected,
                "{id}",
            );
            let fields = super::BorrowedKey {
                account: ACCOUNT,
                region: REGION,
                service: "s3",
                resource_id: id,
            };
            assert!(
                matches!(
                    super::inspect_arn(&fields, Some(super::CanonicalService::S3)),
                    super::ArnScope::Malformed
                ),
                "{id}"
            );
            let exported = adapt_cur2_row(&Cur2ExportRow {
                resource_id: Some(id),
                ..row
            })?;
            assert_eq!(exported.resource_id(), Some(id));
            assert_eq!(exported.amount(), priced.amount());
            assert_eq!(exported.usage_amount(), priced.usage_amount());
            assert_eq!(normalize_cur_line(exported.normalized()), expected, "{id}");
            let replay = adapt_cur2_row(&row)?;
            assert_eq!(replay, priced);
            assert_eq!(normalize_cur_line(replay.normalized()), matched);
        }

        for (account, region) in [("000000000000", REGION), (ACCOUNT, "us-west-2")] {
            assert_eq!(
                normalize_cur_resource_identity(account, region, SERVICE, Some(ID)),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
            let exported = adapt_cur2_row(&Cur2ExportRow {
                usage_account: Some(account),
                region: Some(region),
                ..row
            })?;
            assert_eq!(exported.resource_id(), Some(ID));
            assert_eq!(exported.amount(), priced.amount());
            assert_eq!(exported.usage_amount(), priced.usage_amount());
            assert_eq!(
                normalize_cur_line(exported.normalized()),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
        }

        let ordinary_id = "arn:aws:s3:us-east-1:123456789012:accesspoint/example";
        let ordinary = adapt_cur2_row(&Cur2ExportRow {
            resource_id: Some(ordinary_id),
            ..row
        })?;
        assert_eq!(ordinary.resource_id(), Some(ordinary_id));
        assert_eq!(ordinary.amount(), priced.amount());
        assert!(matches!(
            normalize_cur_line(ordinary.normalized()),
            CurResourceIdentity::Matched(ref key)
                if key.account().as_str() == ACCOUNT
                    && key.region().as_str() == REGION
                    && key.service().as_str() == "s3"
                    && key.resource_id().as_str() == ordinary_id
        ));

        let directory_bucket =
            "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az4--x-s3";
        let directory_bucket_identity =
            normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(directory_bucket));
        assert!(matches!(
            &directory_bucket_identity,
            CurResourceIdentity::Matched(key) if key.resource_id().as_str() == directory_bucket
        ));
        let exported_bucket = adapt_cur2_row(&Cur2ExportRow {
            resource_id: Some(directory_bucket),
            ..row
        })?;
        assert_eq!(exported_bucket.resource_id(), Some(directory_bucket));
        assert_eq!(
            normalize_cur_line(exported_bucket.normalized()),
            directory_bucket_identity,
        );
        Ok(())
    }
}

pub(super) type BorrowedKey<'a> = KeyFields<&'a str, &'a str, &'a str, &'a str>;
type ResolvedKey<'a> = (BorrowedKey<'a>, Option<CanonicalService>);
pub(super) type ParsedFields<A, R, S, I, E> =
    KeyFields<Result<A, E>, Result<R, E>, Result<S, E>, I>;
type Parsed<A, R, S, I, E> = Result<ParsedFields<A, R, S, I, E>, E>;
pub(super) type Typed<A, R, S, I> = Result<KeyFields<A, R, S, I>, UnmatchedReason>;

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct Boundaries<G, C, V, P, T> {
    pub(super) generation: G,
    pub(super) scope: C,
    pub(super) resource_valid: V,
    pub(super) parse: P,
    pub(super) project: T,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) struct ScopeFacts<'a> {
    pub(super) account_valid: bool,
    pub(super) region_valid: bool,
    pub(super) arn: ArnScope<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) enum ArnScope<'a> {
    Opaque,
    Unlisted {
        partition: &'a str,
        missing_namespace: bool,
    },
    Elb(Option<ElbGeneration>),
    Malformed,
    AmbiguousS3Resource,
    Native(NativeScope<'a>),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) struct NativeScope<'a> {
    service: CanonicalService,
    account: &'a str,
    region: &'a str,
    partition: &'a str,
    region_area: &'a str,
    name_present: bool,
    account_allowed: bool,
    region_allowed: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
enum AdmittedKey<'a> {
    Explicit(CanonicalService, BorrowedKey<'a>),
    Shared {
        account: &'a str,
        region: &'a str,
        resource_id: &'a str,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        forall|id: &'a str| #[trigger] boundaries.generation.requires((account, region, id)),
        boundaries_ready(boundaries),
    ensures
        resource_id.is_none() ==> result == Err(UnmatchedReason::MissingResourceId),
        resource_id.is_some() && blank_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
            ==> result == Err(UnmatchedReason::BlankResourceId),
        resource_id.is_some() && resource_id.unwrap().len() > MAX_RESOURCE_ID_BYTES
            ==> result == Err(UnmatchedReason::ResourceIdTooLong),
        result.is_ok() ==> resource_id.is_some()
            && has_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
            && region.len() <= MAX_REGION_BYTES,
        match resource_id {
            Some(id) if has_identifier(id, MAX_RESOURCE_ID_BYTES) => match CanonicalService::explicit_service(service) {
                Some(_) if region.len() > MAX_REGION_BYTES => result == Err(UnmatchedReason::InvalidRegion),
                Some(tag) => publication_matches(boundaries, &exact_fields(account, region, tag, id), Some(tag), result),
                None if region.len() <= MAX_REGION_BYTES && CanonicalService::shared_elb_label(service) =>
                    exists|generation: Option<ElbGeneration>| #[trigger] boundaries.generation.ensures((account, region, id), generation)
                        && match generation {
                            Some(ElbGeneration::Classic) => publication_matches(boundaries,
                                &exact_fields(account, region, CanonicalService::ElasticLoadBalancing, id), None, result),
                            Some(ElbGeneration::V2) => publication_matches(boundaries,
                                &exact_fields(account, region, CanonicalService::ElasticLoadBalancingV2, id), None, result),
                            None => result == Err(UnmatchedReason::UnknownService),
                        },
                None => result == Err(UnmatchedReason::UnknownService),
            },
            _ => true,
        },
))]
pub(super) fn compose_key<'a, A, R, S, I, E, G, C, V, P, T>(
    account: &'a str,
    region: &'a str,
    service: &str,
    resource_id: Option<&'a str>,
    boundaries: &Boundaries<G, C, V, P, T>,
) -> Typed<A, R, S, I>
where
    G: Fn(&'a str, &'a str, &'a str) -> Option<ElbGeneration>,
    C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
    V: Fn(&'a str) -> bool,
    P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
    T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
{
    let admitted = admit_key(account, region, service, resource_id);
    let generation = match &admitted {
        Ok(AdmittedKey::Shared {
            resource_id: resolved_resource_id,
            ..
        }) => (boundaries.generation)(account, region, resolved_resource_id),
        _ => None,
    };
    let (fields, explicit) = resolve_key(admitted, generation)?;
    publish_key(&fields, explicit, boundaries)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == resolved_key(admitted, generation),))]
fn resolve_key<'a>(
    admitted: Result<AdmittedKey<'a>, UnmatchedReason>,
    generation: Option<ElbGeneration>,
) -> Result<ResolvedKey<'a>, UnmatchedReason> {
    match admitted? {
        AdmittedKey::Explicit(service, fields) => Ok((fields, Some(service))),
        AdmittedKey::Shared {
            account,
            region,
            resource_id,
        } => {
            let Some(service) = resolve_service(None, generation) else {
                return Err(UnmatchedReason::UnknownService);
            };
            let parts = IdentityParts {
                service,
                resource_id,
            };
            Ok((borrow_key(account, region, parts), None))
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires boundaries_ready(boundaries),
    ensures publication_matches(boundaries, fields, explicit, result),
))]
fn publish_key<'a, A, R, S, I, E, G, C, V, P, T>(
    fields: &BorrowedKey<'a>,
    explicit: Option<CanonicalService>,
    boundaries: &Boundaries<G, C, V, P, T>,
) -> Typed<A, R, S, I>
where
    C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
    V: Fn(&'a str) -> bool,
    P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
    T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
{
    #[cfg(inventory_verus)]
    proof! {
        reveal(publication_matches);
        reveal(known_publication);
        reveal(projects_exactly);
    }
    let scope = (boundaries.scope)(fields, explicit);
    if let Err(reason) = require_scope(fields, explicit, &scope) {
        let valid = (boundaries.resource_valid)(fields.resource_id);
        return Err(resource_or_scope_fault(valid, reason));
    }
    let key = finish_key((boundaries.parse)(fields))?;
    let actual = (boundaries.project)(&key);
    require_exact_projection(fields, &actual)?;
    Ok(key)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == finished_key(parsed),))]
fn finish_key<A, R, S, I, E>(parsed: Parsed<A, R, S, I, E>) -> Typed<A, R, S, I> {
    let fields = typed_resource(parsed)?;
    typed_key(
        fields.account,
        fields.region,
        fields.service,
        fields.resource_id,
    )
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn exact_fields<'a>(
        account: &'a str, region: &'a str, service: CanonicalService, resource_id: &'a str,
    ) -> BorrowedKey<'a> {
        KeyFields { account, region, service: service.label(), resource_id }
    }

    closed spec fn resolved_key<'a>(
        admitted: Result<AdmittedKey<'a>, UnmatchedReason>,
        generation: Option<ElbGeneration>,
    ) -> Result<ResolvedKey<'a>, UnmatchedReason> {
        match admitted {
            Err(reason) => Err(reason),
            Ok(AdmittedKey::Explicit(service, fields)) => Ok((fields, Some(service))),
            Ok(AdmittedKey::Shared { account, region, resource_id }) => match generation {
                None => Err(UnmatchedReason::UnknownService),
                Some(ElbGeneration::Classic) => Ok((
                    exact_fields(account, region, CanonicalService::ElasticLoadBalancing, resource_id),
                    None,
                )),
                Some(ElbGeneration::V2) => Ok((
                    exact_fields(account, region, CanonicalService::ElasticLoadBalancingV2, resource_id),
                    None,
                )),
            },
        }
    }

    pub(super) closed spec fn boundaries_ready<'a, A, R, S, I, E, G, C, V, P, T>(
        boundaries: &Boundaries<G, C, V, P, T>,
    ) -> bool
    where
        C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
        V: Fn(&'a str) -> bool,
        P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
    {
        (forall|fields: &BorrowedKey<'a>, explicit: Option<CanonicalService>|
            #[trigger] boundaries.scope.requires((fields, explicit)))
        && (forall|id: &'a str| #[trigger] boundaries.resource_valid.requires((id,)))
        && (forall|fields: &BorrowedKey<'a>| #[trigger] boundaries.parse.requires((fields,)))
        && (forall|key: &KeyFields<A, R, S, I>| #[trigger] boundaries.project.requires((key,)))
    }

    pub(super) closed spec fn publication_matches<'a, A, R, S, I, E, G, C, V, P, T>(
        boundaries: &Boundaries<G, C, V, P, T>,
        fields: &BorrowedKey<'a>,
        explicit: Option<CanonicalService>,
        result: Typed<A, R, S, I>,
    ) -> bool
    where
        C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
        V: Fn(&'a str) -> bool,
        P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
    {
        (exists|scope: ScopeFacts<'a>| #[trigger] boundaries.scope.ensures((fields, explicit), scope)
            && match scope_outcome(fields, explicit, &scope) {
                Err(reason) => exists|valid: bool| #[trigger] boundaries.resource_valid.ensures((fields.resource_id,), valid)
                    && result == Err(if valid { reason } else { UnmatchedReason::InvalidResourceId }),
                Ok(()) => exists|parsed: Parsed<A, R, S, I, E>| #[trigger] boundaries.parse.ensures((fields,), parsed)
                    && match finished_key(parsed) {
                        Err(reason) => result == Err(reason),
                        Ok(key) => exists|actual: BorrowedKey| #[trigger] boundaries.project.ensures((&key,), actual)
                            && result == match exact_projection(fields, &actual) {
                                Ok(()) => Ok(key),
                                Err(reason) => Err(reason),
                            },
                    },
            })
        && (match result {
            Ok(key) => projects_exactly(boundaries, fields, key),
            Err(_) => true,
        })
        && (forall|key: KeyFields<A, R, S, I>|
            #[trigger] known_publication(boundaries, fields, explicit, key) ==> result == Ok(key))
    }

    pub(super) closed spec fn known_publication<'a, A, R, S, I, E, G, C, V, P, T>(
        boundaries: &Boundaries<G, C, V, P, T>,
        fields: &BorrowedKey<'a>,
        explicit: Option<CanonicalService>,
        key: KeyFields<A, R, S, I>,
    ) -> bool
    where
        C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
        P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
    {
        (forall|scope: ScopeFacts<'a>| #[trigger] boundaries.scope.ensures((fields, explicit), scope)
            ==> scope_outcome(fields, explicit, &scope) == Ok(()))
        && (forall|parsed: Parsed<A, R, S, I, E>| #[trigger] boundaries.parse.ensures((fields,), parsed)
            ==> finished_key(parsed) == Ok(key))
        && (forall|actual: BorrowedKey| #[trigger] boundaries.project.ensures((&key,), actual)
            ==> exact_projection(fields, &actual) == Ok(()))
    }

    pub(super) closed spec fn finished_key<A, R, S, I, E>(parsed: Parsed<A, R, S, I, E>) -> Typed<A, R, S, I> {
        match parsed {
            Err(_) => Err(UnmatchedReason::InvalidResourceId),
            Ok(fields) => match (fields.account, fields.region, fields.service) {
                (Err(_), _, _) => Err(UnmatchedReason::InvalidAccount),
                (Ok(_), Err(_), _) => Err(UnmatchedReason::InvalidRegion),
                (Ok(_), Ok(_), Err(_)) => Err(UnmatchedReason::UnknownService),
                (Ok(account), Ok(region), Ok(service)) => Ok(KeyFields {
                    account, region, service, resource_id: fields.resource_id,
                }),
            },
        }
    }

    pub(super) closed spec fn projects_exactly<'a, A, R, S, I, G, C, V, P, T>(
        boundaries: &Boundaries<G, C, V, P, T>,
        fields: &BorrowedKey<'a>,
        key: KeyFields<A, R, S, I>,
    ) -> bool
    where
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
    {
        exists|actual: BorrowedKey| #[trigger] boundaries.project.ensures((&key,), actual)
            && exact_projection(fields, &actual) == Ok(())
    }

    pub(super) proof fn establish_known_publication<'a, A, R, S, I, E, G, C, V, P, T>(
        boundaries: &Boundaries<G, C, V, P, T>,
        fields: &BorrowedKey<'a>,
        explicit: Option<CanonicalService>,
        key: KeyFields<A, R, S, I>,
    ) where
        C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
        P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
        requires
            forall|scope: ScopeFacts<'a>| #[trigger] boundaries.scope.ensures((fields, explicit), scope)
                ==> scope_outcome(fields, explicit, &scope) == Ok(()),
            forall|parsed: Parsed<A, R, S, I, E>| #[trigger] boundaries.parse.ensures((fields,), parsed)
                ==> finished_key(parsed) == Ok(key),
            forall|actual: BorrowedKey| #[trigger] boundaries.project.ensures((&key,), actual)
                ==> exact_projection(fields, &actual) == Ok(()),
        ensures known_publication(boundaries, fields, explicit, key),
    {
        reveal(known_publication);
    }

    pub(super) fn known_explicit_key_replays_after_blank<'a, A, R, S, I, E, G, C, V, P, T>(
        account: &'a str,
        region: &'a str,
        service: &str,
        id: &'a str,
        blank: &'a str,
        boundaries: &Boundaries<G, C, V, P, T>,
        Ghost(tag): Ghost<CanonicalService>,
        Ghost(key): Ghost<KeyFields<A, R, S, I>>,
    ) where
        G: Fn(&'a str, &'a str, &'a str) -> Option<ElbGeneration>,
        C: Fn(&BorrowedKey<'a>, Option<CanonicalService>) -> ScopeFacts<'a>,
        V: Fn(&'a str) -> bool,
        P: Fn(&BorrowedKey<'a>) -> Parsed<A, R, S, I, E>,
        T: Fn(&KeyFields<A, R, S, I>) -> BorrowedKey<'_>,
        requires
            forall|id: &'a str| #[trigger] boundaries.generation.requires((account, region, id)),
            boundaries_ready(boundaries),
            has_identifier(id, MAX_RESOURCE_ID_BYTES),
            blank_identifier(blank, MAX_RESOURCE_ID_BYTES),
            CanonicalService::explicit_service(service) == Some(tag),
            region.len() <= MAX_REGION_BYTES,
            forall|scope: ScopeFacts<'a>| #[trigger] boundaries.scope.ensures(
                (&exact_fields(account, region, tag, id), Some(tag)), scope)
                ==> scope_outcome(&exact_fields(account, region, tag, id), Some(tag), &scope) == Ok(()),
            forall|parsed: Parsed<A, R, S, I, E>|
                #[trigger] boundaries.parse.ensures((&exact_fields(account, region, tag, id),), parsed)
                ==> finished_key(parsed) == Ok(key),
            forall|actual: BorrowedKey| #[trigger] boundaries.project.ensures((&key,), actual)
                ==> exact_projection(&exact_fields(account, region, tag, id), &actual) == Ok(()),
    {
        let first = compose_key(account, region, service, Some(id), boundaries);
        let rejected = compose_key(account, region, service, Some(blank), boundaries);
        let replay = compose_key(account, region, service, Some(id), boundaries);
        proof {
            let fields = &exact_fields(account, region, tag, id);
            establish_known_publication(boundaries, fields, Some(tag), key);
            reveal(publication_matches);
            assert(first == Ok(key));
            assert(projects_exactly(boundaries, fields, key));
            assert(rejected == Err(UnmatchedReason::BlankResourceId));
            assert(replay == first);
        }
    }

    fn rds_snapshot_qualifier_is_not_a_name() {
        proof {
            reveal_strlit("rds:");
            reveal_strlit("rds:Orders");
            vstd::string::is_ascii_spec_bytes("rds:");
            vstd::string::is_ascii_spec_bytes("rds:Orders");
        }
        let nameless = rds_snapshot_name_start("rds:");
        let named = rds_snapshot_name_start("rds:Orders");
        assert(nameless == None);
        assert(named == Some(4));
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn rds_tenant_snapshot_grammar_matches_production() {
        let accepted = rds_tenant_snapshot_path_has_name("Orders:tdb-Example");
        let missing_tenant = rds_tenant_snapshot_path_has_name("Orders");
        let missing_snapshot = rds_tenant_snapshot_path_has_name(":tdb-Example");
        let extra_segment = rds_tenant_snapshot_path_has_name("Orders:tdb-Example:extra");
        let slash_in_name = rds_tenant_snapshot_path_has_name("Orders/extra:tdb-Example");
        let malformed_prefix = malformed_rds_tenant_snapshot("snapshot-tenant-database");
        let adjacent_kind = malformed_rds_tenant_snapshot("snapshot-tenant-database-extra:Orders");
        let adjacent_qualifier = rds_tenant_snapshot_path_has_name("Orders:tdb-Example-extra");
        assert(accepted);
        assert(!missing_tenant);
        assert(!missing_snapshot);
        assert(!extra_segment);
        assert(!slash_in_name);
        assert(malformed_prefix);
        assert(!adjacent_kind);
        assert(adjacent_qualifier);
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn s3express_resource_grammar_matches_production() {
        let access_point = s3express_resource_name_status("accesspoint/example--use1-az4--xa-s3");
        let hyphenated_base_access_point =
            s3express_resource_name_status("accesspoint/owned--a--use1-az4--xa-s3");
        let too_short_access_point = s3express_resource_name_status("accesspoint/ab--use1-az4--xa-s3");
        let too_long_access_point_base = s3express_resource_name_status(
            "accesspoint/abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxy--use1-az4--xa-s3",
        );
        let multi_digit_access_point =
            s3express_resource_name_status("accesspoint/example--use1-az10--xa-s3");
        let local_zone_access_point =
            s3express_resource_name_status("accesspoint/owned--a--usw2-lax1-az1--xa-s3");
        let minimum_length_access_point =
            s3express_resource_name_status("accesspoint/abc--use1-az4--xa-s3");
        let bare_access_point = s3express_resource_name_status("accesspoint/example");
        let wrong_access_point_suffix =
            s3express_resource_name_status("accesspoint/example--use1-az4--x-s3");
        let bucket = s3express_resource_name_status("bucket/owned-a--use1-az4--x-s3");
        let zero_zone_access_point =
            s3express_resource_name_status("accesspoint/example--use1-az0--xa-s3");
        let empty_zone_access_point =
            s3express_resource_name_status("accesspoint/example--use1-az--xa-s3");
        let multi_digit_zone = s3express_resource_name_status("bucket/abc--usw2-az10--x-s3");
        let hyphenated_region_zone = s3express_resource_name_status("bucket/abc--eusc-de1-az2--x-s3");
        let local_zone = s3express_resource_name_status("bucket/abc--usw2-lax1-az1--x-s3");
        let generic_bucket = s3express_resource_name_status("bucket/example");
        let short_base = s3express_resource_name_status("bucket/ab--use1-az4--x-s3");
        let invalid_zone = s3express_resource_name_status("bucket/owned-a--bad-az4--x-s3");
        let malformed_separator = s3express_resource_name_status("bucket/owned-a-use1-az4-x-s3");
        let empty_zone_number = s3express_resource_name_status("bucket/owned-a--use1-az--x-s3");
        let short_region_zone = s3express_resource_name_status("bucket/owned-a--ab1-az4--x-s3");
        let uppercase_region_zone = s3express_resource_name_status("bucket/owned-a--Use1-az4--x-s3");
        let zero_zone_number = s3express_resource_name_status("bucket/owned-a--use1-az0--x-s3");
        let malformed_base_separator = s3express_resource_name_status("bucket/owned-a---use1-az4--x-s3");
        let malformed_suffix_separator = s3express_resource_name_status("bucket/owned-a--use1-az4---x-s3");
        let leading_hyphen_base = s3express_resource_name_status("bucket/-owned-a--use1-az4--x-s3");
        let trailing_hyphen_base = s3express_resource_name_status("bucket/owned-a---use1-az4--x-s3");
        let adjacent_hyphens_in_base = s3express_resource_name_status("bucket/owned--a--use1-az4--x-s3");
        let invented_region_prefix = s3express_resource_name_status("bucket/owned-a--u-s1-az4--x-s3");
        let adjacent_hyphens_in_region = s3express_resource_name_status("bucket/owned-a--use1--lax1-az4--x-s3");
        let uppercase_base = s3express_resource_name_status("bucket/Owned-a--use1-az4--x-s3");
        let empty_name = s3express_resource_name_status("accesspoint/");
        let extra_segment = s3express_resource_name_status("accesspoint/example/object");
        let malformed_colon = s3express_resource_name_status("accesspoint:example");
        let unknown = s3express_resource_name_status("other/example");
        let adjacent_kind = s3express_resource_name_status("accesspointx/example");
        assert(access_point == Some(true));
        assert(hyphenated_base_access_point == Some(true));
        assert(too_short_access_point == Some(false));
        assert(too_long_access_point_base == Some(false));
        assert(multi_digit_access_point == Some(true));
        assert(local_zone_access_point == Some(true));
        assert(minimum_length_access_point == Some(true));
        assert(bare_access_point == Some(false));
        assert(wrong_access_point_suffix == Some(false));
        assert(zero_zone_access_point == Some(false));
        assert(empty_zone_access_point == Some(false));
        assert(bucket == Some(true));
        assert(multi_digit_zone == Some(true));
        assert(hyphenated_region_zone == Some(true));
        assert(local_zone == Some(true));
        assert(generic_bucket == Some(false));
        assert(short_base == Some(false));
        assert(invalid_zone == Some(false));
        assert(malformed_separator == Some(false));
        assert(empty_zone_number == Some(false));
        assert(short_region_zone == Some(false));
        assert(uppercase_region_zone == Some(false));
        assert(zero_zone_number == Some(false));
        assert(malformed_base_separator == Some(false));
        assert(malformed_suffix_separator == Some(false));
        assert(leading_hyphen_base == Some(false));
        assert(trailing_hyphen_base == Some(false));
        assert(adjacent_hyphens_in_base == Some(false));
        assert(invented_region_prefix == Some(false));
        assert(adjacent_hyphens_in_region == Some(false));
        assert(uppercase_base == Some(false));
        assert(empty_name == Some(false));
        assert(extra_segment == Some(false));
        assert(malformed_colon == Some(false));
        assert(unknown == None);
        assert(adjacent_kind == None);
    }

    fn exact_projection_accepts_replay_without_folding_case() {
        proof {
            reveal_strlit("i-0123ABcd");
            reveal_strlit("i-0123abcd");
            assert("i-0123ABcd"@ != "i-0123abcd"@);
        }
        let expected = KeyFields {
            account: "123456789012",
            region: "us-east-1",
            service: "ec2",
            resource_id: "i-0123ABcd",
        };
        let folded = KeyFields {
            account: expected.account,
            region: expected.region,
            service: expected.service,
            resource_id: "i-0123abcd",
        };
        let first = require_exact_projection(&expected, &expected);
        let rejected = require_exact_projection(&expected, &folded);
        let replay = require_exact_projection(&expected, &expected);
        assert(first == Ok(()));
        assert(rejected == Err(UnmatchedReason::InvalidResourceId));
        assert(replay == first);
    }

    pub(super) closed spec fn exact_projection(expected: &BorrowedKey, actual: &BorrowedKey) -> Result<(), UnmatchedReason> {
        if expected.resource_id@ != actual.resource_id@ { Err(UnmatchedReason::InvalidResourceId) }
        else if expected.account@ != actual.account@ { Err(UnmatchedReason::InvalidAccount) }
        else if expected.region@ != actual.region@ { Err(UnmatchedReason::InvalidRegion) }
        else if expected.service@ != actual.service@ { Err(UnmatchedReason::UnknownService) }
        else { Ok(()) }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == exact_projection(expected, actual),))]
fn require_exact_projection(
    expected: &BorrowedKey<'_>,
    actual: &BorrowedKey<'_>,
) -> Result<(), UnmatchedReason> {
    if expected.resource_id != actual.resource_id {
        return Err(UnmatchedReason::InvalidResourceId);
    }
    if expected.account != actual.account {
        return Err(UnmatchedReason::InvalidAccount);
    }
    if expected.region != actual.region {
        return Err(UnmatchedReason::InvalidRegion);
    }
    if expected.service != actual.service {
        return Err(UnmatchedReason::UnknownService);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == exact_fields(account, region, parts.service, parts.resource_id),
))]
fn borrow_key<'a>(account: &'a str, region: &'a str, parts: IdentityParts<'a>) -> BorrowedKey<'a> {
    KeyFields {
        account,
        region,
        service: parts.service.as_str(),
        resource_id: parts.resource_id,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Err(UnmatchedReason::MissingResourceId)) == resource_id.is_none(),
    (result == Err(UnmatchedReason::BlankResourceId)) == (
        resource_id.is_some() && blank_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
    ),
    (result == Err(UnmatchedReason::ResourceIdTooLong)) == (
        resource_id.is_some() && resource_id.unwrap().len() > MAX_RESOURCE_ID_BYTES
    ),
    match resource_id {
        Some(id) if has_identifier(id, MAX_RESOURCE_ID_BYTES) =>
            match CanonicalService::explicit_service(service) {
                Some(_) if region.len() > MAX_REGION_BYTES => result == Err(UnmatchedReason::InvalidRegion),
                Some(tag) => result == Ok(AdmittedKey::Explicit(tag, exact_fields(account, region, tag, id))),
                None if region.len() <= MAX_REGION_BYTES && CanonicalService::shared_elb_label(service) =>
                    result == Ok(AdmittedKey::Shared { account, region, resource_id: id }),
                None => result == Err(UnmatchedReason::UnknownService),
            },
        _ => true,
    },
    result.is_ok() ==> resource_id.is_some()
        && has_identifier(resource_id.unwrap(), MAX_RESOURCE_ID_BYTES)
        && region.len() <= MAX_REGION_BYTES,
))]
fn admit_key<'a>(
    account: &'a str,
    region: &'a str,
    service: &str,
    resource_id: Option<&'a str>,
) -> Result<AdmittedKey<'a>, UnmatchedReason> {
    let Some(id) = resource_id else {
        return Err(UnmatchedReason::MissingResourceId);
    };
    let explicit = canonical_service(service);
    match identity_decision(explicit, Some(id), MAX_RESOURCE_ID_BYTES) {
        Ok(parts) => {
            check_region_size(region.len(), MAX_REGION_BYTES)?;
            Ok(AdmittedKey::Explicit(
                parts.service,
                borrow_key(account, region, parts),
            ))
        }
        Err(UnmatchedReason::UnknownService)
            if region.len() <= MAX_REGION_BYTES && is_shared_elb_label(service) =>
        {
            Ok(AdmittedKey::Shared {
                account,
                region,
                resource_id: id,
            })
        }
        Err(reason) => Err(reason),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn scope_outcome(
        fields: &BorrowedKey, explicit: Option<CanonicalService>, scope: &ScopeFacts,
    ) -> Result<(), UnmatchedReason> {
        if fields.account.len() == 0 { Err(UnmatchedReason::MissingAccount) }
        else if !scope.account_valid { Err(UnmatchedReason::InvalidAccount) }
        else if fields.region.len() == 0 { Err(UnmatchedReason::MissingRegion) }
        else if !scope.region_valid { Err(UnmatchedReason::InvalidRegion) }
        else if let Some(service) = explicit {
            match scope.arn {
                ArnScope::Opaque => Ok(()),
                ArnScope::Unlisted { partition, missing_namespace }
                    if !missing_namespace && !is_aws_partition(partition) => Ok(()),
                ArnScope::Elb(Some(ElbGeneration::Classic)) if service == CanonicalService::ElasticLoadBalancing => Ok(()),
                ArnScope::Elb(Some(ElbGeneration::V2)) if service == CanonicalService::ElasticLoadBalancingV2 => Ok(()),
                ArnScope::Malformed | ArnScope::AmbiguousS3Resource => Err(UnmatchedReason::UnknownService),
                ArnScope::Native(native) if service.label()@ == native.service.label()@
                    && native.name_present
                    && partition_scope(native.partition, fields.region, native.region_area) =>
                    native_fields_outcome(fields.account, fields.region, native.account, native.region,
                        native.account_allowed, native.region_allowed),
                _ => Err(UnmatchedReason::UnknownService),
            }
        } else { Ok(()) }
    }

    closed spec fn is_aws_partition(partition: &str) -> bool {
        let bytes = partition.spec_bytes();
        partition@ == "aws"@ || (bytes.len() >= 4
            && bytes[0] == b'a' && bytes[1] == b'w' && bytes[2] == b's' && bytes[3] == b'-')
    }

    closed spec fn native_fields_outcome(
        account: &str, region: &str, arn_account: &str, arn_region: &str,
        account_allowed: bool, region_allowed: bool,
    ) -> Result<(), UnmatchedReason> {
        if account_allowed && region_allowed
            && (arn_account.len() == 0 || arn_account@ == account@)
            && (arn_region.len() == 0 || (region@ != "global"@ && arn_region@ == region@)) {
            Ok(())
        } else { Err(UnmatchedReason::UnknownService) }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scope_outcome(fields, explicit, scope),))]
fn require_scope(
    fields: &BorrowedKey<'_>,
    explicit: Option<CanonicalService>,
    scope: &ScopeFacts<'_>,
) -> Result<(), UnmatchedReason> {
    validate_scope(
        fields.account.len(),
        scope.account_valid,
        fields.region.len(),
        scope.region_valid,
    )?;
    let Some(service) = explicit else {
        return Ok(());
    };
    match scope.arn {
        ArnScope::Opaque => Ok(()),
        ArnScope::Unlisted {
            partition,
            missing_namespace,
        } if !missing_namespace && !aws_partition(partition) => Ok(()),
        ArnScope::Elb(generation) => match elb_generation(service) {
            Some(expected) => require_elb_scope(expected, generation),
            None => Err(UnmatchedReason::UnknownService),
        },
        ArnScope::Native(native)
            if native.name_present
                && same_service(service, native.service)
                && arn_partition_matches(native.partition, fields.region, native.region_area) =>
        {
            require_native_fields(
                fields.account,
                fields.region,
                native.account,
                native.region,
                native.account_allowed,
                native.region_allowed,
            )
        }
        ArnScope::Unlisted { .. }
        | ArnScope::Malformed
        | ArnScope::AmbiguousS3Resource
        | ArnScope::Native(_) => Err(UnmatchedReason::UnknownService),
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left.label()@ == right.label()@),))]
fn same_service(left: CanonicalService, right: CanonicalService) -> bool {
    left.as_str() == right.as_str()
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == is_aws_partition(partition),))]
fn aws_partition(partition: &str) -> bool {
    let bytes = partition.as_bytes();
    partition == "aws"
        || (bytes.first() == Some(&b'a')
            && bytes.get(1) == Some(&b'w')
            && bytes.get(2) == Some(&b's')
            && bytes.get(3) == Some(&b'-'))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    explicit == Some(CanonicalService::S3)
        && s3express_directory_zone_mismatch_arn(fields.resource_id)
        ==> malformed_arn_scope(result),
))]
pub(super) fn inspect_arn<'a>(
    fields: &BorrowedKey<'a>,
    explicit: Option<CanonicalService>,
) -> ArnScope<'a> {
    let Some(service) = explicit else {
        return ArnScope::Opaque;
    };
    if elb_generation(service).is_some() && has_arn_prefix(fields.resource_id) {
        return ArnScope::Elb(scoped_elb_generation(
            fields.account,
            fields.region,
            fields.resource_id,
        ));
    }
    inspect_non_elb_arn(fields.resource_id, fields.region)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    s3express_directory_zone_mismatch_arn(resource_id) ==> malformed_arn_scope(result),
))]
fn inspect_non_elb_arn<'a>(resource_id: &'a str, region: &'a str) -> ArnScope<'a> {
    let Some(arn) = resource_id.strip_prefix("arn:") else {
        return ArnScope::Opaque;
    };
    let mut fields = arn.splitn(5, ':');
    let Some(partition) = fields.next().filter(|partition| !partition.is_empty()) else {
        return ArnScope::Malformed;
    };
    let namespace = fields.next();
    if namespace == Some("elasticloadbalancing") {
        return ArnScope::Elb(None);
    }
    let Some(service) = namespace.and_then(arn_service) else {
        return ArnScope::Unlisted {
            partition,
            missing_namespace: namespace == Some("") && fields.nth(2).is_some(),
        };
    };
    let (Some(arn_region), Some(arn_account), Some(resource)) =
        (fields.next(), fields.next(), fields.next())
    else {
        return ArnScope::Malformed;
    };
    let s3express_namespace = namespace == Some("s3express");
    let s3express_resource = if s3express_namespace {
        s3express_resource_name_status(resource)
    } else {
        None
    };
    if s3express_namespace && (arn_region.is_empty() || arn_account.is_empty()) {
        return ArnScope::Malformed;
    }
    if s3express_resource == Some(false)
        || (s3express_resource == Some(true) && !directory_zone_in_region(resource, arn_region))
    {
        return ArnScope::Malformed;
    }
    if service == CanonicalService::Rds && malformed_rds_tenant_snapshot(resource) {
        return ArnScope::Malformed;
    }
    if service == CanonicalService::S3
        && arn_region.is_empty()
        && arn_account.is_empty()
        && unscoped_s3_name_collision(resource)
    {
        return ArnScope::AmbiguousS3Resource;
    }
    let name_present = if s3express_namespace {
        s3express_resource == Some(true)
    } else {
        native_resource_has_name(service, resource)
    };
    let region_allowed = if arn_region.is_empty() {
        allows_omitted_region(service, resource, arn_account)
    } else {
        service != CanonicalService::CloudFront || !resource.starts_with("distribution/")
    };
    let account_allowed =
        !arn_account.is_empty() || allows_omitted_account(service, resource, arn_region);
    let region_area = region.rsplitn(3, '-').nth(2).unwrap_or_default();
    ArnScope::Native(NativeScope {
        service,
        account: arn_account,
        region: arn_region,
        partition,
        region_area,
        name_present,
        account_allowed,
        region_allowed,
    })
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == native_fields_outcome(account, region, arn_account, arn_region, account_allowed, region_allowed),
))]
fn require_native_fields(
    account: &str,
    region: &str,
    arn_account: &str,
    arn_region: &str,
    account_allowed: bool,
    region_allowed: bool,
) -> Result<(), UnmatchedReason> {
    if account_allowed
        && region_allowed
        && (arn_account.is_empty() || arn_account == account)
        && (arn_region.is_empty() || (region != "global" && arn_region == region))
    {
        Ok(())
    } else {
        Err(UnmatchedReason::UnknownService)
    }
}

fn arn_service(namespace: &str) -> Option<CanonicalService> {
    use CanonicalService as Service;

    Some(match namespace {
        "ec2" => Service::Ec2,
        "s3" | "s3express" => Service::S3,
        "rds" => Service::Rds,
        "dynamodb" => Service::DynamoDb,
        "lambda" => Service::Lambda,
        "cloudfront" => Service::CloudFront,
        "elasticache" => Service::Elasticache,
        "ecs" => Service::Ecs,
        "eks" => Service::Eks,
        "cloudwatch" => Service::CloudWatch,
        "redshift" => Service::Redshift,
        "kinesis" => Service::Kinesis,
        "sqs" => Service::Sqs,
        "sns" => Service::Sns,
        "elasticfilesystem" => Service::Efs,
        "fsx" => Service::Fsx,
        "glue" => Service::Glue,
        "route53" => Service::Route53,
        "es" => Service::OpenSearch,
        _ => return None,
    })
}

macro_rules! partition_areas {
    ($($partition:tt => [$($area:tt),+]),+ $(,)?) => {
        #[cfg(inventory_verus)]
        verus! {
            closed spec fn partition_scope(partition: &str, region: &str, area: &str) -> bool {
                $((partition@ == $partition@ && (region@ == "global"@ || $(area@ == $area@)||+)))||+
            }
        }

        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result == partition_scope(partition, region, area),
        ))]
        fn arn_partition_matches(partition: &str, region: &str, area: &str) -> bool {
            let global = region == "global";
            $((partition == $partition && (global || $(area == $area)||+)))||+
        }
    };
}

partition_areas! {
    "aws" => ["af", "ap", "ca", "eu", "il", "me", "mx", "sa", "us"],
    "aws-cn" => ["cn"],
    "aws-us-gov" => ["us-gov"],
    "aws-iso" => ["us-iso"],
    "aws-iso-b" => ["us-isob"],
    "aws-iso-e" => ["eu-isoe"],
    "aws-iso-f" => ["us-isof"],
    "aws-eusc" => ["eusc-de"],
}

fn native_resource_has_name(service: CanonicalService, resource: &str) -> bool {
    if service == CanonicalService::S3 {
        return s3_resource_has_name(resource);
    }
    let Some((kind, path)) = resource.split_once(['/', ':']) else {
        return service != CanonicalService::Rds
            && !is_named_kind(service, resource)
            && has_native_name(service, resource);
    };
    if !has_native_name(service, kind) {
        return false;
    }
    let colon = resource.as_bytes().get(kind.len()) == Some(&b':');
    match service {
        CanonicalService::Rds => colon && rds_resource_has_name(kind, path),
        CanonicalService::Ec2 if is_named_kind(service, kind) => {
            !colon && native_name_segment(service, path)
        }
        CanonicalService::Lambda if is_named_kind(service, kind) => {
            colon && lambda_resource_has_name(kind, path)
        }
        CanonicalService::Ec2
        | CanonicalService::S3
        | CanonicalService::DynamoDb
        | CanonicalService::Lambda
        | CanonicalService::ElasticLoadBalancing
        | CanonicalService::ElasticLoadBalancingV2
        | CanonicalService::CloudFront
        | CanonicalService::Elasticache
        | CanonicalService::Ecs
        | CanonicalService::Eks
        | CanonicalService::CloudWatch
        | CanonicalService::Redshift
        | CanonicalService::Kinesis
        | CanonicalService::Sqs
        | CanonicalService::Sns
        | CanonicalService::Efs
        | CanonicalService::Fsx
        | CanonicalService::Glue
        | CanonicalService::Route53
        | CanonicalService::OpenSearch => path
            .split(['/', ':'])
            .all(|name| has_native_name(service, name)),
    }
}

fn rds_resource_has_name(kind: &str, path: &str) -> bool {
    let name = match kind {
        "og" => Some(match path.strip_prefix("default:") {
            Some(name) => name,
            None => path,
        }),
        "snapshot" | "cluster-snapshot" => path
            .strip_prefix("awsbackup:")
            .or_else(|| rds_snapshot_name_start(path).and_then(|start| path.get(start..))),
        "snapshot-tenant-database" => {
            return rds_tenant_snapshot_path_has_name(path);
        }
        _ => Some(path),
    };
    name.is_some_and(|item_name| native_name_segment(CanonicalService::Rds, item_name))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(path => ensures
    result == rds_tenant_snapshot_path_has_name_spec(path),
))]
fn rds_tenant_snapshot_path_has_name(path: &str) -> bool {
    let Some((snapshot, tenant_database)) = path.split_once(':') else {
        return false;
    };
    native_name_segment(CanonicalService::Rds, snapshot)
        && native_name_segment(CanonicalService::Rds, tenant_database)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn malformed_rds_tenant_snapshot(resource: &str) -> bool {
    if resource == "snapshot-tenant-database" {
        return true;
    }
    if let Some(path) = resource.strip_prefix("snapshot-tenant-database:") {
        return !rds_tenant_snapshot_path_has_name(path);
    }
    resource.starts_with("snapshot-tenant-database/")
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == s3express_resource_name_status_spec(resource),
))]
fn s3express_resource_name_status(resource: &str) -> Option<bool> {
    if resource.is_empty()
        || resource.starts_with("bucket:")
        || resource.starts_with("accesspoint:")
    {
        return Some(false);
    }
    let (kind, name) = match resource.split_once('/') {
        Some(parts) => parts,
        None => (resource, ""),
    };
    match kind {
        "bucket" => Some(has_directory_bucket_name(resource)),
        "accesspoint" => Some(valid_directory_access_point(name)),
        _ => None,
    }
}

fn s3_resource_has_name(resource: &str) -> bool {
    let service = CanonicalService::S3;
    if let Some(path) = s3_access_point_path(resource) {
        return match path.split_once('/') {
            Some((name, suffix)) => {
                native_name_segment(service, name)
                    && suffix
                        .strip_prefix("object/")
                        .is_some_and(|key| has_native_name(service, key))
            }
            None => native_name_segment(service, path),
        };
    }
    match resource.split_once('/') {
        Some(("storage-lens", name)) => native_name_segment(service, name),
        Some((bucket, key)) => {
            native_name_segment(service, bucket) && has_native_name(service, key)
        }
        None => native_name_segment(service, resource),
    }
}

fn lambda_resource_has_name(kind: &str, path: &str) -> bool {
    let service = CanonicalService::Lambda;
    match (kind, path.split_once(':')) {
        ("function", Some((name, qualifier))) => {
            native_name_segment(service, name)
                && (qualifier == "$LATEST"
                    || (!qualifier.is_empty()
                        && qualifier.bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
                        })))
        }
        ("layer", Some((name, version))) => {
            native_name_segment(service, name)
                && !version.is_empty()
                && version.bytes().all(|byte| byte.is_ascii_digit())
        }
        (_, None) => native_name_segment(service, path),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == valid_native_segment(name),
))]
fn native_name_segment(service: CanonicalService, name: &str) -> bool {
    !name.contains(['/', ':']) && has_native_name(service, name)
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn first_byte(bytes: Seq<u8>, target: u8, index: int) -> int
        recommends 0 <= index <= bytes.len(),
        decreases bytes.len() - index,
    {
        if index < bytes.len() && bytes[index] != target {
            first_byte(bytes, target, index + 1)
        } else {
            index
        }
    }

    closed spec fn excludes_byte(bytes: Seq<u8>, target: u8, index: int) -> bool
        recommends 0 <= index <= bytes.len(),
        decreases bytes.len() - index,
    {
        if index < bytes.len() {
            bytes[index] != target && excludes_byte(bytes, target, index + 1)
        } else {
            true
        }
    }

    closed spec fn valid_native_segment(segment: &str) -> bool {
        let bytes = segment.spec_bytes();
        first_byte(bytes, b'/', 0) == bytes.len()
            && first_byte(bytes, b':', 0) == bytes.len()
            && has_identifier(segment, MAX_RESOURCE_ID_BYTES)
    }

    closed spec fn rds_tenant_snapshot_path_has_name_spec(path: &str) -> bool {
        let bytes = path.spec_bytes();
        let separator = first_byte(bytes, b':', 0);
        if separator == 0 || separator + 1 >= bytes.len() {
            false
        } else {
            let snapshot = path.subrange(0, separator);
            let tenant_database = path.subrange(separator + 1, bytes.len() as int);
            first_byte(bytes, b':', separator + 1) == bytes.len()
                && valid_native_segment(snapshot)
                && valid_native_segment(tenant_database)
        }
    }

    closed spec fn lowercase_ascii_bytes(bytes: Seq<u8>, start: int, end: int) -> bool
        recommends 0 <= start <= end <= bytes.len(),
        decreases end - start,
    {
        if start < end {
            b'a' <= bytes[start] <= b'z'
                && lowercase_ascii_bytes(bytes, start + 1, end)
        } else {
            true
        }
    }

    closed spec fn digit_bytes(bytes: Seq<u8>, start: int, end: int) -> bool
        recommends 0 <= start <= end <= bytes.len(),
        decreases end - start,
    {
        if start < end {
            b'0' <= bytes[start] <= b'9'
                && digit_bytes(bytes, start + 1, end)
        } else {
            true
        }
    }

    closed spec fn directory_bucket_region_code_bytes(bytes: Seq<u8>, start: int, end: int) -> bool
        recommends 0 <= start <= end <= bytes.len(),
        decreases end - start,
    {
        if start < end {
            let byte = bytes[start];
            (b'a' <= byte <= b'z' || b'0' <= byte <= b'9' || byte == b'-')
                && (byte != b'-' || (start > 0 && start + 1 < end && bytes[start - 1] != b'-'))
                && directory_bucket_region_code_bytes(bytes, start + 1, end)
        } else {
            true
        }
    }

    closed spec fn directory_base_bytes(bytes: Seq<u8>, index: int, access_point: bool) -> bool
        recommends 0 <= index <= bytes.len(),
        decreases bytes.len() - index,
    {
        if index < bytes.len() {
            let byte = bytes[index];
            (b'a' <= byte <= b'z' || b'0' <= byte <= b'9' || byte == b'-')
                && (access_point || byte != b'-' || (index > 0 && bytes[index - 1] != b'-'))
                && directory_base_bytes(bytes, index + 1, access_point)
        } else {
            true
        }
    }

    closed spec fn directory_base_name_spec(name: &str, access_point: bool) -> bool {
        let bytes = name.spec_bytes();
        if 3 <= bytes.len() <= (if access_point { 50 } else { 63 }) {
            let first = bytes[0];
            let last = bytes[bytes.len() - 1];
            directory_base_bytes(bytes, 0, access_point)
                && (b'a' <= first <= b'z' || b'0' <= first <= b'9')
                && (b'a' <= last <= b'z' || b'0' <= last <= b'9')
        } else {
            false
        }
    }

    closed spec fn zone_id_separator(bytes: Seq<u8>, index: int) -> int
        recommends 0 <= index <= bytes.len(),
        decreases bytes.len() - index,
    {
        if index + 2 < bytes.len()
            && bytes[index] == b'-'
            && bytes[index + 1] == b'a'
            && bytes[index + 2] == b'z' {
            index
        } else if index + 2 < bytes.len() {
            zone_id_separator(bytes, index + 1)
        } else {
            bytes.len()
        }
    }

    closed spec fn directory_bucket_zone_name_spec(zone: &str) -> bool {
        let bytes = zone.spec_bytes();
        let separator = zone_id_separator(bytes, 0);
        if 4 <= separator && separator + 3 < bytes.len() {
            directory_bucket_region_code_bytes(bytes, 0, separator)
                && b'a' <= bytes[0] <= b'z'
                && b'a' <= bytes[1] <= b'z'
                && b'0' <= bytes[separator - 1] <= b'9'
                && b'1' <= bytes[separator + 3] <= b'9'
                && digit_bytes(bytes, separator + 4, bytes.len())
        } else {
            false
        }
    }

    closed spec fn last_double_hyphen(bytes: Seq<u8>, index: int) -> int
        recommends 0 <= index <= bytes.len(),
        decreases bytes.len() - index,
    {
        if index + 1 < bytes.len() {
            let later = last_double_hyphen(bytes, index + 1);
            if later >= 0 {
                later
            } else if bytes[index] == b'-' && bytes[index + 1] == b'-' {
                index
            } else {
                -1
            }
        } else {
            -1
        }
    }

    closed spec fn last_byte(bytes: Seq<u8>, target: u8, index: int) -> int
        recommends 0 <= index <= bytes.len(),
        decreases bytes.len() - index,
    {
        if index < bytes.len() {
            let later = last_byte(bytes, target, index + 1);
            if later >= 0 {
                later
            } else if bytes[index] == target {
                index
            } else {
                -1
            }
        } else {
            -1
        }
    }

    closed spec fn directory_zone_code_matches(zone: &str, prefix: &str, ordinal: &str) -> bool {
        let bytes = zone.spec_bytes();
        let prefix_len = prefix.spec_bytes().len();
        let ordinal_len = ordinal.spec_bytes().len();
        prefix_len + ordinal_len < bytes.len()
            && zone.subrange(0, prefix_len)@ == prefix@
            && zone.subrange(prefix_len, prefix_len + ordinal_len)@ == ordinal@
            && bytes[prefix_len + ordinal_len] == b'-'
    }

    closed spec fn directory_zone_region_matches(area: &str, ordinal: &str, zone: &str) -> bool {
        if area@ == "us-east"@ { directory_zone_code_matches(zone, "use", ordinal) }
        else if area@ == "us-west"@ { directory_zone_code_matches(zone, "usw", ordinal) }
        else if area@ == "ca-central"@ { directory_zone_code_matches(zone, "cac", ordinal) }
        else if area@ == "ca-west"@ { directory_zone_code_matches(zone, "caw", ordinal) }
        else if area@ == "mx-central"@ { directory_zone_code_matches(zone, "mxc", ordinal) }
        else if area@ == "af-south"@ { directory_zone_code_matches(zone, "afs", ordinal) }
        else if area@ == "ap-east"@ { directory_zone_code_matches(zone, "ape", ordinal) }
        else if area@ == "ap-northeast"@ { directory_zone_code_matches(zone, "apne", ordinal) }
        else if area@ == "ap-south"@ { directory_zone_code_matches(zone, "aps", ordinal) }
        else if area@ == "ap-southeast"@ { directory_zone_code_matches(zone, "apse", ordinal) }
        else if area@ == "eu-central"@ { directory_zone_code_matches(zone, "euc", ordinal) }
        else if area@ == "eu-north"@ { directory_zone_code_matches(zone, "eun", ordinal) }
        else if area@ == "eu-south"@ { directory_zone_code_matches(zone, "eus", ordinal) }
        else if area@ == "eu-west"@ { directory_zone_code_matches(zone, "euw", ordinal) }
        else if area@ == "il-central"@ { directory_zone_code_matches(zone, "ilc", ordinal) }
        else if area@ == "me-central"@ { directory_zone_code_matches(zone, "mec", ordinal) }
        else if area@ == "me-south"@ { directory_zone_code_matches(zone, "mes", ordinal) }
        else if area@ == "sa-east"@ { directory_zone_code_matches(zone, "sae", ordinal) }
        else if area@ == "cn-north"@ { directory_zone_code_matches(zone, "cnn", ordinal) }
        else if area@ == "cn-northwest"@ { directory_zone_code_matches(zone, "cnnw", ordinal) }
        else if area@ == "us-gov-east"@ { directory_zone_code_matches(zone, "usge", ordinal) }
        else if area@ == "us-gov-west"@ { directory_zone_code_matches(zone, "usgw", ordinal) }
        else if area@ == "eusc-de-east"@ { directory_zone_code_matches(zone, "eusc-de", ordinal) }
        else { false }
    }

    closed spec fn directory_zone_in_region_spec(resource: &str, region: &str) -> bool {
        let region_bytes = region.spec_bytes();
        let region_separator = last_byte(region_bytes, b'-', 0);
        let resource_bytes = resource.spec_bytes();
        let suffix_separator = last_double_hyphen(resource_bytes, 0);
        if region_separator < 0 || suffix_separator < 0 {
            false
        } else {
            let before_suffix = resource.subrange(0, suffix_separator);
            let zone_separator = last_double_hyphen(before_suffix.spec_bytes(), 0);
            if zone_separator < 0 {
                false
            } else {
                let area = region.subrange(0, region_separator);
                let ordinal = region.subrange(region_separator + 1, region_bytes.len() as int);
                let zone = before_suffix.subrange(zone_separator + 2, before_suffix.spec_bytes().len() as int);
                directory_zone_region_matches(area, ordinal, zone)
            }
        }
    }

    closed spec fn malformed_arn_scope<'a>(scope: ArnScope<'a>) -> bool {
        match scope {
            ArnScope::Malformed => true,
            _ => false,
        }
    }

    closed spec fn s3express_directory_zone_mismatch_arn(resource_id: &str) -> bool {
        let bytes = resource_id.spec_bytes();
        if bytes.len() < 4 || resource_id.subrange(0, 4)@ != "arn:"@ {
            false
        } else {
            let arn = resource_id.subrange(4, bytes.len() as int);
            let arn_bytes = arn.spec_bytes();
            let partition_end = first_byte(arn_bytes, b':', 0);
            if partition_end == arn_bytes.len() {
                false
            } else {
                let namespace_start = partition_end + 1;
                let namespace_end = first_byte(arn_bytes, b':', namespace_start);
                if namespace_end == arn_bytes.len() {
                    false
                } else {
                    let region_start = namespace_end + 1;
                    let region_end = first_byte(arn_bytes, b':', region_start);
                    if region_end == arn_bytes.len() {
                        false
                    } else {
                        let account_start = region_end + 1;
                        let account_end = first_byte(arn_bytes, b':', account_start);
                        if account_end == arn_bytes.len() {
                            false
                        } else {
                            let resource_start = account_end + 1;
                            let namespace = arn.subrange(namespace_start, namespace_end);
                            let region = arn.subrange(region_start, region_end);
                            let resource = arn.subrange(resource_start, arn_bytes.len() as int);
                            namespace@ == "s3express"@
                                && s3express_resource_name_status_spec(resource) == Some(true)
                                && !directory_zone_in_region_spec(resource, region)
                        }
                    }
                }
            }
        }
    }

    closed spec fn directory_bucket_name_spec(name: &str) -> bool {
        let bytes = name.spec_bytes();
        if 6 <= bytes.len() <= 63
            && name.subrange(0, 4) != "xn--"@
            && (bytes.len() < 7 || name.subrange(0, 7) != "sthree-"@)
            && (bytes.len() < 13 || name.subrange(0, 13) != "amzn-s3-demo-"@)
            && name.subrange(bytes.len() as int - 6, bytes.len() as int) == "--x-s3"@
        {
            let prefix = name.subrange(0, bytes.len() as int - 6);
            let prefix_bytes = prefix.spec_bytes();
            let separator = last_double_hyphen(prefix_bytes, 0);
            if 3 <= separator && separator + 2 < prefix_bytes.len() {
                let base = prefix.subrange(0, separator);
                let zone = prefix.subrange(separator + 2, prefix_bytes.len() as int);
                directory_base_name_spec(base, false)
                    && directory_bucket_zone_name_spec(zone)
            } else {
                false
            }
        } else {
            false
        }
    }

    closed spec fn directory_bucket_resource_name_spec(resource: &str) -> bool {
        let bytes = resource.spec_bytes();
        if bytes.len() >= 7 && resource.subrange(0, 7)@ == "bucket/"@ {
            directory_bucket_name_spec(resource.subrange(7, bytes.len() as int))
        } else {
            false
        }
    }

    closed spec fn directory_access_point_spec(name: &str) -> bool {
        let bytes = name.spec_bytes();
        if bytes.len() >= 7 && name.subrange(bytes.len() as int - 7, bytes.len() as int)@ == "--xa-s3"@ {
            let prefix = name.subrange(0, bytes.len() as int - 7);
            let end = prefix.spec_bytes().len() as int;
            let sep = last_double_hyphen(prefix.spec_bytes(), 0);
            &&& 3 <= sep <= 50
            &&& sep + 2 < end
            &&& directory_base_name_spec(prefix.subrange(0, sep), true)
            &&& directory_bucket_zone_name_spec(prefix.subrange(sep + 2, end))
        } else {
            false
        }
    }


    closed spec fn s3express_resource_name_status_spec(resource: &str) -> Option<bool> {
        let bytes = resource.spec_bytes();
        if bytes.len() == 0
            || (bytes.len() >= 7 && resource.subrange(0, 7)@ == "bucket:"@)
            || (bytes.len() >= 12 && resource.subrange(0, 12)@ == "accesspoint:"@) {
            Some(false)
        } else {
            let separator = first_byte(bytes, b'/', 0);
            let kind = resource.subrange(0, separator);
            if kind@ == "bucket"@ {
                Some(directory_bucket_resource_name_spec(resource))
            } else if kind@ == "accesspoint"@ {
                if separator == bytes.len() {
                    Some(false)
                } else {
                    let name = resource.subrange(separator + 1, bytes.len() as int);
                    Some(first_byte(bytes, b'/', separator + 1) == bytes.len()
                        && directory_access_point_spec(name))
                }
            } else {
                None
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(start => ensures
    start == if path.spec_bytes().len() >= 4
        && path.spec_bytes()[0] == b'r' && path.spec_bytes()[1] == b'd'
        && path.spec_bytes()[2] == b's' && path.spec_bytes()[3] == b':' {
            if path.spec_bytes().len() == 4 { None } else { Some(4usize) }
        } else { Some(0usize) },
))]
fn rds_snapshot_name_start(path: &str) -> Option<usize> {
    let bytes = path.as_bytes();
    if bytes.first() == Some(&b'r')
        && bytes.get(1) == Some(&b'd')
        && bytes.get(2) == Some(&b's')
        && bytes.get(3) == Some(&b':')
    {
        if bytes.len() == 4 { None } else { Some(4) }
    } else {
        Some(0)
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == directory_access_point_spec(name),
))]
fn valid_directory_access_point(name: &str) -> bool {
    let Some((base, zone)) = name
        .strip_suffix("--xa-s3")
        .and_then(|s| s.rsplit_once("--"))
    else {
        return false;
    };
    (3..=50).contains(&base.len())
        && valid_directory_base(base)
        && valid_directory_bucket_zone_name(zone)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == directory_bucket_name_spec(name),
))]
fn valid_directory_bucket_name(name: &str) -> bool {
    if !(6..=63).contains(&name.len())
        || name.starts_with("xn--")
        || name.starts_with("sthree-")
        || name.starts_with("amzn-s3-demo-")
    {
        return false;
    }
    let Some(prefix) = name.strip_suffix("--x-s3") else {
        return false;
    };
    let Some((base, zone)) = prefix.rsplit_once("--") else {
        return false;
    };
    base.len() >= 3
        && valid_directory_base(base)
        && !base.contains("--")
        && valid_directory_bucket_zone_name(zone)
}

fn valid_directory_base(name: &str) -> bool {
    !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == directory_zone_in_region_spec(resource, region),
))]
fn directory_zone_in_region(resource: &str, region: &str) -> bool {
    let Some((area, ordinal)) = region.rsplit_once('-') else {
        return false;
    };
    let prefix = match area {
        "us-east" => "use",
        "us-west" => "usw",
        "ca-central" => "cac",
        "ca-west" => "caw",
        "mx-central" => "mxc",
        "af-south" => "afs",
        "ap-east" => "ape",
        "ap-northeast" => "apne",
        "ap-south" => "aps",
        "ap-southeast" => "apse",
        "eu-central" => "euc",
        "eu-north" => "eun",
        "eu-south" => "eus",
        "eu-west" => "euw",
        "il-central" => "ilc",
        "me-central" => "mec",
        "me-south" => "mes",
        "sa-east" => "sae",
        "cn-north" => "cnn",
        "cn-northwest" => "cnnw",
        "us-gov-east" => "usge",
        "us-gov-west" => "usgw",
        "eusc-de-east" => "eusc-de",
        _ => return false,
    };
    resource
        .rsplit("--")
        .nth(1)
        .and_then(|zone| zone.strip_prefix(prefix))
        .and_then(|tail| tail.strip_prefix(ordinal))
        .is_some_and(|rest| rest.starts_with('-'))
}

fn valid_directory_bucket_zone_name(zone: &str) -> bool {
    let Some((region_code, zone_number)) = zone.split_once("-az") else {
        return false;
    };
    let region = region_code.as_bytes();
    let Some((&region_number, region_prefix)) = region.split_last() else {
        return false;
    };
    region.len() >= 4
        && region_number.is_ascii_digit()
        && region.first().is_some_and(u8::is_ascii_lowercase)
        && region.get(1).is_some_and(u8::is_ascii_lowercase)
        && region_prefix
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        && !region.windows(2).any(|pair| pair == b"--")
        && zone_number
            .bytes()
            .next()
            .is_some_and(|byte| (b'1'..=b'9').contains(&byte))
        && zone_number.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == directory_bucket_resource_name_spec(resource),
))]
fn has_directory_bucket_name(resource: &str) -> bool {
    resource
        .strip_prefix("bucket/")
        .is_some_and(valid_directory_bucket_name)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == has_identifier(name, MAX_RESOURCE_ID_BYTES),
))]
fn has_native_name(service: CanonicalService, name: &str) -> bool {
    identity_decision(Some(service), Some(name), MAX_RESOURCE_ID_BYTES).is_ok()
}

fn is_named_kind(service: CanonicalService, kind: &str) -> bool {
    use CanonicalService as Service;

    match service {
        Service::Ec2 => matches!(
            kind,
            "image" | "instance" | "snapshot" | "volume" | "vpc" | "subnet" | "security-group"
        ),
        Service::S3 | Service::Rds => false,
        Service::DynamoDb => matches!(
            kind,
            "table" | "global-table" | "backup" | "export" | "import"
        ),
        Service::Lambda => matches!(
            kind,
            "function" | "layer" | "event-source-mapping" | "code-signing-config"
        ),
        Service::CloudFront => matches!(
            kind,
            "distribution" | "streaming-distribution" | "origin-access-control"
        ),
        Service::Elasticache => matches!(
            kind,
            "cluster" | "replicationgroup" | "serverlesscache" | "snapshot" | "user" | "usergroup"
        ),
        Service::Ecs => matches!(
            kind,
            "cluster" | "service" | "task" | "task-definition" | "container-instance"
        ),
        Service::Eks => matches!(kind, "cluster" | "nodegroup" | "addon" | "fargateprofile"),
        Service::CloudWatch => matches!(
            kind,
            "alarm" | "dashboard" | "metric-stream" | "insight-rule"
        ),
        Service::Redshift => matches!(
            kind,
            "cluster" | "snapshot" | "dbuser" | "dbname" | "dbgroup"
        ),
        Service::Kinesis => matches!(kind, "stream"),
        Service::Efs => matches!(kind, "file-system" | "access-point"),
        Service::Fsx => matches!(
            kind,
            "file-system" | "volume" | "backup" | "storage-virtual-machine"
        ),
        Service::Glue => matches!(
            kind,
            "database" | "table" | "job" | "crawler" | "trigger" | "workflow" | "connection"
        ),
        Service::Route53 => matches!(
            kind,
            "hostedzone"
                | "healthcheck"
                | "change"
                | "delegationset"
                | "trafficpolicy"
                | "trafficpolicyinstance"
        ),
        Service::OpenSearch => kind == "domain",
        Service::Sqs
        | Service::Sns
        | Service::ElasticLoadBalancing
        | Service::ElasticLoadBalancingV2 => false,
    }
}

fn allows_omitted_region(service: CanonicalService, resource: &str, arn_account: &str) -> bool {
    match service {
        CanonicalService::CloudFront | CanonicalService::Route53 => true,
        CanonicalService::S3 => arn_account.is_empty() || is_s3_multi_region_access_point(resource),
        CanonicalService::CloudWatch => resource.starts_with("dashboard/"),
        CanonicalService::DynamoDb => resource.starts_with("global-table/"),
        CanonicalService::Rds => resource.starts_with("global-cluster:"),
        CanonicalService::Ec2
        | CanonicalService::Lambda
        | CanonicalService::ElasticLoadBalancing
        | CanonicalService::ElasticLoadBalancingV2
        | CanonicalService::Elasticache
        | CanonicalService::Ecs
        | CanonicalService::Eks
        | CanonicalService::Redshift
        | CanonicalService::Kinesis
        | CanonicalService::Sqs
        | CanonicalService::Sns
        | CanonicalService::Efs
        | CanonicalService::Fsx
        | CanonicalService::Glue
        | CanonicalService::OpenSearch => false,
    }
}

fn s3_access_point_path(resource: &str) -> Option<&str> {
    resource
        .strip_prefix("accesspoint/")
        .or_else(|| resource.strip_prefix("accesspoint:"))
}

fn is_s3_multi_region_access_point(resource: &str) -> bool {
    s3_access_point_path(resource)
        .and_then(|path| path.split('/').next())
        .and_then(|alias| alias.strip_suffix(".mrap"))
        .is_some_and(|name| native_name_segment(CanonicalService::S3, name))
}

fn unscoped_s3_name_collision(resource: &str) -> bool {
    resource.starts_with("accesspoint/") || resource.starts_with("storage-lens/")
}

fn s3_bucket_or_object_resource(resource: &str) -> bool {
    let bucket = resource.split('/').next().unwrap_or_default();
    !bucket.trim().is_empty() && !bucket.contains(':')
}

fn allows_omitted_account(service: CanonicalService, resource: &str, arn_region: &str) -> bool {
    match service {
        CanonicalService::Route53 => true,
        CanonicalService::S3 => arn_region.is_empty() && s3_bucket_or_object_resource(resource),
        CanonicalService::Ec2 => {
            resource.starts_with("image/") || resource.starts_with("snapshot/")
        }
        CanonicalService::Rds
        | CanonicalService::DynamoDb
        | CanonicalService::Lambda
        | CanonicalService::ElasticLoadBalancing
        | CanonicalService::ElasticLoadBalancingV2
        | CanonicalService::CloudFront
        | CanonicalService::Elasticache
        | CanonicalService::Ecs
        | CanonicalService::Eks
        | CanonicalService::CloudWatch
        | CanonicalService::Redshift
        | CanonicalService::Kinesis
        | CanonicalService::Sqs
        | CanonicalService::Sns
        | CanonicalService::Efs
        | CanonicalService::Fsx
        | CanonicalService::Glue
        | CanonicalService::OpenSearch => false,
    }
}
