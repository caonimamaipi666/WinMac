//! The hooks placed in the title's own code. For the Metal structures'
//! memory (`WINMAC_METAL_RT_FREE`): the table is the profile's `[bvh]`, else
//! `winmac_game::hooks` (`crate::tables::bvh`). For the crowd and traffic
//! densities and the draw distance (`winmac_hle::population`): the table is
//! `winmac_game::hooks`. The detours are the loader's.

use std::sync::atomic::{AtomicUsize, Ordering};

/// `xmem_alloc_wc_256_or_break` and `xmem_free_bvh` as they were.
static BVH_ALLOC: AtomicUsize = AtomicUsize::new(0);
static BVH_FREE: AtomicUsize = AtomicUsize::new(0);

/// Beside `xmem_alloc_wc_256_or_break(size)`: the function as it was makes the block, and the
/// layer remembers it (`winmac_gpu::bvh::structure_block`). The title's structure memory
/// stays the title's.
extern "system" fn bvh_alloc(size: u64) -> u64 {
    // SAFETY: the function as it was, which takes the size and returns the address.
    let original: extern "system" fn(u64) -> u64 = unsafe { std::mem::transmute(BVH_ALLOC.load(Ordering::Acquire)) };
    let at = original(size);
    winmac_hle::bvh::structure_block(at, size);
    at
}

/// Beside `xmem_free_bvh(memory)`: the layer ends what it holds at the address
/// (`winmac_gpu::bvh::structure_freed`), then the function as it was gives the memory back;
/// its `rax` is passed back.
extern "system" fn bvh_freed(memory: u64) -> u64 {
    winmac_hle::bvh::structure_freed(memory);
    // SAFETY: the function as it was, which takes the address.
    let original: extern "system" fn(u64) -> u64 = unsafe { std::mem::transmute(BVH_FREE.load(Ordering::Acquire)) };
    original(memory)
}

/// mac (`WINMAC_METAL_RT`): where the title counts its failed allocations of structure memory, for the
/// counters' line.
/// Read only where the structure memory's alloc is the code the table names.
pub fn bvh_failures(base: usize) {
    let Ok(Some((table, _))) = crate::tables::bvh(None) else { return };
    let (alloc, Some(at)) = (&table.alloc, table.alloc_fail) else { return };
    // SAFETY: the image is mapped at `base`; the entry's bytes are read.
    if unsafe { std::slice::from_raw_parts((base + alloc.rva) as *const u8, alloc.entry.len()) } == &alloc.entry[..] {
        winmac_hle::bvh::alloc_failures_at(base + at);
    }
}

/// mac (`WINMAC_METAL_RT_FREE=1`): detours `xmem_alloc_wc_256_or_break`
/// and `xmem_free_bvh` in the image at `base`, both or neither (both entries compared first),
/// to observe them, and gives `winmac_gpu::bvh` the structure arena's global. Call before the
/// title runs.
pub fn bvh_memory(base: usize) -> bool {
    let (table, origin) = match crate::tables::bvh(None) {
        Ok(Some(found)) => found,
        Ok(None) => {
            tracing::warn!("hook: none in the table (xmem_alloc_wc_256_or_break, xmem_free_bvh, g_mem_bvh_arena_q): WINMAC_METAL_RT_FREE does nothing");
            return false;
        }
        Err(why) => {
            tracing::warn!("hook: {why}: WINMAC_METAL_RT_FREE does nothing");
            return false;
        }
    };
    let (alloc, free) = (&table.alloc, &table.free);
    // SAFETY: the image is mapped at `base`; each entry's bytes are read.
    let differs = [("xmem_alloc_wc_256_or_break", alloc), ("xmem_free_bvh", free)]
        .into_iter()
        .find(|(_, f)| unsafe { std::slice::from_raw_parts((base + f.rva) as *const u8, f.entry.len()) } != &f.entry[..]);
    if let Some((name, f)) = differs {
        tracing::warn!("hook: {name} at title+{:#x} is not the code the table names ({origin}): WINMAC_METAL_RT_FREE does nothing", f.rva);
        return false;
    }
    winmac_hle::bvh::arena_at(base + table.arena);
    if let Some(at) = table.alloc_fail {
        winmac_hle::bvh::alloc_failures_at(base + at);
    }
    let placed = [
        ("xmem_alloc_wc_256_or_break", alloc, bvh_alloc as *const () as usize, &BVH_ALLOC),
        ("xmem_free_bvh", free, bvh_freed as *const () as usize, &BVH_FREE),
    ];
    for (name, f, hook, original) in placed {
        // SAFETY: the image is mapped at `base`, its entries compared above (the code the table names), and
        // no title code runs yet. Each detour alone only observes and runs the function as it was.
        match unsafe { winmac_loader::detour(base + f.rva, &f.entry, &f.rip_relative, hook, original) } {
            Ok(()) => tracing::debug!("hook: {name} at title+{:#x} (Metal structures' frees)", f.rva),
            Err(e) => {
                tracing::warn!("hook: {name} at title+{:#x} not placed: {e}", f.rva);
                return false;
            }
        }
    }
    println!("metal rt       the title's structure memory's alloc and free are observed ({origin}; WINMAC_METAL_RT_FREE=1)");
    true
}

/// The density getters as they were.
static ORIG_CROWD_ACTIVE: AtomicUsize = AtomicUsize::new(0);
static ORIG_CROWD: AtomicUsize = AtomicUsize::new(0);
static ORIG_CROWD_PLACES: AtomicUsize = AtomicUsize::new(0);
static ORIG_TRAFFIC: AtomicUsize = AtomicUsize::new(0);
static ORIG_TRAFFIC_PARKED: AtomicUsize = AtomicUsize::new(0);

/// What each group's answers are multiplied by (`winmac_hle::population` keeps them).
static SCALE_CROWD_ACTIVE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1.0_f32.to_bits());
static SCALE_CROWD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1.0_f32.to_bits());
static SCALE_TRAFFIC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1.0_f32.to_bits());

// The getter as it was, then its answer in xmm0 times the scale.
macro_rules! density_hook {
    ($name:ident, $orig:ident, $scale:ident) => {
        #[unsafe(naked)]
        extern "C" fn $name() {
            core::arch::naked_asm!(
                "pushfq",
                "sub rsp, 0x20",
                "call qword ptr [rip + {orig}]",
                "vmulss xmm0, xmm0, dword ptr [rip + {scale}]",
                "add rsp, 0x20",
                "popfq",
                "ret",
                orig = sym $orig,
                scale = sym $scale,
            )
        }
    };
}

density_hook!(crowd_active_hook, ORIG_CROWD_ACTIVE, SCALE_CROWD_ACTIVE);
density_hook!(crowd_hook, ORIG_CROWD, SCALE_CROWD);
density_hook!(crowd_places_hook, ORIG_CROWD_PLACES, SCALE_CROWD);
density_hook!(traffic_hook, ORIG_TRAFFIC, SCALE_TRAFFIC);
density_hook!(traffic_parked_hook, ORIG_TRAFFIC_PARKED, SCALE_TRAFFIC);

type DensityHook<'a> = (&'a str, &'a winmac_game::hooks::Function, usize, &'a AtomicUsize);

/// Whether every function of `group` starts in the image at `base` with the bytes the table has.
fn group_matches(base: usize, group: &[DensityHook]) -> bool {
    group.iter().all(|&(name, f, _, _)| {
        // SAFETY: the image is mapped at `base`; the entry's bytes are read.
        let same = unsafe { std::slice::from_raw_parts((base + f.rva) as *const u8, f.entry.len()) } == f.entry;
        if !same {
            tracing::warn!("hook: {name} at title+{:#x} is not the code the table names", f.rva);
        }
        same
    })
}

/// Detours every function of `group`; `false` at the first not placed.
fn place_group(base: usize, group: &[DensityHook]) -> bool {
    group.iter().all(|&(name, f, hook, original)| {
        // SAFETY: the image is mapped at `base`, the group's entries were compared with the table
        // (`group_matches`), and no title code runs yet. Each detour runs the function as it was.
        match unsafe { winmac_loader::detour(base + f.rva, f.entry, f.rip_relative, hook, original) } {
            Ok(()) => {
                tracing::debug!("hook: {name} at title+{:#x}", f.rva);
                true
            }
            Err(e) => {
                tracing::warn!("hook: {name} at title+{:#x} not placed: {e}", f.rva);
                false
            }
        }
    })
}

/// `WINMAC_CROWD_DENSITY`, `WINMAC_TRAFFIC_DENSITY`: detours the title's density getters in the image at
/// `base`, a group only where its switch is set and every entry of the group is the code the table
/// names (all compared before any is written). A group not placed stays at 1. Call before the title runs.
pub fn population(base: usize) {
    winmac_hle::population::read_switches();
    let (crowd_asked, traffic_asked) = (winmac_hle::population::crowd_asked(), winmac_hle::population::traffic_asked());
    if !crowd_asked && !traffic_asked {
        return;
    }
    let Some(p) = winmac_game::hooks::hooks().population.as_ref() else {
        tracing::warn!("hook: none in the table (the density getters): WINMAC_CROWD_DENSITY and WINMAC_TRAFFIC_DENSITY do nothing");
        return;
    };
    let crowd: [DensityHook; 3] = [
        ("the crowd's active share", &p.crowd_active, crowd_active_hook as *const () as usize, &ORIG_CROWD_ACTIVE),
        ("the crowd density", &p.crowd, crowd_hook as *const () as usize, &ORIG_CROWD),
        ("the crowd density at set places", &p.crowd_places, crowd_places_hook as *const () as usize, &ORIG_CROWD_PLACES),
    ];
    let traffic: [DensityHook; 2] = [
        ("the traffic density", &p.traffic, traffic_hook as *const () as usize, &ORIG_TRAFFIC),
        ("the parked traffic density", &p.traffic_parked, traffic_parked_hook as *const () as usize, &ORIG_TRAFFIC_PARKED),
    ];
    let crowd_ok = crowd_asked && group_matches(base, &crowd) && place_group(base, &crowd);
    let traffic_ok = traffic_asked && group_matches(base, &traffic) && place_group(base, &traffic);
    winmac_hle::population::set_hook_targets(&SCALE_CROWD_ACTIVE, &SCALE_CROWD, &SCALE_TRAFFIC);
    winmac_hle::population::mark_hooked(crowd_ok, traffic_ok);
    let says = |asked: bool, ok: bool, value: f32| match (asked, ok) {
        (false, _) => "not set, no hook".to_owned(),
        (true, false) => "1, its hooks not placed".to_owned(),
        (true, true) => value.to_string(),
    };
    println!(
        "population     crowd density {}, traffic density {} (WINMAC_CROWD_DENSITY, WINMAC_TRAFFIC_DENSITY)",
        says(crowd_asked, crowd_ok, winmac_hle::population::crowd()),
        says(traffic_asked, traffic_ok, winmac_hle::population::traffic()),
    );
}

/// `WINMAC_DRAW_SCALE`: holds the title's world detail distance scale at the title's own value times the
/// switch (`winmac_hle::population::hold_detail`). The global is found from the start-up code that stores
/// it, and only where that code is what the table names; no title code is changed. Call before the title runs.
pub fn draw_scale(base: usize) {
    let Some(scale) = winmac_hle::population::draw_scale() else { return };
    let Some(store) = winmac_game::hooks::hooks().detail_scale.as_ref() else {
        tracing::warn!("hook: none in the table (the world detail scale): WINMAC_DRAW_SCALE does nothing");
        return;
    };
    // SAFETY: the image is mapped at `base`; the code's bytes are read.
    let code = unsafe { std::slice::from_raw_parts((base + store.rva) as *const u8, store.code.len()) };
    let Some(at) = (code == store.code).then(|| store.global(code)).flatten() else {
        tracing::warn!("hook: the code at title+{:#x} is not the code the table names: WINMAC_DRAW_SCALE does nothing", store.rva);
        return;
    };
    // SAFETY: the f32 global the title's own start-up code stores, in the image mapped for the process's life.
    unsafe { winmac_hle::population::hold_detail(base + at, scale) };
    println!("draw distance  the world detail scale is held at {scale} of the title's own (WINMAC_DRAW_SCALE)");
}

// Local port from larp (`apps/larp` `hooks.rs` `first_person`, GPL-3).
/// The camera selector as it was, the accessor of the object holding the view mode, and the mode's offset.
static FIRST_PERSON_SELECT: AtomicUsize = AtomicUsize::new(0);
static FIRST_PERSON_STATE: AtomicUsize = AtomicUsize::new(0);
static FIRST_PERSON_MODE_AT: AtomicUsize = AtomicUsize::new(0);

/// At the entry of the camera selector, on the title's camera thread (`winmac_hle::firstperson`).
extern "C" fn first_person_selecting() {
    // SAFETY: the title's own accessor, which takes no arguments, called on the camera thread as the
    // title calls it.
    let state = unsafe { std::mem::transmute::<usize, extern "C" fn() -> usize>(FIRST_PERSON_STATE.load(Ordering::Acquire)) }();
    if state != 0 {
        // SAFETY: the live object whose view mode the title's own test reads.
        unsafe { winmac_hle::firstperson::selecting((state + FIRST_PERSON_MODE_AT.load(Ordering::Acquire)) as *mut u32) };
    }
}

/// In place of the camera selector, whose arguments are not known: the flags and every register a caller
/// may pass something in are kept over [`first_person_selecting`], then the selector runs as it was.
#[unsafe(naked)]
extern "C" fn first_person_select() {
    core::arch::naked_asm!(
        "pushfq",
        "push rax",
        "push rcx",
        "push rdx",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "sub rsp, 0x88",
        "movups [rsp + 0x20], xmm0",
        "movups [rsp + 0x30], xmm1",
        "movups [rsp + 0x40], xmm2",
        "movups [rsp + 0x50], xmm3",
        "movups [rsp + 0x60], xmm4",
        "movups [rsp + 0x70], xmm5",
        "call {selecting}",
        "movups xmm0, [rsp + 0x20]",
        "movups xmm1, [rsp + 0x30]",
        "movups xmm2, [rsp + 0x40]",
        "movups xmm3, [rsp + 0x50]",
        "movups xmm4, [rsp + 0x60]",
        "movups xmm5, [rsp + 0x70]",
        "add rsp, 0x88",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "popfq",
        "jmp qword ptr [rip + {original}]",
        selecting = sym first_person_selecting,
        original = sym FIRST_PERSON_SELECT,
    )
}

/// The first-person view (`WINMAC_FIRST_PERSON=1` to start with it on, F7 to switch): detours the title's
/// camera selector where its entry is the code the table names. Call before the title runs.
pub fn first_person(base: usize) {
    winmac_hle::firstperson::read_switch();
    let Some(p) = winmac_game::hooks::hooks().first_person.as_ref() else { return };
    let f = &p.select;
    // SAFETY: the image is mapped at `base`; the entry's bytes are read.
    if unsafe { std::slice::from_raw_parts((base + f.rva) as *const u8, f.entry.len()) } != f.entry {
        println!("first person   not placed: the camera selector at title+{:#x} is not the code expected", f.rva);
        return;
    }
    FIRST_PERSON_STATE.store(base + p.view_state, Ordering::Release);
    FIRST_PERSON_MODE_AT.store(p.view_mode_at, Ordering::Release);
    // SAFETY: the entry was compared above, the image is mapped at `base` and no title code runs yet;
    // the hook keeps the selector's registers and stack.
    match unsafe {
        winmac_loader::detour(base + f.rva, f.entry, f.rip_relative, first_person_select as *const () as usize, &FIRST_PERSON_SELECT)
    } {
        Ok(()) => {
            winmac_hle::firstperson::mark_hooked();
            // The selector's bytes name build 1.0.2.1: the vehicle and weapon reads are for it too.
            let (driving, melee) = winmac_hle::vehicle::install(base);
            println!("kbm extras     keyboard driving {driving}, left-button melee {melee} (WINMAC_KEYBOARD_DRIVING, WINMAC_LMB_MELEE)");
            println!(
                "first person   hook placed (F7 switches; starts {})",
                if winmac_hle::firstperson::on() { "on" } else { "off" }
            );
        }
        Err(e) => println!("first person   not placed: {e}"),
    }
}

// Local port from larp (`larp_hle::mousehook`, GPL-3): the direct mouse camera (`winmac_hle::mousecam`).
static LOOK_PULL: AtomicUsize = AtomicUsize::new(0);

/// In place of `look_pull`, whose arguments past the first are not known: every register a caller may
/// pass something in is kept over `mousecam::entered`, which points the return at [`look_after`].
#[unsafe(naked)]
extern "C" fn look_enter() {
    core::arch::naked_asm!(
        "pushfq",
        "push rax",
        "push rcx",
        "push rdx",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "sub rsp, 0x88",
        "movups [rsp + 0x20], xmm0",
        "movups [rsp + 0x30], xmm1",
        "movups [rsp + 0x40], xmm2",
        "movups [rsp + 0x50], xmm3",
        "movups [rsp + 0x60], xmm4",
        "movups [rsp + 0x70], xmm5",
        "lea rcx, [rsp + 0xc8]",
        "mov rdx, [rsp + 0xb0]",
        "call {entered}",
        "movups xmm0, [rsp + 0x20]",
        "movups xmm1, [rsp + 0x30]",
        "movups xmm2, [rsp + 0x40]",
        "movups xmm3, [rsp + 0x50]",
        "movups xmm4, [rsp + 0x60]",
        "movups xmm5, [rsp + 0x70]",
        "add rsp, 0x88",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "popfq",
        "jmp qword ptr [rip + {original}]",
        entered = sym winmac_hle::mousecam::entered,
        original = sym LOOK_PULL,
    )
}

/// Where `look_pull` returns to instead of its caller: its rax and xmm0 kept over `mousecam::returned`,
/// then on to the caller.
#[unsafe(naked)]
extern "C" fn look_after() {
    core::arch::naked_asm!(
        "push rax",
        "sub rsp, 0x38",
        "movups [rsp + 0x20], xmm0",
        "call {returned}",
        "mov r11, rax",
        "movups xmm0, [rsp + 0x20]",
        "add rsp, 0x38",
        "pop rax",
        "jmp r11",
        returned = sym winmac_hle::mousecam::returned,
    )
}

/// `WINMAC_MOUSE_CAMERA=direct`: detours the title's `look_pull` where its entry is that build's.
pub fn mouse_camera(base: usize) {
    use winmac_hle::mousecam::{LOOK_PULL as AT, LOOK_PULL_PROLOGUE as ENTRY};
    if !*winmac_hle::mousecam::WANTED {
        return;
    }
    // SAFETY: the image is mapped at `base`; the entry's bytes are read.
    if unsafe { std::slice::from_raw_parts((base + AT) as *const u8, ENTRY.len()) } != ENTRY {
        println!("mouse camera   not placed: the look function at title+{AT:#x} is not the code expected");
        return;
    }
    winmac_hle::mousecam::installed(base, look_after as *const () as usize);
    // SAFETY: the entry was compared above and no title code runs yet; the hook keeps the registers.
    match unsafe { winmac_loader::detour(base + AT, &ENTRY, &[], look_enter as *const () as usize, &LOOK_PULL) } {
        Ok(()) => println!(
            "mouse camera   direct: the mouse turns the title's look input ({} rad per point, WINMAC_MOUSE_CAMERA_SENS)",
            winmac_hle::mousecam::sensitivity()
        ),
        Err(e) => {
            winmac_hle::mousecam::installed(0, 0);
            println!("mouse camera   not placed: {e}");
        }
    }
}

// Local port from larp (`larp_game::hooks` `SettingsManager`, GPL-3): the title's settings block, at
// `frame_settings_mgr_apply(manager, settings, flag)` (title+0x1d70c40), dumped (`WINMAC_FRAME_DUMP=1`) and
// changed field by field (`WINMAC_FRAME_SET=<offset>:<u8|u32|f32>:<value>,...`, offsets of the 0x6f8-byte
// block) before the title copies and applies it.
const SETTINGS_APPLY: usize = 0x01D7_0C40;
const SETTINGS_APPLY_ENTRY: [u8; 12] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53];
const SETTINGS_BLOCK: usize = 0x6F8;
static SETTINGS_APPLY_ORIG: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
enum FieldValue {
    U8(u8),
    U32(u32),
    F32(f32),
}

static FRAME_SET: std::sync::OnceLock<Vec<(usize, FieldValue)>> = std::sync::OnceLock::new();

fn frame_set() -> &'static [(usize, FieldValue)] {
    FRAME_SET.get_or_init(|| {
        let Ok(text) = std::env::var("WINMAC_FRAME_SET") else { return Vec::new() };
        text.split(',')
            .filter(|f| !f.trim().is_empty())
            .filter_map(|f| {
                let mut p = f.trim().split(':');
                let off = usize::from_str_radix(p.next()?.trim().trim_start_matches("0x"), 16).ok()?;
                let kind = p.next()?.trim();
                let v = p.next()?.trim();
                let value = match kind {
                    "u8" => FieldValue::U8(v.parse().ok()?),
                    "u32" => FieldValue::U32(v.parse::<i64>().ok()? as u32),
                    "f32" => FieldValue::F32(v.parse().ok()?),
                    _ => return None,
                };
                let size = match value {
                    FieldValue::U8(_) => 1,
                    _ => 4,
                };
                (off + size <= SETTINGS_BLOCK).then_some((off, value))
            })
            .collect()
    })
}

/// At the entry of the title's settings apply: `settings` is the block it is about to make current.
extern "C" fn settings_applying(settings: u64) {
    if settings < 0x1_0000 || settings >> 47 != 0 {
        return;
    }
    let block = settings as *mut u8;
    if std::env::var("WINMAC_FRAME_DUMP").is_ok_and(|v| v == "1") {
        // SAFETY: the title's settings block, 0x6f8 bytes, handed to its apply.
        let bytes = unsafe { std::slice::from_raw_parts(block, SETTINGS_BLOCK) };
        for (i, row) in bytes.chunks(32).enumerate() {
            let hex: String = row.chunks(4).map(|w| w.iter().map(|b| format!("{b:02x}")).collect::<String>() + " ").collect();
            tracing::info!("frame settings dump +{:03x}: {hex}", i * 32);
        }
    }
    for &(off, value) in frame_set() {
        // SAFETY: inside the block (checked when parsed).
        unsafe {
            match value {
                FieldValue::U8(v) => block.add(off).write(v),
                FieldValue::U32(v) => block.add(off).cast::<u32>().write_unaligned(v),
                FieldValue::F32(v) => block.add(off).cast::<f32>().write_unaligned(v),
            }
        }
    }
    if !frame_set().is_empty() {
        tracing::info!(fields = frame_set().len(), "frame settings: fields set before apply (WINMAC_FRAME_SET)");
    }
}

#[unsafe(naked)]
extern "C" fn settings_apply_hook() {
    core::arch::naked_asm!(
        "pushfq",
        "push rax",
        "push rcx",
        "push rdx",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "sub rsp, 0x88",
        "movups [rsp + 0x20], xmm0",
        "movups [rsp + 0x30], xmm1",
        "movups [rsp + 0x40], xmm2",
        "movups [rsp + 0x50], xmm3",
        "movups [rsp + 0x60], xmm4",
        "movups [rsp + 0x70], xmm5",
        "mov rcx, rdx",
        "call {applying}",
        "movups xmm0, [rsp + 0x20]",
        "movups xmm1, [rsp + 0x30]",
        "movups xmm2, [rsp + 0x40]",
        "movups xmm3, [rsp + 0x50]",
        "movups xmm4, [rsp + 0x60]",
        "movups xmm5, [rsp + 0x70]",
        "add rsp, 0x88",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "popfq",
        "jmp qword ptr [rip + {original}]",
        applying = sym settings_applying,
        original = sym SETTINGS_APPLY_ORIG,
    )
}

/// `WINMAC_FRAME_DUMP=1` or `WINMAC_FRAME_SET`: detours the title's settings apply.
pub fn frame_settings(base: usize) {
    let dump = std::env::var("WINMAC_FRAME_DUMP").is_ok_and(|v| v == "1");
    if !dump && frame_set().is_empty() {
        return;
    }
    // SAFETY: the image is mapped at `base`; the entry's bytes are read.
    if unsafe { std::slice::from_raw_parts((base + SETTINGS_APPLY) as *const u8, SETTINGS_APPLY_ENTRY.len()) } != SETTINGS_APPLY_ENTRY {
        println!("frame settings not placed: the apply at title+{SETTINGS_APPLY:#x} is not the code expected");
        return;
    }
    // SAFETY: compared above; no title code runs yet; the hook keeps the registers.
    match unsafe {
        winmac_loader::detour(
            base + SETTINGS_APPLY,
            &SETTINGS_APPLY_ENTRY,
            &[],
            settings_apply_hook as *const () as usize,
            &SETTINGS_APPLY_ORIG,
        )
    } {
        Ok(()) => println!("frame settings hook placed: dump {dump}, {} fields set (WINMAC_FRAME_SET)", frame_set().len()),
        Err(e) => println!("frame settings not placed: {e}"),
    }
}

// Local port from larp (`apps/larp` `hooks.rs` `upscaler_mode`, GPL-3): the title's upscaler pick and the
// FidelityFX path's render size. `frame_upscaler_pick_mode` (title+0x7e93f0) answers 7 (FidelityFX, which
// MetalFX and its frame generation take the place of) only on a Series S, else 6 (the title's own temporal
// upscaler). `WINMAC_FORCE_FIDELITYFX=1` answers 7 where it picked 6 and the caps have 0x40, as its Series S
// branch does. On a device that is not a Series S `frame_upscaler_fsr_render_size` (title+0x28ef680) gives
// the output size; the render size is made `WINMAC_RENDER_SCALE` of it (0.6667 unless set), on 16 pixels.
const PICK_RVA: usize = 0x007E_93F0;
const PICK_ENTRY: [u8; 11] = [0x48, 0x83, 0xEC, 0x28, 0x80, 0x3D, 0x6D, 0xF0, 0x3A, 0x07, 0x00];
const UPSCALER_CAPS_RVA: usize = 0x07B9_846C;
const RENDER_SIZE_RVA: usize = 0x028E_F680;
const RENDER_SIZE_ENTRY: [u8; 5] = [0x41, 0x56, 0x56, 0x57, 0x53];
static PICK_ORIG: AtomicUsize = AtomicUsize::new(0);
static UPSCALER_CAPS: AtomicUsize = AtomicUsize::new(0);
static RENDER_SIZE_ORIG: AtomicUsize = AtomicUsize::new(0);
static RENDER_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

extern "system" fn upscaler_picked() -> u32 {
    // SAFETY: the function as it was, which takes nothing and returns the mode in eax.
    let original: extern "system" fn() -> u32 = unsafe { std::mem::transmute(PICK_ORIG.load(Ordering::Acquire)) };
    let picked = original();
    // SAFETY: the title's caps byte, in its mapped image.
    let caps = unsafe { (UPSCALER_CAPS.load(Ordering::Relaxed) as *const u8).read_volatile() };
    let answered = if picked == 6 && caps & 0x40 != 0 { 7 } else { picked };
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, Ordering::Relaxed) {
        tracing::info!(picked, caps, answered, "upscaler pick (WINMAC_FORCE_FIDELITYFX)");
    }
    answered
}

extern "system" fn fsr_render_size(fsr: usize, width: *mut i32, height: *mut i32, out_width: i32, out_height: i32) -> i32 {
    type Original = extern "system" fn(usize, *mut i32, *mut i32, i32, i32) -> i32;
    // SAFETY: the function as it was.
    let original: Original = unsafe { std::mem::transmute(RENDER_SIZE_ORIG.load(Ordering::Acquire)) };
    original(fsr, width, height, out_width, out_height);
    let scale = f64::from(f32::from_bits(RENDER_SCALE.load(Ordering::Relaxed)));
    let side = |output: i32| {
        let lines = (f64::from(output) * scale / 16.0 + 0.5).floor() as i32;
        lines.min(output / 16).max(1) * 16
    };
    let (w, h) = (side(out_width), side(out_height));
    // SAFETY: the two results the title's function has just written.
    unsafe {
        width.write(w);
        height.write(h);
    }
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, Ordering::Relaxed) {
        tracing::info!("upscaler render size {w}x{h} of {out_width}x{out_height} (WINMAC_RENDER_SCALE {scale})");
    }
    h
}

/// `WINMAC_FORCE_FIDELITYFX=1` and/or `WINMAC_RENDER_SCALE`: detours the render size (always with either),
/// then the pick (with the first).
pub fn upscaler(base: usize) {
    let force = std::env::var("WINMAC_FORCE_FIDELITYFX").is_ok_and(|v| v == "1");
    let scale = std::env::var("WINMAC_RENDER_SCALE").ok().and_then(|v| v.trim().parse::<f32>().ok()).filter(|s| (0.3..=1.0).contains(s));
    if !force && scale.is_none() {
        return;
    }
    let scale = scale.unwrap_or(2.0 / 3.0);
    RENDER_SCALE.store(scale.to_bits(), Ordering::Relaxed);
    let same = |rva: usize, entry: &[u8]| {
        // SAFETY: the image is mapped at `base`; the entry's bytes are read.
        let found = unsafe { std::slice::from_raw_parts((base + rva) as *const u8, entry.len()) };
        found == entry
    };
    if !same(RENDER_SIZE_RVA, &RENDER_SIZE_ENTRY) || (force && !same(PICK_RVA, &PICK_ENTRY)) {
        println!("upscaler       not placed: the title's upscaler code is not the code expected");
        return;
    }
    // SAFETY: compared above; no title code runs yet.
    if let Err(e) = unsafe {
        winmac_loader::detour(base + RENDER_SIZE_RVA, &RENDER_SIZE_ENTRY, &[], fsr_render_size as *const () as usize, &RENDER_SIZE_ORIG)
    } {
        println!("upscaler       not placed: render size: {e}");
        return;
    }
    if force {
        UPSCALER_CAPS.store(base + UPSCALER_CAPS_RVA, Ordering::Relaxed);
        // SAFETY: compared above; no title code runs yet; the entry's RIP-relative displacement is at 6.
        if let Err(e) =
            unsafe { winmac_loader::detour(base + PICK_RVA, &PICK_ENTRY, &[6], upscaler_picked as *const () as usize, &PICK_ORIG) }
        {
            println!("upscaler       pick not placed: {e}");
            return;
        }
    }
    println!("upscaler       FidelityFX path forced {force}, render scale {scale} (WINMAC_FORCE_FIDELITYFX, WINMAC_RENDER_SCALE)");
}
