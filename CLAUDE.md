# CLAUDE.md — Pandemonium! in Rust

Hand-over for future sessions. What is done and what is open: **PLAN.md** (keep it current).

## Goal

A native port of Pandemonium! (1996) with recomp_kit: the player's own EXE recompiled to native
code (Cranelift), Windows and DirectX in Rust (`win32` crate), playable on Windows and Linux.
Only code is shared; players supply their own game files. **Never commit anything derived
from the EXE** (translated code, extracted data). `game_files/` is git-ignored. Function
boundaries (`data/functions.json`) and our notes by address (`data/symbols.txt`) are fine.

## Rules

- Confirm before anything outward-facing or destructive (pushing, deleting).
- Clean Rust first, performance later.
- The GPU is never the limit with this old game: a low frame rate is CPU side (game code,
  our code, draw calls, driver). Measure (recomp_kit GUIDE 8a).
- Better than the original: glitches are fixed whether or not the original has them.
- **No environment variables, ever** (also not for scripted tests). They stay set until
  deleted by hand and every shell writes them differently. Temporary things (file paths,
  screenshots, scripted input, debug and comparison switches) are command-line arguments of
  the EXE. Permanent settings that do not come from the game belong in the port's own menu
  (registry). Cheat keys: Cargo feature `cheats`, never in a release. Never add an `env()`
  switch and never tell anyone to set an environment variable (recomp_kit GUIDE section 0).
- **Do not be lazy. Finish what was reported.** Done means every part of the report is fixed
  and checked (screenshot or test), not the first cause found. Example: "the vehicle is
  blurry and flickers in motion" is not done when the wheels are fixed and the body is
  ignored. What turns up along the way and belongs to the problem is investigated now, not
  mentioned in passing (unrelated finds go into PLAN.md). If something stays open, say so
  plainly with the reason. Never call a partial fix done.
- Replay recordings with exactly the settings they were made with.

## How it works

- The framework, copied from recomp_kit into `crates/` (`recomp`: discovery, lifter, JIT,
  runtime; `win32`: the Windows layer; `tools`: `rtools`). This project's own copy: change it
  freely, with a test for the lifter (`crates/recomp/tests/`). recomp_kit's docs/GUIDE.md is
  the way through a new port, docs/LESSONS.md the known traps. A fix that other games need
  too: also into recomp_kit (ask the user).
- `src/lib.rs`: `Identity` (names, paths, registry key, CD) and `impl Game` (functions,
  self-modifying code, hooks, extensions), `GAME`; `src/main.rs` runs it.
- `launcher/`: the launcher (recomp_kit's `crates/launcher`, a workspace of its own:
  `cargo build --release --manifest-path launcher/Cargo.toml`); `launcher/src/look.rs` its
  look, in the style of the game's menus (GUIDE 8g).
- `src/hooks.rs`: game functions replaced by Rust (`call_original` runs the game's own).
- `data/symbols.txt`: what we know about the game's functions and data, by address.
- Switches are command-line options of the EXE (`recomp::config::env` reads `--name=value`,
  or `--name` alone for 1; no environment variable is read): `--trace-api` every import call,
  `--trace-msg` window messages, `--watch` where the game is every 2 s, `--shot=file.png`
  screenshots (`{t}` the time, `{n}` a number; `--shot-every=0` every picture shown,
  `--shot-from=ms` from then on: motion picture by picture), `--input=@file.txt` or
  `--input="5000:click@320,240 8000:Enter"` scripted input (`S*3000` holds S 3 s; from
  PowerShell's Start-Process use the file), `--picture-log=file` each picture's time, wait
  and draws, `--places-log=file` what the pictures between frames show and when,
  `--frame-log` their cost, `--record=file.txt`
  records input, `--no-video`, `--window=1280x960`, `--count=file` calls per function. The
  EXE's path, if given, is the first argument that is not an option.

## Known facts about the game

- Pandemonium! (Crystal Dynamics, 1996), US CD. EXE: PANDY3.EXE, the 3Dfx build (Glide 2),
  MSVC with .reloc. XANLIB.DLL (base 0x90000000) decodes and plays the Xan videos
  (`Game::dlls`). DirectSound for sound, CD audio (tracks 2..31) through MCI for music.
- Install: SETUP.CNF [Full3]; RESOURCE.CNF = FULL3.CNF (made in `on_start`); levels in
  LEVEL*.PKG, JESTERS.PKG. Registry key HKLM\SOFTWARE\Crystal Dynamics\Pandemonium\1.00
  (InstalledTo, CDPath = D:\).
- The game's start dialog "Pandemonium Direct Draw Configuration" (0x4397b0) is skipped by a
  hook (full screen chosen); the game starts with the intro videos. `--input` for the main
  menu: `4000:Escape 6000:Escape` skip the intros, then PgUp/X choose, Enter takes it. Keys in
  the game: A/S walk, Space jump, Escape the pause menu (the game's menu bar, shown by us as an
  overlay menu). The pad (`src/pad.rs`, `pad@A*300` in `--input`): A skips videos, takes menu
  items and jumps, D-pad/stick walk, Start pauses.
- 0x40a8c0: the main window's procedure (WM_PAINT draws with Rectangle/FillRect).

## Next steps

See PLAN.md.
