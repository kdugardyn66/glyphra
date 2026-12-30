//! The user's own slide types: one small JSON file per type in the `slide-types` folder of the
//! configuration (next to the templates). The built-in types are in the web UI (`slide-types.js`);
//! the files here are loaded after them, and add to them or replace one with the same id.
//!
//! A file is `{ "id", "name", "cat", "cls", "attrs": {…}, "body": "markdown" }`.

use crate::util;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The folder of the user's slide types (created on first use).
pub fn dir() -> PathBuf {
    let d = util::config_dir().join("slide-types");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// An id is a file name: lowercase letters, digits, `-` and `_`.
pub fn clean_id(s: &str) -> Option<String> {
    let id: String =
        s.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let id = id.trim_matches('-').to_string();
    (!id.is_empty() && id.len() <= 60).then_some(id)
}

/// All the user's types, sorted by id; files that are not valid types are skipped.
pub fn list() -> Value {
    let mut out: Vec<Value> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir()) {
        let mut files: Vec<PathBuf> =
            rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "json").unwrap_or(false)).collect();
        files.sort();
        for p in files {
            let Some(v) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            let id = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if v.get("body").and_then(|b| b.as_str()).is_some() {
                let mut v = v;
                v["id"] = json!(id);
                out.push(v);
            }
        }
    }
    json!({ "dir": dir().to_string_lossy(), "types": out })
}

/// Saves one type (`id`, `name`, `cat`, `cls`, `attrs`, `body`); returns its id.
pub fn save(v: &Value) -> Result<String, String> {
    let name = v.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
    let id = clean_id(v.get("id").and_then(|n| n.as_str()).unwrap_or(&name)).ok_or("The slide type needs a name")?;
    let body = v.get("body").and_then(|b| b.as_str()).ok_or("The slide type has no content")?;
    if body.len() > 200_000 {
        return Err("The slide type is too large".into());
    }
    let mut attrs = serde_json::Map::new();
    if let Some(o) = v.get("attrs").and_then(|a| a.as_object()) {
        for (k, val) in o {
            if let Some(s) = val.as_str() {
                attrs.insert(k.clone(), json!(s));
            }
        }
    }
    let doc = json!({
        "name": if name.is_empty() { id.clone() } else { name },
        "cat": v.get("cat").and_then(|c| c.as_str()).unwrap_or("mine"),
        "cls": v.get("cls").and_then(|c| c.as_str()).unwrap_or(""),
        "attrs": attrs,
        "body": body,
    });
    std::fs::write(dir().join(format!("{id}.json")), serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(id)
}

/// Removes one type.
pub fn delete(id: &str) -> Result<(), String> {
    let id = clean_id(id).ok_or("Unknown slide type")?;
    std::fs::remove_file(dir().join(format!("{id}.json"))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_file_names() {
        assert_eq!(clean_id(" My Slide / 2 ").as_deref(), Some("my-slide---2"));
        assert_eq!(clean_id("../x").as_deref(), Some("--x".trim_matches('-')));
        assert!(clean_id("  ").is_none());
        assert!(!clean_id("a/b").unwrap().contains('/'));
    }
}
