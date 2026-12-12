#!/bin/bash
# Launches the title through WinMac with the settings this fork
# found good on an M5 Pro 24 GB (2026-12-12). Every setting below can be overridden from the environment, which
# is how a launcher can drive it. The run's log goes to WinMac's bench-logs/<tag>.log.
#
#   WM_GAME_EXE=/path/to/title.exe tools/macos/play-tuned.sh
#   WM_GAME_EXE=... WM_OUTPUT=1920x1080 tools/macos/play-tuned.sh   # one setting changed
set -u

WM_ROOT="${WM_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}"
WM_GAME_EXE="${WM_GAME_EXE:?set WM_GAME_EXE to the full macOS path of the game executable}"
WM_CONSOLE="${WM_CONSOLE:-series-x}"          # series-s | series-x
WM_OUTPUT="${WM_OUTPUT:-2560x1440}"           # 1280x720 1664x936 1920x1080 (Series S at most) 2560x1440 3840x2160
WM_RENDER_SCALE="${WM_RENDER_SCALE:-0.6}"     # internal size as a part of the output (0.3-1.0)
WM_RAYS="${WM_RAYS:-compute}"                 # compute = ray tracing on, 0 = off
WM_LOW_EFFECTS="${WM_LOW_EFFECTS:-1}"         # 1: ray tracing, shadows, volumetrics at the Series S values
WM_FPS_CAP="${WM_FPS_CAP:-60}"                # the title's frame-rate cap (its own default is 30)
WM_FG="${WM_FG:-1}"                           # MetalFX frame generation
WM_CROWD="${WM_CROWD:-0.6}"
WM_TRAFFIC="${WM_TRAFFIC:-0.6}"
WM_DRAW_SCALE="${WM_DRAW_SCALE:-1.5}"         # object detail distance, 0.2-4
WM_SHARPNESS="${WM_SHARPNESS:-0.5}"
WM_FIRST_PERSON="${WM_FIRST_PERSON:-1}"       # start in first person (fn+F7 switches)
WM_MOUSE_CAMERA="${WM_MOUSE_CAMERA:-1}"       # mouse turns the camera directly
WM_KEYBOARD_DRIVING="${WM_KEYBOARD_DRIVING:-1}"
WM_LMB_MELEE="${WM_LMB_MELEE:-1}"
WM_TAG="${WM_TAG:-launcher-$(date +%Y%m%d-%H%M%S)}"

[ -x "$WM_ROOT/tools/macos/play-logged.sh" ] || { echo "WinMac not found at $WM_ROOT" >&2; exit 1; }
[ -f "$WM_GAME_EXE" ] || { echo "game executable not found: $WM_GAME_EXE" >&2; exit 1; }

export WINMAC_GAME_EXE="$WM_GAME_EXE"
export WINMAC_CONSOLE="$WM_CONSOLE"
export WINMAC_OUTPUT="$WM_OUTPUT"
export WINMAC_RENDER_SCALE="$WM_RENDER_SCALE"
export WINMAC_FORCE_FIDELITYFX=1              # the FidelityFX path, which MetalFX and its frame generation need
export RAYS="$WM_RAYS"
export WINMAC_METALFX_FG="$WM_FG"
export WINMAC_CROWD_DENSITY="$WM_CROWD"
export WINMAC_TRAFFIC_DENSITY="$WM_TRAFFIC"
export WINMAC_DRAW_SCALE="$WM_DRAW_SCALE"
export WINMAC_METAL_PRESENT_FILTER=metalfx
# Key bindings over the PC layout, e.g. "X=Space/C,MOVE_UP=Up" (docs: crates/winmac-hle/src/modules/gameinput_binds.rs).
export WINMAC_KEYMAP=pc
export WINMAC_ESC_RELEASES_MOUSE="${WM_ESC_RELEASES_MOUSE:-1}"   # plain Esc also gives the cursor back (still pauses)
[ -n "${WM_KEYBINDS:-}" ] && export WINMAC_KEYBINDS="$WM_KEYBINDS"
export WINMAC_METALFX_SHARPNESS="$WM_SHARPNESS"
export WINMAC_FIRST_PERSON="$WM_FIRST_PERSON"
export WINMAC_KEYBOARD_DRIVING="$WM_KEYBOARD_DRIVING"
export WINMAC_LMB_MELEE="$WM_LMB_MELEE"
[ "$WM_MOUSE_CAMERA" = 1 ] && export WINMAC_MOUSE_CAMERA=direct

# Fields of the title's settings block (offsets from larp's table): the frame-rate cap, and with WM_LOW_EFFECTS the
# Series S values of the ray-tracing structures, sun / local / see-through / tinted / grass shadows and volumetric light.
frame_set="0x660:u32:$WM_FPS_CAP"
[ "$WM_LOW_EFFECTS" = 1 ] && frame_set="$frame_set,0x4f8:u32:0,0x4a0:u32:1,0x4b8:u32:0,0x59c:u32:0,0x5a0:u32:0,0x5a4:u32:0,0x5e0:u32:0"
export WINMAC_FRAME_SET="$frame_set"

# Series S: its streaming budget raised to Series X's (6236 MB); Series X has that already.
if [ "$WM_CONSOLE" = series-s ]; then
    export WINMAC_STREAM_BUDGET=6236 WINMAC_STREAM_BUDGET_RAISE=1
fi

log="$WM_ROOT/bench-logs/$WM_TAG.log"
echo "WinMac: $WM_CONSOLE, output $WM_OUTPUT x$WM_RENDER_SCALE, rays $WM_RAYS, FG $WM_FG, log $log"

# Stopping this script (the launcher's Stop) ends the title and WinMac's Wine server too.
stop_game() {
    pkill -f "release/winmac.exe" 2>/dev/null
    WINEPREFIX="$WM_ROOT/target/wineprefix-play" "$WM_ROOT/target/wine-cx/bin/wineserver" -k 2>/dev/null
    [ -n "${tailer:-}" ] && kill "$tailer" 2>/dev/null
}
trap 'stop_game; exit 143' TERM INT HUP

"$WM_ROOT/tools/macos/play-logged.sh" "$WM_TAG" &
game=$!
# The log, as it grows, to this script's output (the launcher's console).
for _ in $(seq 50); do [ -f "$log" ] && break; sleep 0.2; done
tail -n +1 -F "$log" 2>/dev/null > >(sed -u 's/\x1b\[[0-9;]*m//g') &
tailer=$!
wait "$game"
status=$?
sleep 1
kill "$tailer" 2>/dev/null
exit "$status"
