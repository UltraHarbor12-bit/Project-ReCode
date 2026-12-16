//! Cross-Platform Digivice Launcher UI for Project Re:Code (Linux, Steam Deck & Windows).
//! Invoked via `zakuro --launcher [--data <dir>]` — zero GTK/Qt/Python runtime dependencies.
//! Full trilingual support: Español (ES), English (EN), 日本語 (JA) + JP & EN ROMs.

use std::fs;
use std::path::{Path, PathBuf};

use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use zakuro_core::achievements::UiLang;
use zakuro_core::recode_mods::{
    find_aot_library, install_recode_package, scan_installed_mods, scan_roms, stage_enabled_mods,
    RecodeModInfo, RomEntry,
};

use crate::settings::{HudCropSetting, Language, Renderer, Screens, Settings, TopShape};

/// Persisted launcher-specific preferences (`<data_dir>/launcher_config.toml`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct LauncherConfig {
    selected_rom: Option<String>,
    extra_roms: Vec<String>,
    enabled_mods: Vec<String>,
    fullscreen: bool,
    discord_rpc: bool,
    ui_language: String,
}

/// Actions returned by the Launcher UI to the host `App`.
pub enum LauncherCommand {
    None,
    SaveSettings,
    OpenSaveEditor,
    OpenAchievements,
    LaunchGame {
        rom: PathBuf,
        recompiled: Option<PathBuf>,
        fullscreen: bool,
    },
}

pub struct LauncherState {
    initialized: bool,
    project_root: PathBuf,
    roms: Vec<RomEntry>,
    selected_rom: Option<PathBuf>,
    extra_roms: Vec<PathBuf>,
    mods: Vec<RecodeModInfo>,
    fullscreen: bool,
    discord_rpc: bool,
    aot_path: Option<PathBuf>,
    agumon_tex: Option<egui::TextureHandle>,
    agumon_tried: bool,
    status: Option<(bool, String)>,
}

impl Default for LauncherState {
    fn default() -> Self {
        Self {
            initialized: false,
            project_root: PathBuf::from("."),
            roms: Vec::new(),
            selected_rom: None,
            extra_roms: Vec::new(),
            mods: Vec::new(),
            fullscreen: false,
            discord_rpc: true,
            aot_path: None,
            agumon_tex: None,
            agumon_tried: false,
            status: None,
        }
    }
}

fn tr(lang: UiLang, es: &'static str, en: &'static str, ja: &'static str) -> &'static str {
    match lang {
        UiLang::Es => es,
        UiLang::En => en,
        UiLang::Ja => ja,
    }
}

fn locate_project_root() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("assets").is_dir() || cwd.join("mods").is_dir() || cwd.join("recompiled").is_dir() {
            return cwd;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent().map(Path::to_path_buf);
        for _ in 0..5 {
            if let Some(dir) = &cur {
                if dir.join("assets").is_dir() || dir.join("mods").is_dir() || dir.join("recompiled").is_dir() {
                    return dir.clone();
                }
                cur = dir.parent().map(Path::to_path_buf);
            } else {
                break;
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("launcher_config.toml")
}

fn read_discord_flag(data_dir: &Path) -> bool {
    let p = data_dir.join("discord_presence.toml");
    let Ok(txt) = fs::read_to_string(p) else {
        return true;
    };
    !txt.contains("enabled = false")
}

fn write_discord_flag(data_dir: &Path, enabled: bool) {
    let _ = fs::create_dir_all(data_dir);
    let body = format!(
        "# Project Re:Code — Discord Rich Presence\nenabled = {}\n",
        if enabled { "true" } else { "false" }
    );
    let _ = fs::write(data_dir.join("discord_presence.toml"), body);
}

impl LauncherState {
    fn mods_dir(&self) -> PathBuf {
        self.project_root.join("mods")
    }

    fn ensure_init(&mut self, data_dir: &Path, settings: &mut Settings) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        self.project_root = locate_project_root();

        if settings.layout == Screens::Stacked {
            settings.layout = Screens::MergedHud;
            settings.hud_crop = HudCropSetting::CustomPc;
            settings.top_shape = TopShape::Wide16x9;
            settings.resolution = settings.resolution.clamp(1, 4).max(2);
            settings.show_fps = true;
            settings.hud_minimap = true;
            settings.hud_pc_bar = true;
        }

        let cfg: LauncherConfig = fs::read_to_string(config_path(data_dir))
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();

        if !cfg.ui_language.is_empty() && (settings.ui_language.is_empty() || settings.ui_language == "auto") {
            settings.ui_language = cfg.ui_language.clone();
        }
        self.extra_roms = cfg.extra_roms.iter().map(PathBuf::from).collect();
        self.fullscreen = cfg.fullscreen;
        self.discord_rpc = read_discord_flag(data_dir);

        self.rescan(&cfg.enabled_mods, cfg.selected_rom.as_deref());
    }

    fn rescan(&mut self, enabled_ids: &[String], preferred_rom: Option<&str>) {
        self.roms = scan_roms(&self.project_root, &self.extra_roms);
        if let Some(pref) = preferred_rom {
            let p = PathBuf::from(pref);
            if p.is_file() {
                self.selected_rom = Some(p);
            }
        }
        if self.selected_rom.as_ref().is_none_or(|p| !p.is_file()) {
            self.selected_rom = self.roms.first().map(|r| r.path.clone());
        }
        let mods_dir = self.mods_dir();
        let _ = fs::create_dir_all(&mods_dir);
        self.mods = scan_installed_mods(&mods_dir, enabled_ids);
        self.refresh_aot();
    }

    fn selected_variant(&self) -> &str {
        self.selected_rom
            .as_ref()
            .and_then(|p| self.roms.iter().find(|r| &r.path == p))
            .map(|r| r.variant.as_str())
            .unwrap_or("en")
    }

    fn refresh_aot(&mut self) {
        let variant = self.selected_variant().to_owned();
        self.aot_path = find_aot_library(&self.project_root, &variant);
    }

    fn enabled_mod_ids(&self) -> Vec<String> {
        self.mods.iter().filter(|m| m.enabled).map(|m| m.id.clone()).collect()
    }

    fn save_config(&self, data_dir: &Path, settings: &Settings) {
        let _ = fs::create_dir_all(data_dir);
        let cfg = LauncherConfig {
            selected_rom: self.selected_rom.as_ref().map(|p| p.to_string_lossy().to_string()),
            extra_roms: self.extra_roms.iter().map(|p| p.to_string_lossy().to_string()).collect(),
            enabled_mods: self.enabled_mod_ids(),
            fullscreen: self.fullscreen,
            discord_rpc: self.discord_rpc,
            ui_language: settings.ui_language.clone(),
        };
        if let Ok(text) = toml::to_string_pretty(&cfg) {
            let _ = fs::write(config_path(data_dir), text);
        }
        write_discord_flag(data_dir, self.discord_rpc);
        settings.save();
    }

    fn ensure_icon(&mut self, ctx: &egui::Context) {
        if self.agumon_tried {
            return;
        }
        self.agumon_tried = true;
        let candidates = [
            self.project_root.join("assets").join("icons").join("agumon-icon.png"),
            self.project_root.join("assets").join("icons").join("agumon-icon-48.png"),
        ];
        for p in candidates {
            if let Ok(img) = image::open(&p) {
                let rgba = img.to_rgba8();
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                self.agumon_tex = Some(ctx.load_texture("launcher_agumon", color, egui::TextureOptions::NEAREST));
                break;
            }
        }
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

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(8, 20, 42, 232))
        .stroke(Stroke::new(1.0, Color32::from_rgb(38, 124, 196)))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(11))
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool, accent: Color32) -> bool {
    let (bg, fg, stroke) = if active {
        (Color32::from_rgb(16, 62, 108), accent, Stroke::new(1.5, accent))
    } else {
        (
            Color32::from_rgb(10, 26, 52),
            Color32::from_rgb(162, 198, 230),
            Stroke::new(1.0, Color32::from_rgb(36, 94, 152)),
        )
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).strong().color(fg))
            .fill(bg)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(0.0, 24.0)),
    )
    .clicked()
}

fn paint_fallback_emblem(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(7),
        Color32::from_rgb(10, 32, 62),
        Stroke::new(1.5, Color32::from_rgb(92, 224, 255)),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let r = size * 0.28;
    p.circle_stroke(c, r, Stroke::new(1.8, Color32::from_rgb(92, 224, 255)));
    p.circle_filled(c, r * 0.36, Color32::from_rgb(255, 212, 76));
}

/// Renders the full-window Digivice Launcher for Linux / Steam Deck / PC (ES / EN / JA).
pub fn show(
    ui: &mut egui::Ui,
    state: &mut LauncherState,
    settings: &mut Settings,
    data_dir: &Path,
) -> LauncherCommand {
    state.ensure_init(data_dir, settings);
    state.ensure_icon(ui.ctx());

    let lang = settings.resolved_ui_lang();
    let mut cmd = LauncherCommand::None;
    let total_rect = ui.ctx().content_rect();
    let mut style = (**ui.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = Color32::from_rgb(6, 15, 32);
    style.visuals.extreme_bg_color = Color32::from_rgb(4, 12, 26);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(11, 28, 56);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(18, 48, 88);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(24, 72, 124);
    ui.set_style(style);

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::from_rgb(6, 15, 32)).inner_margin(Margin::same(14)))
        .show(ui, |ui| {
            paint_cyber_grid(ui, total_rect);

            // ── Top Digivice Header ─────────────────────────────────────────────
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(10, 28, 58, 244))
                .stroke(Stroke::new(1.5, Color32::from_rgb(66, 198, 255)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(tex) = &state.agumon_tex {
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
                            ui.painter().rect(
                                rect,
                                CornerRadius::same(6),
                                Color32::from_rgb(8, 22, 44),
                                Stroke::new(1.5, Color32::from_rgb(92, 224, 255)),
                                egui::StrokeKind::Inside,
                            );
                            let inner = rect.shrink(3.0);
                            ui.painter().image(
                                tex.id(),
                                inner,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            paint_fallback_emblem(ui, 38.0);
                        }
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new("PROJECT RE:CODE  //  DIGIVICE LAUNCHER")
                                    .size(16.0)
                                    .strong()
                                    .color(Color32::from_rgb(232, 248, 255)),
                            );
                            let platform_tag = if cfg!(target_os = "linux") {
                                tr(
                                    lang,
                                    "Linux Nativo · Vulkan + Wayland/X11 + Steam Deck",
                                    "Native Linux · Vulkan + Wayland/X11 + Steam Deck",
                                    "Linuxネイティブ · Vulkan + Wayland/X11 + Steam Deck",
                                )
                            } else if cfg!(target_os = "macos") {
                                tr(lang, "macOS Nativo", "Native macOS", "macOSネイティブ")
                            } else {
                                tr(
                                    lang,
                                    "PC Nativo · Recompilación Estática AOT",
                                    "Native PC · Static AOT Recompilation",
                                    "PCネイティブ · 静的リコンパイル AOT",
                                )
                            };
                            ui.label(
                                RichText::new(format!("Digimon World Re:Digitize Decode  ·  {platform_tag}"))
                                    .size(11.0)
                                    .color(Color32::from_rgb(112, 206, 255)),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (aot_text, aot_fg, aot_bg) = if state.aot_path.is_some() {
                                (
                                    if cfg!(windows) {
                                        tr(lang, "★ AOT .DLL LISTO", "★ AOT .DLL READY", "★ AOT .DLL 準備完了")
                                    } else {
                                        tr(lang, "★ AOT .SO LISTO", "★ AOT .SO READY", "★ AOT .SO 準備完了")
                                    },
                                    Color32::from_rgb(104, 248, 178),
                                    Color32::from_rgb(12, 54, 40),
                                )
                            } else {
                                (
                                    tr(lang, "⚡ INTÉRPRETE", "⚡ INTERPRETER", "⚡ インタプリタ"),
                                    Color32::from_rgb(255, 208, 92),
                                    Color32::from_rgb(56, 38, 12),
                                )
                            };
                            egui::Frame::new()
                                .fill(aot_bg)
                                .stroke(Stroke::new(1.0, aot_fg))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(aot_text).size(10.5).strong().color(aot_fg));
                                });

                            ui.add_space(6.0);
                            // Quick Language Switcher: ES | EN | 日本語
                            let accent = Color32::from_rgb(255, 220, 96);
                            for (code, label, ul) in [
                                ("ja", "日本語", UiLang::Ja),
                                ("en", "EN", UiLang::En),
                                ("es", "ES", UiLang::Es),
                            ] {
                                if pill_button(ui, label, lang == ul, accent) {
                                    settings.ui_language = code.to_owned();
                                    state.save_config(data_dir, settings);
                                }
                            }
                        });
                    });
                });

            ui.add_space(10.0);

            // ── Main 2-Column Workspace (reserves 56 px for bottom dock) ────────
            let body_h = (ui.available_height() - 56.0).max(260.0);
            let top_card_h = (body_h * 0.52 - 5.0).max(130.0);
            let bot_card_h = (body_h - top_card_h - 10.0).max(120.0);

            ui.columns(2, |cols| {
                // ── LEFT COLUMN: ROMs + .recode Mods ────────────────────────────
                cols[0].vertical(|ui| {
                    // Card 1: ROM Selector
                    card_frame().show(ui, |ui| {
                        ui.set_min_height(top_card_h - 22.0);
                        ui.set_max_height(top_card_h - 22.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "◈ ROM / VERSIÓN DEL JUEGO (JP + EN)",
                                    "◈ ROM / GAME VERSION (JP + EN)",
                                    "◈ ROM / ゲームバージョン (JP + EN)",
                                ))
                                .size(12.0)
                                .strong()
                                .color(Color32::from_rgb(112, 214, 255)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("↻").size(12.0).strong())
                                            .fill(Color32::from_rgb(12, 34, 66))
                                            .stroke(Stroke::new(1.0, Color32::from_rgb(54, 146, 216)))
                                            .corner_radius(CornerRadius::same(4))
                                            .min_size(Vec2::new(26.0, 22.0)),
                                    )
                                    .on_hover_text(tr(lang, "Re-escanear ROMs", "Rescan ROMs", "ROMを再スキャン"))
                                    .clicked()
                                {
                                    let ids = state.enabled_mod_ids();
                                    let cur = state.selected_rom.as_ref().map(|p| p.to_string_lossy().to_string());
                                    state.rescan(&ids, cur.as_deref());
                                    let n = state.roms.len();
                                    state.status = Some((
                                        true,
                                        match lang {
                                            UiLang::Es => format!("{n} ROM(s) detectada(s)."),
                                            UiLang::En => format!("{n} ROM(s) detected."),
                                            UiLang::Ja => format!("{n} 件のROMを検出しました。"),
                                        },
                                    ));
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(tr(lang, "+ Añadir ROM", "+ Add ROM", "+ ROMを追加"))
                                                .size(11.0)
                                                .strong()
                                                .color(Color32::from_rgb(185, 236, 255)),
                                        )
                                        .fill(Color32::from_rgb(14, 48, 86))
                                        .stroke(Stroke::new(1.0, Color32::from_rgb(70, 186, 245)))
                                        .corner_radius(CornerRadius::same(4))
                                        .min_size(Vec2::new(0.0, 22.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(picked) = rfd::FileDialog::new()
                                        .set_title(tr(
                                            lang,
                                            "Seleccionar ROM (JP original o EN Operation Decoded)",
                                            "Select 3DS ROM (JP Original or EN Operation Decoded)",
                                            "3DS ROMを選択（日本版オリジナル または 英語版）",
                                        ))
                                        .add_filter("Nintendo 3DS ROM", &["3ds", "cxi", "cci", "cia"])
                                        .pick_file()
                                    {
                                        if !state.extra_roms.contains(&picked) {
                                            state.extra_roms.push(picked.clone());
                                        }
                                        let ids = state.enabled_mod_ids();
                                        let pref = picked.to_string_lossy().to_string();
                                        state.rescan(&ids, Some(&pref));
                                        let fname = picked.file_name().unwrap_or_default().to_string_lossy().to_string();
                                        state.status = Some((
                                            true,
                                            match lang {
                                                UiLang::Es => format!("ROM añadida: {fname}"),
                                                UiLang::En => format!("ROM added: {fname}"),
                                                UiLang::Ja => format!("ROMを追加しました: {fname}"),
                                            },
                                        ));
                                    }
                                }
                            });
                        });
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical()
                            .id_salt("launcher_roms_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if state.roms.is_empty() {
                                    ui.add_space(16.0);
                                    ui.label(
                                        RichText::new(tr(
                                            lang,
                                            "No se encontró ninguna ROM (.3ds / .cxi) en la carpeta del port ni en roms/.",
                                            "No .3ds / .cxi ROMs found in the port folder or roms/.",
                                            "ポートのフォルダまたは roms/ に .3ds / .cxi ROM が見つかりません。",
                                        ))
                                        .size(11.5)
                                        .color(Color32::from_rgb(255, 206, 118)),
                                    );
                                    ui.label(
                                        RichText::new(tr(
                                            lang,
                                            "Pulsa '+ Añadir ROM' o coloca tu ROM JP o EN junto al ejecutable.",
                                            "Click '+ Add ROM' or place your JP or EN ROM in roms/.",
                                            "「+ ROMを追加」を押すか、JP版／EN版ROMを roms/ に配置してください。",
                                        ))
                                        .size(11.0)
                                        .color(Color32::from_rgb(145, 182, 214)),
                                    );
                                } else {
                                    let mut newly_selected: Option<PathBuf> = None;
                                    for rom in &state.roms {
                                        let selected = state.selected_rom.as_ref() == Some(&rom.path);
                                        let (tag, tag_col) = match rom.variant.as_str() {
                                            "jp" => ("[JP]", Color32::from_rgb(255, 206, 92)),
                                            "en" => ("[EN]", Color32::from_rgb(92, 232, 255)),
                                            _ => ("[3DS]", Color32::from_rgb(168, 198, 224)),
                                        };
                                        let bg = if selected {
                                            Color32::from_rgb(16, 56, 98)
                                        } else {
                                            Color32::from_rgb(9, 24, 48)
                                        };
                                        let stroke = if selected {
                                            Stroke::new(1.5, Color32::from_rgb(96, 232, 255))
                                        } else {
                                            Stroke::new(1.0, Color32::from_rgb(30, 82, 134))
                                        };
                                        let resp = egui::Frame::new()
                                            .fill(bg)
                                            .stroke(stroke)
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new(tag).size(11.0).strong().color(tag_col));
                                                    ui.label(
                                                        RichText::new(&rom.file_name)
                                                            .size(11.5)
                                                            .strong()
                                                            .color(Color32::from_rgb(232, 246, 255)),
                                                    );
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(
                                                            RichText::new(format!("{} MB", rom.size_mb))
                                                                .size(10.5)
                                                                .color(Color32::from_rgb(138, 184, 220)),
                                                        );
                                                    });
                                                });
                                            })
                                            .response
                                            .interact(egui::Sense::click());
                                        if resp.clicked() {
                                            newly_selected = Some(rom.path.clone());
                                        }
                                        ui.add_space(4.0);
                                    }
                                    if let Some(sel) = newly_selected {
                                        state.selected_rom = Some(sel);
                                        state.refresh_aot();
                                    }
                                }
                            });
                    });

                    ui.add_space(10.0);

                    // Card 2: Exclusive `.recode` Mods Manager
                    card_frame().show(ui, |ui| {
                        ui.set_min_height(bot_card_h - 22.0);
                        ui.set_max_height(bot_card_h - 22.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "★ MODS EXCLUSIVOS (.recode)",
                                    "★ EXCLUSIVE MODS (.recode)",
                                    "★ 専用MOD (.recode)",
                                ))
                                .size(12.0)
                                .strong()
                                .color(Color32::from_rgb(112, 245, 198)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(tr(lang, "+ Instalar .recode", "+ Install .recode", "+ .recodeを追加"))
                                                .size(11.0)
                                                .strong()
                                                .color(Color32::from_rgb(172, 255, 224)),
                                        )
                                        .fill(Color32::from_rgb(12, 56, 54))
                                        .stroke(Stroke::new(1.0, Color32::from_rgb(64, 218, 178)))
                                        .corner_radius(CornerRadius::same(4))
                                        .min_size(Vec2::new(0.0, 22.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(pkg) = rfd::FileDialog::new()
                                        .set_title(tr(
                                            lang,
                                            "Instalar paquete de mod .recode",
                                            "Install Project Re:Code .recode mod",
                                            "Project Re:Code .recode MODをインストール",
                                        ))
                                        .add_filter("Project Re:Code Mod", &["recode", "zip"])
                                        .pick_file()
                                    {
                                        let mods_dir = state.mods_dir();
                                        match install_recode_package(&pkg, &mods_dir) {
                                            Ok(id) => {
                                                let mut ids = state.enabled_mod_ids();
                                                if !ids.contains(&id) {
                                                    ids.push(id.clone());
                                                }
                                                let cur = state.selected_rom.as_ref().map(|p| p.to_string_lossy().to_string());
                                                state.rescan(&ids, cur.as_deref());
                                                state.status = Some((
                                                    true,
                                                    match lang {
                                                        UiLang::Es => format!("Mod '{id}' instalado y activado."),
                                                        UiLang::En => format!("Mod '{id}' installed and enabled."),
                                                        UiLang::Ja => format!("MOD '{id}' をインストールして有効化しました。"),
                                                    },
                                                ));
                                            }
                                            Err(err) => {
                                                state.status = Some((false, format!("Error .recode: {err}")));
                                            }
                                        }
                                    }
                                }
                            });
                        });
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical()
                            .id_salt("launcher_mods_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if state.mods.is_empty() {
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new(tr(
                                            lang,
                                            "No hay mods instalados en mods/.",
                                            "No mods installed in mods/.",
                                            "mods/ にMODはインストールされていません。",
                                        ))
                                        .size(11.5)
                                        .color(Color32::from_rgb(154, 188, 218)),
                                    );
                                    ui.label(
                                        RichText::new(tr(
                                            lang,
                                            "Instala packs .recode (como la traducción al español) con '+ Instalar .recode'.",
                                            "Install .recode packs (such as translation mods) via '+ Install .recode'.",
                                            "「+ .recodeを追加」から翻訳MODなどの .recode パッケージを導入できます。",
                                        ))
                                        .size(11.0)
                                        .color(Color32::from_rgb(120, 162, 198)),
                                    );
                                } else {
                                    for m in &mut state.mods {
                                        egui::Frame::new()
                                            .fill(if m.enabled {
                                                Color32::from_rgb(12, 42, 62)
                                            } else {
                                                Color32::from_rgb(9, 22, 44)
                                            })
                                            .stroke(Stroke::new(
                                                1.0,
                                                if m.enabled {
                                                    Color32::from_rgb(76, 224, 186)
                                                } else {
                                                    Color32::from_rgb(32, 76, 122)
                                                },
                                            ))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::symmetric(8, 5))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.checkbox(&mut m.enabled, "");
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 0.0;
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(&m.name)
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(Color32::from_rgb(232, 246, 255)),
                                                            );
                                                            if !m.language.is_empty() {
                                                                ui.label(
                                                                    RichText::new(format!("[{}]", m.language.to_uppercase()))
                                                                        .size(10.0)
                                                                        .strong()
                                                                        .color(Color32::from_rgb(104, 248, 192)),
                                                                );
                                                            }
                                                            ui.label(
                                                                RichText::new(format!("v{}", m.version))
                                                                    .size(10.0)
                                                                    .color(Color32::from_rgb(132, 178, 214)),
                                                            );
                                                        });
                                                        if !m.description.is_empty() {
                                                            ui.label(
                                                                RichText::new(&m.description)
                                                                    .size(10.2)
                                                                    .color(Color32::from_rgb(148, 186, 218)),
                                                            );
                                                        }
                                                    });
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }
                                }
                            });
                    });
                });

                // ── RIGHT COLUMN: Graphics/HUD + System/Discord ─────────────────
                cols[1].vertical(|ui| {
                    // Card 3: 3D Graphics & 1-Screen HUD
                    card_frame().show(ui, |ui| {
                        ui.set_min_height(top_card_h - 22.0);
                        ui.set_max_height(top_card_h - 22.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "⚡ GRÁFICOS 3D Y HUD (1 PANTALLA)",
                                "⚡ 3D GRAPHICS & HUD (1 SCREEN)",
                                "⚡ 3Dグラフィック & HUD (1画面)",
                            ))
                            .size(12.0)
                            .strong()
                            .color(Color32::from_rgb(112, 214, 255)),
                        );
                        ui.add_space(6.0);

                        let cyan = Color32::from_rgb(96, 232, 255);
                        let gold = Color32::from_rgb(255, 214, 86);
                        let mint = Color32::from_rgb(108, 248, 186);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(lang, "Resolución 3D:", "3D Resolution:", "3D解像度:"))
                                    .size(11.5)
                                    .color(Color32::from_rgb(176, 210, 238)),
                            );
                            for (scale, label) in [(1, "1x (240p)"), (2, "2x (480p)"), (3, "3x (720p)"), (4, "4x (960p)")] {
                                if pill_button(ui, label, settings.resolution == scale, cyan) {
                                    settings.resolution = scale;
                                }
                            }
                        });
                        ui.add_space(5.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(lang, "Aspecto:", "Aspect:", "比率:"))
                                    .size(11.5)
                                    .color(Color32::from_rgb(176, 210, 238)),
                            );
                            for (shape, label) in [
                                (TopShape::Wide16x9, tr(lang, "16:9 Full", "16:9 Full", "16:9 フル")),
                                (TopShape::Console, tr(lang, "5:3 Original", "5:3 Original", "5:3 オリジナル")),
                                (TopShape::Wide21x9, tr(lang, "21:9 Ultra", "21:9 Ultra", "21:9 ウルトラ")),
                            ] {
                                if pill_button(ui, label, settings.top_shape == shape, gold) {
                                    settings.top_shape = shape;
                                }
                            }
                        });
                        ui.add_space(5.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(lang, "Modo HUD:", "HUD Mode:", "HUDモード:"))
                                    .size(11.5)
                                    .color(Color32::from_rgb(176, 210, 238)),
                            );
                            if pill_button(
                                ui,
                                tr(lang, "Custom PC", "PC Custom", "PCカスタム"),
                                settings.layout == Screens::MergedHud && settings.hud_crop == HudCropSetting::CustomPc,
                                mint,
                            ) {
                                settings.layout = Screens::MergedHud;
                                settings.hud_crop = HudCropSetting::CustomPc;
                            }
                            if pill_button(
                                ui,
                                tr(lang, "Smart 3DS", "Smart 3DS", "スマート3DS"),
                                settings.layout == Screens::MergedHud && settings.hud_crop == HudCropSetting::SmartFull,
                                mint,
                            ) {
                                settings.layout = Screens::MergedHud;
                                settings.hud_crop = HudCropSetting::SmartFull;
                            }
                            if pill_button(
                                ui,
                                tr(lang, "Clásico 2P", "Classic 2S", "2画面"),
                                settings.layout == Screens::Stacked,
                                mint,
                            ) {
                                settings.layout = Screens::Stacked;
                            }
                        });
                        ui.add_space(5.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(lang, "Render GPU:", "GPU Backend:", "描画API:"))
                                    .size(11.5)
                                    .color(Color32::from_rgb(176, 210, 238)),
                            );
                            if pill_button(
                                ui,
                                tr(lang, "Vulkan (Recomendado)", "Vulkan (Recommended)", "Vulkan (推奨)"),
                                settings.renderer == Renderer::Vulkan,
                                cyan,
                            ) {
                                settings.renderer = Renderer::Vulkan;
                                settings.hardware_rasterizer = true;
                            }
                            if pill_button(ui, "OpenGL", settings.renderer == Renderer::OpenGl, cyan) {
                                settings.renderer = Renderer::OpenGl;
                            }
                        });
                        ui.add_space(7.0);

                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(
                                &mut state.fullscreen,
                                RichText::new(tr(lang, "Pantalla completa", "Fullscreen", "フルスクリーン")).size(11.5),
                            );
                            ui.checkbox(
                                &mut settings.show_fps,
                                RichText::new(tr(lang, "Mostrar FPS", "Show FPS", "FPS表示")).size(11.5),
                            );
                            ui.checkbox(
                                &mut settings.hud_minimap,
                                RichText::new(tr(lang, "Mini-Radar", "Mini-Radar", "ミニレーダー")).size(11.5),
                            );
                            ui.checkbox(
                                &mut settings.hud_pc_bar,
                                RichText::new(tr(lang, "Dock Digivice", "Digivice Dock", "デジヴァイスドック")).size(11.5),
                            );
                        });
                    });

                    ui.add_space(10.0);

                    // Card 4: System, Discord RPC & Steam Deck / Linux Shortcuts
                    card_frame().show(ui, |ui| {
                        ui.set_min_height(bot_card_h - 22.0);
                        ui.set_max_height(bot_card_h - 22.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "◈ SISTEMA, DISCORD Y CONTROLES",
                                "◈ SYSTEM, DISCORD & SHORTCUTS",
                                "◈ システム・Discord・操作",
                            ))
                            .size(12.0)
                            .strong()
                            .color(Color32::from_rgb(112, 214, 255)),
                        );
                        ui.add_space(6.0);

                        ui.checkbox(
                            &mut state.discord_rpc,
                            RichText::new(tr(
                                lang,
                                "Activar Discord Rich Presence (zona y actividad en vivo)",
                                "Enable Discord Rich Presence (live zone & activity)",
                                "Discord Rich Presence を有効化（エリアと状態をリアルタイム表示）",
                            ))
                            .size(11.5),
                        );
                        ui.add_space(4.0);

                        let aot_desc = match &state.aot_path {
                            Some(p) => {
                                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                match lang {
                                    UiLang::Es => format!("AOT detectado: {name} (99.9% nativo JP y EN)"),
                                    UiLang::En => format!("AOT detected: {name} (99.9% native JP & EN)"),
                                    UiLang::Ja => format!("AOT検出済み: {name}（JP/EN両対応 99.9%ネイティブ）"),
                                }
                            }
                            None => tr(
                                lang,
                                "Sin librería AOT compilada (ejecuta ./linux/build_linux.sh para compilar 00040000000afc00.so)",
                                "No AOT library found (run ./linux/build_linux.sh to build 00040000000afc00.so)",
                                "AOTライブラリ未検出（./linux/build_linux.sh で 00040000000afc00.so をビルド）",
                            )
                            .to_owned(),
                        };
                        ui.label(
                            RichText::new(aot_desc)
                                .size(10.8)
                                .color(if state.aot_path.is_some() {
                                    Color32::from_rgb(116, 236, 184)
                                } else {
                                    Color32::from_rgb(255, 202, 110)
                                }),
                        );
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        let shortcuts = [
                            ("F4", tr(lang, "Gráficos y HUD", "Graphics & HUD", "グラフィック・HUD")),
                            ("F6", tr(lang, "Logros (anti-spoiler)", "Achievements", "実績 (ネタバレ防止)")),
                            ("F7", tr(lang, "Save Editor", "Save Editor", "セーブエディタ")),
                            ("F2 / R3", tr(lang, "Forzar 2da pantalla", "Toggle 2nd screen", "下画面を切替")),
                            ("F11", tr(lang, "Pantalla completa", "Fullscreen", "フルスクリーン")),
                            ("LT + D-Pad", tr(lang, "Dock Digivice", "Digivice Dock", "クイックドック")),
                        ];
                        egui::Grid::new("launcher_shortcuts_grid")
                            .num_columns(2)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for chunk in shortcuts.chunks(2) {
                                    for (k, desc) in chunk {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(*k)
                                                    .size(10.5)
                                                    .strong()
                                                    .color(Color32::from_rgb(96, 226, 255)),
                                            );
                                            ui.label(
                                                RichText::new(*desc)
                                                    .size(10.5)
                                                    .color(Color32::from_rgb(170, 202, 230)),
                                            );
                                        });
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                });
            });

            ui.add_space(10.0);

            // ── Bottom Action Dock ──────────────────────────────────────────────
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(10, 26, 54, 245))
                .stroke(Stroke::new(1.5, Color32::from_rgb(56, 174, 240)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some((ok, msg)) = &state.status {
                            ui.label(
                                RichText::new(msg)
                                    .size(11.5)
                                    .strong()
                                    .color(if *ok {
                                        Color32::from_rgb(108, 248, 184)
                                    } else {
                                        Color32::from_rgb(255, 134, 134)
                                    }),
                            );
                        } else {
                            let mod_cnt = state.mods.iter().filter(|m| m.enabled).count();
                            let summary = match lang {
                                UiLang::Es => format!("{} ROM(s)  ·  {} mod(s) activo(s)", state.roms.len(), mod_cnt),
                                UiLang::En => format!("{} ROM(s)  ·  {} active mod(s)", state.roms.len(), mod_cnt),
                                UiLang::Ja => format!("ROM: {} 件  ·  有効なMOD: {} 件", state.roms.len(), mod_cnt),
                            };
                            ui.label(RichText::new(summary).size(11.0).color(Color32::from_rgb(142, 188, 224)));
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let can_play = state.selected_rom.as_ref().is_some_and(|p| p.is_file());
                            let play_btn = egui::Button::new(
                                RichText::new(tr(lang, "» JUGAR", "» PLAY", "» プレイ"))
                                    .size(14.0)
                                    .strong()
                                    .color(Color32::from_rgb(6, 22, 34)),
                            )
                            .fill(if can_play {
                                Color32::from_rgb(84, 236, 198)
                            } else {
                                Color32::from_rgb(52, 74, 92)
                            })
                            .stroke(Stroke::new(1.5, Color32::from_rgb(164, 255, 232)))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(118.0, 32.0));

                            if ui.add_enabled(can_play, play_btn).clicked() {
                                if let Some(rom) = state.selected_rom.clone() {
                                    // Match 3DS system language to the chosen ROM variant
                                    settings.language = if state.selected_variant() == "jp" {
                                        Language::Japanese
                                    } else {
                                        Language::English
                                    };
                                    state.save_config(data_dir, settings);
                                    let enabled = state.enabled_mod_ids();
                                    let mods_dir = state.mods_dir();
                                    match stage_enabled_mods(&rom, &mods_dir, data_dir, &enabled) {
                                        Ok(msg) => {
                                            state.status = Some((true, msg));
                                            cmd = LauncherCommand::LaunchGame {
                                                rom,
                                                recompiled: state.aot_path.clone(),
                                                fullscreen: state.fullscreen,
                                            };
                                        }
                                        Err(err) => {
                                            state.status = Some((false, format!("Error: {err}")));
                                        }
                                    }
                                }
                            }

                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tr(lang, "Guardar", "Save", "保存"))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(206, 236, 255)),
                                    )
                                    .fill(Color32::from_rgb(16, 46, 84))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(72, 168, 236)))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(76.0, 32.0)),
                                )
                                .clicked()
                            {
                                state.save_config(data_dir, settings);
                                state.status = Some((
                                    true,
                                    tr(lang, "Ajustes guardados.", "Settings saved.", "設定を保存しました。").to_owned(),
                                ));
                                cmd = LauncherCommand::SaveSettings;
                            }

                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tr(lang, "★ Logros", "★ Achievements", "★ 実績"))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(255, 224, 112)),
                                    )
                                    .fill(Color32::from_rgb(44, 34, 14))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(228, 182, 68)))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(92.0, 32.0)),
                                )
                                .clicked()
                            {
                                cmd = LauncherCommand::OpenAchievements;
                            }

                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tr(lang, "◈ Save Editor", "◈ Save Editor", "◈ セーブ編集"))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(142, 236, 255)),
                                    )
                                    .fill(Color32::from_rgb(14, 42, 74))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(78, 198, 248)))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(108.0, 32.0)),
                                )
                                .clicked()
                            {
                                cmd = LauncherCommand::OpenSaveEditor;
                            }
                        });
                    });
                });
        });

    cmd
}
