//! The choice between the versions of the interface, on the first start and in Settings.
use super::*;

/// A version in a few strokes.
fn preview(ui: &mut Ui, a: Rect, skin: Skin) {
    let k = a.width() / 100.;
    let at = |x: f32, y: f32, w: f32, h: f32| sub(a, x * k, y * k, w * k, h * k);
    let line = Color::white(0.32);
    let mut p = ui.painter();
    match skin {
        Skin::Rustify => {
            let (night, item, accent) = (Color::hex(css::NIGHT), Color::hex(0x24242a), Color::hex(css::ORANGE));
            p.fill(a, 6., night);
            p.fill(at(3., 3., 5., 5.), Corner::Capsule, accent);
            p.fill(at(10., 4.5, 9., 2.), 1., Color::WHITE);
            p.fill(at(2., 11., 20., 5.5), 1.5, item);
            p.fill(at(1., 12., 0.8, 3.5), 0.5, accent);
            for n in 0..5 {
                p.fill(at(4., 12.2 + n as f32 * 7., 3.2, 3.2), 1., if n == 0 { accent } else { Color::white(0.24) });
                p.fill(at(10., 13.1 + n as f32 * 7., 9., 1.4), 1., line);
            }
            p.fill(at(24., 0., 0.4, 48.), 0., Color::white(0.1));
            p.fill(at(28., 3., 34., 4.6), 1.5, item);
            p.gradient(at(28., 11., 68., 18.), 3., Color::hex(0x1a1416), accent.lerp(night, 0.2), vec2(1., 0.));
            p.fill(at(32., 15., 26., 4.), 1., Color::WHITE);
            p.fill(at(32., 22.5, 11., 4.), 1.2, accent);
            for n in 0..5 {
                p.fill(at(28. + n as f32 * 14., 33., 12., 12.), 2., Color::hex([0x6a3a2a, 0x3c4a66, 0x7a5a38, 0x40506a, 0x5a3440][n]));
            }
            p.fill(at(0., 48., 100., 0.4), 0., Color::white(0.1));
            p.fill(at(3., 50.4, 7., 7.), 1.5, accent.lerp(night, 0.3));
            p.fill(at(47.6, 49.8, 4.8, 4.8), Corner::Capsule, accent);
            p.fill(at(34., 56.6, 32., 1.), 0.5, line);
            p.fill(at(34., 56.6, 13., 1.), 0.5, accent);
        }
        Skin::Spotify => {
            let panel = Color::hex(0x121212);
            p.fill(a, 6., Color::hex(0));
            p.fill(at(40., 2.5, 26., 4.), Corner::Capsule, Color::hex(0x2a2a2a));
            p.fill(at(34., 2.5, 4., 4.), Corner::Capsule, Color::hex(0x2a2a2a));
            p.fill(at(2., 9., 20., 40.), 3., panel);
            p.fill(at(24., 9., 74., 40.), 3., panel);
            p.gradient(at(24., 9., 74., 22.), 3., Color::hex(0x3f6db5), panel, vec2(0., 1.));
            p.fill(at(28., 13., 13., 13.), 2., Color::hex(0x8fb4e8));
            p.fill(at(44., 19., 30., 5.), 2., Color::WHITE);
            p.fill(at(28., 29., 5., 5.), Corner::Capsule, Color::hex(0x1ed760));
            for n in 0..3 {
                p.fill(at(28., 37. + n as f32 * 4., 40., 1.4), 1., line);
            }
            for n in 0..5 {
                p.fill(at(4., 12. + n as f32 * 7., 5., 5.), 1.5, Color::hex(0x3a3a3a));
                p.fill(at(11., 13.8 + n as f32 * 7., 8., 1.4), 1., line);
            }
            p.fill(at(36., 55.5, 28., 1.), 1., line);
            p.fill(at(48., 50.7, 3.6, 3.6), Corner::Capsule, Color::WHITE);
            p.fill(at(3., 51., 6., 6.), 1.5, Color::hex(0x8fb4e8));
        }
        Skin::Windows => {
            let (base, page, item) = (Color::hex(css::BASE), Color::hex(0x2b2b2b), Color::hex(0x3a3a3a));
            let accent = css::system_accent();
            p.fill(a, 6., base);
            p.fill(at(34., 2.5, 32., 4.), 1., item);
            p.fill(at(24., 9., 76., 39.), 3., page);
            p.fill(at(2., 11., 20., 6.), 1.5, item);
            p.fill(at(2., 12.5, 0.9, 3.), 0.5, accent);
            for n in 0..5 {
                p.fill(at(4.5, 12.2 + n as f32 * 7., 3.6, 3.6), 1., Color::white(0.24));
                p.fill(at(11., 13.3 + n as f32 * 7., 8., 1.4), 1., line);
            }
            p.fill(at(28., 13., 13., 13.), 2., accent);
            p.fill(at(44., 14., 28., 4.), 1., Color::WHITE);
            p.fill(at(44., 21.5, 12., 4.5), 1., accent);
            p.fill(at(58., 21.5, 12., 4.5), 1., item);
            for n in 0..3 {
                p.fill(at(28., 31. + n as f32 * 5.6, 66., 4.4), 1., Color::white(0.06));
            }
            p.fill(at(2., 50., 96., 0.8), 0.5, line);
            p.fill(at(2., 50., 34., 0.8), 0.5, accent);
            p.fill(at(3., 52.6, 5.4, 5.4), 1., accent);
            p.fill(at(47.5, 52.8, 5., 5.), Corner::Capsule, accent);
            for (n, c) in [Color::white(0.5), Color::white(0.5), Color::white(0.5)].into_iter().enumerate() {
                p.fill(at(86. + n as f32 * 4., 3.8, 1.6, 1.6), 0.5, c);
            }
        }
        Skin::Glass => {
            let glass = Color::white(0.15);
            p.gradient(a, 6., Color::hex(0x6d55b8), Color::hex(0x1b1a3a), vec2(0.4, 1.));
            p.fill(at(3., 4., 22., 51.), 5., glass);
            p.fill(at(30., 7., 13., 13.), 3., Color::hex(0xe7beff));
            p.fill(at(46., 9., 28., 4.), 2., Color::WHITE);
            for n in 0..5 {
                p.fill(at(30., 24. + n as f32 * 4.4, 50., 1.4), 1., line);
                p.fill(at(6., 9. + n as f32 * 8., 5., 5.), 1.5, Color::white(0.24));
                p.fill(at(13., 10.8 + n as f32 * 8., 9., 1.4), 1., line);
            }
            p.fill(at(34., 45., 58., 9.), Corner::Capsule, Color::white(0.24));
            p.fill(at(36., 46.5, 6., 6.), 2., Color::hex(0xe7beff));
            p.fill(at(60., 46.8, 5.4, 5.4), Corner::Capsule, Color::WHITE);
        }
    }
}
/// How many cards are next to each other in `w`.
fn in_line(w: f32) -> usize {
    let n = Skin::ALL.len();
    if n > 3 && w < 640. { n.div_ceil(2) } else { n }
}
/// Width of one card when all of them get `w`.
fn card_width(w: f32) -> f32 {
    let n = in_line(w) as f32;
    (w - 16. * (n - 1.)) / n
}
fn card_height(w: f32) -> f32 {
    (card_width(w) - 24.) * 0.6 + 118.
}
/// How tall [`cards`] are when they get `w`.
pub fn cards_height(w: f32) -> f32 {
    let lines = Skin::ALL.len().div_ceil(in_line(w)) as f32;
    card_height(w) * lines + 16. * (lines - 1.)
}
/// The versions next to each other. Returns the one that was pressed.
pub fn cards(ui: &mut Ui, a: Rect, on: Option<Skin>) -> Option<Skin> {
    let (cols, h1, w) = (in_line(a.width()), card_height(a.width()), card_width(a.width()));
    let mut picked = None;
    for (n, (skin, name)) in Skin::ALL.iter().copied().enumerate() {
        let b = sub(a, (n % cols) as f32 * (w + 16.), (n / cols) as f32 * (h1 + 16.), w, h1);
        let (r, h) = hit(ui, ("skin", n), b, name);
        let t = ui.ctx.animate_bool(r.id.with("on"), on == Some(skin), Tuning::SNAP);
        ui.painter().fill(b, 12., Color::white(0.06 + 0.05 * h));
        ui.painter().stroke(b, 12., 2., accent_color().fade(t.max(h * 0.5)));
        let pic = sub(b, 12., 12., w - 24., (w - 24.) * 0.6);
        preview(ui, pic, skin);
        let what = match skin {
            Skin::Rustify => tr("The look of Rustify itself, in black and orange."),
            Skin::Spotify => tr("Looks like the desktop app. Lightest on the GPU."),
            Skin::Windows => tr("The shapes and accent color of your Windows."),
            Skin::Glass => tr("Blurred glass over the artwork."),
        };
        text(ui, sub(b, 14., pic.height() + 20., w - 28., 24.), name, 16., Weight::Bold, WHITE);
        let l = clamp(ui, what, 13., Weight::Regular, w - 28., 3);
        ui.painter().text(vec2(b.left() + 14., pic.bottom() + 34.), &l, muted_color());
        if r.clicked() {
            picked = Some(skin)
        }
    }
    picked
}
/// The first thing a new listener sees.
pub fn choose(ctx: &mut Context) -> Option<Skin> {
    let s = ctx.screen;
    let w = (s.width() - 64.).min(if Skin::ALL.len() > 3 { 980. } else { 820. });
    let h = cards_height(w);
    let area = Rect::from_center_size(s.center(), vec2(w, h + 104.));
    region(ctx, "choose-skin", area, |ui| {
        center(ui, sub(area, 0., 0., w, 44.), tr("How should Rustify look?"), 32., Weight::Bold, WHITE);
        center(ui, sub(area, 0., 48., w, 24.), tr("You can switch at any time in Settings."), 15., Weight::Regular, MUTED);
        cards(ui, sub(area, 0., 104., w, h), None)
    })
}
/// Remembers the choice of somebody who has not signed in yet. Afterwards [`Desk::save`] does.
pub fn store(skin: Skin) {
    let dir = user_data::data_dir();
    let path = dir.join("interface.json");
    let old = std::fs::read(&path).ok();
    let mut all = old.as_ref().and_then(|b| serde_json::from_slice::<serde_json::Map<_, _>>(b).ok()).unwrap_or_else(|| {
        // What cannot be read is kept, like [`Desk::new`] does.
        if old.is_some() {
            let _ = std::fs::copy(&path, path.with_extension("json.bak"));
        }
        Default::default()
    });
    all.insert("skin".into(), serde_json::json!(skin));
    all.insert("own_look".into(), serde_json::json!(true));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(path, serde_json::Value::Object(all).to_string());
}

impl Desk {
    pub fn set_skin(&mut self, ctx: &mut Context, skin: Skin) {
        self.extra.skin = Some(skin);
        self.look = Look::of(skin);
        css::set_skin(skin);
        self.look.apply(ctx);
        // Only one of them keeps blurred covers.
        self.art.clear(ctx);
        ctx.close_popups();
        // The page this was chosen on would vanish under them.
        if self.v.pane == Pane::Lyrics {
            self.v.pane = Pane::None
        }
        self.save();
        ctx.request_repaint()
    }
}

#[test]
fn a_choice_before_signing_in_keeps_the_other_settings() {
    let before = serde_json::json!({ "skin": Skin::Spotify, "zoom": 1 });
    let extra: Extras = serde_json::from_value(before).unwrap();
    assert_eq!((extra.skin, extra.zoom, extra.lyric_size), (Some(Skin::Spotify), 1, 1));
    assert_eq!(serde_json::from_str::<Extras>("{}").unwrap().skin, None, "older settings ask once");
}
#[test]
fn older_looks_become_the_one_of_rustify_once() {
    let with = |skin: Skin| serde_json::from_value::<Extras>(serde_json::json!({ "skin": skin, "compact": true })).unwrap();
    for skin in [Skin::Glass, Skin::Windows] {
        let mut old = with(skin);
        assert!(old.move_to_own_look());
        assert_eq!((old.skin, old.compact), (Some(Skin::Rustify), false));
    }
    let mut back = with(Skin::Glass);
    back.own_look = true;
    assert!(!back.move_to_own_look());
    assert_eq!(back.skin, Some(Skin::Glass), "going back lasts");
    let mut chosen = with(Skin::Spotify);
    chosen.move_to_own_look();
    assert_eq!((chosen.skin, chosen.compact), (Some(Skin::Spotify), true), "a choice of another look stays");
    let mut new = Extras::default();
    new.move_to_own_look();
    assert_eq!(new.skin, None, "a new listener is asked");
}
#[test]
fn only_windows_offers_the_look_of_windows() {
    let offered = |skin| Skin::ALL.iter().any(|x| x.0 == skin);
    assert_eq!(Skin::ALL[0].0, Skin::Rustify, "the main one is first");
    assert_eq!(offered(Skin::Windows), cfg!(windows));
    // Settings that came from another computer do not bring it along.
    let mut moved = Extras { skin: Some(Skin::Windows), own_look: true, ..Default::default() };
    assert_eq!(moved.move_to_own_look(), !cfg!(windows));
    assert_eq!(moved.skin, Some(if cfg!(windows) { Skin::Windows } else { Skin::Rustify }));
}
