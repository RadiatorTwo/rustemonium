//! Pandemonium! recompiled to native code with recomp_kit: who the game is and where it goes beyond
//! plain Windows. The program (main.rs) runs it; the launcher (launcher/) shows its settings.

pub mod frames;
pub mod hooks;
pub mod jump;
pub mod pad;
pub mod pictures;
pub mod subpixel;
pub mod video;
pub mod wide;

use recomp::smc::SmcSpec;
use recomp::ver::Version;
use win32::platform::options;
use win32::{Game, Identity};

/// The versions of the game's EXE this port knows; the first is the reference version: every
/// address in this crate (hooks, symbols.txt) is one of its addresses (`Us(0x...)`).
static VERSIONS: [Version; 1] = [Version {
    // PANDY3.EXE of the US CD (1996): the 3Dfx (Glide 2) build, the only EXE on the CD. Its
    // installer copies it as PANDY.EXE; we keep the CD's name.
    sha256: "38b29b1d75920781c927faa52b4afa07dc758f605ddfc35928ff1ba5a5d1f9aa",
    name: "US",
    map: None,
}];

static ID: Identity = Identity {
    title: "Pandemonium!",
    version: env!("CARGO_PKG_VERSION"),
    exe: "PANDY3.EXE",
    versions: &VERSIONS,
    // where the original installer put the game (GetModuleFileName answers with it): its
    // default, Program Files + "Crystal Dynamics" + "Pandemonium"
    install_dir: r"C:\Program Files\Crystal Dynamics\Pandemonium",
    // the game folder's name in game_files; the game lies in the CD's root
    folder: "Pandemonium",
    cd_folder: None,
    // the EXE has no GetVolumeInformationA: it finds its CD by GetDriveTypeA and the
    // installer's CDPath
    cd: None,
    computer_name: "PC",
    // the key the installer writes (SETUP.EXE) and the game reads and writes its settings in
    registry_key: r"HKEY_LOCAL_MACHINE\SOFTWARE\Crystal Dynamics\Pandemonium\1.00",
    // value names in `registry_key`: where the game lies and its CD drive (the game checks
    // that drive with GetDriveTypeA before it starts a level: "The Pandemonium CD must be in
    // the CD-ROM drive")
    registry_seed: &[
        (
            "InstalledTo",
            r"C:\Program Files\Crystal Dynamics\Pandemonium",
        ),
        ("CDPath", r"D:\"),
    ],
    // files next to the EXE without which the game cannot start: the "Full" install of
    // SETUP.CNF (the levels on disk) and the videos, which the game reads from the CD (D:\ is
    // the game folder). XANLIB.DLL plays the videos (compiled along: `dlls`). The installer
    // also writes RESOURCE.CNF, a copy of FULL3.CNF: `on_start`.
    required: &[
        "XANLIB.DLL",
        "FULL3.CNF",
        "INTROS.AVI",
        "OUTROS.AVI",
        "LOGOS.AVI",
        "JESTERS.PKG",
        "LEVEL21.PKG",
        "LEVEL653.PKG",
        "LEVEL663.PKG",
        "LEVEL673.PKG",
        "LEVEL683.PKG",
        "LEVEL75.PKG",
        "LEVEL76.PKG",
        "LEVEL77.PKG",
        "LEVEL96.PKG",
        "LEVEL97.PKG",
    ],
    // other files kept in the game folder (saves, the game's own settings)
    game_files: &[],
    // a file in the CD's video folder, if the game has videos there
    video_marker: None,
    // the game is on its CD only inside InstallShield cabinets (data1.cab): the file groups
    // not installed from them, e.g. Some(&["Uninstal Files", "AVI Files"]); None: the files
    // lie on the CD as they are
    cab_left_out: None,
    // network discovery (DirectPlay over UDP): 8 bytes of the game's own, question and answer
    net_magic: (b"GAMENET?", b"GAMENET!"),
    log_file: "rustemonium.log",
};

pub struct MyGame;

/// The pause menu's commands (WM_COMMAND): Game > Resume, Options > Keyboard, Joystick.
const RESUME: u32 = 0x9c49;
const KEYBOARD: u32 = 0x9c44;
const JOYSTICK: u32 = 0x9c45;

impl Game for MyGame {
    fn identity(&self) -> &'static Identity {
        &ID
    }

    fn functions(&self, img: &recomp::image::Image) -> Vec<(u32, u32, String)> {
        // a Ghidra export, when there is one (only function boundaries: fine to commit):
        // recomp::image::load_functions(include_str!("../data/functions.json"))
        let mut code = recomp::discover::Code::new(img);
        let mut seeds = vec![(img.entry, "entry".into())];
        // XANLIB.DLL's DllMain and exports (`dlls`)
        seeds.extend(win32::platform::module::seeds());
        seeds.extend(
            hooks::all()
                .into_iter()
                .map(|(a, _)| (a, format!("hook_{a:x}"))),
        );
        recomp::discover::find_functions(&mut code, &seeds)
    }

    fn smc(&self) -> SmcSpec {
        // self-modifying code beyond `mov [code], x` (see `rtools smc`)
        SmcSpec::default()
    }

    fn dlls(&self) -> &'static [(&'static str, u32)] {
        // the videos' decoder (Crystal Dynamics' Xan), at its own preferred base
        &[("XANLIB.DLL", 0x9000_0000)]
    }

    fn hooks(&self) -> Vec<(u32, recomp::rt::Hook)> {
        hooks::all()
    }

    fn options(&self) -> Vec<options::Page> {
        // the port's settings menu (F10), also the launcher's tabs
        let mut rows = vec![
            options::fullscreen(),
            options::window_size(),
            options::anti_aliasing(),
            options::textures(),
            options::vsync(),
            options::max_fps(),
            options::frame_rate_display(),
        ];
        rows.extend(wide::options());
        rows.push(subpixel::option());
        vec![
            options::Page {
                title: "Display",
                rows,
            },
            options::Page {
                title: "Gamepad",
                rows: pad::options(),
            },
        ]
    }

    fn palette(&self) -> win32::Palette {
        // the main menu's: violet panels in gold frames, magenta buttons, pale gold letters
        // with a dark shadow (the colours measured on its screen)
        win32::Palette {
            dim: 0x9018_0818,
            panel: 0xf030_1c48,
            caption: 0xff42_4184,
            edge: 0xffbc_7f3e,
            edge_hi: 0xffff_d063,
            face: 0xff4c_2745,
            face_hot: 0xffb8_407e,
            face_down: 0xffe1_5497,
            well: 0xff1c_0c24,
            text: 0xffff_f3b0,
            text_off: 0xffa8_8a6a,
            mark: 0xffff_d063,
            select: 0xffb8_407e,
            focus: 0xffff_f8d0,
            shadow: 0xc010_0410,
        }
    }

    fn menu_bar(&self) -> win32::MenuBar {
        // the game's pause (Escape) is its window's menu bar: Game (Resume, New Game, Exit),
        // Options, Password; Escape, the pad's B and Start resume. Options > Keyboard and
        // Joystick are left out: their fields are the game's own window classes (KbdSettingCtrl,
        // JoySettingCtrl), which our dialogs do not have, so OK would save every key and button
        // as none (the pad's buttons: F10, Gamepad)
        win32::MenuBar::Shown {
            back: Some(RESUME),
            hidden: &[KEYBOARD, JOYSTICK],
        }
    }

    fn video_playing(&self) -> bool {
        pad::video_playing()
    }

    fn place(&self) -> &'static str {
        frames::place()
    }

    fn pads_as_one(&self) -> bool {
        // one player: every pad works the game's joystick
        true
    }

    fn pad_buttons(&self, _n: u32, buttons: u32) -> u32 {
        pad::pad_buttons(buttons)
    }

    fn joystick_axes(&self, _n: u32, p: &win32::platform::dinput::Pad) -> [f32; 6] {
        pad::joystick_axes(p)
    }

    fn glide(&self) -> Option<&'static dyn win32::GlideExt> {
        Some(&GLIDE)
    }

    fn on_start(&self) {
        recomp::image::set_symbols(include_str!("../data/symbols.txt"));
        // what the installer does for a "Full" install: the level list the game reads
        let dir = win32::platform::game_dir();
        let cnf = dir.join("RESOURCE.CNF");
        if !cnf.exists()
            && let Err(e) = std::fs::copy(dir.join("FULL3.CNF"), &cnf)
        {
            eprintln!("RESOURCE.CNF: {e}");
        }
    }
}

/// What the game adds to the Glide renderer: widescreen, the pictures' pace, filtered textures,
/// the vertices' exact places.
struct Glide;

static GLIDE: Glide = Glide;

impl win32::GlideExt for Glide {
    fn aspect(&self, window: Option<f32>) -> f32 {
        wide::aspect(window)
    }

    fn before_shown(&self) {
        frames::before_shown();
    }

    fn filter_all(&self) -> bool {
        // it never calls grTexFilterMode: Glide's default, point sampled
        true
    }

    fn vertex(&self, v: u32, x: f32, y: f32, _oow: f32) -> Option<(f32, f32)> {
        subpixel::vertex(v, x, y)
    }
}

/// The game, for the program (main.rs) and the launcher (launcher/).
pub static GAME: MyGame = MyGame;
