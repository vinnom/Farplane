# Farplane → Linux: Port Feasibility Study

## Context

Farplane is a trainer for FINAL FANTASY X/X-2 HD Remaster — C#/.NET Framework 4.5.2, WPF + MahApps.Metro, Windows-only. It works purely by editing the running game's memory (no save/file editing). This repo runs the game on Linux via Steam Proton; the goal is Farplane-like functionality without depending on Wine for the trainer. This document is a feasibility study for a native Linux port that attaches to the game under Proton. **No migration yet — this study is the deliverable.** (Study date: 2026-10-25.)

Verified environment: game installed (app id 359870, `.../steamapps/common/FINAL FANTASY FFX&FFX-2 HD Remaster/`), Proton 10.0 (10.1000-105), prefix initialized. `FFX.exe`/`FFX-2.exe` are 32-bit PE32 (i386, MSVC 6.00 era). ProtonDB rating Gold; FFX runs well, FFX-2 mostly fixed in recent Proton. **No existing Linux port or Proton-compatible fork exists anywhere** — this would be novel, and Farplane's offsets/values are the valuable prior art.

## What Farplane actually is (reuse map)

~19.8k source LOC total. The Windows-bound surface is tiny; the bulk ports directly.

| Component | LOC | Fate |
|---|---|---|
| FFX/ + FFX2/ logic, offsets, value tables, cheats | ~6.9k | **Port ~1:1** — offsets are plain ints, value tables plain arrays, cheats struct read/writes |
| `FFX/Offsets.cs` (21 VAs), `FFX2/Offsets.cs` (~57) | small | **Port verbatim** — the contract with the game binary. e.g. `CurrentGil 0xD307D8`, `PartyStatsBase 0xD32060` |
| `Memory/OffsetScanner.cs` (24 x86 byte patterns) | small | **Port** (~50 LOC) — insurance if Wine's layout ever shifts |
| Memory engine (`MemoryReader/WinAPI.cs`, `Memory/SigScan.cs`, `Memory/GameMemory.cs`, MemorySharp) | ~1k | **Replace** with ~200–250 LOC Linux backend |
| UI: 49 XAML + ~9–10k C# (WPF + MahApps.Metro) | ~13k | **Rewrite** — WPF does not run on Linux |
| `Mods/` + Fasm.NET + `Memory/Assembly.cs` (x86 injection) | ~750 + deps | **Drop** — dead code (mod system reverted in b2c932c) |

## Linux/Proton attach model (verified)

- **Process discovery**: scan `/proc/*/cmdline`+`comm` for `FFX.exe`/`FFX-2.exe`; confirm by `/proc/PID/maps` containing the exe path. Wine sets `comm` and rewrites `argv[0]` to the exe name. (Classic WoW64 has two wine processes — match on maps, not name alone.)
- **Module base & offsets**: Proton 10 defaults to **classic WoW64** (separate 32-bit process); new WoW64 is opt-in via `PROTON_USE_WOW64=1`. Both attachable. Wine honors the PE preferred ImageBase — FFX.exe has no ASLR flags (2001 MSVC), so it maps at **0x400000** and all hardcoded VAs stay valid. Spike confirms empirically.
- **Read/write**: `/proc/PID/mem` (pread/pwrite) or `process_vm_readv`/`writev`, same-UID, no root — **after** `sysctl kernel.yama.ptrace_scope=0`. Verified: this machine has `ptrace_scope=1` (denies non-ancestor attach). One-time sysctl, documented as a standing requirement. No `proc_mem.*` restrictions in kernel cmdline here.
- **Operational**: Steam launcher can respawn the exe → poll PID (Farplane already polls). Games never run simultaneously.

## Options compared

| | A: Rust + egui | B: .NET 8 + Avalonia | C: Kotlin/Java (JVM) | D: Stopgap — existing build in prefix |
|---|---|---|---|---|
| Reused | ~5k LOC ported logic | ~7.5k LOC nearly verbatim (same language) | ~6k LOC rewrite | 100% (binary unchanged) |
| Rewritten | engine ~250 LOC, UI ~3–4k egui | engine ~200 LOC, UI: 49 XAML→axaml + MahApps→Fluent rebuild | everything | 0 |
| Effort | **25–37 person-days** | 20–32 | 35–50, no advantage | 0.5–1 to test |
| Key risks | transcription errors in value tables (mitigate: scripted conversion) | MahApps styling churn; Avalonia gaps (DataGrid, dialogs) | heaviest rewrite, JVM runtime | WPF-on-Wine almost certainly broken (<10%) |

**Stopgap (D) details**: `protontricks 359870 dotnet452`, launch via `protontricks-launch`. Cross-process memory inside a prefix works (same wineserver, no ptrace involved). Blocker: real .NET WPF on Wine is D3D9-heavy closed-source; MahApps custom chrome + animations are exactly what fails. Worth one evening to disprove, not a strategy.

## Recommendation

**Option A: Rust + egui**, FFX first, then FFX-2, core panels first. Rationale: the UI is a rewrite in *both* A and B (MahApps has no Avalonia port, so B's UI ≈ rewrite cost too); the only real difference is language mechanics for ~5–7k LOC of logic, and A yields a single static binary, zero runtime deps, and the best ecosystem fit for process-memory tooling (`read-process-memory` crate, actively maintained as of Oct 2026; egui covers tabs/grids/numeric inputs natively). B is the documented fallback if table transcription proves error-prone. C offers nothing A doesn't.

## Phased plan

- **Phase 0 — feasibility spike** (1–2 days): throwaway Rust crate (`read-process-memory` + `libc`), ~150 LOC:
  1. Find `FFX.exe` under Proton (scan `/proc/*/cmdline` + maps; note classic vs WoW64 shape)
  2. Resolve module base from `/proc/PID/maps` → expect 0x400000
  3. Read `CurrentGil` at base+0xD307D8, dump `PartyStatsBase` block at base+0xD32060; compare gil vs in-game menu
  4. Write gil+1 via `process_vm_writev` (crate is read-only), re-read, confirm in game
  5. Record EPERM at default ptrace_scope, success at scope 0
  - **Pass**: P1–P5 all work. Fallback if P3 fails: port OffsetScanner patterns to recover true offsets (converts failure into Phase 1 data).
- **Phase 1 — core** (12–18 days): memory engine; FFX offsets/values/structs port; egui shell + FFX core panels (party stats, gil, items, equipment)
- **Phase 2 — rest** (8–12 days): remaining FFX (blitzball, sphere grid, monster arena, debug flags, boosters) + all FFX-2
- **Phase 3 — packaging** (3–5 days): process picker, config persistence, release build

**Total: ~25–37 person-days** (5–8 weeks part-time).

## Verification

Phase 0 spike pass/fail criteria as above, run with the game launched via Steam (Proton 10) and `sudo sysctl kernel.yama.ptrace_scope=0` temporarily for the test.

## Phase 0 results (2026-10-25, ran against a live game)

All spike checks **passed** (Python probe, `/proc/PID/mem`; same mechanism the Rust engine will use):

- P1 process discovery ✓, P2 base 0x400000 ✓, P4 read/write round-trip ✓
- P3 offsets ✓ — but with two important discoveries, because the local `FFX.exe` is a **newer build** (SHA256 `0537B2A1…` matches neither hash in `Memory/GameMemory.cs`):
  1. **All hardcoded data pointers shifted +0x400000** (relinked data section). Verified in-game: gil `0xD307D8 → 0x11307D8` (= 120970, unique match), party list `0x11307E8`, party stats base `0x1132060`, equipment/key items/monster arena/AP flags follow the same delta.
  2. **`PartyMember` struct front compressed by 4 bytes** (stride 0x94 unchanged): `BaseHp@0x0, BaseMp@0x4, stats[8]@0x8, ApTotal@0x14, CurHp@0x18, CurMp@0x1C, HpMax@0x20, MpMax@0x24`. Verified against in-game values (Tidus 2520/2520 HP, 520 base + sphere grid).
- The `OffsetScanner` port (first-match, `??` wildcards, pointer read at match+ByteOffset) works: ~12/23 patterns found offsets on the new build; the rest need updated patterns (code changed) — Phase 1 task.
- Wine maps note: only the `r--p` views of the exe carry its filename in `/proc/PID/maps`; `.data` is an anonymous `rw-p` block — engine must take the lowest named mapping as base and read all ranges in the image span.

Probe scripts: `/tmp/ffx_spike.py` (P1–P5), `/tmp/ffx_scan.py` (OffsetScanner port), `/tmp/ffx_decode.py` (party decode).

## Sources (key)

- Local verification: Proton 10 launcher script (classic WoW64 default), `/proc/sys/kernel/yama/ptrace_scope`, game files, `FFX/Offsets.cs`
- `read-process-memory` crate (docs.rs/crates.io — Linux via process_vm_readv, **read-only**, write needs ~10 LOC libc), egui/eframe
- Kernel: `/proc/PID/mem` + process_vm_readv same-UID access; Yama ptrace_scope default 1
- Wine: `use_aslr()` requires DYNAMIC_BASE (FFX.exe has none → 0x400000); comm/argv rewrite; classic vs new WoW64
- Avalonia WPF migration docs; wine-mono WPF bug 24501 (WPF-on-Wine blocker); ProtonDB app 359870
