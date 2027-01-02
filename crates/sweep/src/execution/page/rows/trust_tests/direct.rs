use super::*;
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::PermissionError;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_direct_trust_edge_and_current_target_when_source_is_allow_or_deny_then_only_actual_allow_commits()
-> TestResult {
    use inventory_core::inventory::{Edge, EdgeSource};
    let catalog = fixture::catalog()?;
    for allow in [false, true] {
        let (database, store) = trust_store(&catalog).await?;
        let mut page = trust_page(
            &store,
            &catalog,
            ("123456789012", "collector"),
            &policy("Allow", SOURCE),
            1,
        )
        .await?;
        let reference = page
            .unresolved
            .first()
            .ok_or("self trust reference absent")?;
        page.edges.push(Edge {
            from: reference.from.clone(),
            to: reference.from.clone(),
            relation: reference.relation.clone(),
            source: EdgeSource::ReviewedRule,
        });
        page.unresolved.clear();
        if !allow {
            page.observations = trust_rows(
                &catalog,
                ("123456789012", "collector"),
                &policy("Deny", SOURCE),
            )?
            .1;
        }
        let result = store.commit_page(page).await;
        if allow {
            result?;
            assert_eq!(
                crate::test_store::projection_resources(&store, None, 100)
                    .await?
                    .len(),
                1
            );
            let edges = crate::test_store::projection_edges(&store, None, 100)
                .await?
                .edges;
            assert_eq!(edges.len(), 1);
            let edge = edges.first().ok_or("self trust edge absent")?;
            assert_eq!(edge.from.id.as_str(), SOURCE);
            assert_eq!(edge.to.id.as_str(), SOURCE);
            assert_eq!(edge.relation.as_str(), "DECLARES_TRUST");
        } else {
            assert!(matches!(
                result,
                Err(StoreError::PageAdmission(PageAdmissionError::Permissions(
                    PermissionError::Invalid(
                        "relationship evidence is not permitted by the checked catalog"
                    )
                )))
            ));
            assert!(
                crate::test_store::projection_resources(&store, None, 100)
                    .await?
                    .is_empty()
            );
            assert!(
                crate::test_store::projection_edges(&store, None, 100)
                    .await?
                    .edges
                    .is_empty()
            );
        }
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}
