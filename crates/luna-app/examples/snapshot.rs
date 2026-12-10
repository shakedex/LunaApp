//! Renders each screen of the app to an image without opening a window, for
//! design review: `cargo run -p luna-app --example snapshot -- <output dir>`.
//! Writes one binary PPM per screen.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use luna_app::backdrop::{BackdropRenderer, Sky, place_moon};
use luna_app::moon::{MoonFrame, MoonRenderer};
use luna_app::ui::{
    ColourChoice, Component, CustomField, MainWindow, Phase, SettingsState, SourceRow,
};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, PlatformError, SharedString, VecModel,
};

/// Hands out a fresh software window for each component; the last one made is
/// the one drawn.
struct Headless {
    last: RefCell<Option<Rc<MinimalSoftwareWindow>>>,
}

impl Platform for &'static Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        *self.last.borrow_mut() = Some(w.clone());
        Ok(w)
    }
}

impl Headless {
    fn last_window(&self) -> Rc<MinimalSoftwareWindow> {
        self.last.borrow().clone().expect("a component was shown")
    }
}

fn rows(r: &[(&str, &str)]) -> ModelRc<SourceRow> {
    ModelRc::new(VecModel::from(
        r.iter()
            .map(|(n, p)| SourceRow {
                name: (*n).into(),
                path: (*p).into(),
            })
            .collect::<Vec<_>>(),
    ))
}

/// Sets up one screen of the main window.
type Screen = fn(&MainWindow);

fn snap(window: &Rc<MinimalSoftwareWindow>, size: (u32, u32), path: &Path) {
    window.set_size(PhysicalSize::new(size.0, size.1));
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut buf = vec![PremultipliedRgbaColor::default(); w * h];
    window.draw_if_needed(|r| {
        r.render(&mut buf, w);
    });
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in &buf {
        out.extend([p.red, p.green, p.blue]);
    }
    std::fs::write(path, out).expect("write snapshot");
    eprintln!("wrote {}", path.display());
}

/// Renders once and throws the frame away, so the layout is settled (rows of
/// The LUT row's Choose button, in Settings at 800 by 560.
const LUT_MENU: (f32, f32) = (721.0, 302.0);

/// fields are made at the first render) before the Moon's place is read.
fn settle(window: &Rc<MinimalSoftwareWindow>, size: (u32, u32)) {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut buf = vec![PremultipliedRgbaColor::default(); w * h];
    window.draw_if_needed(|r| {
        r.render(&mut buf, w);
    });
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let platform: &'static Headless = Box::leak(Box::new(Headless {
        last: RefCell::new(None),
    }));
    slint::platform::set_platform(Box::new(platform)).unwrap();

    let size = (880, 720);
    let mut moon = MoonRenderer::new();
    let mut sky = BackdropRenderer::new();
    let screens: [(&str, Screen); 10] = [
        ("1-idle", |_| {}),
        ("1d-update-pending", |m| m.set_update_pending(true)),
        ("1b-drop-hover", |m| {
            m.set_drag_hover(true);
        }),
        ("2-picked", |m| {
            m.set_phase(Phase::Picked);
        }),
        ("2b-picked-several", |m| {
            m.set_phase(Phase::Picked);
            m.set_sources(rows(&[
                (r"A001_R2KL", r"D:\SHOOT_DAY_12\A001_R2KL"),
                (r"B001_R3PQ", r"E:\SHOOT_DAY_12\B001_R3PQ"),
                (r"C001_X9TT", r"F:\C001_X9TT"),
            ]));
        }),
        ("2c-picked-several-error", |m| {
            m.set_phase(Phase::Picked);
            m.set_sources(rows(&[
                (r"A001_R2KL", r"D:\SHOOT_DAY_12\A001_R2KL"),
                (
                    r"B001_R3PQ",
                    r"E:\Volumes\Shoot day 12 second unit backup\CAMERA_B\B001_R3PQ",
                ),
                (r"C001_X9TT", r"F:\C001_X9TT"),
                (r"D001_A7HH", r"G:\D001_A7HH"),
                (r"E001_K2MN", r"H:\E001_K2MN"),
                (r"F001_P0QR", r"I:\F001_P0QR"),
            ]));
            m.set_source_error(
                "A001C003_250612.mov is a file. Pick the folder that holds the camera originals."
                    .into(),
            );
        }),
        ("3-running", |m| {
            m.set_phase(Phase::Running);
            m.set_files_found("214".into());
            m.set_clips_done("17".into());
            m.set_clips_total("25".into());
            m.set_problems("2".into());
            m.set_has_problems(true);
            m.set_progress(0.68);
        }),
        ("4-done", |m| {
            m.set_phase(Phase::Done);
            m.set_summary("6 of 25 clips need attention".into());
            m.set_has_problems(true);
        }),
        ("5-failed", |m| {
            m.set_phase(Phase::Failed);
            m.set_failure(
                "The output folder D:\\Reports is read-only. Choose another folder in Settings."
                    .into(),
            );
        }),
        ("6-cancelled", |m| {
            m.set_phase(Phase::Cancelled);
        }),
    ];
    for (name, setup) in screens {
        let m = MainWindow::new().unwrap();
        m.set_source("D:\\SHOOT_DAY_12\\CAMERA".into());
        m.set_source_name("SHOOT_DAY_12".into());
        m.set_pdf_name("Luna Report 2026-10-16 1334.pdf".into());
        m.set_html_name("Luna Report 2026-10-16 1334.html".into());
        m.set_csv_name("Luna Report 2026-10-16 1334.csv".into());
        m.set_folder(
            "C:\\Users\\dana\\Documents\\Luna Reports\\Luna Report 2026-10-16 1334".into(),
        );
        m.set_header_production("Night Shift".into());
        m.set_header_fields(ModelRc::new(VecModel::from(vec![
            CustomField {
                label: "Shoot day".into(),
                value: "12".into(),
            },
            CustomField {
                label: "Unit".into(),
                value: "Main".into(),
            },
        ])));
        setup(&m);
        let spin = 0.0;
        m.show().unwrap();
        platform
            .last_window()
            .set_size(PhysicalSize::new(size.0, size.1));
        settle(&platform.last_window(), size);
        draw(&m, &mut moon, &mut sky, size, spin);
        snap(
            &platform.last_window(),
            size,
            &dir.join(format!("{name}.ppm")),
        );
        m.hide().unwrap();
    }

    // Six custom fields wrap onto a second row; and the same screen, then one
    // row of fields, in a short window, where the Moon gives way.
    for (name, fields, size) in [
        ("2d-picked-fields-wrap", 6, (880, 720)),
        ("2e-picked-fields-wrap-short", 6, (800, 600)),
        ("2f-picked-short", 2, (800, 600)),
    ] {
        let m = MainWindow::new().unwrap();
        m.set_phase(Phase::Picked);
        m.set_source("D:\\SHOOT_DAY_12\\CAMERA".into());
        m.set_source_name("SHOOT_DAY_12".into());
        m.set_header_production("Night Shift".into());
        let all = [
            ("Shoot day", "12"),
            ("Unit", "Main"),
            ("DIT", "Dana Levi"),
            ("Location", "Stage 4, Herzliya Studios"),
            ("Camera operator", "Noa Bar"),
            ("Data manager", "Omer Katz"),
        ];
        m.set_header_fields(ModelRc::new(VecModel::from(
            all[..fields]
                .iter()
                .map(|(label, value)| CustomField {
                    label: (*label).into(),
                    value: (*value).into(),
                })
                .collect::<Vec<_>>(),
        )));
        m.show().unwrap();
        platform
            .last_window()
            .set_size(PhysicalSize::new(size.0, size.1));
        settle(&platform.last_window(), size);
        draw(&m, &mut moon, &mut sky, size, 0.0);
        snap(
            &platform.last_window(),
            size,
            &dir.join(format!("{name}.ppm")),
        );
        m.hide().unwrap();
    }

    // A run from start to finish, the Moon turning as it goes. LUNA_MOTION
    // sets the frame count; the frames make a video of the real window.
    let frames: usize = std::env::var("LUNA_MOTION")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let idle = std::env::var_os("LUNA_MOTION_IDLE").is_some();
    for i in 0..frames {
        let t = i as f32 / (frames.max(2) - 1) as f32;
        let m = MainWindow::new().unwrap();
        m.set_source(r"D:\SHOOT_DAY_12\CAMERA".into());
        m.set_source_name("SHOOT_DAY_12".into());
        m.set_header_production("Night Shift".into());
        // LUNA_MOTION_IDLE: Luna waiting, at the app's own speed and 15 fps.
        let spin = if idle {
            i as f32 / 15.0 / 90.0 * std::f32::consts::TAU
        } else {
            m.set_phase(Phase::Running);
            let done = (t * 25.0).round() as u32;
            m.set_clips_done(done.to_string().into());
            m.set_clips_total("25".into());
            m.set_progress(t);
            // Several turns' worth of spin over the clip, so the motion shows.
            t * 1.4
        };
        m.show().unwrap();
        platform
            .last_window()
            .set_size(PhysicalSize::new(size.0, size.1));
        settle(&platform.last_window(), size);
        draw(&m, &mut moon, &mut sky, size, spin);
        snap(
            &platform.last_window(),
            size,
            &dir.join(format!("motion-{i:03}.ppm")),
        );
        m.hide().unwrap();
    }

    // Settings replaces the moon; Credits sits behind a link in it.
    // Also the "Save changes?" prompt, and Settings under the macOS title bar.
    for (name, credits, prompt, mac, size) in [
        ("7-settings", false, false, false, size),
        ("7b-settings-prompt", false, true, false, size),
        ("7c-settings-mac", false, false, true, size),
        ("7e-settings-short", false, false, false, (800, 560)),
        ("8-credits", true, false, false, size),
    ] {
        let m = MainWindow::new().unwrap();
        m.set_native_frame(mac);
        m.set_header_production("Night Shift".into());
        let spin = 0.0;
        let state = m.global::<SettingsState>();
        state.set_production("Night Shift".into());
        state.set_app_version("2026.10.0".into());
        state.set_can_check_updates(true);
        m.set_update_pending(true);
        state.set_company("Lumen Rentals".into());
        state.set_author("Dana Levi".into());
        state.set_fields(ModelRc::new(VecModel::from(vec![CustomField {
            label: "Shoot day".into(),
            value: "12".into(),
        }])));
        state.set_output_dir(r"C:\Users\dana\Documents\Luna Reports".into());
        state.set_can_save(true);
        state.set_show_credits(credits);
        state.set_confirm_leave(prompt);
        state.set_can_shell_menu(true);
        state.set_shell_menu(true);
        state.set_copy_to_source(true);
        state.set_colour(ColourChoice::Lut);
        state.set_lut_name("Show_LogC4_to_Rec709_v3.cube".into());
        state.set_camera_look(true);
        state.set_recent_luts(ModelRc::new(VecModel::from(vec![
            SharedString::from("Show_LogC4_to_Rec709_v3.cube"),
            SharedString::from("Night_Ext_v2.cube"),
        ])));
        state.set_recent_current(0);
        state.set_credits(ModelRc::new(VecModel::from(vec![
            Component {
                name: "Slint".into(),
                licence: "Royalty-free 2.0".into(),
            },
            Component {
                name: "Typst".into(),
                licence: "Apache-2.0".into(),
            },
        ])));
        m.set_settings_open(true);
        m.show().unwrap();
        platform
            .last_window()
            .set_size(PhysicalSize::new(size.0, size.1));
        settle(&platform.last_window(), size);
        draw(&m, &mut moon, &mut sky, size, spin);
        snap(
            &platform.last_window(),
            size,
            &dir.join(format!("{name}.ppm")),
        );
        m.hide().unwrap();
    }

    // Settings with nothing set, every error showing, at the smallest window.
    {
        let m = MainWindow::new().unwrap();
        let state = m.global::<SettingsState>();
        state.set_app_version("2026.10.0".into());
        state.set_output_dir(
            r"\\nas-production-01\shoots\2026\The Long Night\Camera Reports".into(),
        );
        state.set_colour(ColourChoice::Lut);
        state.set_lut_error("Show_LogC4_to_Rec709_v3.cube: line 4 isn't a LUT row".into());
        state.set_logo_error("logo.png: Use a PNG, JPEG or SVG file.".into());
        state.set_can_shell_menu(true);
        state.set_shell_menu_error(
            "Couldn't add the right-click menu entry: access is denied".into(),
        );
        state.set_save_error("Give every custom field a label, or remove it.".into());
        state.set_fields(ModelRc::new(VecModel::from(vec![
            CustomField {
                label: "".into(),
                value: "Second unit, splinter".into(),
            };
            6
        ])));
        m.set_settings_open(true);
        m.show().unwrap();
        let small = (800, 560);
        platform
            .last_window()
            .set_size(PhysicalSize::new(small.0, small.1));
        settle(&platform.last_window(), small);
        draw(&m, &mut moon, &mut sky, small, 0.0);
        snap(
            &platform.last_window(),
            small,
            &dir.join("7d-settings-bare-small.ppm"),
        );
        m.hide().unwrap();
    }

    // Settings at the smallest window: a button with the keyboard focus, then
    // the LUT menu open.
    {
        let m = MainWindow::new().unwrap();
        let state = m.global::<SettingsState>();
        state.set_app_version("2026.10.0".into());
        state.set_output_dir(r"C:\Users\dana\Documents\Luna Reports".into());
        state.set_colour(ColourChoice::Lut);
        state.set_lut_name("Show_LogC4_to_Rec709_v3.cube".into());
        state.set_recent_luts(ModelRc::new(VecModel::from(vec![
            SharedString::from("Show_LogC4_to_Rec709_v3.cube"),
            SharedString::from("Night_Ext_v2.cube"),
        ])));
        state.set_recent_current(0);
        m.set_settings_open(true);
        m.show().unwrap();
        let small = (800, 560);
        let window = platform.last_window();
        window.set_size(PhysicalSize::new(small.0, small.1));
        settle(&window, small);
        draw(&m, &mut moon, &mut sky, small, 0.0);
        let tab: SharedString = slint::platform::Key::Tab.into();
        for (presses, name) in [
            (1, "7f-settings-focus-icon"),
            (5, "7g-settings-focus-button"),
        ] {
            for _ in 0..presses {
                window.dispatch_event(WindowEvent::KeyPressed { text: tab.clone() });
                window.dispatch_event(WindowEvent::KeyReleased { text: tab.clone() });
            }
            snap(&window, small, &dir.join(format!("{name}.ppm")));
        }
        let position = LogicalPosition::new(LUT_MENU.0, LUT_MENU.1);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
        let position = LogicalPosition::new(LUT_MENU.0 - 120.0, LUT_MENU.1 + 62.0);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        snap(&window, small, &dir.join("7h-settings-lut-menu.ppm"));
        m.hide().unwrap();
    }

    // Tooltips: the pointer rests on a control until its tooltip shows.
    type Tip = (&'static str, Screen, (f32, f32));
    let tips: [Tip; 6] = [
        ("9a-tip-settings", |_| {}, (689.0, 22.0)),
        (
            "9b-tip-open-pdf",
            |m| {
                m.set_phase(Phase::Done);
                m.set_summary("25 clips".into());
            },
            (TIP_OPEN_PDF.0, TIP_OPEN_PDF.1),
        ),
        (
            "9c-tip-clipped-path",
            |m| {
                m.set_phase(Phase::Picked);
                m.set_sources(rows(&[
                    (r"A001_R2KL", r"D:\SHOOT_DAY_12\A001_R2KL"),
                    (
                        r"B001_R3PQ",
                        r"E:\Volumes\Shoot day 12 second unit backup\CAMERA_B\B001_R3PQ",
                    ),
                ]));
            },
            (TIP_PATH.0, TIP_PATH.1),
        ),
        (
            "9d-tip-source-drive",
            |m| {
                let state = m.global::<SettingsState>();
                state.set_output_dir(r"C:\Users\dana\Documents\Luna Reports".into());
                state.set_camera_look(true);
                m.set_settings_open(true);
            },
            (TIP_SOURCE_DRIVE.0, TIP_SOURCE_DRIVE.1),
        ),
        (
            "9e-tip-clipped-destination",
            |m| {
                let state = m.global::<SettingsState>();
                state.set_output_dir(r"C:\Users\dana\Documents\Luna Reports".into());
                m.set_settings_open(true);
            },
            (TIP_DESTINATION.0, TIP_DESTINATION.1),
        ),
        (
            "9f-tip-colour-none",
            |m| m.set_settings_open(true),
            (TIP_NONE.0, TIP_NONE.1),
        ),
    ];
    for (name, setup, (x, y)) in tips {
        let m = MainWindow::new().unwrap();
        m.set_pdf_name("Luna Report 2026-10-16 1334.pdf".into());
        m.set_source_name("SHOOT_DAY_12".into());
        m.set_header_production("Night Shift".into());
        setup(&m);
        m.show().unwrap();
        let window = platform.last_window();
        window.set_size(PhysicalSize::new(size.0, size.1));
        settle(&platform.last_window(), size);
        draw(&m, &mut moon, &mut sky, size, 0.0);
        snap(&window, size, &dir.join(format!("{name}-before.ppm")));
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(600));
        snap(&window, size, &dir.join(format!("{name}.ppm")));
        m.hide().unwrap();
    }
}

// Where the pointer rests for each tooltip screen, in the 880 × 720 window.
const TIP_OPEN_PDF: (f32, f32) = (372.0, 553.0);
const TIP_PATH: (f32, f32) = (690.0, 447.0);
const TIP_SOURCE_DRIVE: (f32, f32) = (560.0, 448.0);
const TIP_DESTINATION: (f32, f32) = (640.0, 410.0);
const TIP_NONE: (f32, f32) = (676.0, 316.0);

/// The sky and the Moon as the app would draw them for this window's state,
/// once it's laid out. The sky turns with the Moon, much more slowly.
fn draw(
    m: &MainWindow,
    moon: &mut MoonRenderer,
    sky: &mut BackdropRenderer,
    size: (u32, u32),
    spin: f32,
) {
    let progress = m.get_progress();
    let (lit, dial) = match m.get_phase() {
        Phase::Running => (0.08 + 0.92 * progress, progress),
        Phase::Done => (1.0, 1.0),
        _ => (0.08, 0.0),
    };
    let disc = moon.render(
        m.get_moon_box() as u32,
        2,
        MoonFrame {
            lit,
            spin,
            progress: dial,
        },
    );
    let centre = [m.get_moon_x(), m.get_moon_y()];
    let mut pixels = sky.render(
        Sky {
            width: size.0,
            height: size.1,
            centre,
            dial: m.get_moon_box() * 0.42,
            scale: 1.0,
        },
        spin.to_degrees() * 0.25 * 90.0 / 360.0,
    );
    place_moon(&mut pixels, &disc, centre);
    m.set_backdrop_image(slint::Image::from_rgb8(pixels));
}
