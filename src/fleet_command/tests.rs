use super::*;
use crate::cli::{Cli, Command};
use anyhow::Context;
use clap::Parser;
use inventory_fleet_core::FleetPlan;

#[test]
fn accounts_input_requires_terminal_pagination_and_active_state() -> Result<()> {
    let ids = planning::account_ids(
        br#"accounts = ["111111111111", "222222222222"]
"#,
    )?;
    assert_eq!(ids, vec!["111111111111", "222222222222"]);
    assert!(
        planning::account_ids(
            br#"NextToken = "continue"
Accounts = [{ Id = "111111111111", State = "ACTIVE" }]
"#
        )
        .is_err()
    );
    let next_ids = planning::account_ids(
        br#"Accounts = [
  { Id = "111111111111", State = "ACTIVE" },
  { Id = "222222222222", State = "SUSPENDED" },
  { Id = "333333333333", Status = "ACTIVE" }
]
"#,
    )?;
    assert_eq!(next_ids, vec!["111111111111", "333333333333"]);
    assert!(
        planning::account_ids(
            br#"accounts = ["111111111111"]
Accounts = [{ Id = "222222222222", State = "ACTIVE" }]
"#
        )
        .is_err()
    );
    assert!(planning::account_ids(br#"{"accounts":["111111111111"]}"#).is_err());
    Ok(())
}

#[test]
fn organizations_list_accounts_entries_with_extra_fields_are_accepted() {
    let ids = planning::account_ids(
        br#"[[Accounts]]
Id = "111111111111"
Arn = "arn:aws:organizations::999999999999:account/o-example/111111111111"
Email = "owner@example.com"
Name = "workload"
State = "ACTIVE"
Status = "ACTIVE"
JoinedMethod = "CREATED"
JoinedTimestamp = "2024-01-01T00:00:00Z"
"#,
    );
    assert!(
        matches!(&ids, Ok(resolved_ids) if resolved_ids == &["111111111111"]),
        "{ids:?}"
    );
}

#[test]
fn current_state_takes_precedence_over_legacy_status() {
    assert!(
        planning::account_ids(
            br#"Accounts = [{ Id = "111111111111", State = "SUSPENDED", Status = "ACTIVE" }]
"#
        )
        .is_err()
    );
}

#[test]
fn fleet_run_options_validate_pairing_and_numeric_limits() {
    assert!(
        Cli::try_parse_from([
            "inventory",
            "fleet",
            "run",
            "--plan",
            "plan.toml",
            "--database-connections",
            "0"
        ])
        .is_err()
    );
    assert!(
        Cli::try_parse_from([
            "inventory",
            "fleet",
            "run",
            "--plan",
            "plan.toml",
            "--endpoint",
            "https://127.0.0.1:8443"
        ])
        .is_err()
    );
    assert!(
        Cli::try_parse_from([
            "inventory",
            "fleet",
            "run",
            "--plan",
            "plan.toml",
            "--resume",
            "if-present"
        ])
        .is_ok()
    );
}

#[test]
fn plan_generation_does_not_embed_external_id_values() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("accounts.toml");
    std::fs::write(&path, br#"accounts = ["222222222222", "111111111111"]"#)?;
    let cli = Cli::try_parse_from([
        "inventory",
        "fleet",
        "plan",
        "--accounts",
        path.to_str().context("fixture path")?,
        "--home-region",
        "us-east-1",
        "--role-name",
        "InventoryReadOnly",
        "--external-id-env",
        "INVENTORY_EXTERNAL_ID",
    ])?;
    let Command::Fleet {
        command: FleetCommand::Plan(options),
    } = cli.command
    else {
        anyhow::bail!("wrong parsed command")
    };
    let host = inventory_fleet_core::Host {
        memory: inventory_fleet_core::HostMemory::from_readings(
            inventory_fleet_core::MemoryReadings::default(),
        ),
        parallelism: inventory_fleet_core::Parallelism::Unavailable,
    };
    let plan = planning::build(options, &host)?;
    assert_eq!(plan.targets().len(), 2);
    let serialized = toml::to_string(&plan.spec())?;
    assert!(serialized.contains("external_id_env"));
    assert!(!serialized.contains("external_id ="));
    let reread = FleetPlan::from_toml(serialized.as_bytes(), &host)?;
    assert_eq!(reread.fingerprint(), plan.fingerprint());
    assert_eq!(
        plan.targets().first().map(|target| target.account()),
        Some("111111111111")
    );
    Ok(())
}

#[test]
fn overlong_input_is_rejected_before_parsing() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("bounded.toml");
    std::fs::write(&path, b"123456789")?;
    assert!(read_bounded(&path, 8).is_err());
    assert_eq!(read_bounded(&path, 9)?, b"123456789");
    Ok(())
}
