//! 마을 배치 `v1.4.2` — 땅·마을·상가 거리·트랙·협동조합 공장·마을 은행·신규 주거 단지의
//! 좌표를 **한 곳에서** 정한다.
//!
//! 화면(pet3d.js)은 이 값을 [`layout_json`] 으로 받아 그리기만 한다. 그래서 러스트의 이동·충돌
//! 판단과 화면의 구조물 위치가 어긋나지 않는다.
//!
//! 좌표 규약: 방위각 `a` 의 점은 `(x, z) = (sin a · r, cos a · r)` (집 방위각과 같은 규약).
//! -z 가 북쪽(화면 위), +z 가 남쪽(화면 아래)이다.
//!
//! ```text
//!   ┌──────────────────────── 대지(둥근 사각형) ─────────────────────────┐
//!   │                          ┌──────────────┐                          │
//!   │                          │ 협동조합 공장 │  (북동쪽, 큰 건물)        │
//!   │   ╭─────╮                └──────────────┘                          │
//!   │   │ 타원 │  ←길→  ( 둥근 마을: 집 10채·공원·놀이터 )  [상가 6칸]      │
//!   │   │ 트랙 │                                        ┌────────┐        │
//!   │   ╰─────╯                                        │마을 은행│        │
//!   │                                                     └────────┘        │
//!   │        ┌─────┬─────┬─────┬─────┬─────┐  ← 신규 주거 단지(남쪽)      │
//!   └────────┴─────┴─────┴─────┴─────┴─────┴──────────────────────────────┘
//! ```

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

// ---------------------------------------------------------------- 대지

/// 대지(둥근 사각형) — 왼쪽 트랙부터 오른쪽 공장·은행, 아래 신규 주거 단지까지.
pub const GROUND_X0: f32 = -48.0;
pub const GROUND_X1: f32 = 42.0;
pub const GROUND_Z: f32 = 30.0;
pub const GROUND_CORNER: f32 = 8.0;
/// 대지 가장자리에서 이만큼 안쪽까지만 걷는다.
pub const WALK_MARGIN: f32 = 0.8;
/// 예전 이름 호환 — 대지의 대략적인 크기(중심에서 가장 먼 가장자리).
pub const GROUND_RADIUS: f32 = 48.0;

// ---------------------------------------------------------------- 마을

/// 둥근 마을 판 반지름.
pub const VILLAGE_RADIUS: f32 = 17.0;
/// 가운데 공원 잔디 반지름.
pub const PARK_RADIUS: f32 = 5.4;
/// 분수대 반지름.
pub const FOUNTAIN_RADIUS: f32 = 1.16;
/// 공원을 두르는 산책로 반지름.
pub const WALKWAY_RADIUS: f32 = 6.8;
/// 집 10채가 놓이는 반지름(36°×i — 동·서 90°/270° 는 길목으로 비워 둔다).
pub const HOUSE_RADIUS: f32 = 13.6;
/// 집 앞마당(현관 앞)에서 쉬는 자리의 반지름.
pub const HOUSE_STAND_RADIUS: f32 = 12.0;
/// 집 기단의 반폭(옆 방향)·반깊이(안쪽 방향) — 충돌 상자.
pub const HOUSE_HALF_W: f32 = 1.2;
pub const HOUSE_HALF_D: f32 = 1.14;
/// 마을에서 트랙(서)·상가(동)로 나가는 길목 방위.
pub const EAST_GATE: f32 = PI / 2.0;
pub const WEST_GATE: f32 = 1.5 * PI;

// ---------------------------------------------------------------- 상가 거리(동쪽)

pub const SHOP_COUNT: usize = 6;
/// 상점 건물 중심의 x — 상점 5칸 + 충전소가 z 방향으로 한 줄로 붙어 있다.
pub const SHOP_X: f32 = 23.4;
/// 이웃한 상점 사이 간격(= 상점 폭).
pub const SHOP_STEP: f32 = 3.2;
/// 상점 건물 반폭·반깊이.
pub const SHOP_HALF_W: f32 = 1.58;
pub const SHOP_HALF_D: f32 = 1.1;
/// 상점 정면이 바라보는 쪽(마을 쪽 = 서쪽). Rect 규약의 방위.
pub const SHOP_FACING: f32 = PI / 2.0;
/// 손님이 서는 카운터 앞 x.
pub const SHOP_COUNTER_X: f32 = 21.0;
/// 상가 앞 광장(둥근 사각형) 범위.
pub const STREET_X0: f32 = 17.2;
pub const STREET_X1: f32 = 25.8;
pub const STREET_Z: f32 = 10.2;
/// 예전 이름 호환.
pub const SHOP_STREET_ANGLE: f32 = EAST_GATE;

// ---------------------------------------------------------------- 협동조합 공장(북동쪽)

/// 공장 건물 중심 — 동쪽 상가 위(북동쪽) 넓은 마당.
pub const FACTORY_CX: f32 = 33.5;
pub const FACTORY_CZ: f32 = -16.5;
/// 공장 몸체 반폭(x)·반깊이(z) — 안쪽은 열린 작업장이다.
pub const FACTORY_HALF_W: f32 = 6.0;
pub const FACTORY_HALF_D: f32 = 5.0;
/// 공장 벽 두께과 문 폭(남쪽 정면 가운데).
pub const WALL_T: f32 = 0.28;
pub const FACTORY_DOOR: f32 = 3.6;
/// 공장 정면이 바라보는 방위 — 남쪽(+z).
pub const FACTORY_FACING: f32 = PI;

/// 공장 안 작업 자리 — 컨베이어·기계·창고 앞.
pub const FACTORY_SPOTS: [(f32, f32, &str); 5] = [
    (29.6, -13.2, "conveyor"),
    (31.6, -13.2, "conveyor"),
    (34.6, -14.6, "machine"),
    (37.2, -18.6, "warehouse"),
    (33.5, -19.0, "packing"),
];

/// 공장 안 좌표인가(문 안쪽 작업장).
pub fn factory_inside(x: f32, z: f32) -> bool {
    (x - FACTORY_CX).abs() < FACTORY_HALF_W - 0.2 && (z - FACTORY_CZ).abs() < FACTORY_HALF_D - 0.2
}

/// 공장 문(남쪽 벽 가운데) 좌표와 안쪽으로 들어가는 방향.
pub fn factory_door() -> (f32, f32) {
    (FACTORY_CX, FACTORY_CZ + FACTORY_HALF_D)
}

// ---------------------------------------------------------------- 마을 은행(상가 아래)

pub const BANK_CX: f32 = 31.5;
pub const BANK_CZ: f32 = 15.0;
pub const BANK_HALF_W: f32 = 4.2;
pub const BANK_HALF_D: f32 = 3.2;
pub const BANK_DOOR: f32 = 2.4;
/// 은행 정면은 북쪽(-z) — 상가 거리 쪽을 본다.
pub const BANK_FACING: f32 = 0.0;

pub fn bank_inside(x: f32, z: f32) -> bool {
    (x - BANK_CX).abs() < BANK_HALF_W - 0.2 && (z - BANK_CZ).abs() < BANK_HALF_D - 0.2
}

pub fn bank_door() -> (f32, f32) {
    (BANK_CX, BANK_CZ - BANK_HALF_D)
}

/// 은행 창구 앞 줄서는 자리.
pub fn bank_queue(k: usize) -> (f32, f32) {
    (BANK_CX - 1.4 + 1.4 * (k.min(3)) as f32, BANK_CZ - 0.5)
}

/// 은행장이 서는 자리 — 창구 옆 데스크(손님이 들어오면 바로 보인다).
pub fn bank_post() -> (f32, f32) {
    (BANK_CX + 3.1, BANK_CZ + 0.3)
}

// ---------------------------------------------------------------- 신규 주거 단지(남쪽)

/// 단지 집 수 — 심판·상인·은행장 + 새 이웃 둘, 그리고 예비 자리.
pub const DISTRICT_COUNT: usize = 5;
/// 앞으로 더 늘어날 로봇까지 받을 수 있는 자리 수.
pub const DISTRICT_CAPACITY: usize = 8;
/// 단지 집 중심 z(남쪽)와 집 사이 간격.
pub const DISTRICT_Z: f32 = 25.0;
pub const DISTRICT_STEP: f32 = 4.6;
pub const DISTRICT_HALF_W: f32 = 1.55;
pub const DISTRICT_HALF_D: f32 = 1.3;

/// 단지 집 i 의 중심 — 가운데(x=12)를 기준으로 좌우로 늘어선다.
pub fn district_center(i: usize) -> (f32, f32) {
    (11.8 + (i.min(DISTRICT_COUNT - 1) as f32 - 2.0) * DISTRICT_STEP, DISTRICT_Z)
}

/// 단지 집 i 의 현관 앞(북쪽).
pub fn district_stand(i: usize) -> (f32, f32) {
    let (x, z) = district_center(i);
    (x - 0.35, z - DISTRICT_HALF_D - 0.8)
}

// ---------------------------------------------------------------- 놀이터

/// 놀이터 — 마을 안 북서쪽.
pub const PLAYGROUND_ANGLE: f32 = 198.0 * PI / 180.0;
pub const PLAYGROUND_RADIUS: f32 = 9.7;
/// 놀이터 기구 배치를 키우는 배율.
pub const PLAYGROUND_SCALE: f32 = 1.15;
/// 모래판 반지름.
pub const SANDBOX_RADIUS: f32 = 2.06 * PLAYGROUND_SCALE;

// ---------------------------------------------------------------- 트랙(서쪽, 마을과 떨어진 타원)

/// 타원 트랙 중심.
pub const TRACK_CX: f32 = -33.0;
pub const TRACK_CZ: f32 = 0.0;
/// 달리는 선(두 차선의 가운데)의 반축 — x 는 짧고 z 는 길다.
pub const TRACK_AX: f32 = 11.0;
pub const TRACK_AZ: f32 = 19.0;
/// 트랙 노면 반폭.
pub const TRACK_HALF_WIDTH: f32 = 1.35;
/// 두 주자의 차선 간격(가운데에서 ±).
pub const LANE_OFFSET: f32 = 0.45;
/// 한 바퀴 길이(m) — 타원 둘레(라마누잔 근사).
pub const LAP_LENGTH: f32 = 95.94;
/// 예전 이름 호환 — 트랙의 대표 반지름.
pub const TRACK_RADIUS: f32 = TRACK_AZ;

/// 방위각·반지름 → 좌표(마을 가운데 기준).
pub fn polar(angle: f32, radius: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (s * radius, c * radius)
}

/// 좌표 (x, z) 에서 마을 가운데를 바라보는 yaw (걷는 방향 규약: atan2(dz,dx) + 90°).
pub fn yaw_to_center(x: f32, z: f32) -> f32 {
    (-z).atan2(-x) + PI / 2.0
}

/// (x, z) 에서 (tx, tz) 를 바라보는 yaw.
pub fn yaw_to(x: f32, z: f32, tx: f32, tz: f32) -> f32 {
    (tz - z).atan2(tx - x) + PI / 2.0
}

// ---------------------------------------------------------------- 집

/// 집 i 의 방위각 — `i·36°` (90°·270° 는 길목이라 집이 없다).
pub fn home_angle(i: usize) -> f32 {
    (36.0 * (i.min(9)) as f32) * PI / 180.0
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

/// 집 사이 빈 길목(집 고리를 건널 때 지나는 곳).
pub fn house_gaps() -> [(f32, f32); 10] {
    let mut g = [(0.0, 0.0); 10];
    for (i, slot) in g.iter_mut().enumerate() {
        *slot = polar(home_angle(i) + 18f32.to_radians(), HOUSE_RADIUS);
    }
    g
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
    /// 배터리 충전소 — 서 있는 동안 기운이 빠르게 찬다
    Charge,
}

impl ShopKind {
    pub fn key(self) -> &'static str {
        match self {
            ShopKind::Gear => "gear",
            ShopKind::Build => "build",
            ShopKind::Furniture => "furniture",
            ShopKind::Food => "food",
            ShopKind::Cafe => "cafe",
            ShopKind::Charge => "charge",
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
    /// 건물 중심의 z (x 는 SHOP_X)
    pub z: f32,
}

/// 상가 거리 — 북(-z)에서 남(+z)으로 한 줄로 붙어 있다. 마지막 칸은 충전소.
pub const SHOPS: [ShopSpot; SHOP_COUNT] = [
    ShopSpot { id: 0, kind: ShopKind::Gear, name: "씽씽 장비", glyph: "장", color: [236, 146, 92], z: -2.5 * SHOP_STEP },
    ShopSpot { id: 1, kind: ShopKind::Build, name: "뚝딱 건축", glyph: "집", color: [184, 112, 96], z: -1.5 * SHOP_STEP },
    ShopSpot { id: 2, kind: ShopKind::Furniture, name: "포근 가구", glyph: "가", color: [176, 138, 98], z: -0.5 * SHOP_STEP },
    ShopSpot { id: 3, kind: ShopKind::Food, name: "냠냠 마트", glyph: "마", color: [120, 186, 120], z: 0.5 * SHOP_STEP },
    ShopSpot { id: 4, kind: ShopKind::Cafe, name: "달콤 카페", glyph: "카", color: [236, 150, 178], z: 1.5 * SHOP_STEP },
    ShopSpot { id: 5, kind: ShopKind::Charge, name: "번쩍 충전소", glyph: "⚡", color: [110, 170, 236], z: 2.5 * SHOP_STEP },
];

/// 이 종류를 파는 상점.
pub fn shop_of(kind: ShopKind) -> &'static ShopSpot {
    SHOPS.iter().find(|s| s.kind == kind).unwrap_or(&SHOPS[0])
}

pub fn shop_center(id: usize) -> (f32, f32) {
    (SHOP_X, SHOPS[id.min(SHOP_COUNT - 1)].z)
}

/// 손님이 서서 물건을 받는 자리(가게 정면 앞).
pub fn shop_counter(id: usize) -> (f32, f32) {
    (SHOP_COUNTER_X, SHOPS[id.min(SHOP_COUNT - 1)].z)
}

/// 상인 로봇 자리 — 상가 거리 한가운데 앞(가게 2·3 사이).
pub fn merchant_post() -> (f32, f32) {
    (SHOP_COUNTER_X - 1.3, 0.0)
}

/// 상가 뒤편 창고 — 배달 알바 자리.
pub fn shop_backyard() -> (f32, f32) {
    (SHOP_X + SHOP_HALF_D + 1.5, -1.0 * SHOP_STEP)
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

/// 타원 매개변수 φ 의 점(차선 반영).
fn ellipse(phi: f32, lane: f32) -> (f32, f32) {
    let (s, c) = phi.sin_cos();
    (
        TRACK_CX + c * (TRACK_AX + LANE_OFFSET * lane),
        TRACK_CZ + s * (TRACK_AZ + LANE_OFFSET * lane),
    )
}

/// 진행도(호 길이 비율) → 타원 매개변수. 그래야 긴 변·짧은 변에서 같은 빠르기로 달린다.
fn phi_of(progress: f32) -> f32 {
    const N: usize = 512;
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        // 누적 호 길이 표
        let mut acc = vec![0.0f32; N + 1];
        let mut prev = ellipse(0.0, 0.0);
        for k in 1..=N {
            let p = ellipse(k as f32 / N as f32 * TAU, 0.0);
            acc[k] = acc[k - 1] + ((p.0 - prev.0).powi(2) + (p.1 - prev.1).powi(2)).sqrt();
            prev = p;
        }
        let total = acc[N];
        acc.iter().map(|v| v / total).collect()
    });
    let p = progress.rem_euclid(1.0);
    // 이분 탐색
    let (mut lo, mut hi) = (0usize, N);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if t[mid] <= p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let span = (t[hi] - t[lo]).max(1e-6);
    let f = (p - t[lo]) / span;
    (lo as f32 + f) / N as f32 * TAU
}

/// 트랙 위 진행도(0..1) → 좌표. 0 이 마을 쪽(동쪽) 결승선이고 한 바퀴 돈다.
/// `lane` 은 -1(안쪽)·+1(바깥쪽).
pub fn track_point(progress: f32, lane: f32) -> (f32, f32) {
    ellipse(phi_of(progress), lane)
}

/// 트랙 위 진행도 → 달리는 방향 yaw.
pub fn track_yaw(progress: f32) -> f32 {
    let phi = phi_of(progress);
    let (s, c) = phi.sin_cos();
    let dx = -s * TRACK_AX;
    let dz = c * TRACK_AZ;
    dz.atan2(dx) + PI / 2.0
}

/// 두 주자의 출발 자리(결승선 바로 앞, 차선별).
pub fn start_point(slot: usize) -> (f32, f32) {
    let lane = if slot == 0 { 1.0 } else { -1.0 };
    track_point(-0.006, lane)
}

/// 결승선 점(트랙 가운데 선).
pub fn finish_point() -> (f32, f32) {
    track_point(0.0, 0.0)
}

/// 심판 자리 — 결승선 바로 바깥(마을 쪽).
pub fn referee_post() -> (f32, f32) {
    let (x, z) = finish_point();
    (x + TRACK_HALF_WIDTH + 1.2, z - 2.4)
}

/// 트랙 바깥 관중석(응원 자리) — 결승선 옆 마을 쪽.
pub fn stand_point(k: usize) -> (f32, f32) {
    let (x, z) = finish_point();
    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
    let row = (k / 2) as f32;
    (x + TRACK_HALF_WIDTH + 1.4 + 0.7 * ((k / 2) % 2) as f32, z + side * (3.6 + 1.1 * row))
}

/// 트랙 안쪽 잔디(가로질러 가지 않게 밀어내는 영역) 안인가.
fn in_infield(x: f32, z: f32) -> Option<(f32, f32)> {
    let ax = TRACK_AX - TRACK_HALF_WIDTH - 0.3;
    let az = TRACK_AZ - TRACK_HALF_WIDTH - 0.3;
    let dx = (x - TRACK_CX) / ax;
    let dz = (z - TRACK_CZ) / az;
    let d = (dx * dx + dz * dz).sqrt();
    if d < 1.0 {
        let k = if d < 1e-4 { 1.0 } else { 1.0 / d };
        let dx = if d < 1e-4 { 1.0 } else { dx };
        Some((TRACK_CX + dx * k * ax, TRACK_CZ + dz * k * az))
    } else {
        None
    }
}

// ---------------------------------------------------------------- 구조물

/// 회전한 상자 — 집·상점 충돌용. `angle` 은 그 건물이 서 있는 방위(정면은 반대쪽, 즉 -방위 방향).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub cx: f32,
    pub cz: f32,
    pub angle: f32,
    /// 옆 방향 반폭
    pub half_w: f32,
    /// 정면 방향 반깊이
    pub half_d: f32,
}

/// 건물 외벽(문이 난 앞벽은 두 토막)을 만든다 — 화면과 충돌이 같은 목록을 쓴다.
/// `angle` 은 Rect 규약(정면은 `(-sin a, -cos a)`). 안쪽은 비워 두어 로봇이 문으로 들어간다.
fn shell_walls(cx: f32, cz: f32, half_w: f32, half_d: f32, door: f32, angle: f32, out: &mut Vec<Rect>) {
    let t = WALL_T;
    let (sa, ca) = angle.sin_cos();
    let (fx, fz) = (-sa, -ca); // 정면
    let (vx, vz) = (ca, -sa); // 정면의 오른쪽
    // 옆벽 — 정면 방향으로 깊이 전체, 두께 t
    for s in [-1.0f32, 1.0] {
        out.push(Rect {
            cx: cx + s * (half_w + t * 0.5) * vx,
            cz: cz + s * (half_w + t * 0.5) * vz,
            angle,
            half_w: t * 0.5,
            half_d,
        });
    }
    // 뒤벽
    out.push(Rect {
        cx: cx - fx * (half_d + t * 0.5),
        cz: cz - fz * (half_d + t * 0.5),
        angle,
        half_w: half_w + t,
        half_d: t * 0.5,
    });
    // 앞벽 — 문을 가운데 비운 두 토막
    let seg = (half_w - door * 0.5).max(0.4);
    for s in [-1.0f32, 1.0] {
        out.push(Rect {
            cx: cx + fx * (half_d + t * 0.5) + s * (door * 0.5 + seg * 0.5) * vx,
            cz: cz + fz * (half_d + t * 0.5) + s * (door * 0.5 + seg * 0.5) * vz,
            angle,
            half_w: seg * 0.5,
            half_d: t * 0.5,
        });
    }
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
    /// 상자 충돌체(집 10 + 상점 6)
    pub rects: Vec<Rect>,
}

fn angle_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

fn near_gate(a: f32) -> bool {
    angle_gap(a, EAST_GATE) < 0.24 || angle_gap(a, WEST_GATE) < 0.24
}

/// 마을 구조물(한 번만 계산).
pub fn scenery() -> &'static Scenery {
    static S: OnceLock<Scenery> = OnceLock::new();
    S.get_or_init(|| {
        let mut trees: Vec<(f32, f32, f32)> = Vec::new();
        // 공원 안 나무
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
        // 집 뒤뜰 나무(마을 판 가장자리)
        for i in 0..10 {
            let a = home_angle(i) + 0.21;
            if near_gate(a) {
                continue;
            }
            let (x, z) = polar(a, HOUSE_RADIUS + 1.9);
            trees.push((x, z, 0.66));
        }
        // 트랙 안쪽 잔디 숲
        for (dx, dz, s) in [(-3.0, -9.0, 0.8), (3.2, -4.0, 0.72), (-2.6, 2.5, 0.78), (2.4, 9.5, 0.74), (-1.0, 12.5, 0.7), (1.0, -13.0, 0.7)] {
            trees.push((TRACK_CX + dx, TRACK_CZ + dz, s));
        }
        // 대지 가장자리 숲 — 위·아래 줄과 마을·상가 사이 빈 곳
        let mut x = GROUND_X0 + 5.0;
        let mut j = 0;
        while x < GROUND_X1 - 4.0 {
            for zsign in [-1.0f32, 1.0] {
                let z = zsign * (GROUND_Z - 2.2 - 0.6 * ((j * 7 % 3) as f32));
                // 트랙 바로 위·아래는 비켜 간다
                let near_track = (x - TRACK_CX).abs() < TRACK_AX + 2.5 && z.abs() < TRACK_AZ + TRACK_HALF_WIDTH + 1.2;
                if !near_track {
                    trees.push((x, z, 0.72 + 0.1 * ((j % 3) as f32)));
                }
            }
            x += 4.3;
            j += 1;
        }
        for (x, z) in [(18.6, -15.5), (21.5, 14.0), (17.8, 21.0), (-19.5, 15.0), (-19.8, -15.5), (39.9, 3.0), (8.0, -24.5)] {
            trees.push((x, z, 0.76));
        }
        // 공장·은행·단지 둘레 가로수
        for x in [3.0f32, 20.6] {
            trees.push((x, DISTRICT_Z + 2.6, 0.62));
        }
        trees.push((27.2, 22.2, 0.7));
        trees.push((36.2, 22.0, 0.64));
        trees.push((40.2, -16.0, 0.66));
        trees.push((26.0, -22.0, 0.64));

        // 가로등 — 산책로 8 + 마을 안 고리 + 트랙 둘레 10 + 상가 4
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
            if near_gate(a) {
                continue;
            }
            lamps.push(polar(a, HOUSE_STAND_RADIUS - 1.6));
        }
        for j in 0..10 {
            let phi = j as f32 / 10.0 * TAU + 0.3;
            let (s, c) = phi.sin_cos();
            lamps.push((
                TRACK_CX + c * (TRACK_AX + TRACK_HALF_WIDTH + 0.7),
                TRACK_CZ + s * (TRACK_AZ + TRACK_HALF_WIDTH + 0.7),
            ));
        }
        for z in [-9.4f32, 9.4] {
            lamps.push((STREET_X0 + 1.0, z));
        }
        // 공장·은행·신규 주거 단지 가로등
        lamps.push((27.0, -10.8));
        lamps.push((40.0, -10.8));
        lamps.push((27.0, 6.0));
        lamps.push((36.0, 6.0));
        for k in 0..4 {
            lamps.push((4.0 + k as f32 * 5.2, DISTRICT_Z - 3.4));
        }

        // 벤치 — 공원 4 + 산책로 4
        let mut benches = Vec::new();
        for d in [40.0f32, 140.0, 220.0, 320.0] {
            let a = d.to_radians();
            let (x, z) = polar(a, PARK_RADIUS - 1.1);
            benches.push((x, z, a));
        }
        for d in [20.0f32, 160.0, 125.0, 340.0] {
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

        // 상자 충돌체 — 집 10 + 상점 6 + 공장 외벽 + 은행 외벽 + 단지 집 5
        let mut rects = Vec::new();
        for i in 0..10 {
            let (cx, cz) = house_center(i);
            rects.push(Rect { cx, cz, angle: home_angle(i), half_w: HOUSE_HALF_W, half_d: HOUSE_HALF_D });
        }
        for s in &SHOPS {
            rects.push(Rect { cx: SHOP_X, cz: s.z, angle: SHOP_FACING, half_w: SHOP_HALF_W, half_d: SHOP_HALF_D });
        }
        shell_walls(FACTORY_CX, FACTORY_CZ, FACTORY_HALF_W, FACTORY_HALF_D, FACTORY_DOOR, FACTORY_FACING, &mut rects);
        shell_walls(BANK_CX, BANK_CZ, BANK_HALF_W, BANK_HALF_D, BANK_DOOR, BANK_FACING, &mut rects);
        for i in 0..DISTRICT_COUNT {
            let (cx, cz) = district_center(i);
            rects.push(Rect { cx, cz, angle: 0.0, half_w: DISTRICT_HALF_W, half_d: DISTRICT_HALF_D });
        }
        Scenery { trees, lamps, benches, circles, rects }
    })
}

/// 로봇 몸 반지름.
pub const BODY_RADIUS: f32 = 0.36;

/// 점이 구조물과 겹치면 밖으로 밀어낸다(트랙 안쪽 잔디도 가로지르지 않는다).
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
    // 상점들이 줄지어 붙어 있어 한 번만 밀면 이웃 건물 안으로 들어갈 수 있다 — 몇 번 돌린다.
    for _ in 0..3 {
        for r in &s.rects {
            push_out_rect(p, r);
        }
    }
    if let Some((x, z)) = in_infield(p[0], p[2]) {
        p[0] = x;
        p[2] = z;
    }
    clamp_ground(p);
}

/// 회전한 상자 밖으로 — 덜 파고든 축으로 풀어낸다.
pub fn push_out_rect(p: &mut [f32; 3], r: &Rect) {
    let (sa, ca) = r.angle.sin_cos();
    let (ux, uz) = (-sa, -ca); // 건물 정면 방향
    let (vx, vz) = (ca, -sa); // 정면의 오른쪽
    let dx = p[0] - r.cx;
    let dz = p[2] - r.cz;
    let d = dx * ux + dz * uz;
    let l = dx * vx + dz * vz;
    // 여유는 아주 조금만 — 이웃 상점 사이 4cm 틈에도 빠져나갈 자리가 남아야 한다.
    let (hd, hl) = (r.half_d + 0.01, r.half_w + 0.01);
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

/// 둥근 사각형 안 가장 가까운 점과 거리(안이면 0).
fn ground_nearest(x: f32, z: f32) -> ((f32, f32), f32) {
    let m = WALK_MARGIN;
    let (x0, x1) = (GROUND_X0 + m, GROUND_X1 - m);
    let hz = GROUND_Z - m;
    let rad = (GROUND_CORNER - m).max(0.5);
    let cx = (x0 + x1) / 2.0;
    let hx = (x1 - x0) / 2.0;
    let rx = x - cx;
    let ix = rx.clamp(-(hx - rad), hx - rad);
    let iz = z.clamp(-(hz - rad), hz - rad);
    let vx = rx - ix;
    let vz = z - iz;
    let vd = (vx * vx + vz * vz).sqrt();
    if vd <= rad {
        ((x, z), 0.0)
    } else {
        ((cx + ix + vx / vd * rad, iz + vz / vd * rad), vd - rad)
    }
}

pub fn on_ground(p: [f32; 3]) -> bool {
    ground_nearest(p[0], p[2]).1 < 1e-3
}

pub fn clamp_ground(p: &mut [f32; 3]) {
    let (q, d) = ground_nearest(p[0], p[2]);
    if d > 0.0 {
        p[0] = q.0;
        p[2] = q.1;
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
    let mut o = String::with_capacity(22_000);
    o.push_str("{\"ok\":true,\"version\":6");
    o.push_str(&format!(
        ",\"ground\":{{\"x0\":{},\"x1\":{},\"z\":{},\"corner\":{}}}",
        n(GROUND_X0),
        n(GROUND_X1),
        n(GROUND_Z),
        n(GROUND_CORNER)
    ));
    o.push_str(&format!(
        ",\"village\":{{\"radius\":{},\"eastGate\":{},\"westGate\":{}}}",
        n(VILLAGE_RADIUS),
        n(EAST_GATE),
        n(WEST_GATE)
    ));
    o.push_str(&format!(
        ",\"park\":{{\"radius\":{},\"fountain\":{},\"walkway\":{}}}",
        n(PARK_RADIUS),
        n(FOUNTAIN_RADIUS),
        n(WALKWAY_RADIUS)
    ));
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
    o.push_str(",\"shops\":[");
    for (k, sp) in SHOPS.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"id\":{},\"kind\":\"{}\",\"name\":\"{}\",\"glyph\":\"{}\",\"color\":[{},{},{}],\"facing\":{},\"pos\":{},\"counter\":{},\"halfW\":{},\"halfD\":{}}}",
            sp.id,
            sp.kind.key(),
            sp.name,
            sp.glyph,
            sp.color[0],
            sp.color[1],
            sp.color[2],
            n(SHOP_FACING),
            xz(shop_center(sp.id)),
            xz(shop_counter(sp.id)),
            n(SHOP_HALF_W),
            n(SHOP_HALF_D)
        ));
    }
    o.push(']');
    o.push_str(&format!(
        ",\"street\":{{\"x0\":{},\"x1\":{},\"z\":{},\"merchant\":{},\"backyard\":{}}}",
        n(STREET_X0),
        n(STREET_X1),
        n(STREET_Z),
        xz(merchant_post()),
        xz(shop_backyard())
    ));
    // 협동조합 공장 — 큰 건물 + 열린 작업장(문 안쪽 좌표·작업 자리·외벽)
    o.push_str(&format!(
        ",\"factory\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"door\":{},\"inside\":[{},{},{},{}],\"spots\":[",
        n(FACTORY_CX),
        n(FACTORY_CZ),
        n(FACTORY_HALF_W),
        n(FACTORY_HALF_D),
        n(FACTORY_FACING),
        xz(factory_door()),
        n(FACTORY_CX - FACTORY_HALF_W),
        n(FACTORY_CX + FACTORY_HALF_W),
        n(FACTORY_CZ - FACTORY_HALF_D),
        n(FACTORY_CZ + FACTORY_HALF_D)
    ));
    for (k, &(x, z, kind)) in FACTORY_SPOTS.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("{{\"pos\":[{},{}],\"kind\":\"{}\"}}", n(x), n(z), kind));
    }
    o.push_str("],\"walls\":[");
    let mut walls: Vec<Rect> = Vec::new();
    shell_walls(FACTORY_CX, FACTORY_CZ, FACTORY_HALF_W, FACTORY_HALF_D, FACTORY_DOOR, FACTORY_FACING, &mut walls);
    for (k, r) in walls.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{},{},{}]", n(r.cx), n(r.cz), n(r.angle), n(r.half_w), n(r.half_d)));
    }
    o.push_str("]}");
    // 마을 은행 — 창구·금고·창구 앞 줄
    o.push_str(&format!(
        ",\"bank\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"door\":{},\"inside\":[{},{},{},{}],\"post\":{},\"queue\":[",
        n(BANK_CX),
        n(BANK_CZ),
        n(BANK_HALF_W),
        n(BANK_HALF_D),
        n(BANK_FACING),
        xz(bank_door()),
        n(BANK_CX - BANK_HALF_W),
        n(BANK_CX + BANK_HALF_W),
        n(BANK_CZ - BANK_HALF_D),
        n(BANK_CZ + BANK_HALF_D),
        xz(bank_post())
    ));
    for k in 0..4 {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(bank_queue(k)));
    }
    o.push_str("],\"walls\":[");
    let mut bwalls: Vec<Rect> = Vec::new();
    shell_walls(BANK_CX, BANK_CZ, BANK_HALF_W, BANK_HALF_D, BANK_DOOR, BANK_FACING, &mut bwalls);
    for (k, r) in bwalls.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{},{},{}]", n(r.cx), n(r.cz), n(r.angle), n(r.half_w), n(r.half_d)));
    }
    o.push_str("]}");
    // 신규 주거 단지(남쪽) — 심판·상인·은행장 + 새 이웃
    o.push_str(&format!(
        ",\"district\":{{\"z\":{},\"step\":{},\"capacity\":{},\"houses\":[",
        n(DISTRICT_Z),
        n(DISTRICT_STEP),
        DISTRICT_CAPACITY
    ));
    const DISTRICT_ROLES: [&str; DISTRICT_COUNT] = ["referee", "merchant", "banker", "resident", "resident"];
    const DISTRICT_NAMES: [&str; DISTRICT_COUNT] = ["심판집", "상인집", "은행장집", "새 이웃 A동", "새 이웃 B동"];
    for i in 0..DISTRICT_COUNT {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"i\":{},\"role\":\"{}\",\"name\":\"{}\",\"pos\":{},\"stand\":{},\"halfW\":{},\"halfD\":{}}}",
            i,
            DISTRICT_ROLES[i],
            DISTRICT_NAMES[i],
            xz(district_center(i)),
            xz(district_stand(i)),
            n(DISTRICT_HALF_W),
            n(DISTRICT_HALF_D)
        ));
    }
    o.push_str("]}");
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
    o.push_str(&format!(
        ",\"track\":{{\"cx\":{},\"cz\":{},\"ax\":{},\"az\":{},\"halfWidth\":{},\"lane\":{},\"lap\":{},\"finish\":{},\"referee\":{},\"marks\":[{},{},{}],\"stands\":[",
        n(TRACK_CX),
        n(TRACK_CZ),
        n(TRACK_AX),
        n(TRACK_AZ),
        n(TRACK_HALF_WIDTH),
        n(LANE_OFFSET),
        n(LAP_LENGTH),
        xz(finish_point()),
        xz(referee_post()),
        xz(track_point(0.25, 2.4)),
        xz(track_point(0.5, 2.4)),
        xz(track_point(0.75, 2.4))
    ));
    for k in 0..8 {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(stand_point(k)));
    }
    o.push_str("]}");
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
    fn the_track_sits_apart_from_the_village_on_the_west() {
        // 트랙 바깥 가장자리가 마을 판 밖 — 마을과 겹치지 않는다.
        let east_edge = TRACK_CX + TRACK_AX + TRACK_HALF_WIDTH;
        assert!(east_edge < -VILLAGE_RADIUS - 2.0, "{east_edge}");
        // 상가는 마을 동쪽 바깥.
        assert!(STREET_X0 >= VILLAGE_RADIUS);
        // 모두 대지 안
        for p in [(TRACK_CX - TRACK_AX - TRACK_HALF_WIDTH, 0.0), (TRACK_CX, TRACK_AZ + TRACK_HALF_WIDTH), (STREET_X1, STREET_Z)] {
            assert!(on_ground([p.0, 0.0, p.1]), "{p:?}");
        }
    }

    #[test]
    fn running_speed_is_even_along_the_oval() {
        // 같은 진행도 간격이면 짧은 변이든 긴 변이든 거의 같은 거리.
        let mut steps = Vec::new();
        for k in 0..200 {
            let a = track_point(k as f32 / 200.0, 0.0);
            let b = track_point((k + 1) as f32 / 200.0, 0.0);
            steps.push(dist(a, b));
        }
        let lo = steps.iter().cloned().fold(f32::MAX, f32::min);
        let hi = steps.iter().cloned().fold(0.0, f32::max);
        assert!(hi / lo < 1.08, "{lo} {hi}");
        let lap: f32 = steps.iter().sum();
        assert!((lap - LAP_LENGTH).abs() < 1.0, "{lap}");
        // 결승선은 마을 쪽(동쪽)
        let f = finish_point();
        assert!((f.0 - (TRACK_CX + TRACK_AX)).abs() < 1e-3 && f.1.abs() < 1e-3);
        assert!(dist(track_point(0.3, 1.0), (TRACK_CX, TRACK_CZ)) > dist(track_point(0.3, -1.0), (TRACK_CX, TRACK_CZ)));
    }

    #[test]
    fn track_yaw_follows_the_running_direction() {
        for k in 0..16 {
            let p = k as f32 / 16.0;
            let a = track_point(p, 0.0);
            let b = track_point(p + 0.001, 0.0);
            let want = (b.1 - a.1).atan2(b.0 - a.0) + PI / 2.0;
            let diff = (track_yaw(p) - want).rem_euclid(TAU);
            assert!(diff < 2e-2 || diff > TAU - 2e-2, "{p}: {diff}");
        }
    }

    #[test]
    fn shops_stand_side_by_side_in_one_row() {
        for k in 1..SHOP_COUNT {
            let gap = dist(shop_center(k - 1), shop_center(k));
            assert!((gap - 2.0 * SHOP_HALF_W).abs() < 0.1, "{gap}");
        }
        for k in 0..SHOP_COUNT {
            let (x, z) = shop_counter(k);
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)), "카운터 {k}");
            let (cx, cz) = shop_center(k);
            assert!(inside_rect(cx, cz, &scenery().rects[10 + k]));
        }
        let kinds: Vec<&str> = SHOPS.iter().map(|s| s.kind.key()).collect();
        assert_eq!(kinds, ["gear", "build", "furniture", "food", "cafe", "charge"]);
    }

    #[test]
    fn gates_east_and_west_are_open_roads() {
        for gate in [EAST_GATE, WEST_GATE] {
            for k in 0..40 {
                let r = 7.5 + k as f32 * 0.25;
                let (x, z) = polar(gate, r);
                assert!(scenery().rects.iter().all(|q| !inside_rect(x, z, q)), "gate {gate} r={r}");
            }
        }
    }

    #[test]
    fn stands_and_posts_are_free_and_on_the_ground() {
        let mut pts = vec![referee_post(), merchant_post(), shop_backyard(), playground_center(), start_point(0), start_point(1)];
        for k in 0..8 {
            pts.push(stand_point(k));
        }
        for i in 0..10 {
            pts.push(house_stand(i));
        }
        for k in 0..SHOP_COUNT {
            pts.push(shop_counter(k));
        }
        for (x, z) in pts {
            let mut p = [x, 0.0, z];
            assert!(on_ground(p), "({x},{z})");
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)));
            push_out(&mut p);
            assert!(dist((p[0], p[2]), (x, z)) < 0.9, "({x},{z}) → ({},{})", p[0], p[2]);
        }
    }

    #[test]
    fn nobody_cuts_across_the_infield() {
        let mut p = [TRACK_CX + 2.0, 0.0, TRACK_CZ + 3.0];
        push_out(&mut p);
        assert!(in_infield(p[0], p[2]).is_none());
    }

    #[test]
    fn the_coop_factory_and_village_bank_are_walkable_inside() {
        // 문 앞에서 안쪽 가운데까지 밀어내기에 걸리지 않고 걸어 들어갈 수 있어야 한다.
        for (door, inside, name) in [
            (factory_door(), (FACTORY_CX, FACTORY_CZ), "공장"),
            (bank_door(), (BANK_CX, BANK_CZ), "은행"),
        ] {
            let mut steps = 0;
            let mut p = [door.0, 0.0, door.1 + (inside.1 - door.1).signum() * 0.1];
            while steps < 400 && dist((p[0], p[2]), inside) > 0.3 {
                let dx = inside.0 - p[0];
                let dz = inside.1 - p[2];
                let d = (dx * dx + dz * dz).sqrt().max(1e-4);
                p[0] += dx / d * 0.1;
                p[2] += dz / d * 0.1;
                push_out(&mut p);
                assert!(on_ground(p), "{name} 안이 대지 밖");
                steps += 1;
            }
            assert!(steps < 400, "{name} 문이 막혔다");
            assert!(dist((p[0], p[2]), inside) < 0.4, "{name} 안으로 못 들어갔다");
            assert!(scenery().rects.iter().all(|r| !inside_rect(p[0], p[2], r)));
        }
        assert!(factory_inside(FACTORY_CX, FACTORY_CZ));
        assert!(bank_inside(BANK_CX, BANK_CZ));
    }

    #[test]
    fn the_south_district_has_five_homes_in_a_row() {
        let mut prev = f32::MIN;
        for i in 0..DISTRICT_COUNT {
            let (x, z) = district_center(i);
            assert!((z - DISTRICT_Z).abs() < 1e-4);
            assert!(x > prev, "{i}");
            prev = x;
            let (sx, sz) = district_stand(i);
            let mut p = [sx, 0.0, sz];
            assert!(on_ground(p), "단지 집 앞 {i}");
            assert!(scenery().rects.iter().all(|r| !inside_rect(sx, sz, r)), "단지 집 앞 {i}");
            push_out(&mut p);
            assert!(dist((p[0], p[2]), (sx, sz)) < 1e-3, "단지 집 앞이 겹친다 {i}");
            assert!(inside_rect(x, z, &scenery().rects[10 + SHOP_COUNT + 10 + i]), "단지 집 {i}");
        }
        assert!(DISTRICT_CAPACITY > DISTRICT_COUNT);
    }

    #[test]
    fn layout_json_lists_every_structure() {
        let j = layout_json();
        assert!(j.starts_with('{') && j.ends_with('}'));
        assert_eq!(j.matches("\"owner\":").count(), 10);
        assert_eq!(j.matches("\"counter\":").count(), SHOP_COUNT);
        for name in ["씽씽 장비", "뚝딱 건축", "포근 가구", "냠냠 마트", "달콤 카페", "번쩍 충전소"] {
            assert!(j.contains(name), "{name}");
        }
        assert!(j.contains("\"track\":{\"cx\":-33"));
        for key in ["\"version\":6", "\"factory\":{", "\"bank\":{", "\"district\":{", "\"spots\":[", "\"queue\":["] {
            assert!(j.contains(key), "{key}");
        }
        assert_eq!(j.matches("\"halfW\"").count(), 10 + SHOP_COUNT + DISTRICT_COUNT + 2);
        assert!(j.contains("심판집") && j.contains("은행장집") && j.contains("새 이웃 A동"));
        assert!(scenery().trees.len() > 30, "{}", scenery().trees.len());
    }
}
