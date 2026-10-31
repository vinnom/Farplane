mod engine;
mod ffx;
mod patterns;

use eframe::egui;
use std::time::{Duration, Instant};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([980.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Farplane — FFX (Linux)",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Party,
    Items,
    Equipment,
    Abilities,
    Aeons,
    SphereGrid,
    Arena,
    Boosters,
}

struct App {
    game: Option<engine::Game>,
    status: String,
    tab: Tab,
    last_attach: Instant,
    shared_ap: bool,
    /// per-character AP share, default all but Seymour (idx 7)
    shared_ap_chars: [bool; 8],
    /// abilities panel: selected character
    ab_char: usize,
    /// equipment panel: selected slot
    equip_sel: Option<usize>,
}

impl Default for App {
    fn default() -> Self {
        let mut chars = [true; 8];
        chars[7] = false;
        Self {
            game: None,
            status: String::new(),
            tab: Tab::Party,
            last_attach: Instant::now() - Duration::from_secs(5),
            shared_ap: false,
            shared_ap_chars: chars,
            ab_char: 0,
            equip_sel: None,
        }
    }
}

fn scan_all(game: &engine::Game) -> String {
    let mut out = String::new();
    for p in patterns::PATTERNS.iter() {
        match patterns::scan_offset(game, p) {
            Some(v) => out.push_str(&format!("{} = 0x{v:08X}\n", p.name)),
            None => out.push_str(&format!("{} = NOT FOUND\n", p.name)),
        }
    }
    out
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // detach when the game exits; reattach automatically
        if self.game.as_ref().is_some_and(|g| !g.is_alive()) {
            self.game = None;
            self.status = "game process exited — will reattach".into();
        }
        if self.game.is_none() && self.last_attach.elapsed() >= Duration::from_secs(1) {
            self.last_attach = Instant::now();
            match engine::Game::attach("FFX.exe") {
                Ok(g) => {
                    self.status = format!("attached: FFX.exe pid {} — {}", g.pid, g.path);
                    self.game = Some(g);
                }
                Err(e) => self.status = e,
            }
        }

        if self.shared_ap {
            if let Some(g) = &self.game {
                ffx::shared_ap_tick(g, &self.shared_ap_chars);
            }
        }

        egui::TopBottomPanel::top("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if let Some(g) = &self.game {
                    ui.separator();
                    ui.label("Gil:");
                    let mut gil = ffx::read_gil(g).unwrap_or(0);
                    if ui.add(egui::DragValue::new(&mut gil)).changed() {
                        ffx::write_gil(g, gil);
                    }
                    ui.separator();
                    if ui.button("Scan offsets (dev)").clicked() {
                        let out = scan_all(g);
                        self.status = out;
                    }
                }
            });
        });

        egui::TopBottomPanel::bottom("tabs").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Party, "Party");
                ui.selectable_value(&mut self.tab, Tab::Items, "Items");
                ui.selectable_value(&mut self.tab, Tab::Equipment, "Equipment");
                ui.selectable_value(&mut self.tab, Tab::Abilities, "Abilities");
                ui.selectable_value(&mut self.tab, Tab::Aeons, "Aeons");
                ui.selectable_value(&mut self.tab, Tab::SphereGrid, "Sphere Grid");
                ui.selectable_value(&mut self.tab, Tab::Arena, "Arena");
                ui.selectable_value(&mut self.tab, Tab::Boosters, "Boosters");
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let Some(game) = &self.game else {
                ui.centered_and_justified(|ui| {
                    ui.heading("Waiting for FFX.exe…");
                });
                return;
            };
            match self.tab {
                Tab::Party => self.party_panel(ui, game),
                Tab::Items => self.items_panel(ui, game),
                Tab::Equipment => Self::equipment_panel(&mut self.equip_sel, ui, game),
                Tab::Abilities => Self::abilities_panel(&mut self.ab_char, ui, game),
                Tab::Aeons => self.aeons_panel(ui, game),
                Tab::SphereGrid => self.sphere_grid_panel(ui, game),
                Tab::Arena => self.arena_panel(ui, game),
                Tab::Boosters => Self::boosters_panel(
                    &mut self.shared_ap,
                    &mut self.shared_ap_chars,
                    ui,
                    game,
                ),
            }
        });

        ctx.request_repaint_after(if self.shared_ap {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(500)
        });
    }
}

impl App {
    fn party_panel(&self, ui: &mut egui::Ui, game: &engine::Game) {
        egui::Grid::new("party").striped(true).show(ui, |ui| {
            ui.label("Char");
            ui.label("HP");
            ui.label("MP");
            ui.label("Max HP");
            ui.label("Max MP");
            ui.label("Base HP");
            ui.label("Base MP");
            ui.label("AP");
            ui.label("OD");
            ui.label("S.Lvl");
            for h in ["str", "def", "mag", "mdf", "agi", "luk", "eva", "acc"] {
                ui.label(h);
            }
            ui.end_row();
            for idx in 0..ffx::PARTY_COUNT {
                let Some(m) = ffx::read_party(game, idx) else {
                    ui.label("read failed");
                    ui.end_row();
                    continue;
                };
                ui.label(ffx::CHAR_NAMES[idx]);
                let (mut hp, mut mp, mut hp_max, mut mp_max) =
                    (m.cur_hp, m.cur_mp, m.hp_max, m.mp_max);
                if ui.add(egui::DragValue::new(&mut hp)).changed()
                    || ui.add(egui::DragValue::new(&mut mp)).changed()
                    || ui.add(egui::DragValue::new(&mut hp_max)).changed()
                    || ui.add(egui::DragValue::new(&mut mp_max)).changed()
                {
                    ffx::write_hp_mp(game, idx, hp, mp, hp_max, mp_max);
                }
                ui.label(format!("{}", m.base_hp));
                ui.label(format!("{}", m.base_mp));
                ui.label(format!("{}", m.ap_total));
                ui.label(format!("{}/{}", m.od_level, m.od_max));
                ui.label(format!("{}/{}", m.s_lvl_cur, m.s_lvl_tot));
                for s in m.stats {
                    ui.label(s.to_string());
                }
                ui.end_row();
            }
        });
    }

    fn items_panel(&self, ui: &mut egui::Ui, game: &engine::Game) {
        let Some(items) = ffx::read_items(game) else {
            ui.label("read failed");
            return;
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("items").striped(true).show(ui, |ui| {
                ui.label("Slot");
                ui.label("Item");
                ui.label("Count");
                ui.end_row();
                for (slot, &(id, count)) in items.iter().enumerate() {
                    ui.label(format!("{slot:03}"));
                    let mut sel = id;
                    let mut changed = false;
                    egui::ComboBox::from_id_salt(("item", slot))
                        .selected_text(ffx::item_name(sel))
                        .width(160.0)
                        .show_ui(ui, |ui| {
                            for &(iid, n) in ffx::item_names_sorted() {
                                if ui.selectable_value(&mut sel, iid, n).changed() {
                                    changed = true;
                                }
                            }
                        });
                    if changed {
                        ffx::write_item(game, slot, sel, count);
                    }
                    let mut c = count;
                    if ui.add(egui::DragValue::new(&mut c).range(0..=99)).changed() {
                        ffx::write_item(game, slot, id, c);
                    }
                    ui.end_row();
                }
            });
            self.key_items_section(ui, game);
            self.albhed_section(ui, game);
        });
    }

    fn key_items_section(&self, ui: &mut egui::Ui, game: &engine::Game) {
        let Some(v) = ffx::read_key_items(game) else { return };
        egui::CollapsingHeader::new("Key Items")
            .default_open(false)
            .show(ui, |ui| {
                egui::Grid::new("keyitems").striped(true).show(ui, |ui| {
                    for (col, &(bit, name)) in ffx::KEY_ITEMS.iter().enumerate() {
                        let mut checked = v & (1u64 << bit) != 0;
                        if ui.checkbox(&mut checked, name).changed() {
                            ffx::write_key_item_bit(game, bit, checked);
                        }
                        if (col + 1) % 4 == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
    }

    fn albhed_section(&self, ui: &mut egui::Ui, game: &engine::Game) {
        let Some(v) = ffx::read_albhed(game) else { return };
        egui::CollapsingHeader::new("Al Bhed Primers")
            .default_open(false)
            .show(ui, |ui| {
                egui::Grid::new("albhed").striped(true).show(ui, |ui| {
                    // KEY_ITEMS bits 4..=29 are the 26 primers, in order
                    let primers: Vec<&(u8, &str)> = ffx::KEY_ITEMS
                        .iter()
                        .filter(|(b, _)| (4..=29).contains(b))
                        .collect();
                    for (i, &&(_, name)) in primers.iter().enumerate() {
                        let mut checked = v & (1u32 << (4 + i)) != 0;
                        if ui.checkbox(&mut checked, name).changed() {
                            ffx::write_albhed_bit(game, i, checked);
                        }
                        if (i + 1) % 6 == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
    }

    fn arena_panel(&self, ui: &mut egui::Ui, game: &engine::Game) {
        let Some(counts) = ffx::read_capture_counts(game) else {
            ui.label("read failed");
            return;
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (area, idxs) in ffx::MONSTER_AREAS.iter() {
                egui::CollapsingHeader::new(*area).default_open(true).show(ui, |ui| {
                    egui::Grid::new(("arena", *area)).striped(true).show(ui, |ui| {
                        for &idx in idxs.iter() {
                            ui.label(ffx::MONSTER_NAMES[idx]);
                            let mut c = counts[idx];
                            if ui.add(egui::DragValue::new(&mut c).range(0..=10)).changed() {
                                ffx::write_capture_count(game, idx, c);
                            }
                            ui.end_row();
                        }
                    });
                });
            }
        });
    }

    fn abilities_panel(ab_char: &mut usize, ui: &mut egui::Ui, game: &engine::Game) {
        egui::ComboBox::from_id_salt("abchar")
            .selected_text(ffx::CHAR_NAMES[*ab_char])
            .show_ui(ui, |ui| {
                for (i, n) in ffx::CHAR_NAMES.iter().enumerate() {
                    ui.selectable_value(ab_char, i, *n);
                }
            });
        ui.separator();
        let Some(flags) = ffx::read_skill_flags(game, *ab_char) else {
            ui.label("read failed");
            return;
        };
        for ty in ["Command", "Skill", "Special", "WhiteMagic", "BlackMagic"] {
            egui::CollapsingHeader::new(ty)
                .default_open(ty == "Command")
                .show(ui, |ui| {
                    egui::Grid::new(("abilities", ty)).striped(true).show(ui, |ui| {
                        let mut col = 0;
                        for &(bit, name, _) in
                            ffx::ABILITIES.iter().filter(|&&(_, _, t)| t == ty)
                        {
                            let byte = (bit / 8) as usize;
                            let mut checked = flags[byte] & (1 << (bit % 8)) != 0;
                            if ui.checkbox(&mut checked, name).changed() {
                                ffx::toggle_skill_flag(game, *ab_char, bit);
                            }
                            col += 1;
                            if col % 2 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
        }
        egui::CollapsingHeader::new("Overdrives").default_open(true).show(ui, |ui| {
            let counters = ffx::read_od_counters(game, *ab_char).unwrap_or([0; 20]);
            let modes = ffx::read_od_modes(game, *ab_char).unwrap_or([0; 3]);
            egui::Grid::new("overdrives").striped(true).show(ui, |ui| {
                for (i, n) in ffx::OD_MODES.iter().enumerate() {
                    ui.label(*n);
                    let mut c = counters[i];
                    if ui.add(egui::DragValue::new(&mut c).range(0..=9999)).changed() {
                        ffx::write_od_counter(game, *ab_char, i, c);
                    }
                    let mut on = modes[i / 8] & (1 << (i % 8)) != 0;
                    if ui.checkbox(&mut on, "unlocked").changed() {
                        ffx::toggle_od_mode(game, *ab_char, i as u8);
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn aeons_panel(&self, ui: &mut egui::Ui, game: &engine::Game) {
        egui::Grid::new("aeons").striped(true).show(ui, |ui| {
            ui.label("Aeon");
            ui.label("HP");
            ui.label("MP");
            ui.label("Base HP");
            ui.label("Base MP");
            ui.label("str def mag mdf agi luk eva acc");
            ui.end_row();
            for i in 0..10usize {
                let Some(m) = ffx::read_party(game, 8 + i) else { continue };
                ui.label(ffx::aeon_name(game, i));
                let (mut hp, mut mp, mut hp_max, mut mp_max) =
                    (m.cur_hp, m.cur_mp, m.hp_max, m.mp_max);
                if ui.add(egui::DragValue::new(&mut hp)).changed()
                    || ui.add(egui::DragValue::new(&mut mp)).changed()
                    || ui.add(egui::DragValue::new(&mut hp_max)).changed()
                    || ui.add(egui::DragValue::new(&mut mp_max)).changed()
                {
                    ffx::write_hp_mp(game, 8 + i, hp, mp, hp_max, mp_max);
                }
                ui.label(format!("{}", m.base_hp));
                ui.label(format!("{}", m.base_mp));
                ui.horizontal(|ui| {
                    for s in m.stats {
                        ui.label(s.to_string());
                    }
                });
                ui.end_row();
            }
        });
    }

    fn boosters_panel(
        shared_ap: &mut bool,
        shared_ap_chars: &mut [bool; 8],
        ui: &mut egui::Ui,
        game: &engine::Game,
    ) {
        ui.horizontal(|ui| {
            if ui.button("Give All Items").clicked() {
                ffx::give_all_items(game);
            }
            if ui.button("Max All Stats").clicked() {
                ffx::max_all_stats(game);
            }
            if ui.button("Max Sphere Levels").clicked() {
                ffx::max_sphere_levels(game);
            }
            if ui.button("Learn All Abilities").clicked() {
                ffx::learn_all_abilities(game);
            }
        });
        ui.separator();
        ui.checkbox(shared_ap, "Shared AP (keeps AP flags set for checked characters)");
        if *shared_ap {
            ui.horizontal(|ui| {
                for (i, n) in ffx::CHAR_NAMES.iter().enumerate() {
                    ui.checkbox(&mut shared_ap_chars[i], *n);
                }
            });
        }
    }

    fn equipment_panel(
        equip_sel: &mut Option<usize>,
        ui: &mut egui::Ui,
        game: &engine::Game,
    ) {
        // detail editor pinned at the bottom of the tab
        egui::TopBottomPanel::bottom("equip_editor").show_inside(ui, |ui| {
            let Some(sel) = *equip_sel else {
                ui.label("Click a slot index (▶) to edit its abilities.");
                return;
            };
            let Some(e) = ffx::read_equip(game, sel) else { return };
            if e.occupied == 0 {
                ui.label(format!("Slot {sel} is empty — pick a name in the grid to create an item."));
                return;
            }
            if e.character >= 7 {
                ui.label(format!("Slot {sel}: display only (Seymour/aeon)."));
                return;
            }
            ui.label(format!(
                "Slot {sel} — {} ({})",
                ffx::equip_name(&e),
                ffx::CHAR_NAMES[(e.character as usize).min(7)]
            ));
            ui.horizontal(|ui| {
                let mut atk = e.atk;
                if ui.add(egui::DragValue::new(&mut atk).range(0..=255)).changed() {
                    ffx::write_equip_field(game, sel, 0x09, &atk);
                }
                ui.label("Atk");
                let mut cnt = e.ability_count;
                if ui.add(egui::DragValue::new(&mut cnt).range(0..=4)).changed() {
                    ffx::write_equip_field(game, sel, 0x0B, &cnt);
                    // clear abilities beyond the new count (like the C# panel)
                    for s in cnt..4u8 {
                        ffx::write_equip_field(game, sel, 0x0E + s as u64 * 2, &0x00FFu16);
                    }
                }
                ui.label("Ability count");
            });
            for slot in 0..4 {
                let cur = e.abilities[slot];
                let mut sel_id = cur;
                let mut changed = false;
                egui::ComboBox::from_id_salt(("eab", sel, slot))
                    .selected_text(ffx::auto_ability_name(sel_id))
                    .width(180.0)
                    .show_ui(ui, |ui| {
                        for &(aid, n) in ffx::aa_names_sorted() {
                            if ui.selectable_value(&mut sel_id, aid, n).changed() {
                                changed = true;
                            }
                        }
                    });
                if changed {
                    ffx::write_equip_ability(game, sel, slot, sel_id);
                }
            }
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let items: Vec<Option<ffx::EquipItem>> =
                (0..ffx::EQUIP_SLOTS).map(|i| ffx::read_equip(game, i)).collect();
            let mut buckets: [Vec<usize>; 18] = std::array::from_fn(|_| Vec::new());
            for (i, e) in items.iter().enumerate() {
                if let Some(e) = e {
                    buckets[(e.character.min(17)) as usize].push(i);
                }
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
            // playable characters 0-6: editable
            for c in 0..=6usize {
                if buckets[c].is_empty() {
                    continue;
                }
                egui::CollapsingHeader::new(ffx::CHAR_NAMES[c])
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::Grid::new(("equip", c)).striped(true).show(ui, |ui| {
                            equip_header(ui);
                            for &idx in &buckets[c] {
                                equip_row(ui, game, equip_sel, idx, items[idx].unwrap(), true);
                            }
                        });
                    });
            }
            // Seymour (7) and aeons (8-17): display only, no name tables
            if !buckets[7].is_empty() {
                egui::CollapsingHeader::new("Seymour")
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::Grid::new(("equip", 7)).striped(true).show(ui, |ui| {
                            equip_header(ui);
                            for &idx in &buckets[7] {
                                equip_row(ui, game, equip_sel, idx, items[idx].unwrap(), false);
                            }
                        });
                    });
            }
            let aeon_slots: Vec<usize> = (8..18).flat_map(|c| buckets[c].clone()).collect();
            if !aeon_slots.is_empty() {
                egui::CollapsingHeader::new("Aeons")
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::Grid::new(("equip", 8)).striped(true).show(ui, |ui| {
                            equip_header(ui);
                            for &idx in &aeon_slots {
                                equip_row(ui, game, equip_sel, idx, items[idx].unwrap(), false);
                            }
                        });
                    });
            }
            });
        });
    }

    fn sphere_grid_panel(&self, ui: &mut egui::Ui, game: &engine::Game) {
        let cur = ffx::read_sg_cursor(game).unwrap_or(-1);
        ui.label(format!("in-game cursor node: {cur}"));
        if !(0..ffx::SG_NODE_COUNT as i32).contains(&cur) {
            ui.label("Cursor out of range — open the sphere grid screen in-game?");
            return;
        }
        let (nt, act) = ffx::read_sg_node(game, cur as usize).unwrap_or((0, 0));
        ui.horizontal(|ui| {
            let mut sel = (nt as usize).min(126);
            let mut changed = false;
            egui::ComboBox::from_id_salt("sgtype")
                .selected_text(ffx::NODE_TYPES[sel])
                .width(160.0)
                .show_ui(ui, |ui| {
                    for &(tid, n) in ffx::node_types_sorted() {
                        if ui.selectable_value(&mut sel, tid as usize, n).changed() {
                            changed = true;
                        }
                    }
                });
            if changed {
                ffx::write_sg_node_type(game, cur as usize, sel as u16);
            }
            ui.label(format!("Node type: 0x{nt:02X}"));
        });
        ui.horizontal(|ui| {
            let mut a = act;
            if ui.add(egui::DragValue::new(&mut a).range(0..=255)).changed() {
                ffx::write_sg_activation(game, cur as usize, a);
            }
            ui.label("Activated by (255 = none)");
        });
    }
}

fn equip_header(ui: &mut egui::Ui) {
    ui.label("Idx");
    ui.label("Name");
    ui.label("Char");
    ui.label("Equipped");
    ui.label("Atk");
    ui.label("Crit");
    ui.label("Fml");
    ui.label("Abilities");
    ui.end_row();
}

#[allow(clippy::too_many_arguments)]
fn equip_row(
    ui: &mut egui::Ui,
    game: &engine::Game,
    equip_sel: &mut Option<usize>,
    idx: usize,
    e: ffx::EquipItem,
    editable: bool,
) {
    let sel_text = if *equip_sel == Some(idx) {
        format!("▶ {idx:03}")
    } else {
        format!("{idx:03}")
    };
    if ui.selectable_label(*equip_sel == Some(idx), sel_text).clicked() {
        *equip_sel = Some(idx);
    }
    if editable && e.character < 7 {
        let name = ffx::equip_name(&e);
        let group_char = e.character as usize;
        let mut sel = e.name as usize;
        let mut nch = false;
        egui::ComboBox::from_id_salt(("ename", idx))
            .selected_text(name)
            .width(150.0)
            .show_ui(ui, |ui| {
                for &(name_idx, n) in ffx::equip_names_sorted(group_char) {
                    if ui
                        .selectable_value(&mut sel, name_idx as usize, n)
                        .changed()
                    {
                        nch = true;
                    }
                }
            });
        if nch {
            if e.occupied == 0 {
                // prefer a full clone from an identical item, else a bare one
                if let Some(src) = ffx::find_equip_template(game, group_char as u8, sel as u8) {
                    ffx::clone_equip_item(game, src, idx);
                } else {
                    ffx::create_equip_item(game, idx, sel as u8, group_char as u8);
                }
            } else {
                ffx::write_equip_field(game, idx, 0x00, &(sel as u8));
            }
        }
        let mut c = e.character as usize;
        let mut cch = false;
        egui::ComboBox::from_id_salt(("echar", idx))
            .selected_text(if c < 8 { ffx::CHAR_NAMES[c] } else { "aeon" })
            .width(80.0)
            .show_ui(ui, |ui| {
                for (i, n) in ffx::CHAR_NAMES.iter().enumerate() {
                    if ui.selectable_value(&mut c, i, *n).changed() {
                        cch = true;
                    }
                }
            });
        if cch {
            // occupied item: reassign character; empty slot: just move it
            ffx::write_equip_field(game, idx, 0x04, &(c as u8));
        }
        let mut eb = e.equipped_by as usize;
        let mut ebch = false;
        egui::ComboBox::from_id_salt(("eby", idx))
            .selected_text(if e.equipped_by == 0xFFFF {
                "none"
            } else if eb < 8 {
                ffx::CHAR_NAMES[eb]
            } else {
                "???"
            })
            .width(80.0)
            .show_ui(ui, |ui| {
                let mut none = eb == 0xFFFF;
                if ui.selectable_value(&mut none, true, "none").changed() {
                    eb = 0xFFFF;
                    ebch = true;
                }
                for (i, n) in ffx::CHAR_NAMES.iter().enumerate() {
                    if ui.selectable_value(&mut eb, i, *n).changed() {
                        ebch = true;
                    }
                }
            });
        if ebch && e.occupied != 0 {
            ffx::write_equip_field(game, idx, 0x06, &(eb as u16));
        }
    } else {
        ui.label(ffx::equip_name(&e));
        ui.label(if e.character < 8 {
            ffx::CHAR_NAMES[e.character as usize]
        } else {
            "aeon"
        });
        ui.label(if e.equipped_by == 0xFFFF {
            "none"
        } else if (e.equipped_by as usize) < 8 {
            ffx::CHAR_NAMES[e.equipped_by as usize]
        } else {
            "???"
        });
    }
    ui.label(format!("{}", e.atk));
    ui.label(format!("{}", e.crit));
    ui.label(format!("{}", e.dmg_formula));
    ui.label(
        e.abilities
            .iter()
            .take(e.ability_count as usize)
            .map(|&a| ffx::auto_ability_name(a))
            .collect::<Vec<_>>()
            .join(", "),
    );
    ui.end_row();
}
