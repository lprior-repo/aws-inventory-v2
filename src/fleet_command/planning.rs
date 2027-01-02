use crate::cli::FleetPlanArgs;
use anyhow::{Result, ensure};
use inventory_fleet_core::{
    BudgetSpec, CredentialSpec, FleetPlan, Host, Partition, PlanSpec, TargetSpec,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(untagged)]
enum Accounts {
    Ids(AccountIds),
    Organization(Organization),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountIds {
    accounts: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Organization {
    #[serde(rename = "Accounts")]
    accounts: Vec<OrganizationAccount>,
    #[serde(rename = "NextToken", default)]
    next_token: Option<String>,
}

#[derive(Deserialize)]
struct OrganizationAccount {
    #[serde(rename = "Id")]
    id: String,
    #[serde(rename = "State", default)]
    state: Option<String>,
    #[serde(rename = "Status", default)]
    status: Option<String>,
}

pub(super) fn build(options: FleetPlanArgs, host: &Host) -> Result<FleetPlan> {
    let bytes = super::read_bounded(&options.accounts, inventory_fleet_core::MAX_PLAN_BYTES)?;
    let accounts = account_ids(&bytes)?;
    ensure!(
        accounts.len() == 1 || options.role_name.is_some(),
        "multi-account generation requires --role-name; a manual plan can instead assign a distinct profile to each account"
    );
    let partition = match options.partition.as_str() {
        "aws" => Partition::Aws,
        "aws-cn" => Partition::AwsCn,
        "aws-us-gov" => Partition::AwsUsGov,
        _ => anyhow::bail!("invalid partition"),
    };
    let budget = match &options.budget {
        Some(path) => {
            let resolved_bytes = super::read_bounded(path, 65_536)?;
            let text = std::str::from_utf8(&resolved_bytes)?;
            toml::from_str(text)?
        }
        None => BudgetSpec::default(),
    };
    let mut targets = Vec::new();
    targets.try_reserve_exact(accounts.len())?;
    for account in accounts {
        let credentials = credentials(&options, partition, &account);
        targets.push(TargetSpec {
            account,
            home_region: options.home_region.clone(),
            partition,
            regions: (!options.regions.is_empty()).then(|| options.regions.clone()),
            credentials,
        });
    }
    Ok(FleetPlan::new(
        PlanSpec {
            version: 1,
            services: options.services,
            budget,
            targets,
        },
        host,
    )?)
}

fn credentials(options: &FleetPlanArgs, partition: Partition, account: &str) -> CredentialSpec {
    match &options.role_name {
        Some(name) => CredentialSpec::Role {
            arn: format!("arn:{}:iam::{account}:role/{name}", partition.as_str()),
            source_profile: options.source_profile.clone(),
            external_id_env: options.external_id_env.clone(),
            session_name: "inventory-fleet".to_owned(),
            duration_seconds: 3600,
        },
        None => match &options.source_profile {
            Some(name) => CredentialSpec::Profile { name: name.clone() },
            None => CredentialSpec::Default,
        },
    }
}

pub(super) fn account_ids(bytes: &[u8]) -> Result<Vec<String>> {
    let text = std::str::from_utf8(bytes)?;
    let accounts = match toml::from_str::<Accounts>(text)? {
        Accounts::Ids(input) => input.accounts,
        Accounts::Organization(page) => {
            ensure!(
                page.next_token.as_ref().is_none_or(String::is_empty),
                "account input has a continuation token; supply the complete account list"
            );
            page.accounts
                .into_iter()
                .filter(|account| {
                    account
                        .state
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .or(account.status.as_deref())
                        == Some("ACTIVE")
                })
                .map(|account| account.id)
                .collect()
        }
    };
    ensure!(
        !accounts.is_empty() && accounts.len() <= inventory_fleet_core::MAX_ACCOUNTS,
        "active account list must contain 1..=100000 targets"
    );
    Ok(accounts)
}
