//! TSC offset randomization for forked children.
//!
//! Walks the snapshot root directory, finds `vmstate` files, and randomizes
//! the `tsc_offset` field to prevent timing attacks and improve log correlation.

use serde_json::Value;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::info;

/// Walk the snapshot root directory and randomize TSC offsets in all vmstate files.
pub async fn randomize_all_vmstates(root: &Path) {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) => {
            tracing::warn!("failed to read snapshot root {}: {}", root.display(), e);
            return;
        }
    };
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let vmstate_path = entry.path().join("vmstate");
        if !vmstate_path.exists() {
            continue;
        }
        if let Err(e) = randomize_tsc(&vmstate_path) {
            tracing::warn!("failed to randomize TSC at {}: {}", vmstate_path.display(), e);
        }
    }
}

/// Randomize the TSC offset in a single vmstate file.
/// Returns `Ok(true)` if the file was modified, `Ok(false)` if no tsc_offset field found.
pub fn randomize_tsc(vmstate_path: &Path) -> io::Result<bool> {
    let mut content = String::new();
    {
        let mut file = std::fs::File::open(vmstate_path)?;
        file.read_to_string(&mut content)?;
    }
    let mut vmstate: Value =
        serde_json::from_str(&content).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let modified = modify_tsc_offset(&mut vmstate);
    if !modified {
        return Ok(false);
    }
    let new_content = serde_json::to_string_pretty(&vmstate)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let mut file = std::fs::File::create(vmstate_path)?;
    file.write_all(new_content.as_bytes())?;
    info!(path = %vmstate_path.display(), "randomized TSC offset");
    Ok(true)
}

/// Recursively search the JSON value for the first `tsc_offset` number and replace it.
fn modify_tsc_offset(value: &mut Value) -> bool {
    match value {
        Value::Object(map) => {
            for (key, val) in map.iter_mut() {
                if key == "tsc_offset" && val.is_number() {
                    let new_offset = (SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_nanos() as u64)
                        & 0xFFFF_FFFF_FFFF; // 48-bit random-ish
                    *val = Value::Number(serde_json::Number::from(new_offset));
                    return true;
                }
                if modify_tsc_offset(val) {
                    return true;
                }
            }
            false
        }
        Value::Array(arr) => {
            for elem in arr.iter_mut() {
                if modify_tsc_offset(elem) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;

    #[test]
    fn test_randomize_tsc_basic() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("vmstate");
        let original = r#"{"vcpu_states":[{"tsc_offset":100}],"machine_config":{"mem_size_mib":256}}"#;
        fs::write(&path, original).unwrap();
        assert!(randomize_tsc(&path).unwrap());
        let content = fs::read_to_string(&path).unwrap();
        let v: Value = serde_json::from_str(&content).unwrap();
        let tsc = v["vcpu_states"][0]["tsc_offset"].as_u64().unwrap();
        assert!(tsc != 100);
    }

    #[test]
    fn test_randomize_tsc_no_field() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("vmstate");
        let content = r#"{"machine_config":{"mem_size_mib":256}}"#;
        fs::write(&path, content).unwrap();
        assert!(!randomize_tsc(&path).unwrap());
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(after, content); // unchanged
    }

    #[test]
    fn test_randomize_tsc_invalid_json() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("vmstate");
        fs::write(&path, "not json").unwrap();
        assert!(randomize_tsc(&path).is_err());
    }

    #[tokio::test]
    async fn test_randomize_all_vmstates() {
        let dir = TempDir::new().unwrap();
        // Create two snapshot directories with vmstate
        let tag1 = dir.path().join("tag1");
        fs::create_dir(&tag1).unwrap();
        let vmstate1 = tag1.join("vmstate");
        fs::write(&vmstate1, r#"{"tsc_offset":100}"#).unwrap();

        let tag2 = dir.path().join("tag2");
        fs::create_dir(&tag2).unwrap();
        let vmstate2 = tag2.join("vmstate");
        fs::write(&vmstate2, r#"{"tsc_offset":200}"#).unwrap();

        // Add a non-snapshot directory
        fs::create_dir(dir.path().join("other")).unwrap();

        randomize_all_vmstates(dir.path()).await;

        // Check both were randomized
        let content1 = fs::read_to_string(&vmstate1).unwrap();
        let v1: Value = serde_json::from_str(&content1).unwrap();
        assert!(v1["tsc_offset"].as_u64().unwrap() != 100);

        let content2 = fs::read_to_string(&vmstate2).unwrap();
        let v2: Value = serde_json::from_str(&content2).unwrap();
        assert!(v2["tsc_offset"].as_u64().unwrap() != 200);
    }
}
