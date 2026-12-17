use super::*;
use crate::explore::pending::Purpose;
use crate::worker::ExploreOutcome;

fn explorer_row(id: &str) -> Row {
    Row {
        account: "account-a".into(),
        region: "region-a".into(),
        kind: "kind-a".into(),
        id: id.into(),
        name: id.into(),
        key: id.into(),
        record_bytes: None,
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

#[test]
fn given_explorer_with_loads_in_flight_when_worker_restarts_then_explorer_is_empty_and_outbox_idle()
-> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("hub");
        app.explore_pending.request(Purpose::Seed, root.clone(), 1);
        app.explore_failed = Some(root.clone());
        app.explore_outbox.offer(
            2,
            exploration::Load {
                row: root.clone(),
                page: None,
                ticket: 2,
            },
        );
        app.explore_outbox.offer(
            3,
            exploration::Load {
                row: root.clone(),
                page: None,
                ticket: 3,
            },
        );
        assert!(!app.explore_outbox.is_idle());

        app.reset_explorer(&mut cx);

        assert!(app.explore.is_empty());
        assert!(app.explore_seed.is_none());
        assert!(app.explore_outbox.is_idle());
        assert!(app.map_history.is_empty());
        // The seed that was waiting becomes the retry target, never a silent empty view.
        assert_eq!(
            app.explore_failed.as_ref().map(|row| row.key.as_str()),
            Some("hub")
        );
        Ok(())
    })
}

#[test]
fn given_seed_superseded_by_a_second_explorer_load_when_answer_arrives_then_retry_is_offered()
-> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let root = explorer_row("hub");
        app.explore_pending.request(Purpose::Seed, root.clone(), 7);

        app.apply_explore_outcome(&mut cx, 7, ExploreOutcome::Superseded);

        assert!(app.explore_pending.take(7).is_none());
        assert!(app.explore.is_empty());
        assert_eq!(
            app.explore_failed.as_ref().map(|row| row.key.as_str()),
            Some("hub")
        );
        assert!(app.explore_outbox.is_idle());
        Ok(())
    })
}
