use serde::{Deserialize, Serialize};

use crate::{Result, bounds};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Partition {
    #[default]
    Aws,
    AwsCn,
    AwsUsGov,
}

impl Partition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Aws => "aws",
            Self::AwsCn => "aws-cn",
            Self::AwsUsGov => "aws-us-gov",
        }
    }

    pub fn accepts_region(self, region: &str) -> bool {
        if !bounds::region(region) {
            return false;
        }
        match self {
            Self::Aws => {
                !region.starts_with("cn-")
                    && !region.starts_with("us-gov-")
                    && !region.starts_with("us-iso")
                    && !region.starts_with("eu-isoe-")
                    && !region.starts_with("eusc-")
            }
            Self::AwsCn => region.starts_with("cn-"),
            Self::AwsUsGov => region.starts_with("us-gov-"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CredentialSpec {
    #[default]
    Default,
    Profile {
        name: String,
    },
    Role {
        arn: String,
        #[serde(default)]
        source_profile: Option<String>,
        #[serde(default)]
        external_id_env: Option<String>,
        #[serde(default = "session_name")]
        session_name: String,
        #[serde(default = "duration")]
        duration_seconds: u16,
    },
}

fn session_name() -> String {
    "inventory-fleet".into()
}
fn duration() -> u16 {
    3_600
}

impl CredentialSpec {
    pub(crate) fn validate(&self, account: &str, partition: Partition, index: usize) -> Result<()> {
        match self {
            Self::Default => Ok(()),
            Self::Profile { name } => {
                bounds::target(index, bounds::text(name, 256), "profile name")
            }
            Self::Role {
                arn,
                source_profile,
                external_id_env,
                session_name,
                duration_seconds,
            } => {
                bounds::target(
                    index,
                    role_arn(arn, account, partition),
                    "role ARN/account/partition",
                )?;
                bounds::target(
                    index,
                    source_profile
                        .as_ref()
                        .is_none_or(|value| bounds::text(value, 256)),
                    "source profile",
                )?;
                bounds::target(
                    index,
                    external_id_env
                        .as_ref()
                        .is_none_or(|value| bounds::environment(value)),
                    "external-ID environment name",
                )?;
                bounds::target(
                    index,
                    (2..=64).contains(&session_name.len())
                        && session_name.bytes().all(role_character),
                    "role session name",
                )?;
                bounds::target(
                    index,
                    (900..=3_600).contains(duration_seconds),
                    "role duration",
                )
            }
        }
    }

    pub fn source_profile(&self) -> Option<&str> {
        match self {
            Self::Default => None,
            Self::Profile { name } => Some(name),
            Self::Role { source_profile, .. } => source_profile.as_deref(),
        }
    }

    pub fn is_role(&self) -> bool {
        matches!(self, Self::Role { .. })
    }
}

fn role_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"+=,.@_-".contains(&byte)
}

fn role_arn(value: &str, account: &str, partition: Partition) -> bool {
    if value.len() > 2_048 {
        return false;
    }
    let mut parts = value.splitn(6, ':');
    if parts.next() != Some("arn")
        || parts.next() != Some(partition.as_str())
        || parts.next() != Some("iam")
        || parts.next() != Some("")
        || parts.next() != Some(account)
    {
        return false;
    }
    let Some(path) = parts.next().and_then(|value| value.strip_prefix("role/")) else {
        return false;
    };
    // IAM paths allow any printable ASCII except space; only the role name
    // itself is limited to [A-Za-z0-9+=,.@_-].
    let (prefix, name) = path
        .rsplit_once('/')
        .map_or((None, path), |(prefix, name)| (Some(prefix), name));
    path.len() <= 575
        && (1..=64).contains(&name.len())
        && name.bytes().all(role_character)
        && !matches!(name, "." | "..")
        && prefix.is_none_or(|prefix| {
            prefix.len().saturating_add(2) <= 512
                && prefix.split('/').all(|part| {
                    !part.is_empty()
                        && !matches!(part, "." | "..")
                        && part.bytes().all(|byte| (b'!'..=b'~').contains(&byte))
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: &str = "123456789012";

    #[test]
    fn role_arn_accepts_plain_and_path_roles() {
        assert!(role_arn(
            "arn:aws:iam::123456789012:role/deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
        assert!(role_arn(
            "arn:aws:iam::123456789012:role/service/team/deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_refuses_wrong_account() {
        assert!(!role_arn(
            "arn:aws:iam::123456789012:role/deploy-bot",
            "999999999999",
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_refuses_wrong_partition() {
        assert!(!role_arn(
            "arn:aws-cn:iam::123456789012:role/deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_refuses_user_arn() {
        assert!(!role_arn(
            "arn:aws:iam::123456789012:user/deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_refuses_empty_role_name() {
        assert!(!role_arn(
            "arn:aws:iam::123456789012:role/",
            ACCOUNT,
            Partition::Aws,
        ));
        assert!(!role_arn(
            "arn:aws:iam::123456789012:role/service/",
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_boundary_role_name_length() {
        let long = "a".repeat(65);
        assert!(role_arn(
            &format!("arn:aws:iam::{ACCOUNT}:role/{}", "a".repeat(64)),
            ACCOUNT,
            Partition::Aws,
        ));
        assert!(!role_arn(
            &format!("arn:aws:iam::{ACCOUNT}:role/{long}"),
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_refuses_empty_path_segment() {
        assert!(!role_arn(
            "arn:aws:iam::123456789012:role/service//deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn role_arn_refuses_dot_dot_segment() {
        assert!(!role_arn(
            "arn:aws:iam::123456789012:role/../deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
        assert!(!role_arn(
            "arn:aws:iam::123456789012:role/../../deploy-bot",
            ACCOUNT,
            Partition::Aws,
        ));
    }

    #[test]
    fn accepts_region_matches_partition() {
        assert!(Partition::Aws.accepts_region("us-east-1"));
        assert!(Partition::Aws.accepts_region("eu-west-1"));
        assert!(!Partition::Aws.accepts_region("cn-north-1"));
        assert!(!Partition::Aws.accepts_region("us-gov-west-1"));

        assert!(Partition::AwsCn.accepts_region("cn-north-1"));
        assert!(!Partition::AwsCn.accepts_region("us-east-1"));
        assert!(!Partition::AwsCn.accepts_region("us-gov-west-1"));

        assert!(Partition::AwsUsGov.accepts_region("us-gov-west-1"));
        assert!(!Partition::AwsUsGov.accepts_region("us-east-1"));
        assert!(!Partition::AwsUsGov.accepts_region("cn-north-1"));
    }
}
