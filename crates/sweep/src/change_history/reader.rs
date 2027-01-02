use super::decision::{ChangeWindow, is_known_event};
use super::events::{ChangeEvent, EventName, HistoryError, ParentRef};
use inventory_core::catalog::runtime::{CallablePlan, ResolvedEndpoint, RuntimeCatalog};
use inventory_core::inventory::{Region, RegionId};
use inventory_core::record::{FieldId, Key, Record, Time, Value, ValueRef};
use inventory_engine::limiter::ApiExecutor;
use inventory_sdk_runtime::{Context, SdkErrorKind, SdkServiceError};
use inventory_wire::{MemberIr, ServiceIr, Services, ShapeId, ShapeIr, ShapeKind};
use std::collections::{BTreeMap, BTreeSet};

use super::super::{SweepError, call::Call, execution::routing, input::{InputField, empty_record}};

const MAX_PAGES: usize = 64;
const MAX_EVENTS: usize = 100_000;

struct EventFields {
    events: FieldId,
    name: FieldId,
    time: FieldId,
    resources: FieldId,
    resource_type: FieldId,
    resource_name: FieldId,
    source: FieldId,
    read_only: FieldId,
    error_code: Option<FieldId>,
    cloudtrail_event: Option<FieldId>,
}

pub trait HistoryReader {
    fn read_for(
        &self,
        window: ChangeWindow,
        event_source: &str,
        parent_kind: &str,
        known_event_names: &BTreeSet<&str>,
    ) -> impl Future<Output = Result<Vec<ChangeEvent>, HistoryError>> + Send;
}

pub struct LookupEventsReader<'a> {
    services: std::sync::Arc<Services<'a>>,
    catalog: &'a RuntimeCatalog<'a>,
    context: &'a Context,
    executor: &'a ApiExecutor,
    metrics: &'a crate::metrics::Accumulators,
    account: String,
    region: String,
}

pub struct HistoryRuntime<'a> {
    pub catalog: &'a RuntimeCatalog<'a>,
    pub context: &'a Context,
    pub executor: &'a ApiExecutor,
    pub metrics: &'a crate::metrics::Accumulators,
}

pub struct HistoryScope {
    pub account: String,
    pub region: String,
}

impl<'a> LookupEventsReader<'a> {
    pub fn new(runtime: HistoryRuntime<'a>, scope: HistoryScope) -> Result<Self, HistoryError> {
        let services =
            Services::from_runtime(runtime.catalog).map_err(|_| HistoryError::Unreadable)?;
        Ok(Self {
            services: std::sync::Arc::new(services),
            catalog: runtime.catalog,
            context: runtime.context,
            executor: runtime.executor,
            metrics: runtime.metrics,
            account: scope.account,
            region: scope.region,
        })
    }

    fn plan(&self) -> Result<&'a CallablePlan<'a>, HistoryError> {
        self.catalog
            .lookup("cloudtrail", "LookupEvents")
            .ok_or(HistoryError::Unreadable)
    }

    fn endpoint(&self, plan: &CallablePlan<'a>) -> Result<ResolvedEndpoint, HistoryError> {
        let region_id = RegionId::parse(&self.region).map_err(|_| HistoryError::Unreadable)?;
        routing::resolve(plan, &region_id).map_err(|_| HistoryError::Unreadable)
    }
}

impl HistoryReader for LookupEventsReader<'_> {
    async fn read_for(
        &self,
        window: ChangeWindow,
        event_source: &str,
        parent_kind: &str,
        known_event_names: &BTreeSet<&str>,
    ) -> Result<Vec<ChangeEvent>, HistoryError> {
        let plan = self.plan()?;
        let endpoint = self.endpoint(plan)?;
        let service = self.services.get("cloudtrail")
            .map_err(|_| HistoryError::Unreadable)?;
        let operation = service
            .operation("LookupEvents")
            .ok_or(HistoryError::Unreadable)?;
        let output = service
            .shape(operation.output)
            .map_err(|_| HistoryError::Unreadable)?;
        let events_member = shape_member(output, "Events")?;
        let token_field = shape_member(output, "NextToken")?.field;
        let event_shape = member_element_shape(service, events_member)?;
        let name_field = shape_member(event_shape, "EventName")?.field;
        let source_field = shape_member(event_shape, "EventSource")?.field;
        let read_only_field = shape_member(event_shape, "ReadOnly")?.field;
        let time_field = shape_member(event_shape, "EventTime")?.field;
        let resources_member = shape_member(event_shape, "Resources")?;
        let resources_field = resources_member.field;
        let resource_shape = member_element_shape(service, resources_member)?;
        let resource_type_field = shape_member(resource_shape, "ResourceType")?.field;
        let resource_name_field = shape_member(resource_shape, "ResourceName")?.field;
        let mut events: Vec<ChangeEvent> = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut fields = vec![
                ("StartTime", Value::Time(time_from_ms(window.effective_since_ms())?)),
                ("EndTime", Value::Time(time_from_ms(window.until_ms)?)),
            ];
            fields.push((
                "LookupAttributes",
                Value::List(vec![lookup_attribute(
                    service,
                    operation.input,
                    "EventSource",
                    event_source,
                )?]),
            ));
            if let Some(value) = token.take() {
                fields.push(("NextToken", Value::Text(value)));
            }
            let base = empty_record().map_err(|_| HistoryError::Unreadable)?;
            let input_shape = service.shape(operation.input).map_err(|_| HistoryError::Unreadable)?;
            let fields: Vec<InputField> = fields
                .into_iter()
                .map(|(name, value)| -> Result<InputField, HistoryError> {
                    Ok(InputField {
                        path: vec![shape_member(input_shape, name)?.field].into_boxed_slice(),
                        value,
                    })
                })
                .collect::<Result<Vec<InputField>, HistoryError>>()?;
            let region = Region::Regional(RegionId::parse(&self.region).map_err(|_| HistoryError::Unreadable)?);
            let page = Call {
                services: &self.services,
                context: self.context,
                executor: self.executor,
                plan,
                endpoint: &endpoint,
                endpoint_override: None,
                endpoint_url: None,
                base: &base,
                fields: &fields,
                metrics: self.metrics,
                account: &self.account,
                scope: &region,
            }
            .run()
            .await
            .map_err(|error| match error {
                SweepError::Api(inventory_engine::limiter::ApiError::Throttled(_)) => HistoryError::Throttled,
                _ => HistoryError::Unreadable,
            })?;
            append_page(
                &page.record,
                EventFields {
                    events: events_member.field,
                    name: name_field,
                    time: time_field,
                    resources: resources_field,
                    resource_type: resource_type_field,
                    resource_name: resource_name_field,
                    source: source_field,
                    read_only: read_only_field,
                    error_code: shape_member(event_shape, "ErrorCode").ok().map(|m| m.field),
                    cloudtrail_event: shape_member(event_shape, "CloudTrailEvent").ok().map(|m| m.field),
                },
                EventFilter {
                    event_source,
                    parent_kind,
                    known_event_names,
                },
                &mut events,
            )?;
            if events.len() > MAX_EVENTS {
                return Err(HistoryError::Truncated);
            }
            token = next_token(&page.record, token_field)?;
            if token.is_none() {
                return Ok(events);
            }
        }
        Err(HistoryError::Truncated)
    }
}

fn time_from_ms(milliseconds: i64) -> Result<Time, HistoryError> {
    let seconds = milliseconds.div_euclid(1_000);
    let nanos = u32::try_from(milliseconds.rem_euclid(1_000))
        .map(|millis| millis.saturating_mul(1_000_000))
        .map_err(|_| HistoryError::Unreadable)?;
    Time::new(seconds, nanos).map_err(|_| HistoryError::Unreadable)
}

fn classify_error(error: SdkServiceError) -> HistoryError {
    match error.kind {
        SdkErrorKind::Throttled => HistoryError::Throttled,
        _ => HistoryError::Unreadable,
    }
}

fn shape_member<'a>(shape: &'a ShapeIr, name: &str) -> Result<&'a MemberIr, HistoryError> {
    shape
        .member_by_name(name)
        .map(|(_, member)| member)
        .ok_or(HistoryError::Unreadable)
}

fn member_element_shape<'a>(
    service: &'a ServiceIr,
    member: &MemberIr,
) -> Result<&'a ShapeIr, HistoryError> {
    let target = service
        .shape(member.target)
        .map_err(|_| HistoryError::Unreadable)?;
    let ShapeKind::List(list) = &target.kind else {
        return Err(HistoryError::Unreadable);
    };
    service
        .shape(list.element.target)
        .map_err(|_| HistoryError::Unreadable)
}

struct EventFilter<'a> {
    event_source: &'a str,
    parent_kind: &'a str,
    known_event_names: &'a BTreeSet<&'a str>,
}

fn append_page(
    record: &Record,
    fields: EventFields,
    filter: EventFilter<'_>,
    events: &mut Vec<ChangeEvent>,
) -> Result<(), HistoryError> {
    let event_source = filter.event_source;
    let parent_kind = filter.parent_kind;
    let known_event_names = filter.known_event_names;
    let ValueRef::List(items) = record
        .root()
        .get_field(fields.events)
        .map_err(|_| HistoryError::Unreadable)?
        .ok_or(HistoryError::Unreadable)?
    else {
        return Err(HistoryError::Unreadable);
    };
    for item in items.try_iter().map_err(|_| HistoryError::Unreadable)? {
        let ValueRef::Map(event) = item.map_err(|_| HistoryError::Unreadable)? else {
            return Err(HistoryError::Unreadable);
        };
        let Some(ValueRef::Text(name)) = event
            .get_field(fields.name)
            .map_err(|_| HistoryError::Unreadable)?
        else {
            return Err(HistoryError::Unreadable);
        };
        let Some(ValueRef::Text(source)) = event
            .get_field(fields.source)
            .map_err(|_| HistoryError::Unreadable)?
        else {
            return Err(HistoryError::Unreadable);
        };
        if source != event_source {
            continue;
        }
        let Some(ValueRef::Bool(read_only)) = event
            .get_field(fields.read_only)
            .map_err(|_| HistoryError::Unreadable)?
        else {
            return Err(HistoryError::Unreadable);
        };
        if read_only {
            continue;
        }
        if !is_known_event(name, known_event_names) {
            return Err(HistoryError::UnknownEvent(String::from(name)));
        }
        let Some(ValueRef::Time(time)) = event
            .get_field(fields.time)
            .map_err(|_| HistoryError::Unreadable)?
        else {
            return Err(HistoryError::Unreadable);
        };
        let occurred_at_ms = time
            .seconds()
            .checked_mul(1_000)
            .and_then(|value| value.checked_add(i64::from(time.nanoseconds() / 1_000_000)))
            .ok_or(HistoryError::Unreadable)?;
        let (mut parents, unresolvable) = resource_parents(
            event,
            fields.resources,
            fields.resource_type,
            fields.resource_name,
            parent_kind,
        )?;
        if unresolvable && !parents.is_empty() {
            return Err(HistoryError::UnresolvableParent);
        }
        if parents.is_empty() {
            if let Some(parent) =
                cloudtrail_event_parent(event, fields.cloudtrail_event, parent_kind)?
            {
                parents.push(parent);
            } else if unresolvable {
                return Err(HistoryError::UnresolvableParent);
            } else {
                return Err(HistoryError::UnknownEvent(String::from(name)));
            }
        }
        for parent in parents {
            let failed = fields.error_code.and_then(|f| event.get_field(f).ok().flatten()).is_some_and(|v| matches!(v, ValueRef::Text(t) if !t.is_empty()));
            events.push(ChangeEvent {
                name: EventName(String::from(name)),
                parent,
                occurred_at_ms,
                failed,
            });
        }
    }
    Ok(())
}

fn cloudtrail_event_parent(
    event: inventory_core::record::MapRef<'_>,
    cloudtrail_event_field: Option<FieldId>,
    parent_kind: &str,
) -> Result<Option<ParentRef>, HistoryError> {
    let Some(field) = cloudtrail_event_field else { return Ok(None) };
    let Ok(Some(ValueRef::Text(json))) = event.get_field(field) else {
        return Ok(None);
    };
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| HistoryError::Unreadable)?;
    let name = value
        .get("requestParameters")
        .and_then(|params| params.get("functionName"))
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or(HistoryError::Unreadable)?;
    Ok(Some(ParentRef { kind: parent_kind.to_owned(), id: name.to_owned() }))
}

fn resource_parents(
    event: inventory_core::record::MapRef<'_>,
    resources_field: FieldId,
    resource_type_field: FieldId,
    resource_name_field: FieldId,
    parent_kind: &str,
) -> Result<(Vec<ParentRef>, bool), HistoryError> {
    let mut parents = Vec::new();
    let mut unresolvable = false;
    let Some(ValueRef::List(resources)) = event
        .get_field(resources_field)
        .map_err(|_| HistoryError::Unreadable)?
    else {
        return Ok((parents, unresolvable));
    };
    for resource in resources.try_iter().map_err(|_| HistoryError::Unreadable)? {
        let ValueRef::Map(resource) = resource.map_err(|_| HistoryError::Unreadable)? else {
            return Err(HistoryError::Unreadable);
        };
        let (Some(ValueRef::Text(kind)), Some(ValueRef::Text(name))) = (
            resource
                .get_field(resource_type_field)
                .map_err(|_| HistoryError::Unreadable)?,
            resource
                .get_field(resource_name_field)
                .map_err(|_| HistoryError::Unreadable)?,
        ) else {
            return Err(HistoryError::Unreadable);
        };
        if kind != parent_kind {
            continue;
        }
        if name.is_empty() || !name.starts_with("arn:") && name.len() < 2 {
            unresolvable = true;
            continue;
        }
        parents.push(ParentRef {
            kind: String::from(kind),
            id: String::from(name),
        });
    }
    Ok((parents, unresolvable))
}

fn next_token(record: &Record, token_field: FieldId) -> Result<Option<String>, HistoryError> {
    match record
        .root()
        .get_field(token_field)
        .map_err(|_| HistoryError::Unreadable)?
    {
        Some(ValueRef::Text(token)) if !token.is_empty() => Ok(Some(String::from(token))),
        Some(ValueRef::Text(_)) => Ok(None),
        Some(_) => Err(HistoryError::Unreadable),
        None => Ok(None),
    }
}

fn lookup_attribute(
    service: &ServiceIr,
    input_id: ShapeId,
    key: &str,
    value: &str,
) -> Result<Value, HistoryError> {
    let input = service
        .shape(input_id)
        .map_err(|_| HistoryError::Unreadable)?;
    let attributes = shape_member(input, "LookupAttributes")?;
    let list = service
        .shape(attributes.target)
        .map_err(|_| HistoryError::Unreadable)?;
    let ShapeKind::List(list) = &list.kind else {
        return Err(HistoryError::Unreadable);
    };
    let attribute = service
        .shape(list.element.target)
        .map_err(|_| HistoryError::Unreadable)?;
    let attribute_key = shape_member(attribute, "AttributeKey")?;
    let attribute_value = shape_member(attribute, "AttributeValue")?;
    Ok(Value::Map(BTreeMap::from([
        (
            Key::Field(attribute_key.field),
            Value::Text(String::from(key)),
        ),
        (
            Key::Field(attribute_value.field),
            Value::Text(String::from(value)),
        ),
    ])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use inventory_core::record::{Key, Value};

    pub(super) fn fields_for(service: &ServiceIr) -> (EventFields, FieldId) {
        let operation = service.operation("LookupEvents").expect("LookupEvents");
        let output = service.shape(operation.output).expect("output");
        let events_member = shape_member(output, "Events").expect("Events");
        let token_field = shape_member(output, "NextToken").expect("NextToken").field;
        let event_shape = member_element_shape(service, events_member).expect("event shape");
        let resources_member = shape_member(event_shape, "Resources").expect("Resources");
        let resource_shape = member_element_shape(service, resources_member).expect("resource shape");
        (
            EventFields {
                events: events_member.field,
                name: shape_member(event_shape, "EventName").expect("EventName").field,
                time: shape_member(event_shape, "EventTime").expect("EventTime").field,
                resources: resources_member.field,
                resource_type: shape_member(resource_shape, "ResourceType").expect("ResourceType").field,
                resource_name: shape_member(resource_shape, "ResourceName").expect("ResourceName").field,
                source: shape_member(event_shape, "EventSource").expect("EventSource").field,
                read_only: shape_member(event_shape, "ReadOnly").expect("ReadOnly").field,
                error_code: shape_member(event_shape, "ErrorCode").ok().map(|m| m.field),
                cloudtrail_event: shape_member(event_shape, "CloudTrailEvent").ok().map(|m| m.field),
            },
            token_field,
        )
    }

    pub(super) fn event_record_two_resources(service: &ServiceIr, name: &str, source: &str, kind: &str, first: &str, second: &str) -> Record {
        let (fields, _) = fields_for(service);
        let resource = |resource_name: &str| Value::Map(BTreeMap::from([
            (Key::Field(fields.resource_type), Value::Text(String::from(kind))),
            (Key::Field(fields.resource_name), Value::Text(String::from(resource_name))),
        ]));
        let event = Value::Map(BTreeMap::from([
            (Key::Field(fields.name), Value::Text(String::from(name))),
            (Key::Field(fields.source), Value::Text(String::from(source))),
            (Key::Field(fields.read_only), Value::Bool(false)),
            (Key::Field(fields.time), Value::Time(Time::new(1_700_000_000, 0).expect("time"))),
            (Key::Field(fields.resources), Value::List(vec![resource(first), resource(second)])),
        ]));
        let root = BTreeMap::from([(Key::Field(fields.events), Value::List(vec![event]))]);
        Record::encode(&Value::Map(root)).expect("record")
    }

    pub(super) fn event_record(service: &ServiceIr, name: &str, source: &str, kind: &str, resource_name: &str, next: Option<&str>) -> Record {
        let (fields, token_field) = fields_for(service);
        let resource = Value::Map(BTreeMap::from([
            (Key::Field(fields.resource_type), Value::Text(String::from(kind))),
            (Key::Field(fields.resource_name), Value::Text(String::from(resource_name))),
        ]));
        let event = Value::Map(BTreeMap::from([
            (Key::Field(fields.name), Value::Text(String::from(name))),
            (Key::Field(fields.source), Value::Text(String::from(source))),
            (Key::Field(fields.read_only), Value::Bool(false)),
            (Key::Field(fields.time), Value::Time(Time::new(1_700_000_000, 0).expect("time"))),
            (Key::Field(fields.resources), Value::List(vec![resource])),
        ]));
        let mut root = BTreeMap::from([(Key::Field(fields.events), Value::List(vec![event]))]);
        if let Some(next) = next {
            root.insert(Key::Field(token_field), Value::Text(String::from(next)));
        }
        Record::encode(&Value::Map(root)).expect("record")
    }

    static CATALOG_BYTES: std::sync::LazyLock<Box<[u8]>> = std::sync::LazyLock::new(|| {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )
        .expect("catalog")
        .into_boxed_slice()
    });

    pub(super) fn cloudtrail_services() -> Services<'static> {
        let runtime = RuntimeCatalog::from_bytes(&*CATALOG_BYTES).expect("runtime");
        Services::from_runtime(&runtime).expect("services")
    }

    #[test]
    fn truncated_page_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "CreateFunction", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", Some("next"));
        let (fields, token_field) = fields_for(&service);
        let mut events = Vec::new();
        append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events).expect("append");
        assert_eq!(next_token(&record, token_field).expect("token").as_deref(), Some("next"));
    }

    #[test]
    fn lambda_create_alias_marks_parent_fn_1_changed() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "CreateAlias", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateAlias"]) }, &mut events).expect("append");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].parent.kind, "AWS::Lambda::Function");
        assert_eq!(events[0].parent.id, "fn-1");
    }

    #[test]
    fn sfn_create_state_machine_version_marks_parent_sm_1_changed() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "CreateStateMachineVersion", "states.amazonaws.com", "AWS::StepFunctions::StateMachine", "sm-1", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        append_page(&record, fields, EventFilter { event_source: "states.amazonaws.com", parent_kind: "AWS::StepFunctions::StateMachine", known_event_names: &BTreeSet::from(["CreateStateMachineVersion"]) }, &mut events).expect("append");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].parent.kind, "AWS::StepFunctions::StateMachine");
        assert_eq!(events[0].parent.id, "sm-1");
    }

    #[test]
    fn non_text_next_token_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let (_, token_field) = fields_for(&service);
        let record = Record::encode(&Value::Map(BTreeMap::from([(Key::Field(token_field), Value::Int(42))]))).expect("record");
        assert!(matches!(next_token(&record, token_field), Err(HistoryError::Unreadable)));
    }

    #[test]
    fn unknown_event_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "MysteryEvent", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        assert!(matches!(
            append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events),
            Err(HistoryError::UnknownEvent(_))
        ));
    }

    #[test]
    fn unresolvable_parent_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "CreateFunction", "lambda.amazonaws.com", "AWS::Lambda::Function", "", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        assert!(matches!(
            append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events),
            Err(HistoryError::UnresolvableParent)
        ));
    }

    #[test]
    fn throttled_and_denied_pages_classify_as_force_full_read() {
        let throttled = SdkServiceError::new(http::StatusCode::from_u16(429).ok(), Some("Throttling".to_owned()), "slow down", http::HeaderMap::new());
        let denied = SdkServiceError::new(http::StatusCode::from_u16(403).ok(), Some("AccessDenied".to_owned()), "denied", http::HeaderMap::new());
        assert!(matches!(classify_error(throttled), HistoryError::Throttled));
        assert!(matches!(classify_error(denied), HistoryError::Unreadable));
    }
}

fn operation_input(
    service: &ServiceIr,
    input_id: ShapeId,
    fields: Vec<(&str, Value)>,
) -> Result<Value, HistoryError> {
    let input = service
        .shape(input_id)
        .map_err(|_| HistoryError::Unreadable)?;
    let mut values: BTreeMap<Key, Value> = BTreeMap::new();
    for (name, value) in fields {
        let member = shape_member(input, name)?;
        values.insert(Key::Field(member.field), value);
    }
    Ok(Value::Map(values))
}

#[cfg(test)]
mod version_suffix_tests {
    use super::*;
    use super::tests::{cloudtrail_services, event_record, fields_for};

    #[test]
    fn version_suffixed_lambda_event_is_recognised_as_change() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "UpdateFunctionCode20150331v2", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["UpdateFunctionCode", "CreateFunction"]) }, &mut events).expect("append");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].name.0, "UpdateFunctionCode20150331v2");
        assert_eq!(events[0].parent.id, "fn-1");
    }

    #[test]
    fn version_suffixed_create_function_is_recognised_as_change() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "CreateFunction20150331", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events).expect("append");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].name.0, "CreateFunction20150331");
    }

    #[test]
    fn unknown_mutating_event_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record(&service, "MysteryEvent", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", None);
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        assert!(matches!(
            append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events),
            Err(HistoryError::UnknownEvent(_))
        ));
        assert!(events.is_empty());
    }
}

#[cfg(test)]
mod cloudtrail_json_tests {
    use super::*;
    use super::tests::{cloudtrail_services, fields_for};
    use inventory_core::record::{Key, Value};

    fn event_record_json(service: &ServiceIr, name: &str, source: &str, json: &str) -> (Record, EventFields) {
        let (mut fields, _token_field) = fields_for(service);
        fields.cloudtrail_event = Some(FieldId::new(9999).expect("field id"));
        let event = Value::Map(BTreeMap::from([
            (Key::Field(fields.name), Value::Text(String::from(name))),
            (Key::Field(fields.source), Value::Text(String::from(source))),
            (Key::Field(fields.read_only), Value::Bool(false)),
            (Key::Field(fields.time), Value::Time(Time::new(1_700_000_000, 0).expect("time"))),
            (Key::Field(fields.cloudtrail_event.expect("cloudtrail")), Value::Text(String::from(json))),
        ]));
        let root = BTreeMap::from([(Key::Field(fields.events), Value::List(vec![event]))]);
        (Record::encode(&Value::Map(root)).expect("record"), fields)
    }

    #[test]
    fn request_parameters_function_name_marks_parent_changed() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let (record, fields) = event_record_json(&service, "CreateFunction", "lambda.amazonaws.com", r#"{"requestParameters":{"functionName":"fn-1"}}"#);
        let mut events = Vec::new();
        append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events).expect("append");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].parent.id, "fn-1");
    }

    #[test]
    fn malformed_cloudtrail_json_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let (record, fields) = event_record_json(&service, "CreateFunction", "lambda.amazonaws.com", r#"{"requestParameters":{}}"#);
        let mut events = Vec::new();
        assert!(matches!(
            append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events),
            Err(HistoryError::Unreadable)
        ));
    }
}

#[cfg(test)]
mod mixed_resource_tests {
    use super::*;
    use super::tests::{cloudtrail_services, event_record_two_resources, fields_for};

    #[test]
    fn good_and_unreadable_resource_forces_full_read() {
        let services = cloudtrail_services();
        let service = services.get("cloudtrail").expect("cloudtrail");
        let record = event_record_two_resources(&service, "CreateFunction", "lambda.amazonaws.com", "AWS::Lambda::Function", "fn-1", "");
        let (fields, _) = fields_for(&service);
        let mut events = Vec::new();
        assert!(matches!(
            append_page(&record, fields, EventFilter { event_source: "lambda.amazonaws.com", parent_kind: "AWS::Lambda::Function", known_event_names: &BTreeSet::from(["CreateFunction"]) }, &mut events),
            Err(HistoryError::UnresolvableParent)
        ));
    }
}
