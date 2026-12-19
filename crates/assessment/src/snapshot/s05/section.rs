use super::*;

impl Clone for ReferenceOutcome<'_> {
    fn clone(&self) -> Self {
        self.clone_with_proof(self.verified.as_ref().filter(|proof| proof.standalone))
    }
}

impl<'a> ReferenceOutcome<'a> {
    fn clone_with_proof(&self, verified: Option<&VerifiedClaim<'a>>) -> Self {
        Self {
            from: self.from,
            relation: self.relation,
            provenance: self.provenance,
            target: self.target.clone(),
            resolution: self.resolution.clone(),
            evidence_keys: self.evidence_keys.clone(),
            verified: verified.cloned(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReferenceSection<'a> {
    entries: Vec<ReferenceOutcome<'a>>,
    encoded_size: usize,
}

impl Clone for ReferenceSection<'_> {
    fn clone(&self) -> Self {
        Self {
            entries: self
                .entries
                .iter()
                .map(|entry| entry.clone_with_proof(entry.verified.as_ref()))
                .collect(),
            encoded_size: self.encoded_size,
        }
    }
}

impl<'a> ReferenceSection<'a> {
    pub fn new(mut entries: Vec<ReferenceOutcome<'a>>) -> Result<Self, CodecError> {
        if entries.len() > MAX_SECTION_ENTRIES {
            return Err(CodecError::Bound);
        }
        if entries.capacity() > MAX_SECTION_ENTRIES {
            let mut compact = Vec::new();
            compact
                .try_reserve_exact(entries.len())
                .map_err(|_| CodecError::Bound)?;
            compact.append(&mut entries);
            entries = compact;
        }
        if let Some(first) = entries.iter().find_map(|entry| entry.verified.as_ref()) {
            let mut budget = ScanBudget::new();
            let mut requires_census = false;
            for entry in &entries {
                if matches!(entry.claimed_resolution(), Resolution::Unresolved) {
                    requires_census = true;
                    continue;
                }
                let proof = entry.verified.as_ref().ok_or(CodecError::Resolution)?;
                if !proof.standalone || proof.authority != first.authority {
                    return Err(CodecError::Resolution);
                }
                budget.debit(proof.scan_bytes)?;
            }
            if requires_census {
                for entry in &mut entries {
                    entry.verified = None;
                }
            }
        }
        let mut section = Self {
            entries,
            encoded_size: 0,
        };
        let mut size = Encoder::new(Size(0));
        section.write(&mut size).map_err(|_| CodecError::Bound)?;
        section.encoded_size = size.into_writer().0;
        Ok(section)
    }

    pub fn entries(&self) -> &[ReferenceOutcome<'a>] {
        &self.entries
    }

    pub fn edges_for_evidence<'s>(
        &'s self,
        key: &'s str,
    ) -> impl Iterator<Item = EvidenceEdge<'s>> + 's {
        self.entries.iter().filter_map(move |entry| {
            let proof = entry.verified.as_ref()?;
            entry.project_verified_edge(Some(key), proof)
        })
    }

    pub fn encode<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        self.write(encoder)
    }

    pub fn encode_to_vec(&self) -> Result<Vec<u8>, CodecError> {
        let mut output = Vec::new();
        output
            .try_reserve_exact(self.encoded_size)
            .map_err(|_| CodecError::Bound)?;
        {
            let mut encoder = Encoder::new(&mut output);
            self.write(&mut encoder)?;
        }
        Ok(output)
    }

    fn write<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        encoder.array(3).map_err(|_| CodecError::Encode)?;
        encoder.u8(VERSION).map_err(|_| CodecError::Encode)?;
        encoder
            .u32(u32::try_from(self.entries.len()).map_err(|_| CodecError::Bound)?)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .array(u64::try_from(self.entries.len()).map_err(|_| CodecError::Encode)?)
            .map_err(|_| CodecError::Encode)?;
        for entry in self.entries.iter() {
            entry.write(encoder)?;
        }
        Ok(())
    }

    pub fn decode_with_evidence(
        input: &'a [u8],
        endpoint_evidence: &EndpointEvidenceSet<'_>,
    ) -> Result<Self, CodecError> {
        Self::decode(input)?.revalidate(endpoint_evidence)
    }

    pub fn revalidate(self, evidence: &EndpointEvidenceSet<'_>) -> Result<Self, CodecError> {
        self.verify_entries(evidence, false)
    }

    pub(super) fn revalidate_snapshot(
        self,
        evidence: &EndpointEvidenceSet<'_>,
    ) -> Result<Self, CodecError> {
        self.verify_entries(evidence, true)
    }

    fn verify_entries(
        mut self,
        evidence: &EndpointEvidenceSet<'_>,
        whole_snapshot: bool,
    ) -> Result<Self, CodecError> {
        let mut budget = ScanBudget::new();
        let before = budget.remaining();
        for entry in &mut self.entries {
            entry.verified = entry.verify_resolution(evidence, &mut budget)?;
        }
        if let Some(grants) = &evidence.grants {
            grants.verify_complete(&self.entries, evidence, &mut budget, whole_snapshot)?;
            if let [entry] = self.entries.as_mut_slice() {
                entry.mark_standalone(before, &budget)?;
            }
        }
        Ok(self)
    }

    pub fn decode_from_snapshot(
        directory: &SectionDirectory,
        file: &'a [u8],
        entries: &[EndpointEvidence<'_>],
    ) -> Result<Self, CodecError> {
        let evidence = EndpointEvidenceSet::new(entries, directory, file)?;
        let edges = directory
            .verify(SectionKind::Edges, file)
            .map_err(|_| CodecError::Resolution)?;
        if edges.frame.version != VERSION {
            return Err(CodecError::Version);
        }
        let section = Self::decode(edges.bytes)?;
        if usize::try_from(edges.frame.count) != Ok(section.entries.len()) {
            return Err(CodecError::Resolution);
        }
        section.revalidate(&evidence)
    }

    pub(crate) fn decode_from_snapshot_with_evidence(
        directory: &SectionDirectory,
        file: &'a [u8],
        evidence: &EndpointEvidenceSet<'_>,
    ) -> Result<Self, CodecError> {
        let on_disk = SectionDirectory::from_file(file).map_err(|_| CodecError::Resolution)?;
        if &on_disk != directory {
            return Err(CodecError::Resolution);
        }
        let records = directory
            .verify(SectionKind::Records, file)
            .map_err(|_| CodecError::Resolution)?;
        let authority = directory
            .verify(SectionKind::Authority, file)
            .map_err(|_| CodecError::Resolution)?;
        if evidence.authority != [records.frame.digest, authority.frame.digest] {
            return Err(CodecError::Resolution);
        }
        let edges = directory
            .verify(SectionKind::Edges, file)
            .map_err(|_| CodecError::Resolution)?;
        if edges.frame.version != VERSION {
            return Err(CodecError::Version);
        }
        let section = Self::decode(edges.bytes)?;
        if usize::try_from(edges.frame.count) != Ok(section.entries.len()) {
            return Err(CodecError::Resolution);
        }
        section.revalidate_snapshot(evidence)
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, CodecError> {
        check_size(input.len())?;
        let mut decoder = Decoder::new(input);
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(3) {
            return Err(CodecError::Malformed);
        }
        if decoder.u8().map_err(|_| CodecError::Malformed)? != VERSION {
            return Err(CodecError::Version);
        }
        let count = usize::try_from(decoder.u32().map_err(|_| CodecError::Malformed)?)
            .map_err(|_| CodecError::Bound)?;
        if count > MAX_SECTION_ENTRIES {
            return Err(CodecError::Bound);
        }
        let declared = u64::try_from(count).map_err(|_| CodecError::Bound)?;
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(declared) {
            return Err(CodecError::Malformed);
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(count)
            .map_err(|_| CodecError::Bound)?;
        for _ in 0..count {
            entries.push(decode_outcome(&mut decoder)?);
        }
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        Self::new(entries)
    }
}
