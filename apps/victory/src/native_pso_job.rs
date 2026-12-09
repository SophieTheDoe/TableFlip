//! Pass-through observation of one verified deferred title PSO call.
use victory_loader::callhook::{Regs, redirect_call};

const TITLE: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
// The matching original PE direct-call edge, independently confirmed against
// the Function Reference and LARP's on_title_pso_job notes.
const SITE: usize = 0x247_9f1c;
const ORIGINAL: usize = 0x247_9760;

fn edge(enabled: bool, base: usize, hash: &str) -> Option<(usize, usize)> {
    if !enabled || base == 0 || hash != TITLE { return None; }
    Some((base.checked_add(SITE)?, base.checked_add(ORIGINAL)?))
}

unsafe extern "C" fn entered(_: *mut Regs) {
    // This does not read or change the original arguments or return address.
    victory_hle::native_job_enter();
}

pub fn install(base: usize, hash: &str) -> bool {
    let enabled = std::env::var_os("VICTORY_NATIVE_PSO_JOB_HOOK").is_some_and(|v| v == "1");
    if !enabled { return false; }
    let Some((site, original)) = edge(enabled, base, hash) else {
        tracing::warn!("native PSO job hook: title mismatch; left untouched");
        return false;
    };
    // SAFETY: run() calls this only after mapping and before starting the
    // title. Exact image hash above and loader checks the original E8 edge.
    match unsafe { redirect_call(site, original, entered) } {
        Ok(()) => {
            tracing::info!("native PSO job hook: installed pass-through");
            true
        }
        Err(error) => {
            tracing::warn!(%error, "native PSO job hook: not installed");
            false
        }
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64"))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Owned native fixture. Uses Win64 register args plus one stack arg.
    std::arch::global_asm!(r#"
        .text
        .globl pso_hook_fixture
        .globl pso_hook_fixture_site
    pso_hook_fixture:
        mov rax, [rsp + 0x28]
        sub rsp, 0x28
        mov [rsp + 0x20], rax
    pso_hook_fixture_site:
        call {target}
        add rsp, 0x28
        ret
    "#, target = sym original);
    unsafe extern "C" {
        fn pso_hook_fixture(a: u64, b: f64, c: u64, d: f64, e: u64) -> f64;
        static pso_hook_fixture_site: u8;
    }
    static CALLS: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn original(a: u64, b: f64, c: u64, d: f64, e: u64) -> f64 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        a as f64 + 2.0*b + 3.0*c as f64 + 4.0*d + 5.0*e as f64
    }

    #[test]
    fn native_pso_job_refuses_unknown_build_and_disabled() {
        assert!(edge(false, 0x1000, TITLE).is_none());
        assert!(edge(true, 0x1000, &TITLE[..16]).is_none());
        assert!(edge(true, usize::MAX, TITLE).is_none());
        assert_eq!(edge(true, 0x1000, TITLE), Some((0x1000+SITE, 0x1000+ORIGINAL)));
    }

    #[test]
    fn native_pso_job_executes_real_redirect_preserving_mixed_args_and_result() {
        let start = victory_hle::native_job_hits();
        let direct = unsafe { pso_hook_fixture(10, 2.25, 12, 4.5, 17) };
        assert_eq!(direct, 153.5);
        let site = &raw const pso_hook_fixture_site as usize;
        let original_pc = original as *const () as usize;
        // Bad expected edge must not change the fixture's original bytes.
        assert!(unsafe { redirect_call(site, original_pc + 1, entered) }.is_err());
        assert_eq!(unsafe { pso_hook_fixture(10, 2.25, 12, 4.5, 17) }, direct);
        assert_eq!(victory_hle::native_job_hits(), start);
        // SAFETY: only this test uses this owned function and is not calling it while patching.
        unsafe { redirect_call(site, original_pc, entered) }.unwrap();
        assert_eq!(unsafe { pso_hook_fixture(10, 2.25, 12, 4.5, 17) }, direct);
        assert_eq!(victory_hle::native_job_hits(), start + 1);
        assert_eq!(CALLS.load(Ordering::Relaxed), 3);
    }
}
