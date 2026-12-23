//! The Windows 11 version of the window: a title bar with the search in it, the navigation at the
//! left edge, the page on a raised layer next to it, and the player along the bottom. Pages, menus
//! and dialogs are shared with the other versions and look at [`css::fluent`] where they differ.
use super::*;
use menus::Menu;
use rust_glass::geometry::lerp;
use shell::{PAGE_MIN, RAIL, SLIDE};

/// Height of the title bar. Its buttons are as tall.
const TITLE: f32 = 48.;
const BAR: f32 = 96.;
/// From the edge of the page to what is on it.
const SIDE: f32 = spotify::SIDE;
/// The layer the page is on.
const LAYER: Color = Color::hex(0x272727);
const LINE: Color = Color::white(0.07);
/// Height of an entry of the navigation, and the step to the next.
const ENTRY: f32 = 36.;
const STEP: f32 = 40.;

/// The short bar at the left of a chosen entry `a`. `t` is how far it is chosen.
pub fn marker(ui: &mut Ui, a: Rect, t: f32) {
    let line = Rect::from_center_size(vec2(a.left() + 1.5, a.center().y), vec2(3., 16. * t));
    ui.painter().fill(line, Corner::Capsule, accent_color().fade(t))
}
/// An entry of the navigation. Without `words` only its icon has room.
fn entry(ui: &mut Ui, a: Rect, i: Icon, key: &str, words: bool, on: bool) -> bool {
    let label = tr(key);
    let (r, h) = hit(ui, key, a, label);
    let t = ui.ctx.animate_bool(r.id.with("on"), on, Tuning::SNAP);
    ui.painter().fill(a, 4., Color::white(0.07 * t + 0.05 * h * (1. - 0.4 * t)));
    marker(ui, a, t);
    let c = text_color();
    if words {
        ui.painter().icon(vec2(a.left() + 21., a.center().y), 18., i, c);
        text(ui, sub(a, 44., 0., a.width() - 52., a.height()), label, 14., Weight::Regular, WHITE)
    } else {
        ui.painter().icon(a.center(), 19., i, c);
        if r.hovered {
            beside(ui, r.id, a, label)
        }
    }
    r.clicked()
}
fn rule(ui: &mut Ui, a: Rect, y: f32) {
    ui.painter().fill(sub(a, 0., y, a.width(), 1.), 0., LINE)
}

impl Desk {
    pub fn fluent_layout(&mut self, ctx: &mut Context) {
        let (t, s) = (self.look, ctx.screen);
        let gap = t.gap;
        self.v.library_typing = false;
        let strip = if self.v.fullscreen { 0. } else { TITLE };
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
        let shelf = rect(0., strip, lerp(self.library_width(room), RAIL, fold), bottom - strip);
        // Without room for a page next to it the side panel lies on top of the page.
        let covers = s.width() - RAIL - t.side - 2. * gap < PAGE_MIN;
        let x = s.right() - t.side * pane;
        let side = Rect { min: vec2(x, strip), max: vec2(x + t.side, lerp(bottom, s.bottom(), expand)) };
        let right = if covers { s.right() } else { side.left() };
        let main = Rect { min: vec2(shelf.right() + gap, strip), max: vec2(right, bottom) };
        let bar = Rect { min: vec2(0., bottom), max: s.max };
        self.v.floating = [bar, if covers && side_open { side } else { Rect::default() }];

        // Below everything: the layer of the page. Its other corners are past the window.
        let past = if right < s.right() - 0.5 { 0. } else { 12. };
        let layer = Rect { min: main.min, max: main.max + vec2(past, 12.) };
        let mut p = ctx.background();
        p.fill(layer, 8., LAYER.fade(1. - expand));
        p.stroke(layer, 8., 1., LINE.fade(1. - expand));

        if expand < 0.999 {
            region(ctx, "library", shelf, |ui| {
                ui.opacity = 1. - expand;
                ui.clip = ui.clip.intersect(shelf);
                if fold > 0.5 { self.fluent_rail(ui) } else { self.fluent_shelf(ui) }
            });
            self.library_edge(ctx, shelf, edge, room);
        } else {
            self.dj_button(rect(-99., -99., 32., 32.))
        }
        self.content(ctx, main.shrink2(vec2(SIDE, 0.)), (1. - expand * 2.).max(0.), (SIDE, 32.), (0., 0.), 1., 0.);
        self.v.page_targets = self.v.right_targets.len();
        if expand < 0.999 {
            region(ctx, "player", bar, |ui| {
                ui.opacity = 1. - expand;
                self.fluent_bar(ui, bar)
            });
        }
        if expand > 0.001 {
            let (dark, color) = (Color::hex(css::BASE), self.cover_color(song.as_ref().map(|t| (&t.art, t.color))));
            ctx.background().gradient(s, 0., color.lerp(dark, 0.45).fade(expand), dark.fade(expand), vec2(0., 1.));
            let right = if side_open { side.left() } else { s.right() };
            self.stage(ctx, Rect { min: vec2(SIDE, strip + 8.), max: vec2(right - SIDE, s.bottom() - 16.) }, expand)
        }
        if pane > 0.001 {
            let face = Material { tint: Some(Color::hex(css::BASE)), shadow: 0., ..Material::REGULAR };
            Panel::new("inspector", side).padding(16.).corner(0.).material(face).show(ctx, |ui| {
                if covers {
                    ui.painter().fill(rect(side.left(), side.top(), 1., side.height()), 0., LINE)
                }
                self.inspector(ui)
            });
        }
        if strip > 0. {
            self.title_bar(ctx, rect(0., 0., s.width(), strip), 1. - expand)
        }
        self.recent_searches(ctx);
        self.library_menu(ctx);
        self.more_menu(ctx, f32::MAX)
    }
    fn title_bar(&mut self, ctx: &mut Context, a: Rect, shown: f32) {
        let w = a.width();
        let full = w >= 900.;
        let tools = if self.dj_access == Some(true) { 126. } else { 88. };
        let end = w - chrome::BUTTONS - tools;
        let start = if full { 190. } else { 124. };
        let field = (w * 0.36).clamp(200., 480.).min(end - start - 16.);
        let x = ((w - field) * 0.5).clamp(start, (end - field - 16.).max(start));
        // Under the player that fills the window the whole bar moves it.
        let live = shown > 0.5;
        let holes = [(0., 88.), (x, x + field), (end, end + tools)];
        chrome::title_bar(a.height(), if live { holes } else { [(0., 0.); 3] });
        if shown < 0.001 {
            return;
        }
        let logo = logo(ctx);
        region(ctx, "title-bar", a, |ui| {
            ui.opacity = shown;
            ui.enabled = live;
            self.history_buttons(ui, sub(a, 6., 6., 80., 36.));
            ui.painter().image(sub(a, 96., 15., 18., 18.), 0., logo, UV, WHITE);
            if full {
                text(ui, sub(a, 124., 0., 60., a.height()), "Rustify", 12., Weight::Regular, WHITE);
            }
            ui.in_rect("find", sub(a, x, 8., field, 32.), |ui| {
                let usual = std::mem::replace(&mut ui.ctx.theme.control_height, 32.);
                self.search_box(ui, field, if field > 300. { tr("What do you want to play?") } else { tr("Search") });
                ui.ctx.theme.control_height = usual
            });
            let mut x = end + tools - 42.;
            self.me(ui, sub(a, x, 10., 28., 28.));
            x -= 42.;
            if self.can_mini_player() && icon(ui, "mini", sub(a, x, 7., 34., 34.), Icon::ArrowsIn, tr("Mini player"), false) {
                self.v.mini_requested = true
            }
            self.dj_button(sub(a, x - 38., 7., 34., 34.))
        })
    }
    /// The places above the library. Returns where they end.
    fn fluent_places(&mut self, ui: &mut Ui, a: Rect, words: bool) -> f32 {
        let mut y = 4.;
        for (i, label, route, on) in self.places() {
            if entry(ui, sub(a, 6., y, a.width() - 8., ENTRY), i, label, words, on) {
                self.visit(route)
            }
            y += STEP
        }
        rule(ui, a.shrink2(vec2(16., 0.)), y + 2.);
        y + 10.
    }
    /// The settings stay at the bottom, as in the programs of Windows. Returns where they begin.
    fn fluent_settings(&mut self, ui: &mut Ui, a: Rect, words: bool) -> f32 {
        let y = a.height() - ENTRY - 8.;
        rule(ui, a.shrink2(vec2(16., 0.)), y - 6.);
        if entry(ui, sub(a, 6., y, a.width() - 8., ENTRY), Icon::Gear, "Settings", words, self.route == Route::Settings) && self.route != Route::Settings {
            self.go(Route::Settings)
        }
        a.top() + y - 8.
    }
    fn fluent_shelf(&mut self, ui: &mut Ui) {
        let a = ui.available();
        let w = a.width() - 32.;
        let y = self.fluent_places(ui, a, true);
        let b = sub(a, 16., y, w, 32.);
        text(ui, sub(b, 2., 0., w - 132., 32.), tr("Library"), 14., Weight::Semibold, WHITE);
        if icon(ui, "search", sub(b, w - 128., 0., 32., 32.), Icon::Search, tr("Search in Library"), self.v.library_search) {
            self.search_library(ui.ctx, !self.v.library_search)
        }
        self.sort_button(ui, sub(b, w - 96., 0., 32., 32.), tr("Sort and view"));
        if icon(ui, "create", sub(b, w - 64., 0., 32., 32.), Icon::Plus, tr("Create playlist or folder"), false) {
            self.popup(ui.ctx, Menu::Create)
        }
        if icon(ui, "fold", sub(b, w - 32., 0., 32., 32.), Icon::Sidebar, tr("Show covers only"), false) {
            self.fold_library(true)
        }
        let mut y = y + 40.;
        if self.v.library_search {
            self.library_field(ui, sub(a, 16., y, w, 32.));
            y += 44.
        }
        y += self.kinds(ui, sub(a, 16., y, w, 28.)) + 6.;
        let end = self.fluent_settings(ui, a, true);
        self.items(ui, Rect { min: vec2(a.left(), a.top() + y), max: vec2(a.right(), end) }, false)
    }
    fn fluent_rail(&mut self, ui: &mut Ui) {
        let a = ui.available();
        let y = self.fluent_places(ui, a, false);
        if icon(ui, "unfold", sub(a, a.width() * 0.5 - 18., y, 36., 36.), Icon::Sidebar, tr("Open library"), false) {
            self.fold_library(false)
        }
        let end = self.fluent_settings(ui, a, false);
        self.items(ui, Rect { min: vec2(a.left(), a.top() + y + 42.), max: vec2(a.right(), end) }, true)
    }
    /// The song line across the whole window, and everything else below it.
    fn fluent_bar(&mut self, ui: &mut Ui, a: Rect) {
        let w = a.width();
        ui.painter().fill(a, 0., Color::hex(0x1c1c1c));
        rule(ui, a, 0.);
        if self.audio.now_playing.as_ref().is_some_and(|t| t.narration.is_some()) {
            self.v.seek = None;
        } else {
            self.progress(ui, sub(a, 8., 3., w - 16., 32.));
        }
        let art = sub(a, 16., 37., 48., 48.);
        self.now_cover(ui, art);
        let r = hit(ui, "expand", art, tr("Expand player")).0;
        if r.clicked() {
            self.expand_player()
        } else if r.secondary_clicked {
            self.song_menu(ui.ctx)
        }
        let mid = 250.;
        let side = (w - mid) * 0.5;
        self.track_line(ui, sub(a, 76., 40., side - 84., 42.), 14.);
        self.transport(ui, vec2(a.center().x, a.top() + 61.), 0.86);
        self.bar_tools(ui, a, 44., side - 8.)
    }
}
