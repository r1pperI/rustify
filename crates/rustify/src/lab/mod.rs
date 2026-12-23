//! Dev only, behind the `lab` cargo feature: offline fixtures, the runtime tuner, scripted walks.
use super::*;

pub mod fixture;
mod tune;
#[cfg(test)]
mod walk;
pub use tune::{look, Lab};

/// `RUSTIFY_BENCH` runs a second copy next to the real one, to measure what it costs:
/// `paused`, `playing`, `lyrics` (playing, with the words open) or `moving` (a frame whenever
/// the screen takes one, as while scrolling).
pub fn bench() -> Option<&'static str> {
    static MODE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    MODE.get_or_init(|| std::env::var("RUSTIFY_BENCH").ok()).as_deref()
}
/// The state of a player that is in the middle of a fixture song.
pub fn pretend(ctx: &mut Context, view: &mut View, state: Arc<PlayerState>) -> Arc<PlayerState> {
    let Some(mode) = bench() else { return state };
    match mode {
        "moving" => ctx.request_repaint(),
        "lyrics" => view.pane = Pane::Lyrics,
        _ => {}
    }
    let track = fixture::all_tracks().swap_remove(1);
    let paused = mode == "paused";
    let ms = if paused { 74_000 } else { 60_000 + (ctx.time * 1000.) as u64 % 60_000 };
    Arc::new(PlayerState {
        duration_ms: track.duration_ms,
        now_playing: Some(track),
        playing: true,
        paused,
        position_ms: ms,
        playback_generation: 1,
        ..(*state).clone()
    })
}
