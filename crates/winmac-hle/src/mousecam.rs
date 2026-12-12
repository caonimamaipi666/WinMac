//! Local port from larp (`larp_hle::mousehook`, GPL-3; itself from Darner): the direct 1:1 mouse camera
//! (`WINMAC_MOUSE_CAMERA=direct`), build 1.0.2.1 only. The title's `look_pull` (title+0xe4e3d0) fills the
//! `LookInputBlock` `(dHeading, dPitch)` deltas both look cameras read, the first-person one included,
//! which the right stick does not reach. When it returns, the mouse's motion since the last call times
//! the sensitivity (`WINMAC_MOUSE_CAMERA_SENS`, radians per point) is added to them. While the weapon /
//! radio wheel is open, or the title has not asked for the camera lately (menus, the map), the mouse
//! goes to the right stick as before. The hook: `apps/winmac` `hooks.rs` `mouse_camera`.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

pub const LOOK_PULL: usize = 0x00e4_e3d0;
pub const LOOK_PULL_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
const ENGINE_TIME_MS: usize = 0x0abb_ef40;
const UI_FRONTEND_ACTIVE: usize = 0x0984_8c01;
const USER_PAUSE: usize = 0x0abb_e2e0;
const MENU_PAUSE: usize = 0x0abb_e2e1;
const SYS_PAUSE: usize = 0x0744_6278;
const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const UI_HUD_MGR: usize = 0x0999_abd8;
const HUD_STD_STATE_VFN: usize = 0x04df_8430;

const HUD_QUICK_SELECT: u32 = 0x2c79_0e9c; // joaat("hud_quick_select"): weapon / equipment / radio wheel
const HUD_PAUSE_MENU: u32 = 0x01c4_6ad2; // joaat("pause_menu")
const HUD_SHOP_MENU: u32 = 0x4ce0_2008; // joaat("shop_menu")

const DEFAULT_CAMERA_SENS: f32 = 0.0025;
/// The camera counts as asked for while `look_pull` ran within this.
const LIVE_US: u64 = 100_000;
/// A second camera asking within this gets the same motion.
const BLEND_US: u64 = 1_500;

static BASE: AtomicUsize = AtomicUsize::new(0);
static AFTER: AtomicUsize = AtomicUsize::new(0);
static CAPTURED: AtomicBool = AtomicBool::new(false);
/// Motion not yet handed out, in 1/1000 points.
static CAM_DX: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
static CAM_DY: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
static LAST_LOOK_US: AtomicU64 = AtomicU64::new(0);
static WHEEL_OPEN: AtomicBool = AtomicBool::new(false);
static BLEND_LATCH: Mutex<(usize, u64, i64, i64)> = Mutex::new((0, 0, 0, 0));
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

pub static WANTED: LazyLock<bool> =
    LazyLock::new(|| std::env::var("WINMAC_MOUSE_CAMERA").is_ok_and(|v| v.trim().eq_ignore_ascii_case("direct")));
static CAMERA_SENS: LazyLock<f32> = LazyLock::new(|| {
    std::env::var("WINMAC_MOUSE_CAMERA_SENS")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && (0.00005..=0.05).contains(v))
        .unwrap_or(DEFAULT_CAMERA_SENS)
});

thread_local! {
    /// Calls of `look_pull` under way on this thread: `(real_ret, block)`.
    static LOOK_CALLS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}

fn now_us() -> u64 {
    START.elapsed().as_micros() as u64 + 1
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 3) == 0
}

/// The hook is placed: `base` is the image, `after` the return stub's address.
pub fn installed(base: usize, after: usize) {
    AFTER.store(after, Ordering::Relaxed);
    BASE.store(base, Ordering::Release);
}

pub fn sensitivity() -> f32 {
    *CAMERA_SENS
}

/// From the mouse's poll: the bridge's motion in points while captured. Says whether it went to the
/// camera (then the right stick stays at rest).
pub fn feed(captured: bool, dx: f64, dy: f64) -> bool {
    if BASE.load(Ordering::Relaxed) == 0 {
        return false;
    }
    CAPTURED.store(captured, Ordering::Relaxed);
    let wheel = is_radial_wheel_active();
    WHEEL_OPEN.store(wheel, Ordering::Relaxed);
    let last = LAST_LOOK_US.load(Ordering::Relaxed);
    let live = captured && !wheel && last != 0 && now_us().saturating_sub(last) < LIVE_US;
    if live {
        CAM_DX.fetch_add((dx * 1000.0) as i64, Ordering::Relaxed);
        CAM_DY.fetch_add((dy * 1000.0) as i64, Ordering::Relaxed);
    } else {
        CAM_DX.store(0, Ordering::Relaxed);
        CAM_DY.store(0, Ordering::Relaxed);
    }
    live
}

fn take_motion(block: usize) -> (i64, i64) {
    let now = now_us();
    let last = LAST_LOOK_US.swap(now, Ordering::Relaxed);
    let mut latch = BLEND_LATCH.lock().unwrap_or_else(|e| e.into_inner());
    let (last_block, last_us, last_dx, last_dy) = *latch;
    if block != last_block && last_block != 0 && now.saturating_sub(last_us) < BLEND_US {
        return (last_dx, last_dy);
    }
    let dx = CAM_DX.swap(0, Ordering::AcqRel);
    let dy = CAM_DY.swap(0, Ordering::AcqRel);
    let (dx, dy) = if last == 0 || now.saturating_sub(last) >= LIVE_US { (0, 0) } else { (dx, dy) };
    *latch = (block, now, dx, dy);
    (dx, dy)
}

/// At `look_pull`'s entry: `ret_slot` is its return address on the stack, `block` its first argument.
/// The return address is kept and replaced with the stub's, which calls [`returned`].
///
/// # Safety
/// `ret_slot` is the live return-address slot of the call.
pub unsafe extern "C" fn entered(ret_slot: *mut u64, block: u64) {
    if !ptr_ok(block) {
        return;
    }
    // SAFETY: the caller's promise.
    let ret = unsafe { ret_slot.read() };
    LOOK_CALLS.with(|c| c.borrow_mut().push((ret, block)));
    // SAFETY: as above.
    unsafe { ret_slot.write(AFTER.load(Ordering::Relaxed) as u64) };
}

/// From the stub, after `look_pull` returned: adds the motion to the block; answers where to go back to.
pub extern "C" fn returned() -> u64 {
    let Some((ret, block)) = LOOK_CALLS.with(|c| c.borrow_mut().pop()) else {
        std::process::abort();
    };
    if !CAPTURED.load(Ordering::Relaxed) || WHEEL_OPEN.load(Ordering::Relaxed) {
        LAST_LOOK_US.store(now_us(), Ordering::Relaxed);
        return ret;
    }
    let (dx, dy) = take_motion(block as usize);
    if dx == 0 && dy == 0 {
        return ret;
    }
    let base = BASE.load(Ordering::Relaxed);
    let sens = *CAMERA_SENS / 1000.0;
    // SAFETY: `block` is the live `LookInputBlock` its function just filled; the engine time lies in `.data`.
    unsafe {
        let zoom_x = (block as *const u8).add(0x30).cast::<f32>().read_unaligned();
        let zoom_y = (block as *const u8).add(0x34).cast::<f32>().read_unaligned();
        let sx = if zoom_x.is_finite() && (0.02..=2.0).contains(&zoom_x) { zoom_x } else { 1.0 };
        let sy = if zoom_y.is_finite() && (0.02..=2.0).contains(&zoom_y) { zoom_y } else { 1.0 };
        // The mouse right turns clockwise (-heading), the mouse up (-dy) raises the pitch.
        let dh = -(dx as f32) * sens * sx;
        let dp = -(dy as f32) * sens * sy;
        let heading_ptr = (block as *mut u8).cast::<f32>();
        let pitch_ptr = (block as *mut u8).add(0x04).cast::<f32>();
        let cur_h = heading_ptr.read_unaligned();
        let cur_p = pitch_ptr.read_unaligned();
        heading_ptr.write_unaligned(if cur_h.is_finite() { cur_h + dh } else { dh });
        pitch_ptr.write_unaligned(if cur_p.is_finite() { cur_p + dp } else { dp });
        // The block's "looked lately" fields, as a stick that moved.
        let now_ms = ((base + ENGINE_TIME_MS) as *const u32).read_unaligned();
        (block as *mut u8).add(0x8c).cast::<f32>().write_unaligned(1.0);
        (block as *mut u8).add(0x90).cast::<u32>().write_unaligned(now_ms);
        (block as *mut u8).add(0x94).write(1);
    }
    ret
}

/// # Safety
/// `entries` may be any value.
unsafe fn hud_comp_visible(base: usize, entries: u64, count: usize, hash: u32) -> bool {
    let (mut lo, mut hi) = (0usize, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = entries + (mid * 16) as u64;
        // SAFETY: the caller checked `entries` points at a table of `count` entries.
        let entry_hash = unsafe { (entry as *const u32).read_unaligned() };
        match entry_hash.cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                // SAFETY: each pointer is checked before it is read through.
                unsafe {
                    let comp = ((entry + 8) as *const u64).read_unaligned();
                    if !ptr_ok(comp) {
                        return false;
                    }
                    let vtbl = (comp as *const u64).read_unaligned();
                    if !ptr_ok(vtbl)
                        || ((vtbl + 0x28) as *const u64).read_unaligned()
                            != (base + HUD_STD_STATE_VFN) as u64
                    {
                        return false;
                    }
                    if ((comp + 0x3a) as *const u8).read() != 2
                        || ((comp + 0x38) as *const u16).read_unaligned() != 0
                    {
                        return false;
                    }
                    let vis = ((comp + 0x34) as *const u32).read_unaligned();
                    return (vis & 2) != 0 || (vis & 1) == 0;
                }
            }
        }
    }
    false
}

/// The HUD table, when it is there: `(entries, count)`.
unsafe fn hud_table(base: usize) -> Option<(u64, usize)> {
    // SAFETY: `base + UI_HUD_MGR` lies in the known build's `.data`; the
    // manager is checked before it is read through.
    unsafe {
        let mgr = ((base + UI_HUD_MGR) as *const u64).read_unaligned();
        if !ptr_ok(mgr) {
            return None;
        }
        let entries = ((mgr + 0x20) as *const u64).read_unaligned();
        let count = ((mgr + 0x28) as *const u16).read_unaligned() as usize;
        ((1..=4096).contains(&count) && ptr_ok(entries)).then_some((entries, count))
    }
}

/// Whether the title shows its weapon / equipment / radio wheel
/// (`hud_quick_select`), and no pause or shop menu.
pub fn is_radial_wheel_active() -> bool {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return false;
    }
    // SAFETY: `BASE` is set only for the known build; the RVAs lie in its `.data`.
    unsafe {
        if *((base + UI_FRONTEND_ACTIVE) as *const u8) != 0
            || *((base + USER_PAUSE) as *const u8) != 0
            || *((base + MENU_PAUSE) as *const u8) != 0
            || *((base + SYS_PAUSE) as *const u8) != 0
            || ((base + LOCAL_PLAYER) as *const u64).read_unaligned() == 0
        {
            return false;
        }
        if let Some((entries, count)) = hud_table(base) {
            if hud_comp_visible(base, entries, count, HUD_PAUSE_MENU)
                || hud_comp_visible(base, entries, count, HUD_SHOP_MENU)
            {
                return false;
            }
            return hud_comp_visible(base, entries, count, HUD_QUICK_SELECT);
        }
    }
    false
}
