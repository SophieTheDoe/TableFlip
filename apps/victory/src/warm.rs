//! Launcher compatibility entry point; explicit offline warming is opt-in.
use anyhow::{Context, Result};
use std::path::PathBuf;

pub fn run(jobs: Option<usize>, limit: Option<usize>, again: bool, used: bool, these: Option<String>) -> Result<()> {
    if !std::env::var_os("VICTORY_OFFLINE_WARM").is_some_and(|v| v == "1") {
        println!("0 pipelines known, 0 made before, 0 bad; 0 to make, 0 processes");
        println!("pipeline warm result planned=0 prepared=0 unavailable=0 interrupted=0 remaining=0");
        return Ok(());
    }
    anyhow::ensure!(!again && !used, "explicit offline warming does not support bulk selection or rebuilding");
    let title = PathBuf::from(std::env::var_os("VICTORY_OFFLINE_WARM_TITLE").context("missing explicit title image")?);
    let cache = PathBuf::from(std::env::var_os("VICTORY_OFFLINE_WARM_CACHE").context("missing explicit scratch cache")?);
    let keys = these.context("explicit --these keys required")?;
    victory_hle::offline_pipeline_warm::run(&title, &cache, &keys, jobs.unwrap_or(1), limit.unwrap_or(2))
}
