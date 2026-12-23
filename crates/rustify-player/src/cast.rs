//! Plays Spotify's songs and episodes through Soloist.
//!
//! The queue stays here. Soloist gets one song at a time, and the next one shortly before the
//! end, so that it can go over without a gap. Its own queue cannot be cleared, so a song that
//! was handed over and is no longer wanted stays there as `stale` until it is skipped.
//!
//! When the listener starts something on the "Rustify" device from another Spotify app, that is
//! *adopted*: Soloist then leads, and the engine shows what it does.

use super::*;
use crate::soloist::{Config, Event, Playback, Position, Soloist, Status};
use std::path::PathBuf;

/// How long before its end a song's successor is handed to Soloist.
const HAND_OVER_MS: u64 = 10_000;
/// A song that must not run into what Soloist would play next is ended this much early. Longer
/// before silence, because Soloist fades out when it pauses.
const END_EARLY_MS: u64 = 60;
const FADE_MS: u64 = 350;
/// A change this close to the end is the song ending, not somebody skipping it. With a
/// crossfade set in the account, up to 12 seconds, Soloist goes on that much earlier.
const NEAR_END_MS: u64 = 13_000;
/// How long before the end Soloist is asked for the length again: it leaves out the crossfade,
/// but not from the start.
const ASK_LENGTH_MS: u64 = 25_000;
const START_TIMEOUT: Duration = Duration::from_secs(20);

/// Whether a track is Soloist's to play.
pub(crate) fn on_soloist(track: &Track) -> bool {
    track.narration.is_none() && track.uri.starts_with("spotify:") && !rustify_core::local_files::is_local_uri(&track.uri)
}

/// What is known of Soloist, whether or not it plays for the engine right now.
pub(crate) struct Link {
    pub(crate) soloist: Soloist,
    pub(crate) program: Option<PathBuf>,
    /// What it was last started with.
    config: Option<(Option<PathBuf>, Option<String>)>,
    connected: bool,
    active: bool,
    sounding: bool,
    /// The context Soloist is in.
    context: String,
    /// What plays there next, and which of it somebody queued.
    next: Vec<Track>,
    by_hand: Vec<String>,
    /// What others queued since, played or not.
    others: Vec<String>,
    /// Songs the engine put into Soloist's queue that have not played yet.
    ours: Vec<String>,
    /// Commands that change what plays and are not confirmed. States before that are old.
    unconfirmed: u32,
    commanded: Instant,
    volume_sent: Option<Instant>,
}

impl Link {
    pub(crate) fn new(soloist: Soloist) -> Self {
        Self {
            soloist,
            program: None,
            config: None,
            connected: false,
            active: false,
            sounding: false,
            context: String::new(),
            next: Vec::new(),
            by_hand: Vec::new(),
            others: Vec::new(),
            ours: Vec::new(),
            unconfirmed: 0,
            commanded: Instant::now(),
            volume_sent: None,
        }
    }

    fn commanded(&mut self) {
        self.unconfirmed += 1;
        self.commanded = Instant::now();
    }

    fn play(&mut self, uri: &str) {
        if !self.active {
            self.soloist.activate();
        }
        self.soloist.play(uri);
        self.sounding = true;
        self.commanded();
    }

    fn pause(&mut self, pause: bool) {
        if pause { self.soloist.pause() } else { self.soloist.resume() }
        self.sounding = !pause;
        self.commanded();
    }

    /// Silence, for another output or for the end of the queue.
    pub(crate) fn hush(&mut self) {
        if self.connected && self.sounding {
            self.pause(true);
        }
    }

    pub(crate) fn volume(&mut self, volume: f32) {
        if self.connected {
            self.soloist.volume(percent(volume));
            self.volume_sent = Some(Instant::now());
        }
    }

    /// How many songs of ours wait in Soloist's queue besides `wanted`.
    fn stale(&self, wanted: Option<&Track>) -> usize {
        let mut wanted = wanted.map(|t| t.uri.as_str());
        self.ours.iter().filter(|uri| if wanted == Some(uri.as_str()) { wanted = None; false } else { true }).count()
    }

    /// Something the listener queued from another app comes first.
    fn others_queued(&self) -> bool {
        self.by_hand.iter().any(|uri| !self.ours.contains(uri))
    }

    /// Takes in an event. Hands back a state that is newer than every command.
    fn take(&mut self, event: Event) -> Option<Event> {
        match event {
            Event::Connected => {
                self.connected = true;
                self.unconfirmed = 0;
                self.ours.clear();
            }
            Event::Gone => {
                self.connected = false;
                self.active = false;
                self.sounding = false;
            }
            Event::Done(ref command) if matches!(command.as_str(), "play" | "pause" | "skip_next" | "skip_prev") => {
                self.unconfirmed = self.unconfirmed.saturating_sub(1);
            }
            Event::Error(_) => self.unconfirmed = self.unconfirmed.saturating_sub(1),
            Event::Queue(queue) => {
                self.by_hand = queue.iter().filter(|q| q.by_hand).map(|q| q.track.uri.clone()).collect();
                for uri in &self.by_hand {
                    if !self.ours.contains(uri) && !self.others.contains(uri) {
                        self.others.push(uri.clone());
                    }
                }
                self.next = queue.into_iter().map(|q| q.track).collect();
                return Some(Event::Queue(Vec::new()));
            }
            Event::Playback(ref state) => {
                self.active = state.active;
                if self.unconfirmed > 0 && self.commanded.elapsed() < Duration::from_secs(3) {
                    return None;
                }
                self.unconfirmed = 0;
                self.context = state.context.clone();
                self.sounding = state.active && matches!(state.status, Status::Playing | Status::Buffering);
            }
            Event::Position(_) if self.unconfirmed > 0 => return None,
            _ => {}
        }
        Some(event)
    }
}

/// Soloist takes whole percents. A slider spends more of its way on the quiet ones, where a percent
/// is easy to hear, and its first step is the quietest there is instead of silence.
fn percent(volume: f32) -> u8 {
    if volume <= 0. { 0 } else { (volume.min(1.).powf(CURVE) * 100.).round().max(1.) as u8 }
}
const CURVE: f32 = 1.2;

/// The slider for a volume that was set in a Spotify app.
fn slider(percent: u8) -> f32 {
    (f32::from(percent) / 100.).powf(1. / CURVE)
}

/// The factor for samples that Rustify plays itself, so that local files and the DJ are as loud as
/// Spotify's songs next to them. Measured on Soloist 2.1.1: even steps of loudness, and in the
/// lowest quarter straight down to silence.
pub(crate) fn gain(volume: f32) -> f32 {
    let p = volume.clamp(0., 1.).powf(CURVE);
    if p >= 0.25 { (5.5 * (p - 1.)).exp() } else { p * 4. * (5.5f32 * -0.75).exp() }
}

/// The song Soloist plays for the engine.
struct Cast {
    /// What was asked for, until Soloist reports it.
    wanted: Option<String>,
    since: Instant,
    /// What Soloist calls the song: another release of it can have another address.
    item: String,
    context: String,
    at: (Instant, Position),
    /// Where to begin.
    seek: Option<u64>,
    seeks: u32,
    queued: Option<Track>,
    /// Somebody else chose the music.
    adopted: bool,
    /// The length is the final one.
    measured: bool,
    /// Asked for once more after the first time brought nothing.
    retried: bool,
}

impl Cast {
    fn position(&self) -> u64 {
        let Position { ms, speed } = self.at.1;
        ms + (self.at.0.elapsed().as_secs_f64() * 1000. * speed) as u64
    }

    fn place(&mut self, ms: u64, playing: bool) {
        self.at = (Instant::now(), Position { ms, speed: if playing { 1. } else { 0. } });
    }
}

/// Whether the loop goes on with this song.
#[derive(PartialEq)]
enum Flow {
    Stay,
    Leave,
}

impl Engine {
    pub(crate) fn configure_soloist(&mut self, restart: bool) {
        // cpal's ids are those of the system with the name of the host in front.
        let host = if cfg!(target_os = "macos") { "coreaudio:" } else { "wasapi:" };
        let output = self.output.as_deref().and_then(|id| id.strip_prefix(host)).map(str::to_owned);
        let config = Some((self.link.program.clone(), output.clone()));
        if self.link.config == config && !restart {
            return;
        }
        self.link.config = config;
        self.link.connected = false;
        self.link.soloist.configure(Config { program: self.link.program.clone(), output, volume: percent(self.state.volume) }, restart);
    }

    /// Publishes what the interface shows about Soloist.
    pub(crate) fn watch_soloist(&mut self) {
        let info = self.link.soloist.info();
        if info != self.state.soloist {
            self.state.soloist = info;
            self.publish();
        }
    }

    /// Follows Soloist while something else or nothing plays. `true` when another app started
    /// music on it, which `adopt` then holds.
    pub(crate) fn overhear(&mut self) -> bool {
        self.watch_soloist();
        while let Some(event) = self.link.soloist.event() {
            match self.link.take(event) {
                Some(Event::Connected) => self.link.volume(self.state.volume),
                Some(Event::Volume(v)) => self.hear_volume(v),
                Some(Event::Playback(state)) if state.active && state.status == Status::Playing && state.track.is_some() => {
                    self.adopt = Some(state);
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn hear_volume(&mut self, volume: u8) {
        // While a slider moves, the answers are behind it.
        let echo = self.link.volume_sent.is_some_and(|at| at.elapsed() < Duration::from_secs(1));
        if !echo && percent(self.state.volume) != volume {
            self.state.volume = slider(volume);
            self.publish();
        }
    }

    /// Plays a track, from `pending_seek` if there is one, until something else is due.
    pub(crate) fn cast(&mut self, track: Track) {
        let auto = std::mem::take(&mut self.pending_auto);
        if !self.wait_for_soloist() {
            return;
        }
        let uri = track.uri.clone();
        let stale = self.link.stale(None);
        if auto && stale > 0 && self.link.active && uri.starts_with("spotify:track:") && !self.link.others_queued() {
            // The only way to empty Soloist's queue is through it.
            self.link.soloist.queue(&uri);
            for _ in 0..=stale {
                self.link.soloist.skip_next();
                self.link.commanded();
            }
            self.link.ours.clear();
        } else {
            self.link.play(&uri);
        }
        let seek = self.start_position(track.duration_ms);
        let mut cast = Cast {
            wanted: Some(uri.clone()), since: Instant::now(), item: uri.clone(), context: uri,
            at: (Instant::now(), Position { ms: seek.unwrap_or(0), speed: 0. }),
            seek, seeks: 0, queued: None, adopted: false, measured: false, retried: false,
        };
        self.follow(&mut cast);
        self.finish_cast();
    }

    /// Shows what was started on the device from another app.
    pub(crate) fn cast_adopted(&mut self, state: Box<Playback>) {
        self.pending = None;
        self.pending_seek = None;
        self.stop_requested = false;
        let mut cast = Cast {
            wanted: None, since: Instant::now(), item: String::new(), context: String::new(),
            at: (Instant::now(), state.position), seek: None, seeks: 0, queued: None, adopted: true, measured: false, retried: false,
        };
        self.adopt_state(&mut cast, &state);
        self.apply_status(&mut cast, &state);
        self.follow(&mut cast);
        self.finish_cast();
    }

    fn finish_cast(&mut self) {
        if !self.pending.as_ref().is_some_and(on_soloist) {
            self.link.hush();
        }
    }

    /// `false` when it cannot play, or when something else came up.
    fn wait_for_soloist(&mut self) -> bool {
        let started = Instant::now();
        loop {
            // Older states would look like someone starting music.
            while let Some(event) = self.link.soloist.event() {
                if let Some(Event::Connected) = self.link.take(event) {
                    self.link.volume(self.state.volume);
                }
            }
            self.watch_soloist();
            let trouble = match self.state.soloist.status {
                SoloistStatus::Ready if self.link.connected => return true,
                SoloistStatus::Ready | SoloistStatus::Starting if started.elapsed() < Duration::from_secs(45) => None,
                SoloistStatus::Off | SoloistStatus::NoProgram | SoloistStatus::NoKey => Some("Soloist is not set up"),
                SoloistStatus::Pairing => Some("Soloist is not paired"),
                SoloistStatus::Expired => Some("Soloist expired"),
                _ => Some("Soloist does not start"),
            };
            if let Some(trouble) = trouble {
                self.fail(trouble.into());
                return false;
            }
            if self.drain_during_load() {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn follow(&mut self, cast: &mut Cast) {
        loop {
            loop {
                match self.rx.try_recv() {
                    Ok(command) => if self.cast_command(cast, command) == Flow::Leave { return },
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            if self.stop_requested || self.pending.is_some() {
                return;
            }
            self.watch_soloist();
            while let Some(event) = self.link.soloist.event() {
                let Some(event) = self.link.take(event) else { continue };
                if self.cast_event(cast, event) == Flow::Leave {
                    return;
                }
            }
            if !cast.adopted {
                self.absorb_autoplay();
                self.maybe_prefetch_autoplay();
            }
            if let Some(wanted) = &cast.wanted {
                if !cast.retried && cast.since.elapsed() > Duration::from_secs(4) && !self.state.paused {
                    cast.retried = true;
                    self.link.play(wanted);
                }
                if cast.since.elapsed() > START_TIMEOUT {
                    self.fail("Soloist does not answer".into());
                    return;
                }
            } else if self.cast_progress(cast) == Flow::Leave {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Moves the position on, and prepares and makes the way over to the next song.
    fn cast_progress(&mut self, cast: &mut Cast) -> Flow {
        let duration = self.state.duration_ms;
        let pos = if duration > 0 { cast.position().min(duration) } else { cast.position() };
        // The interface needs no more than this.
        if pos.abs_diff(self.state.position_ms) >= 25 {
            self.state.position_ms = pos;
            self.publish();
        }
        if let Some(target) = self.state.ab_repeat.loop_target(pos, duration, self.state.is_playing(), false) {
            self.cast_seek(cast, target);
            return Flow::Stay;
        }
        if cast.adopted || !self.state.is_playing() || duration == 0 {
            return Flow::Stay;
        }
        let left = duration - pos;
        if !cast.measured && left <= ASK_LENGTH_MS {
            cast.measured = true;
            self.link.soloist.ask();
        }
        let next = (self.queue.auto_advance && self.queue.repeat != RepeatMode::Track && self.state.ab_repeat == AbRepeat::Off)
            .then(|| self.queue.peek_next()).flatten();
        if cast.queued.as_ref().is_some_and(|q| next.is_none_or(|n| n.uri != q.uri)) {
            // The queue changed in the last seconds. It stays in Soloist's as stale.
            cast.queued = None;
        }
        // Soloist takes only songs, and the same song again would not be seen as a change.
        let goes_on = self.queue.auto_advance && (self.queue.repeat == RepeatMode::Track || next.is_some_and(on_soloist));
        let next = next.filter(|t| t.uri.starts_with("spotify:track:") && t.uri != cast.item);
        if cast.queued.is_none() && left <= HAND_OVER_MS && left > 500 && self.link.stale(None) == 0 && !self.link.others_queued() {
            if let Some(next) = next.cloned() {
                self.link.soloist.queue(&next.uri);
                self.link.ours.push(next.uri.clone());
                cast.queued = Some(next);
            }
        }
        if left <= if goes_on { END_EARLY_MS } else { FADE_MS } && cast.queued.is_none() && !self.link.others_queued() {
            return self.cast_end(cast, false);
        }
        Flow::Stay
    }

    /// The song is over. `moved` when Soloist already went on to something else.
    fn cast_end(&mut self, cast: &mut Cast, moved: bool) -> Flow {
        if self.queue.auto_advance && self.queue.repeat == RepeatMode::Track {
            self.state.finished_serial = self.state.finished_serial.wrapping_add(1);
            if moved {
                self.pending = self.state.now_playing.clone();
                return Flow::Leave;
            }
            self.cast_seek(cast, 0);
            return Flow::Stay;
        }
        let goes_on = self.queue.auto_advance && self.queue.peek_next().is_some_and(on_soloist);
        if !goes_on {
            self.link.hush();
        }
        self.after_end(self.state.duration_ms);
        Flow::Leave
    }

    fn cast_seek(&mut self, cast: &mut Cast, ms: u64) {
        self.link.soloist.seek(ms);
        cast.seeks += 1;
        cast.place(ms, self.state.playing);
        self.state.position_ms = ms;
        self.publish();
    }

    fn cast_event(&mut self, cast: &mut Cast, event: Event) -> Flow {
        match event {
            Event::Gone => {
                // It restarts by itself, and goes on where it was.
                self.pending_seek = Some(self.state.position_ms);
                if self.state.playing || cast.wanted.is_some() {
                    self.pending = self.state.now_playing.clone();
                    self.pending_auto = false;
                }
                return Flow::Leave;
            }
            Event::Volume(volume) => self.hear_volume(volume),
            Event::Done(command) if command == "seek" => cast.seeks = cast.seeks.saturating_sub(1),
            Event::Position(position) if cast.seeks == 0 && cast.wanted.is_none() => cast.at = (Instant::now(), position),
            Event::Queue(_) if cast.adopted => {
                self.show_adopted_queue(cast);
                self.publish();
            }
            Event::Error(message) if cast.wanted.is_some() => {
                self.fail(format!("Soloist: {message}"));
                return Flow::Leave;
            }
            Event::Playback(state) => return self.cast_state(cast, *state),
            _ => {}
        }
        Flow::Stay
    }

    fn cast_state(&mut self, cast: &mut Cast, state: Playback) -> Flow {
        let Some(track) = state.track.as_ref() else {
            if cast.wanted.is_none() && state.status == Status::Idle && self.state.playing {
                if !cast.adopted {
                    return self.cast_end(cast, true);
                }
                self.state.playing = false;
                self.state.paused = true;
                self.publish();
            }
            return Flow::Stay;
        };
        if let Some(wanted) = &cast.wanted {
            if track.uri != *wanted && state.context != *wanted {
                return Flow::Stay;
            }
            cast.wanted = None;
            cast.item = track.uri.clone();
            cast.context = state.context.clone();
            cast.measured = false;
            self.started(track.duration_ms);
            // Left on by another app, these would keep it from going on to the next song.
            if state.shuffle {
                self.link.soloist.shuffle(false);
            }
            match state.repeat.as_str() {
                "track" => self.link.soloist.repeat_track(false),
                "context" => self.link.soloist.repeat_context(false),
                _ => {}
            }
            if let Some(ms) = cast.seek.take() {
                self.cast_seek(cast, ms);
            }
        } else if track.uri != cast.item || state.context != cast.context {
            let flow = self.cast_change(cast, &state);
            if flow == Flow::Leave {
                return flow;
            }
        }
        self.apply_status(cast, &state);
        Flow::Stay
    }

    /// Something else plays now: the song that was handed over, or what somebody chose elsewhere.
    fn cast_change(&mut self, cast: &mut Cast, state: &Playback) -> Flow {
        let Some(track) = &state.track else { return Flow::Stay };
        let near_end = self.state.duration_ms.saturating_sub(cast.position()) <= NEAR_END_MS;
        let queued = self.link.ours.iter().position(|uri| *uri == track.uri);
        if cast.adopted || state.context != cast.context {
            if near_end {
                self.state.finished_serial = self.state.finished_serial.wrapping_add(1);
            }
            cast.adopted = true;
            self.adopt_state(cast, state);
            return Flow::Stay;
        }
        let handed_over = cast.queued.as_ref().is_some_and(|q| q.uri == track.uri || near_end && !self.link.others_queued());
        if handed_over {
            let next = cast.queued.take().expect("checked above");
            cast.measured = false;
            self.link.ours.clear();
            self.queue.advance_to(&next.uri);
            cast.item = track.uri.clone();
            self.state.finished_serial = self.state.finished_serial.wrapping_add(1);
            self.state.now_playing = Some(next);
            self.sync_queue_state();
            self.started(track.duration_ms);
            self.state.playback_generation = self.state.playback_generation.wrapping_add(1);
            return Flow::Stay;
        }
        if let Some(i) = queued {
            self.link.ours.remove(i);
        } else if let Some(i) = self.link.others.iter().position(|uri| *uri == track.uri) {
            // Queued from another app. The queue here goes on after it.
            self.link.others.remove(i);
            cast.item = track.uri.clone();
            cast.queued = None;
            cast.measured = false;
            self.state.now_playing = Some(track.clone());
            self.started(track.duration_ms);
            self.state.playback_generation = self.state.playback_generation.wrapping_add(1);
            return Flow::Stay;
        }
        if near_end {
            return self.cast_end(cast, true);
        }
        // Next or Previous on another app, which only knows Soloist's own idea of what is next.
        let back = self.queue.clone().previous_track().is_some_and(|t| t.uri == track.uri);
        self.pending = if back { self.queue.previous_track() } else { self.queue.next_track(false) };
        if self.pending.is_none() {
            self.pending = self.state.now_playing.clone();
        }
        self.sync_queue_state();
        Flow::Leave
    }

    fn adopt_state(&mut self, cast: &mut Cast, state: &Playback) {
        let Some(track) = state.track.clone() else { return };
        cast.item = track.uri.clone();
        cast.context = state.context.clone();
        cast.wanted = None;
        cast.queued = None;
        cast.seeks = 0;
        self.link.ours.clear();
        self.autoplay = None;
        self.state.playback_generation = self.state.playback_generation.wrapping_add(1);
        self.state.now_playing = Some(track.clone());
        self.state.context_label = if state.context_name.is_empty() { track.title.clone() } else { state.context_name.clone() };
        self.queue.repeat = match state.repeat.as_str() {
            "track" => RepeatMode::Track,
            "context" => RepeatMode::Context,
            _ => RepeatMode::Off,
        };
        self.queue.shuffle = state.shuffle;
        self.show_adopted_queue(cast);
        self.started(track.duration_ms);
    }

    fn show_adopted_queue(&mut self, cast: &Cast) {
        let Some(current) = self.state.now_playing.clone() else { return };
        let label = std::mem::take(&mut self.state.context_label);
        let tracks = std::iter::once(current).chain(self.link.next.iter().cloned()).collect();
        // Soloist has shuffled them already.
        let shuffle = std::mem::take(&mut self.queue.shuffle);
        self.queue.set_context(label, cast.context.clone(), tracks, 0);
        self.queue.shuffle = shuffle;
        self.sync_queue_state();
    }

    /// A song began to load or play.
    fn started(&mut self, duration_ms: u64) {
        if duration_ms > 0 {
            self.state.duration_ms = duration_ms;
        }
        self.state.position_ms = 0;
        self.state.playing = true;
        self.state.paused = false;
        self.state.error = None;
        self.state.audio_backend = "Spotify Soloist";
        self.state.ab_repeat.clear();
        self.state.ab_repeat_available = self.state.ab_output_available(self.state.duration_ms);
    }

    fn apply_status(&mut self, cast: &mut Cast, state: &Playback) {
        if let Some(ms) = state.track.as_ref().map(|t| t.duration_ms).filter(|ms| *ms > 0) {
            self.state.duration_ms = ms;
        }
        // Another device took over: here it is paused.
        let playing = state.active && matches!(state.status, Status::Playing | Status::Buffering);
        self.state.playing = playing;
        self.state.paused = !playing;
        // A short wait after a seek is not worth a spinner.
        self.state.audio_loading = state.status == Status::Buffering && self.state.format_label.is_empty();
        if !state.quality.is_empty() {
            self.state.format_label = state.quality.clone();
        }
        if cast.seeks == 0 {
            cast.at = (Instant::now(), Position { speed: if state.active { state.position.speed } else { 0. }, ..state.position });
            self.state.position_ms = state.position.ms;
        }
        self.publish();
    }

    fn cast_pause(&mut self, cast: &mut Cast, paused: bool) -> Flow {
        if !paused && !self.link.active {
            // The music went to another device meanwhile.
            self.pending = self.state.now_playing.clone();
            self.pending_seek = Some(self.state.position_ms);
            return Flow::Leave;
        }
        if paused == self.state.paused && paused != self.state.playing {
            return Flow::Stay;
        }
        self.link.pause(paused);
        cast.place(cast.position(), !paused);
        self.state.paused = paused;
        self.state.playing = !paused;
        self.publish();
        Flow::Stay
    }

    /// Next in the last seconds of a song, when Soloist has the following one already.
    fn skip_to_queued(&mut self, cast: &mut Cast) -> bool {
        let ready = cast.wanted.is_none() && !self.link.others_queued() && self.link.stale(cast.queued.as_ref()) == 0
            && cast.queued.as_ref().is_some_and(|q| self.queue.peek_next().is_some_and(|n| n.uri == q.uri));
        if !ready {
            return false;
        }
        let Some(track) = self.queue.next_track(false) else { return false };
        self.link.soloist.skip_next();
        self.link.commanded();
        self.link.ours.clear();
        cast.queued = None;
        cast.wanted = Some(track.uri.clone());
        cast.since = Instant::now();
        cast.retried = false;
        cast.seeks = 0;
        cast.place(0, false);
        self.sync_queue_state();
        self.begin_track(track);
        true
    }

    fn cast_command(&mut self, cast: &mut Cast, command: PlayerCommand) -> Flow {
        let position = cast.position();
        match command {
            PlayerCommand::SetPaused(paused) => return self.cast_pause(cast, paused),
            PlayerCommand::TogglePause if cast.wanted.is_some() => {}
            PlayerCommand::TogglePause => return self.cast_pause(cast, self.state.playing),
            PlayerCommand::SeekMs(ms) => {
                let target = self.state.ab_repeat.seek_target(ms.min(self.state.duration_ms));
                if cast.wanted.is_some() {
                    cast.seek = Some(target);
                    cast.place(target, false);
                    self.state.position_ms = target;
                    self.publish();
                } else {
                    self.cast_seek(cast, target);
                }
            }
            PlayerCommand::SetAbRepeat { generation, action } => {
                if generation == self.state.playback_generation && self.state.ab_repeat_available
                    && self.state.ab_repeat.apply(action, position, self.state.duration_ms)
                {
                    if let Some((start, _)) = self.state.ab_repeat.bounds() {
                        self.cast_seek(cast, start);
                    }
                    self.publish();
                }
            }
            PlayerCommand::Stop => {
                self.apply_meta_command(PlayerCommand::Stop);
                self.state.format_label.clear();
                self.publish();
                return Flow::Leave;
            }
            PlayerCommand::Next if cast.adopted => {
                self.link.soloist.skip_next();
                self.link.commanded();
            }
            PlayerCommand::Next if self.skip_to_queued(cast) => {}
            PlayerCommand::Next => {
                if let Some(track) = self.queue.next_track(false) {
                    self.sync_queue_state();
                    self.pending = Some(track);
                    self.pending_seek = None;
                    self.pending_auto = false;
                    return Flow::Leave;
                }
                if self.next_from_autoplay() {
                    return Flow::Leave;
                }
            }
            PlayerCommand::Previous if position <= 3000 && cast.adopted => {
                self.link.soloist.skip_previous();
                self.link.commanded();
            }
            PlayerCommand::Previous => {
                self.state.ab_repeat.clear();
                let previous = if position <= 3000 { self.queue.previous_track() } else { None };
                if let Some(track) = previous {
                    self.sync_queue_state();
                    self.pending = Some(track);
                    self.pending_seek = None;
                    self.pending_auto = false;
                    return Flow::Leave;
                }
                self.cast_seek(cast, 0);
            }
            PlayerCommand::AddToQueue(track) | PlayerCommand::PlayNext(track) if cast.adopted => {
                if track.uri.starts_with("spotify:track:") {
                    self.link.soloist.queue(&track.uri);
                }
            }
            PlayerCommand::SetOutput(id) => {
                if self.output != id {
                    self.apply_meta_command(PlayerCommand::SetOutput(id));
                    self.pending_seek = Some(position);
                    if self.state.playing {
                        self.pending = self.state.now_playing.clone();
                        self.pending_auto = false;
                    }
                    return Flow::Leave;
                }
            }
            command @ PlayerCommand::SetSoloist { .. } => {
                self.apply_meta_command(command);
                self.pending_seek = Some(position);
                self.state.playing = false;
                self.state.paused = true;
                self.publish();
                return Flow::Leave;
            }
            command => {
                let before = (self.queue.shuffle, self.queue.repeat);
                if self.apply_meta_command(command) {
                    return Flow::Leave;
                }
                if cast.adopted && before != (self.queue.shuffle, self.queue.repeat) {
                    self.link.soloist.shuffle(self.queue.shuffle);
                    self.link.soloist.repeat_context(self.queue.repeat == RepeatMode::Context);
                    self.link.soloist.repeat_track(self.queue.repeat == RepeatMode::Track);
                }
            }
        }
        Flow::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use tokio_tungstenite::tungstenite::Message;

    const LENGTH: u64 = 1_500;

    /// Behaves like Soloist 2.1 does on the wire, with songs of 1.5 seconds.
    #[derive(Default)]
    struct Fake {
        item: String,
        context: String,
        by_hand: Vec<String>,
        /// The rest of a playlist started on a phone.
        rest: Vec<String>,
        base: u64,
        since: Option<Instant>,
        inactive: bool,
        /// Other releases Spotify plays instead.
        relinked: Vec<(String, String)>,
        log: Vec<String>,
        out: Vec<Value>,
    }

    fn entity(uri: &str) -> Value {
        json!({ "uri": uri, "entity_type": "track", "decorations": {
            "identity": { "name": uri.rsplit(':').next() }, "playback": { "duration_ms": LENGTH } } })
    }

    impl Fake {
        fn position(&self) -> u64 {
            self.base + self.since.map_or(0, |at| at.elapsed().as_millis() as u64)
        }
        fn state(&mut self, status: &str) {
            let position = json!({ "position_ms": self.position(), "timestamp_ms": 0, "speed": u8::from(self.since.is_some()) });
            let item = if self.item.is_empty() { Value::Null } else { entity(&self.item) };
            self.out.push(json!({ "type": "playback_state", "status": status, "item": item, "context": { "uri": self.context },
                "position": position, "is_active": !self.inactive, "audio_quality": { "tier": "very_high" },
                "options": { "shuffle": false, "repeat": "off" } }));
        }
        fn queue(&mut self) {
            let entry = |source: &str, uri: &String| json!({ "uid": uri, "source": source, "item": entity(uri) });
            let mut upcoming: Vec<Value> = self.by_hand.iter().map(|u| entry("queue", u)).collect();
            upcoming.extend(self.rest.iter().map(|u| entry("context", u)));
            upcoming.push(entry("autoplay", &"spotify:track:autoplay".into()));
            self.out.push(json!({ "type": "queue_changed", "previous": [], "upcoming": upcoming }));
        }
        fn start(&mut self, uri: String) {
            self.item = self.relinked.iter().find(|(from, _)| *from == uri).map_or(uri, |(_, to)| to.clone());
            self.base = 0;
            self.since = Some(Instant::now());
            self.queue();
            self.state("playing");
        }
        fn next(&mut self) {
            let uri = if !self.by_hand.is_empty() { self.by_hand.remove(0) } else if !self.rest.is_empty() { self.rest.remove(0) } else { "spotify:track:autoplay".into() };
            self.start(uri);
        }
        fn command(&mut self, value: &Value) {
            let name = value["command"].as_str().unwrap();
            let uri = value["uri"].as_str().map(str::to_owned);
            if !name.starts_with("get_") {
                let detail = uri.as_deref().and_then(|u| u.rsplit(':').next()).map(str::to_owned)
                    .or(value["position_ms"].as_u64().map(|_| "at".into())).unwrap_or_default();
                self.log.push(format!("{name} {detail}").trim().into());
            }
            self.out.push(json!({ "type": "command_result", "command": name }));
            match (name, uri) {
                ("get_state", _) if !self.item.is_empty() => self.state(if self.since.is_some() { "playing" } else { "paused" }),
                ("get_auth_state", _) => self.out.push(json!({ "type": "auth_state", "logged_in": true })),
                ("play", Some(uri)) if uri.ends_with(":gone") => self.out.push(json!({ "type": "error", "message": "not available" })),
                ("play", Some(uri)) => {
                    (self.context, self.rest, self.inactive) = (uri.clone(), Vec::new(), false);
                    self.start(uri)
                }
                ("play", None) => {
                    self.since = Some(Instant::now());
                    self.state("playing")
                }
                ("pause", _) => {
                    (self.base, self.since) = (self.position(), None);
                    self.state("paused")
                }
                ("seek", _) => {
                    self.base = value["position_ms"].as_u64().unwrap();
                    self.since = self.since.map(|_| Instant::now());
                    self.state(if self.since.is_some() { "playing" } else { "paused" })
                }
                ("add_to_queue", Some(uri)) => {
                    self.by_hand.push(uri);
                    self.queue()
                }
                ("skip_next", _) => self.next(),
                _ => {}
            }
        }
    }

    struct Rig {
        player: Player,
        fake: Arc<Mutex<Fake>>,
    }

    impl Rig {
        fn new() -> Self {
            crate::blends::offline();
            let fake = Arc::new(Mutex::new(Fake::default()));
            let (server, (tx, rx)) = (fake.clone(), mpsc::channel());
            std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async move {
                    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                    tx.send(listener.local_addr().unwrap().port()).unwrap();
                    let mut socket = tokio_tungstenite::accept_async(listener.accept().await.unwrap().0).await.unwrap();
                    loop {
                        tokio::select! {
                            message = socket.next() => match message {
                                Some(Ok(Message::Text(text))) => server.lock().unwrap().command(&serde_json::from_str(&text).unwrap()),
                                Some(Ok(_)) => {}
                                _ => return,
                            },
                            _ = tokio::time::sleep(Duration::from_millis(5)) => {}
                        }
                        let out = {
                            let mut fake = server.lock().unwrap();
                            if fake.since.is_some() && fake.position() >= LENGTH {
                                fake.next();
                            }
                            std::mem::take(&mut fake.out)
                        };
                        for value in out {
                            let _ = socket.send(Message::text(value.to_string())).await;
                        }
                    }
                })
            });
            let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
            let session = rt.block_on(AuthSession::from_default()).unwrap();
            let player = Player::spawn_with(session, Soloist::attached(rx.recv().unwrap()));
            Self { player, fake }
        }
        fn play(&self, names: &[&str]) {
            self.player.play_context("Mix".into(), "x:mix".into(), names.iter().map(|n| song(n)).collect(), 0);
        }
        fn until(&self, what: &str, done: impl Fn(&PlayerState) -> bool) -> Arc<PlayerState> {
            let start = Instant::now();
            loop {
                let state = self.player.snapshot();
                if done(&state) {
                    return state;
                }
                assert!(start.elapsed() < Duration::from_secs(8), "waited in vain for {what}: {:?} {:?} {:?}", state.now_playing.as_ref().map(|t| &t.title), state.error, self.log());
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        fn plays(&self, name: &str) -> Arc<PlayerState> {
            self.until(name, |s| s.is_playing() && !s.audio_loading && title(s) == name)
        }
        fn log(&self) -> Vec<String> {
            self.fake.lock().unwrap().log.clone()
        }
        fn count(&self, line: &str) -> usize {
            self.log().iter().filter(|l| *l == line).count()
        }
        /// What somebody does in the app on their phone.
        fn phone(&self, act: impl FnOnce(&mut Fake)) {
            act(&mut self.fake.lock().unwrap())
        }
    }

    fn song(name: &str) -> Track {
        Track { uri: format!("spotify:track:{name}"), title: name.into(), duration_ms: LENGTH, playable: true, ..Default::default() }
    }
    fn title(state: &PlayerState) -> &str {
        state.now_playing.as_ref().map_or("", |t| &t.title)
    }

    #[test]
    fn songs_go_over_without_being_started_one_by_one() {
        let rig = Rig::new();
        rig.play(&["a", "b", "c"]);
        let a = rig.plays("a");
        assert_eq!((a.duration_ms, a.format_label.as_str(), a.audio_backend), (LENGTH, "Very high quality", "Spotify Soloist"));
        let b = rig.plays("b");
        assert_eq!((b.context_index, b.finished_serial, b.upcoming.len()), (1, a.finished_serial + 1, 1));
        assert_eq!(b.playback_generation, a.playback_generation + 1);
        rig.plays("c");
        assert_eq!(rig.log().iter().filter(|l| l.starts_with("play") || l.starts_with("add")).collect::<Vec<_>>(), ["play a", "add_to_queue b", "add_to_queue c"]);
        // The end of the queue: silence rather than Soloist's autoplay.
        let end = rig.until("the end", |s| !s.playing && s.finished_serial == a.finished_serial + 3);
        assert_eq!((title(&end), end.position_ms), ("c", LENGTH));
        std::thread::sleep(Duration::from_millis(150));
        assert!(rig.fake.lock().unwrap().since.is_none() && !rig.player.snapshot().playing);
        assert_ne!(rig.fake.lock().unwrap().item, "spotify:track:autoplay");
    }

    #[test]
    fn pause_seek_next_and_previous() {
        let rig = Rig::new();
        rig.play(&["a", "b", "c"]);
        rig.plays("a");
        rig.player.toggle_pause();
        rig.until("the pause", |s| s.paused);
        rig.player.seek_ms(700);
        std::thread::sleep(Duration::from_millis(120));
        let state = rig.player.snapshot();
        assert_eq!((state.paused, state.position_ms), (true, 700));
        rig.player.toggle_pause();
        rig.until("more of a", |s| s.is_playing() && title(s) == "a" && s.position_ms > 720);
        rig.player.next();
        rig.plays("b");
        rig.player.next();
        rig.plays("c");
        rig.player.previous();
        rig.plays("b");
        rig.player.set_volume(0.4);
        rig.player.stop();
        rig.until("the stop", |s| !s.playing && !s.paused);
        std::thread::sleep(Duration::from_millis(50));
        assert!(rig.fake.lock().unwrap().since.is_none());
        assert!(rig.count("set_volume") >= 1);
    }

    #[test]
    fn a_changed_mind_after_the_hand_over_is_honoured() {
        let rig = Rig::new();
        rig.play(&["a", "b", "c", "d"]);
        rig.plays("a");
        rig.until("the hand-over", |_| rig.count("add_to_queue b") == 1);
        // Soloist cannot take b back.
        rig.player.play_next(song("x"));
        rig.plays("x");
        rig.plays("b");
        rig.plays("c");
        rig.plays("d");
        assert!(rig.fake.lock().unwrap().by_hand.is_empty());
    }

    #[test]
    fn next_uses_the_song_soloist_already_has() {
        let rig = Rig::new();
        rig.play(&["a", "b", "c"]);
        rig.until("the hand-over", |_| rig.count("add_to_queue b") == 1);
        rig.player.next();
        rig.plays("b");
        rig.plays("c");
        assert_eq!((rig.count("skip_next"), rig.count("play b")), (1, 0));
    }

    #[test]
    fn repeating_one_song_and_a_part_of_it() {
        let rig = Rig::new();
        rig.player.set_repeat(RepeatMode::Track);
        rig.play(&["a", "b"]);
        let first = rig.plays("a");
        rig.until("two rounds", |s| s.finished_serial >= first.finished_serial + 2 && s.position_ms < 500);
        assert_eq!(title(&rig.player.snapshot()), "a");
        assert_eq!(rig.count("play a"), 1);
        rig.player.set_repeat(RepeatMode::Context);
        rig.plays("b");
        rig.plays("a");
        // The only song of a context follows itself.
        rig.play(&["z"]);
        let z = rig.plays("z");
        rig.until("z again", |s| s.finished_serial > z.finished_serial && s.is_playing() && title(s) == "z" && s.position_ms > 50);
    }

    #[test]
    fn another_release_counts_as_the_song() {
        let rig = Rig::new();
        rig.phone(|f| f.relinked = [("a", "a2"), ("b", "b2")].map(|(x, y)| (format!("spotify:track:{x}"), format!("spotify:track:{y}"))).into());
        rig.play(&["a", "b", "c"]);
        let a = rig.plays("a");
        assert_eq!(a.now_playing.as_ref().unwrap().uri, "spotify:track:a");
        assert_eq!(rig.plays("b").context_index, 1);
        assert_eq!(rig.plays("c").context_index, 2);
        assert_eq!(rig.log().iter().filter(|l| l.starts_with("play")).count(), 1);
    }

    #[test]
    fn the_volume_has_its_finest_steps_where_it_is_quiet() {
        assert_eq!([0., 0.01, 0.05, 0.1, 0.25, 0.5, 1.].map(percent), [0, 1, 3, 6, 19, 44, 100]);
        for p in 0..=100 {
            assert_eq!(percent(slider(p)), p, "what a phone sets stays");
        }
        assert_eq!((gain(0.), gain(1.)), (0., 1.));
        for (p, measured) in [(1, 9.48e-5), (5, 4.73e-4), (10, 9.26e-4), (25, 2.25e-3), (35, 3.91e-3), (49, 8.99e-3)] {
            let off = 20. * (gain(slider(p)) / gain(slider(49)) / (measured / 8.99e-3f32)).log10();
            assert!(off.abs() < 1.5, "{p} %: {off} dB off");
        }
    }

    #[test]
    fn a_phone_can_pause_skip_and_change_the_volume() {
        let rig = Rig::new();
        rig.play(&["a", "b", "c"]);
        rig.plays("a");
        rig.phone(|f| f.command(&json!({ "command": "pause" })));
        rig.until("the pause", |s| s.paused && !s.playing);
        rig.phone(|f| f.command(&json!({ "command": "play" })));
        rig.plays("a");
        std::thread::sleep(Duration::from_millis(1100));
        rig.phone(|f| f.out.push(json!({ "type": "volume_changed", "volume": 35 })));
        rig.until("the volume", |s| (s.volume - slider(35)).abs() < 0.001);
        rig.player.seek_ms(0);
        // Soloist would go on to its autoplay, the queue here knows better.
        let rig = Rig::new();
        rig.play(&["a", "b", "c"]);
        rig.plays("a");
        rig.phone(|f| f.command(&json!({ "command": "skip_next" })));
        rig.plays("b");
    }

    #[test]
    fn music_started_on_a_phone_is_shown_and_ends_when_something_is_chosen_here() {
        let rig = Rig::new();
        rig.until("the connection", |s| s.soloist.status == SoloistStatus::Ready);
        rig.phone(|f| {
            f.context = "spotify:playlist:p".into();
            f.rest = ["n", "o"].map(|n| format!("spotify:track:{n}")).into();
            f.start("spotify:track:m".into());
        });
        let m = rig.plays("m");
        assert_eq!((m.context_uri.as_str(), m.upcoming[0].track.title.as_str()), ("spotify:playlist:p", "n"));
        rig.plays("n");
        rig.player.next();
        rig.plays("o");
        assert!(!rig.log().iter().any(|l| l.starts_with("play") || l.starts_with("add")));
        rig.play(&["a"]);
        assert_eq!(rig.plays("a").context_uri, "x:mix");
    }

    #[test]
    fn another_device_takes_over_and_the_music_comes_back() {
        let rig = Rig::new();
        rig.play(&["a", "b"]);
        rig.plays("a");
        rig.phone(|f| {
            (f.base, f.since, f.inactive) = (f.position(), None, true);
            f.state("paused");
        });
        rig.until("the pause", |s| s.paused);
        rig.player.toggle_pause();
        rig.plays("a");
        // The player shows the song as soon as it has sent the seek, which arrives a moment later.
        rig.until("the seek", |_| rig.count("seek at") > 0);
        assert_eq!((rig.count("activate"), rig.count("play a"), rig.count("seek at")), (2, 2, 1));
    }

    #[test]
    fn a_song_that_cannot_play_says_so() {
        let rig = Rig::new();
        rig.play(&["gone"]);
        let state = rig.until("the error", |s| s.error.is_some());
        assert!(!state.playing && !state.audio_loading);
        rig.play(&["a"]);
        rig.plays("a");
    }

    #[test]
    #[ignore = "plays on a paired Soloist: SOLOIST_PORT is its WebSocket, SOLOIST_SONGS four songs as uri=ms"]
    fn live_soloist() {
        crate::blends::offline();
        let port = std::env::var("SOLOIST_PORT").unwrap().parse().unwrap();
        let songs: Vec<Track> = std::env::var("SOLOIST_SONGS").unwrap().split(' ').enumerate().map(|(i, s)| {
            let (uri, ms) = s.split_once('=').unwrap();
            Track { uri: uri.into(), title: i.to_string(), duration_ms: ms.parse().unwrap(), playable: true, ..Default::default() }
        }).collect();
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let player = Player::spawn_with(rt.block_on(AuthSession::from_default()).unwrap(), Soloist::attached(port));
        let start = Instant::now();
        let until = |what: &str, done: &dyn Fn(&PlayerState) -> bool| {
            let from = Instant::now();
            loop {
                let s = player.snapshot();
                if done(&s) {
                    println!("{:6} {what}: {} ms, song {} at {} of {}, {}", start.elapsed().as_millis(), from.elapsed().as_millis(), title(&s), s.position_ms, s.duration_ms, s.format_label);
                    return;
                }
                assert!(from.elapsed() < Duration::from_secs(12) && s.error.is_none(), "{what}: song {} at {}, {:?}, {:?}", title(&s), s.position_ms, s.error, s.soloist);
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let plays = |what: &str, song: &'static str, from: u64| until(what, &|s| s.is_playing() && !s.audio_loading && title(s) == song && s.position_ms > from);
        until("ready", &|s| s.soloist.status == SoloistStatus::Ready);
        player.set_volume(0.03);
        player.send(PlayerCommand::Restore { label: "Mix".into(), uri: "x:mix".into(), tracks: songs.clone(), index: 0, position_ms: 30_000, volume: 0.03 });
        player.toggle_pause();
        plays("resumed where it was left", "0", 30_000);
        player.seek_ms(songs[0].duration_ms - 8_000);
        plays("went over by itself", "1", 200);
        player.toggle_pause();
        until("paused", &|s| s.paused);
        std::thread::sleep(Duration::from_millis(500));
        player.toggle_pause();
        plays("resumed", "1", 200);
        player.next();
        plays("next", "2", 100);
        player.previous();
        plays("previous", "1", 100);
        // Handed over, then no longer wanted.
        player.seek_ms(songs[1].duration_ms - 8_000);
        std::thread::sleep(Duration::from_millis(1_000));
        player.play_next(songs[3].clone());
        plays("the inserted song", "3", 200);
        player.seek_ms(songs[3].duration_ms - 7_000);
        plays("the queue goes on", "2", 200);
        player.seek_ms(songs[2].duration_ms - 7_000);
        plays("and is in step again", "3", 200);
        player.set_auto_advance(false);
        player.seek_ms(songs[3].duration_ms - 6_000);
        until("the end", &|s| !s.playing);
        std::thread::sleep(Duration::from_millis(1_500));
        assert!(!player.snapshot().playing);
        player.set_volume(0.25);
        std::thread::sleep(Duration::from_millis(300));
    }
}
