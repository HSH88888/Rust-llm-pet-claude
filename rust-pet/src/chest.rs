//! 가슴 LED 창 애니메이션 `v1.4.0` — 로봇이 지금 마음을 9×7 점 화면으로 보여 준다.
//!
//! 30감정마다 다른 그림(하트 박동·비·zzz·레이더·불꽃놀이·배터리…)을, 4강도마다 다른 세기로
//! **러스트가 프레임까지 계산**한다. 화면은 [`chest_table_json`] 을 한 번 받아 두고,
//! 로봇마다 [`chest_json`] 이 알려 주는 (감정, 강도, 속도)대로 점만 찍는다.
//!
//! 한 프레임은 7줄 × 9칸의 밝기(0..9) 숫자 문자열이다.

use crate::states::{state, EMOTION_COUNT, VARIANT_COUNT};
use crate::world::Pet;

pub const W: usize = 9;
pub const H: usize = 7;
pub const FRAMES: usize = 8;

type Frame = [[u8; W]; H];

const HEART: [&str; H] = [
    ".##...##.",
    "####.####",
    "#########",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
];
const SMILE: [&str; H] = [
    ".........",
    "..#...#..",
    "..#...#..",
    ".........",
    ".#.....#.",
    "..#####..",
    ".........",
];
const QUESTION: [&str; H] = [
    "...###...",
    "..#...#..",
    "......#..",
    ".....#...",
    "....#....",
    ".........",
    "....#....",
];
const EXCLAIM: [&str; H] = [
    "...###...",
    "...###...",
    "...###...",
    "....#....",
    "....#....",
    ".........",
    "....#....",
];
const STAR: [&str; H] = [
    "....#....",
    "...###...",
    "#########",
    ".#######.",
    "..#####..",
    ".##...##.",
    "##.....##",
];
const FLOWER: [&str; H] = [
    "...#.#...",
    "..##+##..",
    "...#+#...",
    "..##+##..",
    "...#.#...",
    "....#....",
    "...###...",
];
const DROP: [&str; H] = [
    "....#....",
    "....#....",
    "...###...",
    "..#####..",
    "..#####..",
    "...###...",
    ".........",
];
const BOWL: [&str; H] = [
    "..+.+.+..",
    ".+.+.+...",
    ".........",
    "#########",
    ".#######.",
    "..#####..",
    ".........",
];
const BLUSH: [&str; H] = [
    ".........",
    ".........",
    "##.....##",
    "###...###",
    "##.....##",
    ".........",
    ".........",
];

fn glyph(rows: &[&str; H]) -> Frame {
    let mut f = [[0u8; W]; H];
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().take(W).enumerate() {
            f[y][x] = match c {
                '#' => 9,
                '+' => 5,
                _ => 0,
            };
        }
    }
    f
}

fn blank() -> Frame {
    [[0u8; W]; H]
}

fn scale(f: &Frame, k: f32) -> Frame {
    let mut o = *f;
    for row in o.iter_mut() {
        for v in row.iter_mut() {
            *v = ((*v as f32) * k).round().clamp(0.0, 9.0) as u8;
        }
    }
    o
}

fn shift(f: &Frame, dx: i32, dy: i32) -> Frame {
    let mut o = blank();
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let (sx, sy) = (x - dx, y - dy);
            if sx >= 0 && sy >= 0 && sx < W as i32 && sy < H as i32 {
                o[y as usize][x as usize] = f[sy as usize][sx as usize];
            }
        }
    }
    o
}

fn add(a: &mut Frame, b: &Frame) {
    for y in 0..H {
        for x in 0..W {
            a[y][x] = a[y][x].max(b[y][x]);
        }
    }
}

fn dot(f: &mut Frame, x: i32, y: i32, v: u8) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        let c = &mut f[y as usize][x as usize];
        *c = (*c).max(v.min(9));
    }
}

/// 작은 결정적 해시(같은 감정이면 늘 같은 반짝임).
fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^ (h >> 13)
}

/// 강도(0..3) → 0.55..1.0
fn level(v: usize) -> f32 {
    0.55 + 0.15 * v as f32
}

// ---------------------------------------------------------------- 애니메이션 종류

fn pulse(g: &Frame, v: usize, double: bool) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let t = i as f32 / FRAMES as f32;
            let beat = if double {
                // 두근-두근: 두 번 뛰고 쉰다
                let a = (-((t - 0.1) * 14.0).powi(2)).exp();
                let b = (-((t - 0.35) * 14.0).powi(2)).exp();
                (a + b).min(1.0)
            } else {
                0.5 + 0.5 * (t * std::f32::consts::TAU).cos()
            };
            scale(g, (0.35 + 0.65 * beat) * level(v))
        })
        .collect()
}

fn bob(g: &Frame, v: usize) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let dy = if (i / 2) % 2 == 0 { 0 } else { -1 };
            scale(&shift(g, 0, dy), level(v))
        })
        .collect()
}

fn blink(g: &Frame, v: usize, fast: bool) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let on = if fast { i % 2 == 0 } else { i < 5 };
            if on {
                scale(g, level(v))
            } else {
                scale(g, 0.15)
            }
        })
        .collect()
}

fn wave(v: usize, amp: f32, cycles: f32, dim: f32, thick: bool) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for x in 0..W {
                let ph = (x as f32 / W as f32 * cycles + i as f32 / FRAMES as f32) * std::f32::consts::TAU;
                let y = 3.0 + amp * (0.6 + 0.2 * v as f32) * ph.sin();
                let yi = y.round() as i32;
                let b = (9.0 * dim * level(v)) as u8;
                dot(&mut f, x as i32, yi, b);
                if thick {
                    dot(&mut f, x as i32, yi + 1, b / 2 + 1);
                    dot(&mut f, x as i32, yi + 2, b / 3);
                }
            }
            f
        })
        .collect()
}

fn rain(v: usize, heavy: bool, flash: bool) -> Vec<Frame> {
    let drops = 3 + v + if heavy { 3 } else { 0 };
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for d in 0..drops {
                let x = (hash(d as u32, 7) % W as u32) as i32;
                let off = (hash(d as u32, 11) % FRAMES as u32) as i32;
                let y = (i as i32 + off) % (H as i32 + 1) - 1;
                dot(&mut f, x, y, 8);
                dot(&mut f, x, y - 1, 3);
            }
            // 먹구름 한 줄
            for x in 0..W {
                dot(&mut f, x as i32, 0, 4);
            }
            if flash && i == 3 {
                f = scale(&f, 1.0);
                for row in f.iter_mut() {
                    for c in row.iter_mut() {
                        *c = (*c).max(6);
                    }
                }
            }
            f
        })
        .collect()
}

fn equalizer(v: usize, seed: u32) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for x in 0..W {
                let h = 1 + (hash(x as u32 + seed, i as u32) % (2 + v as u32 + 2)) as i32;
                for k in 0..h.min(H as i32) {
                    dot(&mut f, x as i32, H as i32 - 1 - k, 9 - (k as u8).min(4));
                }
            }
            f
        })
        .collect()
}

fn radar(v: usize) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            let a = i as f32 / FRAMES as f32 * std::f32::consts::TAU;
            for r in 0..5 {
                let x = 4.0 + a.cos() * r as f32;
                let y = 3.0 + a.sin() * r as f32 * 0.8;
                dot(&mut f, x.round() as i32, y.round() as i32, (9.0 * level(v)) as u8);
                let ta = a - 0.5;
                let tx = 4.0 + ta.cos() * r as f32;
                let ty = 3.0 + ta.sin() * r as f32 * 0.8;
                dot(&mut f, tx.round() as i32, ty.round() as i32, 3);
            }
            dot(&mut f, 4, 3, 9);
            f
        })
        .collect()
}

fn spiral(v: usize, fast: bool) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            let spin = if fast { 2.0 } else { 1.0 };
            for k in 0..(4 + v) {
                let a = k as f32 * 0.9 + i as f32 / FRAMES as f32 * std::f32::consts::TAU * spin;
                let r = 0.6 + k as f32 * 0.55;
                let x = 4.0 + a.cos() * r;
                let y = 3.0 + a.sin() * r * 0.8;
                dot(&mut f, x.round() as i32, y.round() as i32, 9 - (k as u8).min(6));
            }
            f
        })
        .collect()
}

fn sparkle(v: usize, base: Option<&Frame>, seed: u32) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = base.map(|g| scale(g, 0.6 * level(v))).unwrap_or_else(blank);
            for k in 0..(3 + 2 * v) as u32 {
                let x = (hash(k + seed, i as u32 / 2) % W as u32) as i32;
                let y = (hash(k + seed + 91, i as u32 / 2) % H as u32) as i32;
                dot(&mut f, x, y, if (i + k as usize) % 2 == 0 { 9 } else { 5 });
            }
            f
        })
        .collect()
}

fn ring(v: usize, center: Option<&Frame>) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = center.map(|g| scale(g, level(v))).unwrap_or_else(blank);
            let r = i as f32 * 0.7;
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                let x = 4.0 + a.cos() * r;
                let y = 3.0 + a.sin() * r * 0.8;
                dot(&mut f, x.round() as i32, y.round() as i32, (9.0 - i as f32).max(2.0) as u8);
            }
            f
        })
        .collect()
}

fn zzz(v: usize) -> Vec<Frame> {
    const Z: [(i32, i32); 7] = [(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)];
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for k in 0..2 {
                let t = (i + k * 4) % FRAMES;
                let ox = 1 + t as i32 / 2 + k as i32;
                let oy = 4 - t as i32 / 2;
                let b = (9.0 * level(v) * (1.0 - t as f32 / FRAMES as f32 * 0.6)) as u8;
                for &(dx, dy) in &Z {
                    dot(&mut f, ox + dx, oy + dy, b);
                }
            }
            f
        })
        .collect()
}

fn battery(v: usize) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for x in 0..8 {
                dot(&mut f, x, 1, 6);
                dot(&mut f, x, 5, 6);
            }
            for y in 1..6 {
                dot(&mut f, 0, y, 6);
                dot(&mut f, 7, y, 6);
            }
            dot(&mut f, 8, 2, 6);
            dot(&mut f, 8, 3, 6);
            dot(&mut f, 8, 4, 6);
            // 남은 칸 — 강도가 셀수록 더 바닥, 마지막 칸이 깜빡인다
            let cells = (3 - v.min(3)) as i32;
            for c in 0..cells.max(1) {
                let on = c > 0 || i % 2 == 0;
                if on {
                    for y in 2..5 {
                        dot(&mut f, 1 + c, y, 9);
                    }
                }
            }
            f
        })
        .collect()
}

fn stripes(v: usize, fast: bool) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            let step = if fast { i * 2 } else { i };
            for y in 0..H {
                for x in 0..W {
                    if (x + y + step) % 4 == 0 {
                        dot(&mut f, x as i32, y as i32, (9.0 * level(v)) as u8);
                    }
                }
            }
            f
        })
        .collect()
}

fn glitch(v: usize, seed: u32) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for y in 0..H {
                let h = hash(y as u32 + seed, i as u32);
                if h % 3 == 0 {
                    continue;
                }
                let start = (h % W as u32) as usize;
                let len = 2 + (h >> 8) as usize % (3 + v);
                for x in start..(start + len).min(W) {
                    dot(&mut f, x as i32, y as i32, 4 + (h % 6) as u8);
                }
            }
            f
        })
        .collect()
}

fn flame(v: usize) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for x in 0..W {
                let h = 2 + (hash(x as u32, i as u32) % (2 + v as u32 + 1)) as i32;
                let center = 4 - (x as i32 - 4).abs() / 2;
                let hh = (h + center / 2).min(H as i32);
                for k in 0..hh {
                    dot(&mut f, x as i32, H as i32 - 1 - k, (9 - k * 2).max(2) as u8);
                }
            }
            f
        })
        .collect()
}

fn orbit(v: usize) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            for k in 0..3 {
                let a = i as f32 / FRAMES as f32 * std::f32::consts::TAU + k as f32 * 2.09;
                let x = 4.0 + a.cos() * 3.0;
                let y = 3.0 + a.sin() * 2.0;
                dot(&mut f, x.round() as i32, y.round() as i32, (9.0 * level(v)) as u8);
            }
            dot(&mut f, 4, 3, 4);
            f
        })
        .collect()
}

fn slide_down(g: &Frame, v: usize, dx: i32) -> Vec<Frame> {
    (0..FRAMES)
        .map(|i| scale(&shift(g, dx, i as i32 / 2 - 2), level(v)))
        .collect()
}

fn fill_shrink(v: usize) -> Vec<Frame> {
    // 안도 — 숨을 길게 내쉬듯 물결이 잦아든다.
    (0..FRAMES)
        .map(|i| {
            let mut f = blank();
            let amp = 2.4 * (1.0 - i as f32 / FRAMES as f32);
            for x in 0..W {
                let y = 3.0 + amp * ((x as f32) * 0.9 + i as f32).sin();
                dot(&mut f, x as i32, y.round() as i32, (9.0 * level(v)) as u8);
            }
            f
        })
        .collect()
}

/// 감정 e(0..29) · 강도 v(0..3)의 프레임.
pub fn frames(e: usize, v: usize) -> Vec<Frame> {
    let v = v.min(VARIANT_COUNT - 1);
    let seed = e as u32 * 31 + v as u32;
    match e {
        0 => {
            let mut fr = bob(&glyph(&SMILE), v);
            for (i, f) in sparkle(v, None, seed).iter().enumerate() {
                if v >= 2 {
                    add(&mut fr[i], &scale(f, 0.5));
                }
            }
            fr
        }
        1 => pulse(&glyph(&HEART), v, true),
        2 => pulse(&glyph(&HEART), v, false),
        3 => sparkle(v, Some(&glyph(&DROP)), seed),
        4 => bob(&glyph(&STAR), v),
        5 => pulse(&glyph(&FLOWER), v, false),
        6 => wave(v, 1.6, 1.0, 1.0, true),
        7 => equalizer(v, seed),
        8 => wave(v, 2.4, 2.0, 1.0, false),
        9 => bob(&glyph(&QUESTION), v),
        10 => radar(v),
        11 => wave(v, 1.0, 0.6, 0.8, false),
        12 => wave(v, 1.4, 0.4, 0.5, false),
        13 => zzz(v),
        14 => spiral(v, false),
        15 => blink(&glyph(&BOWL), v, false),
        16 => pulse(&glyph(&BLUSH), v, false),
        17 => ring(v, Some(&glyph(&EXCLAIM))),
        18 => slide_down(&glyph(&DROP), v, 3),
        19 => orbit(v),
        20 => fill_shrink(v),
        21 => pulse(&scale(&glyph(&HEART), 0.7), v, false),
        22 => bob(&scale(&glyph(&DROP), 0.6), v),
        23 => rain(v, false, false),
        24 => stripes(v, false),
        25 => rain(v, true, true),
        26 => flame(v),
        27 => blink(&glyph(&EXCLAIM), v, true),
        28 => glitch(v, seed),
        _ => battery(v),
    }
}

/// 이 감정 애니메이션의 재생 속도(초당 프레임) — 강도가 셀수록 빠르다.
pub fn fps(e: usize, v: usize) -> f32 {
    let base = match e {
        1 | 7 | 8 | 17 | 27 | 28 => 9.0,
        12 | 13 | 14 | 20 | 21 | 22 | 29 => 3.0,
        _ => 5.5,
    };
    base * (0.8 + 0.15 * v as f32)
}

fn frame_str(f: &Frame) -> String {
    let mut s = String::with_capacity(W * H);
    for row in f {
        for &c in row {
            s.push((b'0' + c.min(9)) as char);
        }
    }
    s
}

/// 120 상태 전부의 프레임 표 — 화면이 한 번 받아 둔다.
/// `{"w":9,"h":7,"frames":8,"states":[{"id":0,"fps":..,"f":["...63자", ...]}, ...]}`
pub fn chest_table_json() -> String {
    let mut o = String::with_capacity(70_000);
    o.push_str(&format!("{{\"w\":{W},\"h\":{H},\"frames\":{FRAMES},\"states\":["));
    for e in 0..EMOTION_COUNT {
        for v in 0..VARIANT_COUNT {
            let id = e * VARIANT_COUNT + v;
            if id > 0 {
                o.push(',');
            }
            o.push_str(&format!("{{\"id\":{id},\"fps\":{},\"f\":[", (fps(e, v) * 10.0).round() / 10.0));
            for (k, f) in frames(e, v).iter().enumerate() {
                if k > 0 {
                    o.push(',');
                }
                o.push('"');
                o.push_str(&frame_str(f));
                o.push('"');
            }
            o.push_str("]}");
        }
    }
    o.push_str("]}");
    o
}

/// 로봇 한 마리의 가슴 창 — 지금 상태 id, LED 색, 밝기(기운), 속도 배율.
/// 대화 중이면 빨라지고, 집에서 자면 아주 어둡고 느리다.
pub fn chest_json(p: &Pet, clock: f32) -> String {
    let id = p.state_id as usize;
    let st = state(id);
    let sleeping = p.at_home && p.energy < 0.6;
    let glow = if sleeping { 0.25 } else { 0.45 + 0.55 * p.energy.clamp(0.0, 1.0) };
    let speed = if sleeping { 0.5 } else { 0.85 + 0.3 * p.confidence.clamp(0.0, 1.0) };
    // 같은 표정이어도 로봇마다 박자가 살짝 어긋나게
    let phase = ((p.id as f32 * 0.37 + clock * 0.0) % 1.0 * 100.0).round() / 100.0;
    format!(
        "{{\"id\":{},\"color\":[{},{},{}],\"glow\":{},\"speed\":{},\"phase\":{}}}",
        id,
        st.color[0],
        st.color[1],
        st.color[2],
        (glow * 100.0).round() / 100.0,
        (speed * 100.0).round() / 100.0,
        phase
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_state_has_eight_full_frames() {
        for e in 0..EMOTION_COUNT {
            for v in 0..VARIANT_COUNT {
                let fr = frames(e, v);
                assert_eq!(fr.len(), FRAMES, "{e}/{v}");
                // 적어도 한 프레임은 켜져 있다.
                assert!(fr.iter().any(|f| f.iter().flatten().any(|&c| c > 0)), "{e}/{v} 가 비었다");
                // 움직인다 — 모든 프레임이 똑같지 않다.
                let uniq: HashSet<String> = fr.iter().map(frame_str).collect();
                assert!(uniq.len() >= 2, "{e}/{v} 가 멈춰 있다");
            }
        }
    }

    #[test]
    fn thirty_emotions_draw_thirty_different_pictures() {
        let pics: HashSet<String> = (0..EMOTION_COUNT)
            .map(|e| frames(e, 1).iter().map(frame_str).collect::<Vec<_>>().join("|"))
            .collect();
        assert_eq!(pics.len(), EMOTION_COUNT);
    }

    #[test]
    fn stronger_feelings_glow_brighter_or_faster() {
        for e in 0..EMOTION_COUNT {
            let sum = |v: usize| -> u32 { frames(e, v).iter().flatten().flatten().map(|&c| c as u32).sum() };
            assert!(sum(3) >= sum(0) || fps(e, 3) > fps(e, 0), "{e}");
        }
    }

    #[test]
    fn table_json_has_all_120_states() {
        let j = chest_table_json();
        assert!(j.starts_with("{\"w\":9,\"h\":7"));
        assert_eq!(j.matches("\"fps\":").count(), 120);
        // 한 프레임은 63칸
        let first = j.split("\"f\":[\"").nth(1).unwrap();
        assert_eq!(first.find('"').unwrap(), W * H);
    }
}
