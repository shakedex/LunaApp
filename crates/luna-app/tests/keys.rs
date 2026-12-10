//! Esc leaves Settings and Enter creates the report, wherever the focus is.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use luna_app::ui::{MainWindow, Phase, SettingsState};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, PlatformError, SharedString};

struct Headless {
    window: RefCell<Option<Rc<MinimalSoftwareWindow>>>,
}

impl Platform for &'static Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        *self.window.borrow_mut() = Some(w.clone());
        Ok(w)
    }
}

fn press(window: &MinimalSoftwareWindow, key: Key) {
    let text: SharedString = key.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for event in [
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        },
    ] {
        window.dispatch_event(event);
    }
}

#[test]
fn esc_and_enter() {
    let platform: &'static Headless = Box::leak(Box::new(Headless {
        window: RefCell::new(None),
    }));
    slint::platform::set_platform(Box::new(platform)).unwrap();

    let m = MainWindow::new().unwrap();
    let started = Rc::new(Cell::new(0));
    m.on_start({
        let started = started.clone();
        move || started.set(started.get() + 1)
    });
    let backs = Rc::new(Cell::new(0));
    let state = m.global::<SettingsState>();
    state.on_back({
        let backs = backs.clone();
        move || backs.set(backs.get() + 1)
    });
    m.show().unwrap();
    let window = platform.window.borrow().clone().unwrap();
    window.set_size(PhysicalSize::new(880, 720));
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    slint::platform::update_timers_and_animations();
    window.draw_if_needed(|_| {});

    // Nothing to start or leave while Luna waits for a folder.
    press(&window, Key::Return);
    press(&window, Key::Escape);
    assert_eq!((started.get(), backs.get()), (0, 0));

    // A folder is picked: Enter creates the report.
    m.set_phase(Phase::Picked);
    window.draw_if_needed(|_| {});
    press(&window, Key::Return);
    assert_eq!(started.get(), 1);

    // Also from the Production field, once.
    click(&window, 250.0, 604.0);
    press(&window, Key::Return);
    assert_eq!(started.get(), 2);

    // Settings: Esc is Back, also from a text field.
    m.set_settings_open(true);
    window.draw_if_needed(|_| {});
    press(&window, Key::Return);
    assert_eq!(started.get(), 2);
    press(&window, Key::Escape);
    assert_eq!(backs.get(), 1);
    click(&window, 270.0, 168.0);
    press(&window, Key::Escape);
    assert_eq!(backs.get(), 2);

    // Esc closes Credits and the prompt before it leaves Settings.
    state.set_show_credits(true);
    press(&window, Key::Escape);
    assert!(!state.get_show_credits());
    state.set_confirm_leave(true);
    press(&window, Key::Escape);
    assert!(!state.get_confirm_leave());
    assert_eq!(backs.get(), 2);
}
