//! The version of Rustify itself, the main one on every system: the navigation and the playlists at
//! the left edge, a bar with the search over the page, Home with a banner, and the player along the
//! bottom. Pages, menus and dialogs are shared with the other versions and look at [`css::brand`]
//! where they differ.
use super::*;
use changes::Change;
use menus::Menu;
use rust_glass::{geometry::lerp, paint::Feather};
use shell::{PAGE_MIN, RAIL, SLIDE};

/// Height of the bar on top. The buttons of the window are in it on Windows.
const TOP: f32 = 62.;
const BAR: f32 = 104.;
/// Width of the sidebar until it is dragged.
pub const SIDEBAR: f32 = 256.;
/// From the edge of the page to what is on it.
const SIDE: f32 = spotify::SIDE;
const LINE: Color = Color::white(0.08);
const RAISED: Color = Color::hex(0x101014);
/// Height of an entry of the navigation, and the step to the next.
const ENTRY: f32 = 44.;
const STEP: f32 = 48.;
/// How many mixes the banner goes through, and how many plays are listed below it.
const MIXES: usize = 3;
const PLAYS: usize = 5;
/// From the top of the buttons in the banner to its bottom.
const BANNER_END: f32 = 74.;

/// An entry of the navigation. Without `words` only its icon has room.
fn entry(ui: &mut Ui, a: Rect, i: Icon, key: &str, words: bool, on: bool) -> bool {
    let label = tr(key);
    let (r, h) = hit(ui, key, a, label);
    let t = ui.ctx.animate_bool(r.id.with("on"), on, Tuning::SNAP);
    let line = Rect::from_center_size(vec2(a.left() - 6.5, a.center().y), vec2(3., 26. * t));
    // The heart is orange wherever it is.
    let c = muted_color().lerp(text_color(), h).lerp(accent_color(), if i == Icon::Heart { 1. } else { t });
    let mut p = ui.painter();
    p.fill(a, 11., Color::white(0.085 * t + 0.05 * h * (1. - t)));
    p.fill(line, Corner::Capsule, accent_color().fade(t));
    if words {
        p.icon(vec2(a.left() + 24., a.center().y), 21., i, c);
        text(ui, sub(a, 50., 0., a.width() - 58., a.height()), label, 15., if on { Weight::Bold } else { Weight::Medium }, WHITE)
    } else {
        p.icon(a.center(), 21., i, c);
        if r.hovered {
            beside(ui, r.id, a, label)
        }
    }
    r.clicked()
}
fn rule(ui: &mut Ui, a: Rect, y: f32) {
    ui.painter().fill(sub(a, 0., y, a.width(), 1.), 0., LINE)
}
/// The mixes for the banner: the first row of playlists after the shortcuts, or else the first row
/// that is long enough.
fn mixes(sections: &[HomeSection]) -> Option<usize> {
    let rest = || sections.iter().enumerate().skip(1).filter(|(_, s)| s.cards.len() >= MIXES);
    rest().find(|(_, s)| s.cards.iter().all(|c| c.kind == EntityKind::Playlist)).or_else(|| rest().next()).map(|(n, _)| n)
}
/// What was played last, each thing once.
fn last_plays(items: &[RecentItem]) -> Vec<&RecentItem> {
    let mut seen = HashSet::new();
    items.iter().filter(|i| seen.insert(&i.uri)).take(PLAYS).collect()
}

impl Desk {
    pub fn brand_layout(&mut self, ctx: &mut Context) {
        let (t, s) = (self.look, ctx.screen);
        let gap = t.gap;
        self.v.library_typing = false;
        let top = if self.v.fullscreen { 0. } else { TOP };
        let song = self.audio.now_playing.clone();
        let side_open = self.v.pane != Pane::None;
        if side_open {
            self.v.last_pane = self.v.pane;
        }
        let (edge, room) = self.fit_library(ctx, s.width() - 2. * gap - PAGE_MIN, side_open);
        let slide = |ctx: &mut Context, name: &str, on: bool| ctx.animate_bool(Id::new(name), on, SLIDE).clamp(0., 1.);
        let fold = slide(ctx, "library-fold", self.v.rail);
        let pane = slide(ctx, "inspector", side_open);
        let expand = slide(ctx, "expand", self.v.expanded);

        let bottom = s.bottom() - BAR;
        let shelf = rect(0., 0., lerp(self.library_width(room), RAIL, fold), bottom);
        // Without room for a page next to it the side panel lies on top of the page.
        let covers = s.width() - RAIL - t.side - 2. * gap < PAGE_MIN;
        let x = s.right() - t.side * pane;
        let side = Rect { min: vec2(x, top), max: vec2(x + t.side, lerp(bottom, s.bottom(), expand)) };
        let right = if covers { s.right() } else { side.left() };
        let main = Rect { min: vec2(shelf.right() + gap, top), max: vec2(right, bottom) };
        let bar = Rect { min: vec2(0., bottom), max: s.max };
        self.v.floating = [bar, if covers && side_open { side } else { Rect::default() }];

        if expand < 0.999 {
            region(ctx, "library", shelf, |ui| {
                ui.opacity = 1. - expand;
                ui.clip = ui.clip.intersect(shelf);
                self.sidebar(ui, fold <= 0.5)
            });
            ctx.background().fill(rect(shelf.right(), 0., 1., bottom), 0., LINE.fade(1. - expand));
            self.library_edge(ctx, shelf, edge, room);
        } else {
            self.dj_button(rect(-99., -99., 32., 32.))
        }
        self.content(ctx, main.shrink2(vec2(SIDE, 0.)), (1. - expand * 2.).max(0.), (10., 32.), (0., 0.), 1., 0.);
        self.v.page_targets = self.v.right_targets.len();
        if expand < 0.999 {
            region(ctx, "player", bar, |ui| {
                ui.opacity = 1. - expand;
                self.brand_bar(ui, bar)
            });
        }
        if expand > 0.001 {
            let (dark, color) = (Color::hex(css::NIGHT), self.cover_color(song.as_ref().map(|t| (&t.art, t.color))));
            ctx.background().gradient(s, 0., color.lerp(dark, 0.5).fade(expand), dark.fade(expand), vec2(0., 1.));
            let right = if side_open { side.left() } else { s.right() };
            self.stage(ctx, Rect { min: vec2(SIDE, top.min(48.) + 8.), max: vec2(right - SIDE, s.bottom() - 16.) }, expand)
        }
        if pane > 0.001 {
            let face = Material { tint: Some(RAISED), shadow: 0., ..Material::REGULAR };
            Panel::new("inspector", side).padding(16.).corner(0.).material(face).show(ctx, |ui| {
                ui.painter().fill(rect(side.left(), side.top(), 1., side.height()), 0., LINE);
                self.inspector(ui)
            });
        }
        if top > 0. {
            self.brand_top(ctx, shelf.right(), rect(0., 0., s.width(), top), 1. - expand)
        }
        self.recent_searches(ctx);
        self.library_menu(ctx);
        self.more_menu(ctx, f32::MAX)
    }
    /// The bar over the page, which begins at `from`. Before it is the emblem, which takes its own
    /// presses. The rest of `a` moves the window.
    fn brand_top(&mut self, ctx: &mut Context, from: f32, a: Rect, shown: f32) {
        // Only Windows has the buttons of the window inside it.
        let end = a.width() - if cfg!(windows) { chrome::BUTTONS + 10. } else { 16. };
        let start = from + 12.;
        let field_x = start + 84.;
        let (name, uri) = match self.pages.get(&Route::Profile).map(AsRef::as_ref) {
            Some(Page::Profile(p)) => ([&p.display_name, &p.username].into_iter().find(|n| !n.is_empty()).cloned(), p.uri.clone()),
            _ => (None, String::new()),
        };
        let named = name.filter(|_| end - field_x >= 560.);
        let name_w = named.as_ref().map_or(0., |n| ctx.measure(n, 14.5, Weight::Semibold).x.min(150.) + 34.);
        let me = 36. + name_w;
        let tools = me + 46. + if self.dj_access == Some(true) { 38. } else { 0. };
        let field = (end - tools - 20. - field_x).min(600.);
        // Under the player that fills the window the whole bar moves it.
        let live = shown > 0.5;
        let holes = [(start, field_x + field), (end - tools, end), (10., from - 10.)];
        chrome::title_bar(if live { a.height() } else { 48. }, if live { holes } else { [(0., 0.); 3] });
        let account = Self::account_id();
        let b = sub(a, end - me, 13., me, 36.);
        if ctx.popup_open(account) && (named.is_none() || !live) {
            ctx.set_popup(account, false)
        }
        if shown < 0.001 {
            return;
        }
        region(ctx, "top-bar", a, |ui| {
            ui.opacity = shown;
            ui.enabled = live;
            self.history_buttons(ui, sub(a, start, 13., 76., 36.));
            ui.in_rect("find", sub(a, field_x, 10., field, 42.), |ui| {
                let usual = std::mem::replace(&mut ui.ctx.theme.control_height, 42.);
                self.search_box(ui, field, if field > 260. { tr("What do you want to play?") } else { tr("Search") });
                ui.ctx.theme.control_height = usual
            });
            if let Some(name) = &named {
                let (r, h) = hit(ui, "my-name", sub(b, 40., 0., name_w, 36.), name);
                let c = text_color().lerp(accent_color(), h);
                text(ui, sub(b, 46., 0., name_w - 32., 36.), name, 14.5, Weight::Semibold, c);
                ui.painter().icon(vec2(b.right() - 12., b.center().y), 16., Icon::ChevronDown, muted_color().lerp(text_color(), h));
                if r.clicked() {
                    ui.ctx.toggle_popup(account)
                }
            }
            self.me(ui, sub(b, 0., 0., 36., 36.));
            let mut x = end - me - 44.;
            if self.can_mini_player() && icon(ui, "mini", sub(a, x, 14., 34., 34.), Icon::ArrowsIn, tr("Mini player"), false) {
                self.v.mini_requested = true
            }
            x -= 38.;
            self.dj_button(sub(a, x, 14., 34., 34.));
            if cfg!(windows) {
                ui.painter().fill(sub(a, end + 5., 20., 1., 22.), 0., LINE)
            }
        });
        self.account_menu(ctx, account, b, uri)
    }
    pub fn account_id() -> Id {
        Id::new("account-menu")
    }
    /// What opens under the name of the listener.
    fn account_menu(&mut self, ctx: &mut Context, id: Id, anchor: Rect, uri: String) {
        let (mut to, mut leave) = (None, false);
        // Below the name, which stays in sight.
        let at = vec2(anchor.right() - 216., anchor.bottom() + 8.);
        rust_glass::widgets::popup::popup_at(ctx, id, anchor, Some(at), 216., |ui| {
            let places = [(Icon::User, "Profile", Route::User(uri)), (Icon::Clock, "Recents", Route::Recents(0)), (Icon::Gear, "Settings", Route::Settings)];
            for (i, label, route) in places {
                if ui.add(MenuItem::new(tr(label)).icon(i)).clicked() {
                    to = Some(route)
                }
            }
            leave = ui.add(MenuItem::new(tr("Sign out")).icon(Icon::Close)).clicked()
        });
        if to.is_some() || leave {
            ctx.set_popup(id, false)
        }
        if let Some(route) = to {
            self.visit(route)
        }
        if leave {
            self.popup(ctx, Menu::Logout)
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, words: bool) {
        let a = ui.available();
        let logo = logo(ui.ctx);
        let mut y = if self.v.fullscreen { 12. } else { 16. };
        let z = if words { 46. } else { 42. };
        let round = sub(a, if words { 14. } else { (a.width() - z) * 0.5 }, y, z, z);
        // The emblem leads home, and is larger there.
        let home = matches!(self.route, Route::Home(_));
        let (r, h) = hit(ui, "home", if words { sub(a, 10., y - 4., a.width() - 20., z + 8.) } else { round }, tr("Home"));
        let d = press(ui, &r);
        let t = ui.ctx.animate_bool(r.id.with("on"), home, Tuning::SMOOTH);
        let face = round.expand(3.5 * t + 1.5 * h * (1. - t) - 1.5 * d);
        ui.painter().image(face, 0., logo, UV, WHITE);
        // The black circle of the logo would be lost on black.
        ui.painter().stroke(face, Corner::Capsule, 1. + 0.5 * t, Color::white(0.17 + 0.2 * h).lerp(accent_color(), t));
        if r.hovered && !words {
            beside(ui, r.id, round, tr("Home"))
        }
        if r.clicked() {
            self.visit(Route::home())
        }
        if words {
            let l = display(ui, "RUSTIFY", vec2((a.width() - 86.).max(60.), z), 33.);
            ui.painter().text(vec2(a.left() + 71., (a.top() + y + (z - l.size.y) * 0.5 - 7.).round()), &l, text_color());
            text(ui, sub(a, 73., y + 32., a.width() - 86., 16.), BY, 12., Weight::Medium, MUTED);
        }
        y += z + 14.;
        let places = [
            (Icon::Library, "Library", Route::library(), matches!(self.route, Route::Library(_))),
            (Icon::Heart, "Liked Songs", Route::item(LIKED), self.route == Route::item(LIKED)),
            (Icon::Folder, "Local files", Route::Files, self.route == Route::Files),
        ];
        for (i, label, route, on) in places {
            if entry(ui, sub(a, 10., y, a.width() - 20., ENTRY), i, label, words, on) {
                self.visit(route)
            }
            y += STEP
        }
        rule(ui, a.shrink2(vec2(16., 0.)), y + 6.);
        y += 16.;
        let create = tr("Create playlist or folder");
        if words {
            text(ui, sub(a, 20., y, a.width() - 100., 34.), tr("Playlists"), 14., Weight::Medium, MUTED);
            self.sort_button(ui, sub(a, a.width() - 80., y + 1., 32., 32.), tr("Sort"));
            if icon(ui, "create", sub(a, a.width() - 46., y + 1., 32., 32.), Icon::Plus, create, false) {
                self.popup(ui.ctx, Menu::Create)
            }
        } else if icon(ui, "create", sub(a, a.width() * 0.5 - 17., y, 34., 34.), Icon::Plus, create, false) {
            self.popup(ui.ctx, Menu::Create)
        }
        y += 38.;
        // The settings stay at the bottom, whatever the length of the list.
        let end = a.height() - ENTRY - 10.;
        if entry(ui, sub(a, 10., end, a.width() - 20., ENTRY), Icon::Gear, "Settings", words, self.route == Route::Settings) && self.route != Route::Settings {
            self.go(Route::Settings)
        }
        self.items(ui, Rect { min: vec2(a.left(), a.top() + y), max: vec2(a.right(), a.top() + end - 6.) }, !words)
    }
    fn brand_bar(&mut self, ui: &mut Ui, a: Rect) {
        let w = a.width();
        ui.painter().fill(a, 0., RAISED);
        rule(ui, a, 0.);
        let speaking = self.audio.now_playing.as_ref().is_some_and(|t| t.narration.is_some());
        if speaking {
            self.v.seek = None;
        }
        let art = sub(a, 16., 16., 72., 72.);
        self.now_cover(ui, art);
        let r = hit(ui, "expand", art, tr("Expand player")).0;
        if r.clicked() {
            self.expand_player()
        } else if r.secondary_clicked {
            self.song_menu(ui.ctx)
        }
        let mid = (w * 0.4).clamp(250., 620.);
        let side = (w - mid) * 0.5;
        self.track_line(ui, sub(a, 102., 30., side - 114., 44.), 15.5);
        self.transport(ui, vec2(a.center().x, a.top() + 36.), 0.92);
        if !speaking {
            self.progress(ui, sub(a, side, 63., mid, 32.));
        }
        self.bar_tools(ui, a, 35., side - 12.)
    }

    // ----- home -----

    pub fn brand_home(&mut self, ui: &mut Ui, route: &Route, h: Option<&HomeData>) {
        ui.spacing = 0.;
        let Some(h) = h else { return self.pending(ui, route) };
        let Some(n) = mixes(&h.sections) else {
            self.facets(ui, "");
            ui.space(16.);
            return self.home_body(ui, &h.sections);
        };
        let cards = &h.sections[n].cards;
        self.banner(ui, &cards[..MIXES]);
        // What the banner shows is not repeated while the others fill the row.
        let row = ((ui.available_width() + self.look.space) / (self.look.card + self.look.space)) as usize;
        self.shelf_strip(ui, "For you", if cards.len() >= MIXES + row { &cards[MIXES..] } else { cards });
        self.last_played(ui);
        ui.space(32.);
        if self.facets(ui, "") {
            return;
        }
        ui.space(16.);
        let rest: Vec<HomeSection> = h.sections.iter().enumerate().filter(|(i, _)| *i != n).map(|(_, s)| s.clone()).collect();
        self.home_body(ui, &rest)
    }
    /// One of the mixes, large, with dots to go to the others.
    fn banner(&mut self, ui: &mut Ui, cards: &[Card]) {
        let w = ui.available_width();
        let a = row(ui, (w * 0.29).clamp(228., 330.).round());
        if !a.intersects(&ui.clip) {
            return;
        }
        self.v.banner = self.v.banner.min(cards.len() - 1);
        let now = self.v.banner;
        let c = &cards[now];
        let (r, _) = hit(ui, "banner", a, item_title(&c.uri, &c.title));
        self.v.right_targets.push((a, self.card_target(c)));
        ui.painter().fill(a, 18., RAISED);
        let base = ui.opacity;
        for (n, c) in cards.iter().enumerate() {
            let t = ui.ctx.animate_bool(Id::new(("banner", n)), n == now, Tuning::SMOOTH).clamp(0., 1.);
            if t > 0.004 {
                ui.opacity = base * t;
                self.banner_face(ui, a, c);
            }
        }
        ui.opacity = base;
        let x = if w < 560. { 22. } else { 34. };
        let y = a.height() - BANNER_END;
        let on = self.plays(c) > 0.;
        let label = if on { tr("Pause") } else { tr("Listen") };
        let play_w = ui.ctx.measure(label, 15.5, Weight::Bold).x + 64.;
        let b = sub(a, x, y, play_w, 44.);
        let (p, h) = hit(ui, "banner-play", b, label);
        let d = press(ui, &p);
        let face = accent_color().lerp(Color::WHITE, 0.14 * h).fade(1. - 0.2 * d);
        ui.painter().fill(b, 12., face);
        ui.painter().icon(vec2(b.left() + 24., b.center().y), 19., if on { Icon::Pause } else { Icon::Play }, ink_color());
        text(ui, sub(b, 42., 0., play_w - 46., 44.), label, 15.5, Weight::Bold, INK);
        if c.kind == EntityKind::Playlist {
            let saved = self.saved(&c.uri);
            let b = sub(a, x + play_w + 12., y, 44., 44.);
            let (r, h) = hit(ui, "banner-save", b, if saved { tr("Saved") } else { tr("Save") });
            let mut p = ui.painter();
            p.fill(b, Corner::Capsule, Color::black(0.3).lerp(Color::white(0.14), h));
            p.stroke(b, Corner::Capsule, 1.5, Color::white(0.55 + 0.45 * h));
            p.icon(b.center(), 20., if saved { Icon::Check } else { Icon::Plus }, text_color());
            if r.clicked() {
                let item = LibraryItem { name: c.title.clone(), uri: c.uri.clone(), kind: LibraryKind::Playlist, art: c.art.clone(), ..Default::default() };
                self.change(ui.ctx, Change::Save(item, !saved))
            }
        }
        for n in 0..cards.len() {
            let b = sub(a, a.width() - 22. - (cards.len() - n) as f32 * 22., a.height() - 36., 22., 22.);
            let (r, h) = hit(ui, ("dot", n), b, &format!("{}. {}", n + 1, item_title(&cards[n].uri, &cards[n].title)));
            let c = Color::white(0.4 + 0.4 * h);
            ui.painter().fill(Rect::from_center_size(b.center(), Vec2::splat(9.)), Corner::Capsule, if n == now { accent_color() } else { c });
            if r.clicked() {
                self.v.banner = n;
            }
        }
        if p.clicked() {
            self.choose(ui.ctx, c, true)
        } else if r.clicked() {
            self.choose(ui.ctx, c, false)
        } else if r.secondary_clicked {
            let menu = self.card_target(c);
            self.popup(ui.ctx, menu)
        }
    }
    /// The middle of the cover at the right, which fades into its own dark color, and the words.
    fn banner_face(&mut self, ui: &mut Ui, a: Rect, c: &Card) {
        let tint = self.cover_color(Some((&c.art, c.color))).lerp(Color::hex(css::NIGHT), 0.72);
        let h = a.height();
        let art_w = (a.width() * 0.62).max(h);
        let art = rect(a.right() - art_w, a.top(), art_w, h);
        // The largest picture on the page is worth the largest file.
        let quality = if self.extra.artwork == ArtworkQuality::Low { ArtworkQuality::Low } else { ArtworkQuality::Highest };
        let mut picture = self.art.picture(ui.ctx, &self.jobs, &c.art, art_w, quality);
        if quality == ArtworkQuality::Highest && self.art.is_small(&c.art) {
            match self.v.banner_art.get(&c.uri) {
                // The cover of a song in the mix comes in a large file.
                Some(Some(song)) => picture = self.art.picture(ui.ctx, &self.jobs, song, art_w, quality).or(picture),
                Some(None) => {}
                None => {
                    self.v.banner_art.insert(c.uri.clone(), None);
                    self.jobs.song_art(c.uri.clone())
                }
            }
        }
        let alpha = picture.map_or(0., |(_, born, _)| if ui.ctx.theme.reduce_motion { 1. } else { ((ui.ctx.time - born) * 5.5).clamp(0., 1.) as f32 });
        if picture.is_some() && alpha < 1. {
            ui.ctx.request_repaint()
        }
        let mut p = ui.painter();
        let inside = p.add_mask(a, 18., false, Feather::default());
        p.with_mask(inside, |p| {
            p.fill(a, 0., tint);
            if let Some((id, _, _)) = picture {
                // Names are printed at the bottom of many covers, so it is cut a little higher.
                let part = h / art_w;
                p.image(art, 0., id, rect(0., (1. - part) * 0.42, 1., part), WHITE.fade(alpha));
                p.gradient(rect(art.left() - 1., a.top(), art_w * 0.66, h), 0., tint, tint.fade(0.), vec2(1., 0.));
            }
            p.gradient(rect(a.left(), a.bottom() - 60., a.width(), 60.), 0., Color::black(0.), Color::black(0.3), vec2(0., 1.));
        });
        let small = a.width() < 560.;
        let (x, room) = if small { (22., a.width() - h * 0.55 - 22.) } else { (34., a.width() * 0.56 - 34.) };
        let title = item_title(&c.uri, &c.title).to_uppercase();
        let l = display(ui, &title, vec2(room, h - BANNER_END - 84.), (h * 0.235).min(78.));
        // The words stand right above the buttons, whether the title has one line or two.
        let mut y = (h - BANNER_END - 18. - l.size.y - 54.).max(12.);
        ui.painter().icon(vec2(a.left() + x + 9., a.top() + y + 11.), 18., Icon::Wave, accent_color());
        let eyebrow = display(ui, &tr("Mix of the day").to_uppercase(), vec2(room, 26.), 16.);
        ui.painter().text(vec2(a.left() + x + 26., a.top() + y + 11. - eyebrow.size.y * 0.5), &eyebrow, accent_color());
        y += 26.;
        ui.painter().text(vec2(a.left() + x, a.top() + y), &l, Color::hex(0xfff3e6));
        y += l.size.y;
        text(ui, sub(a, x, y, room, 24.), &i18n::subtitle(&strip_html(&c.subtitle)), 15., Weight::Medium, Color::white(0.86))
    }
    /// What was played last, as a short list with a way to the whole of it.
    fn last_played(&mut self, ui: &mut Ui) {
        let all = Route::Recents(0);
        self.ensure(&all);
        let Some(page) = self.pages.get(&all).cloned() else { return };
        let Page::Recent(r) = &*page else { return };
        let plays = last_plays(&r.items);
        if plays.is_empty() {
            return;
        }
        ui.space(28.);
        let head = row(ui, 34.);
        let more = tr("See all");
        let more_w = ui.ctx.measure(more, 14.5, Weight::Medium).x + 4.;
        text(ui, sub(head, 0., 0., head.width() - more_w - 16., 34.), tr("Recently played"), section_size(), Weight::Bold, WHITE);
        let b = sub(head, head.width() - more_w, 0., more_w, 34.);
        let (link, h) = hit(ui, "all-plays", b, more);
        text(ui, b, more, 14.5, Weight::Medium, muted_color().lerp(text_color(), h));
        if link.clicked() {
            self.go(all);
            return;
        }
        ui.space(12.);
        for (n, i) in plays.into_iter().enumerate() {
            let b = row(ui, 60.);
            ui.space(6.);
            if !b.intersects(&ui.clip) {
                continue;
            }
            let c = Card { uri: i.uri.clone(), kind: i.kind, title: i.title.clone(), subtitle: i.subtitle.clone(), art: i.art.clone(), color: i.color, round: i.kind == EntityKind::Artist, track: None };
            let art = sub(b, 8., 7., 46., 46.);
            let (on, when) = (self.plays(&c) > 0., pages::day(&i.added_at, false));
            let menu = self.card_target(&c);
            self.card(ui, ("play", n), b, &c, menu, (art, c.round), |d, ui, r, h| {
                let mut p = ui.painter();
                p.fill(b, 12., Color::white(0.02 + 0.05 * h));
                p.stroke(b, 12., 1., Color::white(0.065));
                d.cover(ui, art, &c.art, c.round, if c.round { Icon::User } else { Icon::Music });
                // What it is stands in a column of its own where there is room.
                let wide = b.width() > 700.;
                let w = if wide { b.width() * 0.47 - 80. } else { b.width() - 68. - 160. };
                if wide {
                    let what = match c.kind {
                        EntityKind::Album => tr("Album"),
                        EntityKind::Playlist => tr("Playlist"),
                        EntityKind::Artist => tr("Artist"),
                        EntityKind::Track => tr("Song"),
                        EntityKind::Other => "",
                    };
                    text(ui, sub(b, b.width() * 0.47, 0., 160., b.height()), what, 14., Weight::Regular, MUTED)
                }
                text(ui, sub(b, 68., 9., w, 22.), item_title(&c.uri, &c.title), 15., Weight::Semibold, if on { accent_color() } else { WHITE });
                text(ui, sub(b, 68., 31., w, 19.), &i18n::subtitle(&strip_html(&c.subtitle)), 13., Weight::Regular, MUTED);
                right(ui, sub(b, b.width() - 164., 0., 98., b.height()), &when, 13., Weight::Regular, MUTED);
                d.card_play(ui, r.id, sub(b, b.width() - 52., 12., 36., 36.), &c, h.max(on as u8 as f32))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn section(kinds: &[EntityKind]) -> HomeSection {
        let card = |kind: &EntityKind| Card { uri: String::new(), kind: *kind, title: String::new(), subtitle: String::new(), art: ImageSet::default(), color: None, round: false, track: None };
        HomeSection { title: String::new(), subtitle: String::new(), cards: kinds.iter().map(card).collect() }
    }
    #[test]
    fn the_banner_takes_the_first_row_of_playlists_after_the_shortcuts() {
        use EntityKind::*;
        let (lists, albums, short) = (section(&[Playlist; 4]), section(&[Album; 4]), section(&[Playlist; 2]));
        assert_eq!(mixes(&[lists.clone(), albums.clone(), lists.clone()]), Some(2));
        assert_eq!(mixes(&[lists.clone(), short.clone(), albums]), Some(2), "albums when no playlists are there");
        assert_eq!(mixes(&[lists, short]), None);
        assert_eq!(mixes(&[]), None);
    }
}
