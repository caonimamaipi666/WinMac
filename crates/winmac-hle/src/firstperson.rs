//! Local port from larp (`larp_hle::firstperson`, GPL-3): the title's first-person view, which no
//! control of its reaches. `WINMAC_FIRST_PERSON=1` starts with it on; F7 (fn+F7 on a Mac keyboard)
//! switches it. The hook: `apps/winmac` `hooks.rs` `first_person`.
//!
//! The title's own test for that view is true when its view mode is 2; its camera selector then picks
//! the first-person camera. While on, the mode is kept at 2 from the selector's entry ([`selecting`]),
//! on the title's camera thread; switched off, the value found there is put back.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const FIRST_PERSON: u32 = 2;

static ON: AtomicBool = AtomicBool::new(false);
/// Whether the hook is in place (F7 does nothing otherwise).
static HOOKED: AtomicBool = AtomicBool::new(false);
/// The mode is ours, and what the title's was.
static HELD: AtomicBool = AtomicBool::new(false);
static SAVED: AtomicU32 = AtomicU32::new(0);

pub fn set(on: bool) {
    ON.store(on, Ordering::Release);
}

pub fn on() -> bool {
    ON.load(Ordering::Acquire)
}

/// `WINMAC_FIRST_PERSON=1`.
pub fn read_switch() {
    set(std::env::var("WINMAC_FIRST_PERSON").is_ok_and(|v| v == "1"));
}

pub fn mark_hooked() {
    HOOKED.store(true, Ordering::Release);
}

/// F7: switches the view, where the hook is in place.
pub fn toggle() {
    if HOOKED.load(Ordering::Acquire) {
        let now = !on();
        set(now);
        tracing::info!("first-person view {} (F7)", if now { "on" } else { "off" });
    }
}

/// At the entry of the title's camera selector.
///
/// # Safety
/// `mode` is the title's view mode, readable and writable, on the thread that selects the camera.
pub unsafe fn selecting(mode: *mut u32) {
    // SAFETY: the caller's view mode.
    let now = unsafe { mode.read_unaligned() };
    if on() {
        if now != FIRST_PERSON {
            if !HELD.swap(true, Ordering::Relaxed) {
                SAVED.store(now, Ordering::Relaxed);
            }
            // SAFETY: as above.
            unsafe { mode.write_unaligned(FIRST_PERSON) };
        }
    } else if HELD.swap(false, Ordering::Relaxed) {
        // SAFETY: as above.
        unsafe { mode.write_unaligned(SAVED.load(Ordering::Relaxed)) };
    }
}
