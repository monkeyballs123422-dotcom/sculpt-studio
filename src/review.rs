use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::mesh::Mesh;

pub struct Entry {
    pub hash: u64,
    pub score: i32,
    pub time: u64,
    pub preview: String,
}

/// The record of every time the model was rendered and judged.
pub struct ReviewFile {
    pub entries: Vec<Entry>,
}

impl ReviewFile {
    pub fn load(path: &Path) -> Self {
        let mut entries = Vec::new();
        if let Ok(text) = fs::read_to_string(path) {
            for line in text.lines() {
                let mut parts = line.split_whitespace();
                if parts.next() != Some("entry") {
                    continue;
                }
                let hash = parts.next().and_then(|v| v.parse().ok());
                let score = parts.next().and_then(|v| v.parse().ok());
                let time = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                let preview = parts.next().unwrap_or("").to_string();
                if let (Some(hash), Some(score)) = (hash, score) {
                    entries.push(Entry {
                        hash,
                        score,
                        time,
                        preview,
                    });
                }
            }
        }
        Self { entries }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut out = String::from("SCULPT-REVIEW 1\n");
        for entry in &self.entries {
            out.push_str(&format!(
                "entry {} {} {} {}\n",
                entry.hash, entry.score, entry.time, entry.preview
            ));
        }
        fs::write(path, out)
    }
}

pub fn review_path(model: &Path) -> PathBuf {
    let mut name = model.file_name().unwrap_or_default().to_os_string();
    name.push(".review");
    model.with_file_name(name)
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A stable fingerprint of the geometry, so a review cannot back an older model.
pub fn model_hash(mesh: &Mesh) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for value in mesh.positions.iter().flat_map(|p| [p.x, p.y, p.z]) {
        for byte in value.to_bits().to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    for tri in &mesh.indices {
        for index in tri {
            hash ^= *index as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

pub struct Verdict {
    pub ok: bool,
    pub lines: Vec<String>,
}

/// The gate. It refuses a model that was not looked at, twice, from two
/// different versions of the work.
pub fn judge(model: &Path, mesh: &Mesh, score: i32, uv: bool, texture: bool) -> Verdict {
    let hash = model_hash(mesh);
    let file = ReviewFile::load(&review_path(model));
    let mut lines = Vec::new();

    let same: Vec<&Entry> = file.entries.iter().filter(|e| e.hash == hash).collect();
    let distinct: std::collections::HashSet<u64> = file.entries.iter().map(|e| e.hash).collect();

    let viewed = same.len() >= 2;
    let revised = distinct.len() >= 2;
    let scored = score >= 85;
    let exists = model.exists();
    let preview = same.last().map(|e| e.preview.clone()).unwrap_or_default();
    let preview_ok = !preview.is_empty() && Path::new(&preview).exists();

    if !exists {
        lines.push("the model file is missing".to_string());
    }
    if !revised {
        lines.push(
            "this file has one version only in its review record. Edit this file in place, then review again. If you renamed the model, keep one work file."
                .to_string(),
        );
    }
    if !viewed {
        lines.push(format!(
            "this exact model was reviewed {} time(s). It must be reviewed twice.",
            same.len()
        ));
    }
    if !preview_ok {
        lines.push("no preview picture is linked to this review. Run review again.".to_string());
    }
    if !scored {
        lines.push(format!("score is {score}, it must be 85 or more"));
    }
    if !uv {
        lines.push(
            "the mesh has no UV map. Run `unwrap --method box`, then `paint` before you hand it in."
                .to_string(),
        );
    }
    if !texture {
        lines.push("there is no texture picture next to the model. Run `paint` so the work has real colour.".to_string());
    }

    let ok = exists && revised && viewed && preview_ok && scored && uv && texture;
    if ok {
        lines.push(format!("accepted: score {score}, reviewed {} times", same.len()));
    } else {
        lines.push("refused. Look at the preview, write down what is wrong, fix it, review again.".to_string());
    }
    Verdict { ok, lines }
}
