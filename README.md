# Pandemonium! in Rust

Pandemonium! (Crystal Dynamics, 1996) recompiled to native code: your own copy of the game's
EXE is translated to the machine code of your computer when the program starts, and Windows,
DirectX and Glide are replaced by Rust code (OpenGL, winit, cpal, gilrs). Runs on 64-bit
Windows and Linux. You need your own copy of the game; nothing of it is included here.

Built with [recomp_kit](https://github.com/RadiatorTwo/recomp_kit).

## Playing

You need the US CD of the PC version (its EXE is `PANDY3.EXE`, the 3Dfx build).

1. Download the [release](https://github.com/RadiatorTwo/rustemonium/releases) (`.zip` for
   Windows, `.tar.gz` for Linux) and unpack it.
2. Put the CD into a drive, or put an image of it (`.cue` with its `.bin` files) next to
   `rustemonium.exe` or into `game_files`. An `.iso` works too, but has no music. More in
   `game_files/README.txt`.
3. Start `rustemonium-launcher.exe` (installation, settings, Play) or `rustemonium.exe`
   (Linux: `./rustemonium-launcher`, `./rustemonium`).

The first start copies the game and its music into `game_files`; after that the CD or image is
not needed.

| | Keys | Gamepad |
|---|---|---|
| Walk | A / S | D-pad, stick |
| Jump | Space | A |
| Fire | Ctrl | X |
| Special | Z | B |
| Switch player | X | Y |
| Menu: choose, take | PgUp / X, Enter | D-pad, A |
| Pause, skip a video | Escape | Start (videos: A) |
| Settings | F10 | |

The game has no saved games, only passwords (main menu, Password).

## Better than the original

- Any resolution, widescreen, anti-aliasing and filtered textures
- As many pictures a second as your display shows, at the game's correct speed
- Polygons placed exactly instead of on whole pixels: no wobbling
- Videos without black lines
- Gamepads, with a page to bind the buttons (F10)

## Building

```text
cargo build --release
cargo build --release --manifest-path launcher/Cargo.toml
```

Linux needs `pkg-config`, `libasound2-dev` and `libudev-dev`.

## License

MIT (the code here), but for the Indeo video decoder in `crates/indeo`, a port of FFmpeg's:
LGPL-2.1-or-later (`crates/indeo/COPYING`). The game and its files belong to their owners and
are not part of this project.
