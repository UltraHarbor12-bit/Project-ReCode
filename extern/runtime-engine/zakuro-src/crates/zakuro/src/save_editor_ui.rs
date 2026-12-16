//! Digivice-styled PC Save Editor UI for Project Re:Code (F7 in-game & `--save-editor` standalone).

use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use zakuro_core::achievements::UiLang;
use zakuro_core::save_editor::{
    digimon_name, digimon_stage, item_name, list_save_slots, savedata_dir, BagSlot, SaveEditorDoc,
    BAG_SLOTS, DIGIMON_CATALOG, ITEM_CATALOG, MAX_BITS,
};

fn tr(lang: UiLang, es: &'static str, en: &'static str, ja: &'static str) -> &'static str {
    match lang {
        UiLang::Es => es,
        UiLang::En => en,
        UiLang::Ja => ja,
    }
}

fn stage_label(stage: &str, lang: UiLang) -> &'static str {
    match stage {
        "Todos" => tr(lang, "Todos", "All", "すべて"),
        "Mega" => tr(lang, "Mega", "Mega", "究極体"),
        "Definitivo" => tr(lang, "Definitivo", "Ultimate", "完全体"),
        "Campeón" => tr(lang, "Campeón", "Champion", "成熟期"),
        "Novato" => tr(lang, "Novato", "Rookie", "成長期"),
        "Bebé II" => tr(lang, "Bebé II", "In-Training", "幼年期II"),
        "Bebé I" => tr(lang, "Bebé I", "Fresh", "幼年期I"),
        _ => tr(lang, "Otro", "Other", "その他"),
    }
}

fn cat_label(cat: &str, lang: UiLang) -> &'static str {
    match cat {
        "Todos" => tr(lang, "Todos", "All", "すべて"),
        "Curación" => tr(lang, "Curación", "Healing", "回復"),
        "Plugins y Chips" => tr(lang, "Plugins y Chips", "Plugins & Chips", "プラグイン"),
        "Comida" => tr(lang, "Comida", "Food", "食べ物"),
        "Peces" => tr(lang, "Peces", "Fish", "魚"),
        "Digievolución" => tr(lang, "Digievolución", "Digivolution", "進化アイテム"),
        "Utilidad" => tr(lang, "Utilidad", "Utility", "便利"),
        _ => tr(lang, "Otros", "Other", "その他"),
    }
}

pub struct SaveEditorState {
    pub slot: usize,
    pub tab: u8, // 0 = Digimon, 1 = Inventario, 2 = Bits
    pub doc: Option<SaveEditorDoc>,
    pub status: Option<(bool, String)>,
    pub digi_search: String,
    pub digi_stage: String,
    pub item_search: String,
    pub item_cat: String,
    pub edit_bag_slot: Option<usize>,
    pub loaded_once: bool,
}

impl Default for SaveEditorState {
    fn default() -> Self {
        Self {
            slot: 0,
            tab: 0,
            doc: None,
            status: None,
            digi_search: String::new(),
            digi_stage: "Mega".to_owned(),
            item_search: String::new(),
            item_cat: "Todos".to_owned(),
            edit_bag_slot: None,
            loaded_once: false,
        }
    }
}

fn fmt_commas(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn stage_colors(stage: &str) -> (Color32, Color32, &'static str) {
    match stage {
        "Mega" => (Color32::from_rgb(255, 214, 78), Color32::from_rgb(54, 38, 10), "MEGA"),
        "Definitivo" => (Color32::from_rgb(204, 152, 255), Color32::from_rgb(42, 20, 68), "ULT"),
        "Campeón" => (Color32::from_rgb(96, 224, 255), Color32::from_rgb(12, 46, 74), "CMP"),
        "Novato" => (Color32::from_rgb(112, 245, 178), Color32::from_rgb(12, 52, 38), "NOV"),
        "Bebé II" => (Color32::from_rgb(142, 212, 255), Color32::from_rgb(18, 42, 68), "BB2"),
        "Bebé I" => (Color32::from_rgb(180, 218, 255), Color32::from_rgb(20, 38, 62), "BB1"),
        _ => (Color32::from_rgb(165, 190, 215), Color32::from_rgb(22, 34, 52), "OTRO"),
    }
}

fn category_color(cat: &str) -> Color32 {
    match cat {
        "Curación" => Color32::from_rgb(112, 245, 168),
        "Plugins y Chips" => Color32::from_rgb(98, 228, 255),
        "Comida" => Color32::from_rgb(255, 198, 96),
        "Peces" => Color32::from_rgb(118, 198, 255),
        "Digievolución" => Color32::from_rgb(212, 156, 255),
        "Utilidad" => Color32::from_rgb(124, 245, 226),
        _ => Color32::from_rgb(175, 204, 232),
    }
}

fn paint_cyber_grid(ui: &egui::Ui, rect: egui::Rect) {
    let p = ui.painter().with_clip_rect(rect);
    let fine = Stroke::new(1.0, Color32::from_rgba_unmultiplied(64, 190, 255, 14));
    let major = Stroke::new(1.0, Color32::from_rgba_unmultiplied(88, 222, 255, 26));
    let step = 28.0;
    let mut x = rect.left();
    let mut ix = 0;
    while x < rect.right() {
        p.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            if ix % 4 == 0 { major } else { fine },
        );
        x += step;
        ix += 1;
    }
    let mut y = rect.top();
    let mut iy = 0;
    while y < rect.bottom() {
        p.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            if iy % 4 == 0 { major } else { fine },
        );
        y += step;
        iy += 1;
    }
}

fn digivice_card() -> egui::Frame {
    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(10, 28, 62, 238))
        .stroke(Stroke::new(1.2, Color32::from_rgba_unmultiplied(68, 196, 255, 175)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
}

fn cyber_chip(ui: &mut egui::Ui, text: &str, active: bool, accent: Color32) -> egui::Response {
    let (fill, stroke_col, txt_col) = if active {
        (
            Color32::from_rgba_unmultiplied(accent.r() / 3, accent.g() / 3, accent.b() / 3, 235),
            accent,
            Color32::WHITE,
        )
    } else {
        (
            Color32::from_rgb(13, 34, 70),
            Color32::from_rgba_unmultiplied(72, 152, 208, 130),
            Color32::from_rgb(186, 220, 245),
        )
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(txt_col).size(11.5).strong())
            .fill(fill)
            .stroke(Stroke::new(if active { 1.5 } else { 1.0 }, stroke_col))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 24.0)),
    )
}

fn stat_bar_row(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut u32,
    min: u32,
    max: u32,
    bar_col: Color32,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized(
            [58.0, 20.0],
            egui::Label::new(
                RichText::new(label)
                    .color(Color32::from_rgb(176, 224, 252))
                    .strong()
                    .size(12.0),
            ),
        );
        let frac = ((*val).saturating_sub(min) as f32 / (max - min).max(1) as f32).clamp(0.0, 1.0);
        let bar_w = (ui.available_width() - 88.0).max(70.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 12.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(6, 16, 36));
        if frac > 0.0 {
            let fill_r = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac, rect.height()));
            p.rect_filled(fill_r, CornerRadius::same(4), bar_col);
        }
        p.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(92, 198, 245, 110)),
            egui::StrokeKind::Inside,
        );
        if ui
            .add_sized(
                [72.0, 20.0],
                egui::DragValue::new(val).range(min..=max).speed(if max > 1000 { 25.0 } else { 3.0 }),
            )
            .changed()
        {
            changed = true;
        }
    });
    changed
}

fn stat_bar_row_u16(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut u16,
    min: u16,
    max: u16,
    bar_col: Color32,
) {
    let mut tmp = *val as u32;
    if stat_bar_row(ui, label, &mut tmp, min as u32, max as u32, bar_col) {
        *val = tmp.clamp(min as u32, max as u32) as u16;
    }
}

fn apply_digivice_visuals(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.dark_mode = true;
    v.panel_fill = Color32::from_rgb(7, 20, 46);
    v.window_fill = Color32::from_rgb(8, 22, 48);
    v.extreme_bg_color = Color32::from_rgb(6, 16, 36);
    v.widgets.inactive.bg_fill = Color32::from_rgb(14, 38, 76);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(14, 38, 76);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(74, 178, 238, 145));
    v.widgets.hovered.bg_fill = Color32::from_rgb(22, 62, 118);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(22, 62, 118);
    v.widgets.hovered.bg_stroke = Stroke::new(1.3, Color32::from_rgb(112, 236, 255));
    v.widgets.active.bg_fill = Color32::from_rgb(28, 92, 162);
    v.widgets.active.bg_stroke = Stroke::new(1.5, Color32::from_rgb(255, 218, 92));
    v.selection.bg_fill = Color32::from_rgb(24, 112, 186);
    v.selection.stroke = Stroke::new(1.2, Color32::from_rgb(122, 240, 255));
}

pub fn render_save_editor(
    st: &mut SaveEditorState,
    open_flag: &mut bool,
    standalone: bool,
    parent_ui: &mut egui::Ui,
    data_dir: &std::path::Path,
    lang: UiLang,
) -> bool {
    if !*open_flag {
        return false;
    }

    let load_slot = |slot: usize| -> Result<SaveEditorDoc, String> {
        let fname = match slot {
            0 => "d00.bin",
            1 => "d01.bin",
            _ => "d02.bin",
        };
        let path = savedata_dir(data_dir).join(fname);
        SaveEditorDoc::load(&path)
    };

    if !st.loaded_once {
        st.loaded_once = true;
        let slots = list_save_slots(data_dir);
        if let Some(first) = slots.iter().find(|s| s.exists) {
            st.slot = first.slot_index;
        }
        match load_slot(st.slot) {
            Ok(doc) => {
                st.doc = Some(doc);
                st.status = None;
            }
            Err(e) => {
                st.doc = None;
                st.status = Some((false, e));
            }
        }
    }

    let mut close_app = false;
    let draw_inner = |ui: &mut egui::Ui| {
        apply_digivice_visuals(ui);
        let full_rect = ui.max_rect();
        paint_cyber_grid(ui, full_rect);

        // ================= DIGIVICE HEADER BAR =================
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(12, 40, 86, 246))
            .stroke(Stroke::new(1.6, Color32::from_rgb(84, 224, 255)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Left glowing vector Digivice emblem (no missing font glyphs!)
                    let (em_rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), egui::Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(em_rect, CornerRadius::same(7), Color32::from_rgb(8, 24, 54));
                    p.rect_stroke(
                        em_rect,
                        CornerRadius::same(7),
                        Stroke::new(1.5, Color32::from_rgb(255, 214, 82)),
                        egui::StrokeKind::Inside,
                    );
                    // Mini Digivice screen + golden core
                    let scr = em_rect.shrink2(Vec2::new(7.0, 9.0));
                    p.rect_filled(scr, CornerRadius::same(3), Color32::from_rgb(22, 92, 168));
                    p.rect_stroke(
                        scr,
                        CornerRadius::same(3),
                        Stroke::new(1.2, Color32::from_rgb(108, 236, 255)),
                        egui::StrokeKind::Inside,
                    );
                    p.circle_filled(em_rect.center(), 3.2, Color32::from_rgb(255, 224, 102));

                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("DIGIVICE // SAVE EDITOR")
                                .color(Color32::from_rgb(235, 250, 255))
                                .strong()
                                .size(16.0),
                        );
                        ui.label(
                            RichText::new("Project Re:Code  ·  Digimon World Re:Digitize Decode")
                                .color(Color32::from_rgb(122, 222, 255))
                                .size(11.0),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if standalone {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(tr(lang, "× Cerrar", "× Close", "× 閉じる")).color(Color32::WHITE).strong())
                                        .fill(Color32::from_rgb(138, 36, 56))
                                        .stroke(Stroke::new(1.2, Color32::from_rgb(255, 130, 148)))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(76.0, 28.0)),
                                )
                                .clicked()
                            {
                                close_app = true;
                            }
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("↻").color(Color32::from_rgb(175, 238, 255)).strong())
                                    .fill(Color32::from_rgb(14, 42, 82))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(82, 198, 245)))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(28.0, 28.0)),
                            )
                            .on_hover_text("Recargar ranura desde disco")
                            .clicked()
                        {
                            st.edit_bag_slot = None;
                            match load_slot(st.slot) {
                                Ok(doc) => {
                                    st.doc = Some(doc);
                                    st.status = Some((true, format!("Recargado d0{}.bin desde disco.", st.slot)));
                                }
                                Err(e) => {
                                    st.doc = None;
                                    st.status = Some((false, e));
                                }
                            }
                        }
                        for s in (0..3).rev() {
                            let active = st.slot == s;
                            let lbl = format!("Slot {}", s + 1);
                            if cyber_chip(ui, &lbl, active, Color32::from_rgb(92, 232, 255)).clicked() {
                                st.slot = s;
                                st.edit_bag_slot = None;
                                match load_slot(s) {
                                    Ok(doc) => {
                                        st.doc = Some(doc);
                                        st.status = Some((true, format!("Ranura {} (d0{}.bin) cargada.", s + 1, s)));
                                    }
                                    Err(e) => {
                                        st.doc = None;
                                        st.status = Some((false, e));
                                    }
                                }
                            }
                        }
                    });
                });
            });

        ui.add_space(8.0);

        let Some(doc) = &mut st.doc else {
            digivice_card().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "No hay partida guardada en esta ranura",
                            "No save data found in this slot",
                            "このスロットにセーブデータがありません",
                        ))
                        .color(Color32::from_rgb(255, 214, 110))
                        .strong()
                        .size(16.0),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "Guarda tu progreso dentro del juego (d00.bin, d01.bin o d02.bin) y pulsa ↻ o elige otra ranura arriba.",
                            "Save your progress in-game (d00.bin, d01.bin, or d02.bin) and press ↻ or choose another slot above.",
                            "ゲーム内でセーブ（d00.bin / d01.bin / d02.bin）した後、↻ を押すか上の別スロットを選んでください。",
                        ))
                        .color(Color32::from_rgb(175, 214, 242)),
                    );
                    ui.add_space(24.0);
                });
            });
            return;
        };

        // ================= PARTNER HERO SUMMARY CARD =================
        let sp_name = digimon_name(doc.fields.species_id);
        let sp_stage = digimon_stage(doc.fields.species_id);
        let (st_fg, st_bg, st_tag) = stage_colors(sp_stage);
        let used_bag = doc.fields.bag.iter().filter(|s| s.item_id != 0 && s.quantity != 0).count();

        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(10, 32, 70, 235))
            .stroke(Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 214, 82, 165)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&doc.fields.partner_name)
                            .color(Color32::WHITE)
                            .strong()
                            .size(15.5),
                    );
                    ui.label(RichText::new("·").color(Color32::from_rgb(90, 170, 220)));
                    ui.label(RichText::new(sp_name).color(Color32::from_rgb(255, 224, 102)).strong().size(15.0));
                    egui::Frame::NONE
                        .fill(st_bg)
                        .stroke(Stroke::new(1.0, st_fg))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(st_tag).color(st_fg).strong().size(10.0));
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} Bit", fmt_commas(doc.fields.bits)))
                                .color(Color32::from_rgb(255, 224, 102))
                                .strong()
                                .size(14.0),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Tamer: {}   |   Mochila: {}/{}   |   Zona: {}",
                                doc.fields.tamer_name, used_bag, BAG_SLOTS, doc.fields.map_code
                            ))
                            .color(Color32::from_rgb(162, 222, 250))
                            .size(11.5),
                        );
                    });
                });
            });

        ui.add_space(8.0);

        // ================= CYBER NAVIGATION TAB BAR =================
        ui.columns(3, |cols| {
            let tabs = [
                (0u8, tr(lang, "⚡  Digimon y Evolución", "⚡  Digimon & Evolution", "⚡  デジモン・進化"), Color32::from_rgb(96, 232, 255)),
                (1u8, tr(lang, "◈  Inventario (Mochila)", "◈  Inventory (Bag)", "◈  持ち物（アイテム）"), Color32::from_rgb(112, 248, 178)),
                (2u8, tr(lang, "★  Bits y Economía", "★  Bits & Currency", "★  Bit（所持金）"), Color32::from_rgb(255, 216, 86)),
            ];
            for (idx, (tid, lbl, acc)) in tabs.into_iter().enumerate() {
                let active = st.tab == tid;
                let (fill, border, txt) = if active {
                    (
                        Color32::from_rgb(20, 74, 142),
                        acc,
                        Color32::WHITE,
                    )
                } else {
                    (
                        Color32::from_rgb(10, 28, 58),
                        Color32::from_rgba_unmultiplied(64, 142, 202, 130),
                        Color32::from_rgb(165, 206, 235),
                    )
                };
                if cols[idx]
                    .add_sized(
                        [cols[idx].available_width(), 34.0],
                        egui::Button::new(RichText::new(lbl).color(txt).strong().size(13.0))
                            .fill(fill)
                            .stroke(Stroke::new(if active { 1.8 } else { 1.0 }, border))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    st.tab = tid;
                }
            }
        });

        ui.add_space(8.0);

        // ================= MAIN TAB CONTENT =================
        let body_h = (ui.available_height() - 68.0).max(240.0);
        match st.tab {
            // ---------------- TAB 0: DIGIMON & EVOLUTION (2-COLUMN CARDS) ----------------
            0 => {
                ui.columns(2, |cols| {
                    // LEFT CARD: SPECIES & STAGE PICKER
                    digivice_card().show(&mut cols[0], |ui| {
                        ui.set_min_height(body_h - 22.0);
                        ui.set_max_height(body_h - 22.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "ESPECIE Y ETAPA EVOLUTIVA",
                                "SPECIES & EVOLUTION STAGE",
                                "デジモン種族・進化段階",
                            ))
                            .color(Color32::from_rgb(112, 236, 255))
                            .strong()
                            .size(12.5),
                        );
                        ui.add_space(4.0);

                        // Iconic Mega quick favorites
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for &(id, lbl) in &[
                                (116u16, "★ Omegamon"),
                                (166, "★ Omegamon X"),
                                (103, "WarGreymon"),
                                (122, "MetalGarurumon"),
                                (121, "Gallantmon"),
                                (224, "Alphamon"),
                                (238, "Beelzemon X"),
                                (104, "Lilithmon"),
                                (228, "Imperialdramon PM"),
                            ] {
                                if cyber_chip(ui, lbl, doc.fields.species_id == id, Color32::from_rgb(255, 214, 78)).clicked() {
                                    doc.fields.species_id = id;
                                }
                            }
                        });

                        ui.add_space(6.0);
                        // Stage filter chips
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for stage in ["Todos", "Mega", "Definitivo", "Campeón", "Novato", "Bebé II", "Bebé I"] {
                                let (acc, _, _) = if stage == "Todos" {
                                    (Color32::from_rgb(112, 236, 255), Color32::TRANSPARENT, "")
                                } else {
                                    stage_colors(stage)
                                };
                                if cyber_chip(ui, stage_label(stage, lang), st.digi_stage == stage, acc).clicked() {
                                    st.digi_stage = stage.to_owned();
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.add_sized(
                            [ui.available_width(), 26.0],
                            egui::TextEdit::singleline(&mut st.digi_search)
                                .hint_text(tr(
                                    lang,
                                    "Buscar entre 210 Digimon (ej: Omegamon, Dukemon, Agumon)...",
                                    "Search 210 Digimon (e.g. Omegamon, Gallantmon, Agumon)...",
                                    "210体のデジモンを検索（例: Omegamon, Agumon）...",
                                )),
                        );

                        ui.add_space(6.0);
                        let q = st.digi_search.trim().to_lowercase();
                        let list_h = (ui.available_height() - 4.0).max(120.0);
                        egui::ScrollArea::vertical()
                            .id_salt("se_digi_cards")
                            .max_height(list_h)
                            .show(ui, |ui| {
                                let filtered: Vec<_> = DIGIMON_CATALOG
                                    .iter()
                                    .filter(|d| {
                                        (st.digi_stage == "Todos" || d.stage == st.digi_stage)
                                            && (q.is_empty() || d.name.to_lowercase().contains(&q))
                                    })
                                    .collect();
                                for pair in filtered.chunks(2) {
                                    ui.columns(2, |c| {
                                        for (ci, d) in pair.iter().enumerate() {
                                            let selected = doc.fields.species_id == d.id;
                                            let (sc, _, stag) = stage_colors(d.stage);
                                            let fill = if selected {
                                                Color32::from_rgb(26, 74, 132)
                                            } else {
                                                Color32::from_rgb(10, 26, 54)
                                            };
                                            let stroke = if selected {
                                                Stroke::new(1.6, Color32::from_rgb(255, 218, 86))
                                            } else {
                                                Stroke::new(1.0, Color32::from_rgba_unmultiplied(64, 144, 204, 110))
                                            };
                                            let btn_txt = format!("[{stag}] {}", d.name);
                                            if c[ci]
                                                .add_sized(
                                                    [c[ci].available_width(), 28.0],
                                                    egui::Button::new(
                                                        RichText::new(btn_txt)
                                                            .color(if selected { Color32::from_rgb(255, 232, 128) } else { sc })
                                                            .size(11.8)
                                                            .strong(),
                                                    )
                                                    .fill(fill)
                                                    .stroke(stroke)
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                doc.fields.species_id = d.id;
                                            }
                                        }
                                    });
                                    ui.add_space(3.0);
                                }
                            });
                    });

                    // RIGHT CARD: PROFILE & VISUAL STAT BARS
                    digivice_card().show(&mut cols[1], |ui| {
                        ui.set_min_height(body_h - 22.0);
                        ui.set_max_height(body_h - 22.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "PERFIL Y ESTADÍSTICAS DEL COMPAÑERO",
                                "PARTNER PROFILE & STATS",
                                "パートナー情報・ステータス",
                            ))
                            .color(Color32::from_rgb(112, 236, 255))
                            .strong()
                            .size(12.5),
                        );
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr(lang, "Nombre:", "Name:", "名前:")).color(Color32::from_rgb(180, 224, 250)).strong());
                            ui.add(egui::TextEdit::singleline(&mut doc.fields.partner_name).desired_width(130.0));
                            ui.add_space(8.0);
                            ui.label(RichText::new(tr(lang, "Vidas:", "Lives:", "ライフ:")).color(Color32::from_rgb(180, 224, 250)).strong());
                            for h in 1..=3u8 {
                                let filled = doc.fields.life >= h;
                                let col = if filled {
                                    Color32::from_rgb(255, 96, 138)
                                } else {
                                    Color32::from_rgb(76, 98, 126)
                                };
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("♥").color(col).size(15.0))
                                            .fill(Color32::TRANSPARENT)
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    doc.fields.life = h;
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if cyber_chip(ui, "★ Máximo (999 / 9999 HP)", false, Color32::from_rgb(255, 214, 78)).clicked() {
                                doc.fields.max_hp = 9999;
                                doc.fields.cur_hp = 9999;
                                doc.fields.max_mp = 9999;
                                doc.fields.cur_mp = 9999;
                                doc.fields.atk = 999;
                                doc.fields.def = 999;
                                doc.fields.spd = 999;
                                doc.fields.brn = 999;
                                doc.fields.life = 3;
                            }
                            if cyber_chip(ui, "⚡ Mega Equilibrado (550 / 5000)", false, Color32::from_rgb(98, 228, 255)).clicked() {
                                doc.fields.max_hp = 5000;
                                doc.fields.cur_hp = 5000;
                                doc.fields.max_mp = 5000;
                                doc.fields.cur_mp = 5000;
                                doc.fields.atk = 550;
                                doc.fields.def = 550;
                                doc.fields.spd = 550;
                                doc.fields.brn = 550;
                                doc.fields.life = 3;
                            }
                        });

                        ui.add_space(8.0);
                        if stat_bar_row(ui, "HP Máx", &mut doc.fields.max_hp, 100, 9999, Color32::from_rgb(82, 235, 148)) {
                            doc.fields.cur_hp = doc.fields.max_hp;
                        }
                        ui.add_space(4.0);
                        if stat_bar_row(ui, "MP Máx", &mut doc.fields.max_mp, 100, 9999, Color32::from_rgb(76, 212, 255)) {
                            doc.fields.cur_mp = doc.fields.max_mp;
                        }
                        ui.add_space(6.0);
                        stat_bar_row_u16(ui, "ATK", &mut doc.fields.atk, 1, 999, Color32::from_rgb(255, 152, 82));
                        ui.add_space(4.0);
                        stat_bar_row_u16(ui, "DEF", &mut doc.fields.def, 1, 999, Color32::from_rgb(92, 182, 255));
                        ui.add_space(4.0);
                        stat_bar_row_u16(ui, "VEL", &mut doc.fields.spd, 1, 999, Color32::from_rgb(108, 245, 206));
                        ui.add_space(4.0);
                        stat_bar_row_u16(ui, "INT", &mut doc.fields.brn, 1, 999, Color32::from_rgb(198, 142, 255));
                        ui.add_space(6.0);
                        stat_bar_row_u16(ui, "Peso (G)", &mut doc.fields.weight, 1, 99, Color32::from_rgb(255, 218, 102));
                    });
                });
            }

            // ---------------- TAB 1: INVENTORY (30 VISUAL BAG CARDS) ----------------
            1 => {
                digivice_card().show(ui, |ui| {
                    ui.set_min_height(body_h - 18.0);
                    ui.set_max_height(body_h - 18.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("MOCHILA DIGIVICE  ({used_bag} / {BAG_SLOTS} huecos)"))
                                .color(Color32::from_rgb(112, 248, 178))
                                .strong()
                                .size(12.5),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if cyber_chip(ui, "★ Pack Útil x99", false, Color32::from_rgb(255, 214, 78)).clicked() {
                                let pack: &[(u32, u32)] = &[
                                    (4, 99), (7, 99), (10, 99), (13, 99), (23, 20),
                                    (33, 20), (41, 99), (24, 20), (25, 20), (28, 20),
                                ];
                                for (i, &(iid, qty)) in pack.iter().enumerate() {
                                    if i < doc.fields.bag.len() {
                                        doc.fields.bag[i] = BagSlot { item_id: iid, quantity: qty };
                                    }
                                }
                                st.status = Some((true, "Pack útil aplicado en los huecos #01–#10 (pulsa Guardar).".to_owned()));
                            }
                            if cyber_chip(ui, "+ Añadir objeto", false, Color32::from_rgb(112, 248, 178)).clicked() {
                                let target = doc.fields.bag.iter().position(|s| s.item_id == 0).unwrap_or(0);
                                st.edit_bag_slot = Some(target);
                            }
                        });
                    });

                    ui.add_space(6.0);

                    // Item Picker drawer when a bag slot is selected
                    if let Some(slot_idx) = st.edit_bag_slot {
                        if slot_idx < doc.fields.bag.len() {
                            egui::Frame::NONE
                                .fill(Color32::from_rgb(12, 38, 78))
                                .stroke(Stroke::new(1.5, Color32::from_rgb(255, 214, 82)))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "EDITANDO HUECO #{:02}: {}",
                                                slot_idx + 1,
                                                item_name(doc.fields.bag[slot_idx].item_id)
                                            ))
                                            .color(Color32::from_rgb(255, 224, 102))
                                            .strong(),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if cyber_chip(ui, tr(lang, "Listo", "Done", "完了"), true, Color32::from_rgb(112, 248, 178)).clicked() {
                                                st.edit_bag_slot = None;
                                            }
                                            if cyber_chip(ui, tr(lang, "Vaciar", "Clear", "空にする"), false, Color32::from_rgb(255, 118, 132)).clicked() {
                                                doc.fields.bag[slot_idx] = BagSlot::default();
                                            }
                                            if cyber_chip(ui, "x99", false, Color32::from_rgb(255, 214, 78)).clicked() {
                                                doc.fields.bag[slot_idx].quantity = 99;
                                            }
                                            let mut qty = doc.fields.bag[slot_idx].quantity.clamp(1, 99);
                                            if ui.add(egui::DragValue::new(&mut qty).range(1..=99).prefix("×")).changed() {
                                                doc.fields.bag[slot_idx].quantity = qty;
                                            }
                                        });
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                        for cat in ["Todos", "Curación", "Plugins y Chips", "Comida", "Peces", "Digievolución", "Utilidad"] {
                                            let acc = if cat == "Todos" { Color32::from_rgb(112, 236, 255) } else { category_color(cat) };
                                            if cyber_chip(ui, cat_label(cat, lang), st.item_cat == cat, acc).clicked() {
                                                st.item_cat = cat.to_owned();
                                            }
                                        }
                                        ui.add(
                                            egui::TextEdit::singleline(&mut st.item_search)
                                                .hint_text(tr(lang, "Buscar entre 399 objetos...", "Search 399 items...", "399アイテムを検索..."))
                                                .desired_width(170.0),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    let iq = st.item_search.trim().to_lowercase();
                                    egui::ScrollArea::vertical()
                                        .id_salt("se_item_grid_picker")
                                        .max_height(120.0)
                                        .show(ui, |ui| {
                                            let items: Vec<_> = ITEM_CATALOG
                                                .iter()
                                                .filter(|it| {
                                                    (st.item_cat == "Todos" || it.category == st.item_cat)
                                                        && (iq.is_empty() || it.name.to_lowercase().contains(&iq))
                                                })
                                                .collect();
                                            for row in items.chunks(3) {
                                                ui.columns(3, |c| {
                                                    for (ci, it) in row.iter().enumerate() {
                                                        let sel = doc.fields.bag[slot_idx].item_id == it.id;
                                                        let cc = category_color(it.category);
                                                        if c[ci]
                                                            .add_sized(
                                                                [c[ci].available_width(), 24.0],
                                                                egui::Button::new(
                                                                    RichText::new(it.name)
                                                                        .color(if sel { Color32::WHITE } else { cc })
                                                                        .size(11.0),
                                                                )
                                                                .fill(if sel { Color32::from_rgb(28, 92, 162) } else { Color32::from_rgb(9, 24, 50) })
                                                                .stroke(Stroke::new(if sel { 1.4 } else { 0.8 }, if sel { Color32::from_rgb(255, 218, 86) } else { Color32::from_rgba_unmultiplied(64, 144, 200, 90) }))
                                                                .corner_radius(CornerRadius::same(5)),
                                                            )
                                                            .clicked()
                                                        {
                                                            doc.fields.bag[slot_idx].item_id = it.id;
                                                            if doc.fields.bag[slot_idx].quantity == 0 {
                                                                doc.fields.bag[slot_idx].quantity = 20;
                                                            }
                                                        }
                                                    }
                                                });
                                                ui.add_space(2.0);
                                            }
                                        });
                                });
                            ui.add_space(6.0);
                        }
                    }

                    // 2-Column Visual Bag Slot Cards
                    let bag_h = (ui.available_height() - 4.0).max(140.0);
                    egui::ScrollArea::vertical()
                        .id_salt("se_bag_cards")
                        .max_height(bag_h)
                        .show(ui, |ui| {
                            let count = BAG_SLOTS.min(doc.fields.bag.len());
                            for pair_start in (0..count).step_by(2) {
                                ui.columns(2, |c| {
                                    for offset in 0..2 {
                                        let i = pair_start + offset;
                                        if i >= count {
                                            break;
                                        }
                                        let slot = doc.fields.bag[i];
                                        let is_empty = slot.item_id == 0 || slot.quantity == 0;
                                        let is_editing = st.edit_bag_slot == Some(i);
                                        let (fill, stroke) = if is_editing {
                                            (Color32::from_rgb(22, 62, 118), Stroke::new(1.5, Color32::from_rgb(255, 218, 86)))
                                        } else if is_empty {
                                            (Color32::from_rgb(8, 20, 42), Stroke::new(1.0, Color32::from_rgba_unmultiplied(54, 108, 156, 85)))
                                        } else {
                                            (Color32::from_rgb(13, 36, 74), Stroke::new(1.1, Color32::from_rgba_unmultiplied(84, 202, 248, 155)))
                                        };
                                        egui::Frame::NONE
                                            .fill(fill)
                                            .stroke(stroke)
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(8, 5))
                                            .show(&mut c[offset], |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!("#{:02}", i + 1))
                                                            .monospace()
                                                            .strong()
                                                            .size(11.0)
                                                            .color(Color32::from_rgb(108, 224, 255)),
                                                    );
                                                    ui.label(
                                                        RichText::new(item_name(slot.item_id))
                                                            .color(if is_empty { Color32::from_rgb(112, 138, 168) } else { Color32::from_rgb(236, 248, 255) })
                                                            .strong()
                                                            .size(12.0),
                                                    );
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        if !is_empty {
                                                            if ui.small_button("×").on_hover_text("Vaciar hueco").clicked() {
                                                                doc.fields.bag[i] = BagSlot::default();
                                                            }
                                                        }
                                                        if ui.small_button(if is_empty { "+" } else { "Editar" }).clicked() {
                                                            st.edit_bag_slot = Some(i);
                                                        }
                                                        if !is_empty {
                                                            let mut q = slot.quantity;
                                                            if ui.add(egui::DragValue::new(&mut q).range(1..=99).prefix("×")).changed() {
                                                                doc.fields.bag[i].quantity = q;
                                                            }
                                                        }
                                                    });
                                                });
                                            });
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        });
                });
            }

            // ---------------- TAB 2: BITS & ECONOMY ----------------
            _ => {
                digivice_card().show(ui, |ui| {
                    ui.set_min_height(body_h - 18.0);
                    ui.set_max_height(body_h - 18.0);
                    ui.vertical_centered(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new("CARTERA DIGITAL — BITS")
                                .color(Color32::from_rgb(122, 234, 255))
                                .strong()
                                .size(13.0),
                        );
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(14, 34, 68))
                            .stroke(Stroke::new(1.8, Color32::from_rgb(255, 214, 82)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(28, 16))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{} Bit", fmt_commas(doc.fields.bits)))
                                        .monospace()
                                        .color(Color32::from_rgb(255, 226, 102))
                                        .strong()
                                        .size(30.0),
                                );
                            });

                        ui.add_space(14.0);
                        ui.add_sized(
                            [380.0, 26.0],
                            egui::Slider::new(&mut doc.fields.bits, 0..=MAX_BITS)
                                .logarithmic(true)
                                .suffix(" Bit"),
                        );

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 420.0).max(0.0) * 0.5);
                            if cyber_chip(ui, "+10,000 Bit", false, Color32::from_rgb(98, 228, 255)).clicked() {
                                doc.fields.bits = doc.fields.bits.saturating_add(10_000).min(MAX_BITS);
                            }
                            if cyber_chip(ui, "+100,000 Bit", false, Color32::from_rgb(98, 228, 255)).clicked() {
                                doc.fields.bits = doc.fields.bits.saturating_add(100_000).min(MAX_BITS);
                            }
                            if cyber_chip(ui, "999,999 Bit", false, Color32::from_rgb(255, 214, 78)).clicked() {
                                doc.fields.bits = 999_999;
                            }
                            if cyber_chip(ui, "★ Máximo (9,999,999)", false, Color32::from_rgb(255, 214, 78)).clicked() {
                                doc.fields.bits = MAX_BITS;
                            }
                        });

                        ui.add_space(18.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(12, 46, 44, 210))
                            .stroke(Stroke::new(1.0, Color32::from_rgb(96, 232, 186)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("★ Protección activa: al guardar por primera vez se crea un respaldo automático (.bin.bak) de tu partida original.")
                                        .color(Color32::from_rgb(168, 250, 220))
                                        .size(11.5),
                                );
                            });
                    });
                });
            }
        }

        ui.add_space(6.0);

        // ================= STICKY BOTTOM ACTION DOCK =================
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(10, 34, 74, 244))
            .stroke(Stroke::new(1.4, Color32::from_rgb(74, 206, 255)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some((ok, msg)) = &st.status {
                        let col = if *ok {
                            Color32::from_rgb(122, 252, 192)
                        } else {
                            Color32::from_rgb(255, 134, 134)
                        };
                        ui.label(RichText::new(msg).color(col).strong().size(12.0));
                    } else if !standalone {
                        ui.label(
                            RichText::new("Guarda y vuelve a cargar tu partida en el juego para aplicar los cambios.")
                                .color(Color32::from_rgb(162, 216, 245))
                                .size(11.5),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("Archivo activo: {}  (respaldo automático .bak)", doc.fields.slot_file))
                                .color(Color32::from_rgb(162, 216, 245))
                                .size(11.5),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        tr(lang, "★  GUARDAR EN", "★  SAVE TO", "★  保存:"),
                                        doc.fields.slot_file.to_uppercase()
                                    ))
                                    .color(Color32::WHITE)
                                    .strong()
                                    .size(13.0),
                                )
                                .fill(Color32::from_rgb(18, 158, 146))
                                .stroke(Stroke::new(1.6, Color32::from_rgb(148, 255, 242)))
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(190.0, 32.0)),
                            )
                            .clicked()
                        {
                            match doc.save() {
                                Ok(()) => {
                                    st.status = Some((
                                        true,
                                        format!("¡Guardado en {}! Carga esta ranura en el juego.", doc.fields.slot_file),
                                    ));
                                }
                                Err(e) => {
                                    st.status = Some((false, e));
                                }
                            }
                        }
                    });
                });
            });
    };

    if standalone {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(7, 19, 44))
                    .inner_margin(Margin::same(12)),
            )
            .show(parent_ui, draw_inner);
        return close_app;
    }

    let mut open = *open_flag;
    egui::Window::new(tr(
        lang,
        "◈ Save Editor — Project Re:Code (F7)",
        "◈ Save Editor — Project Re:Code (F7)",
        "◈ セーブエディタ — Project Re:Code (F7)",
    ))
        .id(egui::Id::new("recode_save_editor_window"))
        .open(&mut open)
        .resizable(true)
        .default_width(780.0)
        .default_height(560.0)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(7, 19, 44))
                .stroke(Stroke::new(1.8, Color32::from_rgb(84, 224, 255)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(10)),
        )
        .show(parent_ui.ctx(), draw_inner);
    *open_flag = open;
    false
}
