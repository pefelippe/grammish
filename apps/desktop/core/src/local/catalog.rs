//! The models the app can download, checked by hash, and which one fits
//! this computer. Picked with the eval (eval/RESULTS.md).

use serde::Serialize;

pub const CATALOG_VERSION: &str = "2026-12-05";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ModelEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    /// RAM the computer should have for this model to run well.
    pub min_ram_gb: u64,
    pub license: &'static str,
}

pub const MODELS: [ModelEntry; 2] = [
    ModelEntry {
        id: "qwen3-4b-2507-q4km",
        name: "Qwen3 4B (Q4_K_M)",
        file: "Qwen_Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/Qwen_Qwen3-4B-Instruct-2507-GGUF/resolve/main/Qwen_Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
        sha256: "2fde00ce69dd4899c70d020845e2638353015bba0fdf161b3eb965f2bca4464e",
        bytes: 2_497_280_736,
        min_ram_gb: 12,
        license: "Apache-2.0",
    },
    ModelEntry {
        id: "qwen3-1.7b-q4km",
        name: "Qwen3 1.7B (Q4_K_M)",
        file: "Qwen_Qwen3-1.7B-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/Qwen_Qwen3-1.7B-GGUF/resolve/main/Qwen_Qwen3-1.7B-Q4_K_M.gguf",
        sha256: "72c5c3cb38fa32d5256e2fe30d03e7a64c6c79e668ad84057e3bd66e250b24fb",
        bytes: 1_282_439_584,
        min_ram_gb: 0,
        license: "Apache-2.0",
    },
];

/// Speech models for meetings (whisper.cpp, multilingual: pt-BR needs it).
/// The base model writes the live captions: about 1 s for a phrase on a
/// 6-core CPU. The small one transcribes each finished phrase again for the
/// notes, where nobody waits.
pub const WHISPER_LIVE: ModelEntry = ModelEntry {
    id: "whisper-base-q5_1",
    name: "Whisper base (Q5_1)",
    file: "ggml-base-q5_1.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin",
    sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
    bytes: 59_707_625,
    min_ram_gb: 0,
    license: "MIT",
};

pub const WHISPER_NOTES: ModelEntry = ModelEntry {
    id: "whisper-small-q5_1",
    name: "Whisper small (Q5_1)",
    file: "ggml-small-q5_1.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
    sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    bytes: 190_085_487,
    min_ram_gb: 0,
    license: "MIT",
};

pub const WHISPER_MODELS: [&ModelEntry; 2] = [&WHISPER_LIVE, &WHISPER_NOTES];

pub fn by_id(id: &str) -> Option<&'static ModelEntry> {
    MODELS.iter().find(|m| m.id == id)
}

/// Total RAM in GB.
pub fn total_ram_gb() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.total_memory() / 1_073_741_824
}

/// The best model for this much RAM: the first one that fits.
pub fn recommended(ram_gb: u64) -> &'static ModelEntry {
    MODELS.iter().find(|m| ram_gb >= m.min_ram_gb).unwrap_or(&MODELS[MODELS.len() - 1])
}

/// Threads for generation: the physical cores, leaving one for the person.
pub fn threads() -> usize {
    let cores = sysinfo::System::new().physical_core_count().unwrap_or(4);
    cores.saturating_sub(1).clamp(1, 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_by_ram() {
        assert_eq!(recommended(16).id, "qwen3-4b-2507-q4km");
        assert_eq!(recommended(8).id, "qwen3-1.7b-q4km");
        assert!(total_ram_gb() > 0);
        assert!(threads() >= 1);
    }
}
