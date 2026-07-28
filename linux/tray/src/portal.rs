use std::collections::HashMap;

use gio::{BusType, DBusCallFlags};
use glib::variant::ToVariant;

const PORTAL_BUS: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SHORTCUT_INTERFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
pub const HYPRLAND_BIND: &str = "bind = SUPER, U, exec, openusage-tray --toggle";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GlobalShortcutStatus {
    Unavailable,
    SessionRequested,
}

pub fn probe_global_shortcuts() -> GlobalShortcutStatus {
    let connection = match gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
        Ok(connection) => connection,
        Err(error) => {
            log_unavailable(&format!("could not connect to the session bus: {error}"));
            return GlobalShortcutStatus::Unavailable;
        }
    };

    let response = connection.call_sync(
        Some(PORTAL_BUS),
        PORTAL_PATH,
        "org.freedesktop.DBus.Introspectable",
        "Introspect",
        None,
        None,
        DBusCallFlags::NONE,
        2_000,
        gio::Cancellable::NONE,
    );
    let xml = match response {
        Ok(response) => match response.get::<(String,)>() {
            Some((xml,)) => xml,
            None => {
                log_unavailable("portal introspection returned an unexpected response");
                return GlobalShortcutStatus::Unavailable;
            }
        },
        Err(error) => {
            log_unavailable(&format!("portal introspection failed: {error}"));
            return GlobalShortcutStatus::Unavailable;
        }
    };

    if !xml.contains(SHORTCUT_INTERFACE) {
        log_unavailable("the portal does not expose org.freedesktop.portal.GlobalShortcuts");
        return GlobalShortcutStatus::Unavailable;
    }
    eprintln!("XDG GlobalShortcuts portal is available; requesting a shortcut session");

    let token = format!("openusage_{}", std::process::id());
    let mut options = HashMap::new();
    options.insert("handle_token".to_owned(), token.to_variant());
    options.insert(
        "session_handle_token".to_owned(),
        format!("{token}_session").to_variant(),
    );
    let parameters = (options,).to_variant();
    match connection.call_sync(
        Some(PORTAL_BUS),
        PORTAL_PATH,
        SHORTCUT_INTERFACE,
        "CreateSession",
        Some(&parameters),
        None,
        DBusCallFlags::NONE,
        2_000,
        gio::Cancellable::NONE,
    ) {
        Ok(response) => {
            eprintln!("XDG GlobalShortcuts CreateSession request accepted: {response}");
            GlobalShortcutStatus::SessionRequested
        }
        Err(error) => {
            eprintln!("XDG GlobalShortcuts CreateSession failed: {error}");
            eprintln!("Configure the compositor shortcut directly: {HYPRLAND_BIND}");
            GlobalShortcutStatus::Unavailable
        }
    }
}

fn log_unavailable(reason: &str) {
    eprintln!("XDG GlobalShortcuts portal is unavailable ({reason}).");
    eprintln!("Configure the compositor shortcut directly: {HYPRLAND_BIND}");
}
