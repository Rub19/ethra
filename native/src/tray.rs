use crate::{with_app, App};
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;
use std::ffi::c_void;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub fn show_window() {
    let _ = slint::invoke_from_event_loop(|| {
        with_app(|a| {
            a.ui.window().set_minimized(false);
            let _ = a.ui.show();
            a.ui.window().with_winit_window(|w| w.focus_window());
        });
    });
}

#[link(name = "kernel32")]
extern "system" {
    fn HeapSetInformation(heap: *mut c_void, class: i32, info: *const c_void, len: usize) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn K32EmptyWorkingSet(process: *mut c_void) -> i32;
}

const HEAP_OPTIMIZE_RESOURCES: i32 = 3;

pub fn free_heap() {
    let info = [1u32, 0];
    unsafe {
        HeapSetInformation(std::ptr::null_mut(), HEAP_OPTIMIZE_RESOURCES, info.as_ptr().cast(), std::mem::size_of_val(&info));
    }
}

pub fn rest() {
    free_heap();
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn hide_window(a: &App) {
    crate::images::mark();
    let api = a.ui.global::<crate::Api>();
    api.set_rev(api.get_rev() + 1);
    crate::overlay::bump();
    slint::Timer::single_shot(std::time::Duration::from_millis(50), || {
        if let Some(ui) = with_app(|a| a.ui.clone_strong()) {
            let _ = ui.hide();
        }
        crate::images::trim(0);
        rest();
    });
}

thread_local! {
    static ITEMS: std::cell::RefCell<Vec<MenuItem>> = const { std::cell::RefCell::new(vec![]) };
}

pub fn rename() {
    ITEMS.with_borrow(|l| {
        for (item, text) in l.iter().zip([tr!("Ouvrir Kairo", "Open Kairo"), tr!("Quitter", "Quit")]) {
            item.set_text(text);
        }
    });
}

thread_local! {
    static TRAY: std::cell::RefCell<Option<TrayIcon>> = const { std::cell::RefCell::new(None) };
}

fn painted() -> Option<Icon> {
    Icon::from_rgba(crate::logo::small(32).into_raw(), 32, 32).ok()
}

pub fn repaint() {
    TRAY.with_borrow(|t| {
        if let Some(t) = t {
            let _ = t.set_icon(painted());
        }
    });
}

pub fn close() {
    TRAY.take();
}

pub fn start() {
    TRAY.set(build());
}

fn build() -> Option<TrayIcon> {
    let icon = painted()?;
    let open = MenuItem::new(tr!("Ouvrir Kairo", "Open Kairo"), true, None);
    let quit = MenuItem::new(tr!("Quitter", "Quit"), true, None);
    let menu = Menu::new();
    menu.append_items(&[&open, &quit]).ok()?;
    let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
    ITEMS.set(vec![open, quit]);
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == open_id {
            show_window();
        } else if e.id == quit_id {
            let _ = slint::invoke_from_event_loop(|| {
                let _ = slint::quit_event_loop();
            });
        }
    }));
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show_window();
        }
    }));
    TrayIconBuilder::new().with_tooltip("Kairo").with_icon(icon).with_menu(Box::new(menu)).build().ok()
}
