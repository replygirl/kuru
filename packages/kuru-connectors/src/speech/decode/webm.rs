//! Validate framing before treating end-of-input as a completed live
//! WebM. A Segment and its Clusters can each have an unknown size.
use anyhow::{Context, Result, ensure};

use super::MAX_PACKETS;

const SEGMENT: u32 = 0x1853_8067;
const CLUSTER: u32 = 0x1f43_b675;
const SIMPLE_BLOCK: u32 = 0xa3;
const BLOCK_GROUP: u32 = 0xa0;
const BLOCK: u32 = 0xa1;

// EBML encodes width in the first set bit. IDs keep that bit, sizes do not.
fn vint(input: &mut &[u8]) -> Result<(u64, u64)> {
    let width = input.first().context("empty EBML field")?.leading_zeros() as usize + 1;
    ensure!(width <= 8, "invalid EBML field");
    let (bytes, rest) = input.split_at_checked(width).context("short EBML field")?;
    *input = rest;
    let value = bytes.iter().fold(0_u64, |n, b| n << 8 | u64::from(*b));
    Ok((value, 1 << (width * 7)))
}

fn element<'a>(input: &mut &'a [u8]) -> Result<(u32, Option<&'a [u8]>)> {
    let id = u32::try_from(vint(input)?.0)?;
    let (raw, marker) = vint(input)?;
    let size = raw ^ marker;
    if size == marker - 1 {
        ensure!(matches!(id, SEGMENT | CLUSTER), "unknown WebM field length");
        return Ok((id, None));
    }
    let (bytes, rest) = input
        .split_at_checked(usize::try_from(size)?)
        .context("short WebM element")?;
    *input = rest;
    Ok((id, Some(bytes)))
}

pub(super) fn packets(mut input: &[u8]) -> Result<usize> {
    ensure!(element(&mut input)?.0 == 0x1a45_dfa3, "missing EBML header");
    let (id, segment) = element(&mut input)?;
    ensure!(
        id == SEGMENT && (segment.is_none() || input.is_empty()),
        "expected one WebM segment"
    );
    let mut frames = 0;
    count(segment.unwrap_or(input), false, &mut frames)?;
    ensure!(frames > 0, "no WebM frames");
    Ok(frames)
}

fn count(mut input: &[u8], in_cluster: bool, frames: &mut usize) -> Result<()> {
    while !input.is_empty() {
        let (id, data) = element(&mut input)?;
        if id == CLUSTER {
            ensure!(!in_cluster, "nested WebM cluster");
            if let Some(contents) = data {
                count(contents, true, frames)?;
            }
            // With unknown size, keep walking its children in the same
            // slice. The demuxer enforces the actual level of each element.
            continue;
        }
        let body = data.context("missing WebM data")?;
        let mut block = match id {
            SIMPLE_BLOCK => body,
            BLOCK_GROUP => group(body)?,
            _ => continue,
        };
        vint(&mut block)?; // Track number precedes timestamp and flags.
        let flags = block.get(2).context("short block")?;
        let lacing = if flags & 6 != 0 {
            usize::from(*block.get(3).context("short lace")?)
        } else {
            0
        };
        *frames += 1 + lacing;
        ensure!(*frames <= MAX_PACKETS, "too many WebM packets");
    }
    Ok(())
}

fn group(mut bytes: &[u8]) -> Result<&[u8]> {
    let mut found = None;
    while !bytes.is_empty() {
        let (id, data) = element(&mut bytes)?;
        let body = data.context("invalid block group")?;
        if id == BLOCK {
            ensure!(found.is_none(), "duplicate block");
            found = Some(body);
        }
    }
    found.context("empty block group")
}
