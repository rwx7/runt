use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Store {
    pub whitelist: HashMap<String, String>,
}

impl Store {
    pub fn new() -> Self {
        Store {
            whitelist: HashMap::new(),
        }
    }

    pub fn is_whitelisted(&self, abs_path: &str, checksum: &str) -> bool {
        self.whitelist.get(abs_path).map_or(false, |cs| cs == checksum)
    }

    pub fn whitelist_file(&mut self, abs_path: &str, checksum: &str) {
        self.whitelist
            .insert(abs_path.to_string(), checksum.to_string());
    }
}

/// XDG state dir: `$XDG_STATE_HOME`, else `$HOME/.local/state`.
/// An empty variable counts as unset.
fn state_home(xdg_state_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    if let Some(v) = xdg_state_home.filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v));
    }
    home.filter(|v| !v.is_empty())
        .map(|h| PathBuf::from(h).join(".local/state"))
}

pub fn store_path() -> Option<PathBuf> {
    let state_home = state_home(
        std::env::var("XDG_STATE_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )?;

    Some(state_home.join("runt/runt.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_home_prefers_xdg_state_home() {
        assert_eq!(
            state_home(Some("/tmp/st"), Some("/home/u")).unwrap(),
            PathBuf::from("/tmp/st")
        );
    }

    #[test]
    fn state_home_falls_back_to_home_local_state() {
        assert_eq!(
            state_home(None, Some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.local/state")
        );
        // empty XDG_STATE_HOME is treated as unset
        assert_eq!(
            state_home(Some(""), Some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.local/state")
        );
    }

    #[test]
    fn state_home_needs_a_base_dir() {
        assert_eq!(state_home(None, None), None);
        assert_eq!(state_home(Some(""), Some("")), None);
    }
}

pub fn load_store(path: &std::path::Path) -> Result<Store> {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Store::new());
        }
        Err(e) => return Err(e.into()),
    };
    serde_json::from_str(&content)
        .map_err(|_| anyhow::anyhow!("corrupted whitelist JSON"))
}

pub fn save_store(path: &std::path::Path, store: &Store) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(store)?;
    std::fs::write(path, content)?;
    Ok(())
}
