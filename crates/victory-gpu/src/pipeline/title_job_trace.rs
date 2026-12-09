//! Observation at the existing host graphics-PSO creation boundary.
//! Recognize the verified title-side caller without redirecting a title call.
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

static NATIVE_HITS: AtomicU64 = AtomicU64::new(0);
thread_local! { static NATIVE_JOB: Cell<u64> = const { Cell::new(0) }; }

/// Called by the verified call-site thunk. No logging or title memory access.
pub fn native_job_enter() {
    let sequence = NATIVE_HITS.fetch_add(1, Ordering::Relaxed) + 1;
    let _ = NATIVE_JOB.try_with(|cell| cell.set(sequence));
}

pub fn native_job_hits() -> u64 {
    NATIVE_HITS.load(Ordering::Relaxed)
}

const TITLE_HASH: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
// Return within the deferred-PSO initializer. Verified against the exact
// original image and LARP's on_title_pso_job. This value is never called or read.
const JOB_RETURN_RVA: usize = 0x247_9f21;
const RECIPES: [(&str, &str); 2] = [
    ("d105fbec7ce692f232b04bea26c13b6d", "f4f877b89e4596c7514ef0ca9d679378"),
    ("2001461b946f039b0ac2822fc5cf73c8", "422b63f532f7e9e34b0972c7fb2e5307"),
];
static RETURN_PC: OnceLock<Option<usize>> = OnceLock::new();
static SEEN: AtomicU8 = AtomicU8::new(0);
static STACK_BUDGET: AtomicU8 = AtomicU8::new(0);

fn expected_pc(requested: bool, timing: bool, base: usize, hash: &str) -> Option<usize> {
    (requested && timing && base != 0 && hash == TITLE_HASH)
        .then(|| base.checked_add(JOB_RETURN_RVA))
        .flatten()
}

pub fn configure(base: usize, hash: &str) {
    let requested = std::env::var_os("VICTORY_TRACE_VERIFIED_PSO_JOB").is_some_and(|v| v == "1");
    let pc = expected_pc(requested, super::make::lifecycle_on(), base, hash);
    let _ = RETURN_PC.set(pc);
    if requested {
        if pc.is_some() {
            tracing::info!("PSO lifecycle: verified job observation armed for two recipes");
        } else {
            tracing::warn!("PSO lifecycle: verified job observation disabled (title or lifecycle gate)");
        }
    }
}

fn take_stack_sample(budget: &AtomicU8) -> bool {
    budget.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
        (n < 64).then(|| n + 1)
    }).is_ok()
}

fn take_match(seen: &AtomicU8, index: usize, exact_return_on_stack: bool) -> bool {
    if !exact_return_on_stack { return false; }
    let bit = 1 << index;
    seen.fetch_or(bit, Ordering::Relaxed) & bit == 0
}

#[cfg(windows)]
pub(super) fn observe(base_recipe: &str, descriptor_us: u64) {
    let Some(Some(pc)) = RETURN_PC.get() else { return; };
    let Some(index) = RECIPES.iter().position(|(base, _)| *base == base_recipe) else { return; };
    if SEEN.load(Ordering::Relaxed) & (1 << index) != 0 || !take_stack_sample(&STACK_BUDGET) {
        return;
    }
    let mut stack = [std::ptr::null_mut(); 24];
    // SAFETY: writes at most stack.len() pointers into this local buffer.
    let n = unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace(
            0, stack.len() as u32, stack.as_mut_ptr(), std::ptr::null_mut(),
        )
    } as usize;
    let matched = stack[..n.min(stack.len())].iter().any(|&f| f as usize == *pc);
    if take_match(&SEEN, index, matched) {
        tracing::info!(
            base_recipe,
            quad_recipe = RECIPES[index].1,
            at_us = descriptor_us,
            native_entry = NATIVE_JOB.try_with(Cell::get).unwrap_or(0),
            "PSO lifecycle: descriptor observed inside verified title job"
        );
    }
}

#[cfg(not(windows))]
pub(super) fn observe(_: &str, _: u64) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_job_trace_requires_exact_build_and_both_flags() {
        let base = 0x1000;
        assert_eq!(expected_pc(true, true, base, TITLE_HASH), Some(base + JOB_RETURN_RVA));
        assert_eq!(expected_pc(false, true, base, TITLE_HASH), None);
        assert_eq!(expected_pc(true, false, base, TITLE_HASH), None);
        assert_eq!(expected_pc(true, true, base, &TITLE_HASH[..16]), None);
        assert_eq!(expected_pc(true, true, 0, TITLE_HASH), None);
        assert_eq!(expected_pc(true, true, usize::MAX, TITLE_HASH), None);
    }

    #[test]
    fn title_job_trace_bounds_unwinds_and_emits_only_one_per_recipe() {
        let budget = AtomicU8::new(0);
        assert_eq!((0..100).filter(|_| take_stack_sample(&budget)).count(), 64);
        let seen = AtomicU8::new(0);
        assert!(!take_match(&seen, 0, false));
        std::thread::scope(|s| {
            let seen = &seen;
            let results: Vec<_> = (0..12).map(|_| s.spawn(|| take_match(seen, 0, true))).collect();
            assert_eq!(results.into_iter().map(|t| t.join().unwrap()).filter(|&x| x).count(), 1);
        });
        assert!(take_match(&seen, 1, true));
        assert!(!take_match(&seen, 1, true));
    }
}
