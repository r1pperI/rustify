//! Scrolling with the wheel button, as in browsers: a press starts it, and the further the pointer
//! is from there, the faster the content goes. It ends with another press, the wheel or Esc, or with
//! the release when the button was held.

use crate::context::{Context, Cursor, Id};
use crate::geometry::{Vec2, vec2};
use crate::input::Key;

/// This close to where it started the content rests.
const REST: f32 = 14.0;

#[derive(Clone, Copy)]
pub(crate) struct Glide {
    /// The areas that scroll sideways and up and down.
    areas: [Option<Id>; 2],
    from: Vec2,
    /// Where the pointer was last. It may leave the window, and the content goes on.
    last: Vec2,
    /// The pointer went away from the start with the button down, so its release ends it.
    held: bool,
}

/// Points per second at `d` points from the start.
fn speed(d: f32) -> f32 {
    let k = (d.abs() - REST).max(0.0);
    d.signum() * (k * 4.0 + k * k * 0.03).min(9000.0)
}

impl Context {
    /// Tells that the area `id` has more content than it shows, on each axis.
    pub(crate) fn glides(&mut self, id: Id, axes: [bool; 2]) {
        self.glide_areas.push((id, axes));
    }
    /// The content of the area `id` follows the pointer now.
    pub(crate) fn is_gliding(&self, id: Id) -> bool {
        self.glide.is_some_and(|g| g.areas.contains(&Some(id)))
    }
    /// Runs when it is known which areas are under the pointer, before anything reads the input.
    pub(crate) fn step_glide(&mut self) {
        let areas = std::mem::take(&mut self.glide_areas);
        let can = |id: Option<Id>, axis: usize| id.filter(|id| areas.iter().any(|a| a.0 == *id && a.1[axis]));
        let i = &mut self.input;
        if let Some(mut g) = self.glide.take() {
            g.last = i.pointer.unwrap_or(g.last);
            let d = g.last - g.from;
            g.held |= i.middle_down && d.x.abs().max(d.y.abs()) > REST;
            let pressed = i.pressed || i.secondary_clicked || i.middle_pressed;
            let gone = g.areas.iter().enumerate().all(|(n, a)| can(*a, n).is_none());
            let over = i.scroll != Vec2::ZERO || !i.focused || gone || i.middle_released && g.held;
            if pressed || over || i.take_key(Key::Escape) {
                // The press that ends it does nothing else.
                if pressed {
                    (i.pressed, i.down, i.secondary_clicked) = (false, false, false);
                    self.active = None;
                }
                self.request_repaint();
                return;
            }
            let by = vec2(if g.areas[0].is_some() { speed(d.x) } else { 0.0 }, if g.areas[1].is_some() { speed(d.y) } else { 0.0 });
            if by != Vec2::ZERO {
                i.scroll = by * -self.dt;
                self.request_repaint();
            }
            // Nothing the content passes under the pointer lights up.
            self.scroll_target = g.areas;
            self.hovered = None;
            self.cursor = Cursor::Glide(g.areas.map(|a| a.is_some()));
            self.glide = Some(g);
        } else if let Some(from) = i.pointer.filter(|_| i.middle_pressed && !i.down) {
            let areas = [can(self.scroll_target[0], 0), can(self.scroll_target[1], 1)];
            if areas != [None; 2] {
                self.glide = Some(Glide { areas, from, last: from, held: false });
                self.request_repaint();
            }
        }
    }
}

/// The pointer meanwhile: a disc with an arrow for each way the content can go. Returns straight
/// RGBA and the length of a side, which is odd, so that the middle is a pixel.
pub(crate) fn picture(axes: [bool; 2], scale: f32) -> (Vec<u8>, u16) {
    let half = (16.0 * scale).ceil().clamp(8.0, 120.0);
    let side = half as usize * 2 + 1;
    // How much of a pixel lies inside an edge that is `d` points away.
    let inside = |d: f32| (0.5 - d * scale).clamp(0.0, 1.0);
    let line = |p: Vec2, a: Vec2, b: Vec2| {
        let (pa, ba) = (p - a, b - a);
        let t = ((pa.x * ba.x + pa.y * ba.y) / (ba.x * ba.x + ba.y * ba.y)).clamp(0.0, 1.0);
        (pa - ba * t).length()
    };
    let mut out = Vec::with_capacity(side * side * 4);
    for n in 0..side * side {
        let p = vec2((n % side) as f32 - half, (n / side) as f32 - half) / scale;
        let r = p.length();
        let mut mark = inside(r - 2.0);
        for (axis, on) in axes.into_iter().enumerate() {
            if on {
                // Both arrows and both of their sides are mirrored.
                let q = if axis == 1 { vec2(p.x.abs(), p.y.abs()) } else { vec2(p.y.abs(), p.x.abs()) };
                mark = mark.max(inside(line(q, vec2(0.0, 10.0), vec2(3.5, 6.5)) - 0.9));
            }
        }
        let ring = inside((r - 14.5).abs() - 0.5) * 0.45;
        let light = mark.max(ring);
        let channel = |dark: f32| (dark + (255.0 - dark) * light).round() as u8;
        out.extend([channel(32.0), channel(32.0), channel(36.0), (inside(r - 15.0) * 0.96 * 255.0).round() as u8]);
    }
    (out, side as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::rect;
    use crate::input::Event::{self, *};
    use crate::widgets::panel::region;
    use crate::widgets::scroll::{ScrollArea, scroll_offset};

    struct Page {
        ctx: Context,
        frame: u32,
        offset: f32,
        clicks: u32,
        length: f32,
    }
    impl Page {
        fn new(length: f32) -> Self {
            let mut p = Self { ctx: Context::new(), frame: 0, offset: 0.0, clicks: 0, length };
            p.run(4, &[PointerMoved(vec2(200.0, 100.0))]);
            p
        }
        /// The events come with the first of the frames.
        fn run(&mut self, frames: usize, events: &[Event]) {
            for n in 0..frames {
                self.frame += 1;
                let now: &[Event] = if n == 0 { events } else { &[] };
                self.ctx.begin_frame(vec2(400.0, 300.0), 1.0, self.frame as f64 / 60.0, now);
                let (mut offset, mut clicks, length) = (0.0, 0, self.length);
                region(&mut self.ctx, "page", rect(0.0, 0.0, 400.0, 300.0), |ui| {
                    ScrollArea::new().show(ui, |ui| {
                        let a = ui.allocate(vec2(400.0, length));
                        let id = ui.make_id("all");
                        clicks += ui.interact(id, a, crate::context::Sense::Click).clicked() as u32;
                    });
                    offset = scroll_offset(ui, "scroll").y;
                });
                self.ctx.end_frame();
                self.offset = offset;
                self.clicks += clicks;
            }
        }
    }

    #[test]
    fn a_click_with_the_wheel_scrolls_until_the_next_click() {
        let mut p = Page::new(9000.0);
        p.run(2, &[MiddleDown]);
        p.run(10, &[MiddleUp]);
        assert_eq!(p.offset, 0.0, "it rests where it started");
        p.run(30, &[PointerMoved(vec2(200.0, 200.0))]);
        let near = p.offset;
        assert!(near > 100.0);
        p.run(30, &[PointerMoved(vec2(200.0, 290.0))]);
        assert!(p.offset - near > near * 1.5, "further is faster");
        let low = p.offset;
        p.run(30, &[PointerMoved(vec2(200.0, 10.0))]);
        assert!(p.offset < low, "above the start it goes up");
        p.run(30, &[PointerMoved(vec2(200.0, 290.0))]);
        let low = p.offset;
        p.run(30, &[PointerLeft]);
        assert!(p.offset > low, "it goes on when the pointer leaves the window");
        p.run(3, &[PointerMoved(vec2(200.0, 290.0)), PointerDown]);
        p.run(3, &[PointerUp]);
        let at = p.offset;
        p.run(30, &[PointerMoved(vec2(200.0, 290.0))]);
        assert_eq!((p.offset, p.clicks), (at, 0), "the click ends it and presses nothing");
        p.run(3, &[PointerDown]);
        p.run(3, &[PointerUp]);
        assert_eq!(p.clicks, 1);
    }

    #[test]
    fn the_pointer_is_a_disc_with_the_arrows_of_its_axes() {
        for scale in [1.0, 1.5, 2.0] {
            let (px, side) = picture([false, true], scale);
            let at = |x: f32, y: f32| {
                let c = |v: f32| (side as f32 * 0.5 + v * scale) as usize;
                let i = (c(y) * side as usize + c(x)) * 4;
                (px[i], px[i + 3])
            };
            assert_eq!(px.len(), side as usize * side as usize * 4);
            assert_eq!(px[3], 0, "the corners are empty");
            assert!(at(0.0, 0.0).0 > 200 && at(0.0, 9.5).0 > 150 && at(0.0, -9.5).0 > 150);
            assert!(at(9.5, 0.0).0 < 60 && at(9.5, 0.0).1 > 200, "no arrow sideways");
        }
        let mut p = Page::new(9000.0);
        p.run(2, &[MiddleDown, MiddleUp]);
        assert_eq!(p.ctx.cursor, Cursor::Glide([false, true]));
        p.run(1, &[Key(crate::input::Key::Escape)]);
        p.run(1, &[]);
        assert_ne!(p.ctx.cursor, Cursor::Glide([false, true]));
    }

    #[test]
    fn holding_the_wheel_scrolls_until_it_is_let_go() {
        let mut p = Page::new(9000.0);
        p.run(1, &[MiddleDown]);
        p.run(20, &[PointerMoved(vec2(200.0, 220.0))]);
        p.run(1, &[MiddleUp]);
        let at = p.offset;
        assert!(at > 50.0);
        p.run(20, &[]);
        assert_eq!(p.offset, at);
    }

    #[test]
    fn esc_the_wheel_and_the_end_of_the_page_stop_it() {
        for stop in [Key(crate::input::Key::Escape), Scroll(vec2(0.0, -1.0)), Focus(false)] {
            let mut p = Page::new(9000.0);
            p.run(1, &[MiddleDown, MiddleUp]);
            p.run(5, &[PointerMoved(vec2(200.0, 250.0))]);
            assert!(p.ctx.glide.is_some());
            p.run(2, &[stop]);
            assert!(p.ctx.glide.is_none());
        }
        let mut p = Page::new(400.0);
        p.run(1, &[MiddleDown, MiddleUp]);
        p.run(120, &[PointerMoved(vec2(200.0, 299.0))]);
        assert_eq!(p.offset, 100.0, "it does not run past the end");
        // What fits has nothing to scroll.
        let mut p = Page::new(200.0);
        p.run(2, &[MiddleDown, MiddleUp]);
        assert!(p.ctx.glide.is_none());
    }
}
