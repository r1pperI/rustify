//! Setting up Spotify Soloist, which plays the music: its program, the listener's key and the
//! device that is chosen once in a Spotify app.
use super::*;
use rustify_core::soloist::{self, ApiKey};
use rustify_core::soloist_install::{self, Failure};
use rustify_player::{SoloistInfo, SoloistStatus as S};
use std::path::Path;

/// Soloist's builds run for 90 days. Rustify gets a new one this many days before the end.
const WARN_DAYS: u32 = 14;

#[derive(Default)]
pub struct Form {
    program: Option<PathBuf>,
    saved: bool,
    /// Percent of a download that runs.
    pub loading: Option<u32>,
    /// A new build was put in place while music played. It starts at the next pause.
    fresh: bool,
    /// Rustify has looked for a new build by itself since it started.
    renewed: bool,
    /// Waits for the text on the clipboard.
    pasting: bool,
    /// The listener wants to know whether the account has Premium by now.
    pub asked: bool,
    problem: Option<&'static str>,
}

fn status_text(info: &SoloistInfo) -> &'static str {
    match info.status {
        S::Off | S::NoProgram => tr("Rustify plays music through Spotify Soloist, Spotify’s own player. Press Install and Rustify gets it from Spotify. By using Soloist you accept Spotify’s Terms of Use."),
        S::NoKey => tr("Press Get a key, sign in on Spotify’s site with your Premium account, create a key and copy it. Then come back and press Paste. Windows encrypts the key for your account."),
        S::Starting => tr("Soloist is starting…"),
        S::Pairing => tr("One last step. Open Spotify on your phone in the same network, play a song, tap the devices icon and choose Rustify. If Windows asks about network access for Soloist, allow it."),
        S::Ready => tr("Soloist is ready."),
        S::Expired => tr("This version of Soloist has expired. Press Update to get a new one from Spotify."),
        S::Failed => tr("Soloist doesn’t start. Check the program and the key, then try again."),
    }
}

/// Whether an account with this plan can’t have a key. Of a plan Rustify doesn’t know, Spotify’s
/// site tells the listener.
fn without_premium(plan: &str) -> bool {
    ["free", "open"].iter().any(|p| plan.eq_ignore_ascii_case(p))
}

/// Two controls next to each other at the end of a line.
fn halves(a: Rect) -> [Rect; 2] {
    let w = (a.width() - 8.) * 0.5;
    [sub(a, 0., 0., w, a.height()), sub(a, w + 8., 0., w, a.height())]
}

impl Desk {
    /// Hands the player what is set up. `restart` after a new program or key.
    pub fn start_soloist(&mut self, restart: bool) {
        let form = &mut self.v.soloist;
        form.program = soloist::find_program(&self.prefs.soloist_path);
        form.saved = soloist::has_key();
        if let Some(program) = form.program.as_ref().filter(|_| !restart) {
            soloist_install::clean_up(program);
        }
        self.player.send(PlayerCommand::SetSoloist { program: form.program.clone(), restart });
    }
    pub fn soloist_picked(&mut self, path: String) {
        if !soloist::is_program(Path::new(&path)) {
            self.v.soloist.problem = Some("Choose the file soloist.exe from the unpacked folder.");
            return;
        }
        self.v.soloist.problem = None;
        self.prefs.soloist_path = path;
        self.save();
        self.start_soloist(true)
    }
    fn install_soloist(&mut self) {
        let form = &mut self.v.soloist;
        if form.loading.is_none() {
            (form.loading, form.problem) = (Some(0), None);
            self.jobs.install_soloist(form.program.clone());
        }
    }
    pub fn soloist_installed(&mut self, result: Result<PathBuf, Failure>) {
        let form = &mut self.v.soloist;
        form.loading = None;
        form.problem = match result {
            Ok(_) => None,
            Err(Failure::Download) => Some("Soloist couldn’t be downloaded. Check the internet connection and try again."),
            Err(Failure::NotGenuine) => Some("The download doesn’t have Spotify’s signature, so Rustify didn’t install it. Try again later."),
            Err(Failure::Folder) => Some("Soloist couldn’t be saved to its folder. Check the free space and try again."),
            Err(Failure::Unsupported) => Some("Spotify has no Soloist for this computer."),
        };
        form.fresh |= form.problem.is_none();
    }
    /// Starts a new build when no music plays, and gets one before the old one expires.
    pub fn soloist_tick(&mut self, ctx: &mut Context) {
        let (info, quiet) = (&self.local.soloist, !self.local.is_playing() && !self.local.audio_loading);
        let old = info.status == S::Expired || info.days_left.is_some_and(|d| d <= WARN_DAYS);
        let form = &mut self.v.soloist;
        if form.loading.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200))
        } else if form.fresh && quiet {
            form.fresh = false;
            self.start_soloist(true)
        } else if old && !form.renewed && !cfg!(test) {
            form.renewed = true;
            self.install_soloist()
        }
    }
    fn save_soloist_key(&mut self, mut text: String) {
        let form = &mut self.v.soloist;
        let key = ApiKey::new(&text);
        soloist::wipe(&mut text);
        form.problem = match key.map(|k| soloist::save_key(&k)) {
            None => Some("This is not a Soloist key. Copy it once more."),
            Some(Err(_)) => Some("Windows couldn’t store the key. Try again."),
            Some(Ok(())) => None,
        };
        if form.problem.is_none() {
            self.start_soloist(true)
        }
    }
    /// Whether Home asks to finish the setup.
    pub fn soloist_needed(&self) -> bool {
        let info = &self.local.soloist;
        match info.status {
            S::NoProgram | S::NoKey | S::Pairing | S::Expired | S::Failed => true,
            // Only when Rustify couldn’t do it alone.
            S::Ready => info.days_left.is_some_and(|d| d <= WARN_DAYS) && self.v.soloist.problem.is_some(),
            S::Off | S::Starting => false,
        }
    }
    /// Whether the setup would end at the key, which only an account with Premium gets.
    pub fn no_premium(&self) -> bool {
        without_premium(&self.v.plan) && !self.v.soloist.saved
    }
    fn premium_note(&mut self, ui: &mut Ui) {
        section_title(ui, tr("Spotify’s music needs Premium"));
        para(ui, tr("Spotify lets other apps play its music only to Premium subscribers. The music files on your computer play without it. If you subscribe, press Check again."));
        ui.space(6.);
        let a = row(ui, 40.);
        let [files, again] = [tr("Play my files"), tr("Check again")];
        let [w, v] = [files, again].map(|s| ui.ctx.measure(s, 14., Weight::Semibold).x + 40.);
        if pill(ui, "premium-files", sub(a, 0., 0., w, 40.), files, None, true) {
            self.go(Route::Files)
        }
        if pill(ui, "premium-again", sub(a, w + 8., 0., v, 40.), again, None, false) && !self.v.soloist.asked {
            self.v.soloist.asked = true;
            self.jobs.account()
        }
        ui.space(12.)
    }
    pub fn soloist_setup(&mut self, ui: &mut Ui) {
        if self.no_premium() {
            return self.premium_note(ui);
        }
        let info = self.local.soloist.clone();
        section_title(ui, "Spotify Soloist");
        para(ui, status_text(&info));
        if let Some(days) = info.days_left.filter(|d| *d <= WARN_DAYS && info.status != S::Expired) {
            para(ui, &tf("This version of Soloist stops working in {days} days. Press Update to get a new one from Spotify.", &[("days", &days.to_string())]));
        }
        if self.v.soloist.fresh {
            para(ui, tr("The new version starts when the music stops."));
        }
        if let Some(problem) = self.v.soloist.problem {
            para(ui, tr(problem));
        }
        ui.space(6.);

        let ready = info.status == S::Ready;
        let step = |n: u32, s: &str| if ready { s.to_owned() } else { format!("{n}.  {s}") };
        let missing = self.v.soloist.program.is_none();
        let name = if missing || info.version.is_empty() { tr("Soloist program").into() } else { tf("Soloist {version}", &[("version", &info.version)]) };
        let a = self.setting(ui, &step(1, &name));
        let [choose, get] = halves(a);
        if let Some(percent) = self.v.soloist.loading {
            center(ui, a, &tf("Downloading… {percent}%", &[("percent", &percent.to_string())]), 14., Weight::Medium, MUTED);
        } else {
            let old = info.status == S::Expired || info.days_left.is_some_and(|d| d <= WARN_DAYS);
            if pill(ui, "soloist-choose", choose, tr("Choose…"), None, false) {
                self.jobs.pick_soloist()
            }
            if pill(ui, "soloist-install", get, if missing { tr("Install") } else { tr("Update") }, None, missing || old) {
                self.install_soloist()
            }
        }

        let key = if self.v.soloist.saved { tr("Soloist key is stored") } else { tr("Soloist key") };
        let [left, right] = halves(self.setting(ui, &step(2, key)));
        if self.v.soloist.saved {
            if pill(ui, "soloist-forget", right, tr("Remove"), None, false) {
                self.v.soloist.problem = soloist::remove_key().is_err().then_some("The key couldn’t be removed. Try again.");
                self.start_soloist(true)
            }
            if info.status == S::Failed && pill(ui, "soloist-again", left, tr("Try again"), None, true) {
                self.start_soloist(true)
            }
        } else {
            if let Some(text) = self.v.soloist.pasting.then(|| ui.ctx.clipboard_text.take()).flatten() {
                self.v.soloist.pasting = false;
                self.save_soloist_key(text);
            }
            if pill(ui, "soloist-paste", right, tr("Paste"), None, !missing) {
                self.v.soloist.pasting = true;
                ui.ctx.host_commands.push(HostCommand::ReadClipboard)
            }
            if pill(ui, "soloist-get", left, tr("Get a key"), None, false) {
                ui.ctx.host_commands.push(HostCommand::OpenUrl(soloist::KEY_PAGE.into()))
            }
        }
        if !ready {
            let a = self.setting(ui, &step(3, tr("Choose Rustify in the Spotify app")));
            if info.status == S::Pairing {
                center(ui, a, tr("Waiting for Spotify…"), 14., Weight::Medium, MUTED);
            }
        }
        ui.space(12.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plan_known_to_be_free_hides_the_setup() {
        assert!(["free", "FREE", "Open"].iter().all(|p| without_premium(p)));
        assert!(["", "premium", "PREMIUM", "family", "student"].iter().all(|p| !without_premium(p)));
    }

    #[test]
    fn every_status_says_what_to_do() {
        let of = |status| status_text(&SoloistInfo { status, ..Default::default() });
        let all = [S::NoProgram, S::NoKey, S::Starting, S::Pairing, S::Ready, S::Expired, S::Failed].map(of);
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
    }
}
