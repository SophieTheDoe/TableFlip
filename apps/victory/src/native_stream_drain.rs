//! Opt-in pass-through observation of a verified texture callback-drain call.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use victory_loader::callhook::{Regs, redirect_call};

const TITLE: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
// High-confidence EndTextureStreamingCallbackDeferralAndDrain catalog label.
// The original image has one verified direct wrapper call to this entry.
const SITE: usize = 0x56f_3157;
const ORIGINAL: usize = 0xb8_38d0;
const SAMPLE_CAP: usize = 8;

#[derive(Default)]
struct Sample {
    elapsed_us_plus_one: AtomicU64,
}

static BEGIN: OnceLock<Instant> = OnceLock::new();
static COUNT: AtomicU64 = AtomicU64::new(0);
static SAMPLES: [Sample; SAMPLE_CAP] = [const { Sample {
    elapsed_us_plus_one: AtomicU64::new(0),
} }; SAMPLE_CAP];

fn edge(enabled: bool, base: usize, hash: &str) -> Option<(usize, usize)> {
    if !enabled || base == 0 || hash != TITLE { return None; }
    Some((base.checked_add(SITE)?, base.checked_add(ORIGINAL)?))
}

fn reserve(counter: &AtomicU64) -> Option<usize> {
    let n = counter.fetch_add(1, Ordering::Relaxed);
    (n < SAMPLE_CAP as u64).then_some(n as usize)
}

unsafe extern "C" fn entered(_: *mut Regs) {
    // Arguments and return address are deliberately not read or modified.
    if let (Some(index), Some(start)) = (reserve(&COUNT), BEGIN.get()) {
        let sample = &SAMPLES[index];
        if index == 0 {
            // Some title shutdown paths exit without returning to run().
            // A single diagnostic marker confirms native execution even then.
            let _ = std::panic::catch_unwind(|| tracing::info!("native stream-drain hook: first native entry"));
        }
        sample.elapsed_us_plus_one.store(
            (start.elapsed().as_micros() as u64).saturating_add(1),
            Ordering::Release,
        );
    }
}

pub fn install(base: usize, hash: &str) -> bool {
    let on = std::env::var_os("VICTORY_NATIVE_STREAM_DRAIN_HOOK").is_some_and(|v| v == "1");
    if !on { return false; }
    let Some((site, original)) = edge(on, base, hash) else {
        tracing::warn!("native stream-drain hook: title mismatch; left untouched");
        return false;
    };
    let _ = BEGIN.set(Instant::now());
    // SAFETY: exact original image hash, caller/callee edge checked by the
    // loader, and run() calls this before any title thread starts.
    match unsafe { redirect_call(site, original, entered) } {
        Ok(()) => {
            tracing::info!("native stream-drain hook: installed pass-through");
            true
        }
        Err(error) => {
            tracing::warn!(%error, "native stream-drain hook: not installed");
            false
        }
    }
}

pub fn report() {
    tracing::info!(hits = COUNT.load(Ordering::Relaxed), "native stream-drain hook: completed title run");
    for (i, sample) in SAMPLES.iter().enumerate() {
        if let Some(us) = sample.elapsed_us_plus_one.load(Ordering::Acquire).checked_sub(1) {
            tracing::info!(entry = i + 1, since_install_us = us, "native stream-drain hook: entry");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_stream_drain_refuses_disabled_and_wrong_images() {
        assert!(edge(false, 0x1000, TITLE).is_none());
        assert!(edge(true, 0x1000, &TITLE[..16]).is_none());
        assert!(edge(true, 0, TITLE).is_none());
        assert!(edge(true, usize::MAX, TITLE).is_none());
        assert_eq!(edge(true, 0x1000, TITLE), Some((SITE+0x1000, ORIGINAL+0x1000)));
    }

    #[test]
    fn native_stream_drain_samples_bounded_and_counts_all_calls() {
        let count = AtomicU64::new(0);
        assert_eq!((0..100).filter_map(|_| reserve(&count)).collect::<Vec<_>>(),
            (0..SAMPLE_CAP).collect::<Vec<_>>());
        assert_eq!(count.load(Ordering::Relaxed), 100);
    }
}
