//! Setting up Spotify Soloist, which plays the music: its program, the listener's key and the
//! device that is chosen once in a Spotify app.
use super::*;
use rustify_core::soloist::{self, ApiKey};
use rustify_player::{SoloistInfo, SoloistStatus as S};
use std::path::Path;

/// Soloist's builds run for 90 days. The listener hears of the end this many days before.
const WARN_DAYS: u32 = 14;

#[derive(Default)]
pub struct Form {
    /// What is typed into the field for the key. Wiped as soon as it is stored.
    key: String,
    program: Option<PathBuf>,
    saved: bool,
    problem: Option<&'static str>,
}

fn status_text(info: &SoloistInfo) -> &'static str {
    match info.status {
        S::Off | S::NoProgram => tr("Rustify plays music through Spotify Soloist, Spotify’s own player. Download it, unpack it to any folder and choose soloist.exe."),
        S::NoKey => tr("Create a Soloist key on Spotify’s site and paste it here. Windows encrypts it for your account."),
        S::Starting => tr("Soloist is starting…"),
        S::Pairing => tr("One last step. Open Spotify on your phone in the same network, play a song, tap the devices icon and choose Rustify. If Windows asks about network access for Soloist, allow it."),
        S::Ready => tr("Soloist is ready."),
        S::Expired => tr("This version of Soloist has expired. Download a new one and choose it here."),
        S::Failed => tr("Soloist doesn’t start. Check the program and the key, then try again."),
    }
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
        self.player.send(PlayerCommand::SetSoloist { program: form.program.clone(), restart });
    }
    pub fn soloist_picked(&mut self, path: String) {
        let exe = Path::new(&path).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !exe {
            self.v.soloist.problem = Some("Choose the file soloist.exe from the unpacked folder.");
            return;
        }
        self.v.soloist.problem = None;
        self.prefs.soloist_path = path;
        self.save();
        self.start_soloist(true)
    }
    fn save_soloist_key(&mut self) {
        let form = &mut self.v.soloist;
        let key = ApiKey::new(&form.key);
        soloist::wipe(&mut form.key);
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
            S::Ready => info.days_left.is_some_and(|d| d <= WARN_DAYS),
            S::Off | S::Starting => false,
        }
    }
    pub fn soloist_setup(&mut self, ui: &mut Ui) {
        let info = self.local.soloist.clone();
        section_title(ui, "Spotify Soloist");
        para(ui, status_text(&info));
        if let Some(days) = info.days_left.filter(|d| *d <= WARN_DAYS && info.status != S::Expired) {
            para(ui, &tf("This version of Soloist stops working in {days} days. Download a new one and choose it here.", &[("days", &days.to_string())]));
        }
        if let Some(problem) = self.v.soloist.problem {
            para(ui, tr(problem));
        }
        ui.space(6.);

        let name = if self.v.soloist.program.is_some() && !info.version.is_empty() {
            tf("Soloist {version}", &[("version", &info.version)])
        } else {
            tr("Soloist program").into()
        };
        let [choose, download] = halves(self.setting(ui, &name));
        let missing = self.v.soloist.program.is_none();
        if pill(ui, "soloist-choose", choose, tr("Choose…"), None, missing) {
            self.jobs.pick_soloist()
        }
        if pill(ui, "soloist-download", download, tr("Download"), None, false) {
            ui.ctx.host_commands.push(HostCommand::OpenUrl(soloist::DOWNLOAD_PAGE.into()))
        }

        let [left, right] = halves(self.setting(ui, if self.v.soloist.saved { tr("Soloist key is stored") } else { tr("Soloist key") }));
        if self.v.soloist.saved {
            if pill(ui, "soloist-forget", right, tr("Remove"), None, false) {
                self.v.soloist.problem = soloist::remove_key().is_err().then_some("The key couldn’t be removed. Try again.");
                self.start_soloist(true)
            }
            if info.status == S::Failed && pill(ui, "soloist-again", left, tr("Try again"), None, true) {
                self.start_soloist(true)
            }
        } else {
            if pill(ui, "soloist-get", right, tr("Get a key"), None, false) {
                ui.ctx.host_commands.push(HostCommand::OpenUrl(soloist::KEY_PAGE.into()))
            }
            let a = row(ui, 40.);
            let w = (ui.ctx.measure(tr("Save"), 14., Weight::Semibold).x + 40.).max(90.);
            let enter = ui.ctx.input.keys.iter().any(|(k, _)| *k == Key::Enter);
            let field = ui.in_rect("soloist-key", sub(a, 0., 0., a.width() - w - 8., 40.), |ui| {
                let width = ui.available_width();
                ui.add(TextEdit::new(&mut self.v.soloist.key).password().hint(tr("Paste the key")).width(width))
            });
            self.v.editing |= field.focused;
            let filled = !self.v.soloist.key.trim().is_empty();
            let save = pill(ui, "soloist-save", sub(a, a.width() - w, 0., w, 40.), tr("Save"), None, filled);
            if filled && (save || enter && field.focused) {
                self.save_soloist_key()
            }
        }
        ui.space(12.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_says_what_to_do() {
        let of = |status| status_text(&SoloistInfo { status, ..Default::default() });
        let all = [S::NoProgram, S::NoKey, S::Starting, S::Pairing, S::Ready, S::Expired, S::Failed].map(of);
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
    }
}
