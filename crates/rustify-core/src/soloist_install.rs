//! Fetches Spotify Soloist from Spotify's own server when the listener asks for it, or when the
//! installed build is about to expire. Rustify itself never contains or passes on Soloist, and only
//! a program with Spotify's valid signature gets to its place.

use crate::soloist::{self, PROGRAM};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::{fs, time::Duration};

/// Spotify's build for this system. A Mac with an Intel processor has none.
const ARCHIVE: Option<&str> = if cfg!(all(windows, target_arch = "x86_64")) {
    Some("https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip")
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("https://soloist-builds.spotifycdn.com/soloist_release_osx_arm64.tar.gz")
} else {
    None
};
/// The archives have 11 MB and the programs in them up to 25 MB.
const MOST: usize = 256 << 20;
/// Texts in the archive that belong to the program.
const TEXTS: [&str; 2] = ["CHANGELOG.md", "THIRD_PARTY_LICENSES.txt"];
const OLD: &str = if cfg!(windows) { "soloist-old.exe" } else { "soloist-old" };
const FRESH: &str = if cfg!(windows) { "soloist-new.exe" } else { "soloist-new" };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The archive didn't arrive in full.
    Download,
    /// It is not what Spotify published.
    NotGenuine,
    /// The folder can't be written to.
    Folder,
    /// There is no build for this computer.
    Unsupported,
}

/// Puts the newest Soloist in the place of `installed`, or in Rustify's own folder if there is none,
/// and returns where it is. A Soloist that runs goes on until it is restarted.
pub async fn install(installed: Option<PathBuf>, progress: impl Fn(f32)) -> Result<PathBuf, Failure> {
    let archive = download(ARCHIVE.ok_or(Failure::Unsupported)?, progress).await?;
    let program = installed.unwrap_or_else(soloist::own_program);
    tokio::task::spawn_blocking(move || unpack(&archive, &program, signed_by_spotify).map(|()| program))
        .await
        .map_err(|_| Failure::Folder)?
}

pub(crate) async fn download(url: &str, progress: impl Fn(f32)) -> Result<Vec<u8>, Failure> {
    let failed = |_: reqwest::Error| Failure::Download;
    let client = reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(failed)?;
    let mut answer = client.get(url).send().await.and_then(|r| r.error_for_status()).map_err(failed)?;
    let total = answer.content_length();
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(failed)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MOST {
            return Err(Failure::Download);
        }
        if let Some(total) = total.filter(|t| *t > 0) {
            progress(bytes.len() as f32 / total as f32);
        }
    }
    Ok(bytes)
}

fn unpack(archive: &[u8], program: &Path, genuine: impl Fn(&Path) -> bool) -> Result<(), Failure> {
    let folder = |_: io::Error| Failure::Folder;
    let new = file_in(archive, PROGRAM).ok_or(Failure::NotGenuine)?;
    let dir = program.parent().ok_or(Failure::Folder)?;
    fs::create_dir_all(dir).map_err(folder)?;
    let fresh = dir.join(FRESH);
    let done = fs::write(&fresh, new).and_then(|()| allow_to_run(&fresh)).map_err(folder).and_then(|()| {
        if !genuine(&fresh) {
            return Err(Failure::NotGenuine);
        }
        replace(&fresh, program).map_err(folder)
    });
    if done.is_err() {
        let _ = fs::remove_file(&fresh);
        return done;
    }
    for name in TEXTS {
        if let Some(text) = file_in(archive, name) {
            let _ = fs::write(dir.join(name), text);
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn allow_to_run(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn allow_to_run(program: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(program, fs::Permissions::from_mode(0o755))
}

/// Windows lets a program that runs be renamed, but not overwritten.
fn replace(fresh: &Path, program: &Path) -> io::Result<()> {
    if !program.exists() {
        return fs::rename(fresh, program);
    }
    let old = program.with_file_name(OLD);
    fs::rename(program, &old)?;
    fs::rename(fresh, program).inspect_err(|_| {
        let _ = fs::rename(&old, program);
    })
}

/// Removes the build before the last update, unless it still runs.
pub fn clean_up(program: &Path) {
    let _ = fs::remove_file(program.with_file_name(OLD));
}

/// Unpacks the file `name` from the kind of archive this system gets.
fn file_in(archive: &[u8], name: &str) -> Option<Vec<u8>> {
    #[cfg(windows)]
    return file_in_zip(archive, name);
    #[cfg(not(windows))]
    file_in_tar_gz(archive, name)
}

/// Unpacks the file `name` from a compressed tar archive.
#[cfg(any(test, not(windows)))]
fn file_in_tar_gz(archive: &[u8], name: &str) -> Option<Vec<u8>> {
    const BLOCK: usize = 512;
    let mut tar = Vec::new();
    // Reads to the end, where the checksum is.
    flate2::read::GzDecoder::new(archive).take(MOST as u64 + 1).read_to_end(&mut tar).ok()?;
    if tar.len() > MOST {
        return None;
    }
    let text = |field: &[u8]| String::from_utf8_lossy(field.split(|b| *b == 0).next().unwrap_or_default()).trim().to_owned();
    let mut at = 0;
    loop {
        let head = tar.get(at..at + BLOCK)?;
        // Two empty blocks end the archive.
        if head[0] == 0 {
            return None;
        }
        let size = usize::from_str_radix(&text(&head[124..136]), 8).ok().filter(|s| *s <= MOST)?;
        let data = tar.get(at + BLOCK..at + BLOCK + size)?;
        let is_file = matches!(head[156], 0 | b'0');
        if is_file && text(&head[..100]).rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(data.to_vec());
        }
        at += BLOCK + size.next_multiple_of(BLOCK);
    }
}

/// Unpacks the file `name` from a zip archive.
#[cfg(windows)]
fn file_in_zip(zip: &[u8], name: &str) -> Option<Vec<u8>> {
    let bytes = |at: usize, n: usize| zip.get(at..at.checked_add(n)?);
    let u16_at = |at: usize| Some(u16::from_le_bytes(bytes(at, 2)?.try_into().ok()?) as usize);
    let u32_at = |at: usize| Some(u32::from_le_bytes(bytes(at, 4)?.try_into().ok()?) as usize);
    // The end record is at the very end, before a comment of up to 64 KB.
    let last = zip.len().checked_sub(22)?;
    let end = (last.saturating_sub(0xffff)..=last).rev().find(|at| bytes(*at, 4) == Some(b"PK\x05\x06"))?;
    let mut at = u32_at(end + 16)?;
    for _ in 0..u16_at(end + 10)? {
        if bytes(at, 4)? != b"PK\x01\x02" {
            return None;
        }
        let (method, crc, packed, size) = (u16_at(at + 10)?, u32_at(at + 16)?, u32_at(at + 20)?, u32_at(at + 24)?);
        let (name_len, more) = (u16_at(at + 28)?, u16_at(at + 30)? + u16_at(at + 32)?);
        let path = bytes(at + 46, name_len)?;
        if path.rsplit(|b| *b == b'/').next()?.eq_ignore_ascii_case(name.as_bytes()) {
            if size > MOST {
                return None;
            }
            let local = u32_at(at + 42)?;
            let data = bytes(local + 30 + u16_at(local + 26)? + u16_at(local + 28)?, packed)?;
            let mut out = Vec::with_capacity(size);
            match method {
                0 => out.extend_from_slice(data),
                8 => {
                    flate2::read::DeflateDecoder::new(data).take(size as u64 + 1).read_to_end(&mut out).ok()?;
                }
                _ => return None,
            }
            let mut sum = flate2::Crc::new();
            sum.update(&out);
            return (out.len() == size && sum.sum() as usize == crc).then_some(out);
        }
        at += 46 + name_len + more;
    }
    None
}

#[cfg(not(any(windows, target_os = "macos")))]
fn signed_by_spotify(_: &Path) -> bool {
    false
}

/// Whether the file is whole and Apple vouches that Spotify signed it as Soloist.
#[cfg(target_os = "macos")]
fn signed_by_spotify(path: &Path) -> bool {
    use std::process::{Command, Stdio};
    // The two fields are what Apple puts into certificates for programs outside its store, and
    // 2FNC3A47ZF is the team Apple knows Spotify as.
    const SPOTIFY: &str = "=anchor apple generic \
        and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
        and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
        and certificate leaf[subject.OU] = \"2FNC3A47ZF\" \
        and identifier \"com.spotify.soloist\"";
    Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "-R", SPOTIFY]).arg(path)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().is_ok_and(|s| s.success())
}

/// Whether Windows trusts the signature of this program and it is Spotify's.
#[cfg(windows)]
fn signed_by_spotify(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_ATTR_TYPE};
    use windows_sys::Win32::Security::WinTrust::*;

    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: path.as_ptr(),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // No window, so nothing is ever asked.
    let nobody = -1isize as *mut core::ffi::c_void;
    // SAFETY: the structures outlive the calls, what the system returns is only read before the
    // state is closed, and every pointer is checked before it is followed.
    unsafe {
        let trusted = WinVerifyTrust(nobody, &mut action, (&raw mut data).cast()) == 0;
        let organization = || {
            let state = WTHelperProvDataFromStateData(data.hWVTStateData);
            if state.is_null() {
                return None;
            }
            let signer = WTHelperGetProvSignerFromChain(state, 0, 0, 0);
            if signer.is_null() {
                return None;
            }
            let cert = WTHelperGetProvCertFromChain(signer, 0);
            if cert.is_null() || (*cert).pCert.is_null() {
                return None;
            }
            let mut name = [0u16; 128];
            let len = CertGetNameStringW((*cert).pCert, CERT_NAME_ATTR_TYPE, 0, c"2.5.4.10".as_ptr().cast(), name.as_mut_ptr(), name.len() as u32);
            Some(String::from_utf16_lossy(&name[..(len as usize).saturating_sub(1)]))
        };
        let spotify = trusted && organization().as_deref() == Some("Spotify AB");
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(nobody, &mut action, (&raw mut data).cast());
        spotify
    }
}

#[cfg(all(test, any(windows, target_os = "macos")))]
mod tests {
    use super::*;
    use std::io::Write;

    /// An archive of the kind this system gets.
    fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        #[cfg(windows)]
        return zip(files);
        #[cfg(not(windows))]
        tar_gz(files)
    }

    fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        for (name, data) in files {
            let mut head = [0; 512];
            head[..name.len()].copy_from_slice(name.as_bytes());
            head[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
            head[156] = if name.ends_with('/') { b'5' } else { b'0' };
            e.write_all(&head).unwrap();
            e.write_all(data).unwrap();
            e.write_all(&vec![0; data.len().next_multiple_of(512) - data.len()]).unwrap();
        }
        e.write_all(&[0; 1024]).unwrap();
        e.finish().unwrap()
    }

    /// A zip archive with these files, every other one stored as it is.
    #[cfg(windows)]
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (i, (name, data)) in files.iter().enumerate() {
            let (method, packed) = if i % 2 == 0 {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
                e.write_all(data).unwrap();
                (8u16, e.finish().unwrap())
            } else {
                (0, data.to_vec())
            };
            let mut crc = flate2::Crc::new();
            crc.update(data);
            let mut meta = vec![20, 0, 0, 0];
            meta.extend(method.to_le_bytes());
            meta.extend([0; 4]);
            for n in [crc.sum(), packed.len() as u32, data.len() as u32, name.len() as u32] {
                meta.extend(n.to_le_bytes());
            }
            list.extend(b"PK\x01\x02\x14\x00");
            list.extend(&meta);
            list.extend([0; 10]);
            list.extend((out.len() as u32).to_le_bytes());
            list.extend(name.as_bytes());
            out.extend(b"PK\x03\x04");
            out.extend(&meta);
            out.extend(name.as_bytes());
            out.extend(&packed);
        }
        let at = out.len() as u32;
        out.extend(&list);
        out.extend(b"PK\x05\x06\0\0\0\0\0\0");
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((list.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    type Kind = (fn(&[(&str, &[u8])]) -> Vec<u8>, fn(&[u8], &str) -> Option<Vec<u8>>);

    #[test]
    fn files_come_out_of_an_archive_whole_or_not_at_all() {
        let kinds: &[Kind] = &[
            #[cfg(windows)]
            (zip, file_in_zip),
            (tar_gz, file_in_tar_gz),
        ];
        let long = b"soloist ".repeat(300);
        let path = format!("release/{PROGRAM}");
        for (pack, file_in) in kinds {
            let good = pack(&[("CHANGELOG.md", b"news"), ("THIRD_PARTY_LICENSES.txt", b"terms"), ("release/", b""), (&path, &long)]);
            assert_eq!(file_in(&good, PROGRAM).unwrap(), long);
            assert_eq!(file_in(&good, TEXTS[0]).unwrap(), b"news");
            assert_eq!(file_in(&good, TEXTS[1]).unwrap(), b"terms");
            assert_eq!(file_in(&good, "other"), None);
            assert_eq!(file_in(&good, "release"), None, "a folder");
            for cut in 0..good.len() {
                let _ = file_in(&good[cut..], PROGRAM);
                assert_eq!(file_in(&good[..cut], PROGRAM), None, "{cut}");
            }
            for at in 0..good.len() {
                let mut bad = good.clone();
                bad[at] ^= 0x55;
                assert!(file_in(&bad, PROGRAM).is_none_or(|f| f == long), "{at}");
            }
        }
    }

    #[test]
    fn only_a_genuine_program_takes_the_place_of_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("deep").join(PROGRAM);
        let names = || {
            let mut n: Vec<_> = fs::read_dir(program.parent().unwrap()).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            n.sort();
            n
        };
        unpack(&pack(&[(PROGRAM, b"one")]), &program, |_| true).unwrap();
        assert_eq!((fs::read(&program).unwrap(), names()), (b"one".to_vec(), vec![PROGRAM.to_string()]));
        // Neither a program without a signature nor one of somebody else gets in.
        assert_eq!(unpack(&pack(&[(PROGRAM, b"two")]), &program, signed_by_spotify), Err(Failure::NotGenuine));
        assert_eq!(unpack(b"not an archive", &program, |_| true), Err(Failure::NotGenuine));
        assert_eq!((fs::read(&program).unwrap(), names()), (b"one".to_vec(), vec![PROGRAM.to_string()]));
        for text in [&b"two"[..], b"three"] {
            unpack(&pack(&[(PROGRAM, text), (TEXTS[0], b"news")]), &program, |_| true).unwrap();
            assert_eq!(fs::read(&program).unwrap(), text);
        }
        let mut all = [TEXTS[0], OLD, PROGRAM];
        all.sort();
        assert_eq!(names(), all);
        clean_up(&program);
        assert_eq!(names(), [TEXTS[0], PROGRAM]);
        assert!(!signed_by_spotify(&std::env::current_exe().unwrap()));
        #[cfg(windows)]
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("ntdll.dll");
        #[cfg(not(windows))]
        let system = PathBuf::from("/bin/ls");
        assert!(system.is_file() && !signed_by_spotify(&system), "trusted, but not Spotify's");
    }

    #[tokio::test]
    #[ignore = "downloads Soloist from Spotify and starts it to see its version"]
    async fn live_install() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join(PROGRAM);
        let most = std::cell::Cell::new(0f32);
        assert_eq!(install(Some(program.clone()), |p| most.set(p)).await, Ok(program.clone()));
        assert!((most.get() - 1.).abs() < 0.001);
        // Again, while the first one runs.
        let mut runs = std::process::Command::new(&program).arg("setup-api-key").arg("--data-dir").arg(dir.path().join("data"))
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        assert_eq!(install(Some(program.clone()), |_| ()).await, Ok(program.clone()));
        let running = runs.try_wait().unwrap().is_none();
        let _ = runs.kill();
        let _ = runs.wait();
        assert!(running, "it did not run long enough to tell");
        clean_up(&program);
        assert!(!program.with_file_name(OLD).exists());
        let out = std::process::Command::new(&program).arg("--version").output().unwrap();
        assert!(out.status.success());
        // One changed byte, and it is not Spotify's any more.
        let mut bytes = fs::read(&program).unwrap();
        bytes[100_000] ^= 1;
        let bad = dir.path().join("bad.exe");
        fs::write(&bad, bytes).unwrap();
        assert!(signed_by_spotify(&program) && !signed_by_spotify(&bad));
    }
}
