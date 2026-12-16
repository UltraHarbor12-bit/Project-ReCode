//! Re-exports the shared pure-Rust Project Re:Code `.recode` Mod Manager from `zakuro-core`
//! so Android, Linux, and Windows stay 100% synced with zero duplicated logic.

pub use zakuro_core::recode_mods::{
    detect_rom_variant,
    install_recode_package,
    stage_enabled_mods,
};
