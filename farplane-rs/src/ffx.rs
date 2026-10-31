//! FFX data model: verified offsets for the current exe build (see FEASIBILITY.md
//! "Phase 0 results") and struct decoders ported from FFX/Data/*.cs.

use crate::engine::Game;

// Data pointers: hardcoded values from FFX/Offsets.cs shifted +0x400000
// (newer exe build relinked its data section; all verified live in-game).
pub const GIL_VA: u64 = 0x11307D8;
// PARTY_LIST_VA = 0x11307E8 (not used yet; see FEASIBILITY.md)
pub const PARTY_VA: u64 = 0x1132060;
pub const ITEM_TYPES_VA: u64 = 0x113095C;
pub const ITEM_COUNTS_VA: u64 = 0x1130B5C;
pub const EQUIP_VA: u64 = 0x1130F2C;

pub const PARTY_BLOCK: u64 = 0x94;
pub const PARTY_COUNT: usize = 8;
pub const ITEM_SLOTS: usize = 112;
pub const EQUIP_SLOTS: usize = 0xB2;
pub const EQUIP_BLOCK: u64 = 0x16;

include!("names.rs");

// PartyMember (new-build layout, verified): BaseHp@0x00, BaseMp@0x04,
// stats[8]@0x08, ?@0x10, ApTotal@0x14, CurHp@0x18, CurMp@0x1C, HpMax@0x20, MpMax@0x24
#[derive(Clone, Copy, Debug)]
pub struct PartyMember {
    pub base_hp: i32,
    pub base_mp: i32,
    /// str, def, mag, mdef, agi, luk, eva, acc
    pub stats: [u8; 8],
    pub ap_total: i32,
    pub cur_hp: i32,
    pub cur_mp: i32,
    pub hp_max: i32,
    pub mp_max: i32,
    /// overdrive gauge (predicted offsets, verify live)
    pub od_level: u8,
    pub od_max: u8,
    /// sphere levels (predicted offsets, verify live)
    pub s_lvl_cur: u8,
    pub s_lvl_tot: u8,
}

pub fn read_party(game: &Game, idx: usize) -> Option<PartyMember> {
    let b = game.read_bytes(PARTY_VA + idx as u64 * PARTY_BLOCK, 0x3C)?;
    Some(PartyMember {
        base_hp: i32::from_le_bytes(b[0x00..0x04].try_into().unwrap()),
        base_mp: i32::from_le_bytes(b[0x04..0x08].try_into().unwrap()),
        stats: b[0x08..0x10].try_into().unwrap(),
        ap_total: i32::from_le_bytes(b[0x14..0x18].try_into().unwrap()),
        cur_hp: i32::from_le_bytes(b[0x18..0x1C].try_into().unwrap()),
        cur_mp: i32::from_le_bytes(b[0x1C..0x20].try_into().unwrap()),
        hp_max: i32::from_le_bytes(b[0x20..0x24].try_into().unwrap()),
        mp_max: i32::from_le_bytes(b[0x24..0x28].try_into().unwrap()),
        od_level: b[0x35],
        od_max: b[0x36],
        s_lvl_cur: b[0x37],
        s_lvl_tot: b[0x38],
    })
}

pub fn write_hp_mp(game: &Game, idx: usize, cur_hp: i32, cur_mp: i32, hp_max: i32, mp_max: i32) {
    let base = PARTY_VA + idx as u64 * PARTY_BLOCK;
    let _ = game.write_val(base + 0x18, &cur_hp);
    let _ = game.write_val(base + 0x1C, &cur_mp);
    let _ = game.write_val(base + 0x20, &hp_max);
    let _ = game.write_val(base + 0x24, &mp_max);
}

pub fn read_gil(game: &Game) -> Option<i32> {
    game.read_val(GIL_VA)
}

pub fn write_gil(game: &Game, gil: i32) {
    let _ = game.write_val(GIL_VA, &gil);
}

pub fn item_name(id: u16) -> &'static str {
    if id == 0x00FF {
        "None"
    } else if (0x2000..=0x206F).contains(&id) {
        ITEM_NAMES[(id - 0x2000) as usize]
    } else {
        "????"
    }
}

/// (id, count) per slot, 112 slots
pub fn read_items(game: &Game) -> Option<Vec<(u16, u8)>> {
    let types = game.read_bytes(ITEM_TYPES_VA, ITEM_SLOTS * 2)?;
    let counts = game.read_bytes(ITEM_COUNTS_VA, ITEM_SLOTS)?;
    Some(
        (0..ITEM_SLOTS)
            .map(|i| {
                (
                    u16::from_le_bytes(types[i * 2..i * 2 + 2].try_into().unwrap()),
                    counts[i],
                )
            })
            .collect(),
    )
}

pub fn write_item(game: &Game, slot: usize, id: u16, count: u8) {
    let _ = game.write_val(ITEM_TYPES_VA + slot as u64 * 2, &id);
    let _ = game.write_val(ITEM_COUNTS_VA + slot as u64, &count);
}

// EquipmentItem, 0x16-byte blocks (FFX/Data/Equipment.cs)
#[derive(Clone, Copy, Debug)]
pub struct EquipItem {
    pub name: u8,
    pub occupied: u8,
    pub character: u8,
    pub equipped_by: u16,
    pub dmg_formula: u8,
    pub atk: u8,
    pub crit: u8,
    pub ability_count: u8,
    pub abilities: [u16; 4],
}

pub fn read_equip(game: &Game, idx: usize) -> Option<EquipItem> {
    let b = game.read_bytes(EQUIP_VA + idx as u64 * EQUIP_BLOCK, EQUIP_BLOCK as usize)?;
    Some(EquipItem {
        name: b[0x00],
        occupied: b[0x02],
        character: b[0x04],
        equipped_by: u16::from_le_bytes(b[0x06..0x08].try_into().unwrap()),
        dmg_formula: b[0x08],
        atk: b[0x09],
        crit: b[0x0A],
        ability_count: b[0x0B],
        abilities: [
            u16::from_le_bytes(b[0x0E..0x10].try_into().unwrap()),
            u16::from_le_bytes(b[0x10..0x12].try_into().unwrap()),
            u16::from_le_bytes(b[0x12..0x14].try_into().unwrap()),
            u16::from_le_bytes(b[0x14..0x16].try_into().unwrap()),
        ],
    })
}

pub fn equip_name(e: &EquipItem) -> String {
    if e.occupied == 0 {
        return "< empty >".into();
    }
    let c = e.character as usize;
    if c >= 7 || e.name as usize >= EQUIP_NAMES[c].len() {
        return "????".into();
    }
    EQUIP_NAMES[c][e.name as usize].into()
}

pub fn write_equip_field<T: crate::engine::Pod>(game: &Game, idx: usize, off: u64, val: &T) {
    let _ = game.write_val(EQUIP_VA + idx as u64 * EQUIP_BLOCK + off, val);
}

// Key items / Al Bhed / monster arena / shared AP
pub const KEY_ITEMS_VA: u64 = 0x1130F1C; // scan-verified (FFX_KeyItems)
pub const ALBHED_VA: u64 = 0x11307A0; // predicted +0x400000, verify live
pub const MONSTER_VA: u64 = 0x1130C9C; // scan-verified (FFX_MonstersCaptured)
pub const AP_IN_BATTLE_VA: u64 = 0x2310EA0; // predicted +0x400000 (sibling of AP_GAINED)
pub const AP_GAINED_VA: u64 = 0x2310EC4; // scan-verified (FFX_GainedAPFlags)

/// 8-byte bitfield of key items (bits per KEY_ITEMS table)
pub fn read_key_items(game: &Game) -> Option<u64> {
    let b = game.read_bytes(KEY_ITEMS_VA, 8)?;
    Some(u64::from_le_bytes(b.try_into().unwrap()))
}

pub fn write_key_item_bit(game: &Game, bit: u8, set: bool) {
    let mut v = read_key_items(game).unwrap_or(0);
    if set {
        v |= 1u64 << bit;
    } else {
        v &= !(1u64 << bit);
    }
    let _ = game.write_val(KEY_ITEMS_VA, &v);
}

/// Al Bhed primers: 4-byte bitfield, primer i (0..26) = bit 4+i
pub fn read_albhed(game: &Game) -> Option<u32> {
    game.read_val(ALBHED_VA)
}

pub fn write_albhed_bit(game: &Game, primer: usize, set: bool) {
    let mut v = read_albhed(game).unwrap_or(0);
    let bit = 4 + primer as u32;
    if set {
        v |= 1u32 << bit;
    } else {
        v &= !(1u32 << bit);
    }
    let _ = game.write_val(ALBHED_VA, &v);
}

/// Monster arena capture counts: 139 byte slots
pub fn read_capture_counts(game: &Game) -> Option<Vec<u8>> {
    game.read_bytes(MONSTER_VA, 139)
}

pub fn write_capture_count(game: &Game, idx: usize, count: u8) {
    let _ = game.write_val(MONSTER_VA + idx as u64, &count);
}

// Boosters (ported from FFX/Cheats.cs; the original MaxAllStats wrote a
// non-existent "MaxHp" field and would throw — here it writes real offsets)

pub fn give_all_items(game: &Game) {
    for slot in 0..111u16 {
        write_item(game, slot as usize, 0x2000 + slot, 99);
    }
}

pub fn max_all_stats(game: &Game) {
    for i in 0..18u64 {
        let b = PARTY_VA + i * PARTY_BLOCK;
        let _ = game.write_val(b + 0x00, &99999i32); // BaseHp
        let _ = game.write_val(b + 0x04, &9999i32); // BaseMp
        for s in 0..8u64 {
            let _ = game.write_val(b + 0x08 + s, &255u8);
        }
        let _ = game.write_val(b + 0x18, &99999i32); // CurHp
        let _ = game.write_val(b + 0x1C, &9999i32); // CurMp
        let _ = game.write_val(b + 0x20, &99999i32); // HpMax
        let _ = game.write_val(b + 0x24, &9999i32); // MpMax
        let od: u8 = if i > 7 { 20 } else { 100 };
        let _ = game.write_val(b + 0x35, &od); // OverdriveLevel (predicted)
        let _ = game.write_val(b + 0x36, &od); // OverdriveMax (predicted)
    }
}

pub fn max_sphere_levels(game: &Game) {
    for i in 0..8u64 {
        // SphereLevelCurrent (predicted offset)
        let _ = game.write_val(PARTY_VA + i * PARTY_BLOCK + 0x37, &255u8);
    }
}

pub fn learn_all_abilities(game: &Game) {
    for i in 0..18u64 {
        // SkillFlags (predicted offset), 13 bytes
        let va = PARTY_VA + i * PARTY_BLOCK + 0x39;
        let Some(mut f) = game.read_bytes(va, 13) else { continue };
        f[1] |= 0xF0;
        for b in f.iter_mut().take(11).skip(2) {
            *b |= 0xFF;
        }
        f[11] |= 0x0F;
        f[12] |= 0xFF;
        let _ = game.write_bytes(va, &f);
    }
}

/// Shared AP: checked chars are forced to 1, unchecked keep the game's value.
/// Called repeatedly while enabled (FFX writes it every 10ms; we do per frame).
pub fn shared_ap_tick(game: &Game, state: &[bool; 8]) {
    let cur: [u8; 8] = game
        .read_bytes(AP_GAINED_VA, 8)
        .and_then(|b| b.try_into().ok())
        .unwrap_or([0; 8]);
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = if state[i] { 1 } else { cur[i] };
    }
    let _ = game.write_bytes(AP_IN_BATTLE_VA, &buf);
    let _ = game.write_bytes(AP_GAINED_VA, &buf);
}

// Abilities / overdrives — party-struct tail, predicted offsets (old − 4)
const SKILL_FLAGS_OFF: u64 = 0x39; // 13 bytes
const OD_COUNTERS_OFF: u64 = 0x5C; // 20 × u16
const OD_MODES_OFF: u64 = 0x84; // 3 bytes

pub fn read_skill_flags(game: &Game, idx: usize) -> Option<[u8; 13]> {
    let b = game.read_bytes(PARTY_VA + idx as u64 * PARTY_BLOCK + SKILL_FLAGS_OFF, 13)?;
    b.try_into().ok()
}

pub fn toggle_skill_flag(game: &Game, idx: usize, bit: u8) {
    let Some(mut f) = read_skill_flags(game, idx) else { return };
    let byte = (bit / 8) as usize;
    f[byte] ^= 1 << (bit % 8);
    let _ = game.write_bytes(
        PARTY_VA + idx as u64 * PARTY_BLOCK + SKILL_FLAGS_OFF,
        &f,
    );
}

pub fn read_od_counters(game: &Game, idx: usize) -> Option<[u16; 20]> {
    let b = game.read_bytes(PARTY_VA + idx as u64 * PARTY_BLOCK + OD_COUNTERS_OFF, 40)?;
    let mut out = [0u16; 20];
    for (i, v) in out.iter_mut().enumerate() {
        *v = u16::from_le_bytes(b[i * 2..i * 2 + 2].try_into().unwrap());
    }
    Some(out)
}

pub fn write_od_counter(game: &Game, idx: usize, od: usize, count: u16) {
    let _ = game.write_val(
        PARTY_VA + idx as u64 * PARTY_BLOCK + OD_COUNTERS_OFF + od as u64 * 2,
        &count,
    );
}

pub fn read_od_modes(game: &Game, idx: usize) -> Option<[u8; 3]> {
    let b = game.read_bytes(PARTY_VA + idx as u64 * PARTY_BLOCK + OD_MODES_OFF, 3)?;
    b.try_into().ok()
}

pub fn toggle_od_mode(game: &Game, idx: usize, bit: u8) {
    let Some(mut m) = read_od_modes(game, idx) else { return };
    let byte = (bit / 8) as usize;
    m[byte] ^= 1 << (bit % 8);
    let _ = game.write_bytes(PARTY_VA + idx as u64 * PARTY_BLOCK + OD_MODES_OFF, &m);
}

// Aeons: blocks 8..17 of the party array, names from game memory
pub const AEON_NAMES_VA: u64 = 0x1132E7C; // predicted +0x400000; cross-checked via pattern scan (+0xA0)

pub static AEON_DEFAULTS: [&str; 10] = [
    "Valefor", "Ifrit", "Ixion", "Shiva", "Bahamut", "Anima", "Yojimbo", "Cindy", "Sandy",
    "Mindy",
];

/// Decode an FFX in-memory string (0x00 = end, 0x0A = color marker)
pub fn ffx_decode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0x00 {
            break;
        }
        if b == 0x0A && i + 1 < bytes.len() {
            out.push_str(&format!("{{C:{:02X}}}", bytes[i + 1]));
            i += 2;
            continue;
        }
        match FFX_TO_ASCII.get(b as usize).copied().flatten() {
            Some(c) => out.push(c),
            None => out.push_str(&format!("{{{b:02X}}}")),
        }
        i += 1;
    }
    out
}

/// Aeon i (0..10): player-set name from memory, fallback to default
pub fn aeon_name(game: &Game, i: usize) -> String {
    let va = AEON_NAMES_VA + 0xA0 + i as u64 * 0x14;
    let name = game
        .read_bytes(va, 8)
        .map(|b| ffx_decode(&b))
        .unwrap_or_default();
    if name.is_empty() {
        AEON_DEFAULTS[i].to_string()
    } else {
        name
    }
}

// Sphere grid (offset from pattern scan on the current exe; region reads zero
// until the sphere grid screen is opened in-game — verify live)
pub const SPHERE_GRID_VA: u64 = 0x16AD8A0;
pub const SG_NODE_BASE: u64 = SPHERE_GRID_VA + 0x818;
pub const SG_CURSOR_VA: u64 = SPHERE_GRID_VA + 0x1130C;
pub const SG_NODE_SIZE: u64 = 40;
pub const SG_NODE_COUNT: usize = 828;

/// SphereGridNode: NodeType u16 @ +6, ActivatedBy u8 @ +33
pub fn read_sg_node(game: &Game, idx: usize) -> Option<(u16, u8)> {
    let b = game.read_bytes(SG_NODE_BASE + idx as u64 * SG_NODE_SIZE, 40)?;
    Some((
        u16::from_le_bytes(b[6..8].try_into().unwrap()),
        b[33],
    ))
}

pub fn write_sg_node_type(game: &Game, idx: usize, node_type: u16) {
    let _ = game.write_val(SG_NODE_BASE + idx as u64 * SG_NODE_SIZE + 6, &node_type);
}

pub fn write_sg_activation(game: &Game, idx: usize, activated_by: u8) {
    let _ = game.write_val(SG_NODE_BASE + idx as u64 * SG_NODE_SIZE + 33, &activated_by);
}

pub fn read_sg_cursor(game: &Game) -> Option<i32> {
    game.read_val(SG_CURSOR_VA)
}

// Equipment abilities: u16 ids, 0x8000-based (0xFFFF/0x00FF/0 = none)
pub fn auto_ability_name(id: u16) -> String {
    if id == 0xFFFF || id == 0x00FF || id == 0 {
        "—".into()
    } else if id >= 0x8000 && (id - 0x8000) < 128 {
        AUTO_ABILITIES[(id - 0x8000) as usize].into()
    } else {
        format!("{id:04X}")
    }
}

pub fn write_equip_ability(game: &Game, idx: usize, slot: usize, id: u16) {
    let _ = game.write_val(EQUIP_VA + idx as u64 * EQUIP_BLOCK + 0x0E + slot as u64 * 2, &id);
    // bump AbilityCount so the game renders the new ability (like the C# panel)
    if let Some(e) = read_equip(game, idx) {
        if (slot as u8) >= e.ability_count {
            let _ = game.write_val(EQUIP_VA + idx as u64 * EQUIP_BLOCK + 0x0B, &(slot as u8 + 1));
        }
    }
}

/// Create an item in an empty equipment slot: set name + character + occupied.
/// The game manages this array itself, so it may overwrite — verify live.
/// Produces a bare item (no abilities/appearance); prefer clone_equip_item.
pub fn create_equip_item(game: &Game, idx: usize, name: u8, character: u8) {
    write_equip_field(game, idx, 0x00, &name);
    write_equip_field(game, idx, 0x04, &character);
    write_equip_field(game, idx, 0x02, &1u8);
    write_equip_field(game, idx, 0x06, &0xFFFFu16);
}

/// Copy a full equipment block (abilities, appearance, atk) from an existing
/// slot into an empty one, resetting equipped_by.
pub fn clone_equip_item(game: &Game, from_idx: usize, to_idx: usize) -> bool {
    let Some(mut block) =
        game.read_bytes(EQUIP_VA + from_idx as u64 * EQUIP_BLOCK, EQUIP_BLOCK as usize)
    else {
        return false;
    };
    block[6..8].copy_from_slice(&0xFFFFu16.to_le_bytes());
    game.write_bytes(EQUIP_VA + to_idx as u64 * EQUIP_BLOCK, &block).is_ok()
}

/// First occupied slot with the same (character, name) — a template to clone.
pub fn find_equip_template(game: &Game, character: u8, name: u8) -> Option<usize> {
    (0..EQUIP_SLOTS).find(|&idx| {
        read_equip(game, idx)
            .is_some_and(|e| e.occupied != 0 && e.character == character && e.name == name)
    })
}

// Alphabetically sorted views for the dropdowns (computed once at startup;
// keeps the original index/id as the value).
use std::sync::OnceLock;

static EQUIP_ORDER: OnceLock<Vec<Vec<(u8, &'static str)>>> = OnceLock::new();
pub fn equip_names_sorted(group: usize) -> &'static [(u8, &'static str)] {
    let v = EQUIP_ORDER.get_or_init(|| {
        EQUIP_NAMES
            .iter()
            .map(|g| {
                let mut v: Vec<_> = g
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (i as u8, *n))
                    .collect();
                v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
                v
            })
            .collect()
    });
    v[group].as_slice()
}

static ITEM_ORDER: OnceLock<Vec<(u16, &'static str)>> = OnceLock::new();
pub fn item_names_sorted() -> &'static [(u16, &'static str)] {
    ITEM_ORDER.get_or_init(|| {
        let mut v: Vec<_> = ITEM_NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| (0x2000 + i as u16, *n))
            .collect();
        v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        v.insert(0, (0x00FF, "None"));
        v
    })
}

static AA_ORDER: OnceLock<Vec<(u16, &'static str)>> = OnceLock::new();
pub fn aa_names_sorted() -> &'static [(u16, &'static str)] {
    AA_ORDER.get_or_init(|| {
        let mut v: Vec<_> = AUTO_ABILITIES
            .iter()
            .enumerate()
            .filter(|(_, n)| **n != "????")
            .map(|(i, n)| (0x8000 + i as u16, *n))
            .collect();
        v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        v.insert(0, (0x00FF, "— (none)"));
        v
    })
}

static NODE_ORDER: OnceLock<Vec<(u16, &'static str)>> = OnceLock::new();
pub fn node_types_sorted() -> &'static [(u16, &'static str)] {
    NODE_ORDER.get_or_init(|| {
        let mut v: Vec<_> = NODE_TYPES
            .iter()
            .enumerate()
            .map(|(i, n)| (i as u16, *n))
            .collect();
        v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        v
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_decode_matches_live_capture() {
        // Tidus block captured live from the game (2026-10-25)
        let b: [u8; 0x28] = [
            0x08, 0x02, 0x00, 0x00, 0x0C, 0x00, 0x00, 0x00, 0x0F, 0x0A, 0x05, 0x05, 0x0A, 0x12,
            0x0A, 0x0A, 0x82, 0x07, 0x05, 0x00, 0x63, 0x0B, 0x00, 0x00, 0xD8, 0x09, 0x00, 0x00,
            0x84, 0x00, 0x00, 0x00, 0xD8, 0x09, 0x00, 0x00, 0x84, 0x00, 0x00, 0x00,
        ];
        let m = PartyMember {
            base_hp: i32::from_le_bytes(b[0x00..0x04].try_into().unwrap()),
            base_mp: i32::from_le_bytes(b[0x04..0x08].try_into().unwrap()),
            stats: b[0x08..0x10].try_into().unwrap(),
            ap_total: i32::from_le_bytes(b[0x14..0x18].try_into().unwrap()),
            cur_hp: i32::from_le_bytes(b[0x18..0x1C].try_into().unwrap()),
            cur_mp: i32::from_le_bytes(b[0x1C..0x20].try_into().unwrap()),
            hp_max: i32::from_le_bytes(b[0x20..0x24].try_into().unwrap()),
            mp_max: i32::from_le_bytes(b[0x24..0x28].try_into().unwrap()),
            od_level: 0, // tail fields captured live later
            od_max: 0,
            s_lvl_cur: 0,
            s_lvl_tot: 0,
        };
        assert_eq!((m.base_hp, m.base_mp), (520, 12));
        assert_eq!(m.stats, [15, 10, 5, 5, 10, 18, 10, 10]);
        assert_eq!(m.ap_total, 2915);
        assert_eq!((m.cur_hp, m.cur_mp, m.hp_max, m.mp_max), (2520, 132, 2520, 132));
    }

    #[test]
    fn item_names_index() {
        assert_eq!(item_name(0x00FF), "None");
        assert_eq!(item_name(0x2000), "Potion");
        assert_eq!(item_name(0x206F), "Winning Formula");
        assert_eq!(item_name(0x7777), "????");
    }

    #[test]
    fn key_item_bit_roundtrip() {
        // KEY_ITEMS table: 52 bits, max index 51 (fits u64 little-endian)
        let bit = 51;
        let byte = bit / 8;
        let shift = bit % 8;
        let mut v = 0u64;
        v |= 1u64 << bit;
        assert_eq!(v.to_le_bytes()[byte as usize], 1 << shift);
        v &= !(1u64 << bit);
        assert_eq!(v, 0);
    }

    #[test]
    fn learn_all_abilities_mask() {
        // f[1] |= 0xF0; f[2..=10] |= 0xFF; f[11] |= 0x0F; f[12] |= 0xFF
        let mut f = [0u8; 13];
        f[1] |= 0xF0;
        for b in f.iter_mut().take(11).skip(2) {
            *b |= 0xFF;
        }
        f[11] |= 0x0F;
        f[12] |= 0xFF;
        assert_eq!(f[1], 0xF0);
        assert!(f[2..=10].iter().all(|&b| b == 0xFF));
        assert_eq!(f[11], 0x0F);
        assert_eq!(f[12], 0xFF);
        assert_eq!(f[0], 0);
    }

    #[test]
    fn names_tables_shape() {
        assert_eq!(ITEM_NAMES.len(), 112);
        assert_eq!(CHAR_NAMES.len(), 8);
        assert_eq!(KEY_ITEMS.len(), 52);
        assert_eq!(MONSTER_NAMES.len(), 139);
        assert_eq!(MONSTER_AREAS.len(), 16);
        let total: usize = MONSTER_AREAS.iter().map(|(_, idxs)| idxs.len()).sum();
        assert_eq!(total, 137);
        assert_eq!(OD_MODES.len(), 20);
        assert!(ABILITIES.iter().all(|&(b, _, _)| b < 104)); // 13 bytes × 8 bits
        assert_eq!(AEON_DEFAULTS.len(), 10);
        assert_eq!(AUTO_ABILITIES.len(), 128);
        assert_eq!(NODE_TYPES.len(), 127);
    }

    #[test]
    fn auto_ability_names() {
        // live-verified sample from Tidus's Brotherhood (0x8063, 0x8064, 0x802A)
        assert_eq!(auto_ability_name(0x8063), "Strength +5%");
        assert_eq!(auto_ability_name(0x8064), "Strength +10%");
        assert_eq!(auto_ability_name(0x802A), "Waterstrike");
        assert_eq!(auto_ability_name(0x8000), "Sensor");
        assert_eq!(auto_ability_name(0xFFFF), "—");
        assert_eq!(auto_ability_name(0x00FF), "—");
        assert_eq!(auto_ability_name(0x9000), "9000");
    }

    #[test]
    fn ffx_string_decode() {
        // "TIDUS" in FFX charset (0x50='A' + offset: T=0x63, I=0x58, D=0x53, U=0x64, S=0x62)
        let bytes = [0x63, 0x58, 0x53, 0x64, 0x62, 0x00, 0xFF];
        assert_eq!(ffx_decode(&bytes), "TIDUS");
        // color marker 0x0A skips the next byte
        assert_eq!(ffx_decode(&[0x50, 0x0A, 0x03, 0x51]), "A{C:03}B");
        // unknown byte
        assert_eq!(ffx_decode(&[0x01]), "{01}");
        assert_eq!(ffx_decode(&[]), "");
    }

    #[test]
    fn bit_toggles() {
        // skill flag bit 0x0E -> byte 1, bit 6
        let mut f = [0u8; 13];
        f[0x0E / 8] ^= 1 << (0x0E % 8);
        assert_eq!(f[1], 0x40);
        // od mode bit 19 -> byte 2, bit 3 (3-byte field)
        let mut m = [0u8; 3];
        m[19 / 8] ^= 1 << (19 % 8);
        assert_eq!(m[2], 0x08);
    }
}
