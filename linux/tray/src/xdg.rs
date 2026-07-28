use std::env;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

pub fn config_home() -> Result<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| anyhow!("HOME is unset or not an absolute path"))?;
    Ok(config_home_from(env::var_os("XDG_CONFIG_HOME"), &home))
}

fn config_home_from(xdg_value: Option<std::ffi::OsString>, home: &Path) -> PathBuf {
    xdg_value
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::Mutex;

    use super::{config_home, config_home_from};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn accepts_absolute_xdg_config_home() {
        assert_eq!(
            config_home_from(
                Some(OsString::from("/tmp/openusage-config")),
                Path::new("/home/me")
            ),
            Path::new("/tmp/openusage-config")
        );
    }

    #[test]
    fn relative_xdg_config_home_uses_home_default() {
        let guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old_xdg = env::var_os("XDG_CONFIG_HOME");
        let old_home = env::var_os("HOME");
        env::set_var("XDG_CONFIG_HOME", "relative/config");
        env::set_var("HOME", "/home/openusage-test");

        let result = config_home();

        match old_xdg {
            Some(value) => env::set_var("XDG_CONFIG_HOME", value),
            None => env::remove_var("XDG_CONFIG_HOME"),
        }
        match old_home {
            Some(value) => env::set_var("HOME", value),
            None => env::remove_var("HOME"),
        }
        drop(guard);

        assert_eq!(
            result.ok().as_deref(),
            Some(Path::new("/home/openusage-test/.config"))
        );
    }
}
