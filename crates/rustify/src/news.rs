//! The version of this build, the welcome after an upgrade and the buttons of such sheets.

use super::*;
use rust_glass::accessibility::Role;
use rustify_core::user_data;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
fn parse_version(raw: &str) -> (u32, u32, u32) {
    let raw = raw.trim().trim_start_matches(['v', 'V']);
    let core = raw.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub(super) fn version_newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

fn unique_suffix() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        ^ (std::process::id() as u128)
}

pub(super) fn update_primary(
    ui: &mut Ui,
    slot: Rect,
    label: &str,
    downloading: bool,
    progress: f32,
    paused: bool,
) -> bool {
    let id = ui.make_id("update-primary");
    let t = ui
        .ctx
        .animate_bool(id.with("collapse"), downloading, Tuning::new(0.32, 1.0))
        .clamp(0., 1.);
    let r = Rect::from_center_size(
        slot.center(),
        vec2(slot.width() + (58. - slot.width()) * t, 58. - 4. * t),
    );
    let response = ui.interact(id, r, Sense::Click);
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(label);
    }
    if response.hovered {
        ui.ctx.cursor = rust_glass::context::Cursor::Pointer;
    }
    let hover = ui
        .ctx
        .animate_bool(id.with("hover"), response.hovered, Tuning::SNAP);
    let press = ui
        .ctx
        .animate_bool(id.with("down"), response.held, Tuning::PRESS);
    let f = ui
        .ctx
        .animate(id.with("progress"), progress, Tuning::new(0.18, 1.0))
        .clamp(0., 1.);
    let a = slot.center();
    let angle = if ui.ctx.theme.reduce_motion {
        0.
    } else {
        ui.ctx.time as f32 * 5.
    };
    if downloading && !paused && progress == 0. && !ui.ctx.theme.reduce_motion {
        ui.ctx.request_repaint();
    }
    let body = r.shrink(press * 1.5);
    let theme = css::active();
    let op = theme.button_opacity.unwrap_or(1.0);
    let fg = theme.button_active_color.unwrap_or(Color::WHITE).fade(op);
    {
        let mut p = ui.painter();
        if t < 0.98 {
            let default_base = Color::hex(0x4f95ff).lerp(Color::hex(0x6cb2ff), hover);
            let default_bottom = Color::hex(0x2f70f2).lerp(Color::hex(0x4e92ff), hover);
            let base = theme
                .button_active_bg
                .map(|c| c.lerp(Color::white(c.a), hover * 0.14))
                .unwrap_or(default_base)
                .fade(op);
            let bottom = theme
                .button_active_bg_bottom
                .or(theme.button_active_bg)
                .map(|c| c.lerp(Color::white(c.a), hover * 0.14))
                .unwrap_or(default_bottom)
                .fade(op);
            let glow = theme
                .button_active_bg
                .unwrap_or(Color::hex(0x3f7dff))
                .fade((0.28 + 0.12 * hover) * (1. - t) * op);
            let border = theme
                .button_border
                .unwrap_or_else(|| Color::white(0.18 * (1. - t)))
                .fade(op);
            p.shadow(body, button_corner(), 15., glow);
            p.gradient(body, button_corner(), base, bottom, vec2(0.15, 1.));
            p.stroke(body, button_corner(), 1., border);
        }
        if t > 0.01 {
            let c = Color::white(t);
            let track = Color::white(0.20 * t);
            p.arc(a, 18., 3.4, 0., std::f32::consts::TAU, track, track);
            if downloading && progress == 0. && !paused {
                p.arc(a, 18., 3.4, angle, 1.5, Color::TRANSPARENT, c);
            } else {
                p.arc(
                    a,
                    18.,
                    3.4,
                    -std::f32::consts::FRAC_PI_2,
                    f * std::f32::consts::TAU,
                    c,
                    c,
                );
                let icon = if paused { Icon::Play } else { Icon::Pause };
                p.icon(a, 16., icon, c);
            }
        }
    }
    if t < 0.6 {
        let alpha = ((0.6 - t) / 0.6).clamp(0., 1.);
        center(ui, body, label, 18., Weight::Bold, fg.fade(alpha));
    }
    ui.focus_ring(id, r, button_corner());
    response.clicked()
}

pub(super) fn update_secondary(ui: &mut Ui, slot: Rect, label: &str) -> bool {
    let id = ui.make_id("update-secondary");
    let response = ui.interact(id, slot, Sense::Click);
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, Role::Button, slot) {
        n.label(label);
    }
    if response.hovered {
        ui.ctx.cursor = rust_glass::context::Cursor::Pointer;
    }
    let hover = ui
        .ctx
        .animate_bool(id.with("hover"), response.hovered, Tuning::SNAP);
    let press = ui
        .ctx
        .animate_bool(id.with("down"), response.held, Tuning::PRESS);
    let body = slot.shrink(press * 1.5);
    let theme = css::active();
    let op = theme.button_opacity.unwrap_or(1.0);
    let base_top = theme
        .button_bg
        .unwrap_or_else(|| Color::white(0.13 + 0.07 * hover));
    let base_bottom = theme
        .button_bg_bottom
        .or(theme.button_bg)
        .unwrap_or_else(|| Color::white(0.085 + 0.06 * hover));
    let (top, bottom) = if let Some(hov) = theme.button_hover_bg {
        (base_top.lerp(hov, hover), base_bottom.lerp(hov, hover))
    } else {
        (base_top, base_bottom)
    };
    let border = theme
        .button_border
        .unwrap_or_else(|| Color::white(0.10 + 0.08 * hover))
        .fade(op);
    let fg = theme
        .button_color
        .unwrap_or_else(|| Color::WHITE.fade(0.94))
        .fade(op);
    let mut p = ui.painter();
    p.gradient(
        body,
        button_corner(),
        top.fade(op),
        bottom.fade(op),
        vec2(0.15, 1.),
    );
    p.stroke(body, button_corner(), 1., border);
    drop(p);
    center(ui, body, label, 17., Weight::Bold, fg);
    ui.focus_ring(id, slot, button_corner());
    response.clicked()
}

// Keep the short in-app list available offline, including for manual upgrades.
fn highlights() -> impl Iterator<Item = &'static str> {
    include_str!("../../../RELEASE_NOTES.md")
        .lines()
        .skip_while(|line| *line != "## What’s new")
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .filter_map(|line| line.strip_prefix("- "))
        .filter(|line| cfg!(windows) || !line.starts_with("Windows:"))
        .take(3)
}

fn pending_news(dir: &Path, current: &str) -> bool {
    let path = dir.join("last-version");
    match fs::read_to_string(&path) {
        Ok(old) => version_newer(current, &old),
        // Versions through 0.1.2 saved preferences but no version marker.
        Err(_) if dir.join("interface.json").is_file() || dir.join("prefs.json").is_file() => true,
        Err(_) => {
            remember_version(dir, current);
            false
        }
    }
}

fn remember_version(dir: &Path, current: &str) {
    let tmp = dir.join(format!("last-version.{}.tmp", unique_suffix()));
    if fs::create_dir_all(dir)
        .and_then(|_| fs::write(&tmp, current))
        .and_then(|_| fs::rename(&tmp, dir.join("last-version")))
        .is_err()
    {
        let _ = fs::remove_file(tmp);
    }
}

#[derive(Default)]
pub(super) struct News {
    opened: Option<f64>,
    closing: Option<f64>,
    pending: Option<PathBuf>,
}

impl News {
    pub fn startup() -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        let dir = user_data::data_dir();
        pending_news(&dir, CURRENT_VERSION).then_some(Self {
            pending: Some(dir),
            ..Self::default()
        })
    }

    pub fn visible(&self) -> bool {
        self.opened.is_some()
    }

    pub fn show(&mut self, ctx: &mut Context) -> bool {
        let now = ctx.time;
        let open = *self.opened.get_or_insert(now);
        let t = if ctx.theme.reduce_motion {
            if self.closing.is_some() {
                return true;
            }
            1.
        } else if let Some(start) = self.closing {
            1. - stage::phase(now, start, 0.18)
        } else {
            stage::phase(now, open, 0.36)
        };
        if self.closing.is_some() && t <= 0.001 {
            return true;
        }
        if t < 1. || self.closing.is_some() {
            ctx.request_repaint();
        }
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("news-scrim"), Order::Modal);
        let top = if cfg!(windows) { 36. } else { 0. };
        let body = sub(screen, 0., top, screen.width(), screen.height() - top);
        ctx.interact(Id::new("news-block"), body, screen, layer, Sense::Click);
        let blur = !ctx.theme.reduce_motion && ctx.quality != Quality::Low;
        let mut p = ctx.painter(layer, screen);
        if blur && t > 0.01 {
            p.blur(body, 0., 6. * t);
        }
        p.fill(body, 0., Color::black(0.42 * t));
        drop(p);
        let mut done = ctx.input.take_key(Key::Escape)
            || ctx.input.take_key(Key::Enter)
            || ctx.input.take_key(Key::Space);
        welcome_panel("updated", screen, t, 0.)
            .order(Order::Popup)
            .show(ctx, |ui| {
                let a = ui.available();
                welcome_header(
                    ui,
                    tr("Rustify updated"),
                    &tf("What’s new in {version}", &[("version", CURRENT_VERSION)]),
                    t,
                    false,
                );
                let first = 201. - (highlights().count() as f32 - 1.) * 20.;
                for (i, line) in highlights().enumerate() {
                    let y = first + i as f32 * 40.;
                    ui.painter()
                        .icon(sub(a, 22., y, 24., 32.).center(), 17., Icon::Check, accent_color());
                    text(
                        ui,
                        sub(a, 56., y, a.width() - 62., 32.),
                        line,
                        15.,
                        Weight::Medium,
                        WHITE,
                    );
                }
                done |= update_primary(
                    ui,
                    sub(a, 0., 306., a.width(), 58.),
                    tr("OK"),
                    false,
                    0.,
                    false,
                );
            });
        if t >= 0.95 || done {
            if let Some(dir) = self.pending.take() {
                remember_version(&dir, CURRENT_VERSION);
            }
        }
        if done {
            self.closing.get_or_insert(now);
            ctx.request_repaint();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_once_after_upgrade_only() {
        let dir = std::env::temp_dir().join(format!("rustify-news-{}", unique_suffix()));
        assert!(!pending_news(&dir, "0.1.2"));
        assert!(pending_news(&dir, "0.1.3"));
        assert_eq!(
            fs::read_to_string(dir.join("last-version")).unwrap(),
            "0.1.2"
        );
        remember_version(&dir, "0.1.3");
        assert!(!pending_news(&dir, "0.1.3"));
        assert!(!pending_news(&dir, "0.1.2"));
        assert!(!pending_news(&dir, "0.1.3"));
        fs::remove_file(dir.join("last-version")).unwrap();
        fs::write(dir.join("interface.json"), "{}").unwrap();
        assert!(pending_news(&dir, CURRENT_VERSION));
        remember_version(&dir, CURRENT_VERSION);
        assert!(!pending_news(&dir, CURRENT_VERSION));
        fs::remove_dir_all(dir).unwrap();
        assert!(include_str!("../../../RELEASE_NOTES.md")
            .starts_with(&format!("# Rustify {CURRENT_VERSION}")));
        assert!((1..=3).contains(&highlights().count()));
        // Each gets a single line of the window and is drawn as it is.
        assert!(highlights().all(|line| line.chars().count() <= 48 && !line.contains(['*', '[', '`'])));
    }

    #[test]
    fn compares_versions() {
        assert!(version_newer("v0.2.0", "0.1.0"));
        assert!(version_newer("0.2.10", "0.2.9"));
        assert!(!version_newer("v0.2.0", "0.2.0"));
        assert!(!version_newer("0.1.9", "0.2.0"));
        assert_eq!(parse_version("v1.2.3-beta"), (1, 2, 3));
    }
}
