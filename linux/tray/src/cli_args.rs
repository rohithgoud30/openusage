use std::ffi::OsString;

use anyhow::{bail, Result};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Bare,
    Toggle,
    Quit,
    Version,
}

pub fn parse<I>(arguments: I) -> Result<Command>
where
    I: IntoIterator<Item = OsString>,
{
    let mut arguments = arguments.into_iter();
    let _program = arguments.next();
    let Some(flag) = arguments.next() else {
        return Ok(Command::Bare);
    };
    if arguments.next().is_some() {
        bail!("only one of --toggle, --quit, or --version may be supplied");
    }

    match flag.to_str() {
        Some("--toggle") => Ok(Command::Toggle),
        Some("--quit") => Ok(Command::Quit),
        Some("--version") => Ok(Command::Version),
        Some(other) => bail!("unknown argument: {other}"),
        None => bail!("arguments must be valid UTF-8"),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{parse, Command};

    #[test]
    fn parses_supported_commands() {
        assert_eq!(parse([OsString::from("tray")]).ok(), Some(Command::Bare));
        assert_eq!(
            parse([OsString::from("tray"), OsString::from("--toggle")]).ok(),
            Some(Command::Toggle)
        );
        assert_eq!(
            parse([OsString::from("tray"), OsString::from("--quit")]).ok(),
            Some(Command::Quit)
        );
    }

    #[test]
    fn rejects_unknown_or_combined_flags() {
        assert!(parse([OsString::from("tray"), OsString::from("--bad")]).is_err());
        assert!(parse([
            OsString::from("tray"),
            OsString::from("--toggle"),
            OsString::from("--quit")
        ])
        .is_err());
    }
}
