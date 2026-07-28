use std::env;

use openusage_tray::cli_args::{self, Command};

fn main() -> glib::ExitCode {
    let arguments = env::args_os().collect::<Vec<_>>();
    if matches!(cli_args::parse(arguments), Ok(Command::Version)) {
        println!("openusage-tray {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }
    openusage_tray::app::run()
}
