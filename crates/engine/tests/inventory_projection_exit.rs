mod postgres_support;
use inventory_engine::inventory::ProjectionStore;
use postgres_support::{TestResult, registry};
#[path = "postgres_support/pages.rs"]
mod pages;
use pages::{claim, observation, page, work};

#[tokio::test]
async fn given_one_changed_resource_when_reprojecting_then_only_that_key_is_sent() -> TestResult {
    pages::run(async |store, _pool, _| {
        store.seed_works(&[work("initial", None)?]).await?;
        let lease = claim(store, "initial", 100).await?;
        store
            .commit_page(page(
                lease,
                vec![
                    observation("thing-1", [], Default::default())?,
                    observation("thing-2", [], Default::default())?,
                ],
                1,
                101,
            ))
            .await?;

        let delivered = store.drain_projection(100).await?;
        assert_eq!(delivered.len(), 2, "initial sweep delivers 2 resources");

        store.seed_works(&[work("re-sweep", None)?]).await?;
        let lease = claim(store, "re-sweep", 200).await?;
        store
            .commit_page(page(
                lease,
                vec![
                    observation("thing-1", [], Default::default())?,
                    observation("thing-2", [], Default::default())?,
                ],
                1,
                201,
            ))
            .await?;

        let pending = store.drain_projection(100).await?;
        assert_eq!(
            pending.len(),
            1,
            "re-sweep projects only the changed resource"
        );
        assert!(
            pending[0]
                .key
                .as_ref()
                .map_or(false, |k| k.id.as_str() == "thing-1"),
            "the changed resource is the one projected"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn given_deleted_resource_when_projecting_then_deletion_entry_is_sent() -> TestResult {
    pages::run(async |store, _pool, _| {
        store.seed_works(&[work("initial", None)?]).await?;
        let lease = claim(store, "initial", 100).await?;
        store
            .commit_page(page(
                lease,
                vec![observation("thing-1", [], Default::default())?],
                1,
                101,
            ))
            .await?;
        store.drain_projection(100).await?;

        store.seed_works(&[work("delete", None)?]).await?;
        let lease = claim(store, "delete", 200).await?;
        store.commit_page(page(lease, Vec::new(), 1, 201)).await?;

        let pending = store.drain_projection(100).await?;
        assert_eq!(pending.len(), 1, "deletion produces one outbox entry");
        assert!(
            pending[0].deleted,
            "the outbox entry marks the resource as deleted"
        );
        Ok(())
    })
    .await
}
