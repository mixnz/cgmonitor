//! `cgmonitor update`: runs the published installer over the running binary.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const RAW_URL: &str = "https://raw.githubusercontent.com/mixnz/cgmonitor/master";
/// The name the installers write.
const BINARY_NAME: &str = if cfg!(windows) {
    "cgmonitor.exe"
} else {
    "cgmonitor"
};

/// The folder an update of `exe` installs into.
fn install_dir(exe: &Path) -> Result<&Path, String> {
    exe.parent()
        .filter(|_| exe.file_name().is_some_and(|name| name == BINARY_NAME))
        .ok_or_else(|| format!("only a binary named {BINARY_NAME} can update itself"))
}

/// Where a running program is moved, so that a new one can take its name.
fn old_copy(exe: &Path) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(".old");
    PathBuf::from(name)
}

/// Runs `install` with `exe` moved away, and moves it back unless a new one appeared.
#[cfg(any(windows, test))]
pub fn with_old_aside<T>(exe: &Path, install: impl FnOnce() -> T) -> std::io::Result<T> {
    let old = old_copy(exe);
    let _ = fs::remove_file(&old);
    fs::rename(exe, &old)?;
    let result = install();
    if !exe.exists() {
        fs::rename(&old, exe)?;
    }
    Ok(result)
}

/// Removes what an earlier update left behind; it could not delete itself then.
pub fn clean_up() {
    if cfg!(windows)
        && let Ok(exe) = env::current_exe()
    {
        let _ = fs::remove_file(old_copy(&exe));
    }
}

#[cfg(unix)]
fn installer() -> Command {
    let mut command = Command::new("sh");
    // Fetched in full first: piping `curl` into `sh` would hide a failed download.
    command
        .arg("-c")
        .arg(r#"script=$(curl -fsSL "$1") && printf '%s\n' "$script" | sh"#)
        .arg("sh")
        .arg(format!("{RAW_URL}/install.sh"));
    command
}

#[cfg(windows)]
fn installer() -> Command {
    // A full path, so a planted `powershell.exe` is never started.
    let shell = crate::platform::system_file(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut command = Command::new(shell);
    command
        .args(["-NoProfile", "-Command"])
        .arg(format!("irm {RAW_URL}/install.ps1 | iex"))
        // A version pinned earlier in the session must not decide what "update" installs.
        .env_remove("CGMONITOR_VERSION")
        // Inherited from PowerShell 7 it keeps Windows PowerShell from loading its modules.
        .env_remove("PSModulePath");
    command
}

pub fn update() -> Result<(), String> {
    let exe = env::current_exe().map_err(|error| error.to_string())?;
    let mut command = installer();
    command
        .env("CGMONITOR_INSTALL_DIR", install_dir(&exe)?)
        .env("CGMONITOR_CURRENT", env!("CARGO_PKG_VERSION"));
    #[cfg(windows)]
    let status = {
        // Ctrl+C still ends the installer; this process stays to put the program back.
        let _ = ctrlc::set_handler(|| {});
        with_old_aside(&exe, || command.status()).map_err(|error| error.to_string())?
    };
    #[cfg(unix)]
    let status = command.status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("the installer failed".to_string()),
        Err(error) => Err(format!("cannot run the installer: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder holding one program, removed on drop.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let root = env::temp_dir().join(format!("cgmonitor-{}-{test}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join(BINARY_NAME), "old").unwrap();
            Self(root)
        }

        fn exe(&self) -> PathBuf {
            self.0.join(BINARY_NAME)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn installs_where_the_running_binary_is() {
        let dir = Path::new("some").join("folder");
        assert_eq!(install_dir(&dir.join(BINARY_NAME)), Ok(dir.as_path()));
        assert!(install_dir(&dir.join("renamed")).is_err());
    }

    #[test]
    fn keeps_the_new_program() {
        let folder = Folder::new("new");
        let exe = folder.exe();
        with_old_aside(&exe, || {
            assert!(!exe.exists());
            fs::write(&exe, "new").unwrap();
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(old_copy(&exe)).unwrap(), "old");
    }

    #[test]
    fn puts_the_program_back_when_nothing_was_installed() {
        let folder = Folder::new("back");
        let exe = folder.exe();
        // A leftover of an earlier update does not get in the way.
        fs::write(old_copy(&exe), "older").unwrap();
        with_old_aside(&exe, || ()).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
        assert!(!old_copy(&exe).exists());
    }
}
