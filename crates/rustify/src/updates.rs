//! Offers a new version of Rustify: a card over the page and a line in the settings. One press
//! gets it, puts it in place and restarts Rustify.
use super::*;
use rustify_core::{soloist_install::Failure, update::{self, Release, Swapped}};

const FIRST: Duration = Duration::from_secs(12);
const AGAIN: Duration = Duration::from_secs(6 * 60 * 60);
const CARD: Vec2 = vec2(372., 112.);

#[derive(Default)]
pub struct Updates {
    next: Option<Instant>,
    checking: bool,
    /// The listener asked, so an answer without a new version is shown too.
    asked: bool,
    offer: Option<Release>,
    /// The card is closed until the next start.
    later: bool,
    /// Percent of a download that runs.
    loading: Option<u32>,
    note: Option<&'static str>,
    /// The new version waits for this one to close.
    pub leaving: bool,
}

impl Updates {
    pub fn found(&mut self, result: Result<Option<Release>, Failure>) {
        self.checking = false;
        let asked = std::mem::take(&mut self.asked);
        let newer = |r: &Release| news::version_newer(&r.version, news::CURRENT_VERSION);
        match result {
            Ok(Some(r)) if newer(&r) => {
                self.later &= self.offer.as_ref().is_some_and(|o| o.version == r.version);
                self.offer = Some(r);
                self.note = None
            }
            Ok(_) if asked => self.note = Some("Rustify is up to date."),
            Err(_) if asked => self.note = Some("Couldn’t check for updates. Try again later."),
            _ => (),
        }
    }
    pub fn progress(&mut self, percent: u32) {
        self.loading = Some(percent)
    }
    fn failed(&mut self, why: Failure) {
        self.loading = None;
        self.later = false;
        self.note = Some(match why {
            Failure::Download => "The update couldn’t be downloaded. Check the internet connection and try again.",
            Failure::NotGenuine => "The download is damaged, so Rustify didn’t install it. Try again later.",
            Failure::Folder | Failure::Unsupported => "Rustify can’t replace itself in its folder. Get the new version from the download page.",
        })
    }
    fn line(&self) -> Option<String> {
        if self.loading.is_some() {
            return Some(tr("Rustify restarts by itself in a moment.").into());
        }
        self.note.map(|n| tr(n).into())
    }
}

impl Desk {
    pub fn updates_tick(&mut self) {
        let now = Instant::now();
        let u = &mut self.updates;
        let next = *u.next.get_or_insert(now + FIRST);
        if now >= next && !cfg!(test) {
            update::clean_up();
            self.look_for_update(false)
        }
    }
    fn look_for_update(&mut self, asked: bool) {
        let u = &mut self.updates;
        u.asked |= asked;
        u.next = Some(Instant::now() + AGAIN);
        if !u.checking && u.loading.is_none() {
            u.checking = true;
            self.jobs.look_for_update()
        }
    }
    pub fn update_ready(&mut self, ctx: &mut Context, result: Result<Swapped, Failure>) {
        match result.and_then(|s| s.start().map_err(|_| Failure::Folder)) {
            Ok(()) => {
                self.updates.leaving = true;
                ctx.host_commands.push(HostCommand::Close)
            }
            Err(why) => self.updates.failed(why),
        }
    }
    fn get_update(&mut self, ctx: &mut Context) {
        let u = &mut self.updates;
        let Some(release) = u.offer.clone().filter(|_| u.loading.is_none()) else { return };
        if !cfg!(windows) {
            return ctx.host_commands.push(HostCommand::OpenUrl(update::PAGE.into()));
        }
        (u.loading, u.note) = (Some(0), None);
        self.jobs.get_update(release)
    }
    /// Update, or how far it is, and the page for doing it by hand after a failure.
    fn update_button(&mut self, ui: &mut Ui, a: Rect) {
        if let Some(percent) = self.updates.loading {
            ui.ctx.request_repaint_after(Duration::from_millis(200));
            center(ui, a, &tf("Downloading… {percent}%", &[("percent", &percent.to_string())]), 14., Weight::Medium, MUTED);
        } else if pill(ui, "get-update", a, tr("Update"), Some(Icon::Download), true) {
            self.get_update(ui.ctx)
        }
    }
    /// The card, in the corner of the page above the player.
    pub fn update_card(&mut self, ctx: &mut Context) {
        let u = &self.updates;
        let shown = u.offer.is_some() && !u.later && !self.v.expanded && self.route != Route::Settings;
        let t = ctx.animate_bool(Id::new("update-card"), shown, Tuning::SMOOTH).clamp(0., 1.);
        let Some(version) = u.offer.as_ref().filter(|_| t > 0.004).map(|o| o.version.clone()) else { return };
        let line = u.line().unwrap_or_else(|| tr("One press, and Rustify gets it and restarts.").into());
        let page = self.v.page_area;
        let line = ctx.text.layout(&line, &TextStyle::new(13.).wrap(CARD.x - 32.));
        let size = vec2(CARD.x.min(page.width()), CARD.y + line.size.y - 16.);
        let bottom = self.v.floating[0].top().min(page.bottom());
        let a = Rect::from_min_size(vec2(page.right() - size.x, bottom - size.y - 14. + 16. * (1. - t)), size);
        if ctx.input.pointer.is_some_and(|p| a.contains(p)) {
            // The songs below the card have menus of their own.
            self.v.right_targets.clear();
        }
        let mut face = ctx.theme.thick;
        if css::flat() {
            face = Material { tint: Some(Color::hex(0x303030)), ..Material::REGULAR };
        }
        Panel::new("update-card", a).order(Order::Popover).padding(0.).corner(if css::fluent() { 8. } else { 14. }).material(face).presence(t).show(ctx, |ui| {
            let w = a.width();
            if css::flat() {
                ui.painter().stroke(a, if css::fluent() { 8. } else { 14. }, 1., Color::white(0.1))
            }
            text(ui, sub(a, 16., 12., w - 64., 24.), &tf("Rustify {version} is available", &[("version", &version)]), 15., Weight::Semibold, WHITE);
            ui.painter().text(vec2(a.left() + 16., a.top() + 38.), &line, muted_color());
            let y = a.height() - 48.;
            let buttons = sub(a, 16., y, w - 32., 36.);
            let half = (buttons.width() - 8.) * 0.5;
            self.update_button(ui, sub(buttons, half + 8., 0., half, 36.));
            if self.updates.loading.is_none() {
                let failed = self.updates.note.is_some();
                let (key, label) = if failed { ("update-page", tr("Download page")) } else { ("update-later", tr("Later")) };
                if pill(ui, key, sub(buttons, 0., 0., half, 36.), label, None, false) {
                    if failed {
                        ui.ctx.host_commands.push(HostCommand::OpenUrl(update::PAGE.into()))
                    } else {
                        self.updates.later = true
                    }
                }
                if failed && icon(ui, "update-close", sub(a, w - 44., 8., 32., 32.), Icon::Close, tr("Close"), false) {
                    self.updates.later = true
                }
            }
        });
    }
    /// The line in the settings.
    pub fn update_setting(&mut self, ui: &mut Ui) {
        let u = &self.updates;
        let label = match &u.offer {
            Some(r) => tf("Rustify {version} is available", &[("version", &r.version)]),
            None if u.checking => tr("Checking for updates…").into(),
            None => tr("Updates").into(),
        };
        let line = u.line();
        let offered = u.offer.is_some();
        let a = self.setting(ui, &label);
        if offered {
            self.update_button(ui, a)
        } else if pill(ui, "check-update", a, tr("Check for updates"), None, false) {
            self.updates.note = None;
            self.look_for_update(true)
        }
        if let Some(line) = line {
            para(ui, &line)
        }
    }
    /// Pretends that there is a new version, for a look at the card.
    #[cfg(test)]
    pub fn pretend_update(&mut self, json: &[u8]) {
        self.updates.found(Ok(update::parse(json).flatten()))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        let json = format!(r#"{{"tag_name":"v{version}","assets":[{{"name":"Rustify-{version}-windows-x86_64.exe","size":3,"digest":"sha256:00","browser_download_url":"https://github.com/r1pperI/rustify/releases/download/v{version}/Rustify-{version}-windows-x86_64.exe"}}]}}"#);
        update::parse(json.as_bytes()).flatten().unwrap()
    }

    #[test]
    fn only_a_newer_version_is_offered_and_later_lasts_until_the_next_one() {
        let mut u = Updates::default();
        u.found(Ok(Some(release(news::CURRENT_VERSION))));
        u.found(Err(Failure::Download));
        assert!(u.offer.is_none() && u.note.is_none(), "quiet when nobody asked");
        u.asked = true;
        u.found(Ok(None));
        assert_eq!(u.note, Some("Rustify is up to date."));
        u.found(Ok(Some(release("999.0.0"))));
        assert!(u.offer.is_some() && u.note.is_none());
        u.later = true;
        u.found(Ok(Some(release("999.0.0"))));
        assert!(u.later);
        u.found(Ok(Some(release("999.0.1"))));
        assert!(!u.later);
    }
}
