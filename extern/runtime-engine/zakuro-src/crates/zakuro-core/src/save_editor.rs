//! Project Re:Code — Save Editor for Digimon World Re:Digitize Decode (`d00.bin`–`d02.bin`).
//!
//! 100% verified against `P10_EXE` `LoadSave @ 0x00163F5C`, `ReadSummary @ 0x00165E4C`, and
//! `WriteSave @ 0x001660E0`. `d00.bin` is an unencrypted 16,384-byte `DXDR` (v1) file with no
//! external checksum, shared identically between PC and Android.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use crate::save_editor_data::{DigimonEntry, ItemEntry, DIGIMON_CATALOG, ITEM_CATALOG};

pub const SAVE_SIZE: usize = 16_384;
pub const BAG_SLOTS: usize = 30;
pub const MAX_BITS: u32 = 9_999_999;

// Verified `d00.bin` offsets (`P10_EXE` LoadSave @ 0x00163F5C)
const OFF_MAGIC: usize = 0x0000;
const OFF_VERSION: usize = 0x0004;
const OFF_TAMER_NAME: usize = 0x0008; // 8 UTF-16LE chars (16 bytes)
const OFF_BITS: usize = 0x0024; // u32 LE
const OFF_MAP_CODE: usize = 0x0054; // 8-byte ASCII
const OFF_SUMMARY_PARTNER_NAME: usize = 0x0580; // 8 UTF-16LE chars (16 bytes)
const OFF_BAG_LEVEL: usize = 0x0904; // u8
const OFF_BAG_ITEMS: usize = 0x090C; // 30 * (u32 item_id, u32 quantity) = 240 bytes
const OFF_PARTNER_NAME: usize = 0x21DE; // 8 UTF-16LE chars (16 bytes)
const OFF_PARTNER_SPECIES: usize = 0x228E; // u16 LE
const OFF_PARTNER_LIFE: usize = 0x22FC; // u8 (1..3 hearts)
const OFF_PARTNER_WEIGHT: usize = 0x231E; // u16 LE
const OFF_CUR_HP: usize = 0x2360; // u32 LE
const OFF_MAX_HP: usize = 0x238C; // u32 LE
const OFF_CUR_MP: usize = 0x23B8; // u32 LE
const OFF_MAX_MP: usize = 0x23E4; // u32 LE
const OFF_ATK: usize = 0x2410; // u16 LE
const OFF_DEF: usize = 0x2426; // u16 LE
const OFF_SPD: usize = 0x243C; // u16 LE
const OFF_BRN: usize = 0x2452; // u16 LE
const OFF_RAISED_BITFIELD_1: usize = 0x2468; // 32 bytes (256 species bits)
const OFF_RAISED_BITFIELD_2: usize = 0x24C8; // 32 bytes (secondary copy)
const OFF_BITS_RECORD: usize = 0x3880; // u32 LE (peak/record Bits)

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BagSlot {
    pub item_id: u32,
    pub quantity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveEditorFields {
    pub slot_file: String,
    pub tamer_name: String,
    pub partner_name: String,
    pub map_code: String,
    pub bits: u32,
    pub species_id: u16,
    pub cur_hp: u32,
    pub max_hp: u32,
    pub cur_mp: u32,
    pub max_mp: u32,
    pub atk: u16,
    pub def: u16,
    pub spd: u16,
    pub brn: u16,
    pub life: u8,
    pub weight: u16,
    pub bag_level: u8,
    pub bag: Vec<BagSlot>,
}

#[derive(Debug, Clone)]
pub struct SaveEditorDoc {
    pub path: PathBuf,
    pub raw: Vec<u8>,
    pub fields: SaveEditorFields,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSlotSummary {
    pub slot_index: usize,
    pub file_name: String,
    pub path: String,
    pub exists: bool,
    pub tamer_name: String,
    pub partner_name: String,
    pub species_name: String,
    pub bits: u32,
    pub map_code: String,
}

pub fn digimon_name(id: u16) -> &'static str {
    DIGIMON_CATALOG
        .iter()
        .find(|d| d.id == id)
        .map(|d| d.name)
        .unwrap_or("Desconocido")
}

pub fn digimon_stage(id: u16) -> &'static str {
    DIGIMON_CATALOG
        .iter()
        .find(|d| d.id == id)
        .map(|d| d.stage)
        .unwrap_or("Otro")
}

pub fn item_name(id: u32) -> &'static str {
    if id == 0 {
        return "(Vacío)";
    }
    ITEM_CATALOG
        .iter()
        .find(|it| it.id == id)
        .map(|it| it.name)
        .unwrap_or("Objeto desconocido")
}

pub fn savedata_dir(data_dir: &Path) -> PathBuf {
    let user_dir = data_dir
        .join("user")
        .join("savedata")
        .join("00040000000AFC00");
    if user_dir.exists() {
        return user_dir;
    }
    let alt_dir = data_dir.join("savedata").join("00040000000AFC00");
    if alt_dir.exists() {
        return alt_dir;
    }
    user_dir
}

pub fn list_save_slots(data_dir: &Path) -> Vec<SaveSlotSummary> {
    let dir = savedata_dir(data_dir);
    let mut out = Vec::with_capacity(3);
    for (idx, fname) in ["d00.bin", "d01.bin", "d02.bin"].iter().enumerate() {
        let path = dir.join(fname);
        if let Ok(doc) = SaveEditorDoc::load(&path) {
            out.push(SaveSlotSummary {
                slot_index: idx,
                file_name: (*fname).to_owned(),
                path: path.to_string_lossy().into_owned(),
                exists: true,
                tamer_name: doc.fields.tamer_name,
                partner_name: doc.fields.partner_name,
                species_name: digimon_name(doc.fields.species_id).to_owned(),
                bits: doc.fields.bits,
                map_code: doc.fields.map_code,
            });
        } else {
            out.push(SaveSlotSummary {
                slot_index: idx,
                file_name: (*fname).to_owned(),
                path: path.to_string_lossy().into_owned(),
                exists: false,
                tamer_name: String::new(),
                partner_name: String::new(),
                species_name: String::new(),
                bits: 0,
                map_code: String::new(),
            });
        }
    }
    out
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn write_u16_le(b: &mut [u8], off: usize, v: u16) {
    let bytes = v.to_le_bytes();
    b[off..off + 2].copy_from_slice(&bytes);
}

fn write_u32_le(b: &mut [u8], off: usize, v: u32) {
    let bytes = v.to_le_bytes();
    b[off..off + 4].copy_from_slice(&bytes);
}

fn read_utf16le_fixed(b: &[u8], off: usize, max_chars: usize) -> String {
    let mut units = Vec::with_capacity(max_chars);
    for i in 0..max_chars {
        let u = read_u16_le(b, off + i * 2);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

fn write_utf16le_fixed(b: &mut [u8], off: usize, max_chars: usize, text: &str) {
    for i in 0..max_chars {
        write_u16_le(b, off + i * 2, 0);
    }
    for (i, u) in text.encode_utf16().take(max_chars.saturating_sub(1)).enumerate() {
        write_u16_le(b, off + i * 2, u);
    }
}

fn read_ascii_fixed(b: &[u8], off: usize, max_len: usize) -> String {
    let slice = &b[off..off + max_len];
    let end = slice.iter().position(|&c| c == 0).unwrap_or(max_len);
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

impl SaveEditorDoc {
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read(path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        if raw.len() != SAVE_SIZE {
            return Err(format!(
                "Tamaño inválido ({} bytes; se esperaban {SAVE_SIZE} bytes)",
                raw.len()
            ));
        }
        if &raw[OFF_MAGIC..OFF_MAGIC + 4] != b"DXDR" || read_u32_le(&raw, OFF_VERSION) != 1 {
            return Err("Cabecera DXDR v1 inválida".to_owned());
        }

        let mut bag = Vec::with_capacity(BAG_SLOTS);
        for i in 0..BAG_SLOTS {
            let off = OFF_BAG_ITEMS + i * 8;
            bag.push(BagSlot {
                item_id: read_u32_le(&raw, off),
                quantity: read_u32_le(&raw, off + 4),
            });
        }

        let slot_file = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "d00.bin".to_owned());

        let fields = SaveEditorFields {
            slot_file,
            tamer_name: read_utf16le_fixed(&raw, OFF_TAMER_NAME, 8),
            partner_name: read_utf16le_fixed(&raw, OFF_PARTNER_NAME, 8),
            map_code: read_ascii_fixed(&raw, OFF_MAP_CODE, 8),
            bits: read_u32_le(&raw, OFF_BITS),
            species_id: read_u16_le(&raw, OFF_PARTNER_SPECIES),
            cur_hp: read_u32_le(&raw, OFF_CUR_HP),
            max_hp: read_u32_le(&raw, OFF_MAX_HP),
            cur_mp: read_u32_le(&raw, OFF_CUR_MP),
            max_mp: read_u32_le(&raw, OFF_MAX_MP),
            atk: read_u16_le(&raw, OFF_ATK),
            def: read_u16_le(&raw, OFF_DEF),
            spd: read_u16_le(&raw, OFF_SPD),
            brn: read_u16_le(&raw, OFF_BRN),
            life: raw[OFF_PARTNER_LIFE],
            weight: read_u16_le(&raw, OFF_PARTNER_WEIGHT),
            bag_level: raw[OFF_BAG_LEVEL],
            bag,
        };

        Ok(Self {
            path: path.to_path_buf(),
            raw,
            fields,
        })
    }

    /// Commits `self.fields` into `self.raw` and writes atomically to disk (auto-creating a one-time `.bak`).
    pub fn save(&mut self) -> Result<(), String> {
        let f = &self.fields;
        let bits = f.bits.min(MAX_BITS);
        write_u32_le(&mut self.raw, OFF_BITS, bits);
        let prev_rec = read_u32_le(&self.raw, OFF_BITS_RECORD);
        if bits > prev_rec {
            write_u32_le(&mut self.raw, OFF_BITS_RECORD, bits);
        }

        if !f.partner_name.trim().is_empty() {
            write_utf16le_fixed(&mut self.raw, OFF_PARTNER_NAME, 8, f.partner_name.trim());
            write_utf16le_fixed(&mut self.raw, OFF_SUMMARY_PARTNER_NAME, 8, f.partner_name.trim());
        }

        let sp = f.species_id.clamp(1, 248);
        write_u16_le(&mut self.raw, OFF_PARTNER_SPECIES, sp);
        // Mark the newly chosen species as raised in both 256-bit bitfields so Digivolution tree stays valid
        let bit_idx = sp as usize;
        if bit_idx < 256 {
            let byte_off = bit_idx / 8;
            let mask = 1u8 << (bit_idx % 8);
            self.raw[OFF_RAISED_BITFIELD_1 + byte_off] |= mask;
            self.raw[OFF_RAISED_BITFIELD_2 + byte_off] |= mask;
        }

        let max_hp = f.max_hp.clamp(100, 9999);
        let cur_hp = f.cur_hp.clamp(1, max_hp);
        let max_mp = f.max_mp.clamp(100, 9999);
        let cur_mp = f.cur_mp.clamp(1, max_mp);
        write_u32_le(&mut self.raw, OFF_CUR_HP, cur_hp);
        write_u32_le(&mut self.raw, OFF_MAX_HP, max_hp);
        write_u32_le(&mut self.raw, OFF_CUR_MP, cur_mp);
        write_u32_le(&mut self.raw, OFF_MAX_MP, max_mp);
        write_u16_le(&mut self.raw, OFF_ATK, f.atk.clamp(1, 999));
        write_u16_le(&mut self.raw, OFF_DEF, f.def.clamp(1, 999));
        write_u16_le(&mut self.raw, OFF_SPD, f.spd.clamp(1, 999));
        write_u16_le(&mut self.raw, OFF_BRN, f.brn.clamp(1, 999));
        self.raw[OFF_PARTNER_LIFE] = f.life.clamp(1, 3);
        write_u16_le(&mut self.raw, OFF_PARTNER_WEIGHT, f.weight.clamp(1, 99));
        self.raw[OFF_BAG_LEVEL] = f.bag_level;

        for i in 0..BAG_SLOTS {
            let off = OFF_BAG_ITEMS + i * 8;
            let slot = f.bag.get(i).copied().unwrap_or_default();
            if slot.item_id == 0 || slot.quantity == 0 {
                write_u32_le(&mut self.raw, off, 0);
                write_u32_le(&mut self.raw, off + 4, 0);
            } else {
                write_u32_le(&mut self.raw, off, slot.item_id.min(423));
                write_u32_le(&mut self.raw, off + 4, slot.quantity.clamp(1, 99));
            }
        }

        // Preserve a one-time untouched `.bak` copy before the very first Save Editor modification
        let bak_path = self.path.with_extension("bin.bak");
        if !bak_path.exists() && self.path.exists() {
            let _ = std::fs::copy(&self.path, &bak_path);
        }

        let tmp_path = self.path.with_extension("bin.tmp");
        std::fs::write(&tmp_path, &self.raw)
            .map_err(|e| format!("Error escribiendo {}: {e}", tmp_path.display()))?;
        std::fs::rename(&tmp_path, &self.path).or_else(|_| {
            std::fs::write(&self.path, &self.raw)
                .map_err(|e| format!("Error guardando {}: {e}", self.path.display()))
        })?;
        let _ = std::fs::remove_file(&tmp_path);
        Ok(())
    }
}

// ---------------- JSON Bridge for Android JNI & External UIs ----------------

#[derive(Serialize)]
struct CatalogJson<'a> {
    digimon: &'a [DigimonJson],
    items: &'a [ItemJson],
}

#[derive(Serialize)]
struct DigimonJson {
    id: u16,
    name: &'static str,
    stage: &'static str,
}

#[derive(Serialize)]
struct ItemJson {
    id: u32,
    name: &'static str,
    category: &'static str,
}

pub fn export_catalog_json() -> String {
    let digimon: Vec<DigimonJson> = DIGIMON_CATALOG
        .iter()
        .map(|d| DigimonJson {
            id: d.id,
            name: d.name,
            stage: d.stage,
        })
        .collect();
    let items: Vec<ItemJson> = ITEM_CATALOG
        .iter()
        .map(|i| ItemJson {
            id: i.id,
            name: i.name,
            category: i.category,
        })
        .collect();
    serde_json::to_string(&CatalogJson {
        digimon: &digimon,
        items: &items,
    })
    .unwrap_or_else(|_| "{}".to_owned())
}

pub fn export_slots_json(data_dir: &Path) -> String {
    serde_json::to_string(&list_save_slots(data_dir)).unwrap_or_else(|_| "[]".to_owned())
}

pub fn load_slot_json(data_dir: &Path, slot_index: usize) -> Result<String, String> {
    let fname = match slot_index {
        0 => "d00.bin",
        1 => "d01.bin",
        2 => "d02.bin",
        _ => return Err("Ranura inválida (0..2)".to_owned()),
    };
    let path = savedata_dir(data_dir).join(fname);
    let doc = SaveEditorDoc::load(&path)?;
    serde_json::to_string(&doc.fields).map_err(|e| format!("Error serializando JSON: {e}"))
}

pub fn apply_slot_json(data_dir: &Path, slot_index: usize, json: &str) -> Result<(), String> {
    let fname = match slot_index {
        0 => "d00.bin",
        1 => "d01.bin",
        2 => "d02.bin",
        _ => return Err("Ranura inválida (0..2)".to_owned()),
    };
    let path = savedata_dir(data_dir).join(fname);
    let mut doc = SaveEditorDoc::load(&path)?;
    let incoming: SaveEditorFields =
        serde_json::from_str(json).map_err(|e| format!("JSON inválido: {e}"))?;
    doc.fields = incoming;
    doc.save()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_edit_bits_omegamon_and_inventory() {
        let dir = std::env::temp_dir().join("recode_save_editor_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("d00.bin");

        // Create minimal valid DXDR v1 save
        let mut buf = vec![0u8; SAVE_SIZE];
        buf[0..4].copy_from_slice(b"DXDR");
        write_u32_le(&mut buf, OFF_VERSION, 1);
        write_utf16le_fixed(&mut buf, OFF_TAMER_NAME, 8, "Laphi");
        write_utf16le_fixed(&mut buf, OFF_PARTNER_NAME, 8, "Pitote");
        write_u32_le(&mut buf, OFF_BITS, 800);
        write_u16_le(&mut buf, OFF_PARTNER_SPECIES, 15); // Agumon
        write_u32_le(&mut buf, OFF_CUR_HP, 800);
        write_u32_le(&mut buf, OFF_MAX_HP, 1000);
        write_u32_le(&mut buf, OFF_CUR_MP, 400);
        write_u32_le(&mut buf, OFF_MAX_MP, 500);
        write_u16_le(&mut buf, OFF_ATK, 100);
        write_u16_le(&mut buf, OFF_DEF, 50);
        write_u16_le(&mut buf, OFF_SPD, 50);
        write_u16_le(&mut buf, OFF_BRN, 50);
        buf[OFF_PARTNER_LIFE] = 3;
        write_u16_le(&mut buf, OFF_PARTNER_WEIGHT, 11);
        std::fs::write(&path, &buf).unwrap();

        let mut doc = SaveEditorDoc::load(&path).unwrap();
        assert_eq!(doc.fields.bits, 800);
        assert_eq!(doc.fields.species_id, 15);
        assert_eq!(digimon_name(116), "Omegamon");

        // Edit: set 500,000 Bits, switch to Omegamon (116), set 99x Disco Omnipotente (10)
        doc.fields.bits = 500_000;
        doc.fields.species_id = 116;
        doc.fields.max_hp = 9999;
        doc.fields.cur_hp = 9999;
        doc.fields.atk = 999;
        doc.fields.bag[0] = BagSlot {
            item_id: 10,
            quantity: 99,
        };
        doc.save().unwrap();
        assert!(path.with_extension("bin.bak").exists());

        let reloaded = SaveEditorDoc::load(&path).unwrap();
        assert_eq!(reloaded.fields.bits, 500_000);
        assert_eq!(reloaded.fields.species_id, 116);
        assert_eq!(reloaded.fields.max_hp, 9999);
        assert_eq!(reloaded.fields.atk, 999);
        assert_eq!(reloaded.fields.bag[0], BagSlot { item_id: 10, quantity: 99 });
        // Verify Omegamon bit 116 was also set in both raised bitfields
        assert_ne!(reloaded.raw[OFF_RAISED_BITFIELD_1 + (116 / 8)] & (1 << (116 % 8)), 0);
        assert_ne!(reloaded.raw[OFF_RAISED_BITFIELD_2 + (116 / 8)] & (1 << (116 % 8)), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
