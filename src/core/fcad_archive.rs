#![cfg_attr(not(test), allow(dead_code))]

use super::types::{HardwareItem, MaterialItem, ProjectRecord, UserCabinetTemplate};
use serde::{Deserialize, Serialize};

const FCAD_MAGIC: &str = "FCAD1";
const CHECKSUM_PREFIX: &str = "CHECKSUM:";

/// Portable `.fcad` project archive bundling the full project, material & hardware
/// snapshots, and user-defined parametric cabinet templates into a single checksummed file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FcadArchive {
    pub format_version: u32,
    pub furnicad_version: String,
    pub exported_at: String,
    pub project: ProjectRecord,
    pub materials: Vec<MaterialItem>,
    pub hardware: Vec<HardwareItem>,
    #[serde(default)]
    pub user_templates: Vec<UserCabinetTemplate>,
}

/// Deterministic 64-bit FNV-1a checksum over raw bytes, returned as 16-char lowercase hex.
pub fn fnv1a_64_hex(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", hash)
}

/// Serializes an `FcadArchive` into portable `.fcad` bytes with magic header and FNV-1a checksum:
/// `FCAD1\nCHECKSUM:<fnv1a_hex>\n<pretty_json>`
pub fn export_fcad_bytes(archive: &FcadArchive) -> Result<Vec<u8>, String> {
    let json = serde_json::to_string_pretty(archive)
        .map_err(|e| format!("Failed to serialize FcadArchive JSON: {}", e))?;
    let checksum = fnv1a_64_hex(json.as_bytes());
    let header = format!("{}\n{}{}\n", FCAD_MAGIC, CHECKSUM_PREFIX, checksum);
    let mut out = Vec::with_capacity(header.len() + json.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(json.as_bytes());
    Ok(out)
}

/// Validates the `.fcad` magic header (`FCAD1`) and FNV-1a checksum, then deserializes `FcadArchive`.
pub fn import_fcad_bytes(bytes: &[u8]) -> Result<FcadArchive, String> {
    let first_nl = bytes
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| "Invalid .fcad archive: missing magic header line".to_string())?;
    let magic_line = std::str::from_utf8(&bytes[..first_nl])
        .map_err(|_| "Invalid .fcad archive: non-UTF8 header".to_string())?
        .trim_end_matches('\r');
    if magic_line != FCAD_MAGIC {
        return Err(format!(
            "Unsupported .fcad magic header '{}' (expected '{}')",
            magic_line, FCAD_MAGIC
        ));
    }

    let rest = &bytes[first_nl + 1..];
    let second_nl = rest
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| "Invalid .fcad archive: missing checksum line".to_string())?;
    let checksum_line = std::str::from_utf8(&rest[..second_nl])
        .map_err(|_| "Invalid .fcad archive: non-UTF8 checksum line".to_string())?
        .trim_end_matches('\r');
    let expected_hex = checksum_line
        .strip_prefix(CHECKSUM_PREFIX)
        .ok_or_else(|| "Invalid .fcad archive: missing CHECKSUM: prefix".to_string())?
        .trim()
        .to_ascii_lowercase();

    let payload = &rest[second_nl + 1..];
    let actual_hex = fnv1a_64_hex(payload);
    if actual_hex != expected_hex {
        return Err(format!(
            "Corrupted .fcad archive: checksum mismatch (expected {}, got {})",
            expected_hex, actual_hex
        ));
    }

    let archive: FcadArchive = serde_json::from_slice(payload)
        .map_err(|e| format!("Failed to deserialize .fcad JSON payload: {}", e))?;
    Ok(archive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::types::{gen_id, CabinetCategory};
    use crate::db::database::AppDatabase;

    #[test]
    fn test_fcad_archive_roundtrip_and_checksum_validation() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_fcad_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open db");

        let tpl_cab = create_cabinet_from_preset(
            "tpl_cab_1",
            CabinetCategory::Wardrobe,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let tpl = UserCabinetTemplate {
            id: "utpl_1".into(),
            name: "Custom Sliding Wardrobe".into(),
            category_label: "Wardrobe".into(),
            notes: "Workshop favorite".into(),
            cabinet: tpl_cab,
            created_at: "2026-12-29".into(),
        };

        let archive = FcadArchive {
            format_version: 1,
            furnicad_version: "5.0.0".into(),
            exported_at: "2026-12-29T12:00:00Z".into(),
            project: db.projects[0].clone(),
            materials: db.materials.clone(),
            hardware: db.hardware.clone(),
            user_templates: vec![tpl],
        };

        let bytes = export_fcad_bytes(&archive).expect("export fcad bytes");
        assert!(bytes.starts_with(b"FCAD1\nCHECKSUM:"));

        let restored = import_fcad_bytes(&bytes).expect("import valid fcad bytes");
        assert_eq!(restored.format_version, 1);
        assert_eq!(restored.furnicad_version, "5.0.0");
        assert_eq!(restored.project.code, archive.project.code);
        assert_eq!(restored.materials.len(), archive.materials.len());
        assert_eq!(restored.hardware.len(), archive.hardware.len());
        assert_eq!(restored.user_templates.len(), 1);
        assert_eq!(restored.user_templates[0].name, "Custom Sliding Wardrobe");

        // Corrupt a single payload byte and ensure checksum verification rejects it
        let mut tampered = bytes.clone();
        let last_idx = tampered.len() - 2;
        tampered[last_idx] ^= 0x01;
        let err = import_fcad_bytes(&tampered).expect_err("tampered payload must fail checksum");
        assert!(err.contains("checksum mismatch"), "unexpected error: {}", err);

        // Bad magic header must fail
        let bad_magic = b"FCAD9\nCHECKSUM:0000000000000000\n{}";
        let err2 = import_fcad_bytes(bad_magic).expect_err("wrong magic must fail");
        assert!(err2.contains("Unsupported .fcad magic"));

        let _ = std::fs::remove_file(&tmp_db);
    }
}
