//! BIFF8 compound-file preflight before calamine reads sectors.
//!
//! Calamine indexes sectors directly, so a truncated or inconsistent OLE
//! container panics (or aborts, under `panic = "abort"`) instead of returning an
//! error. Validate every sector reference calamine will follow before handing it
//! the bytes. The traversal mirrors `calamine::cfb` deliberately: header, DIFAT
//! chain, FAT, directory chain, stream chains, mini FAT, and mini-stream chains.

use polars::prelude::{PolarsError, PolarsResult};

const HEADER_BYTES: usize = 512;
const EXTENDED_HEADER_BYTES: usize = 4096;
const SMALL_SECTOR_BYTES: usize = 512;
const LARGE_SECTOR_BYTES: usize = 4096;
const MINI_STREAM_MAX_BYTES: usize = 4096;
const MINI_SECTOR_BYTES: usize = 64;
const DIRECTORY_ENTRY_BYTES: usize = 128;
const DIRECTORY_OBJECT_TYPE_OFFSET: usize = 66;
/// Directory object type for a stream entry; storage and root entries hold no data.
const OBJECT_TYPE_STREAM: u8 = 2;
const HEADER_DIFAT_ENTRIES: usize = 109;
const HEADER_DIFAT_OFFSET: usize = 76;
/// Sector ids at or above this value are reserved sentinels, not sector numbers.
const RESERVED_SECTOR_ID: u32 = 0xFFFF_FFFA;
/// A DIFAT sector id stops the DIFAT chain once it reaches this sentinel range.
const DIFAT_SECTOR_ID: u32 = 0xFFFF_FFFC;
const END_OF_CHAIN: u32 = 0xFFFF_FFFE;

fn invalid(reason: impl Into<String>) -> PolarsError {
    PolarsError::ComputeError(reason.into().into())
}

fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    bytes
        .get(offset..offset.saturating_add(2))
        .and_then(|slice| slice.try_into().ok())
        .map_or(0, u16::from_le_bytes)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    bytes
        .get(offset..offset.saturating_add(4))
        .and_then(|slice| slice.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}

fn read_u64_le(bytes: &[u8], offset: usize) -> u64 {
    bytes
        .get(offset..offset.saturating_add(8))
        .and_then(|slice| slice.try_into().ok())
        .map_or(0, u64::from_le_bytes)
}

fn sector_ids(sector: &[u8]) -> impl Iterator<Item = u32> + '_ {
    sector.as_chunks::<4>().0.iter().map(|chunk| u32::from_le_bytes(*chunk))
}

/// Follow one FAT chain, rejecting ids that leave the table or never terminate.
fn chain_ids(start: u32, fats: &[u32], label: &str) -> PolarsResult<Vec<u32>> {
    let mut ids = Vec::new();
    let mut sector_id = start;
    while sector_id != END_OF_CHAIN {
        let index = usize::try_from(sector_id)
            .map_err(|_| invalid(format!("BIFF8 {label} chain has an unreadable sector id")))?;
        let next = fats
            .get(index)
            .copied()
            .ok_or_else(|| invalid(format!("BIFF8 {label} chain leaves the FAT")))?;
        ids.push(sector_id);
        sector_id = next;
        if ids.len() > fats.len() {
            return Err(invalid(format!("BIFF8 {label} chain does not terminate")));
        }
    }
    Ok(ids)
}

struct Container<'a> {
    bytes: &'a [u8],
    sector_size: usize,
    data_offset: usize,
    total_sectors: usize,
}

impl<'a> Container<'a> {
    fn sector(&self, sector_id: u32) -> PolarsResult<&'a [u8]> {
        let index = usize::try_from(sector_id).map_err(|_| {
            invalid("BIFF8 sector reference exceeds the container address space")
        })?;
        if sector_id >= RESERVED_SECTOR_ID || index >= self.total_sectors {
            return Err(invalid(format!(
                "BIFF8 sector {sector_id} lies outside the container's {} sectors",
                self.total_sectors
            )));
        }
        let start = self.data_offset + index * self.sector_size;
        Ok(&self.bytes[start..start + self.sector_size])
    }

    /// Walk a regular-sector chain, rejecting ids the container cannot supply.
    fn checked_chain_ids(&self, start: u32, fats: &[u32], label: &str) -> PolarsResult<Vec<u32>> {
        let ids = chain_ids(start, fats, label)?;
        for &sector_id in &ids {
            self.sector(sector_id)?;
        }
        Ok(ids)
    }

    fn chain_bytes(&self, ids: &[u32], label: &str) -> PolarsResult<Vec<u8>> {
        let mut bytes = Vec::with_capacity(ids.len().saturating_mul(self.sector_size));
        for &sector_id in ids {
            bytes.extend_from_slice(self.sector(sector_id).map_err(|error| {
                invalid(format!("BIFF8 {label} chain {error}"))
            })?);
        }
        Ok(bytes)
    }
}

/// Validate every sector reference calamine follows while opening a BIFF8 file.
pub(super) fn preflight_xls_compound_file(bytes: &[u8]) -> PolarsResult<()> {
    if bytes.len() < HEADER_BYTES {
        return Err(invalid(
            "BIFF8 compound file is shorter than its 512-byte header",
        ));
    }
    let header = &bytes[..HEADER_BYTES];
    let sector_size = match read_u16_le(header, 30) {
        9 => SMALL_SECTOR_BYTES,
        12 => LARGE_SECTOR_BYTES,
        found => {
            return Err(invalid(format!(
                "BIFF8 compound file declares an unsupported sector shift {found:#06x}"
            )));
        }
    };
    let data_offset = if sector_size == LARGE_SECTOR_BYTES {
        EXTENDED_HEADER_BYTES
    } else {
        HEADER_BYTES
    };
    if bytes.len() < data_offset {
        return Err(invalid(
            "BIFF8 compound file is shorter than its extended header",
        ));
    }
    let total_sectors = (bytes.len() - data_offset) / sector_size;
    if total_sectors == 0 {
        return Err(invalid("BIFF8 compound file contains no sectors"));
    }
    let container = Container {
        bytes,
        sector_size,
        data_offset,
        total_sectors,
    };

    let directory_length = read_u32_le(header, 40);
    let fat_length = read_u32_le(header, 44);
    let directory_start = read_u32_le(header, 48);
    let mini_fat_start = read_u32_le(header, 60);
    let mini_fat_length = read_u32_le(header, 64);
    let difat_start = read_u32_le(header, 68);
    let difat_length = read_u32_le(header, 72);

    for (label, count) in [
        ("directory", directory_length),
        ("FAT", fat_length),
        ("mini FAT", mini_fat_length),
        ("DIFAT", difat_length),
    ] {
        if usize::try_from(count).unwrap_or(usize::MAX) > total_sectors {
            return Err(invalid(format!(
                "BIFF8 {label} sector count {count} exceeds the container's {total_sectors} sectors"
            )));
        }
    }

    let mut difat: Vec<u32> = (0..HEADER_DIFAT_ENTRIES)
        .map(|index| read_u32_le(header, HEADER_DIFAT_OFFSET + index * 4))
        .collect();
    let mut difat_sector = difat_start;
    let mut difat_steps = 0usize;
    while difat_sector < RESERVED_SECTOR_ID {
        difat.extend(sector_ids(container.sector(difat_sector)?));
        difat_sector = difat.pop().ok_or_else(|| {
            invalid("BIFF8 DIFAT chain ended without naming a continuation sector")
        })?;
        difat_steps = difat_steps.saturating_add(1);
        if difat_steps > total_sectors {
            return Err(invalid("BIFF8 DIFAT chain does not terminate"));
        }
    }

    let mut fats: Vec<u32> = Vec::new();
    for difat_entry in difat.into_iter().filter(|id| *id < DIFAT_SECTOR_ID) {
        fats.extend(sector_ids(container.sector(difat_entry)?));
    }
    if fats.is_empty() {
        return Err(invalid("BIFF8 compound file declares no FAT entries"));
    }

    let directory_chain = container.checked_chain_ids(directory_start, &fats, "directory")?;
    let directory_bytes = container.chain_bytes(&directory_chain, "directory")?;
    if directory_bytes.len() < DIRECTORY_ENTRY_BYTES {
        return Err(invalid("BIFF8 compound file has no root directory entry"));
    }

    let mut mini_fats: Vec<u32> = Vec::new();
    if mini_fat_length > 0 {
        let mini_fat_chain = container.checked_chain_ids(mini_fat_start, &fats, "mini FAT")?;
        let mini_fat_bytes = container.chain_bytes(&mini_fat_chain, "mini FAT")?;
        mini_fats.extend(sector_ids(&mini_fat_bytes));
    }

    for (index, entry) in directory_bytes
        .as_chunks::<DIRECTORY_ENTRY_BYTES>()
        .0
        .iter()
        .enumerate()
    {
        let start = read_u32_le(entry, 116);
        let length = directory_stream_length(entry, sector_size);
        let object_type = entry
            .as_slice()
            .get(DIRECTORY_OBJECT_TYPE_OFFSET)
            .copied()
            .unwrap_or_default();
        if length == 0 {
            continue;
        }
        if index == 0 {
            // The root entry addresses the mini stream from regular sectors.
            let ids = container.checked_chain_ids(start, &fats, "mini stream")?;
            require_chain_capacity(&ids, sector_size, length, "mini stream")?;
        } else if object_type == OBJECT_TYPE_STREAM {
            if length < MINI_STREAM_MAX_BYTES {
                let ids = chain_ids(start, &mini_fats, "mini stream")?;
                require_chain_capacity(&ids, MINI_SECTOR_BYTES, length, "mini stream")?;
            } else {
                let ids = container.checked_chain_ids(start, &fats, "stream")?;
                require_chain_capacity(&ids, sector_size, length, "stream")?;
            }
        }
    }

    Ok(())
}

/// Reject streams whose chain cannot supply the length the directory declares,
/// which otherwise makes the BIFF record parser slice past its input.
fn require_chain_capacity(
    ids: &[u32],
    unit_bytes: usize,
    length: usize,
    label: &str,
) -> PolarsResult<()> {
    let capacity = ids.len().saturating_mul(unit_bytes);
    if capacity < length {
        return Err(invalid(format!(
            "BIFF8 {label} chain holds {capacity} bytes but declares {length}"
        )));
    }
    Ok(())
}

fn directory_stream_length(entry: &[u8], sector_size: usize) -> usize {
    if sector_size == LARGE_SECTOR_BYTES {
        usize::try_from(read_u64_le(entry, 120)).unwrap_or(usize::MAX)
    } else {
        usize::try_from(read_u32_le(entry, 120)).unwrap_or(usize::MAX)
    }
}
