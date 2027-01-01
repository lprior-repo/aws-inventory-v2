mod stack;
use super::{KeyRef, RecordError, readers};
use minicbor::{Decoder, data::Type};
use stack::Frames;
use std::cmp::Ordering;

#[derive(Clone, Copy)]
enum Reachability {
    Reachable,
    Opaque,
}

#[derive(Clone, Copy)]
enum Frame<'a> {
    Items(u64, Reachability),
    MapKey {
        remaining: u64,
        previous: Option<KeyRef<'a>>,
    },
    MapValue {
        remaining: u64,
        previous: KeyRef<'a>,
    },
    Array,
    IndefMapKey,
    IndefMapValue,
}

impl Frame<'_> {
    const fn complete(self) -> bool {
        matches!(self, Self::Items(0, _) | Self::MapKey { remaining: 0, .. })
    }

    const fn reachability(self) -> Reachability {
        match self {
            Self::Items(_, reachability) => reachability,
            Self::MapValue { .. } => Reachability::Reachable,
            Self::MapKey { .. } | Self::Array | Self::IndefMapKey | Self::IndefMapValue => {
                Reachability::Opaque
            }
        }
    }
}

pub(super) fn validate(d: &mut Decoder<'_>, limit: Option<usize>) -> Result<(), RecordError> {
    match limit {
        Some(present_limit) => validate_bounded(d, present_limit),
        None => validate_frames(d, Frames::dynamic()),
    }
}

fn validate_bounded(d: &mut Decoder<'_>, limit: usize) -> Result<(), RecordError> {
    let mut storage = [None; super::MAX_DEPTH];
    validate_frames(d, Frames::inline(&mut storage, limit)?)
}

fn validate_frames<'a>(d: &mut Decoder<'a>, mut frames: Frames<'a, '_>) -> Result<(), RecordError> {
    read_item(d, &mut frames, Reachability::Reachable)?;

    let steps = d
        .input()
        .len()
        .checked_mul(2)
        .and_then(|n| n.checked_add(2))
        .ok_or(RecordError::SizeLimit)?;
    let Some(result) = (0..steps).find_map(|_| match step(d, &mut frames) {
        Ok(true) => Some(Ok(())),
        Ok(false) => None,
        Err(err) => Some(Err(err)),
    }) else {
        return Err(RecordError::Malformed {
            offset: d.position(),
        });
    };
    result
}

fn step<'a>(d: &mut Decoder<'a>, frames: &mut Frames<'a, '_>) -> Result<bool, RecordError> {
    let Some(frame) = frames.last().copied() else {
        return Ok(true);
    };
    let error = RecordError::Malformed {
        offset: d.position(),
    };
    if frame.complete() {
        frames.pop().ok_or(error)?;
        return Ok(false);
    }
    if d.datatype()? == Type::Break {
        return close(d, frames, &frame);
    }
    read_next(d, frames, &frame)
}

fn read_next<'a>(
    d: &mut Decoder<'a>,
    frames: &mut Frames<'a, '_>,
    frame: &Frame<'a>,
) -> Result<bool, RecordError> {
    let error = RecordError::Malformed {
        offset: d.position(),
    };
    let current = frames.last_mut().ok_or(error)?;
    if let Frame::MapKey {
        remaining,
        previous,
    } = *frame
    {
        read_key(d, current, remaining, &previous)?;
        return Ok(false);
    }
    let reachability = frame.reachability();
    advance(current, d.position())?;
    read_item(d, frames, reachability)?;
    Ok(false)
}

fn read_key<'a>(
    d: &mut Decoder<'a>,
    frame: &mut Frame<'a>,
    remaining: u64,
    previous: &Option<KeyRef<'a>>,
) -> Result<(), RecordError> {
    let offset = d.position();
    let key = readers::read_key(d)?;
    match previous.map(|item_previous| item_previous.cmp(&key)) {
        Some(Ordering::Equal) => return Err(RecordError::DuplicateKey { offset }),
        Some(Ordering::Greater) => return Err(RecordError::KeyOutOfOrder { offset }),
        _ => {}
    }
    *frame = Frame::MapValue {
        remaining,
        previous: key,
    };
    Ok(())
}

fn advance(frame: &mut Frame<'_>, offset: usize) -> Result<(), RecordError> {
    let decrement = |n: u64| n.checked_sub(1).ok_or(RecordError::Malformed { offset });
    *frame = match *frame {
        Frame::Items(n, reachability) => Frame::Items(decrement(n)?, reachability),
        Frame::MapValue {
            remaining,
            previous,
        } => Frame::MapKey {
            remaining: decrement(remaining)?,
            previous: Some(previous),
        },
        Frame::IndefMapKey => Frame::IndefMapValue,
        Frame::IndefMapValue => Frame::IndefMapKey,
        Frame::MapKey { .. } => return Err(RecordError::Malformed { offset }),
        Frame::Array => Frame::Array,
    };
    Ok(())
}

fn close(
    d: &mut Decoder<'_>,
    frames: &mut Frames<'_, '_>,
    frame: &Frame<'_>,
) -> Result<bool, RecordError> {
    if !matches!(frame, Frame::Array | Frame::IndefMapKey) {
        return Err(RecordError::Malformed {
            offset: d.position(),
        });
    }
    d.skip()?;
    frames.pop().ok_or_else(|| RecordError::Malformed {
        offset: d.position(),
    })?;
    Ok(false)
}

fn read_item<'a>(
    d: &mut Decoder<'a>,
    frames: &mut Frames<'a, '_>,
    reachability: Reachability,
) -> Result<(), RecordError> {
    let resolved_reachability = if read_tags(d)? {
        Reachability::Opaque
    } else {
        reachability
    };
    let found = d.datatype()?;
    let frame = if matches!(found, Type::Array | Type::ArrayIndef) {
        match d.array()? {
            Some(n) => Frame::Items(n, resolved_reachability),
            None => Frame::Array,
        }
    } else if matches!(found, Type::Map | Type::MapIndef) {
        map_frame(d.map()?, d.position(), resolved_reachability)?
    } else {
        d.skip()?;
        return Ok(());
    };
    frames.push(frame)
}

fn read_tags(d: &mut Decoder<'_>) -> Result<bool, RecordError> {
    let mut tagged = false;

    for _ in 0..d.input().len() {
        let found = d.datatype()?;
        if found == Type::Break {
            return Err(RecordError::Malformed {
                offset: d.position(),
            });
        }
        if found != Type::Tag {
            return Ok(tagged);
        }
        d.tag()?;
        tagged = true;
    }
    Err(RecordError::Malformed {
        offset: d.position(),
    })
}

fn map_frame(
    count: Option<u64>,
    offset: usize,
    reachability: Reachability,
) -> Result<Frame<'static>, RecordError> {
    match (count, reachability) {
        (Some(remaining), Reachability::Reachable) => {
            remaining
                .checked_mul(2)
                .ok_or(RecordError::Malformed { offset })?;
            Ok(Frame::MapKey {
                remaining,
                previous: None,
            })
        }
        (Some(n), Reachability::Opaque) => n
            .checked_mul(2)
            .map(|items_n| Frame::Items(items_n, Reachability::Opaque))
            .ok_or(RecordError::Malformed { offset }),
        (None, _) => Ok(Frame::IndefMapKey),
    }
}
