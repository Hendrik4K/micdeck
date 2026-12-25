//! The shiver of the tray icon when the microphone gets muted or live again:
//! it starts at once and fast, like the sound that comes with it, and swings
//! out ever more slowly. Meanwhile the new colour runs once around the ring. Calculated from
//! the two still icons.

use std::f32::consts::TAU;
use std::time::Duration;

/// How long it shakes, and how long each picture shows.
pub const LENGTH: Duration = Duration::from_millis(900);
pub const STEP: Duration = Duration::from_millis(20);

/// Left and right this many times.
const SWINGS: f32 = 4.5;
/// At its strongest: sideways (share of the icon), tilt (radians), and
/// smaller by this share, so that nothing is cut off at the edges.
const SHIFT: f32 = 0.085;
const TILT: f32 = 0.16;
const SHRINK: f32 = 0.13;
/// Full strength is reached after this part of the time.
const START: f32 = 0.05;
/// The new colour is all the way around after this part of the time, which is
/// about when the second note of the sound fades.
const AROUND: f32 = 0.5;
/// How soft the edge of the new colour is, in radians.
const EDGE: f32 = 0.5;

/// How strongly it shakes (0 to 1) and where in the swing it is (-1 left, 1
/// right) at `t` from 0 to 1. Strong and fast first, then weaker and slower.
fn swing(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let strength = (t / START).min(1.0) * (1.0 - t).powf(1.2);
    let done = 1.0 - (1.0 - t).powi(2);
    (strength, strength * (TAU * SWINGS * done).sin())
}

type Hsv = [f32; 3];

fn to_hsv([r, g, b]: [f32; 3]) -> Hsv {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if max > 0.0 { d / max } else { 0.0 }, max]
}

fn to_rgb([h, s, v]: Hsv) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

/// From one colour to the other around the colour wheel: green turns red by
/// way of yellow and orange, not of a muddy brown.
fn blend(a: [f32; 3], b: [f32; 3], x: f32) -> [f32; 3] {
    let (a, b) = (to_hsv(a), to_hsv(b));
    let turn = (b[0] - a[0] + 0.5).rem_euclid(1.0) - 0.5;
    to_rgb([(a[0] + turn * x).rem_euclid(1.0), a[1] + (b[1] - a[1]) * x, a[2] + (b[2] - a[2]) * x])
}

/// Middle of what differs between two icons, in pixels: the ring.
fn middle(from: &[[u8; 4]], to: &[[u8; 4]], n: usize) -> (f32, f32) {
    let (mut x, mut y, mut all) = (0.0, 0.0, 0.0);
    for (i, (f, t)) in from.iter().zip(to).enumerate() {
        let weight: f32 = f.iter().zip(t).map(|(a, b)| f32::from(a.abs_diff(*b))).sum();
        x += weight * ((i % n) as f32 + 0.5);
        y += weight * ((i / n) as f32 + 0.5);
        all += weight;
    }
    if all > 0.0 { (x / all, y / all) } else { (n as f32 / 2.0, n as f32 / 2.0) }
}

/// How much of the new colour (0 to 1) a point has at `t`, seen from the
/// middle of the ring. It starts at the top and runs clockwise.
fn painted(dx: f32, dy: f32, t: f32) -> f32 {
    let angle = dx.atan2(-dy).rem_euclid(TAU);
    let front = (t / AROUND).clamp(0.0, 1.0) * (TAU + EDGE);
    ((front - angle) / EDGE).clamp(0.0, 1.0)
}

/// The picture at `t` (0 to 1) as RGBA, `out` pixels wide. `from` and `to`
/// are icons of `size` pixels.
pub fn frame(from: &[u8], to: &[u8], size: u32, out: u32, t: f32) -> Vec<u8> {
    let n = size as usize;
    let (from, to) = (from.as_chunks::<4>().0, to.as_chunks::<4>().0);
    let (mx, my) = middle(from, to, n);
    // Colours multiplied by their alpha, so clear pixels do not bleed in.
    let pixels: Vec<[f32; 4]> = from
        .iter()
        .zip(to)
        .enumerate()
        .map(|(i, (f, new))| {
            let mix = painted((i % n) as f32 + 0.5 - mx, (i / n) as f32 + 0.5 - my, t);
            let rgb = |p: &[u8; 4]| [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0);
            let color = if f == new { rgb(f) } else { blend(rgb(f), rgb(new), mix) };
            let alpha = (f32::from(f[3]) + (f32::from(new[3]) - f32::from(f[3])) * mix) / 255.0;
            [color[0] * alpha, color[1] * alpha, color[2] * alpha, alpha]
        })
        .collect();
    let at = |x: i32, y: i32| {
        let inside = (0..n as i32).contains(&x) && (0..n as i32).contains(&y);
        if inside { pixels[y as usize * n + x as usize] } else { [0.0; 4] }
    };
    // Between four pixels.
    let sample = |x: f32, y: f32| {
        let (x, y) = (x - 0.5, y - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
        std::array::from_fn::<f32, 4, _>(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
    };
    let (strength, swing) = swing(t);
    let (sin, cos) = (swing * TILT).sin_cos();
    let zoom = 1.0 / (1.0 - SHRINK * strength);
    /// Samples per pixel and direction.
    const FINE: u32 = 4;
    let mut data = Vec::with_capacity((out * out * 4) as usize);
    for i in 0..out * out {
        let mut sum = [0.0f32; 4];
        for j in 0..FINE * FINE {
            let pos = |pixel: u32, part: u32| (pixel as f32 + (part as f32 + 0.5) / FINE as f32) / out as f32 - 0.5;
            // From the picture back to the still icon.
            let (x, y) = ((pos(i % out, j % FINE) - swing * SHIFT) * zoom, pos(i / out, j / FINE) * zoom);
            let (x, y) = (x * cos + y * sin, y * cos - x * sin);
            let p = sample((x + 0.5) * size as f32, (y + 0.5) * size as f32);
            sum = std::array::from_fn(|k| sum[k] + p[k]);
        }
        let alpha = sum[3] / (FINE * FINE) as f32;
        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        for c in &sum[..3] {
            data.push(if sum[3] > 0.0 { byte(c / sum[3]) } else { 0 });
        }
        data.push(byte(alpha));
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_fast_and_swings_out() {
        for t in [0.0, 1.0] {
            assert!(swing(t).1.abs() < 0.001, "{t}");
        }
        // Moments at which it passes the middle: further and further apart.
        let mut crossings = vec![];
        for i in 1..1000 {
            let (a, b) = (swing((i - 1) as f32 / 1000.0).1, swing(i as f32 / 1000.0).1);
            if a * b < 0.0 {
                crossings.push(i);
            }
        }
        assert!(crossings.len() as f32 >= SWINGS * 2.0 - 2.0);
        let gaps: Vec<i32> = crossings.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.windows(2).all(|g| g[1] >= g[0]), "{gaps:?}");
        // It has moved visibly within the first tenth of a second.
        let early = (0..=10).map(|i| swing(i as f32 / 100.0).1.abs()).fold(0.0, f32::max);
        let late = (90..=100).map(|i| swing(i as f32 / 100.0).1.abs()).fold(0.0, f32::max);
        assert!(early > 0.7 && late < 0.1, "{early} {late}");
    }

    #[test]
    fn green_turns_red_by_way_of_yellow() {
        let (green, red) = ([0.2, 0.9, 0.3], [0.95, 0.3, 0.3]);
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
        assert!(close(blend(green, red, 0.0), green));
        assert!(close(blend(green, red, 1.0), red));
        let [r, g, b] = blend(green, red, 0.5);
        assert!(r > 0.7 && g > 0.7 && b < 0.5, "{r} {g} {b}");
    }

    #[test]
    fn the_new_colour_runs_clockwise_from_the_top() {
        let (right, below, left) = ((1.0, 0.0), (0.0, 1.0), (-1.0, 0.0));
        let at = |(x, y), part: f32| painted(x, y, part * AROUND);
        assert_eq!([right, below, left].map(|p| at(p, 0.0)), [0.0; 3]);
        assert_eq!([right, below, left].map(|p| at(p, 0.4)), [1.0, 0.0, 0.0]);
        assert_eq!([right, below, left].map(|p| at(p, 0.65)), [1.0, 1.0, 0.0]);
        assert_eq!([right, below, left].map(|p| at(p, 1.0)), [1.0; 3]);
        assert_eq!(painted(-0.01, -1.0, AROUND), 1.0, "just before the top again");
    }

    #[test]
    fn begins_with_one_icon_and_ends_with_the_other() {
        // Two flat colours, half see-through.
        let icon = |c: [u8; 4]| c.repeat(16 * 16);
        let (green, red) = (icon([50, 230, 80, 128]), icon([240, 80, 80, 128]));
        let middle = |t: f32| {
            let f = frame(&green, &red, 16, 24, t);
            assert_eq!(f.len(), 24 * 24 * 4);
            let i = (12 * 24 + 12) * 4;
            [f[i], f[i + 1], f[i + 2], f[i + 3]]
        };
        let close = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(close(middle(0.0), [50, 230, 80, 128]));
        assert!(close(middle(1.0), [240, 80, 80, 128]));
    }
}
