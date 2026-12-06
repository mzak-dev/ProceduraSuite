//! Shell micro-animations: short ease-out transitions for colour, size and position changes.
//!
//! Time comes from egui's input clock so tweens stay deterministic across frames.

use bevy_egui::egui::{self, Color32, Id, Pos2, Shape, Stroke};

/// Button press.
pub(crate) const PRESS: f32 = 0.08;
/// Colours, pills, toggles, cross-fades.
pub(crate) const FAST: f32 = 0.15;
/// Panels and toasts sliding in.
pub(crate) const MED: f32 = 0.24;

/// Fraction of `[a, b]` covered by `p`, clamped to `0..=1`.
pub(crate) fn lerp_t(p: f32, a: f32, b: f32) -> f32 {
    ((p - a) / (b - a)).clamp(0.0, 1.0)
}

/// Cubic ease-out.
pub(crate) fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

/// Opaque colour from `0xRRGGBB`.
pub(crate) fn hex(value: u32) -> Color32 {
    let [_, r, g, b] = value.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// Gamma-space blend of `a` towards `b`.
pub(crate) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Frame time as `f32`; only differences of nearby timestamps are used so precision is plentiful.
#[expect(clippy::cast_possible_truncation, reason = "tween times are short differences")]
fn seconds(delta: f64) -> f32 {
    delta as f32
}

#[derive(Debug, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    t0: f64,
}

fn tween_at(from: f32, to: f32, dt: f32, secs: f32) -> (f32, bool) {
    if secs <= 0.0 || dt >= secs {
        return (to, true);
    }
    (from + (to - from) * ease_out((dt / secs).max(0.0)), false)
}

/// A value easing towards `target`; retargeting mid-flight starts from the current value.
pub(crate) fn ease(ctx: &egui::Context, id: Id, target: f32, secs: f32) -> f32 {
    let now = ctx.input(|input| input.time);
    let tween = ctx.data_mut(|data| {
        let tween = data.get_temp_mut_or_insert_with(id, || Tween {
            from: target,
            to: target,
            t0: now,
        });
        #[expect(clippy::float_cmp, reason = "the target is only ever assigned, never computed")]
        if tween.to != target {
            let (current, _) = tween_at(tween.from, tween.to, seconds(now - tween.t0), secs);
            *tween = Tween {
                from: current,
                to: target,
                t0: now,
            };
        }
        *tween
    });
    let (value, done) = tween_at(tween.from, tween.to, seconds(now - tween.t0), secs);
    if !done {
        ctx.request_repaint();
    }
    value
}

/// 0 → 1 on the first frame an element is drawn, also after a gap (a panel opened again).
pub(crate) fn appear(ctx: &egui::Context, id: Id, secs: f32) -> f32 {
    // Two separate calls: the context holds a lock inside `input`.
    let now = ctx.input(|input| input.time);
    let frame = ctx.cumulative_frame_nr();
    let t0 = ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_insert_with::<(u64, f64)>(id, || (frame, now));
        if state.0 + 1 < frame {
            state.1 = now;
        }
        state.0 = frame;
        state.1
    });
    let (value, done) = tween_at(0.0, 1.0, seconds(now - t0), secs);
    if !done {
        ctx.request_repaint();
    }
    value
}

/// Flash after a value changed: opacity 0.35 → 0 over [`MED`].
pub(crate) fn flash(ctx: &egui::Context, id: Id, changed: bool) -> f32 {
    let now = ctx.input(|input| input.time);
    let t0 = ctx.data_mut(|data| {
        let t = data.get_temp_mut_or_insert_with::<f64>(id, || f64::NEG_INFINITY);
        if changed {
            *t = now;
        }
        *t
    });
    let dt = seconds(now - t0);
    if dt < MED {
        ctx.request_repaint();
        0.35 * (1.0 - dt / MED)
    } else {
        0.0
    }
}

/// Scale of a pressed button (0.96 over [`PRESS`]), for [`scaled`].
pub(crate) fn press(ctx: &egui::Context, response: &egui::Response) -> f32 {
    let target = if response.is_pointer_button_down_on() {
        0.96
    } else {
        1.0
    };
    ease(ctx, response.id.with("press"), target, PRESS)
}

/// `rect` scaled around its centre.
pub(crate) fn scaled(rect: egui::Rect, scale: f32) -> egui::Rect {
    egui::Rect::from_center_size(rect.center(), rect.size() * scale)
}

/// Spinner: a three-quarter arc turning once per 0.8 s.
pub(crate) fn spinner(painter: &egui::Painter, centre: Pos2, radius: f32, colour: Color32, width: f32) {
    let t = seconds(painter.ctx().input(|input| input.time));
    let start = t / 0.8 * std::f32::consts::TAU;
    let points: Vec<Pos2> = (0..=24u8)
        .map(|k| start + f32::from(k) / 24.0 * 1.5 * std::f32::consts::PI)
        .map(|angle| centre + egui::vec2(angle.cos(), angle.sin()) * radius)
        .collect();
    painter.add(Shape::line(points, Stroke::new(width, colour)));
    painter.ctx().request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_hits_both_ends_and_is_monotonic() {
        let values: Vec<f32> = (0..=20u8).map(|k| ease_out(f32::from(k) / 20.0)).collect();
        assert!(values.first().is_some_and(|first| first.abs() < f32::EPSILON));
        assert!(values.last().is_some_and(|last| (last - 1.0).abs() < f32::EPSILON));
        assert!(values.windows(2).all(|pair| pair[1] >= pair[0]));
    }

    #[test]
    fn tween_reaches_target_and_runs_ahead_at_half_time() {
        assert!(tween_at(0.0, 10.0, 0.2, 0.15).1);
        let (mid, done) = tween_at(0.0, 10.0, 0.075, 0.15);
        assert!(
            !done && mid > 5.0 && mid < 10.0,
            "ease-out is past halfway at half time: {mid}"
        );
        assert!(tween_at(3.0, 7.0, 1.0, 0.0).1);
    }

    #[test]
    fn hex_unpacks_channels() {
        assert_eq!(hex(0x00e8_735a), Color32::from_rgb(0xe8, 0x73, 0x5a));
    }
}
