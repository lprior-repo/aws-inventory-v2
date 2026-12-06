//! Fixture manifest model: plan validation and deterministic resource names.
//! Pure and offline; no AWS access and no CloudFormation.

use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

const MANIFEST_VERSION: u32 = 2;
const TOTAL_LIMIT: usize = 9_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Sfn,
    Lambda,
    Ddb,
    Rules,
}

impl Kind {
    pub(crate) const ALL: [Self; 4] = [Self::Sfn, Self::Lambda, Self::Ddb, Self::Rules];

    /// Lowercase key used in manifests, resource names and flags.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Sfn => "sfn",
            Self::Lambda => "lambda",
            Self::Ddb => "ddb",
            Self::Rules => "rules",
        }
    }

    /// Hard per-kind resource cap.
    pub(crate) fn cap(self) -> usize {
        match self {
            Self::Sfn | Self::Lambda => 9_000,
            Self::Ddb => 1_000,
            Self::Rules => 100,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::Args)]
#[serde(deny_unknown_fields)]
pub(crate) struct Counts {
    /// Step Functions state machines (max 9000).
    #[arg(long, default_value_t = 0)]
    pub(crate) sfn: usize,
    /// Lambda functions (max 9000).
    #[arg(long, default_value_t = 0)]
    pub(crate) lambda: usize,
    /// DynamoDB tables (max 1000).
    #[arg(long, default_value_t = 0)]
    pub(crate) ddb: usize,
    /// EventBridge rules (max 100).
    #[arg(long, default_value_t = 0)]
    pub(crate) rules: usize,
}

impl Counts {
    fn get(&self, kind: Kind) -> usize {
        match kind {
            Kind::Sfn => self.sfn,
            Kind::Lambda => self.lambda,
            Kind::Ddb => self.ddb,
            Kind::Rules => self.rules,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Roles {
    #[serde(deserialize_with = "required_nullable")]
    pub(crate) sfn: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub(crate) lambda: Option<String>,
}

/// Keys must be present in manifests, but their values may be null.
fn required_nullable<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    Option::<String>::deserialize(deserializer)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Manifest {
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) account: String,
    pub(crate) region: String,
    pub(crate) operator_role: String,
    pub(crate) counts: Counts,
    pub(crate) roles: Roles,
}

impl Manifest {
    pub(crate) fn new(
        account: String,
        region: String,
        operator_role: String,
        counts: Counts,
        sfn_role: Option<String>,
        lambda_role: Option<String>,
    ) -> Result<Self> {
        let simple = uuid::Uuid::new_v4().simple().to_string();
        let manifest = Self {
            version: MANIFEST_VERSION,
            id: format!("awsi-bench-{}", simple.chars().take(20).collect::<String>()),
            account,
            region,
            operator_role,
            counts,
            roles: Roles {
                sfn: sfn_role,
                lambda: lambda_role,
            },
        };
        manifest.validate()?;
        Ok(manifest)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.version == 1 {
            bail!("v1 manifests describe CloudFormation fixtures; this tool does not manage them");
        }
        ensure!(
            self.version == MANIFEST_VERSION && is_fixture_id(&self.id),
            "unsupported or invalid fixture manifest"
        );
        ensure!(
            is_account_id(&self.account),
            "account must be a 12-digit AWS account ID"
        );
        ensure!(
            is_commercial_region(&self.region),
            "use a commercial AWS Region, e.g. us-east-1"
        );
        ensure!(
            is_role_name(&self.operator_role),
            "--operator-role must be the fixture's IAM role name, not its path or ARN"
        );
        for kind in Kind::ALL {
            let count = self.count(kind);
            ensure!(
                count <= kind.cap(),
                "--{} must be between 0 and {}",
                kind,
                kind.cap()
            );
        }
        let total = self.total();
        ensure!(
            (1..=TOTAL_LIMIT).contains(&total),
            "plan must contain between 1 and {TOTAL_LIMIT} resources total"
        );
        for kind in [Kind::Sfn, Kind::Lambda] {
            if self.count(kind) > 0 {
                ensure!(
                    self.role(kind)
                        .is_some_and(|role| is_execution_role(role, &self.account)),
                    "--{kind}-role must be an execution role ARN in the fixture account"
                );
            }
        }
        Ok(())
    }

    /// Execution role for a kind; only Step Functions and Lambda have one.
    pub(crate) fn role(&self, kind: Kind) -> Option<&str> {
        match kind {
            Kind::Sfn => self.roles.sfn.as_deref(),
            Kind::Lambda => self.roles.lambda.as_deref(),
            Kind::Ddb | Kind::Rules => None,
        }
    }

    pub(crate) fn count(&self, kind: Kind) -> usize {
        self.counts.get(kind)
    }

    pub(crate) fn total(&self) -> usize {
        Kind::ALL
            .iter()
            .fold(0usize, |sum, &kind| sum.saturating_add(self.count(kind)))
    }

    pub(crate) fn resource_name(&self, kind: Kind, index: usize) -> String {
        format!("{}-{}-{index:05}", self.id, kind.label())
    }

    /// Deterministic names for every resource of a kind, in index order.
    pub(crate) fn resources(&self, kind: Kind) -> impl Iterator<Item = String> + '_ {
        (0..self.count(kind)).map(move |index| self.resource_name(kind, index))
    }
}

fn is_fixture_id(id: &str) -> bool {
    id.strip_prefix("awsi-bench-").is_some_and(|hex| {
        hex.len() == 20
            && hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

fn is_account_id(account: &str) -> bool {
    account.len() == 12 && account.bytes().all(|byte| byte.is_ascii_digit())
}

/// Equivalent to `(?!cn-|us-gov-|us-iso)[a-z]{2}(?:-[a-z]+)+-[0-9]+`.
fn is_commercial_region(region: &str) -> bool {
    if ["cn-", "us-gov-", "us-iso"]
        .iter()
        .any(|prefix| region.starts_with(prefix))
    {
        return false;
    }
    let parts: Vec<&str> = region.split('-').collect();
    let Some((first, rest)) = parts.split_first() else {
        return false;
    };
    let Some((last, middle)) = rest.split_last() else {
        return false;
    };
    let lower = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase());
    first.len() == 2
        && lower(first)
        && !middle.is_empty()
        && middle.iter().all(|part| lower(part))
        && !last.is_empty()
        && last.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_role_name(role: &str) -> bool {
    (1..=64).contains(&role.len()) && role.bytes().all(is_role_name_byte)
}

fn is_role_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_+=,.@-".contains(&byte)
}

/// Equivalent to `arn:aws:iam::{account}:role/[A-Za-z0-9_+=,.@/-]+` with a 256-byte cap.
fn is_execution_role(role: &str, account: &str) -> bool {
    if role.len() > 256 {
        return false;
    }
    let prefix = format!("arn:aws:iam::{account}:role/");
    role.strip_prefix(prefix.as_str()).is_some_and(|path| {
        !path.is_empty()
            && path
                .bytes()
                .all(|byte| is_role_name_byte(byte) || byte == b'/')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Result, anyhow};
    use std::collections::HashSet;

    const ACCOUNT: &str = "123456789012";
    const ID: &str = "awsi-bench-0123456789abcdef0123";
    const LEGACY_JSON: &str = r#"{"version":2,"id":"awsi-bench-0123456789abcdef0123","account":"123456789012","region":"us-east-1","operator_role":"fixture-operator","counts":{"sfn":1,"lambda":0,"ddb":0,"rules":0},"roles":{"sfn":"arn:aws:iam::123456789012:role/bench-sfn","lambda":null}}"#;

    fn sfn_role() -> String {
        format!("arn:aws:iam::{ACCOUNT}:role/bench-sfn")
    }

    fn lambda_role() -> String {
        format!("arn:aws:iam::{ACCOUNT}:role/bench-lambda")
    }

    fn counts(sfn: usize, lambda: usize, ddb: usize, rules: usize) -> Counts {
        Counts {
            sfn,
            lambda,
            ddb,
            rules,
        }
    }

    fn plan(counts: Counts) -> Result<Manifest> {
        Manifest::new(
            ACCOUNT.to_owned(),
            "us-east-1".to_owned(),
            "fixture-operator".to_owned(),
            counts,
            Some(sfn_role()),
            Some(lambda_role()),
        )
    }

    fn fixed(counts: Counts) -> Manifest {
        Manifest {
            version: 2,
            id: ID.to_owned(),
            account: ACCOUNT.to_owned(),
            region: "us-east-1".to_owned(),
            operator_role: "fixture-operator".to_owned(),
            counts,
            roles: Roles {
                sfn: Some(sfn_role()),
                lambda: Some(lambda_role()),
            },
        }
    }

    #[test]
    fn new_generates_fixture_id_shape() -> Result<()> {
        let manifest = plan(counts(1, 0, 0, 0))?;
        assert!(is_fixture_id(&manifest.id));
        assert_eq!(manifest.version, 2);
        Ok(())
    }

    #[test]
    fn resource_names_are_exact_and_deterministic() {
        let manifest = fixed(counts(0, 0, 0, 0));
        assert_eq!(
            manifest.resource_name(Kind::Ddb, 7),
            "awsi-bench-0123456789abcdef0123-ddb-00007"
        );
        let names: Vec<String> = fixed(counts(0, 0, 3, 0)).resources(Kind::Ddb).collect();
        assert_eq!(
            names,
            vec![
                "awsi-bench-0123456789abcdef0123-ddb-00000",
                "awsi-bench-0123456789abcdef0123-ddb-00001",
                "awsi-bench-0123456789abcdef0123-ddb-00002",
            ]
        );
    }

    #[test]
    fn mixed_nine_thousand_names_are_unique_and_counted() -> Result<()> {
        let manifest = plan(counts(4_000, 3_900, 1_000, 100))?;
        assert_eq!(manifest.total(), 9_000);
        let mut seen = HashSet::new();
        for kind in Kind::ALL {
            let names: Vec<String> = manifest.resources(kind).collect();
            assert_eq!(names.len(), manifest.count(kind), "{kind}");
            for name in names {
                assert!(seen.insert(name), "duplicate resource name");
            }
        }
        assert_eq!(seen.len(), 9_000);
        Ok(())
    }

    #[test]
    fn all_sfn_and_all_lambda_nine_thousand_names_are_unique() -> Result<()> {
        for (kind, manifest) in [
            (Kind::Sfn, plan(counts(9_000, 0, 0, 0))?),
            (Kind::Lambda, plan(counts(0, 9_000, 0, 0))?),
        ] {
            let names: HashSet<String> = manifest.resources(kind).collect();
            assert_eq!(names.len(), 9_000, "{kind}");
        }
        Ok(())
    }

    #[test]
    fn caps_are_inclusive_per_kind() -> Result<()> {
        assert!(plan(counts(0, 0, 1_000, 0)).is_ok());
        assert!(plan(counts(0, 0, 0, 100)).is_ok());
        assert!(plan(counts(0, 0, 1_001, 0)).is_err());
        assert!(plan(counts(0, 0, 0, 101)).is_err());
        assert!(plan(counts(9_001, 0, 0, 0)).is_err());
        assert!(plan(counts(0, 9_001, 0, 0)).is_err());
        Ok(())
    }

    #[test]
    fn total_limit_and_empty_plans_are_rejected() {
        assert!(plan(counts(9_000, 1, 0, 0)).is_err());
        assert!(plan(counts(0, 0, 0, 0)).is_err());
    }

    #[test]
    fn roles_are_required_only_for_nonzero_kinds() -> Result<()> {
        let mk = |counts, sfn, lambda| {
            Manifest::new(
                ACCOUNT.to_owned(),
                "us-east-1".to_owned(),
                "fixture-operator".to_owned(),
                counts,
                sfn,
                lambda,
            )
        };
        assert!(mk(counts(0, 0, 1, 0), None, None).is_ok());
        assert!(mk(counts(1, 0, 0, 0), None, None).is_err());
        assert!(
            mk(
                counts(0, 1, 0, 0),
                None,
                Some("arn:aws:iam::999999999999:role/x".to_owned())
            )
            .is_err()
        );

        let manifest = plan(counts(1, 1, 0, 0))?;
        assert_eq!(manifest.role(Kind::Sfn), Some(sfn_role().as_str()));
        assert_eq!(manifest.role(Kind::Lambda), Some(lambda_role().as_str()));
        assert_eq!(manifest.role(Kind::Ddb), None);
        assert_eq!(manifest.role(Kind::Rules), None);
        Ok(())
    }

    #[test]
    fn version_one_manifests_are_rejected_explicitly() -> Result<()> {
        let mut manifest: Manifest = serde_json::from_str(LEGACY_JSON)?;
        manifest.version = 1;
        let err = manifest
            .validate()
            .err()
            .ok_or_else(|| anyhow!("v1 accepted"))?;
        assert!(err.to_string().contains("CloudFormation"));
        Ok(())
    }

    #[test]
    fn manifest_schema_round_trips() -> Result<()> {
        let manifest: Manifest = serde_json::from_str(LEGACY_JSON)?;
        manifest.validate()?;
        assert_eq!(manifest.count(Kind::Sfn), 1);
        assert_eq!(serde_json::to_string(&manifest)?, LEGACY_JSON);
        Ok(())
    }

    #[test]
    fn manifest_guards_reject_bad_schema() -> Result<()> {
        let missing_roles_key = LEGACY_JSON.replace(
            r#","roles":{"sfn":"arn:aws:iam::123456789012:role/bench-sfn","lambda":null}"#,
            "",
        );
        assert!(serde_json::from_str::<Manifest>(&missing_roles_key).is_err());

        let missing_lambda_key = LEGACY_JSON.replace(r#","lambda":null"#, "");
        assert!(serde_json::from_str::<Manifest>(&missing_lambda_key).is_err());

        let extra_count = LEGACY_JSON.replace(r#""rules":0}"#, r#""rules":0,"bogus":0}"#);
        assert!(serde_json::from_str::<Manifest>(&extra_count).is_err());

        let mut manifest: Manifest = serde_json::from_str(LEGACY_JSON)?;
        manifest.version = 3;
        assert!(manifest.validate().is_err());

        assert!(fixed(counts(1, 0, 0, 0)).validate().is_ok());
        let mut bad_id = fixed(counts(1, 0, 0, 0));
        bad_id.id = "awsi-bench-0123456789ABCDEF0123".to_owned();
        assert!(bad_id.validate().is_err());

        let mut region = fixed(counts(1, 0, 0, 0));
        region.region = "cn-north-1".to_owned();
        assert!(region.validate().is_err());
        region.region = "us-gov-west-1".to_owned();
        assert!(region.validate().is_err());

        let mut account = fixed(counts(1, 0, 0, 0));
        account.account = "12345678901".to_owned();
        assert!(account.validate().is_err());

        let mut operator = fixed(counts(1, 0, 0, 0));
        operator.operator_role = "paths/fixture-operator".to_owned();
        assert!(operator.validate().is_err());
        Ok(())
    }
}
