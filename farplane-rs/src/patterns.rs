//! Port of Memory/OffsetScanner.cs: first-match byte-pattern scan over the game
//! image, pointer read at match+ByteOffset. Insurance for future exe updates —
//! the hardcoded offsets in ffx.rs are the primary path.

use crate::engine::Game;
use std::fs;

pub struct Pat {
    pub name: &'static str,
    pub pat: &'static str,
    pub byteoff: u64,
}

pub static PATTERNS: [Pat; 23] = [
    Pat { name: "FFX_ItemTypes", pat: "55 8B EC 8B 45 08 85 C0 74 06 C7 00 70 00 00 00 B8 ?? ?? ?? ?? 5D C3?? ?? ?? ?? ?? ?? ?? ?? ??55 8B EC 8B 45 08 85 C0 74 06 C7 00 70 00 00 00 B8 ?? ?? ?? ?? 5D C3", byteoff: 49 },
    Pat { name: "FFX_ItemCounts", pat: "55 8B EC 8B 45 08 85 C0 74 06 C7 00 70 00 00 00 B8 ?? ?? ?? ?? 5D C3?? ?? ?? ?? ?? ?? ?? ?? ??55 8B EC 8B 45 08 85 C0 74 06 C7 00 70 00 00 00 B8 ?? ?? ?? ?? 5D C3", byteoff: 17 },
    Pat { name: "FFX_PartyStatBase", pat: "81 C6 ?? ?? ?? ?? 83 7D 0C 00", byteoff: 2 },
    Pat { name: "FFX_EquipmentBase", pat: "6B F6 16 81 C6 ?? ?? ?? ?? EB 2A 85 F6", byteoff: 5 },
    Pat { name: "FFX_KeyItems", pat: "C1 F8 04 BE 01 00 00 00 D3 E6 0F B7 0C 45 ?? ?? ?? ?? 85 F1 5E", byteoff: 14 },
    Pat { name: "FFX_AlBhed", pat: "51 a1 ?? ?? ?? ?? 53 8b 1d ?? ?? ?? ?? 56 57 33 ff", byteoff: 9 },
    Pat { name: "FFX_SphereGrid", pat: "d9 54 24 14 66 a3 ?? ?? ?? ?? d9 05 ?? ?? ?? ?? 33 c0", byteoff: 6 },
    Pat { name: "FFX_CurrentGil", pat: "c3 c7 05 ?? ?? ?? ?? ff c9 9a 3b 3d ff c9 9a 3b", byteoff: 3 },
    Pat { name: "FFX_TidusOverdrive", pat: "50 e8 ?? ?? ?? ?? 83 c4 04 ff 05 ?? ?? ?? ?? BF ?? ?? ?? ?? BE ?? ?? ?? ?? 0F B7 1E", byteoff: 11 },
    Pat { name: "FFX_PartyList", pat: "8b 45 08 85 c0 74 06 c7 00 03 00 00 00 b8 ?? ?? ?? ?? 5d c3", byteoff: 14 },
    Pat { name: "FFX_MonstersCaptured", pat: "8b 45 08 25 ff 0f 00 00 0f b6 80 ?? ?? ?? ?? 5d c3", byteoff: 11 },
    Pat { name: "FFX_AeonNames", pat: "8d 04 b6 5e 8d 04 85 ?? ?? ?? ?? 5d c3", byteoff: 7 },
    Pat { name: "FFX_InBattleFlags", pat: "74 18 6a 01 c6 81 ?? ?? ?? ?? 01 ff 70 04 51 51", byteoff: 6 },
    Pat { name: "FFX_GainedAPFlags", pat: "74 0c 83 fb 08 7d 07 c6 83 ?? ?? ?? ?? 01 0f be 87", byteoff: 9 },
    Pat { name: "FFX_BattlePointerEnemy", pat: "0f b6 45 08 69 c0 90 0f 00 00 03 05 ?? ?? ?? ?? 5d c3", byteoff: 12 },
    Pat { name: "FFX_BattlePointerParty", pat: "83 f8 1f 7d 0e 69 c0 90 0f 00 00 03 05 ?? ?? ?? ?? 5d c3", byteoff: 13 },
    Pat { name: "FFX_CurrentRoom", pat: "0f b7 05 ?? ?? ?? ?? 3b 05 ?? ?? ?? ?? 0f 85 d3 00 00 00", byteoff: 9 },
    Pat { name: "FFX_DebugFlags", pat: "83 f8 01 75 09 80 3d ?? ?? ?? ?? 00 75 17 ff 75 08", byteoff: 7 },
    Pat { name: "FFX_BlitzballData", pat: "6a 05 b9 78 00 00 00 bf ?? ?? ?? ?? 68 ?? ?? ?? ?? f3 ab", byteoff: 8 },
    Pat { name: "FFX_BlitzballPointer", pat: "55 8b ec 8b 45 08 a3 ?? ?? ?? ?? 5d c3", byteoff: 7 },
    Pat { name: "FFX_BlitzballMode", pat: "55 8b ec a1 ?? ?? ?? ?? 3b 45 08 75 0a c7 05 ?? ?? ?? ?? FF FF FF FF", byteoff: 4 },
    Pat { name: "FFX_BlitzballTeamData", pat: "0F 87 B2 00 00 00 FF 24 85 ?? ?? ?? ?? A1 ?? ?? ?? ?? 8B F2 81 E6 FF FF FF F0", byteoff: 14 },
    Pat { name: "FFX_SkillTablePointer", pat: "55 8b ec ff 75 0c 8b 45 08 ff 35 ?? ?? ?? ?? 25 ff 0f 00 00 50 e8 96 ad 01 00 83 c4 0c 5d c3", byteoff: 11 },
];

/// First match of `pat_str` in `data`, or None. "??" = wildcard, spaces ignored
/// (same semantics as SigScan.FindPattern).
fn first_match(data: &[u8], pat_str: &str) -> Option<usize> {
    let flat = pat_str.replace(' ', "");
    let toks: Vec<&str> = flat
        .as_bytes()
        .chunks(2)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    let pat: Vec<u8> = toks
        .iter()
        .filter(|t| **t != "??")
        .map(|t| u8::from_str_radix(t, 16).unwrap())
        .collect();
    let mask: Vec<bool> = toks.iter().map(|t| *t != "??").collect();

    let solid = pat.first().copied()?;
    let mut pos = 0;
    while let Some(rel) = data[pos..].iter().position(|&b| b == solid) {
        let at = pos + rel;
        if at + pat.len() <= data.len()
            && mask
                .iter()
                .zip(&pat)
                .enumerate()
                .all(|(i, (&m, &b))| !m || data[at + i] == b)
        {
            return Some(at);
        }
        pos = at + 1;
    }
    None
}

/// Mapped ranges intersecting [base, base+SizeOfImage), read from the process.
fn image_regions(game: &Game) -> Option<Vec<(u64, Vec<u8>)>> {
    let base = crate::engine::module_base(game.pid, "FFX.exe")?;
    let e_lfanew = game.read_val::<u32>(base + 0x3C)? as u64;
    let size_of_image = game.read_val::<u32>(base + e_lfanew + 24 + 56)? as u64;
    let image_end = base + size_of_image;

    let maps = fs::read(format!("/proc/{}/maps", game.pid)).ok()?;
    let mut regions = Vec::new();
    for line in maps.split(|&b| b == b'\n') {
        let line = String::from_utf8_lossy(line);
        let Some((range, _)) = line.split_once(' ') else { continue };
        let Some((lo, hi)) = range.split_once('-') else { continue };
        let (Ok(mut lo), Ok(mut hi)) = (u64::from_str_radix(lo, 16), u64::from_str_radix(hi, 16)) else { continue };
        if hi <= base || lo >= image_end {
            continue;
        }
        lo = lo.max(base);
        hi = hi.min(image_end);
        if let Some(buf) = game.read_bytes(lo, (hi - lo) as usize) {
            regions.push((lo, buf));
        }
    }
    Some(regions)
}

/// Scans the image for `p.pat`, returns the u32 stored at match+byteoff
/// (same as FindOffset in OffsetScanner.cs). None if not found.
pub fn scan_offset(game: &Game, p: &Pat) -> Option<u32> {
    for (start, data) in image_regions(game)? {
        let rel = first_match(&data, p.pat)?;
        let ptr_va = start + rel as u64 + p.byteoff;
        return game.read_val::<u32>(ptr_va);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_match_semantics() {
        // pattern "81 C6 ?? ?? ?? ?? 83 7D 0C 00" placed at 0x1000
        let mut buf = vec![0xCCu8; 0x2000];
        let pat = [0x81, 0xC6, 0x60, 0x20, 0x13, 0x11, 0x83, 0x7D, 0x0C, 0x00];
        buf[0x1000..0x1000 + pat.len()].copy_from_slice(&pat);
        assert_eq!(first_match(&buf, "81 C6 ?? ?? ?? ?? 83 7D 0C 00"), Some(0x1000));
        assert_eq!(first_match(&buf, "81 C6 60 20 13 11 83 7D 0C 00"), Some(0x1000));
        assert_eq!(first_match(&buf, "81 C6 60 20 13 12 83 7D 0C 00"), None);
        assert_eq!(first_match(&buf, "C7 05 ?? ?? ?? ??"), None);
    }
}
