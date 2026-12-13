# Settings menu (F10) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The port's own settings menu (F10 overlay, launcher tabs) with a "Display" page.

**Architecture:** Implement `Game::options` in `src/lib.rs` with the kit's ready rows
(`crates/win32/src/platform/options.rs`). Add `vsync`/`max_fps` only if the game's logic is
clock-based (GUIDE 8b, 8e).

**Tech Stack:** Rust, recomp_kit `win32` crate, launcher (egui).

**Spec:** `docs/superpowers/specs/2026-12-13-settings-menu-design.md`

## Global Constraints

- No environment variables; test switches are EXE arguments (`--shot`, `--input`, `--window`).
- Never commit anything derived from the EXE.
- No commit trailer / AI attribution in commit messages. Push only after asking.

## Review Focus

- F10 in the game's own pause (Escape, Windows menu bar shown): menu must open/close, game must not see F10.
- Window size changed while a level runs: picture sharp, no stretched or black frame.
- Fullscreen toggled while a level runs: game keeps running, input works.
- Game clock after closing the menu in a level: timers/animation do not jump.
- Launcher before install (no game_files): page shows, saves to registry.txt without crash.

---

### Task 1: Display page

**Files:**
- Modify: `src/lib.rs` (`impl Game for MyGame`)

**Interfaces:**
- Produces: `fn options(&self) -> Vec<win32::platform::options::Page>` returning one page
  `title: "Display"`, rows `fullscreen(), window_size(), anti_aliasing(), textures(),
  frame_rate_display()` in this order.

- [ ] **Step 1:** Add `options` as above (pattern: `motorhead_rust/src/lib.rs:140`).
- [ ] **Step 2:** `cargo build --release` — no errors, no new warnings.
- [ ] **Step 3:** Run main menu: `--input="4000:Escape 6000:Escape 9000:F10"` with `--shot`
  — screenshot shows the overlay with the Display page. Then `11000:F10` closes it.
- [ ] **Step 4:** In a level (New Game, Space into Skull Fortress), F10 open/close; Escape pause
  then F10. Screenshots for each.
- [ ] **Step 5:** `--window=1920x1440` in a level: screenshot sharp (render size, not 640x480
  stretched). Change Window size in the menu while running: still sharp.
- [ ] **Step 6:** `cargo build --release --manifest-path launcher/Cargo.toml`, start launcher:
  Display tab shows the rows.
- [ ] **Step 7:** Commit `Settings menu (F10): Display page`.

### Task 2: Timing — vsync and frame limit

**Files:**
- Modify: `src/lib.rs`, possibly `src/hooks.rs`, `data/symbols.txt`

- [ ] **Step 1:** Find how the game steps its logic: `--trace-api` in a level, look for
  GetTickCount / timeGetTime / QueryPerformanceCounter per frame; find the caller in
  `rtools dis` and note it in `data/symbols.txt`.
- [ ] **Step 2a (clock-based):** add rows `vsync()`, `max_fps()` to Display; call
  `frame_limit::pace` at the swap (`grBufferSwap` path, GUIDE 8e). Check: frame rate holds the
  limit (`frame_rate_display`), game speed unchanged at 30 / 60 / unlimited.
- [ ] **Step 2b (fixed per frame):** no rows; note in PLAN.md Open: frame rate needs GUIDE 8b
  (fixed logic, pictures between).
- [ ] **Step 3:** Pause check: in a level, open F10 for 10 s; the game's timer/animation must
  not jump after closing (GUIDE 8f).
- [ ] **Step 4:** Commit.

### Task 3: PLAN.md

- [ ] **Step 1:** Tick "settings" part in section 4; note what was learned (timing, F10 with the
  Windows menu bar). Commit.
