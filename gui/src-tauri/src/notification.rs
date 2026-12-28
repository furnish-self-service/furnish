//! Desktop notifications, for what the person should know while the window is closed. Choosing one
//! opens the window. Each system's own way: Tauri's notification plugin doesn't report clicks on
//! computers.

use tauri::{AppHandle, Emitter};

/// Show the window where the person sees what is wrong (the page knows where).
fn chosen(app: &AppHandle) {
    crate::tray::show(app);
    let _ = app.emit("furnish://update-failure-chosen", ());
}

/// Show a notification. `open` labels the action, where the desktop shows one.
#[cfg(target_os = "linux")]
pub fn show(app: &AppHandle, brand: String, title: String, body: String, open: String) {
    // On the main thread, whose main loop delivers the answer and the signal.
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(err) = freedesktop::show(&brand, &title, &body, &open, move || chosen(&handle)) {
            eprintln!("warning: can't show a notification: {err}");
        }
    });
}

#[cfg(target_os = "linux")]
mod freedesktop {
    use std::{cell::RefCell, rc::Rc};

    use gio::prelude::*;
    use glib::VariantTy;

    const NAME: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    pub fn show(brand: &str, title: &str, body: &str, open: &str, chosen: impl Fn() + 'static) -> Result<(), glib::Error> {
        let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)?;
        // The body may contain markup, the title not.
        let body = glib::markup_escape_text(body);
        let hints = glib::VariantDict::new(None);
        // The branded entry (see `desktop_entry`), for the name and icon.
        hints.insert("desktop-entry", "furnish");
        let arguments = glib::Variant::tuple_from_iter([
            brand.to_variant(),
            0u32.to_variant(),
            "furnish-gui".to_variant(),
            title.to_variant(),
            body.as_str().to_variant(),
            // "default": choosing the notification itself.
            ["default", open].to_variant(),
            hints.end(),
            // Until the person closes it: shown once, possibly while nobody is at the computer.
            0i32.to_variant(),
        ]);
        let signals = bus.clone();
        bus.call(
            Some(NAME),
            PATH,
            NAME,
            "Notify",
            Some(&arguments),
            Some(VariantTy::new("(u)").expect("valid type")),
            gio::DBusCallFlags::NONE,
            -1,
            None::<&gio::Cancellable>,
            move |reply| match reply.map(|r| r.get::<(u32,)>()) {
                Ok(Some((id,))) => on_chosen(&signals, id, chosen),
                Ok(None) => {}
                Err(err) => eprintln!("warning: can't show a notification: {err}"),
            },
        );
        Ok(())
    }

    /// Call `chosen` when the person chooses notification `id`; listen no longer once it is closed.
    fn on_chosen(bus: &gio::DBusConnection, id: u32, chosen: impl Fn() + 'static) {
        let subscription = Rc::new(RefCell::new(None));
        let listening = subscription.clone();
        let signals = bus.clone();
        *subscription.borrow_mut() = Some(bus.signal_subscribe(
            Some(NAME),
            Some(NAME),
            None,
            Some(PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |_, _, _, _, signal, values| {
                if values.n_children() != 2 || values.child_value(0).get::<u32>() != Some(id) {
                    return;
                }
                match signal {
                    "ActionInvoked" => chosen(),
                    // 1: expired. It may still be in the desktop's history, to choose from there.
                    "NotificationClosed" if values.child_value(1).get::<u32>() != Some(1) => {
                        if let Some(subscription) = listening.borrow_mut().take() {
                            signals.signal_unsubscribe(subscription);
                        }
                    }
                    _ => {}
                }
            },
        ));
    }
}

/// The Start menu entry of the installed app carries this ID; Windows shows notifications only of
/// apps that have one.
#[cfg(windows)]
pub fn show(app: &AppHandle, _brand: String, title: String, body: String, _open: String) {
    use tauri_winrt_notification::Toast;
    let handle = app.clone();
    let toast = Toast::new(&app.config().identifier).title(&title).text1(&body).on_activated(move |_| {
        chosen(&handle);
        Ok(())
    });
    if let Err(err) = toast.show() {
        eprintln!("warning: can't show a notification: {err}");
    }
}

#[cfg(target_os = "macos")]
pub fn show(app: &AppHandle, _brand: String, title: String, body: String, _open: String) {
    use mac_notification_sys::{Notification, NotificationResponse, set_application};
    let handle = app.clone();
    // Waits until the person chooses or dismisses it.
    std::thread::spawn(move || {
        // Fails when set before, which is fine.
        let _ = set_application(&handle.config().identifier);
        match Notification::new().title(&title).message(&body).wait_for_click(true).send() {
            Ok(NotificationResponse::Click | NotificationResponse::ActionButton(_)) => chosen(&handle),
            Ok(_) => {}
            Err(err) => eprintln!("warning: can't show a notification: {err}"),
        }
    });
}
