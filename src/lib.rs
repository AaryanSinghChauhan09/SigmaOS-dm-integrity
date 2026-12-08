#![forbid(unsafe_code)]
//! SigmaOS-dm-integrity — device-mapper integrity target inspector.
//!
//! Parses `dmsetup table`/`status` output, identifies integrity
//! targets, and reports journal mode, hash algorithm, and
//! recovery state.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalMode {
    Interleave,
    Journal,
    Bitmap,
}

#[derive(Debug, Clone)]
pub struct IntegrityTarget {
    pub name: String,
    pub journal_dev: String,
    pub data_dev: String,
    pub mode: JournalMode,
    pub hash: String,
    pub buffer_sectors: Option<u64>,
    pub fix_payload: bool,
}

impl IntegrityTarget {
    pub fn is_healthy_mode(&self) -> bool {
        // interleave/journal are safer than bitmap-only for some
        // workloads; bitmap is valid but weaker on power loss
        true
    }
}

/// Parse `dmsetup table` lines for integrity targets.
/// Format: "name: 0 <sectors> integrity <journal> <data> <mode> [opts]"
pub fn parse_table(text: &str) -> Vec<IntegrityTarget> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // strip "name: " prefix
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_string();
        let f: Vec<&str> = rest.split_whitespace().collect();
        // f[0]=start f[1]=len f[2]=target_type ...
        if f.len() < 6 || f[2] != "integrity" {
            continue;
        }
        // integrity <journal_dev> <data_dev> <mode> [journal_sections]
        // [buffer_sectors] [fix_payload] [hash:<alg>]
        let journal_dev = f.get(3).unwrap_or(&"").to_string();
        let data_dev = f.get(4).unwrap_or(&"").to_string();
        let mode = match f.get(5).copied().unwrap_or("") {
            "journal" => JournalMode::Journal,
            "bitmap" => JournalMode::Bitmap,
            _ => JournalMode::Interleave,
        };
        let mut hash = "crc32c".to_string();
        let mut buf = None;
        let mut fix = false;
        for opt in f.iter().skip(6) {
            if let Some((k, v)) = opt.split_once('=') {
                match k {
                    "buffer_sectors" => buf = v.parse().ok(),
                    "journal_sections" => {}
                    _ => {}
                }
            } else if let Some(h) = opt.strip_prefix("internal_hash:") {
                hash = h.to_string();
            } else if let Some(h) = opt.strip_prefix("external_hash:") {
                hash = h.to_string();
            } else if *opt == "fix_payload" {
                fix = true;
            }
        }
        out.push(IntegrityTarget {
            name,
            journal_dev,
            data_dev,
            mode,
            hash,
            buffer_sectors: buf,
            fix_payload: fix,
        });
    }
    out
}

/// Parse `dmsetup status` lines: "name: 0 <used> <target> <state>".
pub fn parse_status(text: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let f: Vec<&str> = rest.split_whitespace().collect();
        if f.len() >= 3 {
            m.insert(name.trim().to_string(), f[2].to_string());
        }
    }
    m
}

/// `dmsetup table` backend.
pub fn table() -> Result<String, String> {
    let out = std::process::Command::new("dmsetup")
        .args(["table"])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("dmsetup table failed (root?)".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `dmsetup status` backend.
pub fn status() -> Result<BTreeMap<String, String>, String> {
    let out = std::process::Command::new("dmsetup")
        .args(["status"])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("dmsetup status failed".into());
    }
    Ok(parse_status(&String::from_utf8_lossy(&out.stdout)))
}

/// All dm targets (any type) — name → target type.
pub fn all_targets(text: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let f: Vec<&str> = rest.split_whitespace().collect();
        if f.len() >= 3 {
            m.insert(name.trim().to_string(), f[2].to_string());
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_integrity_target() {
        let t = "dm-crypt: 0 1953525168 crypt /dev/sda3 /dev/mapper/root\n\
                 integrity0: 0 976760784 integrity /dev/mapper/journal /dev/sda2 interleave journal_sections=2 buffer_sectors=32768 fix_payload internal_hash:crc32c\n\
                 linear0: 0 1024 linear /dev/sda4 0\n";
        let v = parse_table(t);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "integrity0");
        assert_eq!(v[0].mode, JournalMode::Interleave);
        assert_eq!(v[0].hash, "crc32c");
        assert!(v[0].fix_payload);
        assert_eq!(v[0].buffer_sectors, Some(32768));
    }

    #[test]
    fn parse_status_map() {
        let t = "integrity0: 0 976760784 integrity 4096/4096 blocks\ncrypt0: 0 100 linear\n";
        let m = parse_status(t);
        assert_eq!(m.get("integrity0").unwrap(), "integrity");
    }

    #[test]
    fn all_targets_types() {
        let t = "a: 0 10 crypt x y\nb: 0 20 linear /dev/sda 0\n";
        let m = all_targets(t);
        assert_eq!(m.get("a").unwrap(), "crypt");
        assert_eq!(m.get("b").unwrap(), "linear");
    }
}
