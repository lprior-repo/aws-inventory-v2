use super::*;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Region, RegionId},
};
use inventory_engine::limiter::{ApiExecutor, ExecutorConfig, RequestClass};
use std::sync::{Arc, Mutex};
use tracing::{Event, Subscriber, field::Visit};
use tracing_subscriber::{Layer, layer::Context as LayerContext, prelude::*};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<Vec<(String, String)>>>>);

impl<S: Subscriber> Layer<S> for Events {
    fn on_event(&self, event: &Event<'_>, _: LayerContext<'_, S>) {
        let mut visitor = Fields::default();
        event.record(&mut visitor);
        if let Ok(mut events) = self.0.lock() {
            events.push(visitor.0);
        }
    }
}

#[derive(Default)]
struct Fields(Vec<(String, String)>);

impl Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push((field.name().to_owned(), format!("{value:?}")));
    }
}

#[tokio::test]
async fn actual_page_admissions_are_attributed_by_region_and_failed_queue_is_observable()
-> TestResult {
    use tracing::instrument::WithSubscriber;

    let bytes = crate::execution::test_catalog::compile(
        "ec2",
        "2016-11-15",
        &[
            "DescribeVpcs",
            "GetVpcResourcesBlockingEncryptionEnforcement",
        ],
        None,
        |_, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("ec2", "GetVpcResourcesBlockingEncryptionEnforcement")
        .ok_or("EC2 child plan absent")?;
    let east = Region::Regional(RegionId::parse("us-east-1")?);
    let west = Region::Regional(RegionId::parse("us-west-2")?);
    let events = Events::default();
    let subscriber = tracing_subscriber::registry().with(events.clone());
    async {
        for region in [&east, &west] {
            admission_timing::admit(
                &inventory_sdk_runtime::dispatch::Gate::unpaced(),
                plan,
                region,
                inventory_sdk_runtime::dispatch::Lane::Normal,
            )
            .await
            .settle(inventory_sdk_runtime::dispatch::Outcome::Empty);
        }
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        executor.cancel();
        let mut schedule =
            crate::call::Schedule::new("123456789012", &east, plan, RequestClass::Discovery, true);
        assert!(
            admission_timing::queue(&mut schedule, &executor, plan, &east)
                .await
                .is_err()
        );
        TestResult::Ok(())
    }
    .with_subscriber(subscriber)
    .await?;

    let captured = events.0.lock().map_err(|_| "event lock poisoned")?;
    assert_eq!(captured.len(), 3);
    assert_admission(&captured[0], "us-east-1")?;
    assert_admission(&captured[1], "us-west-2")?;
    assert_eq!(field(&captured[2], "kind"), Some("\"schedule_queue\""));
    assert_eq!(field(&captured[2], "service"), Some("\"ec2\""));
    assert_eq!(
        field(&captured[2], "operation"),
        Some("\"GetVpcResourcesBlockingEncryptionEnforcement\"")
    );
    assert_eq!(field(&captured[2], "region"), Some("\"us-east-1\""));
    assert_eq!(field(&captured[2], "ok"), Some("false"));
    assert!(
        field(&captured[2], "wait_us")
            .and_then(|value| value.parse::<u128>().ok())
            .is_some()
    );
    assert!(captured.iter().flatten().all(|(name, _)| {
        ["kind", "service", "operation", "region", "wait_us", "ok"].contains(&name.as_str())
    }));
    Ok(())
}

fn assert_admission(fields: &[(String, String)], region: &str) -> TestResult {
    assert_eq!(field(fields, "kind"), Some("\"page_admission\""));
    assert_eq!(field(fields, "service"), Some("\"ec2\""));
    assert_eq!(
        field(fields, "operation"),
        Some("\"GetVpcResourcesBlockingEncryptionEnforcement\"")
    );
    assert_eq!(
        field(fields, "region"),
        Some(format!("\"{region}\"").as_str())
    );
    assert_eq!(field(fields, "ok"), Some("true"));
    assert!(
        field(fields, "wait_us")
            .and_then(|value| value.parse::<u128>().ok())
            .is_some()
    );
    Ok(())
}

fn field<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    fields
        .iter()
        .find_map(|(key, value)| (key == name).then_some(value.as_str()))
}
