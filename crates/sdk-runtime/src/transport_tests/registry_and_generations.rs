use super::*;

mod generations {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use super::{TestResult, ensure};
    use crate::transport::{
        ConnectionState, HttpClientOptions, PoolGeneration, SdkHttpClient, build_sdk_client, lock,
    };

    const A: &str = "https://a.example:443";
    const B: &str = "https://b.example:443";

    fn client() -> TestResult<SdkHttpClient> {
        Ok(build_sdk_client(HttpClientOptions {
            native_roots: false,
            max_connections: Some(2),
            ..Default::default()
        })?)
    }

    fn generation(client: &SdkHttpClient, origin: &str) -> TestResult<Arc<PoolGeneration>> {
        lock(&client.idle.state)
            .clients
            .get(origin)
            .map(|item_client| Arc::clone(&item_client.pool))
            .ok_or_else(|| "origin pool missing".into())
    }

    fn socket(client: &SdkHttpClient, origin: &str) -> TestResult<Arc<ConnectionState>> {
        let connection = Arc::new(ConnectionState::in_pool(Some(generation(client, origin)?)));
        client.idle.register_connection(origin.into(), &connection);
        Ok(connection)
    }

    fn mark_http1(connection: &ConnectionState) {
        connection.protocol.store(1, Ordering::Release);
    }

    fn mark_h2(connection: &ConnectionState) {
        connection.protocol.store(2, Ordering::Release);
    }

    #[test]
    fn eviction_replaces_only_victim_origin_before_next_admission() -> TestResult {
        let client = client()?;
        let (_first, first) = client.idle.client_for_request(A, &client.factory);
        let old = generation(&client, A)?;
        let first_socket = socket(&client, A)?;
        mark_h2(&first_socket);
        first.finish();
        let (_other, other) = client.idle.client_for_request(B, &client.factory);
        let other_pool = generation(&client, B)?;
        let other_socket = socket(&client, B)?;
        other.finish();
        ensure(
            client.idle.evict_one(None, None)?,
            "idle origin was not evicted",
        )?;
        let (_next, _next_activity) = client.idle.client_for_request(A, &client.factory);
        ensure(old.retired(), "evicted origin pool remains current")?;
        ensure(
            !Arc::ptr_eq(&old, &generation(&client, A)?),
            "new admission reused the evicted pool",
        )?;
        ensure(
            Arc::ptr_eq(&other_pool, &generation(&client, B)?),
            "unrelated origin pool changed",
        )?;
        ensure(
            first_socket.closing.load(Ordering::Acquire),
            "victim socket is not closing",
        )?;
        ensure(
            !other_socket.closing.load(Ordering::Acquire),
            "unrelated socket was closed",
        )
    }

    #[test]
    fn http1_idle_eviction_preserves_sibling_pool_connections() -> TestResult {
        let client = client()?;
        let (_request, activity) = client.idle.client_for_request(A, &client.factory);
        let first = socket(&client, A)?;
        let sibling = socket(&client, A)?;
        mark_http1(&first);
        mark_http1(&sibling);
        let pool = generation(&client, A)?;
        activity.finish();

        ensure(
            client.idle.evict_one(None, None)?,
            "HTTP/1.1 idle socket was not evicted",
        )?;
        ensure(
            first.closing.load(Ordering::Acquire),
            "selected HTTP/1.1 socket stayed open",
        )?;
        ensure(
            !sibling.closing.load(Ordering::Acquire),
            "HTTP/1.1 sibling was closed",
        )?;
        ensure(
            !pool.retired(),
            "HTTP/1.1 idle eviction retired the whole pool",
        )?;
        ensure(
            Arc::ptr_eq(&pool, &generation(&client, A)?),
            "HTTP/1.1 idle eviction replaced the origin pool",
        )
    }

    #[tokio::test]
    async fn retired_speculative_connect_cannot_claim_new_generation_demand() -> TestResult {
        let client = client()?;
        let (_first, first) = client.idle.client_for_request(A, &client.factory);
        let old = generation(&client, A)?;
        let _socket = socket(&client, A)?;
        first.finish();
        ensure(
            client.idle.evict_one(None, None)?,
            "idle origin was not evicted",
        )?;
        let (_next, _next_activity) = client.idle.client_for_request(A, &client.factory);
        let evicted = client.idle.evict_one(Some(A), Some(&old));
        ensure(
            evicted.is_err_and(|error| error.kind() == std::io::ErrorKind::Interrupted),
            "old speculative demand was revived by a new request",
        )?;
        let permit = crate::transport::acquire_permit(
            Arc::clone(
                client
                    .factory
                    .permits
                    .as_ref()
                    .ok_or("missing connection permits")?,
            ),
            Arc::clone(&client.idle),
            Arc::clone(&client.telemetry),
            A,
            Some(&old),
        )
        .await;
        ensure(permit.is_err(), "retired connect acquired a spare permit")?;
        let late = Arc::new(ConnectionState::in_pool(Some(old)));
        client.idle.register_connection(A.into(), &late);
        ensure(
            late.closing.load(Ordering::Acquire),
            "late retired socket joined the new pool",
        )
    }

    #[test]
    fn new_activity_does_not_protect_retired_sockets_or_lose_new_pool() -> TestResult {
        let client = client()?;
        let (_first, first) = client.idle.client_for_request(A, &client.factory);
        let first_socket = socket(&client, A)?;
        let unused_socket = socket(&client, A)?;
        first.finish();
        ensure(
            client.idle.evict_one(None, None)?,
            "first socket was not evicted",
        )?;
        let (_next, _next_activity) = client.idle.client_for_request(A, &client.factory);
        let current = generation(&client, A)?;
        ensure(
            client.idle.evict_one(None, None)?,
            "unused old socket was pinned by new activity",
        )?;
        ensure(
            first_socket.closing.load(Ordering::Acquire),
            "first socket still open",
        )?;
        ensure(
            unused_socket.closing.load(Ordering::Acquire),
            "old unused socket still open",
        )?;
        ensure(
            !current.retired(),
            "old socket eviction retired the replacement pool",
        )?;
        ensure(
            Arc::ptr_eq(&current, &generation(&client, A)?),
            "old socket eviction removed the replacement pool",
        )
    }

    #[test]
    fn dropping_client_does_not_leave_registry_owned_by_its_pools() -> TestResult {
        let client = client()?;
        let weak = Arc::downgrade(&client.idle);
        let (_hyper, activity) = client.idle.client_for_request(A, &client.factory);
        let _socket = socket(&client, A)?;
        activity.finish();
        drop(activity);
        drop(client);
        ensure(
            weak.upgrade().is_none(),
            "origin pools created an Arc ownership cycle",
        )
    }

    #[test]
    fn cancellation_and_expired_origins_are_pruned_without_removing_active_origins() -> TestResult {
        let client = client()?;
        for index in 0..32 {
            let (_hyper, activity) = client.idle.client_for_request(
                &format!("https://cancel-{index}.example:443"),
                &client.factory,
            );
            drop(activity);
        }
        ensure(
            lock(&client.idle.state).clients.is_empty(),
            "cancelled origins accumulated pools",
        )?;
        ensure(
            lock(&client.idle.state).origins.is_empty(),
            "cancelled activity was retained",
        )?;
        let (_first, first) = client.idle.client_for_request(A, &client.factory);
        let connection = socket(&client, A)?;
        first.finish();
        drop(connection);
        let (_other, other) = client.idle.client_for_request(B, &client.factory);
        let other_pool = generation(&client, B)?;
        let (_third, third) = client
            .idle
            .client_for_request("https://c.example:443", &client.factory);
        ensure(
            !lock(&client.idle.state).clients.contains_key(A),
            "expired origin pool was retained",
        )?;
        ensure(
            Arc::ptr_eq(&other_pool, &generation(&client, B)?),
            "active origin without a socket was pruned",
        )?;
        drop((other, third));
        ensure(
            lock(&client.idle.state).clients.is_empty(),
            "failed origins were retained",
        )
    }
}

#[test]
fn warmed_origin_keys_borrow_storage_and_share_the_generation_identity() -> TestResult {
    let client = build_sdk_client(HttpClientOptions {
        native_roots: false,
        max_connections: Some(2),
        ..HttpClientOptions::default()
    })?;
    let mut active = Vec::new();
    for raw in [
        "https://api.example/",
        "https://api.example:443/?key",
        "http://api.example:443/a/b",
        "https://[2001:db8::1]:8443/path",
        "https://custom.local:9443/path",
    ] {
        let uri = raw.parse()?;
        let mut storage = [0; 320];
        let key = request_origin(&uri, &mut storage).ok_or("missing origin")?;
        crate::check_eq(matches!(key, std::borrow::Cow::Borrowed(_)), true)?;
        crate::check_eq(
            key.as_ref(),
            origin_key(&uri).ok_or("missing socket key")?.as_ref(),
        )?;
        let (_, first) = client.idle.client_for_request(&key, &client.factory);
        let (_, second) = client.idle.client_for_request(&key, &client.factory);
        crate::check_eq(Arc::ptr_eq(&first.host, &second.host), true)?;
        active.push(first);
    }
    crate::check_eq(lock(&client.idle.state).clients.len(), active.len())?;
    drop(active);
    crate::check_eq(lock(&client.idle.state).clients.is_empty(), true)?;
    let uri = format!("https://{}.example/", "a".repeat(350)).parse()?;
    let mut storage = [0; 320];
    let key = request_origin(&uri, &mut storage).ok_or("missing long origin")?;
    crate::check_eq(
        key.as_ref(),
        origin_key(&uri).ok_or("missing socket key")?.as_ref(),
    )?;
    Ok(())
}
