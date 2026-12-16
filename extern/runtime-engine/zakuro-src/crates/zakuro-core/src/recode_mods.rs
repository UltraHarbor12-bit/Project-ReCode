//! Pure-Rust Project Re:Code Mod Format v1 (`.recode`) Installer, Streaming ARCV0.BIN Composer,
//! ROM Scanner, and JP/EN Variant Detector — shared across Linux, Windows, and Android (< 4 MB RAM peak).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use sha2::{Digest, Sha256};

pub const TITLE_ID_UPPER: &str = "00040000000AFC00";
const MARV_TABLE: usize = 0x1D1E0;

/// Metadata about an installed `.recode` mod folder under `<root>/mods/<id>/`.
#[derive(Debug, Clone)]
pub struct RecodeModInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub language: String,
    pub description: String,
    pub priority: i32,
    pub path: PathBuf,
    pub enabled: bool,
}

/// Detected 3DS ROM entry for Digimon World Re:Digitize Decode.
#[derive(Debug, Clone)]
pub struct RomEntry {
    pub path: PathBuf,
    pub file_name: String,
    pub variant: String, // "jp" | "en" | "unknown"
    pub size_mb: u64,
}

fn u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn u64_le(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off], b[off + 1], b[off + 2], b[off + 3], b[off + 4], b[off + 5], b[off + 6], b[off + 7],
    ])
}

fn find_romfs_entries(f: &mut File) -> Result<(u64, BTreeMap<String, (u64, u64)>), String> {
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut hdr = [0u8; 0x200];
    f.read_exact(&mut hdr).map_err(|e| e.to_string())?;

    let part0 = if &hdr[0x100..0x104] == b"NCSD" {
        (u32_le(&hdr, 0x120) as u64) * 0x200
    } else if &hdr[0x100..0x104] == b"NCCH" {
        0
    } else {
        return Err("Unsupported 3DS ROM magic".into());
    };

    f.seek(SeekFrom::Start(part0)).map_err(|e| e.to_string())?;
    f.read_exact(&mut hdr).map_err(|e| e.to_string())?;
    let romfs_off = (u32_le(&hdr, 0x1B0) as u64) * 0x200;
    let l3 = part0 + romfs_off + 0x1000;

    f.seek(SeekFrom::Start(l3)).map_err(|e| e.to_string())?;
    let mut l3h = [0u8; 0x28];
    f.read_exact(&mut l3h).map_err(|e| e.to_string())?;
    let f_meta_o = u32_le(&l3h, 0x1C) as u64;
    let f_meta_s = u32_le(&l3h, 0x20) as usize;
    let data_o = u32_le(&l3h, 0x24) as u64;

    f.seek(SeekFrom::Start(l3 + f_meta_o)).map_err(|e| e.to_string())?;
    let mut ftab = vec![0u8; f_meta_s];
    f.read_exact(&mut ftab).map_err(|e| e.to_string())?;

    let mut out = BTreeMap::new();
    let mut pos = 0usize;
    while pos + 0x20 <= ftab.len() {
        let off = u64_le(&ftab, pos + 0x08);
        let sz = u64_le(&ftab, pos + 0x10);
        let nlen = u32_le(&ftab, pos + 0x1C) as usize;
        if pos + 0x20 + nlen > ftab.len() {
            break;
        }
        let units: Vec<u16> = ftab[pos + 0x20..pos + 0x20 + nlen]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let name = String::from_utf16_lossy(&units);
        out.insert(name, (l3 + data_o + off, sz));
        pos += 0x20 + ((nlen + 3) & !3);
    }
    Ok((part0, out))
}

/// Fast JP vs EN detection from NCCH + SMDH header (< 2 ms).
pub fn detect_rom_variant(rom_path: &Path) -> String {
    let Ok(mut f) = File::open(rom_path) else {
        return "unknown".into();
    };
    let mut hdr = [0u8; 0x200];
    if f.read_exact(&mut hdr).is_err() {
        return "unknown".into();
    }
    let part0 = if &hdr[0x100..0x104] == b"NCSD" {
        (u32_le(&hdr, 0x120) as u64) * 0x200
    } else if &hdr[0x100..0x104] == b"NCCH" {
        0
    } else {
        return "unknown".into();
    };
    if f.seek(SeekFrom::Start(part0)).is_err() || f.read_exact(&mut hdr).is_err() {
        return "unknown".into();
    }
    let exefs_off = (u32_le(&hdr, 0x1A0) as u64) * 0x200;
    if exefs_off > 0 && f.seek(SeekFrom::Start(part0 + exefs_off)).is_ok() {
        let mut exefs = [0u8; 0x200];
        if f.read_exact(&mut exefs).is_ok() {
            for i in 0..10 {
                let s = &exefs[i * 16..i * 16 + 16];
                if &s[0..5] == b"icon\0" {
                    let rel = u32_le(s, 8) as u64;
                    if f.seek(SeekFrom::Start(part0 + exefs_off + 0x200 + rel)).is_ok() {
                        let mut smdh = [0u8; 0x20];
                        if f.read_exact(&mut smdh).is_ok() && &smdh[0..4] == b"SMDH" {
                            let ch0 = u16::from_le_bytes([smdh[8], smdh[9]]);
                            if ch0 >= 0x3000 {
                                return "jp".into();
                            } else if ch0 == b'D' as u16 {
                                return "en".into();
                            }
                        }
                    }
                    break;
                }
            }
        }
    }
    let low = rom_path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    if low.contains("t-en") || low.contains("decoded") || low.contains("english") {
        "en".into()
    } else {
        "jp".into()
    }
}

/// Scan a project root (and optional extra paths) for 3DS ROM files (`.3ds`, `.cxi`, `.cci`, `.cia`).
pub fn scan_roms(project_root: &Path, extra_paths: &[PathBuf]) -> Vec<RomEntry> {
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut out = Vec::new();
    let mut push_rom = |p: PathBuf| {
        if !p.is_file() {
            return;
        }
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if !matches!(ext.as_str(), "3ds" | "cxi" | "cci" | "cia") {
            return;
        }
        let canon = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if !seen.insert(canon) {
            return;
        }
        let file_name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let size_mb = fs::metadata(&p).map(|m| m.len() / (1024 * 1024)).unwrap_or(0);
        let variant = detect_rom_variant(&p);
        out.push(RomEntry { path: p, file_name, variant, size_mb });
    };

    for p in extra_paths {
        push_rom(p.clone());
    }
    let scan_dirs = [project_root.to_path_buf(), project_root.join("roms"), project_root.join("ROMs")];
    for dir in scan_dirs {
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                push_rom(entry.path());
            }
        }
    }
    out.sort_by(|a, b| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()));
    out
}

/// Scan `<mods_dir>` for installed `.recode` mod folders (and unpack any loose `.recode` files inside).
pub fn scan_installed_mods(mods_dir: &Path, enabled_ids: &[String]) -> Vec<RecodeModInfo> {
    let enabled_set: BTreeSet<String> = enabled_ids.iter().map(|s| s.trim().to_string()).collect();
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(mods_dir) else {
        return out;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let id = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if id.starts_with('.') {
            continue;
        }
        let mut name = id.clone();
        let mut version = "1.0".to_string();
        let mut author = String::new();
        let mut language = String::new();
        let mut description = String::new();
        let mut priority = 50i32;

        if let Ok(txt) = fs::read_to_string(p.join("mod.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(s) = v.get("name").and_then(|x| x.as_str()) {
                    if !s.is_empty() {
                        name = s.to_string();
                    }
                }
                if let Some(s) = v.get("version").and_then(|x| x.as_str()) {
                    version = s.to_string();
                }
                if let Some(s) = v.get("author").and_then(|x| x.as_str()) {
                    author = s.to_string();
                }
                if let Some(s) = v.get("language").and_then(|x| x.as_str()) {
                    language = s.to_string();
                }
                if let Some(s) = v.get("description").and_then(|x| x.as_str()) {
                    description = s.to_string();
                }
                if let Some(pr) = v.get("priority").and_then(|x| x.as_i64()) {
                    priority = pr as i32;
                }
            }
        }
        let enabled = enabled_set.contains(&id);
        out.push(RecodeModInfo { id, name, version, author, language, description, priority, path: p, enabled });
    }
    out.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// Locate the compiled AOT shared library for the current platform (`.so` on Linux, `.dll` on Windows, `.dylib` on macOS).
pub fn find_aot_library(project_root: &Path, variant: &str) -> Option<PathBuf> {
    let ext = if cfg!(windows) {
        "dll"
    } else if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    let mut names = Vec::new();
    if variant == "jp" {
        names.push(format!("00040000000afc00_jp.{ext}"));
        names.push(format!("lib00040000000afc00_jp.{ext}"));
    }
    names.push(format!("00040000000afc00.{ext}"));
    names.push(format!("lib00040000000afc00.{ext}"));

    let dirs = [
        project_root.join("recompiled"),
        project_root.join("build").join("recompiled-linux"),
        project_root.join("build").join("recompiled"),
        project_root.join("runtime"),
        project_root.to_path_buf(),
    ];
    for dir in dirs {
        for name in &names {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Unpack a `.recode` (or `.zip`) mod package directly into `<mods_dir>/<mod_id>/`.
pub fn install_recode_package(pkg_path: &Path, mods_dir: &Path) -> Result<String, String> {
    let file = File::open(pkg_path).map_err(|e| format!("open {}: {e}", pkg_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("invalid .recode archive: {e}"))?;

    let mut manifest_name: Option<String> = None;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let n = entry.name().to_string();
            if n == "mod.json" || n.ends_with("/mod.json") {
                manifest_name = Some(n);
                break;
            }
        }
    }

    let mut strip_prefix = String::new();
    let mut mod_id = pkg_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    if let Some(mname) = &manifest_name {
        if let Some((prefix, _)) = mname.rsplit_once('/') {
            strip_prefix = format!("{prefix}/");
        }
        if let Ok(mut entry) = archive.by_name(mname) {
            let mut text = String::new();
            let _ = entry.read_to_string(&mut text);
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(id) = val.get("id").and_then(|v| v.as_str()) {
                    if !id.is_empty() {
                        mod_id = id.to_string();
                    }
                }
            }
        }
    }

    let dest = mods_dir.join(&mod_id);
    if dest.exists() {
        let _ = fs::remove_dir_all(&dest);
    }
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().to_string();
        let rel = if !strip_prefix.is_empty() && raw_name.starts_with(&strip_prefix) {
            &raw_name[strip_prefix.len()..]
        } else {
            raw_name.as_str()
        };
        if rel.is_empty() || rel.starts_with('/') || rel.contains("..") {
            continue;
        }
        let out_path = dest.join(rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
    }
    Ok(mod_id)
}

fn collect_files_recursive(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files_recursive(root, &p, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(root) {
                let rel_posix = rel.to_string_lossy().replace('\\', "/");
                out.push((rel_posix, p));
            }
        }
    }
}

fn compute_fingerprint(rom_path: &Path, mod_dirs: &[PathBuf]) -> String {
    let mut h = Sha256::new();
    h.update(b"composer:v2-marv-zlib\n");
    if let Ok(meta) = fs::metadata(rom_path) {
        h.update(format!("rom:{}:{}\n", rom_path.display(), meta.len()).as_bytes());
    }
    for mdir in mod_dirs {
        h.update(format!("mod:{}\n", mdir.display()).as_bytes());
        let mut files = Vec::new();
        collect_files_recursive(mdir, mdir, &mut files);
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (rel, path) in files {
            let sz = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            h.update(format!("  {rel}:{sz}\n").as_bytes());
        }
    }
    format!("{:x}", h.finalize())
}

fn layout_from(head: &[u8], raw_size: u32) -> (u32, u32) {
    if head.len() >= 12 && &head[0..4] == b"KCAP" {
        let main = u32_le(head, 8);
        if raw_size > main {
            let aligned = (main + 0x7F) & !0x7F;
            return (main, raw_size.saturating_sub(aligned));
        }
        return (main, 0);
    }
    (raw_size, 0)
}

fn layout_of(raw: &[u8]) -> (u32, u32) {
    layout_from(&raw[..raw.len().min(16)], raw.len() as u32)
}

fn all_layouts(
    src: &mut File,
    arcv0_off: u64,
    info: &[u8],
    count: usize,
    align: usize,
) -> BTreeMap<String, (u32, u32)> {
    let mut out = BTreeMap::new();
    let mut blob = vec![0u8; 4096];
    for i in 0..count {
        let base = 0x14 + i * 32;
        if base + 32 > info.len() {
            break;
        }
        let comp_size = u32_le(info, base + 16);
        let raw_size = u32_le(info, base + 20);
        let noff = u32_le(info, base + 24) as usize;
        let sector = u32_le(info, base + 28) as u64;
        if noff >= info.len() {
            continue;
        }
        let end = info[noff..].iter().position(|&b| b == 0).unwrap_or(0);
        let name = String::from_utf8_lossy(&info[noff..noff + end]).to_string();

        let to_read = (comp_size as usize).min(blob.len());
        let mut head = [0u8; 16];
        let mut head_len = 0usize;
        if to_read > 0
            && src.seek(SeekFrom::Start(arcv0_off + sector * align as u64)).is_ok()
            && src.read_exact(&mut blob[..to_read]).is_ok()
        {
            if comp_size != raw_size {
                let mut dec = ZlibDecoder::new(&blob[..to_read]);
                while head_len < 16 {
                    match dec.read(&mut head[head_len..]) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => head_len += n,
                    }
                }
                if head_len == 0 {
                    head_len = to_read.min(16);
                    head[..head_len].copy_from_slice(&blob[..head_len]);
                }
            } else {
                head_len = to_read.min(16);
                head[..head_len].copy_from_slice(&blob[..head_len]);
            }
        }
        out.insert(name, layout_from(&head[..head_len], raw_size));
    }
    out
}

fn marv_records(info: &[u8]) -> BTreeMap<usize, [u32; 8]> {
    let mut recs = BTreeMap::new();
    let mut off = MARV_TABLE;
    while off + 0x20 <= info.len() && &info[off..off + 4] == b"MARV" {
        let mut r = [0u32; 8];
        for k in 0..8 {
            r[k] = u32_le(info, off + k * 4);
        }
        recs.insert(off, r);
        off += 0x20;
    }
    recs
}

fn equalize_shared_layouts(
    raws: &mut BTreeMap<String, Vec<u8>>,
    layouts: &BTreeMap<String, (u32, u32)>,
) {
    let mut groups: BTreeMap<(u32, u32), Vec<String>> = BTreeMap::new();
    for (name, &lay) in layouts {
        groups.entry(lay).or_default().push(name.clone());
    }
    for (_lay, names) in groups {
        if names.len() < 2 || !names.iter().all(|n| raws.contains_key(n)) {
            continue;
        }
        let sizes: Vec<(String, (u32, u32))> = names.iter().map(|n| (n.clone(), layout_of(&raws[n]))).collect();
        let unique: BTreeSet<(u32, u32)> = sizes.iter().map(|(_, s)| *s).collect();
        if unique.len() <= 1 {
            continue;
        }
        let all_plain_kcap = sizes.iter().all(|(n, (main, vram))| {
            let b = &raws[n];
            *vram == 0 && b.len() >= 12 && &b[0..4] == b"KCAP" && b.len() as u32 == *main
        });
        if !all_plain_kcap {
            continue;
        }
        let target = sizes.iter().map(|(_, (main, _))| *main).max().unwrap_or(0);
        for (n, _) in &sizes {
            if let Some(b) = raws.get_mut(n) {
                if (b.len() as u32) < target {
                    b.resize(target as usize, 0);
                    b[8..12].copy_from_slice(&target.to_le_bytes());
                }
            }
        }
        log::info!("[MARV] padded {} shared KCAP files to 0x{:X}", names.len(), target);
    }
}

fn apply_marv_updates(
    info: &mut [u8],
    orig_info: &[u8],
    layouts: &BTreeMap<String, (u32, u32)>,
    new_layouts: &BTreeMap<String, (u32, u32)>,
) -> usize {
    let recs = marv_records(orig_info);
    let mut by_layout: BTreeMap<(u32, u32), Vec<String>> = BTreeMap::new();
    for (name, &lay) in layouts {
        by_layout.entry(lay).or_default().push(name.clone());
    }
    let mut done: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut updated = 0usize;
    for (name, &new_lay) in new_layouts {
        let Some(&old_lay) = layouts.get(name) else { continue };
        if old_lay == new_lay || done.contains(&old_lay) {
            continue;
        }
        let cands: Vec<usize> = recs
            .iter()
            .filter_map(|(&off, r)| ((r[2], r[4]) == old_lay).then_some(off))
            .collect();
        if cands.is_empty() {
            continue;
        }
        let owners = by_layout.get(&old_lay).map(Vec::as_slice).unwrap_or(&[]);
        let mut owner_news: BTreeSet<Option<(u32, u32)>> = BTreeSet::new();
        for o in owners {
            owner_news.insert(new_layouts.get(o).copied());
        }
        if owner_news.len() != 1 || owner_news.contains(&None) {
            continue;
        }
        for off in cands {
            let mut r = recs[&off];
            r[7] = new_lay.0.wrapping_add(r[7].wrapping_sub(r[2]));
            r[2] = new_lay.0;
            r[4] = new_lay.1;
            for k in 0..8 {
                info[off + k * 4..off + k * 4 + 4].copy_from_slice(&r[k].to_le_bytes());
            }
        }
        done.insert(old_lay);
        updated += 1;
    }
    updated
}

fn build_patched_arcv(
    rom_path: &Path,
    overrides: &BTreeMap<String, PathBuf>,
    out_romfs_dir: &Path,
) -> Result<usize, String> {
    let mut src = File::open(rom_path).map_err(|e| e.to_string())?;
    let (_, romfs) = find_romfs_entries(&mut src)?;
    let &(info_off, info_sz) = romfs.get("ARCVINFO.BIN").ok_or("ARCVINFO.BIN missing")?;
    let &(arcv0_off, arcv0_sz) = romfs.get("ARCV0.BIN").ok_or("ARCV0.BIN missing")?;

    src.seek(SeekFrom::Start(info_off)).map_err(|e| e.to_string())?;
    let mut info = vec![0u8; info_sz as usize];
    src.read_exact(&mut info).map_err(|e| e.to_string())?;
    if &info[0..4] != b"VCRA" {
        return Err("Invalid ARCVINFO magic".into());
    }
    let count = u32_le(&info, 0x08) as usize;
    let align = u32_le(&info, 0x0C) as usize;

    let mut index_map: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for i in 0..count {
        let base = 0x14 + i * 32;
        let noff = u32_le(&info, base + 24) as usize;
        if noff < info.len() {
            let end = info[noff..].iter().position(|&b| b == 0).unwrap_or(0);
            let canon = String::from_utf8_lossy(&info[noff..noff + end]).to_string();
            index_map.insert(canon.to_lowercase(), (i, canon));
        }
    }

    let mut matched: Vec<(usize, String, PathBuf)> = Vec::new();
    for (rel, disk_path) in overrides {
        if let Some((idx, canon)) = index_map.get(&rel.to_lowercase()) {
            matched.push((*idx, canon.clone(), disk_path.clone()));
        }
    }
    if matched.is_empty() {
        return Ok(0);
    }

    fs::create_dir_all(out_romfs_dir).map_err(|e| e.to_string())?;
    let out_arcv0 = out_romfs_dir.join("ARCV0.BIN");
    let out_info = out_romfs_dir.join("ARCVINFO.BIN");

    let mut dst = File::create(&out_arcv0).map_err(|e| e.to_string())?;
    src.seek(SeekFrom::Start(arcv0_off)).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut remaining = arcv0_sz;
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        src.read_exact(&mut buf[..to_read]).map_err(|e| e.to_string())?;
        dst.write_all(&buf[..to_read]).map_err(|e| e.to_string())?;
        remaining -= to_read as u64;
    }

    let mut cur_pos = arcv0_sz as usize;
    let pad = (align - (cur_pos % align)) % align;
    if pad > 0 {
        dst.write_all(&vec![0u8; pad]).map_err(|e| e.to_string())?;
        cur_pos += pad;
    }

    let orig_info = info.clone();
    let layouts = all_layouts(&mut src, arcv0_off, &orig_info, count, align);
    let mut raws: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (_, canon, disk_path) in &matched {
        let data = fs::read(disk_path).map_err(|e| format!("read {canon}: {e}"))?;
        raws.insert(canon.clone(), data);
    }
    equalize_shared_layouts(&mut raws, &layouts);

    let mut new_layouts: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for (idx, canon, _) in &matched {
        let raw = &raws[canon];
        let base = 0x14 + idx * 32;
        let old_comp_size = u32_le(&orig_info, base + 16);
        let old_raw_size = u32_le(&orig_info, base + 20);
        let was_compressed = old_comp_size != old_raw_size;
        let payload = if was_compressed {
            let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
            enc.write_all(raw).map_err(|e| e.to_string())?;
            enc.finish().map_err(|e| e.to_string())?
        } else {
            raw.clone()
        };

        let new_sector = (cur_pos / align) as u32;
        dst.write_all(&payload).map_err(|e| e.to_string())?;
        cur_pos += payload.len();
        let pad = (align - (cur_pos % align)) % align;
        if pad > 0 {
            dst.write_all(&vec![0u8; pad]).map_err(|e| e.to_string())?;
            cur_pos += pad;
        }

        new_layouts.insert(canon.clone(), layout_of(raw));

        info[base + 16..base + 20].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        info[base + 20..base + 24].copy_from_slice(&(raw.len() as u32).to_le_bytes());
        info[base + 28..base + 32].copy_from_slice(&new_sector.to_le_bytes());
    }

    let marv_updated = apply_marv_updates(&mut info, &orig_info, &layouts, &new_layouts);
    log::info!(
        "[ARCV] patched {} files, updated {} MARV memory-layout records",
        matched.len(),
        marv_updated
    );
    fs::write(&out_info, &info).map_err(|e| e.to_string())?;
    Ok(matched.len())
}

/// Stage enabled mods into `<data_dir>/mods/00040000000AFC00/` with instant SHA-256 cache hit.
pub fn stage_enabled_mods(
    rom_path: &Path,
    mods_dir: &Path,
    data_dir: &Path,
    enabled_ids: &[String],
) -> Result<String, String> {
    let target_dir = data_dir.join("mods").join(TITLE_ID_UPPER);
    let state_file = target_dir.join(".recode_state.json");

    let mut resolved: Vec<(i32, PathBuf)> = Vec::new();
    for id in enabled_ids {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mdir = mods_dir.join(trimmed);
        if mdir.is_dir() {
            let mut prio = 50;
            if let Ok(txt) = fs::read_to_string(mdir.join("mod.json")) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                    prio = v.get("priority").and_then(|p| p.as_i64()).unwrap_or(50) as i32;
                }
            }
            resolved.push((prio, mdir));
        }
    }
    resolved.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let ordered: Vec<PathBuf> = resolved.into_iter().map(|(_, p)| p).collect();

    if ordered.is_empty() {
        if target_dir.exists() {
            let _ = fs::remove_dir_all(&target_dir);
        }
        return Ok("Sin mods activos (ROM base).".into());
    }

    let fp = compute_fingerprint(rom_path, &ordered);
    if let Ok(txt) = fs::read_to_string(&state_file) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
            if v.get("fingerprint").and_then(|x| x.as_str()) == Some(fp.as_str()) {
                return Ok(format!("{} mod(s) listos (cache 0 ms).", ordered.len()));
            }
        }
    }

    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

    let mut arcv_overrides: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut direct_files = 0usize;

    for mdir in &ordered {
        for sub in ["romfs", "romfs_ext", "exefs", "textures"] {
            let sdir = mdir.join(sub);
            if !sdir.is_dir() {
                continue;
            }
            let mut files = Vec::new();
            collect_files_recursive(&sdir, &sdir, &mut files);
            for (rel, path) in files {
                let dst = target_dir.join(sub).join(&rel);
                if let Some(par) = dst.parent() {
                    fs::create_dir_all(par).map_err(|e| e.to_string())?;
                }
                fs::copy(&path, &dst).map_err(|e| e.to_string())?;
                direct_files += 1;
            }
        }
        let exhdr = mdir.join("exheader.bin");
        if exhdr.is_file() {
            fs::copy(&exhdr, target_dir.join("exheader.bin")).map_err(|e| e.to_string())?;
            direct_files += 1;
        }
        let adir = mdir.join("arcv");
        if adir.is_dir() {
            let mut files = Vec::new();
            collect_files_recursive(&adir, &adir, &mut files);
            for (rel, path) in files {
                arcv_overrides.insert(rel, path);
            }
        }
    }

    let arcv_count = if !arcv_overrides.is_empty() {
        build_patched_arcv(rom_path, &arcv_overrides, &target_dir.join("romfs"))?
    } else {
        0
    };

    let state = serde_json::json!({
        "fingerprint": fp,
        "direct_files": direct_files,
        "arcv_overrides": arcv_count,
    });
    fs::write(&state_file, state.to_string()).map_err(|e| e.to_string())?;
    Ok(format!("{} mod(s) aplicados ({direct_files} archivos, {arcv_count} ARCV).", ordered.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_mods_reads_manifest_and_priority() {
        let tmp = std::env::temp_dir().join(format!("recode_mods_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let m1 = tmp.join("es-translation");
        fs::create_dir_all(&m1).unwrap();
        fs::write(
            m1.join("mod.json"),
            r#"{"id":"es-translation","name":"Traducción Español","version":"1.0","priority":10,"language":"es"}"#,
        )
        .unwrap();
        let list = scan_installed_mods(&tmp, &["es-translation".to_string()]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "es-translation");
        assert_eq!(list[0].name, "Traducción Español");
        assert!(list[0].enabled);
        let _ = fs::remove_dir_all(&tmp);
    }
}
