use gtk4::prelude::*;

use crate::{settings, xdg};

/// The About window.
///
/// This is a personal fork, so it carries no website or issue links — there is no public tracker to
/// send anyone to. The MIT copyright line stays because the licence requires preserving it in a
/// derivative work.
///
/// The troubleshooting section reports where this install actually keeps its files, which is the
/// detail worth having to hand when something misbehaves.
pub fn present(app: &libadwaita::Application) {
    let about = libadwaita::AboutWindow::builder()
        .application(app)
        .application_name("OpenUsage")
        .version(env!("CARGO_PKG_VERSION"))
        .comments("Usage tracker for Claude, Codex, Grok, and OpenCode.")
        .developer_name("An MIT fork of robinebers/openusage.")
        .copyright("Copyright Robin Ebers")
        .license_type(gtk4::License::MitX11)
        .debug_info(debug_info())
        .debug_info_filename("openusage-details.txt")
        .build();
    about.present();
}

/// Where this install reads and writes, resolved the same way the rest of the app resolves it, so a
/// custom `XDG_*` value shows here rather than the default it is overriding. A path that cannot be
/// resolved says so instead of printing a guess.
fn debug_info() -> String {
    fn show(path: anyhow::Result<std::path::PathBuf>) -> String {
        match path {
            Ok(path) => path.display().to_string(),
            Err(error) => format!("(unavailable: {error})"),
        }
    }

    format!(
        "OpenUsage tray {}\n\
         \n\
         Config:   {}\n\
         Logs:     {}\n\
         Settings: {}\n\
         \n\
         Providers: Claude, Codex, Grok, OpenCode\n\
         Usage data comes from the openusage CLI; this shell renders it.",
        env!("CARGO_PKG_VERSION"),
        show(xdg::config_home()),
        show(xdg::state_home()),
        show(settings::settings_path()),
    )
}
