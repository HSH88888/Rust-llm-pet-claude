//! 마을 배치 `v1.4.0` — 땅·공원·집·상가 거리·놀이터·마을 순환 트랙의 좌표를 **한 곳에서** 정한다.
//!
//! 화면(pet3d.js)은 이 값을 [`layout_json`] 으로 받아 그리기만 한다. 그래서 러스트의 이동·충돌
//! 판단과 화면의 구조물 위치가 어긋나지 않는다.
//!
//! 좌표 규약: 방위각 `a` 의 점은 `(x, z) = (sin a · r, cos a · r)` (집 방위각과 같은 규약).
//!
//! ```text
//!                 ┌──────────── 순환 트랙 (반지름 22) ────────────┐
//!                 │   집 10채 (반지름 17, 18°+36°×i)              │
//!                 │      놀이터(서)   공원·분수(가운데)   상가 5칸(동) │
//!                 └──── 결승선 = 방위 0° (집 사이 빈 길목) ───────┘
//! ```

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// 마을 대지 반지름 — 트랙 바깥 관중석·나무까지 들어간다.
pub const GROUND_RADIUS: f32 = 30.0;
/// 로봇이 걸어 다닐 수 있는 한계(대지 가장자리에서 조금 안쪽).
pub const WALK_RADIUS: f32 = GROUND_RADIUS - 0.8;
/// 가운데 공원 잔디 반지름.
pub const PARK_RADIUS: f32 = 6.2;
/// 분수대 반지름.
pub const FOUNTAIN_RADIUS: f32 = 1.16;
/// 공원을 두르는 산책로 반지름.
pub const WALKWAY_RADIUS: f32 = 7.4;
/// 집 10채가 놓이는 반지름.
pub const HOUSE_RADIUS: f32 = 17.0;
/// 집 앞마당(현관 앞)에서 쉬는 자리의 반지름.
pub const HOUSE_STAND_RADIUS: f32 = 15.4;
/// 집 기단의 반폭(옆 방향)·반깊이(안쪽 방향) — 충돌 상자.
pub const HOUSE_HALF_W: f32 = 1.2;
pub const HOUSE_HALF_D: f32 = 1.14;

/// 상가 거리 — 동쪽(방위 90°) 호를 따라 5칸이 붙어 있다.
pub const SHOP_COUNT: usize = 5;
pub const SHOP_STREET_ANGLE: f32 = PI / 2.0;
pub const SHOP_RADIUS: f32 = 11.6;
/// 이웃한 상점 사이 방위각(라디안). 반지름 11.6 에서 약 3.24 m.
pub const SHOP_STEP: f32 = 16.0 * PI / 180.0;
/// 상점 건물 반폭·반깊이 — 반폭을 간격의 절반에 맞춰 상점끼리 붙어 보인다.
pub const SHOP_HALF_W: f32 = 1.56;
pub const SHOP_HALF_D: f32 = 1.1;
/// 손님이 서는 자리(가게 앞 카운터)의 반지름.
pub const SHOP_COUNTER_RADIUS: f32 = 9.7;
/// 상인 로봇이 서 있는 자리(상가 거리 한가운데 앞).
pub const MERCHANT_RADIUS: f32 = 8.9;

/// 놀이터 — 서쪽(방위 270°).
pub const PLAYGROUND_ANGLE: f32 = 1.5 * PI;
pub const PLAYGROUND_RADIUS: f32 = 11.0;
/// 놀이터 기구 배치를 키우는 배율(이전 마을 대비).
pub const PLAYGROUND_SCALE: f32 = 1.3;
/// 모래판 반지름.
pub const SANDBOX_RADIUS: f32 = 2.06 * PLAYGROUND_SCALE;

/// 마을 순환 트랙 — 달리는 선(두 차선의 가운데)의 반지름.
pub const TRACK_RADIUS: f32 = 22.0;
/// 트랙 노면 반폭.
pub const TRACK_HALF_WIDTH: f32 = 1.35;
/// 두 주자의 차선 간격(가운데에서 ±).
pub const LANE_OFFSET: f32 = 0.45;
/// 결승선 방위 — 집 0번(18°)과 9번(342°) 사이 빈 길목.
pub const FINISH_ANGLE: f32 = 0.0;
/// 한 바퀴 길이(m).
pub const LAP_LENGTH: f32 = TAU * TRACK_RADIUS;
/// 심판 자리 — 결승선 바로 바깥.
pub const REF_POST_RADIUS: f32 = TRACK_RADIUS + TRACK_HALF_WIDTH + 1.1;
pub const REF_POST_ANGLE: f32 = 0.07;

/// 방위각·반지름 → 좌표.
pub fn polar(angle: f32, radius: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (s * radius, c * radius)
}

/// 좌표 (x, z) 에서 마을 가운데를 바라보는 yaw (걷는 방향 규약: atan2(dz,dx) + 90°).
pub fn yaw_to_center(x: f32, z: f32) -> f32 {
    (-z).atan2(-x) + PI / 2.0
}

// ---------------------------------------------------------------- 집

/// 집 i 의 방위각 — `(18 + i·36)°`.
pub fn home_angle(i: usize) -> f32 {
    (18.0 + 36.0 * (i.min(9)) as f32) * PI / 180.0
}

/// 집 i 의 중심.
pub fn house_center(i: usize) -> (f32, f32) {
    polar(home_angle(i), HOUSE_RADIUS)
}

/// 집 i 의 앞마당 자리 — 현관 한쪽으로 살짝 비켜 서서 문을 가리지 않는다.
pub fn house_stand(i: usize) -> (f32, f32) {
    let a = home_angle(i);
    let (sa, ca) = a.sin_cos();
    (sa * HOUSE_STAND_RADIUS + ca * 0.62, ca * HOUSE_STAND_RADIUS - sa * 0.62)
}

// ---------------------------------------------------------------- 상가

/// 상점의 종류 — 무엇을 파는가.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopKind {
    /// 트랙 장비(운동화·터보칩·부스터)
    Gear,
    /// 집 단계 올리기(2층집·정원집·저택)
    Build,
    /// 집 안 가구
    Furniture,
    /// 먹을거리 — 기운을 채운다
    Food,
    /// 카페 — 기분이 좋아진다
    Cafe,
}

impl ShopKind {
    pub fn key(self) -> &'static str {
        match self {
            ShopKind::Gear => "gear",
            ShopKind::Build => "build",
            ShopKind::Furniture => "furniture",
            ShopKind::Food => "food",
            ShopKind::Cafe => "cafe",
        }
    }
}

/// 상가 거리의 한 칸.
#[derive(Clone, Copy, Debug)]
pub struct ShopSpot {
    pub id: usize,
    pub kind: ShopKind,
    pub name: &'static str,
    /// 간판 한 글자
    pub glyph: &'static str,
    pub color: [u8; 3],
    pub angle: f32,
}

/// 상가 거리 5칸 — 북쪽부터 남쪽으로.
pub const SHOPS: [ShopSpot; SHOP_COUNT] = [
    ShopSpot { id: 0, kind: ShopKind::Gear, name: "씽씽 장비", glyph: "장", color: [236, 146, 92], angle: SHOP_STREET_ANGLE - 2.0 * SHOP_STEP },
    ShopSpot { id: 1, kind: ShopKind::Build, name: "뚝딱 건축", glyph: "집", color: [184, 112, 96], angle: SHOP_STREET_ANGLE - SHOP_STEP },
    ShopSpot { id: 2, kind: ShopKind::Furniture, name: "포근 가구", glyph: "가", color: [176, 138, 98], angle: SHOP_STREET_ANGLE },
    ShopSpot { id: 3, kind: ShopKind::Food, name: "냠냠 마트", glyph: "마", color: [120, 186, 120], angle: SHOP_STREET_ANGLE + SHOP_STEP },
    ShopSpot { id: 4, kind: ShopKind::Cafe, name: "달콤 카페", glyph: "카", color: [236, 150, 178], angle: SHOP_STREET_ANGLE + 2.0 * SHOP_STEP },
];

/// 이 종류를 파는 상점.
pub fn shop_of(kind: ShopKind) -> &'static ShopSpot {
    SHOPS.iter().find(|s| s.kind == kind).unwrap_or(&SHOPS[0])
}

pub fn shop_center(id: usize) -> (f32, f32) {
    polar(SHOPS[id.min(SHOP_COUNT - 1)].angle, SHOP_RADIUS)
}

/// 손님이 서서 물건을 받는 자리.
pub fn shop_counter(id: usize) -> (f32, f32) {
    polar(SHOPS[id.min(SHOP_COUNT - 1)].angle, SHOP_COUNTER_RADIUS)
}

/// 상인 로봇 자리.
pub fn merchant_post() -> (f32, f32) {
    polar(SHOP_STREET_ANGLE, MERCHANT_RADIUS)
}

/// 상가 뒤편 창고 — 배달 알바 자리.
pub fn shop_backyard() -> (f32, f32) {
    polar(SHOP_STREET_ANGLE + 2.6 * SHOP_STEP, SHOP_RADIUS + 0.4)
}

// ---------------------------------------------------------------- 놀이터

pub fn playground_center() -> (f32, f32) {
    polar(PLAYGROUND_ANGLE, PLAYGROUND_RADIUS)
}

/// 놀이터 로컬 좌표(기구 배치 기준) → 월드 좌표. 로컬 +z 가 마을 가운데 쪽.
pub fn playground_world(lx: f32, lz: f32) -> (f32, f32) {
    let (cx, cz) = playground_center();
    let a = PLAYGROUND_ANGLE + PI;
    let (s, c) = a.sin_cos();
    let (lx, lz) = (lx * PLAYGROUND_SCALE, lz * PLAYGROUND_SCALE);
    (cx + lx * c + lz * s, cz - lx * s + lz * c)
}

/// 놀이터 기구 — (로컬 x, 로컬 z, 충돌 반지름, 종류)
pub const PLAY_GEAR: [(f32, f32, f32, &str); 4] = [
    (-1.06, -0.5, 0.95, "slide"),
    (0.18, -1.42, 0.85, "seesaw"),
    (1.12, 0.62, 0.85, "merry"),
    (2.05, -1.85, 0.34, "jump"),
];

/// 놀이터에서 노는 자리(기구를 피한 로컬 좌표).
pub const PLAY_SPOTS: [(f32, f32); 5] = [(0.0, 1.55), (-1.45, 0.75), (1.4, -0.5), (0.05, -0.35), (1.2, 1.35)];

// ---------------------------------------------------------------- 트랙

/// 트랙 위 진행도(0..1) → 좌표. 0 이 결승선이고 방위각이 커지는 쪽으로 한 바퀴 돈다.
/// `lane` 은 -1(안쪽)·+1(바깥쪽).
pub fn track_point(progress: f32, lane: f32) -> (f32, f32) {
    polar(FINISH_ANGLE + progress * TAU, TRACK_RADIUS + LANE_OFFSET * lane)
}

/// 트랙 위 진행도 → 달리는 방향 yaw.
pub fn track_yaw(progress: f32) -> f32 {
    let a = FINISH_ANGLE + progress * TAU;
    // 접선 (cos a, -sin a) → yaw = atan2(dz, dx) + 90°
    (-a.sin()).atan2(a.cos()) + PI / 2.0
}

/// 두 주자의 출발 자리(결승선 바로 앞, 차선별).
pub fn start_point(slot: usize) -> (f32, f32) {
    let lane = if slot == 0 { 1.0 } else { -1.0 };
    track_point(-0.004, lane)
}

pub fn referee_post() -> (f32, f32) {
    polar(REF_POST_ANGLE, REF_POST_RADIUS)
}

/// 트랙 바깥 관중석(응원 자리) — 결승선 양옆.
pub fn stand_point(k: usize) -> (f32, f32) {
    let a = FINISH_ANGLE + (if k % 2 == 0 { 1.0 } else { -1.0 }) * (0.09 + 0.035 * (k / 2) as f32);
    polar(a, TRACK_RADIUS + TRACK_HALF_WIDTH + 0.9 + 0.5 * ((k / 2) % 2) as f32)
}

// ---------------------------------------------------------------- 구조물

/// 회전한 상자 — 집·상점 충돌용. `angle` 은 그 건물의 방위각(정면이 마을 가운데).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub cx: f32,
    pub cz: f32,
    pub angle: f32,
    /// 옆 방향 반폭
    pub half_w: f32,
    /// 안쪽 방향 반깊이
    pub half_d: f32,
}

/// 마을 구조물 목록 — 화면과 충돌 판단이 같은 목록을 쓴다.
pub struct Scenery {
    /// (x, z, 크기) 나무
    pub trees: Vec<(f32, f32, f32)>,
    /// (x, z) 가로등
    pub lamps: Vec<(f32, f32)>,
    /// (x, z, yaw) 벤치
    pub benches: Vec<(f32, f32, f32)>,
    /// 원 충돌체 (x, z, r)
    pub circles: Vec<(f32, f32, f32)>,
    /// 상자 충돌체(집 10 + 상점 5)
    pub rects: Vec<Rect>,
}

fn angle_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

/// 이 방위의 고리(반지름 r)가 집·상가·놀이터·결승 길목을 피하는가.
fn ring_free(a: f32, r: f32) -> bool {
    for i in 0..10 {
        let (hx, hz) = house_center(i);
        let (x, z) = polar(a, r);
        if ((x - hx).powi(2) + (z - hz).powi(2)).sqrt() < 2.6 {
            return false;
        }
    }
    true
}

/// 마을 구조물(한 번만 계산).
pub fn scenery() -> &'static Scenery {
    static S: OnceLock<Scenery> = OnceLock::new();
    S.get_or_init(|| {
        let mut trees: Vec<(f32, f32, f32)> = Vec::new();
        // 공원 안 나무 — 이전 마을 배치를 공원 크기에 맞춰 넓힌다.
        const PARK_TREES: [(f32, f32, f32); 8] = [
            (3.38, 0.4, 0.62),
            (-3.32, 0.58, 0.66),
            (2.52, -2.72, 0.58),
            (-2.48, -2.78, 0.56),
            (-1.62, 3.62, 0.62),
            (-0.62, -3.52, 0.6),
            (3.14, 2.2, 0.55),
            (-3.14, -1.92, 0.57),
        ];
        let k = PARK_RADIUS / 4.55;
        for (x, z, s) in PARK_TREES {
            trees.push((x * k, z * k, s));
        }
        // 마을 안쪽 고리(상가·놀이터 사이) 나무
        for d in [10.0f32, 150.0, 175.0, 205.0, 330.0, 350.0] {
            let a = d.to_radians();
            if ring_free(a, 13.6) {
                let (x, z) = polar(a, 13.6);
                trees.push((x, z, 0.64));
            }
        }
        // 집 사이사이 뒤뜰 나무
        for i in 0..10 {
            let a = home_angle(i) + 18f32.to_radians();
            if angle_gap(a, FINISH_ANGLE) < 0.2 {
                continue;
            }
            let (x, z) = polar(a + 0.05, HOUSE_RADIUS + 1.3);
            trees.push((x, z, 0.7));
        }
        // 트랙 바깥 숲
        for j in 0..28 {
            let a = j as f32 / 28.0 * TAU + 0.06;
            if angle_gap(a, FINISH_ANGLE) < 0.32 {
                continue;
            }
            let r = 26.4 + 1.6 * ((j * 7 % 5) as f32 / 4.0);
            let (x, z) = polar(a, r);
            trees.push((x, z, 0.72 + 0.1 * ((j % 3) as f32)));
        }

        // 가로등 — 산책로 둘레 8 + 마을 안 고리 + 트랙 바깥 12
        let mut lamps = Vec::new();
        for j in 0..8 {
            let a = j as f32 / 8.0 * TAU + 0.2;
            if angle_gap(a, PLAYGROUND_ANGLE) < 0.45 {
                continue;
            }
            lamps.push(polar(a, WALKWAY_RADIUS + 0.9));
        }
        for j in 0..10 {
            let a = home_angle(j) + 18f32.to_radians();
            lamps.push(polar(a, HOUSE_STAND_RADIUS - 1.6));
        }
        for j in 0..12 {
            let a = j as f32 / 12.0 * TAU + 0.26;
            lamps.push(polar(a, TRACK_RADIUS + TRACK_HALF_WIDTH + 0.55));
        }

        // 벤치 — 공원 4 + 산책로 4
        let mut benches = Vec::new();
        for d in [40.0f32, 140.0, 220.0, 320.0] {
            let a = d.to_radians();
            let (x, z) = polar(a, PARK_RADIUS - 1.1);
            benches.push((x, z, a));
        }
        for d in [20.0f32, 160.0, 200.0, 340.0] {
            let a = d.to_radians();
            let (x, z) = polar(a, WALKWAY_RADIUS + 0.9);
            benches.push((x, z, a + PI));
        }

        // 원 충돌체
        let mut circles = vec![(0.0, 0.0, FOUNTAIN_RADIUS)];
        for &(x, z, s) in &trees {
            circles.push((x, z, s.min(0.7)));
        }
        for &(x, z) in &lamps {
            circles.push((x, z, 0.18));
        }
        for &(x, z, _) in &benches {
            circles.push((x, z, 0.62));
        }
        for &(lx, lz, r, _) in &PLAY_GEAR {
            let (x, z) = playground_world(lx, lz);
            circles.push((x, z, r * if r > 0.5 { PLAYGROUND_SCALE * 0.9 } else { 1.0 }));
        }

        // 상자 충돌체 — 집 10 + 상점 5
        let mut rects = Vec::new();
        for i in 0..10 {
            let (cx, cz) = house_center(i);
            rects.push(Rect { cx, cz, angle: home_angle(i), half_w: HOUSE_HALF_W, half_d: HOUSE_HALF_D });
        }
        for s in &SHOPS {
            let (cx, cz) = polar(s.angle, SHOP_RADIUS);
            rects.push(Rect { cx, cz, angle: s.angle, half_w: SHOP_HALF_W, half_d: SHOP_HALF_D });
        }
        Scenery { trees, lamps, benches, circles, rects }
    })
}

/// 로봇 몸 반지름.
pub const BODY_RADIUS: f32 = 0.36;

/// 점이 구조물과 겹치면 밖으로 밀어낸다. `skip_rect` 는 들어가도 되는 상자(자기 집 등).
pub fn push_out(p: &mut [f32; 3]) {
    let s = scenery();
    for &(cx, cz, r) in &s.circles {
        let dx = p[0] - cx;
        let dz = p[2] - cz;
        let d = (dx * dx + dz * dz).sqrt();
        let min = r + BODY_RADIUS;
        if d < min {
            if d < 1e-4 {
                p[0] = cx + min;
            } else {
                p[0] = cx + dx / d * min;
                p[2] = cz + dz / d * min;
            }
        }
    }
    for r in &s.rects {
        push_out_rect(p, r);
    }
    clamp_ground(p);
}

/// 회전한 상자 밖으로 — 덜 파고든 축으로 풀어낸다.
pub fn push_out_rect(p: &mut [f32; 3], r: &Rect) {
    let (sa, ca) = r.angle.sin_cos();
    let (ux, uz) = (-sa, -ca); // 건물에서 마을 가운데 쪽
    let (vx, vz) = (ca, -sa); // 정면의 오른쪽
    let dx = p[0] - r.cx;
    let dz = p[2] - r.cz;
    let d = dx * ux + dz * uz;
    let l = dx * vx + dz * vz;
    let (hd, hl) = (r.half_d + BODY_RADIUS * 0.4, r.half_w + BODY_RADIUS * 0.4);
    if d.abs() < hd && l.abs() < hl {
        if hl - l.abs() < hd - d.abs() {
            let nl = if l >= 0.0 { hl } else { -hl };
            p[0] = r.cx + ux * d + vx * nl;
            p[2] = r.cz + uz * d + vz * nl;
        } else {
            let nd = if d >= 0.0 { hd } else { -hd };
            p[0] = r.cx + ux * nd + vx * l;
            p[2] = r.cz + uz * nd + vz * l;
        }
    }
}

/// 상자 안인가(밀어내기 여유 없이).
pub fn inside_rect(x: f32, z: f32, r: &Rect) -> bool {
    let (sa, ca) = r.angle.sin_cos();
    let dx = x - r.cx;
    let dz = z - r.cz;
    let d = dx * -sa + dz * -ca;
    let l = dx * ca + dz * -sa;
    d.abs() < r.half_d && l.abs() < r.half_w
}

pub fn on_ground(p: [f32; 3]) -> bool {
    p[0] * p[0] + p[2] * p[2] <= WALK_RADIUS * WALK_RADIUS + 1e-3
}

pub fn clamp_ground(p: &mut [f32; 3]) {
    let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
    if r > WALK_RADIUS {
        p[0] = p[0] / r * WALK_RADIUS;
        p[2] = p[2] / r * WALK_RADIUS;
    }
}

// ---------------------------------------------------------------- 화면용 JSON

fn n(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

fn xz(p: (f32, f32)) -> String {
    format!("[{},{}]", n(p.0), n(p.1))
}

/// 화면이 마을을 짓는 데 필요한 모든 좌표(한 번만 보낸다).
pub fn layout_json() -> String {
    let s = scenery();
    let mut o = String::with_capacity(12_000);
    o.push_str("{\"ok\":true,\"version\":4");
    o.push_str(&format!(
        ",\"ground\":{{\"radius\":{},\"walk\":{}}}",
        n(GROUND_RADIUS),
        n(WALK_RADIUS)
    ));
    o.push_str(&format!(
        ",\"park\":{{\"radius\":{},\"fountain\":{},\"walkway\":{}}}",
        n(PARK_RADIUS),
        n(FOUNTAIN_RADIUS),
        n(WALKWAY_RADIUS)
    ));
    // 집
    o.push_str(",\"houses\":[");
    for i in 0..10 {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"owner\":{},\"angle\":{},\"pos\":{},\"stand\":{},\"halfW\":{},\"halfD\":{}}}",
            i,
            n(home_angle(i)),
            xz(house_center(i)),
            xz(house_stand(i)),
            n(HOUSE_HALF_W),
            n(HOUSE_HALF_D)
        ));
    }
    o.push(']');
    // 상가
    o.push_str(",\"shops\":[");
    for (k, sp) in SHOPS.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"id\":{},\"kind\":\"{}\",\"name\":\"{}\",\"glyph\":\"{}\",\"color\":[{},{},{}],\"angle\":{},\"pos\":{},\"counter\":{},\"halfW\":{},\"halfD\":{}}}",
            sp.id,
            sp.kind.key(),
            sp.name,
            sp.glyph,
            sp.color[0],
            sp.color[1],
            sp.color[2],
            n(sp.angle),
            xz(shop_center(sp.id)),
            xz(shop_counter(sp.id)),
            n(SHOP_HALF_W),
            n(SHOP_HALF_D)
        ));
    }
    o.push(']');
    o.push_str(&format!(
        ",\"street\":{{\"angle\":{},\"radius\":{},\"step\":{},\"merchant\":{},\"backyard\":{}}}",
        n(SHOP_STREET_ANGLE),
        n(SHOP_RADIUS),
        n(SHOP_STEP),
        xz(merchant_post()),
        xz(shop_backyard())
    ));
    // 놀이터
    o.push_str(&format!(
        ",\"playground\":{{\"angle\":{},\"radius\":{},\"center\":{},\"scale\":{},\"sand\":{},\"gear\":[",
        n(PLAYGROUND_ANGLE),
        n(PLAYGROUND_RADIUS),
        xz(playground_center()),
        n(PLAYGROUND_SCALE),
        n(SANDBOX_RADIUS)
    ));
    for (k, &(lx, lz, r, kind)) in PLAY_GEAR.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"kind\":\"{}\",\"local\":[{},{}],\"r\":{}}}",
            kind,
            n(lx * PLAYGROUND_SCALE),
            n(lz * PLAYGROUND_SCALE),
            n(r)
        ));
    }
    o.push_str("]}");
    // 트랙
    o.push_str(&format!(
        ",\"track\":{{\"radius\":{},\"halfWidth\":{},\"lane\":{},\"finish\":{},\"lap\":{},\"referee\":{},\"stands\":[",
        n(TRACK_RADIUS),
        n(TRACK_HALF_WIDTH),
        n(LANE_OFFSET),
        n(FINISH_ANGLE),
        n(LAP_LENGTH),
        xz(referee_post())
    ));
    for k in 0..8 {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(stand_point(k)));
    }
    o.push_str("]}");
    // 나무·가로등·벤치
    o.push_str(",\"trees\":[");
    for (k, &(x, z, sz)) in s.trees.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{}]", n(x), n(z), n(sz)));
    }
    o.push_str("],\"lamps\":[");
    for (k, &p) in s.lamps.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(p));
    }
    o.push_str("],\"benches\":[");
    for (k, &(x, z, yaw)) in s.benches.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{}]", n(x), n(z), n(yaw)));
    }
    o.push_str("]}");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
    }

    #[test]
    fn the_track_rings_the_whole_village() {
        // 트랙 안쪽 가장자리가 집보다 바깥, 바깥 가장자리가 대지 안.
        assert!(TRACK_RADIUS - TRACK_HALF_WIDTH > HOUSE_RADIUS + HOUSE_HALF_D + 2.0);
        assert!(TRACK_RADIUS + TRACK_HALF_WIDTH + 2.0 < GROUND_RADIUS);
        // 한 바퀴는 예전 타원 트랙(약 19 m)보다 일곱 배 가까이 길다.
        assert!(LAP_LENGTH > 130.0);
        let p0 = track_point(0.0, 0.0);
        let p50 = track_point(0.5, 0.0);
        assert!((dist(p0, p50) - 2.0 * TRACK_RADIUS).abs() < 1e-3);
        assert!(dist(track_point(0.3, 1.0), (0.0, 0.0)) > dist(track_point(0.3, -1.0), (0.0, 0.0)));
    }

    #[test]
    fn track_yaw_follows_the_running_direction() {
        for k in 0..16 {
            let p = k as f32 / 16.0;
            let a = track_point(p, 0.0);
            let b = track_point(p + 0.001, 0.0);
            let want = (b.1 - a.1).atan2(b.0 - a.0) + PI / 2.0;
            let diff = (track_yaw(p) - want).rem_euclid(TAU);
            assert!(diff < 1e-2 || diff > TAU - 1e-2, "{p}: {diff}");
        }
    }

    #[test]
    fn five_shops_stand_side_by_side_without_overlapping_houses() {
        for k in 1..SHOP_COUNT {
            let gap = dist(shop_center(k - 1), shop_center(k));
            // 이웃 상점 중심 간격 ≈ 상점 폭 → 붙어 있는 상가
            assert!((gap - 2.0 * SHOP_HALF_W).abs() < 0.25, "{gap}");
        }
        for k in 0..SHOP_COUNT {
            for h in 0..10 {
                assert!(dist(shop_center(k), house_center(h)) > 4.2, "shop {k} house {h}");
            }
            // 카운터 자리는 어떤 건물 안도 아니다.
            let (x, z) = shop_counter(k);
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)));
        }
        let kinds: Vec<&str> = SHOPS.iter().map(|s| s.kind.key()).collect();
        assert_eq!(kinds, ["gear", "build", "furniture", "food", "cafe"]);
    }

    #[test]
    fn the_finish_line_has_an_open_road_from_the_village() {
        // 결승선 방위로 마을 가운데에서 곧장 걸어 나가도 집에 막히지 않는다.
        for k in 0..60 {
            let r = 7.0 + k as f32 * 0.3;
            let (x, z) = polar(FINISH_ANGLE, r);
            assert!(scenery().rects.iter().all(|q| !inside_rect(x, z, q)), "r={r}");
        }
    }

    #[test]
    fn stands_and_posts_are_free_and_on_the_ground() {
        let mut pts = vec![referee_post(), merchant_post(), shop_backyard(), playground_center()];
        for k in 0..8 {
            pts.push(stand_point(k));
        }
        for i in 0..10 {
            pts.push(house_stand(i));
        }
        for (x, z) in pts {
            let mut p = [x, 0.0, z];
            assert!(on_ground(p));
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)));
            push_out(&mut p);
            assert!(dist((p[0], p[2]), (x, z)) < 0.9, "({x},{z}) → ({},{})", p[0], p[2]);
        }
    }

    #[test]
    fn layout_json_lists_every_structure() {
        let j = layout_json();
        assert!(j.starts_with('{') && j.ends_with('}'));
        assert_eq!(j.matches("\"owner\":").count(), 10);
        assert_eq!(j.matches("\"counter\":").count(), SHOP_COUNT);
        for name in ["씽씽 장비", "뚝딱 건축", "포근 가구", "냠냠 마트", "달콤 카페"] {
            assert!(j.contains(name), "{name}");
        }
        assert!(j.contains("\"track\":{\"radius\":22"));
        assert!(scenery().trees.len() > 30, "{}", scenery().trees.len());
    }
}
