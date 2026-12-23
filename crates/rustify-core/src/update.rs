//! New versions of Rustify itself, from the releases of its own repository and nowhere else.
//! Nothing about the listener goes there, and nothing is replaced until the listener asks for it.

use crate::soloist_install::{download, Failure};
use std::path::{Path, PathBuf};
use std::{fs, io, time::Duration};

const LATEST: &str = "https://api.github.com/repos/r1pperI/rustify/releases/latest";
const FILES: &str = "https://github.com/r1pperI/rustify/releases/download/";
/// Where a listener gets the program by hand.
pub const PAGE: &str = "https://github.com/r1pperI/rustify/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    url: String,
    size: u64,
    sha256: String,
}

/// The new program is in place. The one before it runs on until the restart.
#[derive(Debug)]
pub struct Swapped {
    program: PathBuf,
}

/// Name of the file for this system. Only Windows replaces the program by itself.
fn file_name(version: &str) -> String {
    if cfg!(windows) {
        format!("Rustify-{version}-windows-x86_64.exe")
    } else {
        format!("Rustify-{version}-macos-arm64.dmg")
    }
}

/// The newest published version. `None` if it has no file for this system.
pub async fn latest() -> Result<Option<Release>, Failure> {
    let failed = |_: reqwest::Error| Failure::Download;
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent("Rustify")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(failed)?;
    let answer = client.get(LATEST).header("Accept", "application/vnd.github+json").send().await;
    let json = answer.and_then(|r| r.error_for_status()).map_err(failed)?.bytes().await.map_err(failed)?;
    parse(&json).ok_or(Failure::Download)
}

/// `None` if this is no answer about a release.
pub fn parse(json: &[u8]) -> Option<Option<Release>> {
    let json: serde_json::Value = serde_json::from_slice(json).ok()?;
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_owned();
    let name = file_name(&version);
    let file = json["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(&name));
    Some(file.and_then(|a| {
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(FILES))?.to_owned();
        let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?.to_ascii_lowercase();
        Some(Release { version, url, size: a["size"].as_u64()?, sha256 })
    }))
}

/// Gets the program of `release` and puts it in the place of the one that runs.
pub async fn install(release: &Release, progress: impl Fn(f32)) -> Result<Swapped, Failure> {
    if !cfg!(windows) {
        return Err(Failure::Unsupported);
    }
    install_at(std::env::current_exe().map_err(|_| Failure::Folder)?, release, progress).await
}

async fn install_at(program: PathBuf, release: &Release, progress: impl Fn(f32)) -> Result<Swapped, Failure> {
    let new = download(&release.url, progress).await?;
    if !whole(release, &new) {
        return Err(Failure::NotGenuine);
    }
    tokio::task::spawn_blocking(move || swap(&new, program)).await.map_err(|_| Failure::Folder)?.map_err(|_| Failure::Folder)
}

fn whole(release: &Release, file: &[u8]) -> bool {
    let sum = ring::digest::digest(&ring::digest::SHA256, file);
    let sum: String = sum.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    file.len() as u64 == release.size && sum == release.sha256
}

fn beside(program: &Path, end: &str) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_owned();
    name.push(end);
    program.with_file_name(name)
}

/// Windows lets a program that runs be renamed, but not overwritten.
fn swap(new: &[u8], program: PathBuf) -> io::Result<Swapped> {
    let (fresh, old) = (beside(&program, ".update"), beside(&program, ".previous"));
    let done = fs::write(&fresh, new).and_then(|()| fs::rename(&program, &old)).and_then(|()| {
        fs::rename(&fresh, &program).inspect_err(|_| {
            let _ = fs::rename(&old, &program);
        })
    });
    if done.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    done.map(|()| Swapped { program })
}

impl Swapped {
    /// Starts the new program, which waits until this one has closed. If it doesn't start, the
    /// one before it gets its place back.
    pub fn start(self) -> io::Result<()> {
        std::process::Command::new(&self.program).arg("--replace-instance").spawn().map(drop).inspect_err(|_| {
            // Over the new one, which doesn't run.
            let _ = fs::rename(beside(&self.program, ".previous"), &self.program);
        })
    }
}

/// Removes the program before the last update, unless it still runs.
pub fn clean_up() {
    if let Ok(program) = std::env::current_exe() {
        let _ = fs::remove_file(beside(&program, ".previous"));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn answer(url: &str, name: &str) -> Vec<u8> {
        format!(r#"{{"tag_name":"v0.3.0","assets":[{{"name":"SHA256SUMS.txt"}},{{"name":"{name}","size":3,"digest":"sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD","browser_download_url":"{url}"}}]}}"#).into_bytes()
    }

    #[test]
    fn only_files_of_this_repository_are_offered() {
        let name = file_name("0.3.0");
        let release = parse(&answer(&format!("{FILES}v0.3.0/{name}"), &name)).unwrap().unwrap();
        assert_eq!(release.version, "0.3.0");
        assert_eq!(parse(&answer(&format!("https://github.com/Davidonchik/rustify/releases/download/v0.3.0/{name}"), &name)), Some(None));
        assert_eq!(parse(&answer(&format!("{FILES}v0.3.0/other"), "other")), Some(None), "no file for this system");
        assert_eq!(parse(br#"{"message":"rate limit"}"#), None);

        assert!(whole(&release, b"abc"));
        assert!(!whole(&release, b"abd"), "another checksum");
        assert!(!whole(&release, b"abcd"), "another size");
    }

    #[tokio::test]
    #[ignore = "downloads the published program"]
    async fn the_published_version_arrives_whole() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("Rustify.exe");
        fs::write(&program, "old").unwrap();
        let release = latest().await.unwrap().expect("a file for Windows");
        let seen = std::cell::Cell::new(0.);
        install_at(program.clone(), &release, |p| seen.set(p)).await.unwrap();
        assert_eq!(seen.get(), 1.);
        assert!(whole(&release, &fs::read(&program).unwrap()));
        println!("{} has {} bytes", release.version, release.size);
    }

    #[test]
    fn the_new_program_takes_the_place_and_goes_if_it_does_not_start() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("Rustify.exe");
        fs::write(&program, "old").unwrap();
        let swapped = swap(b"no program", program.clone()).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"no program");
        assert_eq!(fs::read(beside(&program, ".previous")).unwrap(), b"old");
        assert!(swapped.start().is_err());
        assert_eq!(fs::read(&program).unwrap(), b"old");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nothing is left over");

        assert!(swap(b"new", dir.path().join("missing").join("Rustify.exe")).is_err());
        // A program that runs is replaced as well.
        let running = dir.path().join("ping.exe");
        fs::copy(r"C:\Windows\System32\PING.EXE", &running).unwrap();
        let mut child = std::process::Command::new(&running).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let swapped = swap(b"new", running.clone());
        let _ = child.kill();
        let _ = child.wait();
        assert!(swapped.is_ok());
        assert_eq!(fs::read(&running).unwrap(), b"new");
    }
}
