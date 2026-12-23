#![no_main]
#![forbid(unsafe_code)]

//! Fuzzes the pure assembly of `aws-inventory report` with arbitrary
//! selections: resources of any disposition, stored root-scope rows of any
//! outcome (also of unplanned operations), gaps and orphans. Section scopes
//! are honest, every section the report builds is admitted by the view
//! builder, the status follows the rule, the JSON decodes with the estate
//! conserved (or is refused over its cap, never cut), and the CSV bundle and
//! PDF render or refuse.

#[allow(
    dead_code,
    reason = "the binary uses every item; this target uses some"
)]
#[path = "../../src/query_command"]
mod query_command {
    pub mod decision;
    pub mod library_run;
    pub mod select;
}

#[allow(dead_code, reason = "the shell uses parts this target does not")]
#[path = "../../src/snapshot_command"]
mod snapshot_command {
    pub mod plan;
}

#[allow(
    dead_code,
    reason = "the binary uses every item; this target uses some"
)]
#[path = "../../src/report_command"]
mod report_command {
    pub mod args;
    pub mod decision;
    pub mod estate;
    pub mod render;
    pub mod scopes;
}

use inventory_assessment::{evidence::estate::EstateReason, report::json};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome, ServiceId,
};
use libfuzzer_sys::fuzz_target;
use report_command::{
    decision::{self, Disposition, Reason},
    estate::Selected,
    render::{self, Identity, Report},
    scopes::{Plans, ScopeRow, section_scopes},
};
use std::sync::LazyLock;

const ACCOUNTS: [&str; 3] = ["111111111111", "222222222222", "333333333333"];
const REGIONS: [&str; 2] = ["us-east-1", "eu-west-1"];
const KINDS: [&str; 4] = [
    "AWS::EC2::Instance",
    "AWS::EC2::Volume",
    "AWS::Example::Attachment",
    "AWS::Example::Unplanned",
];
const OPERATIONS: [(&str, &str); 5] = [
    ("ec2", "DescribeInstances"),
    ("ec2", "DescribeInstanceImageMetadata"),
    ("ec2", "DescribeVolumes"),
    ("example", "ListAttachments"),
    ("sts", "GetCallerIdentity"),
];
const OUTCOMES: [ScopeOutcome; 6] = [
    ScopeOutcome::Complete,
    ScopeOutcome::Partial,
    ScopeOutcome::Inaccessible,
    ScopeOutcome::Unsupported,
    ScopeOutcome::Failed,
    ScopeOutcome::Unobserved,
];
const DISPOSITIONS: [Disposition; 4] = [
    Disposition::Deployed,
    Disposition::Excluded,
    Disposition::Unknown,
    Disposition::Unreadable,
];
const IDENTITY: Identity = Identity::Snapshot {
    sha256: [3; 32],
    finished_at_ms: 1_735_689_600_000,
};

fn op(index: usize) -> Option<(ServiceId, OperationId)> {
    let (service, operation) = OPERATIONS.get(index)?;
    Some((
        ServiceId::parse(service).ok()?,
        OperationId::parse(operation).ok()?,
    ))
}

/// Instances: two root operations; volumes: one; attachments: none (an
/// orphan under its parent-bound operation); the fourth kind: no plan.
static PLANS: LazyLock<Option<Plans>> = LazyLock::new(|| {
    let mut plans = Plans::default();
    plans
        .roots
        .insert(Kind::parse(KINDS[0]).ok()?, [op(0)?, op(1)?].into());
    plans
        .roots
        .insert(Kind::parse(KINDS[1]).ok()?, [op(2)?].into());
    plans.fallback.insert(Kind::parse(KINDS[2]).ok()?, op(3)?);
    Some(plans)
});

fn pick<T: Copy>(items: &[T], byte: u8) -> Option<T> {
    items.get(usize::from(byte) % items.len()).copied()
}

fuzz_target!(|data: &[u8]| {
    let Some(plans) = PLANS.as_ref() else {
        return;
    };
    let Some((&shape, rest)) = data.split_first() else {
        return;
    };
    let rows_wanted = usize::from(shape & 0x0f);
    let (row_bytes, resource_bytes) = rest.split_at(rest.len().min(rows_wanted * 3));
    let mut rows = Vec::new();
    for chunk in row_bytes.chunks_exact(3) {
        let (Some(account), Some(index), Some(outcome)) = (
            pick(&ACCOUNTS, chunk[0]),
            Some(usize::from(chunk[1]) % OPERATIONS.len()),
            pick(&OUTCOMES, chunk[2]),
        ) else {
            return;
        };
        let (Ok(account), Ok(region), Some((service, operation))) = (
            AccountId::parse(account),
            Region::parse(REGIONS[usize::from(chunk[0] >> 7)]),
            op(index),
        ) else {
            return;
        };
        rows.push(ScopeRow {
            account,
            region,
            service,
            operation,
            outcome,
        });
    }
    let mut keys = Vec::new();
    let mut dispositions = Vec::new();
    for (index, chunk) in resource_bytes.chunks_exact(2).take(600).enumerate() {
        let (Some(account), Some(kind), Some(disposition)) = (
            pick(&ACCOUNTS, chunk[0]),
            pick(&KINDS[..3], chunk[1]),
            pick(&DISPOSITIONS, chunk[1] >> 2),
        ) else {
            return;
        };
        let key = ResourceKey {
            account: AccountId::parse(account).expect("fixed account"),
            region: Region::parse(REGIONS[usize::from(chunk[0] >> 7)]).expect("fixed region"),
            kind: Kind::parse(kind).expect("fixed kind"),
            id: ResourceId::parse(&format!("r-{index}")).expect("generated id"),
        };
        keys.push(key);
        dispositions.push(disposition);
    }
    let scopes = section_scopes(&rows, &keys, plans).expect("every kind here is planned");
    for scope in &scopes {
        let stored = rows
            .iter()
            .filter(|row| {
                row.account == *scope.key.account()
                    && row.region == *scope.key.region()
                    && row.service == *scope.key.service()
                    && row.operation == *scope.key.operation()
            })
            .collect::<Vec<_>>();
        if scope.outcome == ScopeOutcome::Complete {
            assert!(
                !stored.is_empty()
                    && stored
                        .iter()
                        .all(|row| row.outcome == ScopeOutcome::Complete)
            );
        }
    }
    let mut selected = keys
        .iter()
        .zip(&dispositions)
        .map(|(key, disposition)| Selected {
            key,
            disposition: *disposition,
            reason: EstateReason::NoDeploymentRule,
        })
        .collect::<Vec<_>>();
    selected.sort_unstable_by(|left, right| left.key.cmp(right.key));
    if let Some(reason) = decision::selection_refusal(selected.len(), scopes.len()) {
        assert!(reason == Reason::EmptySelection && selected.is_empty() && scopes.is_empty());
        return;
    }
    let counts = decision::count(selected.iter().map(|item| item.disposition)).expect("small");
    assert_eq!(
        counts.deployed + counts.excluded + counts.unknown + counts.unreadable,
        selected.len()
    );
    let report = Report {
        identity: &IDENTITY,
        catalog_digest: &[5; 32],
        account: None,
        selected: &selected,
        counts,
        scopes: &scopes,
        cost: None,
        queries: None,
    };
    let view =
        render::build_view(&report, render::source_link(&IDENTITY)).expect("admitted section");
    let complete = counts.unknown + counts.unreadable == 0
        && !scopes.is_empty()
        && scopes
            .iter()
            .all(|scope| scope.outcome == ScopeOutcome::Complete);
    match render::render_json(&view, &report).expect("no bug") {
        Ok(bytes) => {
            let text = std::str::from_utf8(&bytes).expect("UTF-8");
            let decoded = json::decode(text).expect("written JSON decodes");
            assert_eq!(decoded.is_green(), complete);
            let estate = &decoded.extensions()["client_report"]["estate"];
            assert_eq!(
                estate["resources"].as_u64(),
                u64::try_from(selected.len()).ok()
            );
            let again = render::render_json(&view, &report)
                .expect("no bug")
                .expect("the same report renders again");
            assert_eq!(again, bytes);
        }
        Err(refusal) => assert_eq!(refusal.reason, Reason::OutputTooLarge),
    }
    let files = render::render_csv(&view, &report)
        .expect("no bug")
        .expect("small bundle");
    assert!(files.len() == 4);
    if shape & 0x80 != 0 && selected.len() < 64 {
        if let Err(refusal) = render::render_pdf(&view, &report).expect("no bug") {
            assert_eq!(refusal.reason, Reason::OutputTooLarge);
        }
    }
});
