use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::lang::Adapter;

pub struct TaskfileInfo {
    pub path: PathBuf,
    pub dir: PathBuf,
    pub lang: Adapter,
}

fn load_file(path: &Path, flag_lang: Option<&str>) -> Result<(TaskfileInfo, String)> {
    let abs = path.canonicalize().context("failed to resolve file")?;
    let dir = abs.parent().unwrap().to_path_buf();
    let lang = crate::lang::detect_lang(&abs, flag_lang);
    let stem = abs.file_stem().unwrap().to_string_lossy().to_string();
    Ok((TaskfileInfo { path: abs, dir, lang }, stem))
}

pub fn resolve(path: Option<&Path>, flag_lang: Option<&str>) -> Result<(TaskfileInfo, String)> {
    match path {
        Some(p) => load_file(p, flag_lang),
        None => discover(flag_lang),
    }
}

pub fn discover(flag_lang: Option<&str>) -> Result<(TaskfileInfo, String)> {
    let cwd = std::env::current_dir().context("failed to get cwd")?;
    let stem = match std::env::var("RUNT_FILE") {
        Ok(s) if !s.is_empty() => s,
        _ => "Runtfile".to_string(),
    };
    let mut dir = Some(cwd.as_path());

    while let Some(d) = dir {
        let candidates = find_candidates(d, &stem)?;
        if candidates.len() == 1 {
            let (info, stem) = load_file(&candidates[0], flag_lang)?;
            return Ok((info, stem));
        }
        if candidates.len() > 1 {
            let names: Vec<_> = candidates
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
                .collect();
            bail!(
                "Multiple task files found in {}: {}",
                d.display(),
                names.join(", ")
            );
        }
        dir = d.parent();
    }

    bail!("\"{stem}\" not found here or in parent directories");
}

fn find_candidates(dir: &Path, stem: &str) -> Result<Vec<PathBuf>> {
    let mut candidates = Vec::new();

    for ext in Adapter::known_extensions() {
        let p = dir.join(format!("{stem}{ext}"));
        if p.is_file() {
            candidates.push(p);
        }
    }

    Ok(candidates)
}

pub fn find_namespace_files_stem(dir: &Path, stem: &str) -> Result<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    let prefix = format!("{stem}-");

    let entries = match dir.read_dir() {
        Ok(e) => e,
        Err(_) => return Ok(files),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let filename = match path.file_name().and_then(|n| n.to_str()) {
            Some(f) => f.to_string(),
            None => continue,
        };

        if filename == stem || !filename.starts_with(&prefix) {
            continue;
        }

        let rest = filename.strip_prefix(&prefix).unwrap();

        if let Some(dot) = rest.rfind('.') {
            let ns = &rest[..dot];
            let ext = &rest[dot..];
            if Adapter::known_extensions().contains(&ext) {
                files.push((ns.to_string(), path));
            }
        } else {
            files.push((rest.to_string(), path));
        }
    }

    Ok(files)
}
