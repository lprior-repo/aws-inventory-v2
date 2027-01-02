#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::maps::graph::{GraphError, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::layout::{MAX_LAYOUT_COLUMNS, layout};
use inventory_assessment::maps::png::{
    MAX_PNG_BYTES, MAX_PNG_HEIGHT, MAX_PNG_MEMORY_BYTES, MAX_PNG_PIXELS, MAX_PNG_WIDTH,
    PngDimensions, PngError, PngPublication, render_png, render_png_with_dimensions,
    render_snapshot_png,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope, ResolutionStatus,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};

const CANDIDATE_KINDS: &[&str] = &["aws::ec2::instance"];
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::instance_key(id)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_endpoint(id)
}

fn edge<'a>(
    from_id: &'a str,
    to_id: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_edge(from_id, to_id, relation)
}

fn unresolved_edge<'a>(
    from_id: &'a str,
    value: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let reference = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        RelationTargetMode::CanonicalId,
        &[],
        value,
        CANDIDATE_KINDS,
    )?;
    ReferenceOutcome::unresolved(
        endpoint(from_id)?,
        &ReferenceRelation::new("references", EdgeSource::Model),
        reference,
        &["observation-unknown"],
    )
}

fn snapshot_evidence<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> SnapshotEvidence<'a> {
    aiv_common::snapshot_evidence(nodes, edges, coverage)
}

struct DecodedPng {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

const TEST_DECODE_ALLOCATION_BUDGET: usize = MAX_PNG_MEMORY_BYTES;

fn try_reserve_within_budget(buffer: &mut Vec<u8>, additional: usize) -> Result<(), &'static str> {
    let required = buffer
        .len()
        .checked_add(additional)
        .ok_or("allocation size")?;
    if required > TEST_DECODE_ALLOCATION_BUDGET {
        return Err("test decoder allocation budget");
    }
    buffer
        .try_reserve_exact(additional)
        .map_err(|_| "test decoder allocation")
}

fn decode_png(bytes: &[u8]) -> Result<DecodedPng, Box<dyn std::error::Error>> {
    if bytes.get(..8) != Some(&b"\x89PNG\r\n\x1a\n"[..]) {
        return Err("PNG signature".into());
    }
    let mut cursor = 8usize;
    let mut dimensions = None;
    let mut compressed = Vec::new();
    let mut ended = false;
    while cursor < bytes.len() {
        let length_end = cursor.checked_add(4).ok_or("chunk length")?;
        let length = u32::from_be_bytes(
            bytes
                .get(cursor..length_end)
                .ok_or("truncated chunk length")?
                .try_into()
                .map_err(|_| "chunk length")?,
        );
        let converted_length = usize::try_from(length).map_err(|_| "chunk length conversion")?;
        let kind_end = length_end.checked_add(4).ok_or("chunk type")?;
        let kind: [u8; 4] = bytes
            .get(length_end..kind_end)
            .ok_or("truncated chunk type")?
            .try_into()
            .map_err(|_| "chunk type")?;
        let data_end = kind_end.checked_add(converted_length).ok_or("chunk data")?;
        let crc_end = data_end.checked_add(4).ok_or("chunk CRC")?;
        let data = bytes
            .get(kind_end..data_end)
            .ok_or("truncated chunk data")?;
        let actual_crc = u32::from_be_bytes(
            bytes
                .get(data_end..crc_end)
                .ok_or("truncated chunk CRC")?
                .try_into()
                .map_err(|_| "chunk CRC")?,
        );
        let expected_crc = png_crc32(bytes.get(length_end..data_end).ok_or("chunk CRC data")?);
        if actual_crc != expected_crc {
            return Err("chunk CRC mismatch".into());
        }
        match &kind {
            b"IHDR" if dimensions.is_none() && data.len() == 13 => {
                let width = u32::from_be_bytes(data[..4].try_into().map_err(|_| "width")?);
                let height = u32::from_be_bytes(data[4..8].try_into().map_err(|_| "height")?);
                if data[8..] != [8, 6, 0, 0, 0] {
                    return Err("unsupported PNG format".into());
                }
                let width_usize = usize::try_from(width).map_err(|_| "width")?;
                let height_usize = usize::try_from(height).map_err(|_| "height")?;
                dimensions = Some(PngDimensions::new(width_usize, height_usize)?);
            }
            b"IDAT" if dimensions.is_some() => {
                try_reserve_within_budget(&mut compressed, data.len())?;
                compressed.extend_from_slice(data);
            }
            b"IEND" if data.is_empty() => {
                cursor = crc_end;
                ended = true;
                break;
            }
            _ => return Err("unexpected PNG chunk".into()),
        }
        cursor = crc_end;
    }
    if !ended || cursor != bytes.len() {
        return Err("PNG end marker or trailing bytes".into());
    }
    let resolved_dimensions = dimensions.ok_or("missing IHDR")?;
    let width = resolved_dimensions.width();
    let height = resolved_dimensions.height();
    let row_bytes = width
        .checked_mul(4)
        .and_then(|value| value.checked_add(1))
        .ok_or("row bytes")?;
    let expected_len = row_bytes.checked_mul(height).ok_or("decoded size")?;
    let data = inflate_stored_zlib(&compressed, expected_len)?;
    if data.len() != expected_len {
        return Err("decoded scanline length mismatch".into());
    }
    for row in 0..height {
        if data.get(row.checked_mul(row_bytes).ok_or("row offset")?) != Some(&0) {
            return Err("unsupported row filter".into());
        }
    }
    Ok(DecodedPng {
        width: u32::try_from(width).map_err(|_| "width")?,
        height: u32::try_from(height).map_err(|_| "height")?,
        data,
    })
}

fn inflate_stored_zlib(input: &[u8], expected_len: usize) -> Result<Vec<u8>, &'static str> {
    if input.get(..2) != Some(&[0x78, 0x01][..]) || input.len() < 6 {
        return Err("invalid zlib header");
    }
    let mut cursor = 2usize;
    let mut output = Vec::new();
    try_reserve_within_budget(&mut output, expected_len)?;
    let mut final_block = false;
    while !final_block {
        let header = *input.get(cursor).ok_or("truncated deflate block")?;
        cursor = cursor.checked_add(1).ok_or("deflate cursor")?;
        if header & 0b1111_1110 != 0 {
            return Err("unsupported deflate block");
        }
        final_block = header & 1 != 0;
        let length_end = cursor.checked_add(2).ok_or("deflate length")?;
        let length = u16::from_le_bytes(
            input
                .get(cursor..length_end)
                .ok_or("truncated deflate length")?
                .try_into()
                .map_err(|_| "deflate length")?,
        );
        let inverse_end = length_end.checked_add(2).ok_or("deflate inverse length")?;
        let inverse = u16::from_le_bytes(
            input
                .get(length_end..inverse_end)
                .ok_or("truncated deflate inverse length")?
                .try_into()
                .map_err(|_| "deflate inverse length")?,
        );
        if length != !inverse {
            return Err("deflate length complement");
        }
        let data_end = inverse_end
            .checked_add(usize::from(length))
            .ok_or("deflate block size")?;
        try_reserve_within_budget(&mut output, usize::from(length))?;
        output.extend_from_slice(input.get(inverse_end..data_end).ok_or("truncated block")?);
        cursor = data_end;
    }
    if cursor.checked_add(4) != Some(input.len()) {
        return Err("zlib trailing bytes");
    }
    let actual = u32::from_be_bytes(
        input
            .get(cursor..)
            .ok_or("missing Adler checksum")?
            .try_into()
            .map_err(|_| "Adler checksum")?,
    );
    let expected = png_adler32(&output);
    if actual != expected {
        return Err("Adler checksum mismatch");
    }
    Ok(output)
}

fn png_crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn png_adler32(bytes: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in bytes {
        a = (a + u32::from(*byte)) % MODULUS;
        b = (b + a) % MODULUS;
    }
    (b << 16) | a
}

fn png_with_dimensions(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, &'static str> {
    let mut updated = bytes.to_vec();
    updated
        .get_mut(16..20)
        .ok_or("IHDR width")?
        .copy_from_slice(&width.to_be_bytes());
    updated
        .get_mut(20..24)
        .ok_or("IHDR height")?
        .copy_from_slice(&height.to_be_bytes());
    let crc = png_crc32(updated.get(12..29).ok_or("IHDR CRC")?);
    updated
        .get_mut(29..33)
        .ok_or("IHDR CRC")?
        .copy_from_slice(&crc.to_be_bytes());
    Ok(updated)
}

fn pixel(data: &[u8], width: u32, x: u32, y: u32) -> Result<[u8; 4], &'static str> {
    let row_bytes = usize::try_from(width)
        .map_err(|_| "width")?
        .checked_mul(4)
        .and_then(|value| value.checked_add(1))
        .ok_or("row bytes")?;
    let offset = usize::try_from(y)
        .map_err(|_| "y")?
        .checked_mul(row_bytes)
        .and_then(|value| value.checked_add(1))
        .and_then(|value| {
            usize::try_from(x)
                .ok()
                .and_then(|column| column.checked_mul(4))
                .and_then(|column| value.checked_add(column))
        })
        .ok_or("pixel offset")?;
    let end = offset.checked_add(4).ok_or("pixel bounds")?;
    data.get(offset..end)
        .ok_or("pixel bounds")?
        .try_into()
        .map_err(|_| "pixel")
}

#[test]
fn png_label_space_does_not_render_as_question_mark() -> Result<(), Box<dyn std::error::Error>> {
    for (id, expected_pixel) in [("a b", [248, 250, 252, 255]), ("a?b", [15, 23, 42, 255])] {
        let nodes = [key(id)?];
        let input = snapshot_evidence(&nodes, &[], SnapshotCoverage::Complete);
        let graph = inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&input)?;
        let layout = layout(&input)?;
        let bytes = render_png(&graph, &layout)?;
        let decoded = decode_png(&bytes)?;
        assert_eq!((decoded.width, decoded.height), (40, 28));
        assert_eq!(pixel(&decoded.data, decoded.width, 20, 21)?, expected_pixel);
    }
    Ok(())
}

#[test]
fn canonical_graph_render_decodes_to_bounded_png_with_visible_scene()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let edges = [edge("source", "target", "connects")?];
    let input = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let graph = inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&input)?;
    let layout = layout(&input)?;
    assert_eq!(graph.edges().len(), 1);
    assert_eq!(
        graph.edges().first().map(|edge| edge.resolution()),
        Some(ResolutionStatus::UnverifiedClaim)
    );
    let bytes = render_png(&graph, &layout)?;
    let decoded = decode_png(&bytes)?;
    let mut publication = PngPublication::default();
    publication.replace(&graph, &layout)?;
    assert_eq!(publication.get(), Some(bytes.as_slice()));
    assert_eq!(publication.dimensions().map(PngDimensions::width), Some(80));
    assert_eq!(
        publication.dimensions().map(PngDimensions::height),
        Some(28)
    );

    assert_eq!((decoded.width, decoded.height), (80, 28));
    assert!(decoded.data.len() > 80 * 28 * 4);
    assert_eq!(
        pixel(&decoded.data, decoded.width, 0, 0)?,
        [248, 250, 252, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 20, 14)?,
        [42, 110, 180, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 60, 14)?,
        [42, 110, 180, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 29, 14)?,
        [124, 58, 237, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 40, 14)?,
        [248, 250, 252, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 10, 21)?,
        [15, 23, 42, 255]
    );
    assert_eq!(decoded.data.len(), (80 * 4 + 1) * 28);
    assert!(bytes.len() <= MAX_PNG_BYTES);
    assert!(usize::try_from(decoded.width)? <= MAX_PNG_WIDTH);
    assert!(usize::try_from(decoded.height)? <= MAX_PNG_HEIGHT);
    assert!(usize::try_from(decoded.width)? * usize::try_from(decoded.height)? <= MAX_PNG_PIXELS);
    Ok(())
}

#[test]
fn multiple_deflate_blocks_preserve_all_raster_rows() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = (0..100)
        .map(|index| key(&format!("node-{index:03}")))
        .collect::<Result<Vec<_>, _>>()?;
    let input = snapshot_evidence(&nodes, &[], SnapshotCoverage::Complete);
    let layout = layout(&input)?;
    let bytes = render_snapshot_png(&input)?;
    let decoded = decode_png(&bytes)?;

    assert_eq!(layout.positions().len(), nodes.len());
    assert_eq!(
        layout
            .positions()
            .get(MAX_LAYOUT_COLUMNS - 1)
            .map(|position| (position.x(), position.y())),
        Some((MAX_LAYOUT_COLUMNS - 1, 0))
    );
    assert_eq!(
        layout
            .positions()
            .get(MAX_LAYOUT_COLUMNS)
            .map(|position| (position.x(), position.y())),
        Some((0, 1))
    );
    assert_eq!(
        layout
            .positions()
            .last()
            .map(|position| (position.x(), position.y())),
        Some((35, 1))
    );
    assert_eq!(
        (decoded.width, decoded.height),
        (u32::try_from(MAX_LAYOUT_COLUMNS)? * 40, 56)
    );
    assert_eq!(decoded.data.len(), (MAX_LAYOUT_COLUMNS * 40 * 4 + 1) * 56);
    assert!(usize::try_from(decoded.width)? <= MAX_PNG_WIDTH);
    assert!(usize::try_from(decoded.height)? <= MAX_PNG_HEIGHT);
    assert!(usize::try_from(decoded.width)? * usize::try_from(decoded.height)? <= MAX_PNG_PIXELS);
    assert!(decoded.data.len() > u16::MAX as usize);
    assert!(bytes.len() <= MAX_PNG_BYTES);
    for position in layout.positions() {
        let x = u32::try_from(position.x() * 40 + 20)?;
        let y = u32::try_from(position.y() * 28 + 14)?;
        assert_eq!(
            pixel(&decoded.data, decoded.width, x, y)?,
            [42, 110, 180, 255]
        );
    }
    assert_eq!(
        pixel(&decoded.data, decoded.width, 0, 0)?,
        [248, 250, 252, 255]
    );
    Ok(())
}

#[test]
fn oversized_valid_raster_is_rejected_without_output_buffer_construction() {
    assert!(matches!(
        PngDimensions::new(MAX_PNG_WIDTH, MAX_PNG_HEIGHT),
        Err(PngError::DimensionsExceeded { .. })
    ));
    assert!(matches!(
        PngDimensions::new(MAX_PNG_WIDTH, 1),
        Ok(dimensions) if dimensions.width() == MAX_PNG_WIDTH
    ));
    assert!(matches!(
        PngDimensions::new(1, MAX_PNG_HEIGHT),
        Ok(dimensions) if dimensions.height() == MAX_PNG_HEIGHT
    ));
}

#[test]
fn oversized_decode_rejects_before_allocation_and_valid_decode_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let input = snapshot_evidence(&[], &[], SnapshotCoverage::Complete);
    let valid = render_snapshot_png(&input)?;
    let oversized = png_with_dimensions(
        &valid,
        u32::try_from(MAX_PNG_WIDTH)?,
        u32::try_from(MAX_PNG_HEIGHT)?,
    )?;

    match decode_png(&oversized) {
        Err(error) => match error.downcast_ref::<PngError>() {
            Some(PngError::DimensionsExceeded { width, height, .. })
                if *width == MAX_PNG_WIDTH && *height == MAX_PNG_HEIGHT => {}
            Some(present_error) => {
                return Err(format!("unexpected PNG error: {present_error:?}").into());
            }
            None => return Err("wrong decode error".into()),
        },
        Ok(_) => return Err("oversized PNG decoded".into()),
    }

    let decoded = decode_png(&valid)?;
    if (decoded.width, decoded.height) != (40, 28) {
        return Err(format!(
            "recovered PNG dimensions were {} by {}",
            decoded.width, decoded.height
        )
        .into());
    }
    if decoded.data.len() != (40 * 4 + 1) * 28 {
        return Err("recovered PNG data length mismatch".into());
    }
    Ok(())
}

#[test]
fn unresolved_edges_and_partial_coverage_remain_visibly_distinct()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?];
    let edges = [unresolved_edge("source", "outside")?];
    let input = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Partial);
    let bytes = render_snapshot_png(&input)?;
    let decoded = decode_png(&bytes)?;

    assert_eq!((decoded.width, decoded.height), (40, 28));
    assert_eq!(
        pixel(&decoded.data, decoded.width, 0, 0)?,
        [217, 119, 6, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 29, 14)?,
        [185, 28, 28, 255]
    );
    assert_eq!(
        pixel(&decoded.data, decoded.width, 20, 14)?,
        [42, 110, 180, 255]
    );
    Ok(())
}

#[test]
fn empty_graph_png_is_decodable_and_contains_only_the_background()
-> Result<(), Box<dyn std::error::Error>> {
    let input = snapshot_evidence(&[], &[], SnapshotCoverage::Complete);
    let bytes = render_snapshot_png(&input)?;
    let decoded = decode_png(&bytes)?;

    assert_eq!((decoded.width, decoded.height), (40, 28));
    for y in 0..decoded.height {
        for x in 0..decoded.width {
            assert_eq!(
                pixel(&decoded.data, decoded.width, x, y)?,
                [248, 250, 252, 255]
            );
        }
    }
    Ok(())
}

#[test]
fn oversized_dimensions_are_rejected_before_any_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("valid")?];
    let input = snapshot_evidence(&nodes, &[], SnapshotCoverage::Complete);
    let graph = inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&input)?;
    let layout = layout(&input)?;
    let mut publication = PngPublication::default();
    publication.replace(&graph, &layout)?;
    assert!(publication.get().is_some());

    let rejected = publication.replace_with_dimensions(&graph, &layout, MAX_PNG_WIDTH + 1, 28);
    assert!(matches!(
        rejected,
        Err(PngError::DimensionsExceeded { width, height: 28, .. })
            if width == MAX_PNG_WIDTH + 1
    ));
    assert_eq!(publication.get(), None);
    assert_eq!(publication.dimensions(), None);
    assert!(matches!(
        PngDimensions::new(0, 1),
        Err(PngError::InvalidDimensions {
            width: 0,
            height: 1
        })
    ));
    assert!(matches!(
        PngDimensions::new(MAX_PNG_PIXELS + 1, 1),
        Err(PngError::DimensionsExceeded { .. })
    ));
    let exact_pixel_limit = PngDimensions::new(4_096, 1_024)?;
    assert_eq!(exact_pixel_limit.width(), 4_096);
    assert_eq!(exact_pixel_limit.height(), 1_024);
    assert!(matches!(
        PngDimensions::new(4_096, 1_025),
        Err(PngError::DimensionsExceeded { .. })
    ));
    assert_eq!(PngDimensions::new(MAX_PNG_WIDTH, 1)?.width(), MAX_PNG_WIDTH);
    assert_eq!(
        PngDimensions::new(1, MAX_PNG_HEIGHT)?.height(),
        MAX_PNG_HEIGHT
    );
    assert!(matches!(
        PngDimensions::new(1, MAX_PNG_HEIGHT + 1),
        Err(PngError::DimensionsExceeded { .. })
    ));
    Ok(())
}

#[test]
fn specified_canvas_must_contain_the_real_layout() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let edges = [edge("source", "target", "connects")?];
    let input = snapshot_evidence(&nodes, &edges, SnapshotCoverage::Complete);
    let graph = inventory_assessment::maps::graph::CanonicalGraph::from_snapshot(&input)?;
    let layout = layout(&input)?;
    assert!(matches!(
        render_png_with_dimensions(&graph, &layout, 40, 28),
        Err(PngError::DimensionsTooSmall {
            width: 40,
            height: 28,
            required_width: 80,
            required_height: 28,
        })
    ));
    assert!(matches!(
        render_png_with_dimensions(&graph, &layout, 4_096, 1_024),
        Err(PngError::MemoryLimitExceeded {
            limit: MAX_PNG_MEMORY_BYTES
        })
    ));
    Ok(())
}

#[test]
fn publication_clears_old_output_on_graph_and_layout_failures()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("accepted")?];
    let accepted = snapshot_evidence(&nodes, &[], SnapshotCoverage::Complete);
    let mut publication = PngPublication::default();
    publication.replace_snapshot(&accepted)?;
    let successful = publication.get().ok_or("accepted PNG published")?.to_vec();
    publication.replace_snapshot(&accepted)?;
    assert_eq!(publication.get(), Some(successful.as_slice()));

    let unavailable = snapshot_evidence(&[], &[], SnapshotCoverage::Failed);
    assert!(matches!(
        publication.replace_snapshot(&unavailable),
        Err(PngError::Graph(GraphError::CoverageUnavailable(
            SnapshotCoverage::Failed
        )))
    ));
    assert_eq!(publication.get(), None);

    let missing_nodes = [key("present")?];
    let missing_edges = [unresolved_edge("absent", "outside")?];
    let malformed = snapshot_evidence(&missing_nodes, &missing_edges, SnapshotCoverage::Complete);
    assert!(matches!(
        publication.replace_snapshot(&malformed),
        Err(PngError::Graph(GraphError::EdgeSourceMissing))
    ));
    assert_eq!(publication.get(), None);

    let partial = snapshot_evidence(&nodes, &[], SnapshotCoverage::Partial);
    assert!(publication.replace_snapshot(&partial).is_ok());
    assert!(publication.get().is_some());
    publication.replace_snapshot(&accepted)?;
    assert_eq!(publication.get(), Some(successful.as_slice()));
    Ok(())
}
