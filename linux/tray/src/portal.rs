use std::collections::HashMap;

use gio::{BusType, DBusCallFlags};
use glib::variant::ToVariant;

use crate::app::APPLICATION_ID;

const PORTAL_BUS: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const HOST_REGISTRY_INTERFACE: &str = "org.freedesktop.host.portal.Registry";
const HOST_REGISTRY_METHOD: &str = "Register";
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

    let parameters = host_registry_parameters();
    if let Err(error) = connection.call_sync(
        Some(PORTAL_BUS),
        PORTAL_PATH,
        HOST_REGISTRY_INTERFACE,
        HOST_REGISTRY_METHOD,
        Some(&parameters),
        None,
        DBusCallFlags::NONE,
        2_000,
        gio::Cancellable::NONE,
    ) {
        // GLib registers the application with the portal's host registry itself once the app id and
        // a matching desktop file exist, so this call usually comes back already-associated. That is
        // the success path, not a fault — reporting it as a failure would train the reader to ignore
        // a line that does matter when registration genuinely fails.
        if error.message().contains("already associated") {
            eprintln!("XDG portal host app id already registered by GLib");
        } else {
            eprintln!("XDG portal host app registration failed: {error}");
        }
    }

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

fn host_registry_parameters() -> glib::Variant {
    let options = HashMap::<String, glib::Variant>::new();
    (APPLICATION_ID, options).to_variant()
}

fn log_unavailable(reason: &str) {
    eprintln!("XDG GlobalShortcuts portal is unavailable ({reason}).");
    eprintln!("Configure the compositor shortcut directly: {HYPRLAND_BIND}");
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        host_registry_parameters, HOST_REGISTRY_INTERFACE, HOST_REGISTRY_METHOD, PORTAL_BUS,
        PORTAL_PATH,
    };
    use crate::app::APPLICATION_ID;

    #[test]
    fn host_registry_call_matches_portal_contract() {
        assert_eq!(PORTAL_BUS, "org.freedesktop.portal.Desktop");
        assert_eq!(PORTAL_PATH, "/org/freedesktop/portal/desktop");
        assert_eq!(
            HOST_REGISTRY_INTERFACE,
            "org.freedesktop.host.portal.Registry"
        );
        assert_eq!(HOST_REGISTRY_METHOD, "Register");
        assert_eq!(APPLICATION_ID, "io.openusage.Tray");

        let parameters = host_registry_parameters();
        let Some((app_id, options)) = parameters.get::<(String, HashMap<String, glib::Variant>)>()
        else {
            panic!("host registry parameters must have the (app_id, options) tuple shape");
        };
        assert_eq!(app_id, APPLICATION_ID);
        assert!(options.is_empty());
    }
}
