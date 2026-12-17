use super::{
    AccountId, CodecError, Decoder, Encoder, Kind, MAX_CANDIDATES, MAX_PATH_FIELDS, Reference,
    Region, RelationTargetMode, ResourceId, Write, candidate_kind_admitted, mode_code,
    mode_from_code, path_admitted,
};
use inventory_core::record::FieldId;

pub const MAX_COMPONENTS: usize = 7;

pub(super) fn all_match<T>(
    terms: impl IntoIterator<Item = T>,
    mut matches: impl FnMut(T) -> Result<bool, CodecError>,
) -> Result<bool, CodecError> {
    let mut result = Ok(true);
    for term in terms {
        match matches(term) {
            Ok(true) => {}
            Err(CodecError::Resolution) => result = Err(CodecError::Resolution),
            definite => return definite,
        }
    }
    result
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceTerm<'a> {
    mode: RelationTargetMode,
    path: [u32; MAX_PATH_FIELDS],
    path_len: usize,
    value: &'a str,
}

impl<'a> ReferenceTerm<'a> {
    pub fn new(mode: RelationTargetMode, path: &[u32], value: &'a str) -> Result<Self, CodecError> {
        if !path_admitted(mode_code(mode), path.len())
            || !ResourceId::is_valid(value)
            || path.iter().any(|id| FieldId::new(*id).is_err())
        {
            return Err(CodecError::Target);
        }
        let mut stored_path = [0; MAX_PATH_FIELDS];
        stored_path
            .get_mut(..path.len())
            .ok_or(CodecError::Target)?
            .copy_from_slice(path);
        Ok(Self {
            mode,
            path: stored_path,
            path_len: path.len(),
            value,
        })
    }

    pub fn mode(&self) -> RelationTargetMode {
        self.mode
    }
    pub fn path(&self) -> &[u32] {
        self.path.get(..self.path_len).unwrap_or_default()
    }
    pub fn value(&self) -> &'a str {
        self.value
    }

    fn write<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        encoder
            .u8(mode_code(self.mode))
            .map_err(|_| CodecError::Encode)?;
        encoder
            .array(u64::try_from(self.path_len).map_err(|_| CodecError::Encode)?)
            .map_err(|_| CodecError::Encode)?;
        for id in self.path() {
            encoder.u32(*id).map_err(|_| CodecError::Encode)?;
        }
        encoder.str(self.value).map_err(|_| CodecError::Encode)?;
        Ok(())
    }

    fn decode(decoder: &mut Decoder<'a>) -> Result<Self, CodecError> {
        let mode = mode_from_code(decoder.u8().map_err(|_| CodecError::Malformed)?)
            .ok_or(CodecError::Target)?;
        let count = array_len(decoder, MAX_PATH_FIELDS)?;
        let mut path = [0; MAX_PATH_FIELDS];
        let fields = path.get_mut(..count).ok_or(CodecError::Target)?;
        for field in fields.iter_mut() {
            *field = decoder.u32().map_err(|_| CodecError::Malformed)?;
        }
        Self::new(mode, fields, read_text(decoder, 4096, CodecError::Target)?)
    }
}

pub(super) fn validate_reference_parts(
    account: &str,
    region: &str,
    kind: &str,
    kinds: &[&str],
) -> Result<(), CodecError> {
    if !AccountId::is_valid(account)
        || !Region::is_valid(region)
        || !Kind::is_valid(kind)
        || kinds.len() > MAX_CANDIDATES
        || kinds.iter().any(|entry| !Kind::is_valid(entry))
    {
        return Err(CodecError::Target);
    }
    let ordered = kinds
        .iter()
        .zip(kinds.iter().skip(1))
        .all(|(left, right)| left < right);
    if !candidate_kind_admitted(kinds.len(), ordered, kinds.contains(&kind)) {
        return Err(CodecError::Target);
    }
    Ok(())
}

pub(super) fn read_text<'a>(
    decoder: &mut Decoder<'a>,
    limit: usize,
    error: CodecError,
) -> Result<&'a str, CodecError> {
    let start = decoder.position();
    let bytes = decoder.input().get(start..).ok_or(CodecError::Malformed)?;
    let mut bounded = Decoder::new(bytes.get(..limit.saturating_add(9)).unwrap_or(bytes));
    let text = bounded.str().map_err(|_| CodecError::Malformed)?;
    if text.len() > limit {
        return Err(error);
    }
    decoder.set_position(
        start
            .checked_add(bounded.position())
            .ok_or(CodecError::Bound)?,
    );
    Ok(text)
}

fn array_len(decoder: &mut Decoder<'_>, max: usize) -> Result<usize, CodecError> {
    let len = decoder
        .array()
        .map_err(|_| CodecError::Malformed)?
        .ok_or(CodecError::Malformed)?;
    usize::try_from(len)
        .ok()
        .filter(|size| *size <= max)
        .ok_or(CodecError::Target)
}

pub(super) fn write_reference<W: Write>(
    encoder: &mut Encoder<W>,
    target: &Reference<'_>,
) -> Result<(), CodecError> {
    let compound = !target.components.is_empty();
    encoder
        .array(if compound { 8 } else { 7 })
        .map_err(|_| CodecError::Encode)?;
    encoder
        .str(target.account)
        .map_err(|_| CodecError::Encode)?;
    encoder.str(target.region).map_err(|_| CodecError::Encode)?;
    encoder.str(target.kind).map_err(|_| CodecError::Encode)?;
    target.primary.write(encoder)?;
    encoder
        .array(u64::try_from(target.candidate_kinds.len()).map_err(|_| CodecError::Encode)?)
        .map_err(|_| CodecError::Encode)?;
    for kind in &target.candidate_kinds {
        encoder.str(kind).map_err(|_| CodecError::Encode)?;
    }
    if compound {
        encoder
            .array(u64::try_from(target.components.len()).map_err(|_| CodecError::Encode)?)
            .map_err(|_| CodecError::Encode)?;
        for term in &target.components {
            encoder.array(3).map_err(|_| CodecError::Encode)?;
            term.write(encoder)?;
        }
    }
    Ok(())
}

pub(super) fn decode_reference<'a>(decoder: &mut Decoder<'a>) -> Result<Reference<'a>, CodecError> {
    let compound = match decoder.array().map_err(|_| CodecError::Malformed)? {
        Some(7) => false,
        Some(8) => true,
        _ => return Err(CodecError::Malformed),
    };
    let account = read_text(decoder, 12, CodecError::Target)?;
    let region = read_text(decoder, 64, CodecError::Target)?;
    let kind = read_text(decoder, 256, CodecError::Target)?;
    let primary = ReferenceTerm::decode(decoder)?;
    let count = array_len(decoder, MAX_CANDIDATES)?;
    let mut kinds = Vec::new();
    kinds
        .try_reserve_exact(count)
        .map_err(|_| CodecError::Bound)?;
    for _ in 0..count {
        kinds.push(read_text(decoder, 256, CodecError::Target)?);
    }
    validate_reference_parts(account, region, kind, &kinds)?;
    let mut terms = Vec::new();
    if compound {
        let count = array_len(decoder, MAX_COMPONENTS)?;
        if count == 0 {
            return Err(CodecError::Target);
        }
        terms
            .try_reserve_exact(count)
            .map_err(|_| CodecError::Bound)?;
        for _ in 0..count {
            if decoder.array().map_err(|_| CodecError::Malformed)? != Some(3) {
                return Err(CodecError::Malformed);
            }
            terms.push(ReferenceTerm::decode(decoder)?);
        }
    }
    Ok(Reference {
        account,
        region,
        kind,
        primary,
        candidate_kinds: kinds.into_boxed_slice(),
        components: terms.into_boxed_slice(),
    })
}
