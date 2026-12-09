//! One-shot, cached-only warming for two measured early quad recipes.
//! This is a separate CLI path. It neither executes the title nor changes queues.
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::sync::Arc;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const PAIRS: [(&str, &str, &str); 2] = [
    ("d105fbec7ce692f232b04bea26c13b6d", "f4f877b89e4596c7514ef0ca9d679378", "1da78448fab6f52954f4300dbfa34243"),
    ("2001461b946f039b0ac2822fc5cf73c8", "422b63f532f7e9e34b0972c7fb2e5307", "a6901cd2ce9930f90267e4593f9dcb22"),
];
const MAX_RECORD: usize = 4 << 20;
const MAX_KEPT_SHADER_BYTES: usize = 16 << 20;
const MAX_CATALOG_BYTES: u64 = 512 << 20;
const MAX_TITLE_BYTES: u64 = 512 << 20;
pub(super) const MAX_BLOB_BYTES: usize = 16 << 20;

#[derive(Debug, PartialEq, Eq)]
struct Plan { targets: Vec<usize>, unavailable: usize }

fn plan(fingerprint: &str, keys: &str, jobs: usize, limit: usize) -> Option<Plan> {
    if fingerprint != BUILD || jobs != 1 || !(1..=2).contains(&limit) || keys.len() > 512 {
        return None;
    }
    let mut plan = Plan { targets: Vec::new(), unavailable: 0 };
    for key in keys.split(',').map(str::trim).filter(|k| !k.is_empty()) {
        match PAIRS.iter().position(|&(base, quad, _)| key == base || key == quad) {
            Some(i) if plan.targets.contains(&i) => {}
            Some(i) if plan.targets.len() < limit => plan.targets.push(i),
            _ => plan.unavailable += 1,
        }
    }
    Some(plan)
}

fn framed(path: &Path, tag: &[u8; 8], mut each: impl FnMut(&[u8]) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let file = File::open(path)?;
    anyhow::ensure!(file.metadata()?.len() <= MAX_CATALOG_BYTES, "catalog byte limit");
    let mut reader = BufReader::new(file);
    let mut header = [0; 8];
    reader.read_exact(&mut header)?;
    anyhow::ensure!(&header == tag, "catalog tag mismatch");
    let mut buf = Vec::new();
    loop {
        let mut length = [0; 4];
        match reader.read(&mut length[..1]) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => return Err(e.into()),
        }
        reader.read_exact(&mut length[1..])?;
        let n = u32::from_le_bytes(length) as usize;
        anyhow::ensure!((1..=MAX_RECORD).contains(&n), "catalog record byte limit");
        buf.resize(n, 0);
        reader.read_exact(&mut buf)?;
        each(&buf)?;
    }
    Ok(())
}

fn fingerprint(path: &Path) -> anyhow::Result<String> {
    let file = File::open(path)?;
    anyhow::ensure!(file.metadata()?.len() <= MAX_TITLE_BYTES, "title byte limit");
    let mut reader = BufReader::new(file).take(MAX_TITLE_BYTES + 1);
    let mut hasher = blake3::Hasher::new();
    let mut scratch = [0; 64 << 10];
    let mut total = 0;
    loop {
        let n = reader.read(&mut scratch)?;
        if n == 0 { break; }
        total += n as u64;
        anyhow::ensure!(total <= MAX_TITLE_BYTES, "title byte limit");
        hasher.update(&scratch[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

pub fn run(title: &Path, directory: &Path, keys: &str, jobs: usize, limit: usize) -> anyhow::Result<()> {
    use super::{blobs, created, host::HostPipeline};
    let start = std::time::Instant::now();
    let directory = directory.canonicalize()?;
    // Require an explicitly prepared scratch directory, never the normal cache config.
    let marker = directory.join(".victory-offline-warm-scratch");
    anyhow::ensure!(std::fs::metadata(&marker)?.len() <= 64
        && std::fs::read_to_string(marker)?.trim() == "VICTORY_OFFLINE_WARM_V1", "scratch marker missing");
    let build = fingerprint(title)?;
    let plan = plan(&build, keys, jobs, limit).ok_or_else(|| anyhow::anyhow!("unsupported title, worker count or limit"))?;
    if plan.targets.is_empty() {
        println!("pipeline warm result planned=0 prepared=0 unavailable={} interrupted=0 remaining=0", plan.unavailable);
        return Ok(());
    }
    let pipelines = directory.join("pipelines");
    let mut recipes = BTreeMap::new();
    framed(&pipelines.join("created-pipelines.bin"), b"VICPSOS1", |body| {
        let recipe = created::listed(body).ok_or_else(|| anyhow::anyhow!("invalid catalog recipe"))?;
        let key = recipe.key();
        if let Some(&i) = plan.targets.iter().find(|&&i| PAIRS[i].0 == key) {
            anyhow::ensure!(recipes.insert(i, recipe).is_none(), "ambiguous duplicate recipe");
        }
        Ok(())
    })?;
    let mut wanted = std::collections::BTreeSet::new();
    for recipe in recipes.values() {
        wanted.extend(recipe.shaders.iter().map(|(_, hash)| hash.clone()));
    }
    let mut kept = BTreeMap::new();
    let mut bytes = 0;
    if !wanted.is_empty() {
        framed(&pipelines.join("created-shaders.bin"), b"VICPSHD1", |record| {
            let hash = blake3::hash(record).to_hex()[..16].to_owned();
            if wanted.contains(&hash) && !kept.contains_key(&hash) {
                bytes += record.len();
                anyhow::ensure!(bytes <= MAX_KEPT_SHADER_BYTES, "selected shader byte limit");
                kept.insert(hash, record.to_vec());
            }
            Ok(())
        })?;
    }
    let mut replacements_ready = false;
    let mut ok = 0;
    let mut unavailable = plan.unavailable;
    // Avoid host initialization when no complete recipes matched.
    for i in &plan.targets {
        let (base, quad, expected) = PAIRS[*i];
        let Some(rec) = recipes.get(i) else { unavailable += 1; println!("offline warm {quad}: missing_recipe"); continue; };
        let Some(graphics) = rec.graphics() else { unavailable += 1; println!("offline warm {quad}: missing_graphics"); continue; };
        if !rec.shaders.iter().any(|(stage, _)| *stage == "mesh") {
            unavailable += 1; println!("offline warm {quad}: stale_stage"); continue;
        }
        let Some(shaders): Option<Vec<Arc<super::Shader>>> = rec.shaders.iter()
            .map(|(stage, hash)| kept.get(hash).map(|body| super::shader(stage, body))).collect() else {
            unavailable += 1; println!("offline warm {quad}: missing_shader"); continue;
        };
        if !super::make::retention_commit_headroom() {
            unavailable += 1; println!("offline warm {quad}: low_commit_headroom"); continue;
        }
        let blob_path = pipelines.join("blobs").join(&expected[..2]).join(&expected[2..]);
        let mut blob = Vec::new();
        let status = match File::open(blob_path) {
            Ok(file) => {
                file.take((MAX_BLOB_BYTES + 1) as u64).read_to_end(&mut blob)?;
                if !valid_blob(&blob) { "damaged_or_oversize_blob" }
                else {
                    if !replacements_ready {
                        crate::shader_replace::open().map_err(anyhow::Error::msg)?;
                        replacements_ready = true;
                    }
                    let (result, matched, called) = blobs::warm_exact(expected, &blob[32..], || {
                        // The bytes stay in the caller's Vec; the scope owns only a capped copy.
                        HostPipeline::new(&shaders, Some(&graphics), true)
                    });
                    if result.is_some() { ok += 1; "accepted" }
                    else if called { "refused" }
                    else if matched { "unavailable" }
                    else { "stale_driver_key_or_shader_unavailable" }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => "missing_blob",
            Err(e) => return Err(e.into()),
        };
        if status != "accepted" { unavailable += 1; }
        println!("offline warm base={base} quad={quad} blob={expected} status={status}");
    }
    println!("pipeline warm result planned={} prepared={ok} unavailable={unavailable} interrupted=0 remaining=0 elapsed_ms={} selected_shader_bytes={} workers=1",
        plan.targets.len(), start.elapsed().as_millis(), bytes);
    Ok(())
}

fn valid_blob(blob: &[u8]) -> bool {
    blob.len() > 32 && blob.len() <= MAX_BLOB_BYTES && &blob[..8] == b"VICBLOB1"
        && u64::from_le_bytes(blob[8..16].try_into().unwrap_or_default()) == (blob.len() - 32) as u64
        && blob[16..32] == blake3::hash(&blob[32..]).as_bytes()[..16]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn offline_warm_rejects_build_and_limits() {
        assert!(plan("old", PAIRS[0].0, 1, 1).is_none());
        assert!(plan(BUILD, PAIRS[0].0, 2, 1).is_none());
        assert!(plan(BUILD, PAIRS[0].0, 1, 3).is_none());
        assert!(plan(BUILD, &"a".repeat(513), 1, 2).is_none());
    }
    #[test] fn offline_warm_deduplicates_and_skips_stale_keys() {
        let keys = format!("{},{},{},dead", PAIRS[0].0, PAIRS[0].1, PAIRS[1].0);
        assert_eq!(plan(BUILD, &keys, 1, 1), Some(Plan { targets: vec![0], unavailable: 2 }));
        assert_eq!(plan(BUILD, &keys, 1, 2), Some(Plan { targets: vec![0,1], unavailable: 1 }));
    }
    #[test] fn offline_warm_refuses_bad_blob() {
        let mut blob = b"VICBLOB1".to_vec();
        let data = b"known";
        blob.extend_from_slice(&(data.len() as u64).to_le_bytes());
        blob.extend_from_slice(&blake3::hash(data).as_bytes()[..16]);
        blob.extend_from_slice(data);
        assert!(valid_blob(&blob));
        blob[32] ^= 1;
        assert!(!valid_blob(&blob));
        assert!(!valid_blob(&blob[..30]));
    }
}
