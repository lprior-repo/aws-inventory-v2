use super::*;
use std::{collections::BTreeSet, process::Stdio};
use tokio::process::Command;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn native_reader_cli_paginates_and_exports_the_actual_collected_database() -> Result<()> {
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let result = async {
        let collected = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(collected.code == Some(0), "fixture collection failed");
        let mut after: Option<String> = None;
        let mut first_cursor = None;
        let mut ids = BTreeSet::new();
        for _ in 0..8 {
            let mut args = vec!["page", "--account", FIRST, "--page-rows", "2"];
            if let Some(cursor) = &after {
                args.extend(["--after", cursor]);
            }
            let (success, bytes) = command(session.database.url(), &args).await?;
            ensure!(success, "reader page failed");
            let page: Value = serde_json::from_slice(&bytes)?;
            let rows = page
                .get("rows")
                .and_then(Value::as_array)
                .context("page rows")?;
            ensure!(rows.len() <= 2, "reader ignored page budget");
            for row in rows {
                ensure!(
                    row.get("account").and_then(Value::as_str) == Some(FIRST),
                    "account filter escaped"
                );
                ensure!(
                    ids.insert(
                        row.get("id")
                            .and_then(Value::as_str)
                            .context("resource ID")?
                            .to_owned()
                    ),
                    "duplicate keyset row"
                );
            }
            after = page.get("next").and_then(Value::as_str).map(str::to_owned);
            if first_cursor.is_none() {
                first_cursor = after.clone();
            }
            if after.is_none() {
                break;
            }
        }
        ensure!(
            after.is_none() && ids.len() == 6,
            "keyset traversal missing rows or continuation"
        );
        let (accepted, _) = command(
            session.database.url(),
            &[
                "page",
                "--account",
                SECOND,
                "--after",
                first_cursor.as_deref().context("first continuation")?,
            ],
        )
        .await?;
        ensure!(
            !accepted,
            "cursor accepted across a different query contract"
        );
        let output = session.fixture.root.path().join("records.jsonl");
        let path = output.to_str().context("export path")?;
        let args = [
            "export",
            "--account",
            FIRST,
            "--output",
            path,
            "--mode",
            "snapshot",
            "--projection",
            "records",
            "--page-rows",
            "2",
        ];
        let (success, bytes) = command(session.database.url(), &args).await?;
        ensure!(success, "reader record export failed");
        let summary: Value = serde_json::from_slice(&bytes)?;
        ensure!(number(&summary, "/rows")? == 6, "export row count");
        let content = tokio::fs::read(&output).await?;
        use sha2::Digest;
        let digest = sha2::Sha256::digest(&content)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        ensure!(
            summary.get("sha256").and_then(Value::as_str) == Some(digest.as_str()),
            "export digest"
        );
        let (overwrote, _) = command(session.database.url(), &args).await?;
        ensure!(
            !overwrote && tokio::fs::read(&output).await? == content,
            "existing export was overwritten"
        );
        Ok(())
    }
    .await;
    session.finish(result).await
}

pub(super) async fn command(database: &str, args: &[&str]) -> Result<(bool, Vec<u8>)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .env_clear()
        .env("INVENTORY_READER_DATABASE_URL", database)
        .arg("read")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().context("reader stdout")?;
    let stderr = child.stderr.take().context("reader stderr")?;
    let result = tokio::time::timeout(DEADLINE, async {
        tokio::try_join!(
            child.wait(),
            fixture::bounded_output(stdout),
            fixture::bounded_output(stderr)
        )
    })
    .await;
    match result {
        Ok(Ok((status, stdout, _))) => Ok((status.success(), stdout)),
        other => {
            child.kill().await.context("reaping reader CLI")?;
            match other {
                Ok(Err(error)) => Err(error.into()),
                Err(error) => Err(error.into()),
                Ok(Ok(_)) => anyhow::bail!("unreachable reader child state"),
            }
        }
    }
}
