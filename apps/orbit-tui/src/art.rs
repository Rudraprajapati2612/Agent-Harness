use crate::theme::*;
use ratatui::prelude::*;
use std::f64::consts::TAU;
const FULL: [&str; 5] = [
    " ▄██████▄  ██████▄   ██████▄   ▀██▀ ████████",
    "██▀    ▀██ ██   ▀██  ██   ▀██   ██     ██   ",
    "██   ◦  ██ ██████▀   ██████▄    ██     ██   ",
    "██▄    ▄██ ██   ██   ██   ▄██   ██     ██   ",
    " ▀██████▀  ██   ▀██  ██████▀  ▄██▄    ██   ",
];
const SMALL: [&str; 3] = [
    "▄▀▀▀▄ █▀▀▄ █▀▀▄ ▀█▀ ▀▀█▀▀",
    "█ ◦ █ █▄▄▀ █▀▀▄  █    █  ",
    "▀▄▄▄▀ ▀  ▀ ▀▀▀  ▄█▄   ▀  ",
];

// Two vertical samples per cell. Project the back ring before the lit disk.
pub fn logo(small: bool, time: f64) -> Vec<Row> {
    let (w, h, rx, ry, a, b) = if small {
        (16, 10, 4.1, 3.5, 6.8, 1.55)
    } else {
        (24, 16, 6.2, 5.2, 10.6, 2.35)
    };
    let (cx, cy) = ((w - 1) as f64 / 2., (h - 1) as f64 / 2.);
    let norm = |x: usize, y: usize| ((x as f64 - cx) / rx, (y as f64 - cy) / ry);
    let (sin, cos) = (-0.44_f64).sin_cos();
    let project = |t: f64, a: f64, b: f64| {
        let x = a * t.cos();
        let y = b * t.sin();
        (
            (cx + x * cos - y * sin).round() as usize,
            (cy + x * sin + y * cos).round() as usize,
        )
    };
    let mut pixels = [[BG; 24]; 16];
    for (y, row) in pixels.iter_mut().take(h).enumerate() {
        for (x, p) in row.iter_mut().take(w).enumerate() {
            let (u, v) = norm(x, y);
            let z2 = 1. - u * u - v * v;
            if z2 < 0. {
                continue;
            }
            let z = z2.sqrt();
            let lon = u.atan2(z) + TAU * time / 36.;
            let lat = v.asin();
            let light = -0.54 * u - 0.56 * v
                + 0.63 * z
                + (lat * 5.2).sin() * 0.11
                + (lon * 2. + lat * 2.).cos() * 0.08
                + (lon * 3. - lat * 1.5).sin() * 0.04;
            *p = if light > 0.56 {
                AMBER
            } else if light > 0.18 {
                BRAND
            } else if light > -0.18 {
                DEEP
            } else {
                SHADE
            };
        }
    }
    for i in (0..160).rev() {
        let t = i as f64 * TAU / 160.;
        let (x, y) = project(t, a, b);
        let p = &mut pixels[y][x];
        if t.sin() >= 0. {
            *p = if t.sin() > 0.65 { BRAND } else { AMBER }
        } else if *p == BG {
            *p = DEEP
        }
    }
    let mut rows = Vec::new();
    for y in (0..h).step_by(2) {
        let mut l = Row::default();
        for x in 0..w {
            let (top, bot) = (pixels[y][x], pixels[y + 1][x]);
            l.push_span(match (top, bot) {
                (BG, BG) => s(" ", BG),
                (BG, b) => s("▄", b),
                (t, b) if t == b => s("█", t),
                _ => s("▀", top).bg(bot),
            });
        }
        rows.push(l);
    }
    for (offset, ch, color) in [(0.44, "·", MUTED), (0.22, "◦", PATH), (0., "◆", CYAN)] {
        let t = 1.08 + TAU * time / 8. - offset;
        let (x, y) = project(t, a * 1.06, b * 1.12);
        let (u, v) = norm(x, y);
        if t.sin() < 0. && u * u + v * v <= 1. {
            continue;
        }
        let top = pixels[y & !1][x];
        rows[y / 2].spans[x] = s(ch, color).bg(if top == BG { pixels[y | 1][x] } else { top });
    }
    let (letters, colors): (&[&str], &[Color]) = if small {
        (&SMALL, &[AMBER, BRAND, DEEP])
    } else {
        (&FULL, &[AMBER, BRAND, BRAND, DEEP, DEEP])
    };
    for (i, word) in letters.iter().enumerate() {
        let row = &mut rows[i + usize::from(!small)];
        row.push_span("  ");
        for c in word.chars() {
            row.push_span(s(c.to_string(), if c == '◦' { CYAN } else { colors[i] }).bold())
        }
    }
    rows[h / 2 - 2 + usize::from(small)].spans.extend([
        s("  Orbit v0.1.0", TEXT).bold(),
        s(" │ ", MUTED),
        s("Intelligence. Without waste.", SECOND),
    ]);
    rows
}
