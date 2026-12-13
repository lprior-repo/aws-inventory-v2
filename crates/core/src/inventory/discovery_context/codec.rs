use super::{
    ContextError, DiscoveryContext, DiscoveryFrame, MAX_DISCOVERY_CONTEXT_BYTES,
    MAX_DISCOVERY_FRAMES,
};
use crate::{
    inventory::{OperationId, ServiceId},
    record::{FieldId, MapRef, Record, RecordError, ValueRef},
};
use minicbor::Encoder;

pub(super) fn encode(context: &DiscoveryContext) -> Result<Record, ContextError> {
    let mut frames = [None; MAX_DISCOVERY_FRAMES];
    context.fill_ordered_frames(&mut frames);
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(context.encoded_len()?)
        .map_err(|_| RecordError::Allocation)?;
    let mut encoder = Encoder::new(bytes);
    macro_rules! write {
        ($expression:expr) => {
            $expression.map_err(|_| ContextError::Invalid)?;
        };
    }
    write!(encoder.map(2));
    write!(encoder.u32(1));
    write!(encoder.u32(1));
    write!(encoder.u32(2));
    write!(encoder.array(u64::try_from(context.depth).map_err(|_| ContextError::Bounds)?));
    for frame in frames.iter().take(context.depth).flatten() {
        write!(encoder.map(if frame.branch.is_some() { 7 } else { 6 }));
        write!(encoder.u32(1));
        write!(encoder.str(frame.service.as_str()));
        write!(encoder.u32(2));
        write!(encoder.str(frame.operation.as_str()));
        write!(encoder.u32(3));
        write!(encoder.u32(frame.ordinal));
        write!(encoder.u32(4));
        write!(encoder.bytes(frame.selected.as_bytes()));
        write!(encoder.u32(5));
        write!(encoder.bytes(frame.response.as_bytes()));
        write!(encoder.u32(6));
        write!(encoder.bytes(frame.request.as_bytes()));
        if let Some(branch) = &frame.branch {
            write!(encoder.u32(7));
            write!(encoder.str(branch));
        }
    }
    let record = Record::from_bytes(encoder.into_writer())?;
    if record.as_bytes().len() != context.encoded_len()?
        || record.as_bytes().len() > MAX_DISCOVERY_CONTEXT_BYTES
    {
        return Err(ContextError::Bounds);
    }
    Ok(record)
}

pub(super) fn decode(bytes: &[u8]) -> Result<DiscoveryContext, ContextError> {
    if bytes.len() > MAX_DISCOVERY_CONTEXT_BYTES {
        return Err(ContextError::Bounds);
    }
    let record = Record::from_bytes(bytes.to_vec())?;
    only(record.root(), &[1, 2])?;
    if !matches!(field(record.root(), 1)?, ValueRef::Int(1)) {
        return Err(ContextError::Invalid);
    }
    let ValueRef::List(list) = field(record.root(), 2)? else {
        return Err(ContextError::Invalid);
    };
    let frames = list.iter()?.try_fold(Vec::new(), |mut frames, entry| {
        if frames.len() >= MAX_DISCOVERY_FRAMES {
            return Err(ContextError::Bounds);
        }
        let ValueRef::Map(map) = entry? else {
            return Err(ContextError::Invalid);
        };
        only(map, &[1, 2, 3, 4, 5, 6, 7])?;
        let ValueRef::Int(ordinal) = field(map, 3)? else {
            return Err(ContextError::Invalid);
        };
        frames.push(
            DiscoveryFrame {
                service: ServiceId::parse(text(map, 1)?)?,
                operation: OperationId::parse(text(map, 2)?)?,
                ordinal: u32::try_from(ordinal).map_err(|_| ContextError::Invalid)?,
                branch: None,
                selected: nested(map, 4)?,
                response: nested(map, 5)?.into(),
                request: nested(map, 6)?.into(),
            }
            .with_branch(match map.get_field(FieldId::new(7)?)? {
                None => None,
                Some(ValueRef::Text(branch)) => Some(branch),
                _ => return Err(ContextError::Invalid),
            })?,
        );
        Ok::<_, ContextError>(frames)
    })?;
    frames
        .into_iter()
        .try_fold(DiscoveryContext::empty(), |context, frame| {
            context.push(frame)
        })
}

fn field(map: MapRef<'_>, id: u32) -> Result<ValueRef<'_>, ContextError> {
    map.get_field(FieldId::new(id)?)?
        .ok_or(ContextError::Invalid)
}
fn text(map: MapRef<'_>, id: u32) -> Result<&str, ContextError> {
    match field(map, id)? {
        ValueRef::Text(text) => Ok(text),
        _ => Err(ContextError::Invalid),
    }
}
fn nested(map: MapRef<'_>, id: u32) -> Result<Record, ContextError> {
    match field(map, id)? {
        ValueRef::Bytes(bytes) => Record::from_bytes(bytes.to_vec()).map_err(ContextError::from),
        _ => Err(ContextError::Invalid),
    }
}
fn only(map: MapRef<'_>, ids: &[u32]) -> Result<(), ContextError> {
    map.iter()?.try_for_each(|entry| match entry? {
        (crate::record::KeyRef::Field(id), _) if ids.contains(&id.value()) => Ok(()),
        _ => Err(ContextError::Invalid),
    })
}

pub(super) fn pushed_encoded_len(
    context: &DiscoveryContext,
    frame: &DiscoveryFrame,
) -> Result<usize, ContextError> {
    let count = context
        .depth
        .checked_add(1)
        .filter(|count| *count <= MAX_DISCOVERY_FRAMES)
        .ok_or(ContextError::Bounds)?;
    let previous_header = 4_usize
        .checked_add(argument_len(
            u64::try_from(context.depth).map_err(|_| ContextError::Bounds)?,
        ))
        .ok_or(ContextError::Bounds)?;
    let next_header = 4_usize
        .checked_add(argument_len(
            u64::try_from(count).map_err(|_| ContextError::Bounds)?,
        ))
        .ok_or(ContextError::Bounds)?;
    let additional = frame_encoded_len(frame)?;
    context
        .encoded_len
        .checked_sub(previous_header)
        .and_then(|size| size.checked_add(next_header))
        .and_then(|size| size.checked_add(additional))
        .filter(|size| *size <= MAX_DISCOVERY_CONTEXT_BYTES)
        .ok_or(ContextError::Bounds)
}

fn frame_encoded_len(frame: &DiscoveryFrame) -> Result<usize, ContextError> {
    let mut total = 7_usize
        .checked_add(argument_len(u64::from(frame.ordinal)))
        .ok_or(ContextError::Bounds)?;
    if let Some(branch) = &frame.branch {
        let branch_len = u64::try_from(branch.len()).map_err(|_| ContextError::Bounds)?;
        total = total
            .checked_add(1)
            .and_then(|size| size.checked_add(argument_len(branch_len)))
            .and_then(|size| size.checked_add(branch.len()))
            .ok_or(ContextError::Bounds)?;
    }
    [
        frame.service.as_str().len(),
        frame.operation.as_str().len(),
        frame.selected.as_bytes().len(),
        frame.response.as_bytes().len(),
        frame.request.as_bytes().len(),
    ]
    .into_iter()
    .try_fold(total, |size, length| {
        let length = u64::try_from(length).map_err(|_| ContextError::Bounds)?;
        size.checked_add(argument_len(length))
            .and_then(|size| size.checked_add(usize::try_from(length).ok()?))
            .filter(|size| *size <= MAX_DISCOVERY_CONTEXT_BYTES)
            .ok_or(ContextError::Bounds)
    })
}

fn argument_len(value: u64) -> usize {
    match value {
        0..=23 => 1,
        24..=255 => 2,
        256..=65_535 => 3,
        65_536..=4_294_967_295 => 5,
        _ => 9,
    }
}
