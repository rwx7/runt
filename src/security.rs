use std::io::Write;
use std::path::Path;

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};

use crate::store;

const CAPTCHA_CHARS: &[u8] = b"abcdefghjkmnpqrtuvxyzACDEFHJKMNPQRTUVXY23479";

pub fn captcha(prompt: &str, attempts: u32) -> Result<bool> {
    let mut rng = rand::thread_rng();
    let code: String = (0..3)
        .map(|_| {
            let idx = rand::Rng::gen_range(&mut rng, 0..CAPTCHA_CHARS.len());
            CAPTCHA_CHARS[idx] as char
        })
        .collect();

    eprintln!();
    eprint!("{prompt} {code}: ");
    std::io::stderr().flush()?;

    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let input = input.trim();

    if input == code {
        return Ok(true);
    }

    for attempt in 1..attempts {
        eprint!("{prompt} {code}: ");
        std::io::stderr().flush()?;
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        if input.trim() == code {
            return Ok(true);
        }
        if attempt < attempts - 1 {
            eprintln!("Code does not match. One more attempt.");
        }
    }

    eprintln!("Code does not match. Aborting.");
    Ok(false)
}

pub fn checksum(path: &Path) -> Result<String> {
    let content = std::fs::read(path).context("failed to read file for checksum")?;
    let mut hasher = Sha256::new();
    hasher.update(&content);
    Ok(hex::encode(hasher.finalize()))
}

pub fn ensure_whitelisted(path: &Path) -> Result<()> {
    if std::env::var("RUNT_DANGEROUSLY_BYPASS_SCRIPT_HASH").is_ok() {
        return Ok(());
    }

    let abs_path = path
        .canonicalize()
        .context("canonicalize for whitelist")?;
    let abs_str = abs_path.to_string_lossy().to_string();
    let cs = checksum(path)?;

    let store_path = match store::store_path() {
        Some(p) => p,
        None => bail!("Cannot determine store path"),
    };

    let mut store = store::load_store(&store_path)?;

    if store.is_whitelisted(&abs_str, &cs) {
        return Ok(());
    }

    // Not whitelisted or checksum mismatch — prompt
    if store.whitelist.contains_key(&abs_str) {
        eprintln!("SECURITY WARNING: {abs_str} has been MODIFIED since whitelisting.");
    } else {
        eprintln!("SECURITY WARNING: {abs_str} has NEVER been approved for execution.");
    }

    if !captcha_prompt(&abs_str)? {
        bail!("Captcha validation failed. Non-interactive run? Set RUNT_DANGEROUSLY_BYPASS_SCRIPT_HASH=1 to skip the whitelist captcha.");
    }

    store.whitelist_file(&abs_str, &cs);
    store::save_store(&store_path, &store)?;
    Ok(())
}

fn captcha_prompt(abs_path: &str) -> Result<bool> {
    captcha(&format!("To whitelist {abs_path} and execute, enter code"), 2)
}
