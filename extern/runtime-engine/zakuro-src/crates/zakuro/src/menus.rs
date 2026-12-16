//! the library, the menu over a game and the settings, drawn w/ egui

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use egui::{Align, Color32, Layout, RichText, Vec2};
use winit::keyboard::KeyCode;
use zakuro_core::services::keyboard::Request;

use crate::library::{Game, Library, ICON_SIZE};
use crate::recompile::{Job, Stage, Wanted};
use crate::gamepad::button_name;
use crate::settings::{
    game_key, CameraSource, Filter, GameSettings, HudCornerSetting, HudCropSetting, Keys, Language, MicrophoneSource, Orientation, PadButtons, Renderer, Screens, Settings, Stereo3d, TopShape,
};

/// what the user asked for
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Play(PathBuf),
    /// recompile these games of the library, one after another
    Recompile(Vec<Wanted>),
    /// download a compiler, then recompile these games of the library w/ it
    DownloadCompiler(Vec<Wanted>),
    /// show the mods folder of the game w/ this program id
    Mods(u64),
    /// stop recompiling the game w/ this id, or waiting to
    CancelRecompile(u64),
    /// leave only the game recompiling now, none of those waiting
    CancelWaiting,
    ChooseFolder,
    ChooseBackground,
    /// pick the picture the cameras see
    ChooseCameraPicture,
    /// save the game's state to the chosen slot, or load it from there
    SaveState,
    LoadState,
    /// open a room and join it, join someone else's, or leave the one joined
    HostRoom,
    JoinRoom,
    LeaveRoom,
    /// take part in the Download Play offer at this place in the list, or leave the one taken part in
    DlpJoin(usize),
    DlpLeave,
    Rescan,
    Resume,
    Reset,
    Library,
    Fullscreen,
    /// copy what a report on the game needs
    CopyReport,
    Quit,
    /// the settings changed, to save and apply
    Settings,
    /// close the game's keyboard w/ this text and the button pressed
    Keyboard(String, usize),
    /// turn the running game's cheat at this index on or off
    Cheat(usize, bool),
    /// add a cheat, its name and its code, to the running game
    AddCheat(String, String),
    /// read the running game's cheats from their file again
    ReloadCheats,
    /// show the cheats folder (no judgment)
    CheatsFolder,
    /// inject a synthetic 3DS bottom-screen tap (x, y) from the Custom PC Action Bar
    QuickTouch(u16, u16),
    /// launch a ROM directly from the Cross-Platform Digivice Launcher (`--launcher`)
    LaunchFromLauncher {
        rom: PathBuf,
        recompiled: Option<PathBuf>,
        fullscreen: bool,
    },
}

#[derive(Default)]
pub struct Menus {
    /// the menu over a running game
    pub menu_open: bool,
    /// the cheats window, and the cheat being written in it
    pub cheats_open: bool,
    cheat_name: String,
    cheat_code: String,
    pub settings_open: bool,
    /// live PC graphics & 1-screen HUD panel (toggled with F4 without pausing the game)
    pub pc_graphics_open: bool,
    /// Project Re:Code Achievements ("Sistema de Logros") window (toggled with F6 or F4 button)
    pub achievements_open: bool,
    ach_toast_queue: std::collections::VecDeque<zakuro_core::achievements::AchievementToast>,
    ach_active_toast: Option<(zakuro_core::achievements::AchievementToast, std::time::Instant)>,
    /// Secret achievements explicitly revealed by the user in this session (anti-spoiler).
    ach_revealed: std::collections::HashSet<&'static str>,
    /// Secret achievement awaiting inline confirmation before revealing spoilers.
    ach_confirm_reveal: Option<&'static str>,
    /// Project Re:Code Save Editor (`F7` in-game or `--save-editor` standalone mode from launcher)
    pub save_editor_open: bool,
    pub save_editor_standalone: bool,
    save_editor_state: crate::save_editor_ui::SaveEditorState,
    /// Cross-platform Digivice Launcher (`--launcher` on Linux / Steam Deck / PC)
    pub launcher_open: bool,
    launcher_state: crate::launcher_ui::LauncherState,
    /// the game whose own settings are open, its id and its name
    pub game_settings: Option<(u64, String)>,
    /// the binding waiting for a key, by its place in Keys::all_mut
    pub rebinding: Option<usize>,
    /// the controller binding waiting for a button, by its place in PadButtons::all_mut
    pub rebinding_pad: Option<usize>,
    /// something to tell the user, till they close it
    pub message: Option<String>,
    /// something to tell the user for a moment, over the game, and since when
    pub toast: Option<(String, std::time::Instant)>,
    /// the slot states get saved to and loaded from, 1 to 9
    pub slot: u8,
    /// the multiplayer window, and the password typed in it
    pub multiplayer_open: bool,
    pub room_password: String,
    /// the icons of the games offered for Download Play
    dlp_icons: HashMap<u64, egui::TextureHandle>,
    /// a report on the game, to copy from the message it goes w/, and from no other
    pub report: Option<(String, String)>,
    /// what's being typed into the game's keyboard, and what it asked for
    typing: Option<(Request, String)>,
    /// virtual on-screen keyboard cursor & state for gamepad users
    osk_row: usize,
    osk_col: usize,
    osk_caps: bool,
    osk_last_nav: Option<std::time::Instant>,
    osk_pending_action: Option<Action>,
    /// the library's games to recompile once the player agrees to download a compiler for them
    pub compiler_offer: Option<Vec<Wanted>>,
    icons: HashMap<PathBuf, egui::TextureHandle>,
    background: Background,
    /// custom exploration-only Digivice HUD state & original extracted game textures
    pub hud_selected: usize,
    pub hud_pad_active: bool,
    hud_last_nav: Option<std::time::Instant>,
    hud_textures: Option<HudTextures>,
    hud_textures_tried: bool,
}

/// original textures extracted from Digimon World Re:Digitize Decode (GlobalKeepRes.res -> assets/hud/)
struct HudTextures {
    icons: [egui::TextureHandle; 5],
    icon_battle: Option<egui::TextureHandle>,
    icon_mail: Option<egui::TextureHandle>,
    icon_map: Option<egui::TextureHandle>,
    cyber_bar: egui::TextureHandle,
    accent_bar: egui::TextureHandle,
    slot_frame: egui::TextureHandle,
}

impl HudTextures {
    fn locate_dir() -> Option<PathBuf> {
        let direct = PathBuf::from("assets").join("hud");
        if direct.join("icon_digivice.png").is_file() {
            return Some(direct);
        }
        if let Ok(exe) = std::env::current_exe() {
            let mut cur = exe.parent().map(Path::to_path_buf);
            for _ in 0..6 {
                if let Some(dir) = &cur {
                    let cand = dir.join("assets").join("hud");
                    if cand.join("icon_digivice.png").is_file() {
                        return Some(cand);
                    }
                    cur = dir.parent().map(Path::to_path_buf);
                } else {
                    break;
                }
            }
        }
        None
    }

    fn load_png(ctx: &egui::Context, path: &Path, name: &str, options: egui::TextureOptions) -> Option<egui::TextureHandle> {
        let img = image::open(path).ok()?.to_rgba8();
        let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        Some(ctx.load_texture(name, color, options))
    }

    fn load(ctx: &egui::Context) -> Option<HudTextures> {
        let dir = Self::locate_dir()?;
        let icon_files = [
            "icon_digivice.png",
            "icon_items.png",
            "icon_praise.png",
            "icon_scold.png",
            "icon_sleep.png",
        ];
        let mut loaded = Vec::with_capacity(5);
        for file in icon_files {
            loaded.push(Self::load_png(ctx, &dir.join(file), file, egui::TextureOptions::NEAREST)?);
        }
        let icons: [egui::TextureHandle; 5] = loaded.try_into().ok()?;
        let icon_battle = Self::load_png(ctx, &dir.join("icon_battle.png"), "icon_battle", egui::TextureOptions::LINEAR);
        let icon_mail = Self::load_png(ctx, &dir.join("icon_mail.png"), "icon_mail", egui::TextureOptions::LINEAR);
        let icon_map = Self::load_png(ctx, &dir.join("icon_map.png"), "icon_map", egui::TextureOptions::LINEAR);
        let cyber_bar = Self::load_png(ctx, &dir.join("hud_cyber_bar.png"), "hud_cyber_bar", egui::TextureOptions::LINEAR)?;
        let accent_bar = Self::load_png(ctx, &dir.join("hud_accent_bar.png"), "hud_accent_bar", egui::TextureOptions::LINEAR)?;
        let slot_frame = Self::load_png(ctx, &dir.join("hud_slot_frame.png"), "hud_slot_frame", egui::TextureOptions::LINEAR)?;
        log::info!("loaded original Digimon HUD textures from {}", dir.display());
        Some(HudTextures { icons, icon_battle, icon_mail, icon_map, cyber_bar, accent_bar, slot_frame })
    }
}

/// the room the player is in, as the multiplayer window shows it
pub struct RoomView {
    pub name: String,
    /// each member's nickname and the game they play
    pub members: Vec<(String, String)>,
    /// the port of the room this program holds open, when it's its own
    pub port: Option<u16>,
    /// Download Play, while no game runs
    pub download_play: Option<DlpView>,
}

/// the Download Play offers in the room, and where the guest is
pub struct DlpView {
    pub offers: Vec<OfferView>,
    /// what the guest is doing, and how far along, while it takes part
    pub doing: Option<(String, Option<f32>)>,
}

pub struct OfferView {
    pub child: u64,
    pub title: String,
    pub host: String,
    /// RGBA, ICON_SIZE square
    pub icon: Option<Vec<u8>>,
    pub guests: u8,
    pub most: u8,
    /// why the player can't take part, when they can't
    pub blocked: Option<String>,
}

/// the picture behind the library, decoded away from the UI
#[derive(Default)]
struct Background {
    /// the file shown or being read
    path: Option<PathBuf>,
    texture: Option<egui::TextureHandle>,
    loading: Option<Receiver<Result<egui::ColorImage, String>>>,
}

/// the longest side a background gets kept at, bigger ones get scaled down
const BACKGROUND_SIDE: u32 = 2560;

impl Background {
    /// the texture for path, starting to read it when it changed, none till it's ready or when there's no picture
    fn get(&mut self, ctx: &egui::Context, path: Option<&Path>) -> Result<Option<&egui::TextureHandle>, String> {
        if self.path.as_deref() != path {
            self.path = path.map(Path::to_owned);
            self.texture = None;
            self.loading = path.map(|path| {
                let (send, receive) = channel();
                let path = path.to_owned();
                std::thread::spawn(move || {
                    let _ = send.send(decode(&path));
                });
                receive
            });
        }
        if let Some(receive) = &self.loading {
            match receive.try_recv() {
                Ok(image) => {
                    self.loading = None;
                    self.texture = Some(ctx.load_texture("library background", image?, egui::TextureOptions::LINEAR));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint(),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.loading = None,
            }
        }
        Ok(self.texture.as_ref())
    }
}

fn decode(path: &Path) -> Result<egui::ColorImage, String> {
    let image = image::open(path).map_err(|error| format!("could not open {}, {error}", path.display()))?;
    let image = if image.width().max(image.height()) > BACKGROUND_SIDE {
        image.resize(BACKGROUND_SIDE, BACKGROUND_SIDE, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

/// the part of a picture that fills an area w/o stretching it, cutting off what sticks out on either side
fn cover(area: Vec2, picture: [usize; 2]) -> egui::Rect {
    let (width, height) = (picture[0].max(1) as f32, picture[1].max(1) as f32);
    let area_ratio = area.x / area.y.max(1.0);
    let picture_ratio = width / height;
    if area_ratio > picture_ratio {
        // wider area, the picture's top and bottom are cut
        let shown = picture_ratio / area_ratio;
        egui::Rect::from_min_max(egui::pos2(0.0, (1.0 - shown) / 2.0), egui::pos2(1.0, (1.0 + shown) / 2.0))
    } else {
        let shown = area_ratio / picture_ratio;
        egui::Rect::from_min_max(egui::pos2((1.0 - shown) / 2.0, 0.0), egui::pos2((1.0 + shown) / 2.0, 1.0))
    }
}

impl Menus {
    /// is something open that stops the game while it is
    pub fn over_game(&self) -> bool {
        self.menu_open || self.settings_open || self.game_settings.is_some()
    }

    /// the library, filling the window, waiting are the games waiting for their turn to recompile
    pub fn library(&mut self, ui: &mut egui::Ui, library: &Library, settings: &Settings, jobs: &[Job], waiting: &[Wanted]) -> Vec<Action> {
        let mut actions = Vec::new();
        if library.changed {
            self.icons.clear();
        }
        egui::Panel::top("library bar").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("Zakuro");
                ui.separator();
                match &settings.games {
                    Some(folder) => ui.label(folder.display().to_string()),
                    None => ui.label(RichText::new("no games folder yet").weak()),
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Settings").clicked() {
                        self.settings_open = true;
                    }
                    if ui.button("Multiplayer").clicked() {
                        self.multiplayer_open = true;
                    }
                    if ui.add_enabled(settings.games.is_some(), egui::Button::new("Refresh")).clicked() {
                        actions.push(Action::Rescan);
                    }
                    if ui.button("Choose folder…").clicked() {
                        actions.push(Action::ChooseFolder);
                    }
                    let outdated = idle(library.games.iter().filter(|game| game.outdated).map(Game::wanted), jobs, waiting);
                    if !outdated.is_empty() {
                        let recompile = ui.button(format!("Recompile outdated ({})", outdated.len())).on_hover_text(
                            "These games were recompiled by an older version of Zakuro. Recompiling them again gives them its improvements. They go one at a time, around ten minutes each, and games can be played meanwhile.",
                        );
                        if recompile.clicked() {
                            actions.push(Action::Recompile(outdated));
                        }
                    }
                    if !waiting.is_empty() && ui.button(format!("Cancel the {} waiting", waiting.len())).on_hover_text("The game recompiling now carries on.").clicked() {
                        actions.push(Action::CancelWaiting);
                    }
                });
            });
            ui.add_space(6.0);
        });
        let background = match self.background.get(ui.ctx(), settings.background.as_deref()) {
            Ok(texture) => texture.map(|texture| (texture.id(), texture.size())),
            Err(error) => {
                self.message = Some(error);
                None
            }
        };
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some((texture, size)) = background {
                let area = ui.clip_rect();
                let alpha = (settings.background_opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
                ui.painter().image(texture, area, cover(area.size(), size), Color32::from_white_alpha(alpha));
            }
            if settings.games.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() / 3.0);
                    ui.label("Pick the folder your games are in to see them here.");
                    if ui.button("Choose folder…").clicked() {
                        actions.push(Action::ChooseFolder);
                    }
                });
                return;
            }
            if library.is_scanning() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Looking for games…");
                });
                return;
            }
            if library.games.is_empty() {
                ui.label("No .3ds, .cci, .cxi or .cia files in that folder.");
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for game in &library.games {
                    let job = jobs.iter().find(|job| job.program_id == game.program_id);
                    // over a picture, each game gets a backing to keep it readable
                    let mut frame = egui::Frame::group(ui.style());
                    if background.is_some() {
                        frame = frame.fill(ui.visuals().panel_fill.gamma_multiply(0.85));
                    }
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let icon = game.icon.as_ref().map(|pixels| {
                                self.icons.entry(game.path.clone()).or_insert_with(|| {
                                    let image = egui::ColorImage::from_rgba_unmultiplied([ICON_SIZE, ICON_SIZE], pixels);
                                    ui.ctx().load_texture(game.path.display().to_string(), image, egui::TextureOptions::LINEAR)
                                })
                            });
                            match icon {
                                Some(texture) => {
                                    ui.add(egui::Image::new(&*texture).fit_to_exact_size(Vec2::splat(ICON_SIZE as f32)));
                                }
                                None => {
                                    ui.allocate_space(Vec2::splat(ICON_SIZE as f32));
                                }
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&game.name).strong().size(16.0));
                                if !game.publisher.is_empty() {
                                    ui.label(&game.publisher);
                                }
                                if let Some(problem) = &game.problem {
                                    ui.label(RichText::new(problem).color(Color32::from_rgb(230, 160, 80)));
                                    return;
                                }
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("{:016X}", game.program_id)).weak().monospace());
                                    if game.outdated {
                                        ui.label(RichText::new("recompiled by an older version").color(Color32::from_rgb(220, 180, 100)));
                                    } else if game.recompiled {
                                        ui.label(RichText::new("recompiled").color(Color32::from_rgb(110, 200, 120)));
                                    }
                                    if game.modded {
                                        ui.label(RichText::new("mods").color(Color32::from_rgb(120, 170, 230)));
                                    }
                                    if settings.has_own(game.program_id) {
                                        ui.label(RichText::new("own settings").color(Color32::from_rgb(120, 170, 230)));
                                    }
                                    if let Some(update) = &game.update {
                                        let version = zakuro_fs::version_name(update.version);
                                        ui.label(RichText::new(format!("update {version}")).color(Color32::from_rgb(220, 180, 100)));
                                    }
                                    if !game.dlc.is_empty() {
                                        ui.label(RichText::new("DLC").color(Color32::from_rgb(220, 180, 100)));
                                    }
                                });
                            });
                            if game.problem.is_some() {
                                return;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(RichText::new("▶ Play").size(15.0)).clicked() {
                                    actions.push(Action::Play(game.path.clone()));
                                }
                                match job {
                                    Some(job) if !job.stage().finished() => {
                                        if ui.button("Cancel").clicked() {
                                            actions.push(Action::CancelRecompile(job.program_id));
                                        }
                                        progress(ui, job);
                                    }
                                    _ if waiting.iter().any(|wanted| wanted.program_id == game.program_id) => {
                                        if ui.button("Cancel").clicked() {
                                            actions.push(Action::CancelRecompile(game.program_id));
                                        }
                                        ui.label(RichText::new("waiting to recompile").weak());
                                    }
                                    _ => {
                                        let label = if game.recompiled { "Recompile again" } else { "Recompile" };
                                        if ui.button(label).on_hover_text("Turn the game's code into native code with 3dsrecomp, which makes it run faster. It takes around ten minutes and needs a C compiler, gcc or clang, or Zig, which Zakuro offers to download when the computer has neither.").clicked() {
                                            actions.push(Action::Recompile(vec![game.wanted()]));
                                        }
                                        if let Some(Stage::Failed(error)) = job.map(Job::stage) {
                                            ui.label(RichText::new(format!("failed, {error}")).color(Color32::LIGHT_RED));
                                        }
                                    }
                                }
                                if ui.button("Mods").on_hover_text("Open the game's mods folder. Files put in its romfs folder replace the game's, the way Luma3DS and Citra take mods, and a texture pack made for Citra or Azahar goes in its textures folder.").clicked() {
                                    actions.push(Action::Mods(game.program_id));
                                }
                                if ui.button("Settings").on_hover_text("What this game has of its own, over the general settings.").clicked() {
                                    self.game_settings = Some((game.program_id, game.name.clone()));
                                }
                            });
                        });
                    });
                }
            });
        });
        actions
    }

    /// what goes over a running game, the menu when it's open and the frame rate when asked for
    #[allow(clippy::too_many_arguments)]
    pub fn game(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        program_id: Option<u64>,
        fps: Option<f32>,
        recompiled: bool,
        fast: bool,
        jobs: &[Job],
        waiting: usize,
        saved: Option<&str>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let ctx = ui.ctx().clone();
        if let Some((text, since)) = &self.toast {
            if since.elapsed() < std::time::Duration::from_millis(2500) {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 8.0))
                    .interactable(false)
                    .show(&ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(text);
                        });
                    });
                ctx.request_repaint();
            } else {
                self.toast = None;
            }
        }
        if fast {
            egui::Area::new(egui::Id::new("fast forward"))
                .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-8.0, 8.0))
                .interactable(false)
                .show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(RichText::new("» fast forward").monospace());
                    });
                });
        }
        if let Some(fps) = fps {
            // clicks go thru to the screen under it
            egui::Area::new(egui::Id::new("fps")).fixed_pos(egui::pos2(8.0, 8.0)).interactable(false).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(format!("{fps:.0} fps")).monospace());
                });
            });
        }
        if !self.menu_open {
            return actions;
        }
        egui::Window::new("Paused")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(&ctx, |ui| {
                ui.label(RichText::new(name).strong());
                ui.label(RichText::new(if recompiled { "running its recompiled code" } else { "interpreted" }).weak());
                ui.add_space(6.0);
                let wide = |ui: &mut egui::Ui, text: &str| ui.add_sized([200.0, 28.0], egui::Button::new(text)).clicked();
                if wide(ui, "Resume") {
                    actions.push(Action::Resume);
                }
                if wide(ui, "Reset") {
                    actions.push(Action::Reset);
                }
                if wide(ui, "Fullscreen") {
                    actions.push(Action::Fullscreen);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.slot).range(1..=9).prefix("Slot "));
                    ui.label(RichText::new(saved.unwrap_or("empty")).weak());
                });
                ui.horizontal(|ui| {
                    if ui.add_sized([98.0, 28.0], egui::Button::new("Save state")).on_hover_text("F5 saves to this slot while playing.").clicked() {
                        actions.push(Action::SaveState);
                    }
                    if ui
                        .add_enabled(saved.is_some(), egui::Button::new("Load state").min_size(Vec2::new(98.0, 28.0)))
                        .on_hover_text("F8 loads this slot while playing.")
                        .clicked()
                    {
                        actions.push(Action::LoadState);
                    }
                });
                ui.add_space(4.0);
                if wide(ui, "PC Graphics & HUD (F4)") {
                    self.pc_graphics_open = true;
                    self.menu_open = false;
                }
                if wide(ui, "Settings") {
                    self.settings_open = true;
                }
                if let Some(program_id) = program_id.filter(|_| wide(ui, "Settings for this game")) {
                    self.game_settings = Some((program_id, name.to_owned()));
                }
                if wide(ui, "Cheats") {
                    self.cheats_open = true;
                }
                if wide(ui, "Multiplayer") {
                    self.multiplayer_open = true;
                }
                if ui
                    .add_sized([200.0, 28.0], egui::Button::new("Show the camera a picture"))
                    .on_hover_text("Pick a picture for the console's cameras to see, a QR code's say, in place of the computer's camera.")
                    .clicked()
                {
                    actions.push(Action::ChooseCameraPicture);
                }
                if wide(ui, "Copy info for a report") {
                    actions.push(Action::CopyReport);
                }
                if wide(ui, "Back to the library") {
                    actions.push(Action::Library);
                }
                if wide(ui, "Quit") {
                    actions.push(Action::Quit);
                }
                for job in jobs.iter().filter(|job| !job.stage().finished()) {
                    ui.separator();
                    ui.label(&job.name);
                    progress(ui, job);
                }
                if waiting > 0 {
                    ui.label(RichText::new(format!("{waiting} more waiting to recompile")).weak());
                }
            });
        actions
    }

    /// the cheats window over a game, when open, its cheats by name, if each is on, and their notes
    pub fn cheats(&mut self, ctx: &egui::Context, cheats: &[(String, bool, String, bool)]) -> Vec<Action> {
        let mut actions = Vec::new();
        let mut open = self.cheats_open;
        egui::Window::new("Cheats").open(&mut open).default_width(380.0).show(ctx, |ui| {
            let mut checkbox = |ui: &mut egui::Ui, index: usize, name: &str, enabled: bool, notes: &str| {
                let mut on = enabled;
                let mut response = ui.checkbox(&mut on, name);
                if !notes.is_empty() {
                    response = response.on_hover_text(notes);
                }
                if response.changed() {
                    actions.push(Action::Cheat(index, on));
                }
            };
            // Zakuro's own, tested on this build of the game
            if cheats.iter().any(|cheat| cheat.3) {
                ui.label(RichText::new("Enhancements").strong());
                for (index, (name, enabled, notes, _)) in cheats.iter().enumerate().filter(|(_, cheat)| cheat.3) {
                    checkbox(ui, index, name, *enabled, "");
                    // what it does to the game and who made it, in sight b4 it gets turned on
                    ui.indent(index, |ui| ui.label(RichText::new(notes).weak().small()));
                }
                ui.separator();
            }
            if !cheats.iter().any(|cheat| !cheat.3) {
                ui.label(RichText::new("No cheats yet. Add one below, or put the cheat file Citra or Azahar has for this game in the cheats folder.").weak());
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (index, (name, enabled, notes, _)) in cheats.iter().enumerate().filter(|(_, cheat)| !cheat.3) {
                    checkbox(ui, index, name, *enabled, notes);
                }
            });
            ui.separator();
            ui.label("Add a cheat");
            ui.add(egui::TextEdit::singleline(&mut self.cheat_name).hint_text("Name"));
            ui.add(egui::TextEdit::multiline(&mut self.cheat_code).hint_text("00000000 00000000").desired_rows(4).font(egui::TextStyle::Monospace));
            ui.horizontal(|ui| {
                if ui.button("Add").clicked() && !self.cheat_code.trim().is_empty() {
                    actions.push(Action::AddCheat(std::mem::take(&mut self.cheat_name), std::mem::take(&mut self.cheat_code)));
                }
                if ui.button("Reload").on_hover_text("Read the cheats again from their file, after changing it.").clicked() {
                    actions.push(Action::ReloadCheats);
                }
                if ui.button("Open the cheats folder").clicked() {
                    actions.push(Action::CheatsFolder);
                }
            });
        });
        self.cheats_open = open;
        actions
    }

    /// the multiplayer window, when open, the room the player's in, or joining one and opening one
    pub fn multiplayer(&mut self, ctx: &egui::Context, settings: &mut Settings, room: Option<&RoomView>) -> Vec<Action> {
        let mut actions = Vec::new();
        let before = settings.clone();
        let mut open = self.multiplayer_open;
        egui::Window::new("Multiplayer").open(&mut open).default_width(380.0).show(ctx, |ui| {
            ui.label(
                RichText::new("Local wireless play with others goes through a room, which one of you opens and the others join over the network.")
                    .weak(),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Nickname");
                ui.add(egui::TextEdit::singleline(&mut settings.nickname).char_limit(10).hint_text("Player"))
                    .on_hover_text("The name others see, and the console's own, which games show. It changes with the next game started.");
            });
            ui.separator();
            match room {
                Some(room) => {
                    ui.label(RichText::new(format!("In the room {}", room.name)).strong());
                    if let Some(port) = room.port {
                        ui.label(format!("Open on port {port}. Others join with this computer's address and that port. Over the internet the router has to let that port through."));
                    }
                    ui.add_space(4.0);
                    for (nickname, game) in &room.members {
                        match game.is_empty() {
                            true => ui.label(nickname),
                            false => ui.label(format!("{nickname}, playing {game}")),
                        };
                    }
                    ui.add_space(4.0);
                    let leave = if room.port.is_some() { "Close the room" } else { "Leave the room" };
                    if ui.button(leave).clicked() {
                        actions.push(Action::LeaveRoom);
                    }
                    if let Some(download_play) = &room.download_play {
                        ui.separator();
                        ui.label(RichText::new("Download Play").strong());
                        match &download_play.doing {
                            Some((doing, progress)) => {
                                ui.label(doing);
                                if let Some(progress) = progress {
                                    ui.add(egui::ProgressBar::new(*progress).show_percentage());
                                }
                                if ui.button("Leave").clicked() {
                                    actions.push(Action::DlpLeave);
                                }
                            }
                            None if download_play.offers.is_empty() => {
                                ui.label(RichText::new("No one in the room offers a game to download. A game offers one from its own Download Play menu.").weak());
                            }
                            None => {
                                for (index, offer) in download_play.offers.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if let Some(pixels) = &offer.icon {
                                            let texture = self.dlp_icons.entry(offer.child).or_insert_with(|| {
                                                let image = egui::ColorImage::from_rgba_unmultiplied([ICON_SIZE, ICON_SIZE], pixels);
                                                ui.ctx().load_texture(format!("download play {:016X}", offer.child), image, egui::TextureOptions::LINEAR)
                                            });
                                            ui.add(egui::Image::new(&*texture).fit_to_exact_size(Vec2::splat(32.0)));
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&offer.title).strong());
                                            ui.label(RichText::new(format!("from {}, {} of {} joined", offer.host, offer.guests, offer.most)).weak());
                                        });
                                        if ui.add_enabled(offer.blocked.is_none(), egui::Button::new("Join")).clicked() {
                                            actions.push(Action::DlpJoin(index));
                                        }
                                    });
                                    if let Some(why) = &offer.blocked {
                                        ui.label(RichText::new(why).weak());
                                    }
                                }
                            }
                        }
                    }
                }
                None => {
                    ui.label(RichText::new("Join a room").strong());
                    ui.horizontal(|ui| {
                        ui.label("Address");
                        ui.add(egui::TextEdit::singleline(&mut settings.room_address).hint_text("192.168.0.10:24873"));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Password");
                        ui.add(egui::TextEdit::singleline(&mut self.room_password).password(true).hint_text("none"));
                    });
                    if ui.add_enabled(!settings.room_address.trim().is_empty(), egui::Button::new("Join")).clicked() {
                        actions.push(Action::JoinRoom);
                    }
                    ui.separator();
                    ui.label(RichText::new("Open a room").strong());
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut settings.room_name).hint_text("Zakuro"));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Port");
                        ui.add(egui::DragValue::new(&mut settings.room_port).range(1024..=65535));
                    });
                    ui.label(RichText::new("The password above, when there is one, is the room's.").weak());
                    if ui.button("Open").clicked() {
                        actions.push(Action::HostRoom);
                    }
                }
            }
        });
        self.multiplayer_open = open;
        if *settings != before {
            actions.push(Action::Settings);
        }
        actions
    }

    /// moves the exploration HUD cursor horizontally across all 6 slots (Digivice, Items, Praise, Scold, Sleep, Map/Digitter)
    pub fn hud_move(&mut self, dx: i8) {
        if dx == 0 {
            return;
        }
        self.hud_selected = ((self.hud_selected as isize + dx as isize).rem_euclid(6)) as usize;
    }

    /// analog stick / held D-Pad navigation for the exploration HUD with smooth repeat cadence
    pub fn hud_move_stick(&mut self, dx: i8) {
        if dx == 0 {
            self.hud_last_nav = None;
            return;
        }
        let now = std::time::Instant::now();
        if self.hud_last_nav.is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(180)) {
            return;
        }
        self.hud_last_nav = Some(now);
        self.hud_move(dx);
    }

    /// 3DS bottom-screen touch coordinate (0..320, 0..240) for the currently highlighted HUD slot
    pub fn hud_selected_tap(&self) -> (u16, u16) {
        const TAPS: [(u16, u16); 6] = [(28, 46), (28, 88), (28, 130), (28, 172), (28, 214), (294, 22)];
        TAPS[self.hud_selected.min(5)]
    }

    /// Context-driven Original-Texture PC HUD suite for Digimon World Re:Digitize Decode:
    /// - Exploration: bottom-left Digivice Dock (5 original icons + gamepad LT/R-Stick) + sleek Area Map header
    /// - Combat: bottom-right framed BATTLE ORDERS chassis (symmetrical with HP/MP/SP on bottom-left)
    /// - Items: tightly-cropped ITEM LIST inventory chassis (zero blue 3DS margins)
    /// - Digivice: top-right DIGIVICE command chassis (clear of Agumon & LIFE hearts)
    /// - Empty/Dialogues/Cutscenes: 100% hidden!
    pub fn pc_quick_bar(
        &mut self,
        ctx: &egui::Context,
        settings: &Settings,
        mode: zakuro_gpu::BottomMode,
        panel_viewport: Option<zakuro_gpu::Viewport>,
    ) -> Vec<Action> {
        use zakuro_gpu::BottomMode;
        let mut actions = Vec::new();
        if !settings.hud_pc_bar
            || settings.layout != Screens::MergedHud
            || settings.hud_crop != HudCropSetting::CustomPc
            || self.menu_open
            || self.typing.is_some()
        {
            self.hud_pad_active = false;
            return actions;
        }

        if !self.hud_textures_tried {
            self.hud_textures_tried = true;
            self.hud_textures = HudTextures::load(ctx);
        }

        let is_explore = matches!(mode, BottomMode::Exploration | BottomMode::ExplorationDigitter);
        if !is_explore {
            self.hud_pad_active = false;
        }

        let uv_full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let ppp = ctx.pixels_per_point().max(0.5);

        // Helper: draws a pixel-exact non-interactive metallic Digivice chassis around a live GPU panel viewport
        let draw_panel_chassis = |ctx: &egui::Context,
                                  id: &str,
                                  vp: zakuro_gpu::Viewport,
                                  title: &str,
                                  badge: &str,
                                  footer: &str,
                                  accent: Color32,
                                  bar_tint: Color32,
                                  icon: Option<egui::TextureId>,
                                  show_footer: bool| {
            let panel_rect = egui::Rect::from_min_size(
                egui::pos2(vp.x / ppp, vp.y / ppp),
                Vec2::new(vp.width / ppp, vp.height / ppp),
            );
            let header_h = if show_footer { 22.0 } else { 17.0 };
            let footer_h = if show_footer { 16.0 } else { 0.0 };
            let outer = egui::Rect::from_min_max(
                egui::pos2(panel_rect.left() - 2.0, (panel_rect.top() - header_h).max(2.0)),
                egui::pos2(panel_rect.right() + 2.0, panel_rect.bottom() + footer_h + 2.0),
            );
            egui::Area::new(egui::Id::new(id))
                .fixed_pos(outer.min)
                .interactable(false)
                .show(ctx, |ui| {
                    let _ = ui.allocate_exact_size(outer.size(), egui::Sense::hover());
                    let painter = ui.painter();

                    // Sleek neon border hugging the live GPU panel
                    painter.rect_stroke(
                        panel_rect.expand(1.5),
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(2.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210)),
                        egui::StrokeKind::Outside,
                    );

                    // Top metallic cyber-circuit header (hud_cyber_bar.png)
                    let header_rect = egui::Rect::from_min_size(
                        egui::pos2(outer.left(), panel_rect.top() - header_h),
                        Vec2::new(outer.width(), header_h),
                    );
                    if let Some(tex) = &self.hud_textures {
                        painter.image(tex.cyber_bar.id(), header_rect, uv_full, bar_tint);
                    } else {
                        painter.rect_filled(header_rect, egui::CornerRadius::same(4), Color32::from_rgba_unmultiplied(12, 34, 62, 230));
                    }

                    let mut title_x = header_rect.left() + 22.0;
                    if let Some(icon_id) = icon {
                        let isz = header_h - 4.0;
                        let irect = egui::Rect::from_center_size(
                            egui::pos2(header_rect.left() + 14.0 + isz * 0.5, header_rect.center().y),
                            Vec2::splat(isz),
                        );
                        painter.image(icon_id, irect, uv_full, Color32::WHITE);
                        title_x = irect.right() + 5.0;
                    }

                    let title_font = egui::FontId::proportional(if show_footer { 11.5 } else { 10.0 });
                    let title_pos = egui::pos2(title_x, header_rect.center().y);
                    painter.text(
                        title_pos + Vec2::new(1.0, 1.0),
                        egui::Align2::LEFT_CENTER,
                        title,
                        title_font.clone(),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 235),
                    );
                    painter.text(title_pos, egui::Align2::LEFT_CENTER, title, title_font, Color32::from_rgb(240, 250, 255));

                    if !badge.is_empty() {
                        let badge_pos = egui::pos2(header_rect.right() - 24.0, header_rect.center().y);
                        let badge_font = egui::FontId::proportional(10.5);
                        painter.text(
                            badge_pos + Vec2::new(1.0, 1.0),
                            egui::Align2::RIGHT_CENTER,
                            badge,
                            badge_font.clone(),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 235),
                        );
                        painter.text(badge_pos, egui::Align2::RIGHT_CENTER, badge, badge_font, accent);
                    }

                    // Bottom cyber accent strip with crisp gamepad controls (hud_accent_bar.png)
                    if show_footer {
                        let footer_rect = egui::Rect::from_min_size(
                            egui::pos2(outer.left(), panel_rect.bottom() + 2.0),
                            Vec2::new(outer.width(), footer_h),
                        );
                        painter.rect_filled(footer_rect, egui::CornerRadius::same(3), Color32::from_rgba_unmultiplied(6, 13, 24, 210));
                        if let Some(tex) = &self.hud_textures {
                            painter.image(tex.accent_bar.id(), footer_rect, uv_full, Color32::from_rgba_unmultiplied(195, 228, 255, 195));
                        }
                        let fpos = footer_rect.center();
                        let ffont = egui::FontId::proportional(10.0);
                        painter.text(
                            fpos + Vec2::new(1.0, 1.0),
                            egui::Align2::CENTER_CENTER,
                            footer,
                            ffont.clone(),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 240),
                        );
                        painter.text(fpos, egui::Align2::CENTER_CENTER, footer, ffont, Color32::from_rgb(225, 244, 255));
                    }
                });
        };

        match mode {
            BottomMode::Empty | BottomMode::Other => return actions,
            BottomMode::Combat => {
                if let Some(vp) = panel_viewport {
                    let icon = self.hud_textures.as_ref().and_then(|t| t.icon_battle.as_ref()).map(|h| h.id());
                    draw_panel_chassis(
                        ctx,
                        "decode_combat_hud_frame",
                        vp,
                        "BATTLE ORDERS",
                        "[Y] SPECIAL",
                        "D-Pad: Orden  ·  [A]: Usar  ·  [Y]: SPECIAL  ·  [L/R]: Cámara",
                        Color32::from_rgb(255, 200, 85),
                        Color32::from_rgba_unmultiplied(255, 225, 185, 245),
                        icon,
                        true,
                    );
                }
                return actions;
            }
            BottomMode::Items => {
                if let Some(vp) = panel_viewport {
                    let icon = self.hud_textures.as_ref().map(|t| t.icons[1].id());
                    draw_panel_chassis(
                        ctx,
                        "decode_items_hud_frame",
                        vp,
                        "ITEM LIST",
                        "INVENTARIO",
                        "D-Pad: Elegir  ·  [A]: Usar  ·  [L/R]: Página  ·  [Y]: Ordenar  ·  [B]: Salir",
                        Color32::from_rgb(120, 245, 150),
                        Color32::from_rgba_unmultiplied(205, 255, 220, 245),
                        icon,
                        true,
                    );
                }
                return actions;
            }
            BottomMode::CenterMenu => {
                if let Some(vp) = panel_viewport {
                    let icon = self.hud_textures.as_ref().map(|t| t.icons[0].id());
                    draw_panel_chassis(
                        ctx,
                        "decode_center_hud_frame",
                        vp,
                        "DIGIVICE SYSTEM",
                        "MENÚ",
                        "D-Pad: Mover  ·  [A]: Seleccionar  ·  [B]: Volver",
                        Color32::from_rgb(110, 225, 255),
                        Color32::from_rgba_unmultiplied(220, 245, 255, 250),
                        icon,
                        true,
                    );
                }
                return actions;
            }
            BottomMode::Digivice => {
                if let Some(vp) = panel_viewport {
                    let icon = self.hud_textures.as_ref().map(|t| t.icons[0].id());
                    draw_panel_chassis(
                        ctx,
                        "decode_digivice_hud_frame",
                        vp,
                        "DIGIVICE",
                        "MENÚ",
                        "D-Pad: Mover  ·  [A]: Abrir  ·  [X]: Vista  ·  [B]: Volver",
                        Color32::from_rgb(110, 225, 255),
                        Color32::from_rgba_unmultiplied(220, 242, 255, 245),
                        icon,
                        true,
                    );
                }
                return actions;
            }
            BottomMode::Exploration => {
                // Sleek cyber header over the optional top-right Area Map mini-radar
                if settings.hud_minimap {
                    if let Some(vp) = panel_viewport {
                        let icon = self.hud_textures.as_ref().and_then(|t| t.icon_map.as_ref()).map(|h| h.id());
                        draw_panel_chassis(
                            ctx,
                            "decode_radar_hud_frame",
                            vp,
                            "AREA MAP",
                            "[6] Digitter",
                            "",
                            Color32::from_rgb(95, 215, 255),
                            Color32::from_rgba_unmultiplied(205, 235, 255, 225),
                            icon,
                            false,
                        );
                    }
                }
            }
            BottomMode::ExplorationDigitter => {
                if let Some(vp) = panel_viewport {
                    let icon = self.hud_textures.as_ref().and_then(|t| t.icon_mail.as_ref()).map(|h| h.id());
                    draw_panel_chassis(
                        ctx,
                        "decode_digitter_hud_frame",
                        vp,
                        "DIGITTER",
                        "[6 / LT+X] Mapa",
                        "Clic / Scroll: Leer  ·  [6 / LT+X]: Volver al Mapa",
                        Color32::from_rgb(120, 225, 255),
                        Color32::from_rgba_unmultiplied(210, 238, 255, 240),
                        icon,
                        true,
                    );
                }
            }
        }

        let in_digitter = mode == BottomMode::ExplorationDigitter;
        let items: [(&str, Color32, u16, u16); 6] = [
            ("DIGIVICE", Color32::from_rgb(130, 230, 255), 28, 46),
            ("ITEMS", Color32::from_rgb(120, 245, 145), 28, 88),
            ("PRAISE", Color32::from_rgb(255, 215, 110), 28, 130),
            ("SCOLD", Color32::from_rgb(255, 125, 170), 28, 172),
            ("SLEEP", Color32::from_rgb(125, 200, 255), 28, 214),
            (
                if in_digitter { "MAPA" } else { "DIGITTER" },
                Color32::from_rgb(145, 245, 220),
                294,
                22,
            ),
        ];

        let pad_active = self.hud_pad_active;
        let selected = self.hud_selected.min(5);

        egui::Area::new(egui::Id::new("decode_pc_quick_bar"))
            .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(14.0, -10.0))
            .show(ctx, |ui| {
                let slot_w = 54.0f32;
                let slot_h = 54.0f32;
                let gap = 5.0f32;
                let total_w = slot_w * 6.0 + gap * 5.0 + 12.0; // 361 px
                let header_h = 22.0f32;
                let footer_h = 16.0f32;
                let lift_pad = 5.0f32;
                let total_h = header_h + lift_pad + slot_h + 4.0 + footer_h;

                let (full_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), egui::Sense::hover());
                let painter = ui.painter();

                // Soft dark cyber backdrop behind the slots (subtle, sleek, never boxy)
                let dock_rect = egui::Rect::from_min_max(
                    egui::pos2(full_rect.left(), full_rect.top() + header_h - 3.0),
                    egui::pos2(full_rect.right(), full_rect.bottom()),
                );
                painter.rect_filled(
                    dock_rect,
                    egui::CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(6, 13, 24, if pad_active { 195 } else { 150 }),
                );
                let dock_border = if pad_active {
                    Color32::from_rgba_unmultiplied(90, 235, 255, 220)
                } else {
                    Color32::from_rgba_unmultiplied(60, 165, 235, 110)
                };
                painter.rect_stroke(
                    dock_rect,
                    egui::CornerRadius::same(6),
                    egui::Stroke::new(if pad_active { 1.5 } else { 1.0 }, dock_border),
                    egui::StrokeKind::Inside,
                );

                // 1) Official Digivice Cyber-Circuit Header Bar (hud_cyber_bar.png)
                let header_rect = egui::Rect::from_min_size(full_rect.min, Vec2::new(total_w, header_h));
                if let Some(tex) = &self.hud_textures {
                    let tint = if pad_active {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 255)
                    } else {
                        Color32::from_rgba_unmultiplied(220, 240, 255, 235)
                    };
                    painter.image(tex.cyber_bar.id(), header_rect, uv_full, tint);
                } else {
                    painter.rect_filled(header_rect, egui::CornerRadius::same(4), Color32::from_rgba_unmultiplied(15, 55, 95, 220));
                }

                let title = if pad_active { "DIGIVICE  [LT ACTIVO]" } else { "DIGIVICE" };
                let title_pos = egui::pos2(header_rect.left() + 26.0, header_rect.center().y);
                let title_font = egui::FontId::proportional(11.5);
                painter.text(
                    title_pos + Vec2::new(1.0, 1.0),
                    egui::Align2::LEFT_CENTER,
                    title,
                    title_font.clone(),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 220),
                );
                painter.text(
                    title_pos,
                    egui::Align2::LEFT_CENTER,
                    title,
                    title_font,
                    if pad_active { Color32::from_rgb(255, 235, 120) } else { Color32::from_rgb(235, 250, 255) },
                );

                // Active icon name on right end of header bar
                let (sel_name, sel_col, _, _) = items[selected];
                let sel_pos = egui::pos2(header_rect.right() - 28.0, header_rect.center().y);
                let sel_font = egui::FontId::proportional(11.0);
                painter.text(
                    sel_pos + Vec2::new(1.0, 1.0),
                    egui::Align2::RIGHT_CENTER,
                    sel_name,
                    sel_font.clone(),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 220),
                );
                painter.text(sel_pos, egui::Align2::RIGHT_CENTER, sel_name, sel_font, sel_col);

                // 2) Six Authentic Beveled Metallic Slots with REAL Extracted Game Icons
                let slots_y = full_rect.top() + header_h + lift_pad;
                let slots_x0 = full_rect.left() + 6.0;
                for (i, &(label, accent, tx, ty)) in items.iter().enumerate() {
                    let base_x = slots_x0 + i as f32 * (slot_w + gap);
                    let hit_rect = egui::Rect::from_min_size(egui::pos2(base_x, slots_y), Vec2::new(slot_w, slot_h));
                    let resp = ui.interact(hit_rect, egui::Id::new(("decode_hud_slot", i)), egui::Sense::click());
                    let hovered = resp.hovered();
                    if hovered {
                        self.hud_selected = i;
                    }
                    let active = i == selected || hovered;
                    let lift = if active { 3.0 } else { 0.0 };
                    let rect = hit_rect.translate(Vec2::new(0.0, -lift));

                    // Outer neon selection aura when highlighted by gamepad or hovered
                    if active {
                        let glow_col = if pad_active {
                            Color32::from_rgba_unmultiplied(255, 220, 85, 210)
                        } else {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 180)
                        };
                        painter.rect_stroke(
                            rect.expand(1.5),
                            egui::CornerRadius::same(6),
                            egui::Stroke::new(2.0, glow_col),
                            egui::StrokeKind::Outside,
                        );
                    }

                    // Official beveled metallic slot box texture (hud_slot_frame.png)
                    if let Some(tex) = &self.hud_textures {
                        let frame_tint = if active {
                            Color32::from_rgba_unmultiplied(245, 250, 255, 245)
                        } else {
                            Color32::from_rgba_unmultiplied(150, 185, 225, 205)
                        };
                        painter.image(tex.slot_frame.id(), rect, uv_full, frame_tint);

                        // Real extracted icon sprite centered in upper area of slot
                        let icon_sz = if active { 32.0 } else { 28.0 };
                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.center().x, rect.top() + 22.0),
                            Vec2::splat(icon_sz),
                        );
                        let icon_id = if i < 5 {
                            Some(tex.icons[i].id())
                        } else if in_digitter {
                            tex.icon_map.as_ref().map(|h| h.id())
                        } else {
                            tex.icon_mail.as_ref().map(|h| h.id())
                        };
                        if let Some(id) = icon_id {
                            painter.image(id, icon_rect, uv_full, Color32::WHITE);
                        }
                    } else {
                        painter.rect_filled(rect, egui::CornerRadius::same(5), Color32::from_rgba_unmultiplied(22, 34, 54, 215));
                    }

                    // Keycap digit badge (1..5) at top-left
                    let badge_rect = egui::Rect::from_min_size(rect.min + Vec2::new(3.0, 3.0), Vec2::new(13.0, 13.0));
                    painter.rect_filled(badge_rect, egui::CornerRadius::same(3), Color32::from_rgba_unmultiplied(5, 10, 20, 195));
                    painter.text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        egui::FontId::proportional(9.5),
                        if active { Color32::from_rgb(255, 235, 120) } else { Color32::from_rgb(185, 210, 235) },
                    );

                    // Crisp game-style micro label at bottom of slot
                    let lbl_pos = egui::pos2(rect.center().x, rect.bottom() - 8.5);
                    let lbl_font = egui::FontId::proportional(9.5);
                    painter.text(
                        lbl_pos + Vec2::new(1.0, 1.0),
                        egui::Align2::CENTER_CENTER,
                        label,
                        lbl_font.clone(),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 235),
                    );
                    painter.text(
                        lbl_pos,
                        egui::Align2::CENTER_CENTER,
                        label,
                        lbl_font,
                        if active { accent } else { Color32::from_rgb(225, 235, 245) },
                    );

                    if resp.clicked() {
                        actions.push(Action::QuickTouch(tx, ty));
                    }
                }

                // 3) Bottom Cyber Accent Strip with live Gamepad & Keyboard legend
                let footer_rect = egui::Rect::from_min_size(
                    egui::pos2(full_rect.left() + 4.0, full_rect.bottom() - footer_h),
                    Vec2::new(total_w - 8.0, footer_h),
                );
                if let Some(tex) = &self.hud_textures {
                    painter.image(tex.accent_bar.id(), footer_rect, uv_full, Color32::from_rgba_unmultiplied(180, 220, 255, 165));
                }
                let hint = if pad_active {
                    "◀▶/LB·RB: Mover  ·  [A]: Usar  ·  [X]: Mapa/Digitter"
                } else {
                    "LT+◀▶ / R-Stick: Elegir  ·  LT+A / 1-6: Usar  ·  LT+X: Mapa/Digitter"
                };
                let hint_pos = footer_rect.center();
                let hint_font = egui::FontId::proportional(10.0);
                painter.text(
                    hint_pos + Vec2::new(1.0, 1.0),
                    egui::Align2::CENTER_CENTER,
                    hint,
                    hint_font.clone(),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 235),
                );
                painter.text(
                    hint_pos,
                    egui::Align2::CENTER_CENTER,
                    hint,
                    hint_font,
                    if pad_active { Color32::from_rgb(255, 238, 140) } else { Color32::from_rgb(215, 240, 255) },
                );
            });
        actions
    }

    /// live PC Graphics & Single-Screen HUD overlay (opened with F4; applies changes immediately without restarting)
    pub fn pc_graphics(&mut self, ctx: &egui::Context, settings: &mut Settings, program_id: Option<u64>) -> Vec<Action> {
        let mut actions = Vec::new();
        if !self.pc_graphics_open {
            return actions;
        }
        let before = settings.clone();
        let mut open = self.pc_graphics_open;

        // Read effective values (per-game override if present, else global)
        let mut active = settings.for_game(program_id);
        let mut res = active.resolution.clamp(1, 4);
        let mut top_shape = active.top_shape;
        let mut filter = active.filter;
        let mut layout = active.layout;
        let mut interp = active.frame_interpolation;

        egui::Window::new("PC Graphics & 1-Screen HUD (F4)")
            .id(egui::Id::new("pc_graphics_hud"))
            .open(&mut open)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.heading("Gráficos 3D (En Vivo)");
                ui.horizontal(|ui| {
                    ui.label("Resolución:");
                    for (scale, label) in [(1u32, "1x (240p)"), (2, "2x (480p)"), (3, "3x (720p)"), (4, "4x (960p)")] {
                        if ui.selectable_label(res == scale, label).clicked() {
                            res = scale;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Aspecto:");
                    if ui.selectable_label(top_shape == TopShape::Console, "5:3 (3DS)").clicked() {
                        top_shape = TopShape::Console;
                    }
                    if ui.selectable_label(top_shape == TopShape::Wide16x9, "16:9 (Full)").clicked() {
                        top_shape = TopShape::Wide16x9;
                    }
                    if ui.selectable_label(top_shape == TopShape::Wide21x9, "21:9").clicked() {
                        top_shape = TopShape::Wide21x9;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Filtro:");
                    for f in Filter::ALL {
                        if ui.selectable_label(filter == f, f.name()).clicked() {
                            filter = f;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut interp, "Interpolación 60 FPS");
                    ui.checkbox(&mut settings.show_fps, "Mostrar FPS");
                    if ui.button("Fullscreen (F11)").clicked() {
                        actions.push(Action::Fullscreen);
                    }
                });

                ui.separator();
                ui.heading("Fusión 1 Pantalla (HUD Inteligente)");
                ui.horizontal(|ui| {
                    ui.label("Modo:");
                    if ui.selectable_label(layout == Screens::MergedHud, "HUD Fundido").clicked() {
                        layout = Screens::MergedHud;
                    }
                    if ui.selectable_label(layout == Screens::MergedFocus, "Menú (F2)").clicked() {
                        layout = Screens::MergedFocus;
                    }
                    if ui.selectable_label(layout == Screens::TopOnly, "Sin HUD (F3)").clicked() {
                        layout = Screens::TopOnly;
                    }
                });

                ui.add_enabled_ui(layout == Screens::MergedHud, |ui| {
                    egui::ComboBox::from_label("Elementos HUD")
                        .selected_text(settings.hud_crop.name())
                        .show_ui(ui, |ui| {
                            for crop in HudCropSetting::ALL {
                                ui.selectable_value(&mut settings.hud_crop, crop, crop.name());
                            }
                        });
                    egui::ComboBox::from_label("Esquina HUD")
                        .selected_text(settings.hud_corner.name())
                        .show_ui(ui, |ui| {
                            for corner in HudCornerSetting::ALL {
                                ui.selectable_value(&mut settings.hud_corner, corner, corner.name());
                            }
                        });
                    if settings.hud_corner == HudCornerSetting::Custom {
                        ui.add(
                            egui::Slider::new(&mut settings.hud_x, 0.0..=1.0)
                                .text("Posición X")
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                        );
                        ui.add(
                            egui::Slider::new(&mut settings.hud_y, 0.0..=1.0)
                                .text("Posición Y")
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                        );
                    }
                    ui.add(
                        egui::Slider::new(&mut settings.hud_scale, 0.18..=0.55)
                            .text("Tamaño HUD")
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    );
                    ui.add(
                        egui::Slider::new(&mut settings.hud_opacity, 0.20..=1.0)
                            .text("Opacidad HUD")
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    );
                    if settings.hud_crop == HudCropSetting::CustomPc {
                        ui.checkbox(&mut settings.hud_minimap, "Mostrar Mini-Radar compacto en exploración");
                        ui.checkbox(&mut settings.hud_pc_bar, "Mostrar Barra Rápida PC (Digivice / Items / Cuidados)");
                    }
                    ui.checkbox(
                        &mut settings.hud_hide_blue_bg,
                        "Auto-ocultar táctil vacía en diálogos (Sin manchas)",
                    );
                    if ui.button("Preset HUD Custom PC (4x + 16:9 + Limpio)").clicked() {
                        res = 4;
                        top_shape = TopShape::Wide16x9;
                        layout = Screens::MergedHud;
                        settings.hud_crop = HudCropSetting::CustomPc;
                        settings.hud_corner = HudCornerSetting::MiddleRight;
                        settings.hud_scale = 0.35;
                        settings.hud_opacity = 0.92;
                        settings.hud_minimap = true;
                        settings.hud_pc_bar = true;
                        settings.hud_hide_blue_bg = true;
                    }
                });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new("★ Logros (F6)").color(egui::Color32::from_rgb(255, 224, 102)).strong())
                        .clicked()
                    {
                        self.achievements_open = !self.achievements_open;
                    }
                    if ui
                        .button(RichText::new("◈ Save Editor (F7)").color(egui::Color32::from_rgb(120, 245, 220)).strong())
                        .clicked()
                    {
                        self.save_editor_open = !self.save_editor_open;
                    }
                    ui.label(
                        RichText::new("F2/R3: 2da Pantalla  |  F3/L3: HUD  |  F4: Panel  |  F6: Logros  |  F7: Save")
                            .weak()
                            .small(),
                    );
                });
            });

        // Apply live changes to both global settings and current game's per_game entry so nothing overrides them
        if res != active.resolution {
            settings.resolution = res;
            if let Some(id) = program_id {
                if let Some(own) = settings.per_game.get_mut(&game_key(id)) {
                    own.resolution = Some(res);
                }
            }
        }
        if top_shape != active.top_shape {
            settings.top_shape = top_shape;
            if let Some(id) = program_id {
                if let Some(own) = settings.per_game.get_mut(&game_key(id)) {
                    own.top_shape = Some(top_shape);
                }
            }
        }
        if filter != active.filter {
            settings.filter = filter;
            if let Some(id) = program_id {
                if let Some(own) = settings.per_game.get_mut(&game_key(id)) {
                    own.filter = Some(filter);
                }
            }
        }
        if layout != active.layout {
            settings.layout = layout;
            if let Some(id) = program_id {
                if let Some(own) = settings.per_game.get_mut(&game_key(id)) {
                    own.layout = Some(layout);
                }
            }
        }
        if interp != active.frame_interpolation {
            settings.frame_interpolation = interp;
            if let Some(id) = program_id {
                if let Some(own) = settings.per_game.get_mut(&game_key(id)) {
                    own.frame_interpolation = Some(interp);
                }
            }
        }
        let _ = &mut active;

        self.pc_graphics_open = open;
        if *settings != before {
            actions.push(Action::Settings);
        }
        actions
    }

    /// Queue a newly-unlocked achievement toast for display over the game screen.
    pub fn push_achievement_toast(&mut self, toast: zakuro_core::achievements::AchievementToast) {
        self.ach_toast_queue.push_back(toast);
    }

    /// Draws the authentic Digimon World Re:Digitize Decode Digivice-styled achievement toast
    /// at top-center (45°-beveled cyber-blue octagon, circuit grid, cyan-to-gold diagonal slash,
    /// double glowing border, golden hexagonal star badge, and smooth slide-down + fade animation).
    pub fn achievement_toast(&mut self, ctx: &egui::Context, lang: zakuro_core::achievements::UiLang) {
        use zakuro_core::achievements::UiLang;
        if self.ach_active_toast.is_none() {
            if let Some(next) = self.ach_toast_queue.pop_front() {
                self.ach_active_toast = Some((next, std::time::Instant::now()));
            }
        }
        let Some((toast, started)) = &self.ach_active_toast else {
            return;
        };
        let elapsed = started.elapsed().as_secs_f32();
        const DURATION: f32 = 4.6;
        if elapsed >= DURATION {
            self.ach_active_toast = None;
            return;
        }
        // Keep animating smoothly while the toast is sliding/fading
        ctx.request_repaint();

        let enter_t = (elapsed / 0.34).clamp(0.0, 1.0);
        let ease_out = 1.0 - (1.0 - enter_t).powi(3);
        let alpha = if elapsed < 0.28 {
            (elapsed / 0.28).clamp(0.0, 1.0)
        } else if elapsed > DURATION - 0.48 {
            ((DURATION - elapsed) / 0.48).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let y_pos = -42.0 + 58.0 * ease_out; // slides smoothly from -42px to +16px

        let col = |r: u8, g: u8, b: u8, a: f32| {
            egui::Color32::from_rgba_unmultiplied(r, g, b, (a * alpha * 255.0).round() as u8)
        };
        let beveled_oct = |r: egui::Rect, c: f32| -> Vec<egui::Pos2> {
            vec![
                egui::pos2(r.left() + c, r.top()),
                egui::pos2(r.right() - c, r.top()),
                egui::pos2(r.right(), r.top() + c),
                egui::pos2(r.right(), r.bottom() - c),
                egui::pos2(r.right() - c, r.bottom()),
                egui::pos2(r.left() + c, r.bottom()),
                egui::pos2(r.left(), r.bottom() - c),
                egui::pos2(r.left(), r.top() + c),
            ]
        };

        let cat_upper = match lang {
            UiLang::Es => toast.category_es.to_uppercase(),
            UiLang::En => toast.category_en.to_uppercase(),
            UiLang::Ja => toast.category_ja.clone(),
        };
        let title_txt = toast.title_lang(lang).to_owned();
        let desc_txt = toast.desc_lang(lang).to_owned();
        let pts_txt = format!("+{} PTS", toast.points);
        let unlocked_hdr = match lang {
            UiLang::Es => "DIGIVICE // LOGRO DESBLOQUEADO",
            UiLang::En => "DIGIVICE // ACHIEVEMENT UNLOCKED",
            UiLang::Ja => "DIGIVICE // 実績解除",
        };

        egui::Area::new(egui::Id::new("recode_achievement_toast"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, y_pos])
            .interactable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                // Reserve a clean custom-painted Digivice card whose width adapts to content
                let card_w = 468.0f32.min((ctx.content_rect().width() - 32.0).max(320.0));
                let card_h = 74.0f32;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::hover());
                let painter = ui.painter();

                // 1. Soft outer cyan holographic halo
                painter.add(egui::Shape::convex_polygon(
                    beveled_oct(rect.expand(3.0), 14.0),
                    col(36, 206, 255, 0.16),
                    egui::Stroke::NONE,
                ));

                // 2. Main 45°-beveled octagon body (deep Decode cyber-blue)
                let outer_poly = beveled_oct(rect, 12.0);
                painter.add(egui::Shape::convex_polygon(
                    outer_poly,
                    col(8, 28, 66, 0.96),
                    egui::Stroke::NONE,
                ));

                // Upper luminous cyber-panel sheen
                let top_band = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
                    egui::pos2(rect.right() - 2.0, rect.top() + card_h * 0.48),
                );
                painter.add(egui::Shape::convex_polygon(
                    beveled_oct(top_band, 10.0),
                    col(18, 62, 126, 0.52),
                    egui::Stroke::NONE,
                ));

                // 3. Subtle Digivice circuit grid clipped inside the card
                let inner_clip = rect.shrink(5.0);
                let grid_painter = painter.with_clip_rect(inner_clip);
                let grid_stroke = egui::Stroke::new(1.0, col(68, 214, 255, 0.11));
                let mut gx = inner_clip.left() + 14.0;
                while gx < inner_clip.right() {
                    grid_painter.line_segment(
                        [egui::pos2(gx, inner_clip.top()), egui::pos2(gx, inner_clip.bottom())],
                        grid_stroke,
                    );
                    gx += 18.0;
                }
                let mut gy = inner_clip.top() + 12.0;
                while gy < inner_clip.bottom() {
                    grid_painter.line_segment(
                        [egui::pos2(inner_clip.left(), gy), egui::pos2(inner_clip.right(), gy)],
                        grid_stroke,
                    );
                    gy += 18.0;
                }

                // 4. Decode-style left diagonal cyber-slash accent (cyan -> gold)
                let slash_poly = vec![
                    egui::pos2(rect.left() + 12.0, rect.top() + 2.0),
                    egui::pos2(rect.left() + 20.0, rect.top() + 2.0),
                    egui::pos2(rect.left() + 11.0, rect.bottom() - 2.0),
                    egui::pos2(rect.left() + 4.0, rect.bottom() - 2.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    slash_poly,
                    col(255, 212, 78, 0.88),
                    egui::Stroke::NONE,
                ));
                let slash2_poly = vec![
                    egui::pos2(rect.left() + 23.0, rect.top() + 2.0),
                    egui::pos2(rect.left() + 27.0, rect.top() + 2.0),
                    egui::pos2(rect.left() + 18.0, rect.bottom() - 2.0),
                    egui::pos2(rect.left() + 14.0, rect.bottom() - 2.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    slash2_poly,
                    col(74, 232, 255, 0.72),
                    egui::Stroke::NONE,
                ));

                // 5. Top glowing cyan energy bar
                painter.line_segment(
                    [
                        egui::pos2(rect.left() + 16.0, rect.top() + 1.5),
                        egui::pos2(rect.right() - 16.0, rect.top() + 1.5),
                    ],
                    egui::Stroke::new(2.2, col(125, 244, 255, 0.95)),
                );

                // 6. Double border: outer cyan + inner golden trim
                let outer_outline = beveled_oct(rect, 12.0);
                painter.add(egui::Shape::closed_line(
                    outer_outline,
                    egui::Stroke::new(1.8, col(86, 228, 255, 0.94)),
                ));
                let inner_outline = beveled_oct(rect.shrink(3.2), 9.5);
                painter.add(egui::Shape::closed_line(
                    inner_outline,
                    egui::Stroke::new(1.0, col(255, 212, 78, 0.78)),
                ));

                // 7. Left beveled golden star emblem
                let badge_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.left() + 48.0, rect.center().y),
                    egui::vec2(42.0, 42.0),
                );
                painter.add(egui::Shape::convex_polygon(
                    beveled_oct(badge_rect, 9.0),
                    col(36, 26, 8, 0.92),
                    egui::Stroke::NONE,
                ));
                painter.add(egui::Shape::closed_line(
                    beveled_oct(badge_rect, 9.0),
                    egui::Stroke::new(1.8, col(255, 214, 78, 0.96)),
                ));
                painter.text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "★",
                    egui::FontId::proportional(23.0),
                    col(255, 224, 96, 1.0),
                );

                // 8. Right beveled "+XX PTS" pill
                let pill_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.right() - 78.0, rect.center().y - 13.0),
                    egui::vec2(64.0, 26.0),
                );
                painter.add(egui::Shape::convex_polygon(
                    beveled_oct(pill_rect, 6.0),
                    col(255, 206, 64, 0.18),
                    egui::Stroke::NONE,
                ));
                painter.add(egui::Shape::closed_line(
                    beveled_oct(pill_rect, 6.0),
                    egui::Stroke::new(1.2, col(255, 216, 88, 0.92)),
                ));
                painter.text(
                    pill_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &pts_txt,
                    egui::FontId::monospace(11.5),
                    col(255, 232, 128, 1.0),
                );

                // 9. Text block: Digivice header, bold title, crisp description
                let text_left = rect.left() + 78.0;
                let text_max_w = (pill_rect.left() - text_left - 8.0).max(120.0);
                let text_clip = egui::Rect::from_min_max(
                    egui::pos2(text_left, rect.top() + 5.0),
                    egui::pos2(text_left + text_max_w, rect.bottom() - 5.0),
                );
                let tp = painter.with_clip_rect(text_clip);

                tp.text(
                    egui::pos2(text_left, rect.top() + 10.0),
                    egui::Align2::LEFT_TOP,
                    format!("{unlocked_hdr} · {cat_upper}"),
                    egui::FontId::monospace(9.8),
                    col(116, 240, 255, 0.98),
                );
                tp.text(
                    egui::pos2(text_left, rect.top() + 25.0),
                    egui::Align2::LEFT_TOP,
                    &title_txt,
                    egui::FontId::proportional(15.0),
                    col(255, 246, 214, 1.0),
                );
                tp.text(
                    egui::pos2(text_left, rect.top() + 45.0),
                    egui::Align2::LEFT_TOP,
                    &desc_txt,
                    egui::FontId::proportional(11.2),
                    col(194, 234, 255, 0.95),
                );
            });
    }

    /// Draws the Digivice-styled "Sistema de Logros — Project Re:Code (F6)" window
    /// with anti-spoiler `???` masking and click-to-reveal confirmation for secret achievements.
    pub fn achievements(
        &mut self,
        ctx: &egui::Context,
        save: &zakuro_core::achievements::AchievementSave,
        lang: zakuro_core::achievements::UiLang,
    ) {
        use zakuro_core::achievements::UiLang;
        if !self.achievements_open {
            return;
        }
        let mut open = self.achievements_open;
        let unlocked = save.unlocked_count();
        let total = zakuro_core::achievements::CATALOG.len();
        let earned_pts = save.earned_points();
        let total_pts = zakuro_core::achievements::total_possible_points();
        let frac = if total > 0 { unlocked as f32 / total as f32 } else { 0.0 };
        let pct = (frac * 100.0).round() as u32;

        let win_title = match lang {
            UiLang::Es => "★ Sistema de Logros — Project Re:Code (F6)",
            UiLang::En => "★ Achievements — Project Re:Code (F6)",
            UiLang::Ja => "★ 実績システム — Project Re:Code (F6)",
        };
        let unlocked_lbl = match lang {
            UiLang::Es => format!("{unlocked}/{total} Desbloqueados ({pct}%)"),
            UiLang::En => format!("{unlocked}/{total} Unlocked ({pct}%)"),
            UiLang::Ja => format!("{unlocked}/{total} 解除済み ({pct}%)"),
        };
        let stats_lbl = match lang {
            UiLang::Es => format!(
                "Especies: {}  |  Comidas: {}  |  Peces: {}  |  Gym: {}  |  Combates: {}  |  Zonas: {}",
                save.stats.species_raised,
                save.stats.foods_given,
                save.stats.fish_caught,
                save.stats.training_completed,
                save.stats.battles_completed,
                save.stats.visited_zones.len(),
            ),
            UiLang::En => format!(
                "Species: {}  |  Meals: {}  |  Fish: {}  |  Gym: {}  |  Battles: {}  |  Areas: {}",
                save.stats.species_raised,
                save.stats.foods_given,
                save.stats.fish_caught,
                save.stats.training_completed,
                save.stats.battles_completed,
                save.stats.visited_zones.len(),
            ),
            UiLang::Ja => format!(
                "育成種族: {}  |  食事: {}  |  釣り: {}  |  ジム: {}  |  バトル: {}  |  エリア: {}",
                save.stats.species_raised,
                save.stats.foods_given,
                save.stats.fish_caught,
                save.stats.training_completed,
                save.stats.battles_completed,
                save.stats.visited_zones.len(),
            ),
        };
        let secret_title = match lang {
            UiLang::Es => "???  (Logro Secreto)",
            UiLang::En => "???  (Secret Achievement)",
            UiLang::Ja => "???  （シークレット実績）",
        };
        let secret_desc = match lang {
            UiLang::Es => "Oculto para evitar spoilers. Haz clic para revelar este logro.",
            UiLang::En => "Hidden to avoid spoilers. Click to reveal this achievement.",
            UiLang::Ja => "ネタバレ防止のため非表示。クリックで内容を表示します。",
        };
        let confirm_q = match lang {
            UiLang::Es => "¿Revelar spoiler?",
            UiLang::En => "Reveal spoiler?",
            UiLang::Ja => "ネタバレを表示？",
        };
        let btn_yes = match lang {
            UiLang::Es => "Sí, revelar",
            UiLang::En => "Yes, reveal",
            UiLang::Ja => "表示する",
        };
        let btn_cancel = match lang {
            UiLang::Es => "Cancelar",
            UiLang::En => "Cancel",
            UiLang::Ja => "キャンセル",
        };
        let btn_reveal = match lang {
            UiLang::Es => "Revelar logro",
            UiLang::En => "Reveal achievement",
            UiLang::Ja => "実績を表示",
        };
        let revealed_tag = match lang {
            UiLang::Es => "REVELADO",
            UiLang::En => "REVEALED",
            UiLang::Ja => "表示済",
        };

        egui::Window::new(win_title)
            .id(egui::Id::new("recode_achievements_window"))
            .open(&mut open)
            .resizable(true)
            .default_width(500.0)
            .default_height(490.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&unlocked_lbl)
                            .color(egui::Color32::from_rgb(255, 224, 102))
                            .strong()
                            .size(15.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{earned_pts} / {total_pts} pts"))
                                .color(egui::Color32::from_rgb(125, 242, 255))
                                .strong(),
                        );
                    });
                });
                ui.add(egui::ProgressBar::new(frac).desired_height(10.0));
                ui.label(RichText::new(&stats_lbl).weak().small());
                ui.separator();

                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    for pass in 0..3 {
                        for def in zakuro_core::achievements::CATALOG {
                            let is_unlocked = save.unlocked.contains_key(def.id);
                            let bucket = if is_unlocked {
                                0
                            } else if !def.hidden {
                                1
                            } else {
                                2
                            };
                            if bucket != pass {
                                continue;
                            }
                            let is_revealed = self.ach_revealed.contains(def.id);
                            let masked = !is_unlocked && def.hidden && !is_revealed;
                            let awaiting_confirm = self.ach_confirm_reveal == Some(def.id);

                            let (fill, stroke, title_col, desc_col) = if is_unlocked {
                                (
                                    egui::Color32::from_rgb(14, 48, 96),
                                    egui::Color32::from_rgb(255, 212, 82),
                                    egui::Color32::from_rgb(240, 252, 255),
                                    egui::Color32::from_rgb(175, 232, 255),
                                )
                            } else if masked {
                                (
                                    egui::Color32::from_rgb(18, 16, 40),
                                    egui::Color32::from_rgb(112, 92, 178),
                                    egui::Color32::from_rgb(198, 182, 255),
                                    egui::Color32::from_rgb(142, 134, 186),
                                )
                            } else {
                                (
                                    egui::Color32::from_rgb(10, 20, 40),
                                    egui::Color32::from_rgb(45, 95, 138),
                                    egui::Color32::from_rgb(148, 175, 204),
                                    egui::Color32::from_rgb(112, 138, 165),
                                )
                            };

                            egui::Frame::NONE
                                .fill(fill)
                                .stroke(egui::Stroke::new(1.1, stroke))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (badge, badge_col) = if is_unlocked {
                                            ("★", egui::Color32::from_rgb(255, 218, 88))
                                        } else if masked {
                                            ("?", egui::Color32::from_rgb(192, 152, 255))
                                        } else {
                                            ("·", egui::Color32::from_rgb(100, 130, 160))
                                        };
                                        ui.label(RichText::new(badge).color(badge_col).strong().size(17.0));

                                        ui.vertical(|ui| {
                                            if masked {
                                                ui.label(RichText::new(secret_title).color(title_col).strong());
                                                ui.label(RichText::new(secret_desc).color(desc_col).small());
                                                ui.add_space(2.0);
                                                if awaiting_confirm {
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new(confirm_q)
                                                                .color(egui::Color32::from_rgb(255, 214, 102))
                                                                .small()
                                                                .strong(),
                                                        );
                                                        if ui.small_button(btn_yes).clicked() {
                                                            self.ach_revealed.insert(def.id);
                                                            self.ach_confirm_reveal = None;
                                                        }
                                                        if ui.small_button(btn_cancel).clicked() {
                                                            self.ach_confirm_reveal = None;
                                                        }
                                                    });
                                                } else if ui.small_button(btn_reveal).clicked() {
                                                    self.ach_confirm_reveal = Some(def.id);
                                                }
                                            } else {
                                                let title_str = if !is_unlocked && def.hidden && is_revealed {
                                                    format!("{}  [{revealed_tag}]", def.title_lang(lang))
                                                } else {
                                                    def.title_lang(lang).to_string()
                                                };
                                                ui.label(RichText::new(title_str).color(title_col).strong());
                                                ui.label(RichText::new(def.desc_lang(lang)).color(desc_col).small());
                                                ui.label(
                                                    RichText::new(def.category_lang(lang))
                                                        .color(if is_unlocked {
                                                            egui::Color32::from_rgb(112, 240, 196)
                                                        } else {
                                                            egui::Color32::from_rgb(92, 126, 158)
                                                        })
                                                        .small(),
                                                );
                                            }
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!("+{} pts", def.points))
                                                        .color(if is_unlocked {
                                                            egui::Color32::from_rgb(255, 224, 102)
                                                        } else if masked {
                                                            egui::Color32::from_rgb(176, 152, 232)
                                                        } else {
                                                            egui::Color32::from_rgb(105, 135, 165)
                                                        })
                                                        .strong()
                                                        .small(),
                                                );
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }
                });
            });
        self.achievements_open = open;
    }

    /// Draws the Digivice-styled Project Re:Code Save Editor (F7 in-game or `--save-editor`).
    pub fn save_editor(
        &mut self,
        parent_ui: &mut egui::Ui,
        data_dir: &std::path::Path,
        lang: zakuro_core::achievements::UiLang,
    ) -> bool {
        crate::save_editor_ui::render_save_editor(
            &mut self.save_editor_state,
            &mut self.save_editor_open,
            self.save_editor_standalone,
            parent_ui,
            data_dir,
            lang,
        )
    }

    /// Draws the Cross-Platform Digivice Launcher (`--launcher`) and translates commands to `Action`s.
    pub fn launcher(
        &mut self,
        parent_ui: &mut egui::Ui,
        settings: &mut Settings,
        data_dir: &std::path::Path,
    ) -> Vec<Action> {
        use crate::launcher_ui::LauncherCommand;
        let mut actions = Vec::new();
        match crate::launcher_ui::show(parent_ui, &mut self.launcher_state, settings, data_dir) {
            LauncherCommand::None => {}
            LauncherCommand::SaveSettings => actions.push(Action::Settings),
            LauncherCommand::OpenSaveEditor => self.save_editor_open = true,
            LauncherCommand::OpenAchievements => self.achievements_open = true,
            LauncherCommand::LaunchGame { rom, recompiled, fullscreen } => {
                actions.push(Action::LaunchFromLauncher { rom, recompiled, fullscreen });
            }
        }
        actions
    }

    /// the settings window, when open, own says the running game has settings of its own, which go over these
    pub fn settings(&mut self, ctx: &egui::Context, settings: &mut Settings, own: bool) -> Vec<Action> {
        let mut actions = Vec::new();
        let before = settings.clone();
        let mut open = self.settings_open;
        // taller than a screen has room for, so it scrolls, and it can be dragged to any size that fits
        let room = ctx.content_rect().height() - 16.0;
        egui::Window::new("Settings")
            .id(egui::Id::new("settings"))
            .open(&mut open)
            .vscroll(true)
            .default_size([460.0, room])
            .max_height(room)
            .show(ctx, |ui| {
                if own {
                    ui.label(RichText::new("This game has settings of its own, which go over these. They are in Settings for this game, in the menu.").weak());
                }
                ui.heading("Games");
                ui.horizontal(|ui| {
                    match &settings.games {
                        Some(folder) => ui.label(folder.display().to_string()),
                        None => ui.label(RichText::new("none").weak()),
                    };
                    if ui.button("Choose…").clicked() {
                        actions.push(Action::ChooseFolder);
                    }
                });

                ui.separator();
                ui.heading("Graphics");
                egui::ComboBox::from_label("Presented with")
                    .selected_text(match settings.renderer {
                        Renderer::Vulkan => "Vulkan",
                        Renderer::OpenGl => "OpenGL",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut settings.renderer, Renderer::Vulkan, "Vulkan");
                        ui.selectable_value(&mut settings.renderer, Renderer::OpenGl, "OpenGL");
                    });
                rasterizer(ui, &mut settings.hardware_rasterizer);
                ui.add_enabled_ui(settings.hardware_rasterizer, |ui| {
                    resolution(ui, &mut settings.resolution);
                    texture_packs(ui, &mut settings.texture_packs);
                });
                let interpolates = settings.hardware_rasterizer && settings.renderer == Renderer::Vulkan;
                ui.add_enabled_ui(interpolates, |ui| interpolation(ui, &mut settings.frame_interpolation));
                window_scale(ui, &mut settings.scale);
                screens(ui, &mut settings.layout);
                rotation(ui, &mut settings.orientation);
                filter(ui, &mut settings.filter);
                integer_scale(ui, &mut settings.integer_scale);
                top_shape(ui, &mut settings.top_shape);
                stereo_3d(ui, &mut settings.stereo);
                let stereo = settings.stereo != Stereo3d::Off;
                ui.add_enabled_ui(stereo, |ui| depth_3d(ui, &mut settings.depth_3d));
                // on whatever the 3D is here, a game can have its own
                ui.checkbox(&mut settings.swap_eyes, "Swap eyes")
                    .on_hover_text("Each eye gets the other's picture, for viewing cross-eyed, glasses worn the other way round, or a monitor whose rows start with the other eye.");
                ui.label(
                    RichText::new("F9 switches them while playing, F10 between the top and the bottom screen alone.").weak(),
                );
                ui.label(RichText::new("The presenter changes the next time Zakuro starts, the 3D with the next game.").weak());

                ui.separator();
                ui.heading("Emulation");
                language(ui, &mut settings.language);
                egui::ComboBox::from_label("Cameras").selected_text(settings.camera.name()).show_ui(ui, |ui| {
                    for source in CameraSource::ALL {
                        ui.selectable_value(&mut settings.camera, source, source.name());
                    }
                })
                .response
                .on_hover_text("What the console's cameras see. The computer's camera turns on only while a game takes pictures.");
                if settings.camera == CameraSource::Picture {
                    ui.horizontal(|ui| {
                        ui.label("Picture");
                        match &settings.camera_picture {
                            Some(path) => ui.label(path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()),
                            None => ui.label(RichText::new("none").weak()),
                        };
                        if ui.button("Choose…").clicked() {
                            actions.push(Action::ChooseCameraPicture);
                        }
                    });
                }
                egui::ComboBox::from_label("Microphone").selected_text(settings.microphone.name()).show_ui(ui, |ui| {
                    for source in MicrophoneSource::ALL {
                        ui.selectable_value(&mut settings.microphone, source, source.name());
                    }
                })
                .response
                .on_hover_text("What the console's microphone hears. The computer's microphone is open only while a game listens, which some do all the time, Super Mario 3D Land among them. Holding M blows into it either way, for games that ask you to.");
                code(ui, &mut settings.recompiled);
                ui.label(RichText::new("It changes with the next game started, or Reset.").weak());

                ui.separator();
                ui.heading("Sound");
                ui.add(egui::Slider::new(&mut settings.volume, 0.0..=1.0).text("Volume").show_value(false));
                ui.checkbox(&mut settings.mute, "Mute");

                ui.separator();
                ui.heading("Interface");
                ui.checkbox(&mut settings.show_fps, "Show the frame rate");
                ui.horizontal(|ui| {
                    ui.label("Library background");
                    match &settings.background {
                        Some(path) => ui.label(path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()),
                        None => ui.label(RichText::new("none").weak()),
                    };
                    if ui.button("Choose…").clicked() {
                        actions.push(Action::ChooseBackground);
                    }
                    if settings.background.is_some() && ui.button("Remove").clicked() {
                        settings.background = None;
                    }
                });
                ui.add_enabled(
                    settings.background.is_some(),
                    egui::Slider::new(&mut settings.background_opacity, 0.0..=1.0)
                        .text("Opacity")
                        .custom_formatter(|value, _| format!("{:.0}%", value * 100.0)),
                );


                ui.separator();
                ui.heading("Controls");
                egui::Grid::new("controls").num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
                    for (i, (name, key)) in settings.keys.all_mut().into_iter().enumerate() {
                        ui.label(name);
                        let text = if self.rebinding == Some(i) { "press a key…".to_owned() } else { key_name(*key) };
                        if ui.add_sized([110.0, 20.0], egui::Button::new(text)).clicked() {
                            self.rebinding = Some(i);
                            self.rebinding_pad = None;
                        }
                        if i % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
                if ui.button("Default controls").clicked() {
                    settings.keys = Keys::default();
                    self.rebinding = None;
                }
                ui.label(RichText::new("Drag with the right mouse button to tilt the console, for games that use the motion sensors.").weak());

                ui.separator();
                ui.heading("Controller");
                egui::Grid::new("controller").num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
                    for (i, (name, button)) in settings.pad.all_mut().into_iter().enumerate() {
                        ui.label(name);
                        let text = if self.rebinding_pad == Some(i) { "press a button…" } else { button_name(*button) };
                        if ui.add_sized([110.0, 20.0], egui::Button::new(text)).clicked() {
                            self.rebinding_pad = Some(i);
                            self.rebinding = None;
                        }
                        if i % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
                ui.label(RichText::new("The circle pad is the left stick, and Home opens the menu over the game.").weak());
                if ui.button("Default controller").clicked() {
                    settings.pad = PadButtons::default();
                    self.rebinding_pad = None;
                }
            });
        self.settings_open = open;
        if !open {
            self.rebinding = None;
            self.rebinding_pad = None;
        }
        if *settings != before {
            actions.push(Action::Settings);
        }
        actions
    }

    /// the window of what a game has of its own, when open
    pub fn game_settings(&mut self, ctx: &egui::Context, settings: &mut Settings) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some((program_id, name)) = self.game_settings.clone() else { return actions };
        let key = game_key(program_id);
        let mut game = settings.per_game.get(&key).cloned().unwrap_or_default();
        let before = game.clone();
        let general: &Settings = settings;
        let mut open = true;
        let room = ctx.content_rect().height() - 16.0;
        egui::Window::new(format!("Settings for {name}"))
            .id(egui::Id::new("game settings"))
            .open(&mut open)
            .vscroll(true)
            .default_size([420.0, room.min(540.0)])
            .max_height(room)
            .show(ctx, |ui| {
                ui.label(RichText::new("Tick what this game is to have of its own. The rest follows the general settings.").weak());
                ui.separator();
                ui.heading("Graphics");
                own(ui, &mut game.hardware_rasterizer, &general.hardware_rasterizer, rasterizer);
                own(ui, &mut game.resolution, &general.resolution, resolution);
                own(ui, &mut game.texture_packs, &general.texture_packs, texture_packs);
                own(ui, &mut game.frame_interpolation, &general.frame_interpolation, interpolation);
                own(ui, &mut game.scale, &general.scale, window_scale);
                own(ui, &mut game.layout, &general.layout, screens);
                own(ui, &mut game.orientation, &general.orientation, rotation);
                own(ui, &mut game.filter, &general.filter, filter);
                own(ui, &mut game.integer_scale, &general.integer_scale, integer_scale);
                own(ui, &mut game.top_shape, &general.top_shape, top_shape);
                own(ui, &mut game.stereo, &general.stereo, stereo_3d);
                own(ui, &mut game.depth_3d, &general.depth_3d, depth_3d);
                ui.separator();
                ui.heading("Emulation");
                own(ui, &mut game.language, &general.language, language);
                own(ui, &mut game.recompiled, &general.recompiled, code);
                ui.separator();
                ui.label(RichText::new("Where the 3D is drawn, its resolution, the texture packs, the language and what runs the code change the next time the game starts, or with Reset.").weak());
                if ui.add_enabled(game != GameSettings::default(), egui::Button::new("Follow the general settings in everything")).clicked() {
                    game = GameSettings::default();
                }
            });
        if !open {
            self.game_settings = None;
        }
        if game != before {
            match game == GameSettings::default() {
                true => drop(settings.per_game.remove(&key)),
                false => drop(settings.per_game.insert(key, game)),
            }
            actions.push(Action::Settings);
        }
        actions
    }

    /// a message box, when there's something to tell
    const OSK_ROWS_UPPER: [&'static [&'static str]; 4] = [
        &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
        &["A", "S", "D", "F", "G", "H", "J", "K", "L", "-"],
        &["Z", "X", "C", "V", "B", "N", "M", ".", "!", "?"],
    ];
    const OSK_ROWS_LOWER: [&'static [&'static str]; 4] = [
        &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        &["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        &["a", "s", "d", "f", "g", "h", "j", "k", "l", "-"],
        &["z", "x", "c", "v", "b", "n", "m", ".", "!", "?"],
    ];

    fn osk_row_len(row: usize) -> usize {
        if row < 4 { 10 } else { 5 }
    }

    pub fn osk_move(&mut self, dx: i8, dy: i8) {
        if dx == 0 && dy == 0 {
            return;
        }
        let rows = 5isize;
        let next_row = (self.osk_row as isize + dy as isize).rem_euclid(rows) as usize;
        if next_row != self.osk_row {
            let old_len = Self::osk_row_len(self.osk_row);
            let new_len = Self::osk_row_len(next_row);
            self.osk_col = (self.osk_col * new_len / old_len).min(new_len - 1);
            self.osk_row = next_row;
        }
        if dx != 0 {
            let len = Self::osk_row_len(self.osk_row) as isize;
            self.osk_col = (self.osk_col as isize + dx as isize).rem_euclid(len) as usize;
        }
    }

    pub fn osk_move_stick(&mut self, dx: i8, dy: i8) {
        if dx == 0 && dy == 0 {
            self.osk_last_nav = None;
            return;
        }
        let now = std::time::Instant::now();
        if self.osk_last_nav.is_none_or(|last| now.duration_since(last) >= std::time::Duration::from_millis(165)) {
            self.osk_move(dx, dy);
            self.osk_last_nav = Some(now);
        }
    }

    pub fn osk_push_str(&mut self, ch: &str) {
        if let Some((req, text)) = &mut self.typing {
            if text.chars().count() < req.max_length {
                text.push_str(ch);
            }
        }
    }

    pub fn osk_backspace(&mut self) {
        if let Some((_, text)) = &mut self.typing {
            text.pop();
        }
    }

    pub fn osk_toggle_caps(&mut self) {
        self.osk_caps = !self.osk_caps;
    }

    pub fn osk_confirm(&mut self) {
        if let Some((req, text)) = &self.typing {
            if req.accepts(text) {
                let confirm = req.buttons.len().saturating_sub(1);
                self.osk_pending_action = Some(Action::Keyboard(text.clone(), confirm));
            }
        }
    }

    pub fn osk_cancel(&mut self) {
        if let Some((req, text)) = &self.typing {
            if req.buttons.len() > 1 {
                self.osk_pending_action = Some(Action::Keyboard(text.clone(), 0));
            }
        }
    }

    pub fn osk_press_selected(&mut self) {
        if self.osk_row < 4 {
            let rows = if self.osk_caps { &Self::OSK_ROWS_UPPER } else { &Self::OSK_ROWS_LOWER };
            let ch = rows[self.osk_row][self.osk_col.min(9)];
            self.osk_push_str(ch);
        } else {
            match self.osk_col {
                0 => self.osk_toggle_caps(),
                1 => self.osk_push_str(" "),
                2 => self.osk_backspace(),
                3 => self.osk_cancel(),
                _ => self.osk_confirm(),
            }
        }
    }

    /// the keyboard a game opened to get text typed in (supports Gamepad OSK + Mouse + Physical Keyboard)
    pub fn keyboard(&mut self, ctx: &egui::Context, request: &Request) -> Option<Action> {
        let fresh = self.typing.as_ref().is_none_or(|(asked, _)| asked != request);
        if fresh {
            self.typing = Some((request.clone(), request.text.clone()));
            self.osk_row = 1;
            self.osk_col = 0;
            self.osk_caps = true;
            self.osk_last_nav = None;
            self.osk_pending_action = None;
        }
        if let Some(pending) = self.osk_pending_action.take() {
            self.typing = None;
            return Some(pending);
        }

        let confirm = request.buttons.len() - 1;
        let mut action = None;
        let mut clicked_key: Option<(usize, usize)> = None;
        let caps = self.osk_caps;
        let sel_row = self.osk_row;
        let sel_col = self.osk_col;

        let (_, text) = self.typing.as_mut()?;
        let valid = request.accepts(text);

        egui::Window::new("Teclado Virtual (Mando / Teclado / Mouse)")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(text)
                            .hint_text(&request.hint)
                            .char_limit(request.max_length)
                            .desired_width(320.0),
                    );
                    if fresh {
                        field.request_focus();
                    }
                    ui.label(RichText::new(format!("{}/{}", text.chars().count(), request.max_length)).weak().small());
                    if valid && field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        action = Some(Action::Keyboard(text.clone(), confirm));
                    }
                });

                ui.add_space(6.0);
                let rows = if caps { &Self::OSK_ROWS_UPPER } else { &Self::OSK_ROWS_LOWER };
                let highlight = Color32::from_rgb(45, 130, 235);
                for (r, row) in rows.iter().enumerate() {
                    ui.horizontal(|ui| {
                        for (c, &label) in row.iter().enumerate() {
                            let selected = sel_row == r && sel_col == c;
                            let mut btn = egui::Button::new(RichText::new(label).monospace().size(15.0))
                                .min_size(Vec2::new(34.0, 30.0));
                            if selected {
                                btn = btn.fill(highlight);
                            }
                            if ui.add(btn).clicked() {
                                clicked_key = Some((r, c));
                            }
                        }
                    });
                }

                ui.add_space(4.0);
                let cancel_label = if request.buttons.len() > 1 { request.buttons[0].as_str() } else { "Cancel" };
                let ok_label = request.buttons[confirm].as_str();
                let action_labels = [
                    if caps { "MAYÚS" } else { "minús" },
                    "Espacio",
                    "Borrar",
                    cancel_label,
                    ok_label,
                ];
                ui.horizontal(|ui| {
                    for (c, label) in action_labels.iter().enumerate() {
                        let selected = sel_row == 4 && sel_col == c;
                        let enabled = match c {
                            3 => request.buttons.len() > 1,
                            4 => valid,
                            _ => true,
                        };
                        let width = if c == 1 { 88.0 } else { 66.0 };
                        let mut btn = egui::Button::new(*label).min_size(Vec2::new(width, 30.0));
                        if selected {
                            btn = btn.fill(highlight);
                        }
                        if ui.add_enabled(enabled, btn).clicked() {
                            clicked_key = Some((4, c));
                        }
                    }
                });

                ui.add_space(4.0);
                ui.label(
                    RichText::new("Mando: D-Pad/Stick = Mover | A = Escribir | B = Borrar | X = Espacio | Y = MAYÚS | Start = OK")
                        .weak()
                        .small(),
                );
            });

        if let Some((r, c)) = clicked_key {
            self.osk_row = r;
            self.osk_col = c;
            self.osk_press_selected();
            if let Some(pending) = self.osk_pending_action.take() {
                action = Some(pending);
            }
        }
        if action.is_some() {
            self.typing = None;
        }
        action
    }

    /// asks whether to download a compiler, since there's none to recompile w/
    pub fn compiler_offer(&mut self, ctx: &egui::Context) -> Option<Action> {
        let games = self.compiler_offer.clone()?;
        let size = crate::zig::download_size().map_or_else(String::new, |size| format!(", {} MB to download and around 400 MB once unpacked", size / 1_000_000));
        let mut action = None;
        egui::Window::new("Recompile")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Recompiling needs a C compiler, and Zakuro didn't find one on this computer. It can download Zig, a compiler that needs no installing, into its own folder{size}."
                ));
                ui.horizontal(|ui| {
                    if ui.button("Download it and recompile").clicked() {
                        action = Some(Action::DownloadCompiler(games));
                        self.compiler_offer = None;
                    }
                    if ui.button("Not now").clicked() {
                        self.compiler_offer = None;
                    }
                });
            });
        action
    }

    pub fn message(&mut self, ctx: &egui::Context) {
        let Some(text) = self.message.clone() else { return };
        // a line of recompiles that all fail makes it long, and it scrolls to keep the OK that closes it on the screen
        let room = (ctx.content_rect().height() - 120.0).max(60.0);
        egui::Window::new("Zakuro")
            .id(egui::Id::new("message"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(room).show(ui, |ui| ui.label(text.as_str()));
                ui.horizontal(|ui| {
                    if let Some((_, report)) = self.report.as_ref().filter(|(about, _)| *about == text) {
                        if ui.button("Copy info for a report").clicked() {
                            ui.ctx().copy_text(report.clone());
                        }
                    }
                    if ui.button("OK").clicked() {
                        self.message = None;
                        self.report = None;
                    }
                });
            });
    }
}

/// a row of a game's own settings
/// ticked, the game has a value of its own, starting from the general one
/// unticked, it follows the general one, which shows greyed out
fn own<T: Clone>(ui: &mut egui::Ui, own: &mut Option<T>, general: &T, row: impl FnOnce(&mut egui::Ui, &mut T)) {
    ui.horizontal(|ui| {
        let mut ticked = own.is_some();
        if ui.checkbox(&mut ticked, "").on_hover_text("This game's own, rather than the general setting.").changed() {
            *own = ticked.then(|| general.clone());
        }
        let mut value = own.clone().unwrap_or_else(|| general.clone());
        ui.add_enabled_ui(ticked, |ui| row(ui, &mut value));
        if ticked {
            *own = Some(value);
        }
    });
}

fn rasterizer(ui: &mut egui::Ui, value: &mut bool) {
    ui.checkbox(value, "Draw the 3D on the GPU");
}

fn resolution(ui: &mut egui::Ui, value: &mut u32) {
    ui.add(egui::Slider::new(value, 1..=8).text("Resolution").suffix("x"))
        .on_hover_text("How many times the console's resolution the 3D is drawn at. Past what the window shows, the extra pixels smooth the edges, at a cost to the GPU that grows fast.");
}

fn texture_packs(ui: &mut egui::Ui, value: &mut bool) {
    ui.checkbox(value, "Texture packs")
        .on_hover_text("Draw a game's texture pack, made for Citra or Azahar, put in the textures folder of the game's mods folder.");
}

fn interpolation(ui: &mut egui::Ui, value: &mut bool) {
    ui.checkbox(value, "Frame interpolation")
        .on_hover_text("A game at 30 frames a second gets a picture drawn in between each two of its own, with everything halfway between where it was in both, so it moves at 60. The screens show a 60th of a second late. It takes the 3D drawn on the GPU and the Vulkan presenter.");
}

fn window_scale(ui: &mut egui::Ui, value: &mut u32) {
    ui.add(egui::Slider::new(value, 1..=6).text("Window scale"));
}

fn screens(ui: &mut egui::Ui, value: &mut Screens) {
    egui::ComboBox::from_label("Screens").selected_text(value.name()).show_ui(ui, |ui| {
        for layout in Screens::ALL {
            ui.selectable_value(value, layout, layout.name());
        }
    });
}

fn rotation(ui: &mut egui::Ui, value: &mut Orientation) {
    egui::ComboBox::from_label("Rotation").selected_text(value.name()).show_ui(ui, |ui| {
        for orientation in Orientation::ALL {
            ui.selectable_value(value, orientation, orientation.name());
        }
    });
}

fn filter(ui: &mut egui::Ui, value: &mut Filter) {
    egui::ComboBox::from_label("Filter")
        .selected_text(value.name())
        .show_ui(ui, |ui| {
            for filter in Filter::ALL {
                ui.selectable_value(value, filter, filter.name());
            }
        })
        .response
        .on_hover_text("How the screens' pixels look scaled up: smooth, sharp with soft edges, or plain squares.");
}

fn integer_scale(ui: &mut egui::Ui, value: &mut bool) {
    ui.checkbox(value, "Scale by whole numbers only").on_hover_text("Every pixel gets the same size, with a border around the screens.");
}

fn top_shape(ui: &mut egui::Ui, value: &mut TopShape) {
    egui::ComboBox::from_label("Top screen shape")
        .selected_text(value.name())
        .show_ui(ui, |ui| {
            for shape in TopShape::ALL {
                ui.selectable_value(value, shape, shape.name());
            }
        })
        .response
        .on_hover_text("Shows the top screen wider than the console's. Games still draw it at the console's shape, so only turn this on with a widescreen code for the game, which draws a wider scene to match.");
}

fn stereo_3d(ui: &mut egui::Ui, value: &mut Stereo3d) {
    egui::ComboBox::from_label("3D")
        .selected_text(value.name())
        .show_ui(ui, |ui| {
            for stereo in Stereo3d::ALL {
                ui.selectable_value(value, stereo, stereo.name());
            }
        })
        .response
        .on_hover_text("The top screen in 3D, for games that draw it: red and cyan for glasses of those colors, side by side for 3D TVs and headsets, alternate rows for passive 3D monitors. Off, games draw flat, as with the console's 3D slider down.");
}

fn depth_3d(ui: &mut egui::Ui, value: &mut u32) {
    ui.add(egui::Slider::new(value, 0..=100).text("Depth").suffix("%")).on_hover_text("The console's 3D slider, how deep games draw the 3D.");
}

fn language(ui: &mut egui::Ui, value: &mut Language) {
    egui::ComboBox::from_label("Language")
        .selected_text(value.name())
        .show_ui(ui, |ui| {
            for language in Language::ALL {
                ui.selectable_value(value, language, language.name());
            }
        })
        .response
        .on_hover_text("The console's system language, which titles pick their localised text and files by. It changes with the next game started, or Reset.");
}

/// what runs the game's code
fn code(ui: &mut egui::Ui, recompiled: &mut bool) {
    ui.radio_value(recompiled, true, "Recompiled code when there is some");
    ui.radio_value(recompiled, false, "Interpreter only");
}

/// a line a GameOverlay keeps over the game, in the bottom right corner
pub fn corner(ctx: &egui::Context, text: &str) {
    egui::Area::new(egui::Id::new("overlay corner"))
        .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-8.0, -8.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(text);
            });
        });
}

/// the games that aren't recompiling or waiting to, each once, the same game being in the folder twice as a .3ds and a .cci say
fn idle(games: impl Iterator<Item = Wanted>, jobs: &[Job], waiting: &[Wanted]) -> Vec<Wanted> {
    let busy = |id: u64| waiting.iter().any(|wanted| wanted.program_id == id) || jobs.iter().any(|job| job.program_id == id && !job.stage().finished());
    let mut idle: Vec<Wanted> = Vec::new();
    for game in games {
        if !busy(game.program_id) && !idle.iter().any(|wanted| wanted.program_id == game.program_id) {
            idle.push(game);
        }
    }
    idle
}

/// a recompile's progress bar w/ where it is
fn progress(ui: &mut egui::Ui, job: &Job) {
    let stage = job.stage();
    let text = match &stage {
        Stage::Downloading(arrived) => format!("downloading the compiler, {:.0}%", arrived * 100.0),
        Stage::Generating => "finding the code".to_owned(),
        Stage::Compiling { done, total } => format!("compiling {done} of {total}"),
        Stage::Installing => "installing".to_owned(),
        Stage::Done => "done".to_owned(),
        Stage::Failed(error) => format!("failed, {error}"),
    };
    let minutes = job.elapsed().as_secs() / 60;
    let seconds = job.elapsed().as_secs() % 60;
    ui.add(egui::ProgressBar::new(stage.fraction()).desired_width(220.0).text(format!("{text}, {minutes}:{seconds:02}")));
}

/// a key as a person would call it
pub fn key_name(key: KeyCode) -> String {
    let name = format!("{key:?}");
    for prefix in ["Key", "Digit", "Arrow"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return rest.to_owned();
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_fills_the_area_without_stretching() {
        // a square picture in a wide area loses its top and bottom
        let wide = cover(Vec2::new(200.0, 100.0), [100, 100]);
        assert_eq!((wide.min.x, wide.max.x), (0.0, 1.0));
        assert_eq!((wide.min.y, wide.max.y), (0.25, 0.75));
        // and in a tall one its sides
        let tall = cover(Vec2::new(100.0, 200.0), [100, 100]);
        assert_eq!((tall.min.x, tall.max.x), (0.25, 0.75));
        assert_eq!((tall.min.y, tall.max.y), (0.0, 1.0));
    }

    #[test]
    fn big_pictures_are_scaled_down_keeping_their_shape() {
        let path = std::env::temp_dir().join(format!("zakuro-background-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(BACKGROUND_SIDE * 2, BACKGROUND_SIDE, image::Rgba([10, 20, 30, 255])).save(&path).unwrap();
        let decoded = decode(&path);
        std::fs::remove_file(&path).ok();
        let decoded = decoded.unwrap();
        assert_eq!(decoded.size, [BACKGROUND_SIDE as usize, BACKGROUND_SIDE as usize / 2]);
        assert_eq!(decoded.pixels[0].to_array(), [10, 20, 30, 255]);
        assert!(decode(Path::new("/nowhere/at/all.png")).is_err());
    }

    /// the settings stay inside a short screen, scrolling in it instead of running past its bottom
    #[test]
    fn the_settings_fit_a_short_screen() {
        let ctx = egui::Context::default();
        let mut menus = Menus { settings_open: true, ..Menus::default() };
        let mut settings = Settings::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 360.0));
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            ctx.run_ui(input, |ui| {
                menus.settings(ui.ctx(), &mut settings, false);
            })
            .drop_without_applying_deltas();
        }
        let window = ctx.memory(|memory| memory.area_rect(egui::Id::new("settings"))).unwrap();
        assert!(screen.contains_rect(window), "{window:?} in {screen:?}");
    }

    /// runs a frame of a panel w/ one row of a game's settings, clicking where the row starts when asked to
    fn frame_of_a_row(ctx: &egui::Context, click: bool, mut row: impl FnMut(&mut egui::Ui)) {
        let at = egui::pos2(16.0, 16.0);
        let mut events = vec![egui::Event::PointerMoved(at)];
        if click {
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            events.extend([press(true), press(false)]);
        }
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(400.0, 200.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let panel = egui::Frame::NONE.inner_margin(8.0);
        ctx.run_ui(input, |ui| drop(panel.show(ui, |ui| row(ui)))).drop_without_applying_deltas();
    }

    /// ticking a row gives the game the general value to start from, and unticking it has the game follow the general setting again
    #[test]
    fn ticking_a_row_gives_the_game_a_value_of_its_own() {
        let ctx = egui::Context::default();
        let mut value = None;
        for expected in [Some(3), None] {
            frame_of_a_row(&ctx, false, |ui| own(ui, &mut value, &3u32, resolution));
            frame_of_a_row(&ctx, true, |ui| own(ui, &mut value, &3u32, resolution));
            assert_eq!(value, expected);
        }
    }

    /// a game's settings only go in the file while it has some of its own, and fit a short screen like the general ones do
    #[test]
    fn a_games_settings_fit_a_short_screen() {
        let ctx = egui::Context::default();
        let mut menus = Menus { game_settings: Some((0x0004_0000_0012_3400, "A game".to_owned())), ..Menus::default() };
        let mut settings = Settings::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 360.0));
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            ctx.run_ui(input, |ui| {
                menus.game_settings(ui.ctx(), &mut settings);
            })
            .drop_without_applying_deltas();
        }
        let window = ctx.memory(|memory| memory.area_rect(egui::Id::new("game settings"))).unwrap();
        assert!(screen.contains_rect(window), "{window:?} in {screen:?}");
        assert!(settings.per_game.is_empty(), "opening the window gives the game nothing");
    }

    /// however long a message gets, its OK stays on the screen
    #[test]
    fn a_long_message_can_still_be_closed() {
        let ctx = egui::Context::default();
        let mut menus = Menus { message: Some("Recompiling a game failed, it did.\n\n".repeat(200)), ..Menus::default() };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 480.0));
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            ctx.run_ui(input, |ui| menus.message(ui.ctx())).drop_without_applying_deltas();
        }
        let window = ctx.memory(|memory| memory.area_rect(egui::Id::new("message"))).unwrap();
        assert!(screen.contains_rect(window), "{window:?} in {screen:?}");
    }

    /// a game in line, or having its turn, doesn't get offered again
    #[test]
    fn games_already_in_line_are_left_out() {
        let wanted = |program_id, path: &str| Wanted { program_id, path: path.into() };
        let games = || [wanted(1, "a"), wanted(2, "b"), wanted(3, "c")].into_iter();
        let ids = |games: Vec<Wanted>| games.into_iter().map(|game| game.program_id).collect::<Vec<_>>();
        assert_eq!(ids(idle(games(), &[], &[])), [1, 2, 3]);
        let twice = idle([wanted(1, "a.3ds"), wanted(2, "b"), wanted(1, "a.cci")].into_iter(), &[], &[]);
        assert_eq!(twice, [wanted(1, "a.3ds"), wanted(2, "b")], "the same game twice in the folder");
        assert_eq!(ids(idle(games(), &[], &[wanted(2, "b")])), [1, 3]);
        let job = Job::at_stage(1, Stage::Compiling { done: 1, total: 2 });
        assert_eq!(ids(idle(games(), std::slice::from_ref(&job), &[wanted(2, "b")])), [3]);
        let job = Job::at_stage(1, Stage::Failed("no".to_owned()));
        assert_eq!(ids(idle(games(), std::slice::from_ref(&job), &[])), [1, 2, 3]);
    }

    #[test]
    fn keys_have_short_names() {
        assert_eq!(key_name(KeyCode::KeyX), "X");
        assert_eq!(key_name(KeyCode::ArrowUp), "Up");
        assert_eq!(key_name(KeyCode::Digit1), "1");
        assert_eq!(key_name(KeyCode::Enter), "Enter");
    }
}
