fn main() {
    // Version = newest release tag (v*) reachable from HEAD, with git's
    // -dirty/-N-gHASH markers; falls back to the Cargo version when built
    // outside a tagged git repo.
    let tag = std::process::Command::new("git")
        .args(["describe", "--tags", "--dirty"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_start_matches('v').to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    println!("cargo:rustc-env=RUNT_VERSION={tag}");
}