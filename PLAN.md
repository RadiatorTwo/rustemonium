# PLAN — Pandemonium!

The way through: recomp_kit's docs/GUIDE.md. Tick off what is done, note what was learned.
Framework in `crates/`: copied from recomp_kit 9f9aeb5 2026-12-13; this port's changes to it
are in recomp_kit 8cdb619 (relocations of combined images, DLL seeds, 6 imports). Brought up
to recomp_kit 1b75d98 on 2026-12-23: all of `crates/` as there, but for `Launcher::saves`.

## 1. Start

- [x] EXE's SHA-256 in `VERSIONS`, `Identity` filled in (title, exe, folder, registry key)
- [x] functions found: 1099 in PANDY3.EXE + 186 in XANLIB.DLL without Ghidra
- [x] every instruction supported (`rtools missing`: 0 in both; `rtools simd`: no MMX/SSE;
      `rtools smc`: no self-modifying code)
- [x] imports listed; the 6 missing ones implemented (Rectangle, SetSysColors,
      EnumChildWindows, GetNextDlgGroupItem, waveOutGetVolume, DefDriverProc)

## 2. Window and menu

- [x] the game opens its window: Glide 640x480. Its start dialog ("Direct Draw
      Configuration": windowed or full screen, with Glide meaningless) is skipped by the hook
      `start_dialog` (src/hooks.rs); with it went the dialog's tooltip hook
      (SetWindowsHookExA WH_GETMESSAGE, 0x438180)
- [x] the intro videos play (XANLIB.DLL compiled along)
- [x] the main menu shows (`--shot`): after the intros (Escape skips them), New Game and
      Password
- [x] the menu answers to keys (`--input`): PgUp or X change the choice, Enter or Space take it.
      The game's menu does not use the mouse (the mouse is only a pad stand-in in the game).
      Escape anywhere opens the game's pause: Glide closes, the window shows its menu bar
      (Game, Options, Password) until Resume.

## 3. Playing

- [x] the first level starts and plays: New Game, the map (A/S walk, Space enters Skull
      Fortress), in the level walking, jumping, treasure counted (first minute only)
- [x] sound, music, videos (2026-12-14, checked by playing: DirectSound, CD audio through
      MCI, the Xan videos; their black lines in between see Open)
- [x] passwords (the game has no saving, only passwords: main menu Password, the pause's
      Password > Display shows the current one): a password entered starts its level.
      Checked by the user by playing (confirmed 2026-12-20; do not list it as open again)
- [ ] the whole game played through

## 4. Port

- [x] setup from the CD or a CD image (2026-12-20): an image (.cue/.bin, .iso, .img, .mdf) next
      to the program or in game_files, or chosen in the launcher (Install); the game's CD in a
      drive, found at a start or in the launcher ("CD in D:\", or "Drive": a drive or a folder
      with a copied CD). The files of `required` are copied (`setup::from_folder`, the EXE
      last, an interrupted install goes on), the music from the image's audio tracks or read
      raw from the drive (crates/win32 `cdrom.rs`: Windows IOCTL_CDROM_READ_TOC/RAW_READ, Linux
      CDROMREADTOCENTRY/READAUDIO; `music::from_disc`, a track to the next one's start as a CD
      player plays it). Checked: a start in an empty folder with only the .cue/.bin (game, 31
      tracks of music, main menu); the data track as an ISO mounted as drive G: (found, every
      file the same as the reference install, the TOC read, main menu); the music from a disc
      made of the image's tracks the same as from the image (`music::tests::disc_as_image`).
      Not checked: a real CD drive (none here), Linux, the launcher's buttons clicked
- [x] settings menu (F10, also the launcher's tab "Display"): fullscreen, resolution,
      anti-aliasing, textures, frame rate display. Checked in the main menu, in a level and
      in the game's pause; resolution and fullscreen switched while a level runs
- [x] high resolution: Glide draws at the window's size (1920x1440 checked)
- [x] widescreen (GUIDE 8c, `src/wide.rs`): levels and the map as wide as the window (H of
      the projection and the view's planes times k, the 3D in `View::Tall`), the HUD's corners
      at the edges and its size (100..200%) in the settings menu. Checked at 16:9 and 21:9
      against 4:3 (same moment: the same heights in pixels), walking in Skull Fortress (the
      sides filled, treasure at the edges shown), the main menu stays 4:3, switched off in
      F10 while the map runs, a 4:3 window unchanged, HUD at 100/150/200%. Not checked:
      resuming from the game's pause (see Open), the levels after Skull Fortress
- [x] more than 30 fps (GUIDE 8b, `src/frames.rs`, `src/pictures.rs`): the logic stays at 30
      frames a second; between them pictures of the level (`level_picture` 0x412380 again, with
      the player's handlers and the camera's moves off, its changes put back: the game's data
      and the heap, also the heap's bookkeeping), camera and objects one frame late in between.
      VSync and Max FPS in the settings menu. Checked: a level, the map and the demo at 480 Hz
      (13-15 pictures a logic frame, a picture ~2.3 ms), VSync off with 144 fps (6.94 ms each,
      steady), the camera's turn (mixed matrices, no steps), the player's walk (x per ms sd 3
      instead of a 30 Hz staircase), the game's pause and F10 between. `--no-pictures` the
      original; `--frame-log`, `--picture-log=file` measure
- [x] the player flickered in motion and was drawn wrong between frames (2026-12-13): the
      camera was not mixed in a quarter of the frames (`MAX_STEP` 0x2000, it moves up to
      ~0x9000), the angles worked out again from the mixed places (0x433ac0) did not fit their
      fractions, the mixed camera matrix's rounding was not in its translation (now only the
      rotation 0x410410 is mixed), the players' turn (+0x4c) and their body's parts (the
      animation) were not mixed. Checked in the demo, all pictures (`--shot-every=0`): the
      player's place in the picture (from `--picture-log`) moved by a median 0.19 instead of
      1.25 between pictures, the largest change of step 7.7 instead of 65.8 (`screen.py`: the
      camera matrix times the player's place); legs and arms move between frames; on the map
      no two pictures in a row the same
- [x] sub-pixel geometry (`src/subpixel.rs`, F10 "Sub-pixel geometry", on by default): the
      game projects to whole pixels of 320x240 (4 pixels at 1280x960), so polygons wobbled and
      a picture between frames moved them by whole pixels or not at all. The Glide drawer
      0x44bff0 gets each corner's exact place (160 + x H / z from the record's camera-space
      place, H as the projection had it, times k in widescreen); corners nearer than H / 64
      keep theirs. The background's tiles (0x422900) scroll by the camera's whole angles:
      between frames they are moved by the angles' fractions (not at the screen's edges).
      Checked in the demo, all pictures, `--subpixel=0` the original: the wall's step from
      picture to picture changed by a median 0.15 px instead of 1.37 (`shift.py`, phase
      correlation), the sky's by 0.40 instead of 1.96 up and down; no cracks at 1280x960,
      16:9 too; all vertices of the depth lists placed exactly (`--frame-log`)
- [x] turns between frames for all kinds of objects, and fast limbs (2026-12-13): kind 0 turns
      by a quaternion at +0x4c, kind 2 at +0x20 (as 5 at +0x28; 0x4128b0 passes them to
      0x410300, w = 0x8000 is none), both were drawn at 30 Hz (the map's turning things).
      Limbs turning 60..150° in a frame are mixed now too (slerp, `MAX_TURN_DEG`). Kinds 3
      and 9 have no place of their own (drawn with the parent's matrix, which they copy:
      kind 3 to `[+0x20]`, kind 9 to its record `[+0x24]`, 0x414730), so they follow their
      parent; none in Skull Fortress or on the map. `--frame-log` shows how evenly turns are
      drawn ("turns of", the largest step of a turn from picture to picture): limbs >= 60°
      1.000 (30 Hz) before, 0.08..0.19 now; the map's kind 0 0.23..0.31 with ~16..20 pictures
      a frame. Found along the way: at 480 Hz a logic frame had room for 16.7 pictures but
      `LogicClock::frame` (crates/win32 tween.rs) stopped at 16: each logic frame's start had
      7.2 ms without a picture (1.6 ms elsewhere; the speed was right, a picture was missing).
      Now up to 64: 2.1 ms there (median), 17..21 pictures a frame (also in recomp_kit,
      7c55ba1)
- [x] the main menu between frames too (2026-12-14): it ran at 30 pictures a second, its two
      figures animated (the jester and Nikki). Its loop (`MENU_FRAME` 0x43fe60, its wait in
      0x4405e0) now gets pictures as a level: the logic frame's drawing left out, pictures of
      `MENU_FRAME` again (its wait none, the game's data, heap and the figures' records on the
      stack put back), the figures' places, turns and poses mixed between the last two frames
      at `draw_players` (as each logic frame drew them: the drawing works out the next step of
      the animation). Found along the way: the menu's background is a full-screen LFB copy every
      frame (1.6 ms in grLfbUnlock): the same pixels as the last time are now drawn again
      without converting and sending them (crates/win32 glide.rs `LfbDrawn`), a picture 2.5 ms
      instead of 4.6 (13 pictures a logic frame at 480 Hz instead of 7); and a first picture of a
      second (after loading) set the pace of the pictures for seconds (each paced by their
      cost's mean): a cost counts at most two logic frames. Checked: `--frame-log` (57 objects
      followed, 17 moved a picture), all pictures of 2 s (`stepmap2.py`: the figures change
      within logic frames as across them), the figures' look picture by picture, New Game by
      Enter from the menu, the map and Skull Fortress after it (13 pictures a logic frame, HUD
      right), New Game by the pad's A (scripted)
- [x] our overlays in the game's look (2026-12-14): the dialogs, the pause menu and F10 take
      `Game::palette` (crates/win32, default the old blue): the main menu's colours measured on
      its screen (violet panels, gold frames, magenta buttons, pale gold letters with a dark
      shadow). Fixed along the way: a static text longer than its control (our letters are
      wider than MS Sans Serif's: "Of"/"Ful" for Off/Full in Volumes) grows out of it inside
      the dialog; a message box is as wide as its title. Checked: pause menu, Volumes, the Exit
      question, F10 (screenshots)
- [x] launcher in the game's look (2026-12-14, `launcher/src/look.rs`): the main menu's style,
      drawn by us (no picture or font of the game): a plum background with faint spirals and
      sparkles, the title in bouncing gold letters with an orange edge, the tab's plate violet
      in a gold frame with gems, tabs and buttons magenta plaques in gold frames, pale gold
      letters with a dark shadow; the window's icon a gold "!". Checked (screenshots): the tabs
      Game, Display (an open list too) and Saves. Saves taken out (2026-12-20, `Launcher::saves`
      false): the game keeps no saves, only passwords; nothing to back up (screenshot: Game and
      Display only)
- [x] gamepad (2026-12-14, `src/pad.rs`): the game reads one winmm joystick (0x441c50: X/Y
      beyond half way, buttons 1..4 through its joystick table 0x4721a0 to Fire, Switch player,
      Jump, Special); every pad is that joystick (`pads_as_one`, one player). The D-pad moves as
      the stick does; the actions are bound on F10's Gamepad page (A Jump, X Fire, B Special,
      Y Switch player; more controls can be added, e.g. LB), a bound control presses the
      button the game's table has for the action. A pad connected after the start works (the
      game looked once, `joystick_init`), without one no "Joystick read error" per frame.
      Start is Escape: the pause. A skips the videos (`play_video`). Checked with the scripted
      pad: intros skipped with A, main menu and map with A, D-pad and Y (Fargus), Skull
      Fortress entered with A and with LB bound to Jump, walking; Start pauses and resumes
      (Start, B, Esc, Enter on Resume), three times in a row. Not checked: a pad
      plugged in after the start or none at all (a real pad was always connected), Fire and
      Special in a level (the same way as Jump and Switch player)
- [x] the pause menu (2026-12-14): the game pauses into its window's menu bar (SetMenu), which
      our window never showed: after Escape the game waited for good. Now the framework shows a
      menu bar as an overlay menu when the game asks (`Game::menu_bar`, `menu::new_bar`, the
      settings menu's look, its menus as pages, `Row::command`), with keys, mouse and pad;
      Escape, B and Start choose Resume. Sound and Music and the Exit question work
      (dialogs over the paused game, by pad too). Options > Keyboard and Joystick are left out: their
      fields are the game's own window classes (KbdSettingCtrl, JoySettingCtrl), which our
      dialogs do not have (shown empty; OK would save every key and button as none). Found
      along the way: after a menu the pad's Start was out of step (its release went to the
      menu), so the next Start did not pause; and `--shot` wrote a stale picture of the
      present thread over a dialog (both fixed in crates/win32)
- [x] speed, first round (2026-12-15; 5800X3D, 480 Hz, other programs at 50-80 % CPU). Max FPS
      144 with vsync showed 115: the limit was rounded to whole refreshes (4 = 120), and the
      compositor's refresh (`window::vblank`) is off by up to half a refresh while our pictures
      are shown, so every sixth turn was missed and moved all after it. Now `tween::Turns`
      (smoothed grid, turns keep to the period on average) and `frame_limit::period_on` (the
      limit itself when no whole number of refreshes is near): 144. Unlimited without vsync:
      map 600-690 -> 1000-1200, Skull Fortress 700-850 -> 1250-1450; vsync unlimited 440 -> 475.
      What cost: a fifth waited away without vsync (`shortest`), the write watch restarted before
      the putting back (a page fault a page, `tween::Statics`), five tree lookups a polygon
      (`Glide::add`), all ~1000 objects gone through a picture (`pictures::moving`), a lock a
      vertex (subpixel.rs), a binary search a Glide call (`rt_lookup`: XANLIB.DLL lies above the
      thunks), single movs/stos as calls (`Lifter::move_one`). LTO (thin) measured: no gain.
      Checked: all tests, the map and Skull Fortress old against new (screenshots)
- [x] texture filter (2026-12-16): F10's "Textures" did nothing, the game never calls
      grTexFilterMode (point sampled) and the renderer filtered only what a game filters. Now
      `GlideExt::filter_all`: all textures (world, figures, HUD) trilinear or anisotropic,
      "Original" as before. The background's tiles (16x16, a texture each) got hard lines at
      their edges: they are drawn point sampled and then filtered as one picture
      (crates/win32 `smooth.rs`, `glide::tiles`, `smooth_tiles`, which also moves them by the
      scroll's fraction). Checked: map and Skull Fortress at 4:3 and 16:9 against
      `--filter=0`, switched in F10; a picture costs ~0.1 ms more at 1920x1080. Not looked at:
      later levels
- [x] crash on entering a level (2026-12-16; 2 of 18 starts before the texture filter too):
      the game loads a level in a thread of its own (0x43a720) while the map is drawn, and
      imports run without the turn: what its ReadFile wrote into the heap during a picture
      between frames was put back with the picture's changes ("guest memory read" in 0x45b070
      or 0x45aa70). Now `hold_memory`: a picture holds guest memory from keeping to putting
      back; ReadFile, mmioRead and the heap wait for it. The same with a new thread's argument,
      written to its stack before it had the turn (`guest_call`). Checked: with ReadFile slowed
      the old build failed 17 of 18 times, the fixed one never in 0x45b070/0x45aa70; the final
      build 80 of 80 starts, eight at a time
- [x] gaps in the figures with sub-pixel geometry (2026-12-16; seen in the main menu: Nikki's
      shoes, the jester's cap): two corners of a small polygon at the same whole pixel both got
      the exact place of the first. Now a corner is known by its GrVertex's address
      (`GlideExt::vertex` gets it), with the swap 0x449d70 makes for mirrored polygons (flag 4
      at +6). Checked: the menu's figures in several poses against the old build and
      `--subpixel=0`, the map and Skull Fortress; every vertex of the depth lists at its exact
      place (`--frame-log`: whole 0). Left as they are: the slits between rigid parts of the
      body (Nikki's chin and neck, shirt and belt), in the game's models, also with
      `--subpixel=0`
- [x] the Xan videos without black lines (2026-12-20): XANLIB's DrawFrameXD (0x90002e60) with
      flag 2 doubles the 320x240 video's pixels across and writes only every other line of the
      640x480 frame buffer (the original's black lines between). After it, `video.rs` scales
      the video's own pixels up again bilinearly (centred) over every line and pixel. Checked:
      the intros, every picture from 2.5 s and pictures to 36 s by screenshot; the odd lines
      now as bright as the even ones (0.998..1.002, before 0)
- [x] pace on the display's own refreshes (2026-12-21, from recomp_kit 533224e): with vsync each
      picture has a numbered refresh (`vblank.rs`) and is drawn for its time; from 100 Hz on
      in fullscreen one is kept ready. `Pacer::next_shown` is now the refresh, no longer the
      swap: the wait before a picture (`frames::wait`) goes by the new `Pacer::next_swap`, or
      each picture would be begun too late. Max FPS has "Display" (the display's rate), the
      default where nothing was saved (before: Unlimited). The rest of the kit's news came along
      (settings menu without flicker, one dead zone for pads, the log with "system:" and
      "perf:" lines, `Game::place`; Direct3D, Miles, wheels: not used by this game). The port's
      `--picture-log` is `--places-log` now (the kit has one of that name); it wrote the next
      picture's time beside each picture, fixed. Measured (480 Hz, the map, old against
      new): vsync in fullscreen 452 -> ~480 pictures a second, 99th percentile between two
      4.18 -> 2.13 ms; in a window the motion's error (game time against display time, 99th
      percentile) 1.05 -> 0.13 ms at the same rate; Max FPS 144 stays 144. Skull Fortress
      entered, F10 opened and closed there (screenshots). Not checked: walking in a level,
      other displays (60 Hz, a second one, G-Sync), Linux, the pads
- [x] the double jump was hard to time (2026-12-23, reported at high frame rates). The player's
      handler takes a new press of Jump in the air only at an upward speed of -0x3ff..0xbff,
      679 less each frame: 6 logic frames, the last the second after the top. Measured in
      Skull Fortress: a logic frame is fully shown 41 ms after it ran at 120 fps (37..50 at
      30 fps, by the pictures' phase), so the last moment had passed when the top was seen;
      and a key worked a logic frame late (messages taken after the logic, one a frame). Now
      keys reach the next logic frame (`frames::take_keys`, ~50 ms sooner; user32
      `key_due`: a key's second change waits a frame, so a short tap is not lost), and a press
      also counts when the frame before, the one on the screen, was in time (`src/jump.rs`).
      Checked (scripted, `--places-log` with a probe): presses every 33 ms, 7 frames taken
      instead of 6, the 6 as before; taps of 10 ms, walking on, the pad, the pause, 30 and
      120 fps; by the user by playing. Not checked: other levels, Fargus
- [x] recomp_kit's fixes since b4233ee (2026-12-23): uneven pictures after a pause with vsync in
      fullscreen (`Pacer::pace_on` waits for each picture's turn itself), the launcher starts
      the game without its handles (`spawn.rs`), flags after `repe cmps`/`repne scas` with
      ecx 0, `LogicClock::frame`'s `swaps_first` (false here: a picture is drawn, then
      swapped). Measured (fullscreen, 120 Hz, Skull Fortress; time between two pictures, 1st
      and 99th percentile): after the game's pause 2.55..11.54 -> 6.85..9.66 ms, after F10
      3.24..9.31 -> 8.04..8.60 ms. Not checked: the game started by a click in the launcher,
      other refresh rates, Linux
- [x] release (tag `v*`): 0.1.0 on 2026-12-21, built by `.github/workflows/build.yml` (started by
      hand first, then the tag). Checked: the Windows package of the run by hand, started with
      the game files, to the main menu. Not checked: the Linux package started
- [x] release 0.1.1 on 2026-12-23 (the double jump, even pictures after a pause, the launcher's
      handles), built the same way. Checked: the Windows package of the run by hand in Skull
      Fortress, with a double jump (scripted). Not checked: the Linux package started
- [x] release 0.1.2 on 2026-12-29 (issue #2). Checked: the Windows package of a run by hand of the
      same commit, scripted: 12 s in the pause on the map, then Fungus Grotto (0.2 s), pause
      there, music. Not checked: the Linux package started. From now on one GitHub build for a
      release, the tag's: test the local release build before it
- [x] release 0.1.3 on 2026-12-31 (the player on moving platforms, the black rim of half
      transparent keyed textures). Checked before the tag, on the local release build of the
      same sources: the workflow's tests (`cargo test --release --locked --workspace`, the
      launcher's), the program started to the main menu; the platforms by the user on the
      build before the version's change. After it (one build, the tag's): the Windows package's
      files, its program started with the game files to the main menu. Not checked: the Linux
      package started

- [ ] pauses and stutters (issue #2, 2026-12-29; the reporter's log: 0.1.1, RX 6600, 120 Hz).
      Three causes:
      1. 13-18 s before each level, map and menu: the game has two clocks, the time of day
         (0x40bbb0) and RDTSC (0x4372d0). Its loading screen, map and level's end start their
         wait with the first and go on with the second. RDTSC stands still in the pause and in
         F10, the time of day did not: all the time spent in menus was waited again at every
         change of screen (in the log 14.45 s + 0.85 ms for each second played, within 10 ms).
         Now both are the guest's clock (`frames::clock`). Checked, 0.1.1 against now: 10 s in
         F10, then New Game 11.0 -> 0.13 s; 12 s in the pause on the map, then into a level
         13.0 -> 0.20 s; without a menu 1.05 -> 0.14 s; before the main menu 2.0 -> 0.12 s.
      2. 2-4 s at a level's start and short ones in a level: textures of 16x16 lay in layers of
         256x256, a gigabyte at 2048 layers, uploaded one by one between the draws. Now an array
         of 64x64 for the small ones (67 MB, all its layers from the start), all waiting go up
         together (`commit`; Fungus Grotto's first 20 s: draws interrupted 172 times instead of
         1103), free layers from a list. Checked: the picture as 0.1.1's (menu, map, Fungus
         Grotto, after the pause; `--filter=0` runs). Not checked: an AMD card. On the NVIDIA
         one here these pauses never showed, so this part is open until the reporter has tried it.
      3. after each long picture the next came up to 63 ms apart: the pace took it for the
         pictures' cost (`mean_cost`).
- [x] black rim around half transparent keyed textures (2026-12-31; reported: the clouds to
      jump on in Dragoon Skyfort, password AJIAAINO; the map's tree while it fades in had it
      too). They are drawn colour * alpha + picture * alpha (grAlphaBlendFunction 1, 1, alpha
      128), and the chroma key's soft edge lowered the alpha with the texel's cover: the picture
      below went to black where the texel covers little. Now such primitives go out
      premultiplied (`set_blend` edge 4 and 5: colour times its factor and the cover, the alpha
      rising to 1 as the cover falls, blended ONE, SRC_ALPHA). The texture itself has no dark
      texels (`--dump-textures`); with "Original" textures there was no rim (no soft edge).
      Checked: screenshots before and after of the level's first cloud and of the map's tree
      (scripted: the password typed as letters, S to the level, Space, S in the level). Not
      checked: the clouds further into the level (the script dies at the first spikes), other
      levels. Blends seen on the map and in this level: (4,0), (4,4), (1,5), (1,1); any other
      with a soft edge still cuts at half cover (edge 0)
- [x] the player shook back and forth while standing on a moving platform (reported
      2026-12-31). Not reproduced here: the start of Dragoon Skyfort has five path objects (kind 9)
      and none moves (`--places-log`), a moving platform is too far into a level for scripted
      input. From the game's code: a player on a platform has its place in the frame of the
      platform's path object (`[player + 0x84]`, a kind 9 node below the platform's kind 0
      object), `draw_players` puts it through that object's matrix record, which the level's
      tree writes (`matrix_record`) before the players are drawn. The tree also carries a
      player in the air (flag 0x400) over a platform's path (0x413dba): it keeps the player's
      height in the level when the record moved up. In a picture the record goes from the
      newest frame's place back to the mixed one, so that ran for platforms going down
      instead of up: the player was drawn at the newest frame's height over a platform drawn
      between frames, off by the platform's step 30 times a second. Changed (pictures.rs
      `place_riders`, from `frames::draw_players`): in a picture a player on a path object is
      put between the places in the level the last two logic frames drew it at, after the
      picture's tree, through the record as it is then; so its place no longer depends on what
      the picture's tree does with the record or with the player (also a record the tree does
      not write in a picture, and stepping on and off, where the two frames' places are in
      different frames and were mixed as they were). Checked: unit tests of the arithmetic;
      a level without platforms as before (the walk in Dragoon Skyfort: every picture moves
      the player); on a platform by the user (2026-12-31): gone. Which of the two (the height
      kept, or a record not written in a picture) it was while standing was not measured.
      `--places-log=file` now shows per picture the player's flags, its path
      object, its place there, the record's place and the player's place in the level (after
      the second `|`), per logic frame the same and the path objects that moved

## Open

- glide.rs, the fragment shader: `main`'s `float cover` hides the uniform `int cover`, so the
  last line (`cover_mask`) compares the texel's cover, not the uniform: what `fill_holes`
  reads is wrong (not used by this game, so not changed or checked here; recomp_kit).
- Not in recomp_kit yet: the soft edge for blends with the picture times the alpha
  (`set_blend` edge 4 and 5, 2026-12-31).

- The game's default keys (table 0x472140, no `KbdControls` in the registry): A/S left/right,
  Space jump, Ctrl fire, Z special, X switch player, PgUp/X up/down, Enter, F1, NumLock, Esc.
  No arrow keys. Decided 2026-12-13: keep the original keys for now. Options > Keyboard
  cannot change them here (its fields are KbdSettingCtrl, a class of the game's: left out of
  the pause menu): a Keyboard page in F10 (`Row::bind`, written into 0x472140 and saved as
  KbdControls the game's way) or the game's own control classes in our dialogs.
- The pause menu: Options > Performance and Password > Display are grayed by the game (not
  shown); New Game from the pause not played on yet.
- Main menu: the mouse could choose New Game / Password (the game has no mouse there).
- Pictures between frames: turns of more than 150° in a frame still step (rare: ~0.01 a
  frame in the demo). Kinds 3 and 9: Dragoon Skyfort has kind 9 (path objects, none moving
  at its start); a player on a moving one is put between frames in the level (`place_riders`,
  see above). Kind 3 (a section, `[view + 0x88]`) moves the
  camera by its record's step after the camera's matrix is built (0x413c85): in a picture
  that has no effect. Measured in the demo (all
  pictures, blocks of 16 pixels that change only across logic frames, `stepmap2.py`): nothing
  in the level steps. Not measured: later levels and bosses, the password screen, a level's
  end.
- Sporadic logic frames of 40-70 ms (also with `--no-pictures`: the drawing of a logic frame
  took 23-77 ms): seen with 50-70% CPU load from other programs, not found in quiet runs.

- Speed, next: the game's own code is now about half of a picture (0x44bff0, 0x4125e0, 0x40ee70,
  0x44fe90: candidates for Rust, GUIDE 8a point 4), `rt_string` (scas/cmps) ~5 %, the write
  watch's system calls ~9 %. Unlimited on a busy computer a rare picture of 20-55 ms (once
  1.3 s): the game thread waits for a lock, probably the present thread's; not found.
- `Launcher::saves` is only here, not in recomp_kit.
  (In recomp_kit 1b75d98: user32 `keys_frame`, `key_due`, `key_held_back`.)
  (In recomp_kit 226d54d: `hold_memory`, `filter_all`, `smooth.rs`. In bf2b878: `GlideExt::vertex`
  with the address. In 5702e51: the setup from a CD drive, `cdrom.rs`.)

## Learned

- `registry_seed` takes value names of `registry_key` ("CDPath"), not whole paths: with paths
  the game found no CDPath, and after the intros check_cd (0x436700) said "The Pandemonium
  CD must be in the CD-ROM drive" and quit.
- Music: the game asks `sysinfo cdaudio name 1` and sends its commands to the name it gets
  ("pause cdaudio wait"); recomp_kit's MCI string interface answers it now (cdaudio.rs).
- The game takes one message a frame (pump_messages 0x436e20: PeekMessage, GetMessage,
  Translate, Dispatch). A held key's auto-repeat queued WM_KEYDOWN and WM_CHAR per repeat, more
  than the game took: the key stayed held after the release, the longer the longer it was
  held. user32 now folds a repeat into the pending WM_KEYDOWN's repeat count and keeps one
  pending WM_MOUSEMOVE, as Windows does (`fold_repeat`, `push_move`). A candidate for
  recomp_kit too (ask).
- The game's clocks are RDTSC (`now_ms` 0x4372d0, calibrated with Sleep(1000)) and the time of
  day (0x40bbb0, GetLocalTime; both hooked since issue #2); it imports no GetTickCount,
  timeGetTime or QPC. The settings menu held only those clocks back,
  so RDTSC ran on through F10 (and a savestate did not put it back). RDTSC now reads the
  guest clock (`recomp::rt::set_rdtsc_clock`, set to `kernel32::guest_ns` in run.rs). A
  candidate for recomp_kit too (ask).
- The demo is not the same in every run: one hit (about logic frame 616..619) comes a frame or
  more sooner or later, also in the build before the double jump's change. No use for comparing
  two builds frame by frame.
- Frame rates: the main menu runs at 15 fps, a level at 30 fps (`--sample`).
- Scripted input into a level: `4000:Escape 6000:Escape` skip the intros, `9000:Enter` New
  Game, then on the map Enter (twice, ~5 s apart) and Enter again at "Press Spacebar to enter
  level" (~22 s) starts Skull Fortress. A PowerShell script's parameter must not be called
  `$input` (PowerShell's own variable: the input file then held only `close`, and it looked
  as if the game took no keys).
- Pictures between frames: an object's +0x28 is a quaternion only for kind 5 (the player's is
  something else), and its place is at +0x10..+0x1c by kind (0x4128b0). The player lies at an
  unaligned address. Whole camera angles (4096 a turn) made the picture shake while turning:
  the camera's matrix is mixed from the matrices at the whole angles around. A picture held
  the turn while it waited for its time, so the game's other threads ran late into the next
  logic frame: the wait is now before the picture, without the turn. After the game's pause
  (Glide opened again) a picture took heap blocks: the heap's bookkeeping is now kept and put
  back with the picture (`heap_keep`).
- The game's notes of Glide's state (0x8140d8 colour combine, 0x8140dc chroma key) are left as
  a picture between frames made them (`STATICS.left`, 2026-12-15): put back, they disagreed
  with Glide itself. Found in part 2 (rustemonium2), where the sky was black for one picture
  each time the HUD had slid out.
- The player flickering between frames had five causes, found one after the other by measuring
  the player's place in the picture (GUIDE 8b point 12), not by looking: a jump threshold
  below the camera's normal step (the camera stayed at the newest frame, the player one frame
  late: a saw tooth of 33 units a frame); the game working the camera's angles out again in
  the picture (0x433ac0) while the fractions came from mixing; the mixed and rounded camera
  matrix whose translation (millions times the rounding) no longer fit; the players' own turn
  at +0x4c (angles or a quaternion, not the objects' +0x28); and the players' children (the
  body's parts, kind 5 with quaternions: the animation), which no list reached.

- The CD (Redump "Pandemonium! (USA)", 31 tracks) holds only the 3Dfx build PANDY3.EXE
  (Glide 2, glide2x.dll). Its SETUP.EXE copies it as PANDY.EXE together with the files of
  SETUP.CNF's [Full3] list and writes RESOURCE.CNF as a copy of FULL3.CNF (`on_start` does
  that). Registry: HKLM\SOFTWARE\Crystal Dynamics\Pandemonium\1.00, values InstalledTo and
  CDPath. The videos (INTROS, OUTROS, LOGOS.AVI) are read from the CD; here they lie in the
  game folder (`required`).
- A combined image (EXE + DLLs) read the relocations only from the EXE's header: with an EXE
  that has .reloc, no word of the DLL counted as a pointer and XanLib's virtual functions
  (0x90003e70, a destructor in its vtable) were never found ("call to unknown address").
  Fixed in `Image::combine` (crates/recomp).
