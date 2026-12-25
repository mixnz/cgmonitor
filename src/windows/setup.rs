//! Offers to install the PawnIO driver with its official installer.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::Command;
use std::{fs, ptr};

use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::System::Com::Urlmon::URLDownloadToFileW;

use super::temp::{current_access, program_files};
use super::wide;
use crate::cpu_temp::{Access, is_yes};

const INSTALLER_URL: &str =
    "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
/// SHA-256 of that exact installer.
const INSTALLER_SHA256: &str = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";

/// Asks once per start, and only when a person can answer.
pub fn offer_driver() {
    if current_access() != Access::NeedsDriver
        || !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
    {
        return;
    }
    print!("Install PawnIO driver for CPU temperature? [y/N] ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().lock().read_line(&mut answer).is_err() || !is_yes(&answer) {
        return;
    }
    if let Err(error) = install() {
        eprintln!("PawnIO was not installed: {error}");
    }
}

fn install() -> Result<(), String> {
    // Only administrators can write below "Program Files", so nothing can swap the
    // installer, or plant a DLL next to it, between the check and the launch.
    let folder = program_files()
        .ok_or("cannot find Program Files")?
        .join("cgmonitor-setup");
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let result = download_and_run(&folder.join("PawnIO_setup.exe"));
    let _ = fs::remove_dir_all(&folder);
    result
}

fn download_and_run(installer: &Path) -> Result<(), String> {
    println!("Downloading PawnIO 2.2.0 ...");
    download(installer)?;
    println!("Follow the PawnIO installer window.");
    Command::new(installer)
        .status()
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Downloads the installer and rejects anything but the expected file.
fn download(target: &Path) -> Result<(), String> {
    let url = wide(INSTALLER_URL);
    let file = wide(target.to_str().ok_or("unsupported path")?);
    // SAFETY: both strings are NUL-terminated; no callback object is passed.
    let result = unsafe {
        URLDownloadToFileW(
            ptr::null_mut(),
            url.as_ptr(),
            file.as_ptr(),
            0,
            ptr::null_mut(),
        )
    };
    if result != 0 {
        return Err(format!("download failed (0x{result:08x})"));
    }
    let data = fs::read(target).map_err(|error| error.to_string())?;
    if sha256_hex(&data).as_deref() != Some(INSTALLER_SHA256) {
        return Err("checksum mismatch".to_string());
    }
    Ok(())
}

fn sha256_hex(data: &[u8]) -> Option<String> {
    let mut hash = [0u8; 32];
    let length = u32::try_from(data.len()).ok()?;
    // SAFETY: the buffers are valid for the lengths passed; SHA-256 takes no secret.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            data.as_ptr(),
            length,
            hash.as_mut_ptr(),
            32,
        )
    };
    (status == 0).then(|| hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_with_sha256() {
        assert_eq!(
            sha256_hex(b"abc").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }

    /// Needs the network; CI runs it with `--ignored`.
    #[test]
    #[ignore]
    fn downloads_the_pinned_installer() {
        let target = std::env::temp_dir().join(format!("pawnio-{}.exe", std::process::id()));
        let result = download(&target);
        let _ = fs::remove_file(&target);
        assert_eq!(result, Ok(()));
    }
}
