# farplane-rs

Native Linux port of the Farplane FFX trainer — attaches to the game running
under Steam Proton and edits its memory. See the root `FEASIBILITY.md` for the
study and offset derivation.

## Run

```sh
sudo sysctl kernel.yama.ptrace_scope=0   # one-time; required to attach
cargo run
```

Launch the game via Steam first; the app finds `FFX.exe` and attaches
automatically (top bar shows pid).

## Ported so far (FFX)

- Party: HP/MP (current/max) editing, base HP/MP, stats, AP, OD gauge, sphere levels
- Abilities: skill flags per character (Command/Skill/Special/White/Black),
  overdrive counters and unlocked modes
- Aeons: stats/HP/MP for the 10 aeon blocks, player-set names decoded from memory
- Items: all 112 slots (id + count), key items, Al Bhed primers
- Equipment: name / character / equipped-by editing, atk/crit/formula/abilities display
- Monster Arena: capture counts per area
- Boosters: give all items, max all stats, max sphere levels, learn all
  abilities, shared AP
- Dev: pattern-scan button (ported OffsetScanner) in the top bar

## Offsets

Hardcoded for the current exe build (data section relinked +0x400000 vs the
offsets in the C# source; verified live). A few are **predicted** and need live
verification (marked in `src/ffx.rs`): Al Bhed, in-battle AP flags, and the
party-struct tail (overdrive level/max, sphere level, skill flags). Test
boosters with a backup save.

`src/names.rs` is generated from the C# sources by `gen_names.py` — do not edit
by hand.

## Not ported yet

Equipment ability names, editing empty equipment slots, sphere grid editor,
battle editor, blitzball, FFX-2.
