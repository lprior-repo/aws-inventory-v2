use super::*;

#[test]
fn registry_eviction_inspects_constant_candidates_at_supported_populations() -> TestResult {
    use std::sync::Arc;

    let populations = [1_usize, 16, 256, 1_024, 4_376, 10_000, 25_000, 100_000];
    for population in populations {
        let registry = Arc::new(super::IdleRegistry::default());
        let mut connections = Vec::with_capacity(population);
        for index in 0..population {
            let connection = Arc::new(super::ConnectionState::new());
            registry.register_connection(format!("origin-{index}.example").into(), &connection);
            connections.push(connection);
        }
        let before = super::lock(&registry.state).entries_inspected;
        ensure(
            registry.evict_one(None, None)?,
            "an ordinary idle candidate was not evicted",
        )?;
        let after = super::lock(&registry.state).entries_inspected;
        ensure(
            after.saturating_sub(before) == 1,
            "ordinary eviction inspected more than its selected candidate",
        )?;
        let admission_before = after;
        let activity = registry.begin_request("new-origin.example".into());
        let admission_after = super::lock(&registry.state).entries_inspected;
        ensure(
            admission_after.saturating_sub(admission_before) == 0,
            "admission scanned unrelated registry entries",
        )?;
        activity.finish();
        drop(connections);
    }
    Ok(())
}

#[test]
fn registry_churn_inspection_count_is_linear() -> TestResult {
    use std::sync::Arc;

    let registry = Arc::new(super::IdleRegistry::default());
    let mut connections = Vec::with_capacity(4_376);
    for index in 0..4_376 {
        let host: Box<str> = format!("churn-{index}.example").into();
        let activity = registry.begin_request(host.clone());
        let connection = Arc::new(super::ConnectionState::new());
        registry.register_connection(host, &connection);
        activity.finish();
        connections.push(connection);
    }
    for _ in 0..connections.len() {
        ensure(
            registry.evict_one(None, None)?,
            "idle churn candidate missing",
        )?;
    }
    let inspected = super::lock(&registry.state).entries_inspected;
    ensure(
        inspected <= connections.len().saturating_mul(2),
        "ordinary churn inspection count exceeded a linear bound",
    )?;
    let socket_inspected = super::lock(&registry.state).socket_entries_inspected;
    ensure(
        socket_inspected <= connections.len().saturating_mul(2),
        "socket queue inspection count exceeded a linear bound",
    )
}

#[test]
fn registry_same_origin_admission_and_eviction_do_not_scan_sockets() -> TestResult {
    use std::sync::Arc;

    let registry = Arc::new(super::IdleRegistry::default());
    let host: Box<str> = "large-origin.example".into();
    let pool = Arc::new(super::PoolGeneration::new(host.clone()));
    let mut connections = Vec::with_capacity(100_000);
    for _ in 0..100_000 {
        let connection = Arc::new(super::ConnectionState::in_pool(Some(Arc::clone(&pool))));
        registry.register_connection(host.clone(), &connection);
        connections.push(connection);
    }
    let admission_before = super::lock(&registry.state).entries_inspected;
    let activity = registry.begin_request(host.clone());
    ensure(
        super::lock(&registry.state).entries_inspected == admission_before,
        "same-origin request admission inspected sockets",
    )?;
    activity.finish();
    let before = super::lock(&registry.state).entries_inspected;
    let socket_before = super::lock(&registry.state).socket_entries_inspected;
    let origin_index = super::lock(&registry.state)
        .origins
        .get(host.as_ref())
        .copied()
        .ok_or_else(|| std::io::Error::other("origin missing"))?;
    let queue_before = super::lock(&registry.state)
        .origin_states
        .get(origin_index)
        .map_or(0, |entry| entry.queue_inspected);
    ensure(
        registry.evict_one(None, None)?,
        "same-origin eviction failed",
    )?;
    let state = super::lock(&registry.state);
    ensure(
        state.entries_inspected.saturating_sub(before) == 1,
        "same-origin eviction visited multiple origins",
    )?;
    ensure(
        state.socket_entries_inspected.saturating_sub(socket_before) == 1,
        "same-origin eviction visited more than its selected socket",
    )?;
    let origin = state
        .origins
        .get(host.as_ref())
        .copied()
        .ok_or_else(|| std::io::Error::other("origin missing"))?;
    ensure(
        state
            .origin_states
            .get(origin)
            .is_some_and(|entry| entry.queue_inspected.saturating_sub(queue_before) == 1),
        "same-origin eviction scanned sibling sockets",
    )?;
    drop(state);
    drop(connections);
    Ok(())
}

#[test]
fn dead_origin_head_does_not_hide_later_live_candidates() -> TestResult {
    use std::sync::Arc;

    let registry = Arc::new(super::IdleRegistry::default());
    let dead = Arc::new(super::ConnectionState::new());
    registry.register_connection("dead.example".into(), &dead);
    drop(dead);
    let live = Arc::new(super::ConnectionState::new());
    registry.register_connection("live.example".into(), &live);
    ensure(
        registry.evict_one(None, None)?,
        "live candidate behind dead origin was missed",
    )?;
    ensure(
        live.closing.load(std::sync::atomic::Ordering::Acquire),
        "later live origin was not closed",
    )
}

#[cfg(test)]
mod registry_loom {
    use loom::sync::atomic::{AtomicBool, Ordering};
    use loom::sync::{Arc, Mutex};
    use loom::thread;

    #[test]
    fn request_admission_and_idle_eviction_are_serialized() {
        loom::model(|| {
            let state = Arc::new(Mutex::new((false, 0_u8, 0_u8, true, false)));
            let closed = Arc::new(AtomicBool::new(false));
            let admission_state = Arc::clone(&state);
            let admission_closed = Arc::clone(&closed);
            let admission = thread::spawn(move || {
                let mut registry = admission_state
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                if !registry.3 {
                    registry.1 = registry.1.saturating_add(1);
                    registry.2 = registry.1;
                    registry.3 = true;
                    registry.4 = false;
                }
                registry.0 = true;
                admission_closed.store(registry.4, Ordering::Release);
            });
            let eviction_state = Arc::clone(&state);
            let eviction_closed = Arc::clone(&closed);
            let eviction = thread::spawn(move || {
                let mut registry = eviction_state
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                if !registry.0 && registry.3 && registry.1 == registry.2 {
                    registry.3 = false;
                    registry.4 = true;
                    eviction_closed.store(true, Ordering::Release);
                }
            });
            assert!(admission.join().is_ok());
            assert!(eviction.join().is_ok());
            let registry = state.lock().unwrap_or_else(|poison| poison.into_inner());
            if registry.0 {
                assert!(!registry.4);
                assert!(registry.3);
                assert_eq!(registry.1, registry.2);
            }
            if registry.4 {
                assert!(closed.load(Ordering::Acquire));
                assert!(!registry.3);
            }
        });
    }
}

proptest::proptest! {
    #[test]
    fn registry_operations_match_reference_model(operations in proptest::collection::vec((0_u8..8, 0_u8..5), 1..160)) {
        use std::sync::Arc;
        use std::sync::atomic::Ordering;

        let registry = Arc::new(super::IdleRegistry::default());
        let mut requests: Vec<Vec<Arc<super::RequestActivity>>> = (0..8).map(|_| Vec::new()).collect();
        let mut connections: Vec<Vec<Arc<super::ConnectionState>>> = (0..8).map(|_| Vec::new()).collect();
        let mut pools: Vec<Arc<super::PoolGeneration>> = (0..8)
            .map(|host| Arc::new(super::PoolGeneration::new(format!("model-{host}.example").into())))
            .collect();
        let mut active = [0_usize; 8];

        for (host, operation) in operations {
            let host_index = usize::from(host);
            let key: Box<str> = format!("model-{host_index}.example").into();
            match operation {
                0 => {
                    requests
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("request host out of range"))?
                        .push(registry.begin_request(key));
                    let active_for_host = active
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
                    *active_for_host = active_for_host.saturating_add(1);
                }
                1 => {
                    let requests_for_host = requests
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("request host out of range"))?;
                    if let Some(request) = requests_for_host.pop() {
                        request.finish();
                        let active_for_host = active
                            .get_mut(host_index)
                            .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
                        *active_for_host = active_for_host.saturating_sub(1);
                    }
                }
                2 => {
                    let pool_for_host = pools
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("pool host out of range"))?;
                    if pool_for_host.retired() {
                        *pool_for_host = Arc::new(super::PoolGeneration::new(key.clone()));
                    }
                    let connection = Arc::new(super::ConnectionState::in_pool(Some(Arc::clone(pool_for_host))));
                    registry.register_connection(key, &connection);
                    connections
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("connection host out of range"))?
                        .push(connection);
                }
                3 => {
                    let expected = connections.iter().enumerate().any(|(index, sockets)| {
                        sockets.iter().any(|socket| {
                            !socket.closing.load(Ordering::Acquire)
                                && (active.get(index).is_some_and(|count| *count == 0)
                                    || socket.pool.as_ref().is_some_and(|pool| pool.retired()))
                        })
                    });
                    let closed_before = connections.iter().flatten().filter(|socket| socket.closing.load(Ordering::Acquire)).count();
                    let result = registry.evict_one(None, None).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
                    proptest::prop_assert_eq!(result, expected);
                    let closed_after = connections.iter().flatten().filter(|socket| socket.closing.load(Ordering::Acquire)).count();
                    if result {
                        proptest::prop_assert_eq!(closed_after, closed_before.saturating_add(1));
                    } else {
                        proptest::prop_assert_eq!(closed_after, closed_before);
                    }
                }
                _ => {
                    let active_for_host = active
                        .get(host_index)
                        .copied()
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
                    let pool_for_host = pools
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("pool host out of range"))?;
                    if active_for_host == 0 {
                        let old_pool = Arc::clone(pool_for_host);
                        old_pool.retire();
                        super::retire_pool_connections(&mut super::lock(&registry.state), &old_pool);
                        let late = Arc::new(super::ConnectionState::in_pool(Some(old_pool)));
                        registry.register_connection(key.clone(), &late);
                        proptest::prop_assert!(late.closing.load(Ordering::Acquire));
                        connections
                            .get_mut(host_index)
                            .ok_or_else(|| proptest::test_runner::TestCaseError::fail("connection host out of range"))?
                            .push(late);
                        *pool_for_host = Arc::new(super::PoolGeneration::new(key));
                    }
                }
            }
            let active_for_host = active
                .get(host_index)
                .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
            let requests_for_host = requests
                .get(host_index)
                .ok_or_else(|| proptest::test_runner::TestCaseError::fail("request host out of range"))?;
            proptest::prop_assert_eq!(*active_for_host, requests_for_host.len());
            let state = super::lock(&registry.state);
            proptest::prop_assert!(state.idle_head.is_none_or(|index| state.origin_states.get(index).is_some_and(|origin| origin.active_requests == 0 && !origin.connections.is_empty())));
        }
    }
}
