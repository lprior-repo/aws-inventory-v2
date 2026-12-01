use super::*;
use crate::cli::{Cli, Command};
use clap::Parser;

#[test]
fn organizations_input_requires_terminal_pagination_and_active_state() -> Result<()> {
    assert!(
        planning::account_ids(
            br#"{"Accounts":[{"Id":"111111111111","State":"ACTIVE"}],"NextToken":"continue"}"#
        )
        .is_err()
    );
    let ids = planning::account_ids(br#"{"Accounts":[{"Id":"111111111111","State":"ACTIVE"},{"Id":"222222222222","State":"SUSPENDED"},{"Id":"333333333333","Status":"ACTIVE"}]}"#)?;
    assert_eq!(ids, vec!["111111111111", "333333333333"]);
    Ok(())
}

#[test]
fn current_state_takes_precedence_over_legacy_status() {
    assert!(
        planning::account_ids(
            br#"{"Accounts":[{"Id":"111111111111","State":"SUSPENDED","Status":"ACTIVE"}]}"#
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
            "plan.json",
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
            "plan.json",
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
            "plan.json",
            "--resume",
            "if-present"
        ])
        .is_ok()
    );
}

#[test]
fn plan_generation_does_not_embed_external_id_values() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("accounts.json");
    std::fs::write(&path, br#"["222222222222","111111111111"]"#)?;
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
    let budget = plan.budget();
    assert!(budget.spec().calls_per_account >= budget.effective_global_calls());
    assert_eq!(budget.spec().max_rps_milli, None);
    assert_eq!(
        budget.effective_account_execution_workers(2),
        usize::from(budget.spec().execution_workers) / 2
    );
    let json = serde_json::to_string(&plan.spec())?;
    assert!(json.contains("external_id_env"));
    assert!(!json.contains("\"external_id\":"));
    assert_eq!(
        plan.targets().first().map(|target| target.account()),
        Some("111111111111")
    );
    Ok(())
}

#[test]
fn overlong_input_is_rejected_before_parsing() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("bounded.json");
    std::fs::write(&path, b"123456789")?;
    assert!(read_bounded(&path, 8).is_err());
    assert_eq!(read_bounded(&path, 9)?, b"123456789");
    Ok(())
}
