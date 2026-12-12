# About this fork

This fork of [sahib453/WinMac](https://github.com/sahib453/WinMac) adds a few opt-in switches, tested on an
Apple M5 Pro (16-core GPU, 24 GB). Every switch is **off unless you set it**, so the default behaviour matches
upstream. All of them target game build 1.0.2.1 only. Each hook compares the bytes of the code it patches before
writing, so on any other build it is not placed and the run is unchanged.

中文简介：在上游 WinMac 基础上加了几个可选开关，都默认关闭：Series X 也能用 MetalFX 插帧、内部分辨率按任意比例设、单项画质覆盖、Series S 贴图预算调高、第一人称、鼠标直控视角、键盘开车、空手左键出拳、自定义键位。还有一个一键启动脚本 `tools/macos/play-tuned.sh`。

## Install

Setup is upstream WinMac's (see [README.md](README.md#requirements) for what to have first: Apple's Game Porting
Toolkit `.dmg` in `~/Downloads`, Rosetta, Homebrew, `mingw-w64`, about 15 GB of disk), on this fork's branch:

```bash
git clone -b mac-tuning https://github.com/caonimamaipi666/WinMac.git
cd WinMac
./setup.sh          # about an hour the first time
```

Set `game_dir` in `winmac.toml` to your own copy of the game (build 1.0.2.1), then:

```bash
WM_GAME_EXE="/path/to/game_scarlett_master.exe" tools/macos/play-tuned.sh
```

The first start compiles every shader (10 minutes or more, slow); quit when the counter reaches 0 and start again.
About 24 GB of memory is needed with the defaults; 16 GB machines will likely run out.

中文：`git clone -b mac-tuning` 克隆本分支，跑 `./setup.sh`，在 `winmac.toml` 里填游戏目录，再用上面的 `play-tuned.sh` 启动。第一次启动要编译着色器，等计数到 0 后重开一次。

## Switches

| Switch | What it does |
|---|---|
| `WINMAC_FORCE_FIDELITYFX=1` | The title picks its FidelityFX upscaler only on a Series S; on Series X it uses its own temporal upscaler, so MetalFX and its frame generation never start. This answers FidelityFX there too, the same way the title's Series S branch does. |
| `WINMAC_RENDER_SCALE=<0.3–1.0>` | Internal render size as a fraction of the output on the FidelityFX path, rounded to 16 px. The title's own is 0.667. Needed with the switch above, because on Series X the title would otherwise render at the full output size. |
| `WINMAC_FRAME_SET=<off>:<u8\|u32\|f32>:<value>,...` | Overwrites fields of the title's 0x6F8-byte settings block before `frame_settings_mgr_apply` applies it (offsets as in larp's settings table). Example: Series S ray-tracing, shadow and volumetric values under Series X, plus a 60 fps cap: `0x4f8:u32:0,0x4a0:u32:1,0x4b8:u32:0,0x59c:u32:0,0x5a0:u32:0,0x5a4:u32:0,0x5e0:u32:0,0x660:u32:60`. |
| `WINMAC_FRAME_DUMP=1` | Logs that block in hex at every apply, so the values of two console profiles can be compared. |
| `WINMAC_STREAM_BUDGET_RAISE=1` | Lets `WINMAC_STREAM_BUDGET` go above the title's own streaming budget (pager arena only). For example, Series S with `6236` gets Series X's texture budget. |
| `WINMAC_DRAW_SCALE` | The cap is raised from 1.5 to 4. This is the title's object detail distance, which also decides when people switch to their high-detail models. |
| `WINMAC_FIRST_PERSON=1` | Starts in the title's own first-person view. **F7** (fn+F7 on a Mac keyboard) switches it at any time; the hook is always placed on the supported build. |
| `WINMAC_MOUSE_CAMERA=direct` | Adds mouse motion straight to the title's look input instead of emulating the right stick. Needed in first person, where the stick does not reach the camera. The mouse goes back to the stick while the weapon or radio wheel is open. Sensitivity: `WINMAC_MOUSE_CAMERA_SENS` (radians per point, default 0.0025). |
| `WINMAC_KEYBOARD_DRIVING=1` | In the driver's seat of a car, boat or bike, W / S are gas / brake and the left mouse button is RB. Aircraft are unchanged. |
| `WINMAC_LMB_MELEE=1` | On foot and unarmed, the left mouse button also presses X (melee). |
| `WINMAC_ESC_RELEASES_MOUSE=1` | Plain Esc also gives the cursor back (it still reaches the game and pauses); a click in the window captures again. Upstream frees it only with F8 or Option+Esc. On in `play-tuned.sh`. |
| PC layout defaults | Changed to where this game has its actions: **Space / Enter = A (jump)**, **R = X (reload)**, **Shift = L3 (sprint)**, **Left Ctrl / C / Backspace = B (crouch, back)**. Upstream had Shift = A, Space = X, R = B, which jumped on Shift and crouched on R. The rest is upstream's (docs/macos.md). |
| `WINMAC_KEYBINDS=<ACTION>=<key>/<key>,...` | Rebinds the PC layout (`WINMAC_KEYMAP=pc`): any pad button, trigger, stick direction, walk, or the first-person switch, to keys or mouse buttons. A listed action loses its default keys; `R3=` unbinds. Example: `X=Space/C,MOVE_UP=Up,FIRST_PERSON=F8`. Actions and key names: `crates/winmac-hle/src/modules/gameinput_binds.rs`. Keyboard driving follows `MOVE_UP` / `MOVE_DOWN`. |

For the full Chinese report (per-minute figures, stutter counts, memory, comparison with larp-mac) see
[docs/mac-tuning-report.md](docs/mac-tuning-report.md).

## One-command launch

```bash
WM_GAME_EXE=/path/to/game_scarlett_master.exe tools/macos/play-tuned.sh
```

The defaults are Series X, 2560×1440 output at 0.6 render scale, compute ray tracing, Series S ray-tracing /
shadow / volumetric values, a 60 fps cap, MetalFX frame generation, crowd and traffic at 0.6, detail distance 1.5,
and all four control extras on. Each default can be overridden with the `WM_*` variable at the top of the script.

## Measured (M5 Pro 16-core GPU, 24 GB, the defaults above)

About 12 minutes of play, logged every 5 s:

| | Real fps (median) | Shown with 2× FG (approx.) | GPU per frame |
|---|---:|---:|---:|
| On foot | 16.5 | ~33 | 59 ms |
| Driving | 14.0 | ~28–33 | 69 ms |

A second session (about 24 minutes, two runs, after the first had compiled most pipelines) did better: real fps
averaged 18.0 (median 16.9), about 36 shown with frame generation; on foot 19.4 average (about 39 shown), flying 17.9,
driving 15.4. Long frames fell from 166 to 63 over twice the time.

The run is GPU-bound. Most long frames came while driving through new areas, during pipeline compiles. The Metal
memory wrapped is about 10 GB, and the process about 13–14 GB.

For comparison, Series S at 1920×1080 output and 0.667 render scale, with ray tracing and detail distance 2, ran
at about 20 real fps (about 40 shown).

## Credits

- The first-person hook, the direct mouse camera, the seat and weapon reads, the upscaler-pick and render-size
  hooks, and the settings-block offsets are ported from [larp](https://github.com/larpcity/larp) (GPL-3.0-or-later).
  Parts of those come from Darner (TrustNo1, GPL-3.0).
- Everything else is upstream WinMac (GPL-3.0).
