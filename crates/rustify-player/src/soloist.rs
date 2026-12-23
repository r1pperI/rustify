//! Runs the official Spotify Soloist next to Rustify and talks to its local WebSocket API.
//!
//! Soloist fetches, decrypts and plays Spotify's audio. Rustify only says what to play and
//! follows along. Everything here happens on one thread of its own: [`Soloist`] sends it
//! commands and takes its events.

use rustify_core::catalog::{AlbumRef, ArtistRef, ImageSet, ImageSource, Track};
use rustify_core::soloist::{self, ApiKey};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio_tungstenite::tungstenite::Message;

/// The name of the device in Spotify's apps.
pub const DEVICE_NAME: &str = "Rustify";

/// Soloist's exit code once its build is 90 days old.
const EXPIRED: i32 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SoloistStatus {
    /// Not told to run.
    #[default]
    Off,
    NoProgram,
    NoKey,
    Starting,
    /// Waits for the listener to choose the device in a Spotify app, once.
    Pairing,
    Ready,
    /// This build of Soloist no longer runs, a newer one has to be downloaded.
    Expired,
    /// It did not start, or stopped again and again.
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoloistInfo {
    pub status: SoloistStatus,
    /// Of this build of Soloist, as it reports them.
    pub days_left: Option<u32>,
    pub version: String,
    /// The id of its device in Spotify Connect.
    pub device_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Config {
    pub program: Option<PathBuf>,
    /// The id of a WASAPI endpoint or of a Core Audio device. `None` is the default output.
    pub output: Option<String>,
    pub volume: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Idle,
    Playing,
    Paused,
    Buffering,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Position {
    pub ms: u64,
    pub speed: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Playback {
    pub status: Status,
    pub track: Option<Track>,
    pub context: String,
    pub context_name: String,
    pub position: Position,
    pub active: bool,
    pub quality: String,
    pub shuffle: bool,
    pub repeat: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Queued {
    /// Put there by someone, as opposed to what the context or autoplay continue with.
    pub by_hand: bool,
    pub track: Track,
}

#[derive(Clone, Debug)]
pub(crate) enum Event {
    /// The connection is new, whatever was known before is void.
    Connected,
    Gone,
    Playback(Box<Playback>),
    Position(Position),
    Volume(u8),
    Queue(Vec<Queued>),
    /// Soloist took this command.
    Done(String),
    Error(String),
}

enum Order {
    /// `true` also restarts it when nothing in the configuration changed.
    Configure(Config, bool),
    Send(Value),
}

pub(crate) struct Soloist {
    orders: UnboundedSender<Order>,
    events: Receiver<Event>,
    info: Arc<Mutex<SoloistInfo>>,
}

impl Soloist {
    pub fn spawn() -> Self {
        Self::with(SoloistStatus::Off, |service| async move { service.run().await })
    }

    /// Connects to a server that is already there, for tests.
    #[cfg(test)]
    pub fn attached(port: u16) -> Self {
        Self::with(SoloistStatus::Starting, move |mut service| async move {
            service.talk(port, None).await;
        })
    }

    fn with<F: std::future::Future<Output = ()>>(status: SoloistStatus, run: impl FnOnce(Service) -> F + Send + 'static) -> Self {
        let (orders, inbox) = unbounded_channel();
        let (outbox, events) = mpsc::channel();
        let info = Arc::new(Mutex::new(SoloistInfo { status, ..Default::default() }));
        let service = Service { inbox, outbox, info: info.clone(), config: None };
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                rt.block_on(run(service));
            }
        });
        Self { orders, events, info }
    }

    pub fn configure(&self, config: Config, restart: bool) {
        if config.program.is_some() {
            // Until the service gets to it, so that a song asked for now waits.
            self.info.lock().unwrap_or_else(|e| e.into_inner()).status = SoloistStatus::Starting;
        }
        let _ = self.orders.send(Order::Configure(config, restart));
    }

    pub fn event(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    pub fn info(&self) -> SoloistInfo {
        self.info.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn send(&self, command: &str, mut fields: Value) {
        fields["type"] = "command".into();
        fields["command"] = command.into();
        let _ = self.orders.send(Order::Send(fields));
    }
    pub fn play(&self, uri: &str) {
        self.send("play", json!({ "uri": uri }));
    }
    pub fn resume(&self) {
        self.send("play", json!({}));
    }
    pub fn pause(&self) {
        self.send("pause", json!({}));
    }
    /// Asks for the state once more.
    pub fn ask(&self) {
        self.send("get_state", json!({}));
    }
    pub fn activate(&self) {
        self.send("activate", json!({}));
    }
    pub fn skip_next(&self) {
        self.send("skip_next", json!({}));
    }
    pub fn skip_previous(&self) {
        self.send("skip_prev", json!({}));
    }
    pub fn seek(&self, ms: u64) {
        self.send("seek", json!({ "position_ms": ms }));
    }
    pub fn volume(&self, percent: u8) {
        self.send("set_volume", json!({ "volume": percent }));
    }
    pub fn queue(&self, uri: &str) {
        self.send("add_to_queue", json!({ "uri": uri }));
    }
    pub fn shuffle(&self, on: bool) {
        self.send("set_shuffle", json!({ "enabled": on }));
    }
    pub fn repeat_context(&self, on: bool) {
        self.send("set_repeat_context", json!({ "enabled": on }));
    }
    pub fn repeat_track(&self, on: bool) {
        self.send("set_repeat_track", json!({ "enabled": on }));
    }
}

/// Why a conversation with Soloist ended.
enum End {
    /// The engine is gone.
    Quit,
    Reconfigured,
    Exited(Option<i32>),
    Lost,
}

struct Service {
    inbox: UnboundedReceiver<Order>,
    outbox: Sender<Event>,
    info: Arc<Mutex<SoloistInfo>>,
    config: Option<Config>,
}

impl Service {
    fn set(&self, change: impl FnOnce(&mut SoloistInfo)) {
        change(&mut self.info.lock().unwrap_or_else(|e| e.into_inner()));
    }

    fn status(&self, status: SoloistStatus) {
        self.set(|i| i.status = status);
    }

    async fn run(mut self) {
        let mut failures: Vec<Instant> = Vec::new();
        loop {
            let started = Instant::now();
            let end = match self.launch() {
                Ok(mut running) => {
                    let end = self.supervise(&mut running).await;
                    drop(running);
                    let _ = self.outbox.send(Event::Gone);
                    end
                }
                Err(status) => {
                    self.status(status);
                    End::Reconfigured
                }
            };
            let wait = match end {
                End::Quit => return,
                End::Reconfigured => !matches!(self.info.lock().unwrap_or_else(|e| e.into_inner()).status,
                    SoloistStatus::Starting | SoloistStatus::Pairing | SoloistStatus::Ready),
                End::Exited(Some(EXPIRED)) => {
                    self.status(SoloistStatus::Expired);
                    true
                }
                End::Exited(_) | End::Lost => {
                    failures.retain(|at| at.elapsed() < Duration::from_secs(120));
                    failures.push(started);
                    let give_up = failures.len() > 3;
                    self.status(if give_up { SoloistStatus::Failed } else { SoloistStatus::Starting });
                    if !give_up {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                    give_up
                }
            };
            // Nothing to do until the listener changes something.
            while wait {
                match self.inbox.recv().await {
                    None => return,
                    Some(Order::Configure(config, restart)) => {
                        if self.reconfigure(config, restart) {
                            failures.clear();
                            break;
                        }
                    }
                    Some(Order::Send(_)) => {}
                }
            }
        }
    }

    /// `true` when Soloist has to be started anew for it.
    fn reconfigure(&mut self, config: Config, restart: bool) -> bool {
        let same = self.config.as_ref().is_some_and(|old| old.program == config.program && old.output == config.output);
        self.config = Some(config);
        restart || !same
    }

    fn launch(&mut self) -> Result<Running, SoloistStatus> {
        let Some(config) = &self.config else { return Err(SoloistStatus::Off) };
        let Some(program) = &config.program else { return Err(SoloistStatus::NoProgram) };
        if !soloist::has_key() {
            // The listener removed it, so Soloist's copy goes too.
            if let Ok(data) = soloist::data_dir(program) {
                let _ = std::fs::remove_file(data.join("credentials").join("api_key"));
            }
            return Err(SoloistStatus::NoKey);
        }
        self.set(|i| *i = SoloistInfo { status: SoloistStatus::Starting, ..Default::default() });
        let key = soloist::load_key().map_err(|_| SoloistStatus::NoKey)?;
        Running::start(program, config, &key, self.info.clone()).map_err(|_| SoloistStatus::Failed)
    }

    async fn supervise(&mut self, running: &mut Running) -> End {
        let started = Instant::now();
        let port = loop {
            if let Some(code) = running.exited() {
                return End::Exited(code);
            }
            if let Some(port) = running.port() {
                break port;
            }
            if started.elapsed() > Duration::from_secs(30) {
                return End::Lost;
            }
            tokio::select! {
                order = self.inbox.recv() => match order {
                    None => return End::Quit,
                    Some(Order::Configure(config, restart)) => if self.reconfigure(config, restart) { return End::Reconfigured },
                    // Commands for a Soloist that is not there yet: the engine waits for it.
                    Some(Order::Send(_)) => {}
                },
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        };
        self.talk(port, Some(running)).await
    }

    /// Passes commands and events back and forth until either side ends.
    async fn talk(&mut self, port: u16, mut running: Option<&mut Running>) -> End {
        let Ok((mut socket, _)) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}")).await else {
            return End::Lost;
        };
        let _ = self.outbox.send(Event::Connected);
        for command in ["get_auth_state", "get_state", "get_queue"] {
            let text = json!({ "type": "command", "command": command, "limit": 50 }).to_string();
            if socket.send(Message::text(text)).await.is_err() {
                return End::Lost;
            }
        }
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                order = self.inbox.recv() => match order {
                    None => return End::Quit,
                    Some(Order::Configure(config, restart)) => if self.reconfigure(config, restart) { return End::Reconfigured },
                    Some(Order::Send(value)) => if socket.send(Message::text(value.to_string())).await.is_err() { return End::Lost },
                },
                message = socket.next() => match message {
                    Some(Ok(Message::Text(text))) => {
                        let Ok(value) = serde_json::from_str::<Value>(&text) else { continue };
                        if value["type"] == "auth_state" {
                            let ready = value["logged_in"] == true;
                            self.status(if ready { SoloistStatus::Ready } else { SoloistStatus::Pairing });
                        } else if let Some(event) = parse(&value) {
                            if self.outbox.send(event).is_err() { return End::Quit }
                        }
                    }
                    Some(Ok(_)) => {}
                    // It ends the connection when it exits, and then the exit code says why.
                    Some(Err(_)) | None => {
                        for _ in 0..40 {
                            if let Some(code) = running.as_mut().and_then(|r| r.exited()) { return End::Exited(code) }
                            tokio::time::sleep(Duration::from_millis(50)).await;
                        }
                        return End::Lost;
                    }
                },
                _ = tick.tick() => if let Some(code) = running.as_mut().and_then(|r| r.exited()) { return End::Exited(code) },
            }
        }
    }
}

struct Running {
    child: Child,
    port_file: PathBuf,
    _job: job::Job,
}

fn quiet(program: &Path) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Gives Soloist the key over its standard input, where no other program can read it.
fn hand_over_key(program: &Path, data: &Path, key: &ApiKey) -> io::Result<()> {
    let mut child = quiet(program)
        .arg("setup-api-key").arg("--data-dir").arg(data)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(key.expose().as_bytes())?;
        stdin.write_all(b"\n")?;
    }
    let started = Instant::now();
    loop {
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            // An expired build says so here already.
            Some(status) if status.code() == Some(EXPIRED) => return Ok(()),
            Some(_) => return Err(io::ErrorKind::InvalidInput.into()),
            None if started.elapsed() > Duration::from_secs(15) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::ErrorKind::TimedOut.into());
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

impl Running {
    fn start(program: &Path, config: &Config, key: &ApiKey, info: Arc<Mutex<SoloistInfo>>) -> io::Result<Self> {
        let data = soloist::data_dir(program)?;
        // Soloist keeps its own copy. It gets the key again only after the listener entered one.
        let written = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let copy = written(&data.join("credentials").join("api_key"));
        if copy.is_none() || copy < written(&soloist::key_path()) {
            hand_over_key(program, &data, key)?;
        }
        // Left by a Soloist that was ended the hard way.
        let port_file = data.join("ws.port");
        let _ = std::fs::remove_file(&port_file);

        let mut command = quiet(program);
        command
            .args(["-n", DEVICE_NAME, "--ws", "127.0.0.1:0", "--initial-volume", &config.volume.to_string()])
            .arg("--data-dir").arg(&data)
            .arg("--cache-dir").arg(data.join("cache"));
        if let Some(output) = &config.output {
            command.arg("--audio-device").arg(output);
        }
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let job = match job::Job::around(&child) {
            Ok(job) => job,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        // Its log names songs and the account, so only these facts are taken from it.
        let read = |pipe: Box<dyn io::Read + Send>, info: Arc<Mutex<SoloistInfo>>| {
            std::thread::spawn(move || {
                for line in BufReader::new(pipe).split(b'\n').map_while(Result::ok) {
                    note(&String::from_utf8_lossy(&line), &mut info.lock().unwrap_or_else(|e| e.into_inner()));
                }
            });
        };
        if let Some(out) = child.stdout.take() {
            read(Box::new(out), info.clone());
        }
        if let Some(err) = child.stderr.take() {
            read(Box::new(err), info);
        }
        Ok(Self { child, port_file, _job: job })
    }

    fn port(&self) -> Option<u16> {
        std::fs::read_to_string(&self.port_file).ok()?.trim().parse().ok()
    }

    fn exited(&mut self) -> Option<Option<i32>> {
        self.child.try_wait().ok()?.map(|status| status.code())
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.port_file);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop()
    }
}

/// Picks the version, the days left and the device id from a line of Soloist's log.
fn note(line: &str, info: &mut SoloistInfo) {
    let after = |key: &str| line.split_once(key).map(|(_, rest)| rest.split_whitespace().next().unwrap_or_default());
    if let Some(days) = after("client expires in ").and_then(|d| d.parse().ok()) {
        info.days_left = Some(days);
    } else if let Some(id) = after("device_id=") {
        info.device_id = id.to_owned();
    } else if let Some(version) = after(": soloist ").filter(|v| v.starts_with(|c: char| c.is_ascii_digit())) {
        info.version = version.to_owned();
    }
}

/// Ends Soloist together with Rustify, even when Rustify crashes: a shell waits for the end of a
/// pipe that nobody but Rustify holds open.
#[cfg(not(windows))]
mod job {
    use std::{io, process::{Child, Command, Stdio}};

    pub struct Job(Child);

    impl Job {
        pub fn around(child: &Child) -> io::Result<Self> {
            Command::new("/bin/sh")
                .args(["-c", "read -r _; kill -9 \"$1\"", "sh", &child.id().to_string()])
                .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())
                .spawn().map(Self)
        }

        #[cfg(test)]
        pub fn let_go(&mut self) {
            self.0.stdin = None;
        }
    }

    impl Drop for Job {
        /// Soloist has been stopped by now, and its number may soon be another program's.
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// Ends Soloist together with Rustify, even when Rustify crashes.
#[cfg(windows)]
mod job {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::{io, process::Child, ptr::null};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub struct Job(#[allow(dead_code)] OwnedHandle);

    impl Job {
        pub fn around(child: &Child) -> io::Result<Self> {
            // SAFETY: the handles are open for as long as they are used, and the struct is plain
            // numbers of the size the call is told.
            unsafe {
                let raw = CreateJobObjectW(null(), null());
                if raw.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let job = OwnedHandle::from_raw_handle(raw);
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if SetInformationJobObject(raw, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32) == 0
                    || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(Self(job))
            }
        }
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn name(entity: &Value) -> String {
    text(&entity["decorations"]["identity"]["name"])
}

fn track(item: &Value) -> Option<Track> {
    let uri = item["uri"].as_str().filter(|u| !u.is_empty())?;
    let decorations = &item["decorations"];
    let artists: Vec<ArtistRef> = decorations["creators"].as_array().into_iter().flatten()
        .map(|c| ArtistRef { uri: text(&c["entity"]["uri"]), name: name(&c["entity"]) }).collect();
    let parent = &decorations["parent"]["entity"];
    let sources = decorations["visual_identity"]["cover"].as_array().into_iter().flatten().filter_map(|c| {
        let side = match c["size"].as_str()? {
            "small" => 64,
            "default" => 300,
            "large" => 640,
            // The same picture as `large`.
            _ => return None,
        };
        Some(ImageSource { url: text(&c["url"]), width: Some(side), height: Some(side) })
    }).collect();
    let show = if artists.is_empty() { name(parent) } else { String::new() };
    Some(Track {
        uri: uri.to_owned(),
        title: name(item),
        artist_names: if show.is_empty() { artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ") } else { show },
        artists,
        album: parent["uri"].as_str().map(|uri| AlbumRef { uri: uri.to_owned(), name: name(parent) }),
        duration_ms: decorations["playback"]["duration_ms"].as_u64().unwrap_or(0),
        art: ImageSet { sources },
        playable: true,
        explicit: decorations["playback"]["content_ratings"].as_array().is_some_and(|r| r.iter().any(|r| r == "explicit")),
        ..Default::default()
    })
}

fn position(value: &Value) -> Position {
    Position { ms: value["position_ms"].as_u64().unwrap_or(0), speed: value["speed"].as_f64().unwrap_or(0.) }
}

/// The label under the player, in the words of Spotify's own settings.
fn quality(value: &Value) -> String {
    let label = match value["tier"].as_str().unwrap_or_default() {
        "low" => "Low quality",
        "normal" => "Normal quality",
        "high" => "High quality",
        "very_high" => "Very high quality",
        "lossless" => "Lossless",
        _ => return String::new(),
    };
    match value["source_bit_depth"].as_u64() {
        Some(bits) => format!("{label} · {bits}-bit"),
        None => label.into(),
    }
}

fn parse(value: &Value) -> Option<Event> {
    Some(match value["type"].as_str()? {
        "playback_state" => Event::Playback(Box::new(Playback {
            status: match value["status"].as_str()? {
                "playing" => Status::Playing,
                "paused" => Status::Paused,
                "buffering" => Status::Buffering,
                _ => Status::Idle,
            },
            track: track(&value["item"]),
            context: text(&value["context"]["uri"]),
            context_name: name(&value["context"]),
            position: position(&value["position"]),
            active: value["is_active"] == true,
            quality: quality(&value["audio_quality"]),
            shuffle: value["options"]["shuffle"] == true,
            repeat: text(&value["options"]["repeat"]),
        })),
        "position_sync" => Event::Position(position(&value["position"])),
        "volume_changed" => Event::Volume(value["volume"].as_u64()?.min(100) as u8),
        "queue_changed" => Event::Queue(value["upcoming"].as_array()?.iter().filter_map(|entry| {
            Some(Queued { by_hand: entry["source"] == "queue", track: track(&entry["item"])? })
        }).collect()),
        "command_result" => Event::Done(text(&value["command"])),
        "error" => Event::Error(text(&value["message"])),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_soloist_sends() {
        let state = json!({
            "type": "playback_state", "status": "playing",
            "item": { "uri": "spotify:track:a", "entity_type": "track", "decorations": {
                "identity": { "name": "Song" },
                "visual_identity": { "cover": [
                    { "url": "https://i.scdn.co/image/s", "size": "small" },
                    { "url": "https://i.scdn.co/image/l", "size": "large" },
                    { "url": "https://i.scdn.co/image/l", "size": "xlarge" } ] },
                "parent": { "entity": { "uri": "spotify:album:x", "decorations": { "identity": { "name": "Album" } } } },
                "creators": [
                    { "entity": { "uri": "spotify:artist:1", "decorations": { "identity": { "name": "One" } } } },
                    { "entity": { "uri": "spotify:artist:2", "decorations": { "identity": { "name": "Two" } } } } ],
                "playback": { "duration_ms": 162375, "content_ratings": ["explicit"] } } },
            "audio_quality": { "tier": "lossless", "source_bit_depth": 24 },
            "context": { "uri": "spotify:playlist:p", "decorations": { "identity": { "name": "List" } } },
            "position": { "position_ms": 1861, "timestamp_ms": 1, "speed": 1 },
            "volume": 25, "is_active": true, "options": { "shuffle": true, "repeat": "context" }
        });
        let Some(Event::Playback(p)) = parse(&state) else { panic!() };
        assert_eq!((p.status, p.active, p.shuffle, p.repeat.as_str()), (Status::Playing, true, true, "context"));
        assert_eq!((p.context.as_str(), p.context_name.as_str(), p.quality.as_str()), ("spotify:playlist:p", "List", "Lossless · 24-bit"));
        assert_eq!(p.position, Position { ms: 1861, speed: 1. });
        let t = p.track.unwrap();
        assert_eq!((t.title.as_str(), t.artist_names.as_str(), t.duration_ms, t.explicit), ("Song", "One, Two", 162375, true));
        assert_eq!((t.album.unwrap().name.as_str(), t.art.sources.len()), ("Album", 2));

        let Some(Event::Queue(q)) = parse(&json!({ "type": "queue_changed", "previous": [], "upcoming": [
            { "uid": "1", "source": "queue", "item": { "uri": "spotify:track:b" } },
            { "uid": "2", "source": "autoplay", "item": { "uri": "spotify:track:c" } } ] })) else { panic!() };
        assert_eq!(q.iter().map(|q| (q.by_hand, q.track.uri.as_str())).collect::<Vec<_>>(), [(true, "spotify:track:b"), (false, "spotify:track:c")]);
        // Nothing is loaded, and messages of a later version.
        let Some(Event::Playback(p)) = parse(&json!({ "type": "playback_state", "status": "idle", "item": null })) else { panic!() };
        assert!(p.track.is_none() && p.status == Status::Idle && p.quality.is_empty());
        assert!(parse(&json!({ "type": "something_new" })).is_none() && parse(&json!([])).is_none());
    }

    #[test]
    fn takes_only_three_facts_from_the_log() {
        let mut info = SoloistInfo::default();
        for line in [
            "2026-12-23 18:54:08.415: soloist 2.1.1.8 build 1798027372 (20261223) (gf827bc67b2) (windows/x86_64)\r",
            "2026-12-23 18:54:08.416: client expires in 89 days\r",
            "2026-12-23 18:54:08.513: ready, device_name=Rustify device_id=26b3859c-4a00\r",
            "2026-12-23 18:55:17.758: logged in as somebody",
            "2026-12-23 18:55:19.051: playing spotify:track:x \"my soloist friend\"",
        ] {
            note(line, &mut info);
        }
        assert_eq!(info, SoloistInfo { days_left: Some(89), version: "2.1.1.8".into(), device_id: "26b3859c-4a00".into(), ..Default::default() });
    }

    #[cfg(unix)]
    #[test]
    fn soloist_ends_when_rustify_is_gone() {
        use std::os::unix::process::ExitStatusExt;
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        // The system closes the pipe like this when Rustify ends, however that happens.
        let mut job = job::Job::around(&child).unwrap();
        job.let_go();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() { break status }
            assert!(started.elapsed() < Duration::from_secs(10), "it still runs");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(status.signal(), Some(9));
    }

    #[test]
    #[ignore = "starts the Soloist named by SOLOIST_PROGRAM with a made-up key, in a profile without one"]
    fn live_start_and_stop() {
        assert!(!soloist::has_key(), "not in a profile that is in use");
        soloist::save_key(&ApiKey::new("made-up-key-0123456789").unwrap()).unwrap();
        let program = PathBuf::from(std::env::var("SOLOIST_PROGRAM").unwrap());
        let data = soloist::data_dir(&program).unwrap();
        let service = Soloist::spawn();
        let config = Config { program: Some(program), output: None, volume: 20 };
        let until = |what: &str, done: &dyn Fn(&SoloistInfo) -> bool| {
            let start = Instant::now();
            while !done(&service.info()) {
                assert!(start.elapsed() < Duration::from_secs(20), "{what}: {:?}", service.info());
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("{what}: {} ms, {:?}", start.elapsed().as_millis(), service.info());
        };
        let copy = data.join("credentials").join("api_key");
        service.configure(config.clone(), false);
        until("pairing", &|i| i.status == SoloistStatus::Pairing && !i.version.is_empty() && i.days_left.is_some() && !i.device_id.is_empty());
        assert!(copy.is_file());
        let port = std::fs::read_to_string(data.join("ws.port")).unwrap().trim().to_owned();
        let open = || std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok();
        assert!(open());
        service.configure(config.clone(), true);
        std::thread::sleep(Duration::from_millis(300));
        until("restarted", &|i| i.status == SoloistStatus::Pairing);
        // Removing the key ends it and takes its copy along.
        soloist::remove_key().unwrap();
        service.configure(config, true);
        until("without a key", &|i| i.status == SoloistStatus::NoKey);
        assert!(!open() && !copy.exists());
    }
}
