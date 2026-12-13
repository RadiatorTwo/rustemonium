# PLAN — Pandemonium!

The way through: recomp_kit's docs/GUIDE.md. Tick off what is done, note what was learned.
Framework in `crates/`: copied from recomp_kit 9f9aeb5 2026-12-13; this port's changes to it
are in recomp_kit 8cdb619 (relocations of combined images, DLL seeds, 6 imports).

## 1. Start

- [x] EXE's SHA-256 in `VERSIONS`, `Identity` filled in (title, exe, folder, registry key)
- [x] functions found: 1099 in PANDY3.EXE + 186 in XANLIB.DLL without Ghidra
- [x] every instruction supported (`rtools missing`: 0 in both; `rtools simd`: no MMX/SSE;
      `rtools smc`: no self-modifying code)
- [x] imports listed; the 6 missing ones implemented (Rectangle, SetSysColors,
      EnumChildWindows, GetNextDlgGroupItem, waveOutGetVolume, DefDriverProc)

## 2. Window and menu

- [x] the game opens its window: its start dialog ("Direct Draw Configuration"), then Glide
      640x480
- [x] the intro videos play (XANLIB.DLL compiled along)
- [ ] the main menu shows (`--shot`)
- [ ] the menu answers to mouse and keys (`--input`)

## 3. Playing

- [ ] the first level starts and plays
- [ ] sound, music, videos
- [ ] saving and loading
- [ ] the whole game played through

## 4. Port

- [ ] setup from the CD or a CD image (`required`, `video_marker`)
- [ ] high resolution, widescreen, settings
- [ ] launcher in the game's look (`launcher/src/look.rs`)
- [ ] gamepad
- [ ] release (tag `v*`)

## Open

- Xan videos are drawn every other line (black lines between, as the original did): double
  the lines or interpolate them (better than the original).
- `SetWindowsHookExA(3)` (WH_GETMESSAGE, 0x438180, after EnumChildWindows) is not supported:
  find out what the game's hook does (menu keys? joystick?).
- Startup dialog: skip it (choose Start) or show it only once; the port's own settings replace
  it.

## Learned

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
