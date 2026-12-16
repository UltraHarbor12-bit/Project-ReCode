//! Project Re:Code — Native ARM64 Android JNI Runtime (`libproject_recode.so`).
//!
//! Architecture:
//!   - Vulkan 1.1+ zero-copy hardware rendering via `VulkanPresenter` + `SharedDevice`
//!   - Native ARM64 AOT game execution via `lib00040000000afc00.so` (`dlopen` from `nativeLibraryDir`)
//!   - 0.00 ms GPU `CampObjectManager @ 0x0052672C` RAM scene detector (no Adreno/Mali TBDR stalls)
//!   - Native `libaaudio.so` low-latency stereo output
//!   - Pure-Rust `.recode` mod installer & streaming `ARCV0.BIN` composer

mod audio;
mod hud_ram;
mod mods;

use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use jni::objects::{JClass, JObject, JString};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, DisplayHandle, HandleError, HasDisplayHandle,
    HasWindowHandle, RawDisplayHandle, RawWindowHandle, WindowHandle,
};

use zakuro_common::Screen;
use zakuro_core::services::hid::{InputState, PadState};
use zakuro_core::{Config, FrameOutcome, System};
use zakuro_gpu::backend::vulkan::VulkanPresenter;
use zakuro_gpu::{
    bottom_regions_for_mode, BottomMode, HudCorner, HudCrop, HudSettings, Overlay, Presenter,
    ScreenFilter, ScreenImage, ScreenLayout, ScreenOrientation,
};

#[cfg(target_os = "android")]
#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
    fn ANativeWindow_getWidth(window: *mut c_void) -> i32;
    fn ANativeWindow_getHeight(window: *mut c_void) -> i32;
}

#[cfg(not(target_os = "android"))]
unsafe fn ANativeWindow_fromSurface(_env: *mut c_void, _surface: *mut c_void) -> *mut c_void {
    std::ptr::null_mut()
}
#[cfg(not(target_os = "android"))]
unsafe fn ANativeWindow_release(_window: *mut c_void) {}
#[cfg(not(target_os = "android"))]
unsafe fn ANativeWindow_getWidth(_window: *mut c_void) -> i32 {
    1280
}
#[cfg(not(target_os = "android"))]
unsafe fn ANativeWindow_getHeight(_window: *mut c_void) -> i32 {
    720
}

struct AndroidSurfaceWindow {
    ptr: NonNull<c_void>,
}

unsafe impl Send for AndroidSurfaceWindow {}

impl AndroidSurfaceWindow {
    fn from_raw(raw: *mut c_void) -> Option<Self> {
        NonNull::new(raw).map(|ptr| Self { ptr })
    }

    fn size(&self) -> (u32, u32) {
        unsafe {
            let w = ANativeWindow_getWidth(self.ptr.as_ptr()).max(1) as u32;
            let h = ANativeWindow_getHeight(self.ptr.as_ptr()).max(1) as u32;
            (w, h)
        }
    }
}

impl Drop for AndroidSurfaceWindow {
    fn drop(&mut self) {
        unsafe {
            ANativeWindow_release(self.ptr.as_ptr());
        }
    }
}

impl HasDisplayHandle for AndroidSurfaceWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let raw = RawDisplayHandle::Android(AndroidDisplayHandle::new());
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}

impl HasWindowHandle for AndroidSurfaceWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(self.ptr));
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

#[derive(Clone, Copy)]
struct GfxConfig {
    resolution: u32,     // 1..=4
    aspect_mode: i32,    // 0 = 16:9, 1 = 5:3, 2 = 21:9
    hud_mode: i32,       // 0 = Custom PC, 1 = Smart Full, 2 = Top Only, 3 = SideBySide
    #[allow(dead_code)]
    show_fps: bool,
    minimap: bool,
}

impl GfxConfig {
    fn top_width(&self) -> f32 {
        match self.aspect_mode {
            1 => 400.0,            // 5:3 original
            2 => 240.0 * 21.0 / 9.0, // 21:9 ultrawide (great for modern 20:9 phones!)
            _ => 240.0 * 16.0 / 9.0, // 16:9 widescreen
        }
    }

    fn layout(&self) -> ScreenLayout {
        match self.hud_mode {
            2 => ScreenLayout::TopOnly,
            3 => ScreenLayout::SideBySide,
            _ => ScreenLayout::MergedHud,
        }
    }

    fn hud_settings(&self) -> HudSettings {
        HudSettings {
            corner: HudCorner::MiddleRight,
            crop: if self.hud_mode == 1 {
                HudCrop::SmartFull
            } else {
                HudCrop::CustomPc
            },
            scale: 0.36,
            opacity: 0.92,
            hide_blue_bg: true,
            show_minimap: self.minimap,
            custom_x: 1.0,
            custom_y: 0.28,
        }
    }
}

struct SharedInput {
    buttons: u32,
    circle_x: f32,
    circle_y: f32,
    touch_active: bool,
    touch_norm_x: f32,
    touch_norm_y: f32,
    /// Synthetic timed tap `(x, y, frames_remaining)` for the 6-slot Digivice quick dock
    synthetic_tap: Option<(u16, u16, u8)>,
    /// Keyboard response from Android OSK: `(text, button_idx)` (button 2 = OK, 0 = Cancel)
    keyboard_answer: Option<(String, usize)>,
    /// Pending save/load state request: `(is_save, slot)`
    state_action: Option<(bool, u8)>,
}

impl Default for SharedInput {
    fn default() -> Self {
        Self {
            buttons: 0,
            circle_x: 0.0,
            circle_y: 0.0,
            touch_active: false,
            touch_norm_x: 0.0,
            touch_norm_y: 0.0,
            synthetic_tap: None,
            keyboard_answer: None,
            state_action: None,
        }
    }
}

enum SurfaceCmd {
    Replace(AndroidSurfaceWindow),
    Resize(u32, u32),
    Destroy,
}

struct EngineHandle {
    running: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    force_bottom: Arc<AtomicBool>,
    fps_x10: Arc<AtomicU32>,
    hud_mode_code: Arc<AtomicI32>,
    digitter_state: Arc<AtomicBool>,
    input: Arc<Mutex<SharedInput>>,
    gfx: Arc<Mutex<(GfxConfig, bool)>>,
    surface_cmd: Arc<Mutex<Option<SurfaceCmd>>>,
    keyboard_prompt: Arc<Mutex<Option<String>>>,
    achievement_toasts: Arc<Mutex<VecDeque<String>>>,
    last_error: Arc<Mutex<String>>,
    thread: Option<JoinHandle<()>>,
}

static ENGINE: OnceLock<Mutex<Option<EngineHandle>>> = OnceLock::new();

fn engine_slot() -> &'static Mutex<Option<EngineHandle>> {
    ENGINE.get_or_init(|| Mutex::new(None))
}

static LOG_FILE: OnceLock<Mutex<Option<(std::fs::File, usize)>>> = OnceLock::new();
static LOG_START: OnceLock<Instant> = OnceLock::new();

fn log_file_slot() -> &'static Mutex<Option<(std::fs::File, usize)>> {
    LOG_FILE.get_or_init(|| Mutex::new(None))
}

struct FileTeeLogger {
    #[cfg(target_os = "android")]
    android: android_logger::AndroidLogger,
}

#[cfg(target_os = "android")]
extern "C" {
    fn setpriority(which: i32, who: u32, prio: i32) -> i32;
}

impl log::Log for FileTeeLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        if metadata.level() > log::Level::Info {
            return false;
        }
        let target = metadata.target();
        // Silence huge Cranelift/Naga JIT IR dumps at INFO level (100+ KB per shader)
        if target.starts_with("cranelift") || target.starts_with("regalloc") || target.starts_with("naga") {
            return metadata.level() <= log::Level::Warn;
        }
        true
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        #[cfg(target_os = "android")]
        self.android.log(record);

        if let Ok(mut guard) = log_file_slot().lock() {
            if let Some((file, bytes)) = guard.as_mut() {
                if *bytes < 256 * 1024 {
                    use std::io::Write;
                    let secs = LOG_START.get().map_or(0.0, |t| t.elapsed().as_secs_f64());
                    let line = format!(
                        "[{secs:7.2}s] [{}] [{}] {}\n",
                        record.level(),
                        record.target(),
                        record.args()
                    );
                    if file.write_all(line.as_bytes()).is_ok() {
                        *bytes += line.len();
                        let _ = file.flush();
                    }
                }
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut guard) = log_file_slot().lock() {
            if let Some((file, _)) = guard.as_mut() {
                use std::io::Write;
                let _ = file.flush();
            }
        }
    }
}

fn init_logging(data_dir: &str) {
    let _ = LOG_START.set(Instant::now());
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let logger = Box::new(FileTeeLogger {
            #[cfg(target_os = "android")]
            android: android_logger::AndroidLogger::new(
                android_logger::Config::default()
                    .with_max_level(log::LevelFilter::Info)
                    .with_tag("ProjectReCode"),
            ),
        });
        let _ = log::set_boxed_logger(logger);
        log::set_max_level(log::LevelFilter::Info);
        std::panic::set_hook(Box::new(|info| {
            log::error!("RUST PANIC: {info}");
        }));
    });

    if !data_dir.is_empty() {
        let dir = PathBuf::from(data_dir);
        let _ = std::fs::create_dir_all(&dir);
        let log_path = dir.join("project_recode.log");
        if let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
        {
            if let Ok(mut guard) = log_file_slot().lock() {
                *guard = Some((file, 0));
            }
        }
    }
}

fn jstr_to_string(env: &mut JNIEnv, s: JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(&s)
        .map(|js| js.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn make_jstring(env: &JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn map_touch_to_3ds(
    norm_x: f32,
    norm_y: f32,
    win_w: u32,
    win_h: u32,
    gfx: GfxConfig,
    layout: ScreenLayout,
    bottom_mode: BottomMode,
) -> Option<(u16, u16)> {
    let px = norm_x.clamp(0.0, 1.0) * (win_w as f32);
    let py = norm_y.clamp(0.0, 1.0) * (win_h as f32);
    let regions = bottom_regions_for_mode(
        win_w,
        win_h,
        layout,
        ScreenOrientation::North,
        gfx.top_width(),
        false,
        gfx.hud_settings(),
        bottom_mode,
    );
    for r in regions {
        let vp = r.viewport;
        if vp.width > 1.0
            && vp.height > 1.0
            && px >= vp.x
            && px <= vp.x + vp.width
            && py >= vp.y
            && py <= vp.y + vp.height
        {
            let lx = ((px - vp.x) / vp.width).clamp(0.0, 1.0);
            let ly = ((py - vp.y) / vp.height).clamp(0.0, 1.0);
            let u = (r.uv[0] + lx * r.uv[2]).clamp(0.0, 1.0);
            let v = (r.uv[1] + ly * r.uv[3]).clamp(0.0, 1.0);
            let tx = (u * 319.0).round() as u16;
            let ty = (v * 239.0).round() as u16;
            return Some((tx, ty));
        }
    }
    None
}

fn apply_presenter_gfx(presenter: &mut VulkanPresenter, gfx: GfxConfig, force_bottom: bool) {
    let layout = if force_bottom {
        ScreenLayout::MergedFocus
    } else {
        gfx.layout()
    };
    presenter.set_layout(layout);
    presenter.set_orientation(ScreenOrientation::North);
    presenter.set_top_width(gfx.top_width());
    presenter.set_scaling(ScreenFilter::Smooth, false);
    presenter.set_hud(gfx.hud_settings());
}

fn shown_screen(system: &mut System, screen: Screen) -> (zakuro_core::Screen, Option<zakuro_gpu::GpuScreen>) {
    if let Some(gpu) = system.gpu_screen(screen) {
        let scale = system.gpu.scale();
        return ((Arc::new(Vec::new()), screen.width() * scale, screen.height() * scale), Some(gpu));
    }
    (system.read_screen_scaled(screen), None)
}

fn stop_engine_locked(slot: &mut Option<EngineHandle>) {
    if let Some(mut handle) = slot.take() {
        handle.running.store(false, Ordering::SeqCst);
        if let Some(th) = handle.thread.take() {
            let _ = th.join();
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeStartGame(
    mut env: JNIEnv,
    _class: JClass,
    surface: JObject,
    rom_path: JString,
    recompiled_so_path: JString,
    data_dir: JString,
    resolution: jint,
    aspect_mode: jint,
    hud_mode: jint,
    show_fps: jboolean,
    minimap: jboolean,
) -> jboolean {
    let rom_str = jstr_to_string(&mut env, rom_path);
    let recomp_str = jstr_to_string(&mut env, recompiled_so_path);
    let data_str = jstr_to_string(&mut env, data_dir);

    init_logging(&data_str);
    if !data_str.is_empty() {
        let cache_dir = PathBuf::from(&data_str).join("cache");
        let _ = std::fs::create_dir_all(&cache_dir);
        // Enable persistent Vulkan VkPipelineCache on Android so Adreno/Mali don't recompile pipelines on every boot
        std::env::set_var("XDG_CACHE_HOME", &cache_dir);
    }
    log::info!(
        "=== Project Re:Code Android Boot === rom={} | recomp={} | data={}",
        rom_str,
        recomp_str,
        data_str
    );

    let raw_win = unsafe { ANativeWindow_fromSurface(env.get_raw() as *mut c_void, surface.as_raw() as *mut c_void) };
    let Some(surface_window) = AndroidSurfaceWindow::from_raw(raw_win) else {
        log::error!("ANativeWindow_fromSurface returned null");
        return 0;
    };

    let init_gfx = GfxConfig {
        resolution: (resolution as u32).clamp(1, 4),
        aspect_mode,
        hud_mode,
        show_fps: show_fps != 0,
        minimap: minimap != 0,
    };

    let running = Arc::new(AtomicBool::new(true));
    let paused = Arc::new(AtomicBool::new(false));
    let force_bottom = Arc::new(AtomicBool::new(false));
    let fps_x10 = Arc::new(AtomicU32::new(600));
    let hud_mode_code = Arc::new(AtomicI32::new(0));
    let digitter_state = Arc::new(AtomicBool::new(false));
    let input = Arc::new(Mutex::new(SharedInput::default()));
    let gfx = Arc::new(Mutex::new((init_gfx, false)));
    let surface_cmd = Arc::new(Mutex::new(None));
    let keyboard_prompt = Arc::new(Mutex::new(None));
    let achievement_toasts = Arc::new(Mutex::new(VecDeque::new()));
    let last_error = Arc::new(Mutex::new(String::new()));

    let mut slot = engine_slot().lock().unwrap();
    stop_engine_locked(&mut slot);

    let t_running = Arc::clone(&running);
    let t_paused = Arc::clone(&paused);
    let t_force = Arc::clone(&force_bottom);
    let t_fps = Arc::clone(&fps_x10);
    let t_hud = Arc::clone(&hud_mode_code);
    let t_dig = Arc::clone(&digitter_state);
    let t_input = Arc::clone(&input);
    let t_gfx = Arc::clone(&gfx);
    let t_scmd = Arc::clone(&surface_cmd);
    let t_kbd = Arc::clone(&keyboard_prompt);
    let t_ach = Arc::clone(&achievement_toasts);
    let t_err = Arc::clone(&last_error);

    let th = thread::Builder::new()
        .name("recode-emu".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            // Request high display priority (nice -6) so Android EAS keeps `recode-emu`
            // on a big Cortex-A76/X core instead of migrating it down to a slow A55 core.
            #[cfg(target_os = "android")]
            unsafe {
                let _ = setpriority(0 /* PRIO_PROCESS */, 0, -6);
            }

            let mut win_holder = Some(surface_window);
            let mut win_size = win_holder.as_ref().map(|w| w.size()).unwrap_or((1280, 720));

            let mut presenter = match win_holder.as_ref() {
                Some(w) => match VulkanPresenter::new(w, win_size) {
                    Ok(mut p) => {
                        apply_presenter_gfx(&mut p, init_gfx, false);
                        Some(p)
                    }
                    Err(e) => {
                        let msg = format!("Vulkan init failed: {e}");
                        log::error!("{msg}");
                        *t_err.lock().unwrap() = msg;
                        return;
                    }
                },
                None => return,
            };

            let rom_pb = PathBuf::from(&rom_str);
            let variant = mods::detect_rom_variant(&rom_pb);
            let mut config = Config::default();
            config.hardware_renderer = true;
            config.resolution = init_gfx.resolution;
            config.texture_packs = false; // Keep mobile RAM footprint tight
            config.data_dir = Some(PathBuf::from(&data_str));
            let shared_dev = presenter.as_ref().and_then(|p| p.shared_device());
            let vk_path_str = match &shared_dev {
                Some(d) if d.is_vulkan13() => "Vulkan 1.3 (dynamic rendering)",
                Some(_) => "Vulkan 1.1 (render-pass compat)",
                None => "NO shared device (fallback)",
            };
            config.device = shared_dev;
            config.language = if variant == "jp" {
                0 // 3DS CFG Japanese
            } else {
                zakuro_core::services::cfg::LANGUAGE_ENGLISH
            };
            if !recomp_str.is_empty() {
                let rp = PathBuf::from(&recomp_str);
                if rp.is_file() {
                    config.recompiled = Some(rp);
                }
            }

            let mut system = match zakuro_core::loader::load(&rom_pb, config) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Failed to load ROM: {e}");
                    log::error!("{msg}");
                    *t_err.lock().unwrap() = msg;
                    return;
                }
            };
            // On Android, nativeLibraryDir is read-only; disable hints file recording to avoid
            // both per-instruction BTreeSet overhead and Permission denied warnings.
            system.hints = None;

            let audio = audio::AndroidAudio::open();
            let mut cur_gfx = init_gfx;
            let mut cur_force_bottom = false;
            let mut digitter_toggled = false;
            let mut current_mode = BottomMode::Empty;
            let mut achievements = zakuro_core::achievements::AchievementTracker::open(&PathBuf::from(&data_str));

            // Exact 3DS screen refresh (~59.831 Hz = 4_481_136 / 268_111_856 s) matching DSP audio rate
            let frame_budget = Duration::from_nanos(16_713_720);
            let mut next_frame = Instant::now();
            let mut fps_timer = Instant::now();
            let mut perf_timer = Instant::now();
            let mut fps_frames = 0u32;
            let mut perf_frames = 0u32;
            let mut perf_emu_ms = 0.0f64;
            let mut perf_present_ms = 0.0f64;
            let mut last_recomp_insns = system.recompiled_instructions;
            let mut last_interp_insns = system.interpreted_instructions;
            let mut was_paused = false;

            log::info!(
                "Engine ready: variant={} | aot={} | gpu_hw={} | direct_zero_copy={} | path={} | scale={}x | surface={}x{}",
                variant,
                system.recompiled.is_some(),
                system.gpu.draws_on_gpu(),
                system.gpu.shows_directly(),
                vk_path_str,
                system.gpu.scale(),
                win_size.0,
                win_size.1
            );

            while t_running.load(Ordering::Relaxed) {
                // Handle Android surface lifecycle commands
                if let Some(cmd) = t_scmd.lock().unwrap().take() {
                    match cmd {
                        SurfaceCmd::Destroy => {
                            presenter = None;
                            let _ = win_holder.take();
                        }
                        SurfaceCmd::Resize(w, h) => {
                            let new_size = (w.max(1), h.max(1));
                            if new_size != win_size {
                                win_size = new_size;
                                if let Some(p) = &mut presenter {
                                    p.resize(win_size.0, win_size.1);
                                }
                            }
                        }
                        SurfaceCmd::Replace(new_win) => {
                            presenter = None;
                            win_size = new_win.size();
                            win_holder = Some(new_win);
                            if let Some(w) = win_holder.as_ref() {
                                match VulkanPresenter::new(w, win_size) {
                                    Ok(mut p) => {
                                        apply_presenter_gfx(&mut p, cur_gfx, cur_force_bottom);
                                        if let Err(e) = system.gpu.enable_hardware_renderer(
                                            cur_gfx.resolution,
                                            p.shared_device(),
                                            Some(0x00040000000AFC00),
                                        ) {
                                            log::warn!("Surface recreate HW renderer failed: {e}");
                                        }
                                        presenter = Some(p);
                                    }
                                    Err(e) => log::warn!("Surface recreate Vulkan failed: {e}"),
                                }
                            }
                        }
                    }
                }

                let is_paused = t_paused.load(Ordering::Relaxed) || presenter.is_none();
                if is_paused != was_paused {
                    if let Some(a) = &audio {
                        a.set_paused(is_paused);
                    }
                    if is_paused {
                        achievements.flush();
                    }
                    was_paused = is_paused;
                    if !is_paused {
                        next_frame = Instant::now();
                    }
                }
                if is_paused {
                    thread::sleep(Duration::from_millis(16));
                    continue;
                }

                // Apply live graphics / HUD / R3 Force-2nd-Screen changes
                let new_force = t_force.load(Ordering::Relaxed);
                let mut gfx_dirty = new_force != cur_force_bottom;
                cur_force_bottom = new_force;
                {
                    let mut g = t_gfx.lock().unwrap();
                    if g.1 {
                        let new_cfg = g.0;
                        g.1 = false;
                        drop(g);
                        if new_cfg.resolution != cur_gfx.resolution {
                            system.config.resolution = new_cfg.resolution;
                            let dev = presenter.as_ref().and_then(|p| p.shared_device());
                            if let Err(e) = system.gpu.enable_hardware_renderer(
                                new_cfg.resolution,
                                dev,
                                Some(0x00040000000AFC00),
                            ) {
                                log::warn!("Resolution change HW renderer failed: {e}");
                            } else {
                                log::info!("Resolution changed to {}x (gpu_hw={})", system.gpu.scale(), system.gpu.draws_on_gpu());
                            }
                        }
                        cur_gfx = new_cfg;
                        gfx_dirty = true;
                    }
                }
                let effective_layout = if cur_force_bottom {
                    ScreenLayout::MergedFocus
                } else {
                    cur_gfx.layout()
                };
                if gfx_dirty {
                    if let Some(p) = &mut presenter {
                        apply_presenter_gfx(p, cur_gfx, cur_force_bottom);
                    }
                }

                // Feed input + synthetic Digivice dock taps + save/load state + keyboard answers
                let mut input_state = InputState::default();
                {
                    let mut inp = t_input.lock().unwrap();
                    input_state.buttons = PadState::from_bits_truncate(inp.buttons);
                    input_state.circle_x = inp.circle_x.clamp(-1.0, 1.0);
                    input_state.circle_y = inp.circle_y.clamp(-1.0, 1.0);
                    if input_state.circle_x > 0.35 {
                        input_state.buttons |= PadState::CIRCLE_RIGHT;
                    } else if input_state.circle_x < -0.35 {
                        input_state.buttons |= PadState::CIRCLE_LEFT;
                    }
                    if input_state.circle_y > 0.35 {
                        input_state.buttons |= PadState::CIRCLE_UP;
                    } else if input_state.circle_y < -0.35 {
                        input_state.buttons |= PadState::CIRCLE_DOWN;
                    }

                    if let Some((tx, ty, rem)) = inp.synthetic_tap {
                        input_state.touch = Some((tx, ty));
                        inp.synthetic_tap = if rem > 1 { Some((tx, ty, rem - 1)) } else { None };
                    } else if inp.touch_active {
                        input_state.touch = map_touch_to_3ds(
                            inp.touch_norm_x,
                            inp.touch_norm_y,
                            win_size.0,
                            win_size.1,
                            cur_gfx,
                            effective_layout,
                            current_mode,
                        );
                    }

                    if let Some((ans, btn)) = inp.keyboard_answer.take() {
                        system.answer_keyboard(&ans, btn);
                        *t_kbd.lock().unwrap() = None;
                    }

                    if let Some((is_save, slot_idx)) = inp.state_action.take() {
                        let st_path = PathBuf::from(&data_str)
                            .join("states")
                            .join("00040000000AFC00")
                            .join(format!("{slot_idx}.state"));
                        if is_save {
                            if let Ok(bytes) = system.save_state() {
                                if let Some(par) = st_path.parent() {
                                    let _ = std::fs::create_dir_all(par);
                                }
                                let _ = std::fs::write(&st_path, bytes);
                            }
                        } else if let Ok(bytes) = std::fs::read(&st_path) {
                            let _ = system.load_state(&bytes);
                        }
                    }
                }

                system.set_input(input_state);

                // Run 1 3DS frame (~60 Hz)
                let t0 = Instant::now();
                let outcome = system.run_frame();
                let emu_ms = t0.elapsed().as_secs_f64() * 1000.0;
                if outcome != FrameOutcome::Completed {
                    log::warn!("Emulation stopped with outcome: {outcome:?}");
                    break;
                }

                // Drain audio samples to AAudio
                let samples = system.take_audio();
                if let Some(a) = &audio {
                    a.push(&samples);
                }

                // Check if game opened 3DS SWKBD keyboard applet
                if let Some(req) = system.keyboard_request() {
                    let mut kp = t_kbd.lock().unwrap();
                    if kp.is_none() {
                        *kp = Some(req.hint.clone());
                    }
                }

                // 0-ms GPU RAM scene detection + shared Achievements telemetry (single RAM pass)
                let (detected_mode, scene_flags) =
                    hud_ram::read_decode_bottom_mode_with_flags(&mut system.memory, &mut digitter_toggled);
                current_mode = detected_mode;
                t_hud.store(hud_ram::bottom_mode_code(current_mode), Ordering::Relaxed);
                t_dig.store(digitter_toggled, Ordering::Relaxed);

                achievements.tick(&mut system.memory, scene_flags);
                while let Some(toast) = achievements.pop_toast() {
                    if let Ok(json) = serde_json::to_string(&toast) {
                        t_ach.lock().unwrap().push_back(json);
                    }
                }

                // Present directly on Vulkan swapchain (zero-copy GPU images!)
                let t1 = Instant::now();
                if let Some(p) = &mut presenter {
                    p.set_bottom_mode(current_mode);
                    let ((top_px, top_w, top_h), top_gpu) = shown_screen(&mut system, Screen::Top);
                    let need_bottom = match effective_layout {
                        ScreenLayout::TopOnly => false,
                        ScreenLayout::MergedHud => current_mode != BottomMode::Empty,
                        _ => true,
                    };
                    let ((bot_px, bot_w, bot_h), bot_gpu) = if need_bottom {
                        shown_screen(&mut system, Screen::Bottom)
                    } else {
                        ((Arc::new(Vec::new()), 0, 0), None)
                    };
                    let top_img = ScreenImage {
                        width: top_w,
                        height: top_h,
                        pixels: &top_px,
                        gpu: top_gpu,
                    };
                    let bot_img = ScreenImage {
                        width: bot_w,
                        height: bot_h,
                        pixels: &bot_px,
                        gpu: bot_gpu,
                    };
                    let empty_right = ScreenImage {
                        width: 0,
                        height: 0,
                        pixels: &[],
                        gpu: None,
                    };
                    if let Err(e) = p.present(top_img, bot_img, empty_right, &Overlay::default()) {
                        log::warn!("present error: {e}");
                    }
                }
                let present_ms = t1.elapsed().as_secs_f64() * 1000.0;

                // FPS telemetry + thermal-friendly 60 FPS pacing
                fps_frames += 1;
                perf_frames += 1;
                perf_emu_ms += emu_ms;
                perf_present_ms += present_ms;
                let elapsed = fps_timer.elapsed();
                if elapsed >= Duration::from_millis(500) {
                    let fps = (fps_frames as f64) / elapsed.as_secs_f64();
                    t_fps.store((fps * 10.0) as u32, Ordering::Relaxed);
                    fps_frames = 0;
                    fps_timer = Instant::now();
                }
                let perf_elapsed = perf_timer.elapsed();
                if perf_elapsed >= Duration::from_secs(3) && perf_frames > 0 {
                    let fps = (perf_frames as f64) / perf_elapsed.as_secs_f64();
                    let avg_emu = perf_emu_ms / (perf_frames as f64);
                    let avg_pres = perf_present_ms / (perf_frames as f64);
                    let d_rec = system.recompiled_instructions.saturating_sub(last_recomp_insns);
                    let d_int = system.interpreted_instructions.saturating_sub(last_interp_insns);
                    last_recomp_insns = system.recompiled_instructions;
                    last_interp_insns = system.interpreted_instructions;
                    let tot = d_rec + d_int;
                    let aot_pct = if tot > 0 { (d_rec as f64) * 100.0 / (tot as f64) } else { 100.0 };
                    let m_insns = (tot as f64) / (perf_frames as f64 * 1_000_000.0);
                    let gpu_info = if let Some(p) = system.gpu.take_hardware_perf() {
                        let pf = perf_frames as f64;
                        format!(
                            "wait={:.2}ms({:.1}/f) wb={:.2}ms({:.1}/f) drw={:.0}/f rp={:.1}/f tup={:.1}/f tex={} pipe={}",
                            p.wait_ms / pf,
                            p.waits as f64 / pf,
                            p.wb_ms / pf,
                            p.write_backs as f64 / pf,
                            p.draws as f64 / pf,
                            p.render_passes as f64 / pf,
                            p.tex_uploads as f64 / pf,
                            p.live_textures,
                            p.live_pipelines
                        )
                    } else {
                        "sw".to_owned()
                    };
                    log::info!(
                        "PERF: {:.1} fps | emu={:.2}ms | pres={:.2}ms | {gpu_info} | ins={:.2}M/f aot={:.1}% | {}x | {:?}",
                        fps,
                        avg_emu,
                        avg_pres,
                        m_insns,
                        aot_pct,
                        system.gpu.scale(),
                        current_mode
                    );
                    perf_frames = 0;
                    perf_emu_ms = 0.0;
                    perf_present_ms = 0.0;
                    perf_timer = Instant::now();
                }

                next_frame += frame_budget;
                let now = Instant::now();
                if next_frame > now {
                    thread::sleep(next_frame - now);
                } else if now.duration_since(next_frame) > Duration::from_millis(80) {
                    next_frame = now;
                }
            }
            achievements.flush();
        })
        .ok();

    let Some(thread) = th else {
        return 0;
    };

    *slot = Some(EngineHandle {
        running,
        paused,
        force_bottom,
        fps_x10,
        hud_mode_code,
        digitter_state,
        input,
        gfx,
        surface_cmd,
        keyboard_prompt,
        achievement_toasts,
        last_error,
        thread: Some(thread),
    });
    1
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeStopGame(
    _env: JNIEnv,
    _class: JClass,
) {
    let mut slot = engine_slot().lock().unwrap();
    stop_engine_locked(&mut slot);
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSetPaused(
    _env: JNIEnv,
    _class: JClass,
    paused: jboolean,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        h.paused.store(paused != 0, Ordering::Relaxed);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSurfaceChanged(
    env: JNIEnv,
    _class: JClass,
    surface: JObject,
    width: jint,
    height: jint,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        if !surface.is_null() {
            let raw = unsafe { ANativeWindow_fromSurface(env.get_raw() as *mut c_void, surface.as_raw() as *mut c_void) };
            if let Some(w) = AndroidSurfaceWindow::from_raw(raw) {
                *h.surface_cmd.lock().unwrap() = Some(SurfaceCmd::Replace(w));
                return;
            }
        }
        *h.surface_cmd.lock().unwrap() = Some(SurfaceCmd::Resize(width.max(1) as u32, height.max(1) as u32));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSurfaceDestroyed(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        *h.surface_cmd.lock().unwrap() = Some(SurfaceCmd::Destroy);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSetInput(
    _env: JNIEnv,
    _class: JClass,
    buttons: jint,
    circle_x: jfloat,
    circle_y: jfloat,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let mut inp = h.input.lock().unwrap();
        inp.buttons = buttons as u32;
        inp.circle_x = circle_x;
        inp.circle_y = circle_y;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSetTouch(
    _env: JNIEnv,
    _class: JClass,
    active: jboolean,
    norm_x: jfloat,
    norm_y: jfloat,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let mut inp = h.input.lock().unwrap();
        inp.touch_active = active != 0;
        inp.touch_norm_x = norm_x;
        inp.touch_norm_y = norm_y;
    }
}

/// 6-slot Exploration Digivice Quick Dock:
/// 0=Digivice, 1=Items, 2=Praise, 3=Scold, 4=Sleep, 5=Map<->Digitter toggle!
#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeTapHudSlot(
    _env: JNIEnv,
    _class: JClass,
    slot_idx: jint,
) {
    let coords = match slot_idx {
        0 => (24u16, 48u16),
        1 => (24, 88),
        2 => (24, 128),
        3 => (24, 168),
        4 => (24, 208),
        5 => (294, 22), // Top-right MAP / digitter button!
        _ => return,
    };
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        h.input.lock().unwrap().synthetic_tap = Some((coords.0, coords.1, 4));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSetGraphics(
    _env: JNIEnv,
    _class: JClass,
    resolution: jint,
    aspect_mode: jint,
    hud_mode: jint,
    show_fps: jboolean,
    minimap: jboolean,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let mut g = h.gfx.lock().unwrap();
        g.0 = GfxConfig {
            resolution: (resolution as u32).clamp(1, 4),
            aspect_mode,
            hud_mode,
            show_fps: show_fps != 0,
            minimap: minimap != 0,
        };
        g.1 = true;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeStateAction(
    _env: JNIEnv,
    _class: JClass,
    is_save: jboolean,
    slot: jint,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        h.input.lock().unwrap().state_action = Some((is_save != 0, slot.clamp(0, 9) as u8));
    }
}

/// Returns packed telemetry: `(fps_x10 << 8) | ((digitter ? 1 : 0) << 4) | (bottom_mode & 0xF)`
#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeGetTelemetry(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let fps = h.fps_x10.load(Ordering::Relaxed) & 0xFFFF;
        let mode = (h.hud_mode_code.load(Ordering::Relaxed) & 0x0F) as u32;
        let dig = if h.digitter_state.load(Ordering::Relaxed) { 1u32 } else { 0u32 };
        return ((fps << 8) | (dig << 4) | mode) as jint;
    }
    0
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativePollKeyboardPrompt(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        if let Some(prompt) = h.keyboard_prompt.lock().unwrap().take() {
            return make_jstring(&env, &prompt);
        }
    }
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSubmitKeyboard(
    mut env: JNIEnv,
    _class: JClass,
    accepted: jboolean,
    text: JString,
) {
    let ans = jstr_to_string(&mut env, text);
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let btn = if accepted != 0 { 2 } else { 0 };
        h.input.lock().unwrap().keyboard_answer = Some((ans, btn));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeGetLastError(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let err = h.last_error.lock().unwrap();
        if !err.is_empty() {
            return make_jstring(&env, &err);
        }
    }
    std::ptr::null_mut()
}

/// R3 equivalent on mobile: toggles forcing the 2nd screen centered (`ScreenLayout::MergedFocus`).
#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeToggleForceBottom(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        let prev = h.force_bottom.fetch_xor(true, Ordering::Relaxed);
        return if !prev { 1 } else { 0 };
    }
    0
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeSetForceBottom(
    _env: JNIEnv,
    _class: JClass,
    force: jboolean,
) {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        h.force_bottom.store(force != 0, Ordering::Relaxed);
    }
}

/// Pops the next unlocked achievement toast as JSON (or null if none pending).
#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativePollAchievementToast(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    if let Some(h) = engine_slot().lock().unwrap().as_ref() {
        if let Some(json) = h.achievement_toasts.lock().unwrap().pop_front() {
            return make_jstring(&env, &json);
        }
    }
    std::ptr::null_mut()
}

/// Returns the full Project Re:Code achievements catalog + unlock progress as JSON.
#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeGetAchievementsJson(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    spanish: jboolean,
) -> jstring {
    let dir = jstr_to_string(&mut env, data_dir);
    let json = zakuro_core::achievements::export_catalog_json(&PathBuf::from(dir), spanish != 0);
    make_jstring(&env, &json)
}

// ---------------- Native Save Editor JNI (d00.bin..d02.bin) ----------------

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeGetSaveCatalogJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = zakuro_core::save_editor::export_catalog_json();
    make_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeGetSaveSlotsJson(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
) -> jstring {
    let dir = jstr_to_string(&mut env, data_dir);
    let json = zakuro_core::save_editor::export_slots_json(&PathBuf::from(dir));
    make_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeLoadSaveSlotJson(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    slot_index: jint,
) -> jstring {
    let dir = jstr_to_string(&mut env, data_dir);
    let msg = match zakuro_core::save_editor::load_slot_json(&PathBuf::from(dir), slot_index.max(0) as usize) {
        Ok(json) => format!("OK:{json}"),
        Err(e) => format!("ERR:{e}"),
    };
    make_jstring(&env, &msg)
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeApplySaveSlotJson(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    slot_index: jint,
    json: JString,
) -> jstring {
    let dir = jstr_to_string(&mut env, data_dir);
    let payload = jstr_to_string(&mut env, json);
    let msg = match zakuro_core::save_editor::apply_slot_json(
        &PathBuf::from(dir),
        slot_index.max(0) as usize,
        &payload,
    ) {
        Ok(()) => "OK".to_owned(),
        Err(e) => format!("ERR:{e}"),
    };
    make_jstring(&env, &msg)
}

// ---------------- Native .recode Mod Manager & ROM Variant JNI ----------------

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeDetectRomVariant(
    mut env: JNIEnv,
    _class: JClass,
    rom_path: JString,
) -> jstring {
    let p = jstr_to_string(&mut env, rom_path);
    let variant = mods::detect_rom_variant(&PathBuf::from(p));
    make_jstring(&env, &variant)
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeInstallRecodeMod(
    mut env: JNIEnv,
    _class: JClass,
    pkg_path: JString,
    mods_dir: JString,
) -> jstring {
    init_logging("");
    let pkg = jstr_to_string(&mut env, pkg_path);
    let mdir = jstr_to_string(&mut env, mods_dir);
    let msg = match mods::install_recode_package(&PathBuf::from(pkg), &PathBuf::from(mdir)) {
        Ok(id) => format!("OK:{id}"),
        Err(e) => format!("ERR:{e}"),
    };
    make_jstring(&env, &msg)
}

#[no_mangle]
pub extern "system" fn Java_com_projectrecode_app_NativeBridge_nativeStageMods(
    mut env: JNIEnv,
    _class: JClass,
    rom_path: JString,
    mods_dir: JString,
    data_dir: JString,
    enabled_csv: JString,
) -> jstring {
    init_logging("");
    let rom = jstr_to_string(&mut env, rom_path);
    let mdir = jstr_to_string(&mut env, mods_dir);
    let ddir = jstr_to_string(&mut env, data_dir);
    let csv = jstr_to_string(&mut env, enabled_csv);
    let ids: Vec<String> = csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let msg = match mods::stage_enabled_mods(&PathBuf::from(rom), &PathBuf::from(mdir), &PathBuf::from(ddir), &ids) {
        Ok(ok) => format!("OK:{ok}"),
        Err(e) => format!("ERR:{e}"),
    };
    make_jstring(&env, &msg)
}
