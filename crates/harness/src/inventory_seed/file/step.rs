use super::{
    RawStep, SeedError, SeedInput, SeedOutputCheck, SeedStep, StepId, descriptor, expand::Bindings,
    field, keys, path, value,
};

pub(super) fn convert(
    service: &str,
    raw: &RawStep<'_>,
    id: StepId,
    bindings: &Bindings<'_>,
    position: usize,
    index: u16,
) -> Result<SeedStep, SeedError> {
    let inputs = inputs(raw, bindings, position, index)?;
    let owned_service = raw.service.map_or(service, |value| value).to_owned();
    let step = match raw.identity {
        Some(identity) => SeedStep::new(
            id,
            owned_service,
            raw.operation.into(),
            raw.kind.into(),
            seed_identity(identity)?,
            inputs,
        ),
        None => SeedStep::auxiliary(id, owned_service, raw.operation.into(), inputs),
    };
    Ok(step
        .with_response_checks(checks(raw)?)
        .with_scope(raw.scope)
        .with_retry_on(raw.retry_on.map(str::to_owned)))
}

fn inputs(
    raw: &RawStep<'_>,
    bindings: &Bindings<'_>,
    position: usize,
    index: u16,
) -> Result<Vec<SeedInput>, SeedError> {
    raw.inputs
        .iter()
        .map(|(name, input)| {
            Ok(SeedInput::new(
                path(name)?,
                value::convert(input, bindings, position, index)?,
            ))
        })
        .collect()
}

fn checks(raw: &RawStep<'_>) -> Result<Vec<SeedOutputCheck>, SeedError> {
    raw.checks
        .iter()
        .map(|(output, input)| {
            let inner_input = input
                .as_str()
                .ok_or(SeedError::Invalid("seed check must name an input path"))?;
            Ok(SeedOutputCheck::new(path(output)?, path(inner_input)?))
        })
        .collect()
}

fn seed_identity(value: &toml::Value) -> Result<super::super::SeedIdentity, SeedError> {
    use super::super::SeedIdentity;
    if let Some(present_value) = value.as_str() {
        return Ok(SeedIdentity::Response(path(present_value)?));
    }
    let resolved_value = descriptor::table(value)?;
    if resolved_value.contains_key("list") {
        keys(resolved_value, &["list", "member", "count"])?;
        let count = resolved_value
            .get("count")
            .and_then(toml::Value::as_integer)
            .and_then(|count| usize::try_from(count).ok())
            .ok_or(SeedError::Invalid(
                "seed response identity count must be an integer",
            ))?;
        return Ok(SeedIdentity::ResponseList {
            list: path(field(resolved_value, "list")?)?,
            member: path(field(resolved_value, "member")?)?,
            count,
        });
    }
    keys(resolved_value, &["input", "template"])?;
    let template = resolved_value
        .get("template")
        .map(|_| field(resolved_value, "template").map(str::to_owned))
        .transpose()?;
    Ok(SeedIdentity::Request {
        input_field: path(field(resolved_value, "input")?)?,
        template,
    })
}
