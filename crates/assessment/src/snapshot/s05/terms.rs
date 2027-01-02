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

    #[must_use]
    pub fn mode(&self) -> RelationTargetMode {
        self.mode
    }
    #[must_use]
    pub fn path(&self) -> &[u32] {
        match self.path.get(..self.path_len) {
            Some(path) => path,
            None => &[],
        }
    }
    #[must_use]
    pub fn value(&self) -> &'a str {
        self.value
    }

    fn write<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        encoder.u8(mode_code(self.mode))?;
        encoder.array(u64::try_from(self.path_len).map_err(|_| CodecError::Encode)?)?;
        for id in self.path() {
            encoder.u32(*id)?;
        }
        encoder.str(self.value)?;
        Ok(())
    }

    fn decode(decoder: &mut Decoder<'a>) -> Result<Self, CodecError> {
        let mode = mode_from_code(decoder.u8()?).ok_or(CodecError::Target)?;
        let count = array_len(decoder, MAX_PATH_FIELDS)?;
        let mut path = [0; MAX_PATH_FIELDS];
        let fields = path.get_mut(..count).ok_or(CodecError::Target)?;
        for field in fields.iter_mut() {
            *field = decoder.u32()?;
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
    let bounded_bytes = match bytes.get(..limit.saturating_add(9)) {
        Some(prefix) => prefix,
        None => bytes,
    };
    let mut bounded = Decoder::new(bounded_bytes);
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
    let len = decoder.array()?.ok_or(CodecError::Malformed)?;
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
    encoder.array(if compound { 8 } else { 7 })?;
    encoder.str(target.account)?;
    encoder.str(target.region)?;
    encoder.str(target.kind)?;
    target.primary.write(encoder)?;
    encoder.array(u64::try_from(target.candidate_kinds.len()).map_err(|_| CodecError::Encode)?)?;
    for kind in &target.candidate_kinds {
        encoder.str(kind)?;
    }
    if compound {
        encoder.array(u64::try_from(target.components.len()).map_err(|_| CodecError::Encode)?)?;
        for term in &target.components {
            encoder.array(3)?;
            term.write(encoder)?;
        }
    }
    Ok(())
}

fn decode_components<'a>(
    decoder: &mut Decoder<'a>,
    resolved_count: usize,
    terms: &mut Vec<ReferenceTerm<'a>>,
) -> Result<(), CodecError> {
    for _ in 0..resolved_count {
        if decoder.array()? != Some(3) {
            return Err(CodecError::Malformed);
        }
        terms.push(ReferenceTerm::decode(decoder)?);
    }
    Ok(())
}

pub(super) fn decode_reference<'a>(decoder: &mut Decoder<'a>) -> Result<Reference<'a>, CodecError> {
    let compound = match decoder.array()? {
        Some(7) => false,
        Some(8) => true,
        _ => return Err(CodecError::Malformed),
    };
    let account = read_text(decoder, 12, CodecError::Target)?;
    let region = read_text(decoder, 64, CodecError::Target)?;
    let kind = read_text(decoder, 256, CodecError::Target)?;
    let primary = ReferenceTerm::decode(decoder)?;
    let count = array_len(decoder, MAX_CANDIDATES)?;
    let mut kinds = crate::try_vec_exact(count, CodecError::Bound)?;
    for _ in 0..count {
        kinds.push(read_text(decoder, 256, CodecError::Target)?);
    }
    validate_reference_parts(account, region, kind, &kinds)?;
    let mut terms = Vec::new();
    if compound {
        let resolved_count = array_len(decoder, MAX_COMPONENTS)?;
        if resolved_count == 0 {
            return Err(CodecError::Target);
        }
        terms
            .try_reserve_exact(resolved_count)
            .map_err(|_| CodecError::Bound)?;
        decode_components(decoder, resolved_count, &mut terms)?;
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
