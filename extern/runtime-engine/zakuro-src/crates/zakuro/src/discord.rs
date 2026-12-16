//! Discord Rich Presence for Digimon World Re:Digitize Decode (Project Re:Code).
//!
//! Shows the current zone ("Ciudad File (Entrada Sur)") and what the player is doing, in the
//! language of the game being played: Japanese (original ROM), English (Operation Decoded) or
//! Spanish (Project Re:Code `es-translation` mod).
//!
//! * The launcher writes `<data>/discord_presence.toml` (enabled, application id, language, zone table).
//! * The current map code (e.g. `tow01`) is read from guest RAM at `0x004FB6DC`: the buffer the game
//!   copies into `map/%s.res` / `map/text/%s_text.pack` when it loads a map (P10_EXE `0x002C0B40`).
//! * Zone names come from `assets/discord/zones.toml` (built from each `map/<code>.res` name id and
//!   LanguageKeep `btx_14`, by `tools/discord/build_zone_table.py`).
//! * Talking to Discord happens on its own thread over the local IPC pipe/socket, so a missing or
//!   hung Discord never stalls a frame. Nothing is sent more than once every 15 seconds.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use zakuro_gpu::BottomMode;

use crate::Memory;

/// guest address of the current map code (7 ASCII chars + NUL)
const MAP_CODE_ADDR: u32 = 0x004F_B6DC;
/// how often the game state is sampled (frames)
const SAMPLE_EVERY: u32 = 60;
/// Discord accepts 5 activity updates per 20 s; stay well below
const MIN_SEND_INTERVAL: Duration = Duration::from_secs(15);
const RECONNECT_INTERVAL: Duration = Duration::from_secs(20);

#[derive(Deserialize, Default, Clone)]
struct Config {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    application_id: String,
    /// "jp", "en" or "es"
    #[serde(default = "default_language")]
    language: String,
    /// absolute path of zones.toml (falls back to ./assets/discord/zones.toml)
    #[serde(default)]
    zones_file: String,
    /// small text under the game name, e.g. "Traducción al español (Project Re:Code)"
    #[serde(default)]
    edition: String,
    #[serde(default = "default_large_image")]
    large_image: String,
}

fn default_language() -> String {
    "en".into()
}

fn default_large_image() -> String {
    "recode_logo".into()
}

#[derive(Deserialize, Default)]
struct ZoneFile {
    #[serde(default)]
    zones: HashMap<String, Zone>,
}

#[derive(Deserialize, Default, Clone)]
struct Zone {
    #[serde(default)]
    jp: Option<String>,
    #[serde(default)]
    en: Option<String>,
    #[serde(default)]
    es: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Default, Debug)]
struct Activity {
    details: String,
    state: String,
    small_image: String,
}

struct Shared {
    wanted: Mutex<(Option<Activity>, bool)>, // (latest activity, stop)
    wake: Condvar,
}

pub struct Presence {
    config: Config,
    zones: HashMap<String, Zone>,
    shared: Arc<Shared>,
    frames: u32,
    last: Option<Activity>,
    last_zone: Option<String>,
}

impl Presence {
    /// Starts the presence thread when `<data>/discord_presence.toml` enables it.
    pub fn start(data_dir: Option<&Path>) -> Option<Presence> {
        let path = data_dir.map(|d| d.join("discord_presence.toml")).unwrap_or_else(|| PathBuf::from("data/discord_presence.toml"));
        let text = std::fs::read_to_string(&path).ok()?;
        let config: Config = match toml::from_str(&text) {
            Ok(c) => c,
            Err(e) => {
                log::warn!("discord: {} is not valid: {e}", path.display());
                return None;
            }
        };
        let id = config.application_id.trim();
        if !config.enabled || id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let zones_path = if config.zones_file.is_empty() {
            PathBuf::from("assets/discord/zones.toml")
        } else {
            PathBuf::from(&config.zones_file)
        };
        let zones = std::fs::read_to_string(&zones_path)
            .ok()
            .and_then(|t| toml::from_str::<ZoneFile>(&t).ok())
            .map(|z| z.zones)
            .unwrap_or_default();
        log::info!("discord: rich presence on ({} zones, language {})", zones.len(), config.language);

        let shared = Arc::new(Shared { wanted: Mutex::new((None, false)), wake: Condvar::new() });
        let thread_shared = shared.clone();
        let thread_config = config.clone();
        let started = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        thread::Builder::new()
            .name("discord-presence".into())
            .spawn(move || worker(thread_config, thread_shared, started))
            .ok()?;
        Some(Presence { config, zones, shared, frames: 0, last: None, last_zone: None })
    }

    /// Called once per shown frame. Cheap: reads 8 bytes of guest RAM once a second.
    pub fn frame(&mut self, memory: &mut Memory, mode: BottomMode) {
        self.frames = self.frames.wrapping_add(1);
        if self.frames % SAMPLE_EVERY != 0 {
            return;
        }
        let code = read_map_code(memory);
        let zone = code.as_deref().and_then(|c| self.zone_name(c));
        if zone.is_some() {
            self.last_zone = zone.clone();
        }
        let lang = self.config.language.as_str();
        let (state, small) = mode_text(lang, mode);
        let details = match (&zone, &self.last_zone) {
            (Some(z), _) => z.clone(),
            // menus/battles keep showing where the player is
            (None, Some(z)) if code.is_some() => z.clone(),
            _ => title_text(lang).to_string(),
        };
        let activity = Activity { details, state: state.to_string(), small_image: small.to_string() };
        if self.last.as_ref() != Some(&activity) {
            self.last = Some(activity.clone());
            let mut wanted = self.shared.wanted.lock().unwrap();
            wanted.0 = Some(activity);
            self.shared.wake.notify_one();
        }
    }

    fn zone_name(&self, code: &str) -> Option<String> {
        let z = self.zones.get(code)?;
        let pick = match self.config.language.as_str() {
            "jp" => z.jp.clone().or_else(|| z.en.clone()),
            "es" => z.es.clone().or_else(|| z.en.clone()),
            _ => z.en.clone(),
        };
        pick.filter(|s| !s.is_empty())
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        let mut wanted = self.shared.wanted.lock().unwrap();
        wanted.1 = true;
        self.shared.wake.notify_one();
    }
}

fn read_map_code(memory: &mut Memory) -> Option<String> {
    if !memory.is_readable(MAP_CODE_ADDR, 8) {
        return None;
    }
    let mut buf = [0u8; 8];
    memory.read_bytes(MAP_CODE_ADDR, &mut buf);
    let len = buf.iter().position(|&b| b == 0)?;
    if !(4..=7).contains(&len) {
        return None;
    }
    let code = &buf[..len];
    if code.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_') && code[0].is_ascii_lowercase() {
        Some(String::from_utf8_lossy(code).into_owned())
    } else {
        None
    }
}

fn title_text(lang: &str) -> &'static str {
    match lang {
        "jp" => "タイトル画面",
        "es" => "En el menú principal",
        _ => "On the title screen",
    }
}

/// (state line, small image key)
fn mode_text(lang: &str, mode: BottomMode) -> (&'static str, &'static str) {
    let i = match lang {
        "jp" => 0,
        "es" => 2,
        _ => 1,
    };
    let pick = |t: [&'static str; 3]| t[i];
    match mode {
        BottomMode::Combat => (pick(["バトル中", "In battle", "En combate"]), "battle"),
        BottomMode::Items => (pick(["アイテムを使用中", "Using items", "Usando objetos"]), "items"),
        BottomMode::Digivice => (pick(["デジヴァイスを確認中", "Checking the Digivice", "En el Digivice"]), "digivice"),
        BottomMode::CenterMenu => (pick(["メニュー", "In a menu", "En un menú"]), "menu"),
        BottomMode::Other => (pick(["イベント中", "In an activity", "En una actividad"]), "activity"),
        _ => (pick(["探索中", "Exploring", "Explorando"]), "explore"),
    }
}

// ---------------------------------------------------------------------------
// IPC worker
// ---------------------------------------------------------------------------

trait Pipe: Read + Write + Send {}
impl<T: Read + Write + Send> Pipe for T {}

fn connect() -> Option<Box<dyn Pipe>> {
    for n in 0..10 {
        #[cfg(windows)]
        {
            let path = format!(r"\\.\pipe\discord-ipc-{n}");
            if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&path) {
                return Some(Box::new(f));
            }
        }
        #[cfg(unix)]
        {
            let dirs = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
                .iter()
                .filter_map(|v| std::env::var(v).ok())
                .chain(std::iter::once("/tmp".to_string()));
            for dir in dirs {
                for sub in ["", "app/com.discordapp.Discord/", "snap.discord/"] {
                    let path = format!("{dir}/{sub}discord-ipc-{n}");
                    if let Ok(s) = std::os::unix::net::UnixStream::connect(&path) {
                        return Some(Box::new(s));
                    }
                }
            }
        }
    }
    None
}

fn send(pipe: &mut dyn Pipe, op: u32, payload: &str) -> std::io::Result<()> {
    let mut frame = Vec::with_capacity(8 + payload.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload.as_bytes());
    pipe.write_all(&frame)?;
    pipe.flush()
}

fn recv(pipe: &mut dyn Pipe) -> std::io::Result<(u32, String)> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;
    let op = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    if len > 1 << 20 {
        return Err(std::io::Error::other("discord: oversized frame"));
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body)?;
    Ok((op, String::from_utf8_lossy(&body).into_owned()))
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' | '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Discord requires 2..=128 characters per text field
fn field(s: &str) -> String {
    let mut t: String = s.chars().take(128).collect();
    while t.chars().count() < 2 {
        t.push(' ');
    }
    esc(&t)
}

fn activity_json(cfg: &Config, a: &Activity, started: u64, nonce: u64) -> String {
    let edition = if cfg.edition.is_empty() { "Project Re:Code".to_string() } else { cfg.edition.clone() };
    format!(
        concat!(
            r#"{{"cmd":"SET_ACTIVITY","nonce":"{nonce}","args":{{"pid":{pid},"activity":{{"#,
            r#""details":"{details}","state":"{state}","timestamps":{{"start":{start}}},"#,
            r#""assets":{{"large_image":"{large}","large_text":"{edition}","small_image":"{small}","small_text":"{state}"}}}}}}}}"#
        ),
        nonce = nonce,
        pid = std::process::id(),
        details = field(&a.details),
        state = field(&a.state),
        start = started,
        large = esc(&cfg.large_image),
        edition = field(&edition),
        small = esc(&a.small_image),
    )
}

fn worker(cfg: Config, shared: Arc<Shared>, started: u64) {
    let mut pipe: Option<Box<dyn Pipe>> = None;
    let mut last_try = Instant::now() - RECONNECT_INTERVAL;
    let mut last_sent: Option<Instant> = None;
    let mut sent: Option<Activity> = None;
    let mut nonce: u64 = 1;
    loop {
        // wait for a new activity, the rate limit or a reconnect attempt
        let (activity, stop) = {
            let guard = shared.wanted.lock().unwrap();
            let (guard, _) = shared.wake.wait_timeout(guard, Duration::from_secs(5)).unwrap();
            (guard.0.clone(), guard.1)
        };
        if stop {
            if let Some(p) = pipe.as_mut() {
                let clear = format!(r#"{{"cmd":"SET_ACTIVITY","nonce":"{nonce}","args":{{"pid":{}}}}}"#, std::process::id());
                let _ = send(p.as_mut(), 1, &clear);
            }
            return;
        }
        let Some(activity) = activity else { continue };
        if sent.as_ref() == Some(&activity) {
            continue;
        }
        if last_sent.is_some_and(|t| t.elapsed() < MIN_SEND_INTERVAL) {
            continue; // retried on the next wake-up
        }
        if pipe.is_none() {
            if last_try.elapsed() < RECONNECT_INTERVAL {
                continue;
            }
            last_try = Instant::now();
            let Some(mut p) = connect() else { continue };
            let hello = format!(r#"{{"v":1,"client_id":"{}"}}"#, esc(cfg.application_id.trim()));
            let ok = send(p.as_mut(), 0, &hello).is_ok() && matches!(recv(p.as_mut()), Ok((1, ref body)) if body.contains("READY"));
            if !ok {
                log::info!("discord: handshake refused (is the Application ID right?)");
                continue;
            }
            log::info!("discord: connected");
            pipe = Some(p);
        }
        let p = pipe.as_mut().unwrap();
        nonce += 1;
        let json = activity_json(&cfg, &activity, started, nonce);
        let ok = send(p.as_mut(), 1, &json).is_ok() && recv(p.as_mut()).is_ok();
        if ok {
            sent = Some(activity);
            last_sent = Some(Instant::now());
        } else {
            log::info!("discord: connection lost, will retry");
            pipe = None;
        }
    }
}
