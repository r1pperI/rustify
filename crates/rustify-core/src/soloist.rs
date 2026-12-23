//! What Rustify keeps for Spotify Soloist: the listener's API key and the folders Soloist uses.
//!
//! The key is encrypted with Windows DPAPI for the current user. It is handed to Soloist over
//! standard input only, and must never reach a command line, a log or an error message.

use crate::error::SpotifyError;
use crate::user_data;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Where the listener creates the key, and where Soloist itself comes from.
pub const KEY_PAGE: &str = "https://developer.spotify.com/dashboard/soloist";
pub const DOWNLOAD_PAGE: &str =
    "https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates";

pub const PROGRAM: &str = if cfg!(windows) { "soloist.exe" } else { "soloist" };

/// The key, wiped from memory when dropped and hidden from debug output.
pub struct ApiKey(String);

impl ApiKey {
    /// Accepts what Soloist does: 1 to 4096 printable ASCII characters without spaces.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let fits = (1..=4096).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_graphic());
        fits.then(|| Self(text.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(<hidden>)")
    }
}

impl Drop for ApiKey {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

/// Overwrites a string that held a secret, such as the text of an input field.
pub fn wipe(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    for b in &mut bytes {
        // SAFETY: `b` is a valid reference. Volatile, so that the write is not optimized away.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

pub fn key_path() -> PathBuf {
    user_data::data_dir().join("soloist.key")
}

pub fn has_key() -> bool {
    key_path().is_file()
}

pub fn save_key(key: &ApiKey) -> Result<(), SpotifyError> {
    save_key_to(&key_path(), key)
}

pub fn load_key() -> Result<ApiKey, SpotifyError> {
    load_key_from(&key_path())
}

pub fn remove_key() -> io::Result<()> {
    match fs::remove_file(key_path()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(windows)]
fn save_key_to(path: &Path, key: &ApiKey) -> Result<(), SpotifyError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("key.tmp");
    fs::write(&tmp, &*crate::login::dpapi::protect(key.0.as_bytes())?)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(windows)]
fn load_key_from(path: &Path) -> Result<ApiKey, SpotifyError> {
    let plain = crate::login::dpapi::unprotect(&fs::read(path)?)?;
    let key = std::str::from_utf8(&plain).ok().and_then(ApiKey::new);
    Ok(key.ok_or(io::Error::from(io::ErrorKind::InvalidData))?)
}

#[cfg(not(windows))]
fn save_key_to(_: &Path, _: &ApiKey) -> Result<(), SpotifyError> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

#[cfg(not(windows))]
fn load_key_from(_: &Path) -> Result<ApiKey, SpotifyError> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

/// Whether this is the file `soloist.exe`. Any other program must not be started, and above all
/// not be given the key.
pub fn is_program(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(PROGRAM)) && path.is_file()
}

/// Soloist where the listener unpacked it: the chosen file, or one next to Rustify.
pub fn find_program(chosen: &str) -> Option<PathBuf> {
    let path = PathBuf::from(chosen);
    if is_program(&path) {
        return Some(path);
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join(PROGRAM), dir.join("soloist").join(PROGRAM)].into_iter().find(|p| p.is_file())
}

/// The folder for Soloist's own data. It is next to `soloist.exe`, so that its cache stays on the
/// drive the listener chose, or with Rustify's data when nothing can be written there.
pub fn data_dir(program: &Path) -> io::Result<PathBuf> {
    let near = program.parent().map(|dir| dir.join("rustify-data"));
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for dir in near.into_iter().chain([user_data::data_dir().join("soloist")]) {
        match private_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(not(windows))]
fn private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

/// Creates the folder if needed and leaves access to the current user and the system only:
/// Soloist keeps its copy of the key and the pairing in there.
#[cfg(windows)]
fn private_dir(dir: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{
        GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
        PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    fs::create_dir_all(dir)?;
    let check = |ok: i32| if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) };
    // SAFETY: every pointer is to a live value of the size the call is told, and what the system
    // allocated is freed once.
    unsafe {
        let mut token: HANDLE = null_mut();
        check(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token))?;
        // Aligned for TOKEN_USER, with room for the longest SID after it.
        let mut buffer = [0u64; 32];
        let mut len = 0;
        let read = check(GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, &mut len));
        CloseHandle(token);
        read?;
        let mut sid = null_mut();
        check(ConvertSidToStringSidW((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut sid))?;
        let user = String::from_utf16_lossy(std::slice::from_raw_parts(sid, (0..).take_while(|i| *sid.add(*i) != 0).count()));
        LocalFree(sid.cast());

        let rule: Vec<u16> = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{user})\0").encode_utf16().collect();
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(rule.as_ptr(), SDDL_REVISION_1, &mut descriptor, null_mut()))?;
        let (mut present, mut defaulted) = (0, 0);
        let mut acl: *mut ACL = null_mut();
        let found = check(GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted));
        let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let set = found.and_then(|()| {
            match SetNamedSecurityInfoW(
                path.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                null_mut(), null_mut(), acl, null(),
            ) {
                0 => Ok(()),
                code => Err(io::Error::from_raw_os_error(code as i32)),
            }
        });
        LocalFree(descriptor);
        set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_soloist_accepts_get_through() {
        assert_eq!(ApiKey::new("  abc-123_=  \r\n").unwrap().expose(), "abc-123_=");
        for bad in ["", "   ", "two words", "line\nbreak", "ключ", &"x".repeat(4097)] {
            assert!(ApiKey::new(bad).is_none(), "{bad:?}");
        }
        assert_eq!(format!("{:?}", ApiKey::new("secret")), "Some(ApiKey(<hidden>))");
    }

    #[test]
    fn only_soloist_itself_is_started() {
        let dir = tempfile::tempdir().unwrap();
        let (right, wrong) = (dir.path().join(PROGRAM.to_uppercase()), dir.path().join("Rustify-0.2.0.exe"));
        for file in [&right, &wrong] {
            fs::write(file, "x").unwrap();
        }
        assert_eq!(find_program(right.to_str().unwrap()), Some(right));
        for path in [wrong, dir.path().join("gone").join(PROGRAM), dir.path().to_path_buf()] {
            assert!(!is_program(&path), "{path:?}");
            assert_ne!(find_program(path.to_str().unwrap()), Some(path));
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_key_is_encrypted_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rustify").join("soloist.key");
        assert!(load_key_from(&path).is_err());
        save_key_to(&path, &ApiKey::new("fake-soloist-key").unwrap()).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.windows(4).any(|w| w == b"fake"));
        assert_eq!(load_key_from(&path).unwrap().expose(), "fake-soloist-key");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        fs::write(&path, b"damaged").unwrap();
        assert!(load_key_from(&path).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn soloist_data_is_private_and_next_to_the_program() {
        let dir = tempfile::tempdir().unwrap();
        let data = data_dir(&dir.path().join(PROGRAM)).unwrap();
        assert_eq!(data, dir.path().join("rustify-data"));
        fs::write(data.join("file"), "x").unwrap();
        for path in [data.clone(), data.join("file")] {
            let out = std::process::Command::new("icacls").arg(&path).output().unwrap();
            let rules = String::from_utf8_lossy(&out.stdout).matches(":(").count();
            assert_eq!(rules, 2, "{}", String::from_utf8_lossy(&out.stdout));
        }
        // Again, as on every start.
        assert_eq!(data_dir(&dir.path().join(PROGRAM)).unwrap(), data);
    }
}
