use gtk4::prelude::*;

pub fn present(app: &libadwaita::Application) {
    let about = libadwaita::AboutWindow::builder()
        .application(app)
        .application_name("OpenUsage")
        .version(env!("CARGO_PKG_VERSION"))
        .comments("Menu-bar usage tracker for Claude, Codex, Grok, and OpenCode.")
        .copyright("Copyright Robin Ebers")
        .license_type(gtk4::License::MitX11)
        .website("https://github.com/robinebers/openusage")
        .issue_url("https://github.com/robinebers/openusage/issues")
        .developer_name("An MIT fork of robinebers/openusage.")
        .build();
    about.present();
}
