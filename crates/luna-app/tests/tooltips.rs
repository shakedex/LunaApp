//! A tooltip never gets in the way: with one showing, its button still takes
//! the click.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use luna_app::ui::MainWindow;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, PlatformError};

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

#[test]
fn button_takes_the_click_while_its_tooltip_shows() {
    let platform: &'static Headless = Box::leak(Box::new(Headless {
        window: RefCell::new(None),
    }));
    slint::platform::set_platform(Box::new(platform)).unwrap();

    let m = MainWindow::new().unwrap();
    let opened = Rc::new(Cell::new(false));
    m.on_open_settings({
        let opened = opened.clone();
        move || opened.set(true)
    });
    m.show().unwrap();
    let window = platform.window.borrow().clone().unwrap();
    window.set_size(PhysicalSize::new(880, 640));
    slint::platform::update_timers_and_animations();

    // The Settings gear in the title bar.
    let gear = LogicalPosition::new(689.0, 22.0);
    window.dispatch_event(WindowEvent::PointerMoved { position: gear });
    std::thread::sleep(Duration::from_millis(600));
    slint::platform::update_timers_and_animations();
    window.draw_if_needed(|_| {});

    for event in [
        WindowEvent::PointerPressed {
            position: gear,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position: gear,
            button: PointerEventButton::Left,
        },
    ] {
        window.dispatch_event(event);
    }
    assert!(opened.get());
}
