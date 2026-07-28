use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::xdg;

const DESKTOP_FILE_NAME: &str = "io.openusage.Tray.desktop";

pub fn is_enabled() -> Result<bool> {
    is_enabled_at(&desktop_file_path()?)
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    let path = desktop_file_path()?;
    if enabled {
        let executable =
            std::env::current_exe().context("could not resolve the running executable path")?;
        write_desktop_file(&path, &executable)
    } else {
        remove_desktop_file(&path)
    }
}

fn desktop_file_path() -> Result<PathBuf> {
    Ok(xdg::config_home()?
        .join("autostart")
        .join(DESKTOP_FILE_NAME))
}

fn is_enabled_at(path: &Path) -> Result<bool> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("could not read autostart file {}", path.display()));
        }
    };
    let explicitly_disabled = contents.lines().any(|line| {
        line.split_once('=').is_some_and(|(key, value)| {
            key.trim() == "X-GNOME-Autostart-enabled" && value.trim().eq_ignore_ascii_case("false")
        })
    });
    Ok(!explicitly_disabled)
}

fn write_desktop_file(path: &Path, executable: &Path) -> Result<()> {
    let parent = path
        .parent()
        .context("autostart file path has no parent directory")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("could not create autostart directory {}", parent.display()))?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=OpenUsage\nExec={}\nX-GNOME-Autostart-enabled=true\n",
        quote_exec_path(executable)
    );
    fs::write(path, entry)
        .with_context(|| format!("could not write autostart file {}", path.display()))
}

fn remove_desktop_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error)
            .with_context(|| format!("could not remove autostart file {}", path.display())),
    }
}

fn quote_exec_path(path: &Path) -> String {
    let value = path.to_string_lossy();
    if value.chars().any(char::is_whitespace) || value.contains('"') {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        value.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::Path;

    use super::{is_enabled, is_enabled_at, quote_exec_path, set_enabled, DESKTOP_FILE_NAME};
    use crate::xdg::XDG_ENV_LOCK;

    #[test]
    fn writes_reads_and_removes_xdg_autostart_entry() {
        let guard = XDG_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old_xdg = env::var_os("XDG_CONFIG_HOME");
        let directory =
            env::temp_dir().join(format!("openusage-autostart-test-{}", std::process::id()));
        let cleanup_before = fs::remove_dir_all(&directory);
        assert!(
            cleanup_before.is_ok()
                || cleanup_before
                    .as_ref()
                    .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        );
        env::set_var("XDG_CONFIG_HOME", &directory);

        let initially_enabled = is_enabled();
        let enable_result = set_enabled(true);
        let enabled = is_enabled();
        let path = directory.join("autostart").join(DESKTOP_FILE_NAME);
        let contents = fs::read_to_string(&path);
        let disable_result = set_enabled(false);
        let disabled = is_enabled();

        match old_xdg {
            Some(value) => env::set_var("XDG_CONFIG_HOME", value),
            None => env::remove_var("XDG_CONFIG_HOME"),
        }
        let cleanup_result = fs::remove_dir_all(&directory);
        drop(guard);

        assert_eq!(initially_enabled.ok(), Some(false));
        assert!(enable_result.is_ok());
        assert_eq!(enabled.ok(), Some(true));
        assert!(contents
            .as_deref()
            .is_ok_and(|value| value.contains("X-GNOME-Autostart-enabled=true")));
        assert!(contents
            .as_deref()
            .is_ok_and(|value| value.contains("Exec=")));
        assert!(disable_result.is_ok());
        assert_eq!(disabled.ok(), Some(false));
        assert!(!path.exists());
        assert!(cleanup_result.is_ok());
    }

    #[test]
    fn read_back_defaults_present_files_to_enabled_unless_explicitly_false() {
        let directory = env::temp_dir().join(format!(
            "openusage-autostart-read-test-{}",
            std::process::id()
        ));
        let path = directory.join(DESKTOP_FILE_NAME);
        assert!(fs::create_dir_all(&directory).is_ok());
        assert!(fs::write(&path, "[Desktop Entry]\nType=Application\n").is_ok());
        assert_eq!(is_enabled_at(&path).ok(), Some(true));
        assert!(fs::write(&path, "[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n").is_ok());
        assert_eq!(is_enabled_at(&path).ok(), Some(false));
        assert!(fs::write(
            &path,
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=disabled-ish\n"
        )
        .is_ok());
        assert_eq!(is_enabled_at(&path).ok(), Some(true));
        assert!(fs::remove_dir_all(directory).is_ok());
    }

    #[test]
    fn quotes_exec_paths_with_spaces_and_quotes() {
        assert_eq!(
            quote_exec_path(Path::new("/tmp/Open Usage/bin")),
            "\"/tmp/Open Usage/bin\""
        );
        assert_eq!(quote_exec_path(Path::new("/tmp/a\"b")), "\"/tmp/a\\\"b\"");
        assert_eq!(
            quote_exec_path(Path::new("/usr/bin/openusage-tray")),
            "/usr/bin/openusage-tray"
        );
    }
}
