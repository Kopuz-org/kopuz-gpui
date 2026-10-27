//! Smooth scrolling. GPUI turns a wheel notch into `line_height * delta` and applies it at once,
//! so the view teleports; here the drawn offset glides toward where the wheel has put it.

use std::time::{Duration, Instant};

use gpui_kit::{
    App, ElementId, Pixels, Point, ScrollHandle, ScrollWheelEvent, UniformListScrollHandle, Window,
    point, px,
};

use crate::motion;

/// How long the view takes to catch up with the wheel. Long enough to read as motion, short
/// enough that the list still feels bolted to the pointer.
pub const GLIDE: Duration = Duration::from_millis(140);

/// How close the drawn offset has to be to the target before a row is allowed to settle on a tile.
const SETTLED: Pixels = px(0.5);

/// Where the wheel has put this scroller, and what was last drawn for it.
#[derive(Default, Clone, Copy)]
struct Glide {
    target: Pixels,
    drawn: Pixels,
    started: bool,
}

/// Glides `handle` toward wherever the wheel left it. Call it from the render that draws the
/// scroller, before the element is built.
///
/// GPUI owns the wheel: its handler adds the delta straight to the offset and there is no
/// cancelling it from a listener. So the offset it writes is read as the *target*, the tween
/// supplies what is actually drawn, and the difference between the two is how much wheel
/// arrived since the last frame.
pub fn smooth(id: impl Into<ElementId>, handle: &ScrollHandle, window: &mut Window, cx: &mut App) {
    let id: ElementId = id.into();
    // With motion off, leaving the offset alone is exactly GPUI's own scrolling.
    if motion::span(GLIDE, cx).is_none() {
        return;
    }
    let state = held(&id, "glide", window, cx);
    let offset = handle.offset();
    let limit = handle.max_offset().y;

    let mut target = match state.1.started {
        // Whatever GPUI added since the last frame is wheel the tween has not accounted for.
        true => state.1.target + (offset.y - state.1.drawn),
        false => offset.y,
    };
    // Offsets run negative going down, and `max_offset` is a magnitude.
    target = target.clamp(-limit, px(0.));

    let drawn = motion::length(id, target, GLIDE, window, cx);
    handle.set_offset(point(offset.x, drawn));
    record(state, target, drawn, cx);
}

/// The same glide sideways, settling on a multiple of `step` — a tile and its gap; `px(0.)` never settles.
pub fn smooth_x(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
    step: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    let id: ElementId = id.into();
    if motion::span(GLIDE, cx).is_none() {
        return;
    }
    let state = held(&id, "glide-x", window, cx);
    let offset = handle.offset();
    let limit = handle.max_offset().x;

    let mut target = match state.1.started {
        true => state.1.target + (offset.x - state.1.drawn),
        false => offset.x,
    };
    target = target.clamp(-limit, px(0.));
    // Snapping mid-glide would fight the wheel, so the row only settles once it has caught up.
    if step > px(0.) && (target - state.1.drawn).abs() < SETTLED {
        target = settle(target, step, limit);
    }

    let drawn = motion::length(id, target, GLIDE, window, cx);
    handle.set_offset(point(drawn, offset.y));
    record(state, target, drawn, cx);
}

/// A gap this long between wheel events starts a new gesture.
const GESTURE_GAP: Duration = Duration::from_millis(120);
/// How far a gesture travels before its direction is decided, so a touchpad's first wobble does not.
const DECIDE: f32 = 4.;

/// Which way the current wheel gesture runs, held for its whole length.
#[derive(Default, Clone, Copy)]
struct Gesture {
    sideways: Option<bool>,
    travel: Point<f32>,
    last: Option<Instant>,
}

impl Gesture {
    /// Some(sideways) once decided; the row takes sideways gestures and leaves the rest to the page.
    fn feed(&mut self, delta: Point<f32>, now: Instant) -> Option<bool> {
        if self
            .last
            .is_none_or(|last| now.duration_since(last) >= GESTURE_GAP)
        {
            *self = Gesture::default();
        }
        self.last = Some(now);
        if self.sideways.is_none() {
            self.travel.x += delta.x.abs();
            self.travel.y += delta.y.abs();
            if self.travel.x.max(self.travel.y) >= DECIDE {
                self.sideways = Some(self.travel.x > self.travel.y);
            }
        }
        self.sideways
    }
}

/// A sideways row's wheel; the row must be `overflow_x_hidden`, as GPUI's own listener mixes the axes.
pub fn sideways(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> impl Fn(&ScrollWheelEvent, &mut Window, &mut App) + 'static {
    let id: ElementId = id.into();
    let key = ElementId::Name(format!("{id:?}-gesture").into());
    let gesture = window.use_keyed_state(key, cx, |_, _| Gesture::default());
    let handle = handle.clone();
    move |event, window, cx| {
        let delta = event.delta.pixel_delta(window.line_height());
        if event.modifiers.shift && delta.y != px(0.) {
            nudge_x(&handle, -delta.y);
            window.refresh();
            cx.stop_propagation();
            return;
        }
        let now = Instant::now();
        let raw = Point::new(delta.x.as_f32(), delta.y.as_f32());
        match gesture.update(cx, |gesture, _| gesture.feed(raw, now)) {
            Some(true) => {
                nudge_x(&handle, -delta.x);
                window.refresh();
                cx.stop_propagation();
            }
            // A vertical page would read a purely sideways wobble as vertical travel.
            Some(false) if delta.y == px(0.) => cx.stop_propagation(),
            _ => {}
        }
    }
}

/// Move a horizontal scroller by `by`; [`smooth_x`] reads the new offset as target, so an arrow glides too.
pub fn nudge_x(handle: &ScrollHandle, by: Pixels) {
    let offset = handle.offset();
    let x = (offset.x - by).clamp(-handle.max_offset().x, px(0.));
    handle.set_offset(point(x, offset.y));
}

/// How much room a horizontal scroller has left, either way: what the arrows read.
pub fn room_x(handle: &ScrollHandle) -> (bool, bool) {
    let offset = handle.offset().x;
    let limit = handle.max_offset().x;
    (offset < px(-1.), offset > px(1.) - limit)
}

/// The tile edge nearest `offset`, keeping the far end reachable when it is not a whole step away.
fn settle(offset: Pixels, step: Pixels, limit: Pixels) -> Pixels {
    let (step, limit) = (step.as_f32(), limit.as_f32());
    if offset <= px(step * 0.5 - limit) {
        return px(-limit);
    }
    px(-((-offset.as_f32() / step).round() * step)).clamp(px(-limit), px(0.))
}

/// The glide this scroller left behind last frame, keyed off the element's own id.
fn held(
    id: &ElementId,
    axis: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> (gpui_kit::Entity<Glide>, Glide) {
    let key = ElementId::Name(format!("{id:?}-{axis}").into());
    let state = window.use_keyed_state(key, cx, |_, _| Glide::default());
    let held = *state.read(cx);
    (state, held)
}

/// Remember what this frame drew, so the next one can tell wheel from tween.
fn record(state: (gpui_kit::Entity<Glide>, Glide), target: Pixels, drawn: Pixels, cx: &mut App) {
    let (entity, held) = state;
    if held.target == target && held.drawn == drawn && held.started {
        return;
    }
    entity.update(cx, |glide, _| {
        glide.target = target;
        glide.drawn = drawn;
        glide.started = true;
    });
}

/// The same for a `uniform_list`, which keeps an ordinary handle underneath.
pub fn smooth_list(
    id: impl Into<ElementId>,
    handle: &UniformListScrollHandle,
    window: &mut Window,
    cx: &mut App,
) {
    let base = handle.0.borrow().base_handle.clone();
    smooth(id, &base, window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_settles_on_the_nearest_tile() {
        assert_eq!(settle(px(-220.), px(200.), px(1000.)), px(-200.));
        assert_eq!(settle(px(-120.), px(200.), px(1000.)), px(-200.));
        assert_eq!(settle(px(-80.), px(200.), px(1000.)), px(0.));
    }

    #[test]
    fn the_last_tile_stays_reachable() {
        // The end is 50px past the last whole step, which rounding would otherwise refuse to show.
        assert_eq!(settle(px(-1050.), px(200.), px(1050.)), px(-1050.));
    }

    #[test]
    fn a_row_never_settles_past_its_own_ends() {
        assert_eq!(settle(px(0.), px(200.), px(1000.)), px(0.));
        assert_eq!(settle(px(-1000.), px(200.), px(1000.)), px(-1000.));
    }

    fn feed(gesture: &mut Gesture, deltas: &[(f32, f32)], start: Instant) -> Vec<Option<bool>> {
        deltas
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                gesture.feed(
                    Point::new(x, y),
                    start + Duration::from_millis(10 * i as u64),
                )
            })
            .collect()
    }

    #[test]
    fn a_vertical_swipe_with_a_sideways_first_wobble_stays_vertical() {
        let mut gesture = Gesture::default();
        let seen = feed(
            &mut gesture,
            &[(1., 0.2), (0.5, 3.), (2., 9.), (3., 1.)],
            Instant::now(),
        );
        assert_eq!(seen, [None, None, Some(false), Some(false)]);
    }

    #[test]
    fn a_sideways_swipe_is_held_through_its_vertical_jitter() {
        let mut gesture = Gesture::default();
        let seen = feed(
            &mut gesture,
            &[(6., 1.), (0., 4.), (5., 0.)],
            Instant::now(),
        );
        assert_eq!(seen, [Some(true), Some(true), Some(true)]);
    }

    #[test]
    fn a_pause_starts_a_new_gesture() {
        let mut gesture = Gesture::default();
        let start = Instant::now();
        assert_eq!(gesture.feed(Point::new(8., 0.), start), Some(true));
        let later = start + GESTURE_GAP;
        assert_eq!(gesture.feed(Point::new(0., 8.), later), Some(false));
    }
}
