use super::{
    SnapshotIdentity, s01, s01::VerifiedSection, s02::SweepSnapshot, s04::TagHistory,
    s07::FrameValidationError, s08,
};
use inventory_core::inventory::{ResourceId, ResourceKey, ScopeKey, ScopeOutcome, TagSource};
use inventory_engine::inventory::PageCommit;
use sha2::{Digest, Sha256};
use std::sync::Arc;

mod decision;
#[cfg(kani)]
mod proofs;

const SNAPSHOT_MAJOR: u16 = 1;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error("snapshot file exceeds the size limit")]
    FileSize,
    #[error("snapshot section exceeds the size limit")]
    SectionSize,
    #[error("snapshot section range is invalid")]
    SectionRange,
    #[error("snapshot does not contain the complete required section set")]
    Incomplete,
    #[error(transparent)]
    Payload(#[from] FrameValidationError),
    #[error(transparent)]
    Directory(#[from] s01::DirectoryError),
    #[error(transparent)]
    Identity(#[from] super::IdentityMismatch),
    #[error(transparent)]
    Tags(#[from] super::s04::TagCodecError),
}

#[derive(Debug, PartialEq, Eq)]
pub struct SnapshotManifest<'snapshot, 'file> {
    pub major: u16,
    pub identity: SnapshotIdentity<'file>,
    pub finished_at_ms: i64,
    pub frames: &'snapshot [s01::SectionFrame],
}

#[derive(Debug)]
pub struct Snapshot<'a> {
    directory: s01::SectionDirectory,
    identity: SnapshotIdentity<'a>,
    finished_at_ms: i64,
    sweep: Arc<SweepSnapshot>,
    generation: [u8; 32],
    sections: [Option<VerifiedSection<'a>>; s01::MAX_SECTIONS],
}

impl<'a> Snapshot<'a> {
    fn validate_tag_scopes(&self) -> Result<(), SnapshotError> {
        for history in self.tag_histories()? {
            let history = history?;
            if !history_scope_is_complete(&self.sweep, history.resource()) {
                return Err(FrameValidationError::InvalidPayload.into());
            }
        }
        Ok(())
    }
    pub fn manifest(&self) -> SnapshotManifest<'_, 'a> {
        SnapshotManifest {
            major: SNAPSHOT_MAJOR,
            identity: SnapshotIdentity {
                partition: self.identity.partition,
                catalog_digest: self.identity.catalog_digest,
            },
            finished_at_ms: self.finished_at_ms,
            frames: self.directory.frames(),
        }
    }

    pub fn identity(&self) -> &SnapshotIdentity<'a> {
        &self.identity
    }

    pub fn finished_at_ms(&self) -> i64 {
        self.finished_at_ms
    }

    pub const fn generation(&self) -> [u8; 32] {
        self.generation
    }

    pub fn section(&self, kind: s01::SectionKind) -> Option<VerifiedSection<'a>> {
        self.sections
            .get(usize::from(kind.byte()))
            .copied()
            .flatten()
    }

    pub fn tag_histories(
        &self,
    ) -> Result<impl Iterator<Item = Result<TagHistory<'a>, SnapshotError>> + use<'a>, SnapshotError>
    {
        let section = self
            .section(s01::SectionKind::Tags)
            .ok_or(SnapshotError::Incomplete)?;
        let mut decoder = minicbor::Decoder::new(section.bytes);
        decoder
            .array()
            .map_err(|_| FrameValidationError::InvalidPayload)?;
        Ok((0..section.frame.count).map(move |_| {
            let bytes = decoder
                .bytes()
                .map_err(|_| FrameValidationError::InvalidPayload)?;
            Ok(TagHistory::decode(bytes)?)
        }))
    }

    pub fn tag_histories_with_sweep(
        &self,
    ) -> Result<
        impl Iterator<Item = Result<super::s17::SweepTagHistory<'a>, SnapshotError>> + use<'a>,
        SnapshotError,
    > {
        let histories = self.tag_histories()?;
        let sweep = Arc::clone(&self.sweep);
        Ok(histories.map(move |history| {
            Ok(super::s17::SweepTagHistory::new(
                history?,
                Arc::clone(&sweep),
            ))
        }))
    }

    pub fn sweep_id(&self) -> &ResourceId {
        self.sweep.identity().sweep_id()
    }
    pub fn reconciled_page_commit<'e>(
        &'e self,
        page: PageCommit,
        additional_evidence: &[super::s17::SweepTagHistory<'e>],
    ) -> Result<super::s17::ReconciledPageCommit<'e>, super::s17::TagReconcileError>
    where
        'a: 'e,
    {
        let snapshot_sweep = self.sweep.identity().sweep_id().as_str().as_bytes();
        let page_sweep = page.lease.sweep().as_str().as_bytes();
        if !super::s17::sweep_context_matches(snapshot_sweep, page_sweep, None)
            || page.tags.iter().any(|observation| {
                !super::s17::sweep_context_matches(
                    snapshot_sweep,
                    page_sweep,
                    observation
                        .observed_sweep()
                        .map(|observed| observed.as_str().as_bytes()),
                )
            })
        {
            return Err(super::s17::TagReconcileError::SweepContextMismatch);
        }
        if !page_scope_is_complete(&self.sweep, page.lease.scope())
            || page.tags.iter().any(|tag| {
                &tag.resource().account != page.lease.scope().account()
                    || &tag.resource().region != page.lease.scope().region()
            })
        {
            return Err(super::s17::TagReconcileError::ScopeContextMismatch);
        }
        let mut evidence = if page.tags.is_empty() {
            Vec::new()
        } else {
            self.tag_histories_with_sweep()
                .map_err(|_| super::s17::TagReconcileError::InvalidHistory)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| super::s17::TagReconcileError::InvalidHistory)?
        };
        if additional_evidence.iter().any(|candidate| {
            !history_scope_is_complete(candidate.sweep(), candidate.history().resource())
        }) {
            return Err(super::s17::TagReconcileError::ScopeContextMismatch);
        }
        evidence.extend_from_slice(additional_evidence);
        Ok(super::s17::ReconciledPageCommit::new(page, evidence))
    }

    pub fn reconcile_tag_histories(
        &self,
        listing: &super::s17::SweepTagHistory<'_>,
        dedicated: Option<&super::s17::SweepTagHistory<'_>>,
    ) -> Result<super::s17::TagReconciliation, super::s17::TagReconcileError> {
        if listing.sweep() != self.sweep.as_ref() {
            return Err(super::s17::TagReconcileError::SweepContextMismatch);
        }
        if !history_scope_is_complete(listing.sweep(), listing.history().resource()) {
            return Err(super::s17::TagReconcileError::ScopeContextMismatch);
        }
        if dedicated
            .is_some_and(|history| history.history().resource() != listing.history().resource())
        {
            return Err(super::s17::TagReconcileError::ResourceMismatch);
        }
        if dedicated.is_some_and(|history| {
            !history_scope_is_complete(history.sweep(), history.history().resource())
        }) {
            return Err(super::s17::TagReconcileError::ScopeContextMismatch);
        }
        let result = super::s17::reconcile_snapshot_history(
            listing.history(),
            listing.sweep_id(),
            dedicated.map(|history| (history.history(), history.sweep_id())),
        )?;
        super::s17::history_reconciliation_observation(result)
    }

    pub fn reconcile_resource_tags(
        &self,
        resource: &ResourceKey,
    ) -> Result<Option<super::s17::TagReconciliation>, super::s17::TagReconcileError> {
        let mut listing = None;
        let mut dedicated = None;
        for history in self
            .tag_histories()
            .map_err(|_| super::s17::TagReconcileError::InvalidHistory)?
        {
            let history = history.map_err(|_| super::s17::TagReconcileError::InvalidHistory)?;
            if history.resource() != resource {
                continue;
            }
            let slot = match history.source() {
                TagSource::Inline => &mut listing,
                TagSource::Dedicated => &mut dedicated,
            };
            if slot.replace(history).is_some() {
                return Err(super::s17::TagReconcileError::InvalidHistory);
            }
        }
        let Some(listing) = listing else {
            return if dedicated.is_some() {
                Err(super::s17::TagReconcileError::InvalidListingSource)
            } else {
                Ok(None)
            };
        };
        let listing = super::s17::SweepTagHistory::new(listing, Arc::clone(&self.sweep));
        let dedicated = dedicated
            .map(|history| super::s17::SweepTagHistory::new(history, Arc::clone(&self.sweep)));
        self.reconcile_tag_histories(&listing, dedicated.as_ref())
            .map(Some)
    }
}

pub fn open<'a>(
    expected: &SnapshotIdentity<'_>,
    file: &'a [u8],
) -> Result<Snapshot<'a>, SnapshotError> {
    let file_length = u64::try_from(file.len()).map_err(|_| SnapshotError::FileSize)?;
    admit_file_length(file_length)?;
    preflight_directory_frames(file)?;
    let directory = s01::SectionDirectory::from_file(file)?;
    validate_required_sections(&directory, file_length)?;
    let identity_section = directory.verify(s01::SectionKind::Identity, file)?;
    if identity_section.frame.count != 1 {
        return Err(FrameValidationError::InvalidCount.into());
    }
    let identity = s08::validate_identity(identity_section.bytes)?;
    let partition_matches = expected.partition == identity.partition;
    let catalog_matches = expected.catalog_digest == identity.catalog_digest;
    if !decision::interpretation_admitted(SNAPSHOT_MAJOR, partition_matches, catalog_matches) {
        return Err(super::IdentityMismatch {
            major: SNAPSHOT_MAJOR,
            partition_matches,
            catalog_matches,
        }
        .into());
    }
    let sweep_section = directory.verify(s01::SectionKind::Sweep, file)?;
    let sweep = s08::validate_sweep(sweep_section, identity.partition)?;
    let finished_at_ms = sweep.identity().finished_at().value();
    let mut sections = [None; s01::MAX_SECTIONS];
    for frame in directory.frames() {
        let section = match frame.kind {
            s01::SectionKind::Identity => identity_section,
            s01::SectionKind::Sweep => sweep_section,
            kind => {
                let section = directory.verify(kind, file)?;
                s08::validate_typed_section(section, identity.partition)?;
                section
            }
        };
        let slot = sections
            .get_mut(usize::from(frame.kind.byte()))
            .ok_or(SnapshotError::Incomplete)?;
        *slot = Some(section);
    }
    let snapshot = Snapshot {
        directory,
        identity,
        finished_at_ms,
        sweep: Arc::new(sweep),
        generation: Sha256::digest(file).into(),
        sections,
    };
    snapshot.validate_tag_scopes()?;
    Ok(snapshot)
}

fn history_scope_is_complete(sweep: &SweepSnapshot, resource: &ResourceKey) -> bool {
    scope_axes_are_complete(sweep, &resource.account, &resource.region)
}

fn page_scope_is_complete(sweep: &SweepSnapshot, scope: &ScopeKey) -> bool {
    sweep
        .identity()
        .accounts()
        .binary_search(scope.account())
        .is_ok()
        && sweep
            .identity()
            .regions()
            .binary_search(scope.region())
            .is_ok()
        && sweep
            .identity()
            .services()
            .binary_search(scope.service())
            .is_ok()
        && sweep
            .identity()
            .operations()
            .binary_search(scope.operation())
            .is_ok()
        && sweep.coverage().iter().any(|coverage| {
            coverage.account() == scope.account()
                && coverage.region() == scope.region()
                && coverage.service() == scope.service()
                && coverage.operation() == scope.operation()
                && coverage.outcome() == ScopeOutcome::Complete
        })
}

fn scope_axes_are_complete(
    sweep: &SweepSnapshot,
    account: &inventory_core::inventory::AccountId,
    region: &inventory_core::inventory::Region,
) -> bool {
    if sweep.identity().accounts().binary_search(account).is_err()
        || sweep.identity().regions().binary_search(region).is_err()
    {
        return false;
    }
    let Some(expected) = sweep
        .identity()
        .services()
        .len()
        .checked_mul(sweep.identity().operations().len())
        .filter(|count| *count <= super::s02::MAX_SWEEP_COVERAGE)
    else {
        return false;
    };
    let mut found = 0_usize;
    for coverage in sweep
        .coverage()
        .iter()
        .filter(|coverage| coverage.account() == account && coverage.region() == region)
    {
        if coverage.outcome() != ScopeOutcome::Complete {
            return false;
        }
        let Some(next) = found.checked_add(1) else {
            return false;
        };
        found = next;
    }
    found == expected
}

fn preflight_directory_frames(file: &[u8]) -> Result<(), SnapshotError> {
    let mut decoder = minicbor::Decoder::new(file);
    if !matches!(decoder.array(), Ok(Some(4))) || !matches!(decoder.u8(), Ok(1)) {
        return Ok(());
    }
    if decoder.u8().is_err() {
        return Ok(());
    }
    let count = match decoder.u8() {
        Ok(count) if usize::from(count) <= s01::MAX_SECTIONS => u64::from(count),
        _ => return Ok(()),
    };
    if decoder.array().ok().flatten() != Some(count) {
        return Ok(());
    }
    for _ in 0..count {
        if !matches!(decoder.array(), Ok(Some(7))) {
            return Ok(());
        }
        if decoder.u8().is_err()
            || decoder.u8().is_err()
            || decoder.u8().is_err()
            || decoder.u32().is_err()
            || decoder.u64().is_err()
        {
            return Ok(());
        }
        let length = match decoder.u64() {
            Ok(length) => length,
            Err(_) => return Ok(()),
        };
        if length > s01::MAX_SECTION_BYTES {
            return Err(SnapshotError::SectionSize);
        }
        if !matches!(decoder.bytes(), Ok(digest) if digest.len() == 32) {
            return Ok(());
        }
    }
    Ok(())
}

fn validate_required_sections(
    directory: &s01::SectionDirectory,
    file_length: u64,
) -> Result<(), SnapshotError> {
    let frames = directory.frames();
    let mut seen = 0_u8;
    for frame in frames {
        preflight_frame(frame, file_length)?;
        if frame.kind != s01::SectionKind::Reserved {
            seen |= frame.kind.bit();
        }
    }
    let known = usize::try_from(seen.count_ones()).map_err(|_| SnapshotError::Incomplete)?;
    if !decision::required_sections_admitted(directory.required_bitmap(), known, seen) {
        return Err(SnapshotError::Incomplete);
    }
    if frames
        .last()
        .and_then(|frame| frame.offset.checked_add(frame.length))
        != Some(file_length)
    {
        return Err(FrameValidationError::LengthMismatch.into());
    }
    Ok(())
}

fn admit_file_length(file_length: u64) -> Result<(), SnapshotError> {
    if decision::file_size_admitted(file_length) {
        Ok(())
    } else {
        Err(SnapshotError::FileSize)
    }
}

fn preflight_frame(frame: &s01::SectionFrame, file_length: u64) -> Result<(), SnapshotError> {
    if !decision::section_size_admitted(frame.length) {
        return Err(SnapshotError::SectionSize);
    }
    if !decision::range_admitted(frame.offset, frame.length, file_length) {
        return Err(SnapshotError::SectionRange);
    }
    Ok(())
}
