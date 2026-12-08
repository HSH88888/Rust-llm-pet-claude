//! 마을 배치 `v1.4.3` — 땅·마을·상가 거리·트랙·협동조합 공장·마을 은행·신규 주거 단지의
//! 좌표를 **한 곳에서** 정한다.
//!
//! 화면(pet3d.js)은 이 값을 [`layout_json`] 으로 받아 그리기만 한다. 그래서 러스트의 이동·충돌
//! 판단과 화면의 구조물 위치가 어긋나지 않는다.
//!
//! v1.4.3 은 **문·통로·벽**을 실제로 만든다 — 평면도(14×10 공장 · 11×9 은행 · 8×7 집) 기준.
//! * 벽은 문이 난 곳만 뚫려 있고, 안쪽은 걸어 다닐 수 있다([`route`] 가 문을 거쳐 안내한다).
//! * [`slide_step`] 은 벽을 가로지르는 한 걸음을 막는다(얇은 벽도 뚫리지 않게 조각 검사).
//!
//! 좌표 규약: 방위각 `a` 의 점은 `(x, z) = (sin a · r, cos a · r)` (집 방위각과 같은 규약).
//! -z 가 북쪽(화면 위), +z 가 남쪽(화면 아래)이다.
//!
//! ```text
//!   ┌──────────────────────── 대지(둥근 사각형) ─────────────────────────┐
//!   │                          ┌──────────────────┐                      │
//!   │                          │  협동조합 공장     │  (북동쪽, 14×10)     │
//!   │   ╭─────╮                └──────────────────┘                      │
//!   │   │ 타원 │  ←길→  ( 둥근 마을: 집 10채·공원·놀이터 )  [상가 6칸]      │
//!   │   │ 트랙 │                                        ┌──────────┐      │
//!   │   ╰─────╯                                        │ 마을 은행 │      │
//!   │                                                     └──────────┘      │
//!   │        ┌─────┬─────┬─────┬─────┬─────┐  ← 신규 주거 단지(남쪽)        │
//!   └────────┴─────┴─────┴─────┴─────┴─────┴──────────────────────────────┘
//! ```

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

// ---------------------------------------------------------------- 대지

/// 대지(둥근 사각형) — 왼쪽 트랙부터 오른쪽 공장·은행, 아래 신규 주거 단지까지.
pub const GROUND_X0: f32 = -56.0;
pub const GROUND_X1: f32 = 44.0;
pub const GROUND_Z: f32 = 36.0;
pub const GROUND_CORNER: f32 = 8.0;
/// 대지 가장자리에서 이만큼 안쪽까지만 걷는다.
pub const WALK_MARGIN: f32 = 0.8;
/// 예전 이름 호환 — 대지의 대략적인 크기(중심에서 가장 먼 가장자리).
pub const GROUND_RADIUS: f32 = 48.0;

// ---------------------------------------------------------------- 마을

/// 둥근 마을 판 반지름 — 집이 8m 폭으로 커져 고리도 넓혔다.
pub const VILLAGE_RADIUS: f32 = 25.5;
/// 가운데 공원 잔디 반지름.
pub const PARK_RADIUS: f32 = 6.6;
/// 분수대 반지름.
pub const FOUNTAIN_RADIUS: f32 = 1.16;
/// 공원을 두르는 산책로 반지름.
pub const WALKWAY_RADIUS: f32 = 8.4;
/// 집 10채가 놓이는 반지름(36°×i — 동·서 90°/270° 는 길목으로 비워 둔다).
pub const HOUSE_RADIUS: f32 = 21.0;
/// 집 앞마당(현관 앞)에서 쉬는 자리의 반지름.
pub const HOUSE_STAND_RADIUS: f32 = 17.0;
/// 집 기단의 반폭(옆 방향)·반깊이(안쪽 방향) — **8m × 7m**.
pub const HOUSE_HALF_W: f32 = 4.0;
pub const HOUSE_HALF_D: f32 = 3.5;
/// 현관문 폭 — 로봇(폭 0.9m)이 여유 있게 드나든다.
pub const HOUSE_DOOR: f32 = 2.6;
/// 집 벽 높이.
pub const HOUSE_HEIGHT: f32 = 2.9;
/// 마을에서 트랙(서)·상가(동)로 나가는 길목 방위.
pub const EAST_GATE: f32 = PI / 2.0;
pub const WEST_GATE: f32 = 1.5 * PI;

// ---------------------------------------------------------------- 상가 거리(동쪽)

pub const SHOP_COUNT: usize = 6;
/// 상점 건물 중심의 x — 상점 5칸 + 충전소가 z 방향으로 한 줄로 붙어 있다.
pub const SHOP_X: f32 = 29.0;
/// 이웃한 상점 사이 간격(= 상점 폭).
pub const SHOP_STEP: f32 = 3.2;
/// 상점 건물 반폭·반깊이.
pub const SHOP_HALF_W: f32 = 1.58;
pub const SHOP_HALF_D: f32 = 1.1;
/// 상점 정면이 바라보는 쪽(마을 쪽 = 서쪽). Rect 규약의 방위.
pub const SHOP_FACING: f32 = PI / 2.0;
/// 손님이 서는 카운터 앞 x.
pub const SHOP_COUNTER_X: f32 = 26.6;
/// 상가 앞 광장(둥근 사각형) 범위.
pub const STREET_X0: f32 = 25.6;
pub const STREET_X1: f32 = 31.4;
pub const STREET_Z: f32 = 10.2;
/// 예전 이름 호환.
pub const SHOP_STREET_ANGLE: f32 = EAST_GATE;

// ---------------------------------------------------------------- 건물 공통(평면도)

/// 건물 벽 두께(기본).
pub const WALL_T: f32 = 0.28;

/// 건물 좌표계 — `u` 는 정면(문 쪽), `v` 는 정면의 오른쪽.
///
/// 방위 `angle` 은 [`Rect`] 규약과 같다(`정면 = (-sin, -cos)`).
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub cx: f32,
    pub cz: f32,
    pub angle: f32,
    /// 옆 방향 반폭
    pub half_w: f32,
    /// 정면 방향 반깊이
    pub half_d: f32,
    /// 문 폭
    pub door: f32,
    /// 벽 높이
    pub height: f32,
    /// 벽 두께
    pub wall: f32,
}

impl Plan {
    /// 정면 방향 단위벡터.
    pub fn front(&self) -> (f32, f32) {
        let (s, c) = self.angle.sin_cos();
        (-s, -c)
    }
    /// 정면의 오른쪽 단위벡터.
    pub fn right(&self) -> (f32, f32) {
        let (s, c) = self.angle.sin_cos();
        (c, -s)
    }
    /// 건물 로컬 (u, v) → 월드 (x, z).
    pub fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let (fx, fz) = self.front();
        let (rx, rz) = self.right();
        (self.cx + fx * u + rx * v, self.cz + fz * u + rz * v)
    }
    /// 월드 (x, z) → 건물 로컬 (u, v).
    pub fn uv(&self, x: f32, z: f32) -> (f32, f32) {
        let (fx, fz) = self.front();
        let (rx, rz) = self.right();
        let dx = x - self.cx;
        let dz = z - self.cz;
        (dx * fx + dz * fz, dx * rx + dz * rz)
    }
    /// 로컬 상자 → 월드 [`Rect`].
    pub fn rect_at(&self, u: f32, v: f32, half_u: f32, half_v: f32) -> Rect {
        let (x, z) = self.at(u, v);
        Rect { cx: x, cz: z, angle: self.angle, half_w: half_v, half_d: half_u }
    }
    /// 문 한가운데(벽면) 좌표.
    pub fn door_mid(&self) -> (f32, f32) {
        self.at(self.half_d, 0.0)
    }
    /// 문 밖(정면 쪽 0.95m) — 밖에서 안으로 들어설 때 거치는 점.
    pub fn door_out(&self) -> (f32, f32) {
        self.at(self.half_d + 0.95, 0.0)
    }
    /// 문 안(안쪽 0.95m) — 안에서 밖으로 나설 때 거치는 점.
    pub fn door_in(&self) -> (f32, f32) {
        self.at(self.half_d - 0.95, 0.0)
    }
    /// 이 점이 건물 **안**인가(벽 안쪽, 문간은 밖으로 친다).
    pub fn inside(&self, x: f32, z: f32) -> bool {
        let (u, v) = self.uv(x, z);
        u.abs() < self.half_d - self.wall * 0.5 && v.abs() < self.half_w - self.wall * 0.5
    }
    /// 외벽 — 문이 난 앞벽만 두 토막으로 갈라 뚫는다.
    pub fn walls(&self) -> Vec<Rect> {
        shell_walls(self.cx, self.cz, self.half_w, self.half_d, self.door, self.angle, self.wall)
    }
    /// 벽에 난 유리창(그리기용) — 벽은 그대로 막혀 있다.
    pub fn windows(&self, list: &[(f32, f32, f32, f32, f32)]) -> Vec<Window> {
        // (u, v, 반폭, 창 아래 높이, 창 높이) — v 가 ±half_w 면 옆벽, 아니면 앞·뒷벽
        let mut out = Vec::new();
        for &(u, v, half, sill, h) in list {
            let (x, z) = self.at(u, v);
            let side = v.abs() > self.half_w - 0.4;
            out.push(Window { x, z, yaw: if side { self.angle + PI / 2.0 } else { self.angle }, half, sill, h });
        }
        out
    }
}

/// 벽에 난 유리창 — 그리기용.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub x: f32,
    pub z: f32,
    /// 벽이 뻗은 방향(상자 rotation.y)
    pub yaw: f32,
    pub half: f32,
    pub sill: f32,
    pub h: f32,
}

/// 건물 외벽(문이 난 앞벽은 두 토막)을 만든다 — 화면과 충돌이 같은 목록을 쓴다.
/// `angle` 은 Rect 규약(정면은 `(-sin a, -cos a)`). 안쪽은 비워 두어 로봇이 문으로 들어간다.
fn shell_walls(cx: f32, cz: f32, half_w: f32, half_d: f32, door: f32, angle: f32, t: f32) -> Vec<Rect> {
    let mut out = Vec::with_capacity(6);
    let (sa, ca) = angle.sin_cos();
    let (fx, fz) = (-sa, -ca); // 정면
    let (vx, vz) = (ca, -sa); // 정면의 오른쪽
    // 옆벽 — 정면 방향으로 깊이 전체(+앞뒤 벽 두께만큼 겹쳐) 네 귀퉁이에 실금도 남기지 않는다.
    for s in [-1.0f32, 1.0] {
        out.push(Rect {
            cx: cx + s * (half_w + t * 0.5) * vx,
            cz: cz + s * (half_w + t * 0.5) * vz,
            angle,
            half_w: t * 0.5,
            half_d: half_d + t * 0.5,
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
    // 앞벽 — 문을 가운데 비운 두 토막. 옆벽 모서리까지 덮어 네 귀퉁이에 틈이 남지 않게.
    let seg = (half_w - door * 0.5 + t).max(0.4);
    for s in [-1.0f32, 1.0] {
        out.push(Rect {
            cx: cx + fx * (half_d + t * 0.5) + s * (door * 0.5 + seg * 0.5) * vx,
            cz: cz + fz * (half_d + t * 0.5) + s * (door * 0.5 + seg * 0.5) * vz,
            angle,
            half_w: seg * 0.5,
            half_d: t * 0.5,
        });
    }
    out
}

// ---------------------------------------------------------------- 협동조합 공장(북동쪽, 14×10)

/// 공장 건물 중심 — 동쪽 상가 위(북동쪽) 넓은 마당.
pub const FACTORY_CX: f32 = 33.5;
pub const FACTORY_CZ: f32 = -16.5;
/// 공장 몸체 반폭(x)·반깊이(z) — **14m × 10m**.
pub const FACTORY_HALF_W: f32 = 7.0;
pub const FACTORY_HALF_D: f32 = 5.0;
/// 공장 정문 폭(남쪽 정면 가운데) — 실제로 뚫려 있다.
pub const FACTORY_DOOR: f32 = 3.2;
/// 공장 벽 높이.
pub const FACTORY_HEIGHT: f32 = 4.6;
/// 공장 정면이 바라보는 방위 — 남쪽(+z).
pub const FACTORY_FACING: f32 = PI;

/// 공장 평면도.
pub fn factory_plan() -> Plan {
    Plan {
        cx: FACTORY_CX,
        cz: FACTORY_CZ,
        angle: FACTORY_FACING,
        half_w: FACTORY_HALF_W,
        half_d: FACTORY_HALF_D,
        door: FACTORY_DOOR,
        height: FACTORY_HEIGHT,
        wall: 0.3,
    }
}

/// 공장 설비 — 생산 기계 A/B · 중앙 컨베이어 · 창고 선반 · 포장 작업대.
/// (로컬 u, v, 반u, 반v, 종류, 높이)
pub const FACTORY_PLAN: [(f32, f32, f32, f32, &str, f32); 5] = [
    (-4.05, 5.3, 0.65, 1.05, "machine", 1.9),   // 생산 기계 A (뒤·서)
    (-4.05, -5.3, 0.65, 1.05, "machine", 1.9),  // 생산 기계 B (뒤·동)
    (1.3, 0.0, 1.9, 1.0, "conveyor", 0.9),      // 컨베이어 (가운데)
    (2.7, 5.1, 0.7, 1.3, "warehouse", 2.2),     // 창고 선반 (앞·서)
    (2.7, -5.1, 0.7, 1.3, "packing", 0.95),     // 포장 작업대 (앞·동)
];

/// 공장 안 작업 자리 — 컨베이어 양옆·기계 앞·창고·포장대. (로컬 u, v, 이름)
pub const FACTORY_WORK: [(f32, f32, &str); 5] = [
    (0.2, 2.6, "conveyor"),
    (0.2, -2.6, "conveyor"),
    (-2.9, 5.3, "machine"),
    (3.9, 5.1, "warehouse"),
    (3.9, -5.1, "packing"),
];

/// 공장 안 좌표인가(문 안쪽 작업장).
pub fn factory_inside(x: f32, z: f32) -> bool {
    factory_plan().inside(x, z)
}

/// 공장 문(남쪽 벽 가운데) 좌표와 안쪽으로 들어가는 방향.
pub fn factory_door() -> (f32, f32) {
    factory_plan().door_mid()
}

/// 공장 작업 자리(월드) — (x, z, 이름).
pub fn factory_spots() -> Vec<(f32, f32, &'static str)> {
    let p = factory_plan();
    FACTORY_WORK
        .iter()
        .map(|&(u, v, k)| {
            let (x, z) = p.at(u, v);
            (x, z, k)
        })
        .collect()
}

/// 예전 이름 호환 — 공장 작업 자리(월드 좌표).
pub fn factory_spots_arr() -> [(f32, f32, &'static str); 5] {
    let p = factory_plan();
    let mut out = [(0.0f32, 0.0f32, ""); 5];
    for (k, &(u, v, name)) in FACTORY_WORK.iter().enumerate() {
        let (x, z) = p.at(u, v);
        out[k] = (x, z, name);
    }
    out
}

// ---------------------------------------------------------------- 마을 은행(상가 아래, 11×9)

pub const BANK_CX: f32 = 31.5;
pub const BANK_CZ: f32 = 15.0;
/// **11m × 9m**
pub const BANK_HALF_W: f32 = 5.5;
pub const BANK_HALF_D: f32 = 4.5;
/// 정문 폭 — 뚫려 있다.
pub const BANK_DOOR: f32 = 3.0;
pub const BANK_HEIGHT: f32 = 3.6;
/// 은행 정면은 북쪽(-z) — 상가 거리 쪽을 본다.
pub const BANK_FACING: f32 = 0.0;

/// 은행 평면도.
pub fn bank_plan() -> Plan {
    Plan {
        cx: BANK_CX,
        cz: BANK_CZ,
        angle: BANK_FACING,
        half_w: BANK_HALF_W,
        half_d: BANK_HALF_D,
        door: BANK_DOOR,
        height: BANK_HEIGHT,
        wall: WALL_T,
    }
}

/// 은행 설비 — 창구 3칸 · 금고실(원형 문) · 대기 의자 · ATM · 은행장 데스크.
/// (로컬 u, v, 반u, 반v, 종류, 높이)
pub const BANK_PLAN: [(f32, f32, f32, f32, &str, f32); 7] = [
    (0.8, 0.0, 0.4, 3.4, "counter", 1.05),     // 창구 1·2·3 (은행장 쪽)
    (-1.9, 1.83, 0.14, 0.78, "vault", 2.4),    // 금고실 앞벽(서)
    (-1.9, -1.83, 0.14, 0.78, "vault", 2.4),   // 금고실 앞벽(동)
    (-1.0, 2.2, 0.5, 0.8, "desk", 0.8),        // 은행장 데스크
    (2.9, -4.2, 0.55, 1.0, "chair", 0.55),     // 대기 의자
    (2.9, 4.2, 0.55, 0.9, "atm", 1.5),         // ATM / 단말
    (-3.3, 0.0, 0.55, 1.5, "safe", 2.0),       // 금고 몸체
];

/// 은행 안 좌표인가.
pub fn bank_inside(x: f32, z: f32) -> bool {
    bank_plan().inside(x, z)
}

pub fn bank_door() -> (f32, f32) {
    bank_plan().door_mid()
}

/// 은행 창구 앞 줄서는 자리(손님은 창구 앞 로비 쪽).
pub fn bank_queue(k: usize) -> (f32, f32) {
    bank_plan().at(1.9, -1.5 + 1.5 * (k.min(3)) as f32)
}

/// 은행장이 서는 자리 — 창구 뒤(손님이 들어오면 바로 보인다).
pub fn bank_post() -> (f32, f32) {
    bank_plan().at(-0.2, 2.6)
}

// ---------------------------------------------------------------- 신규 주거 단지(남쪽)

/// 단지 집 수 — 심판·상인·은행장 + 새 이웃 둘, 그리고 예비 자리.
pub const DISTRICT_COUNT: usize = 5;
/// 앞으로 더 늘어날 로봇까지 받을 수 있는 자리 수.
pub const DISTRICT_CAPACITY: usize = 8;
/// 단지 집 중심 z(남쪽)와 집 사이 간격.
pub const DISTRICT_Z: f32 = 29.5;
pub const DISTRICT_STEP: f32 = 5.4;
/// 단지 집 반폭·반깊이 — 로봇이 들어갈 수 있는 4.6m × 4.0m.
pub const DISTRICT_HALF_W: f32 = 2.3;
pub const DISTRICT_HALF_D: f32 = 2.0;
/// 단지 집 현관문 폭.
pub const DISTRICT_DOOR: f32 = 2.0;
pub const DISTRICT_HEIGHT: f32 = 2.4;

/// 단지 집 i 의 중심 — 가운데(x=11.8)를 기준으로 좌우로 늘어선다.
pub fn district_center(i: usize) -> (f32, f32) {
    (11.8 + (i.min(DISTRICT_COUNT - 1) as f32 - 2.0) * DISTRICT_STEP, DISTRICT_Z)
}

/// 단지 집 i 의 평면도 — 현관은 북쪽(마을 쪽)을 본다.
pub fn district_plan(i: usize) -> Plan {
    let (cx, cz) = district_center(i);
    Plan {
        cx,
        cz,
        angle: 0.0,
        half_w: DISTRICT_HALF_W,
        half_d: DISTRICT_HALF_D,
        door: DISTRICT_DOOR,
        height: DISTRICT_HEIGHT,
        wall: 0.22,
    }
}

/// 단지 집 i 의 현관 앞(북쪽).
pub fn district_stand(i: usize) -> (f32, f32) {
    let (x, z) = district_center(i);
    (x, z - DISTRICT_HALF_D - 1.0)
}

/// 단지 집 i 안에서 쉬는 자리.
pub fn district_rest(i: usize) -> (f32, f32) {
    district_plan(i).at(0.7, 0.0)
}

/// 단지 집 설비 (로컬 u, v, 반u, 반v, 종류, 높이).
pub const DISTRICT_PLAN: [(f32, f32, f32, f32, &str, f32); 2] = [
    (-0.95, -1.25, 0.6, 0.65, "bed", 0.5),
    (-1.05, 1.25, 0.5, 0.6, "shelf", 1.6),
];

// ---------------------------------------------------------------- 집(마을 고리 10채, 8×7)

/// 집 i 의 방위각 — `i·36°` (90°·270° 는 길목이라 집이 없다).
pub fn home_angle(i: usize) -> f32 {
    (36.0 * (i.min(9)) as f32) * PI / 180.0
}

/// 집 i 의 중심.
pub fn house_center(i: usize) -> (f32, f32) {
    polar(home_angle(i), HOUSE_RADIUS)
}

/// 집 i 의 평면도 — 현관은 마을 가운데를 본다.
pub fn house_plan(i: usize) -> Plan {
    let (cx, cz) = house_center(i);
    Plan {
        cx,
        cz,
        angle: home_angle(i),
        half_w: HOUSE_HALF_W,
        half_d: HOUSE_HALF_D,
        door: HOUSE_DOOR,
        height: HOUSE_HEIGHT,
        wall: 0.24,
    }
}

/// 집 i 의 앞마당 자리 — 현관 한쪽으로 살짝 비켜 서서 문을 가리지 않는다.
pub fn house_stand(i: usize) -> (f32, f32) {
    let a = home_angle(i);
    let (sa, ca) = a.sin_cos();
    (sa * HOUSE_STAND_RADIUS + ca * 1.05, ca * HOUSE_STAND_RADIUS - sa * 1.05)
}

/// 집 i 안에서 쉬는 자리 — 중앙 거실.
pub fn house_rest(i: usize) -> (f32, f32) {
    house_plan(i).at(0.6, 0.2)
}

/// 집 설비 (로컬 u, v, 반u, 반v, 종류, 높이) — 침대·책장·주방·TV·피아노.
pub const HOUSE_PLAN: [(f32, f32, f32, f32, &str, f32); 5] = [
    (-2.3, -2.6, 0.9, 0.95, "bed", 0.55),
    (-2.6, 2.5, 0.6, 0.9, "shelf", 1.9),
    (-0.3, -3.0, 1.0, 0.68, "kitchen", 0.95),
    (-0.2, 3.0, 0.55, 0.55, "tv", 1.15),
    (1.5, 3.0, 0.5, 0.55, "piano", 1.0),
];

/// 집 사이 빈 길목(집 고리를 건널 때 지나는 곳).
pub fn house_gaps() -> [(f32, f32); 10] {
    let mut g = [(0.0, 0.0); 10];
    for (i, slot) in g.iter_mut().enumerate() {
        *slot = polar(home_angle(i) + 18f32.to_radians(), HOUSE_RADIUS);
    }
    g
}

// ---------------------------------------------------------------- 건물 목록(길찾기·충돌)

/// 마을의 건물 — 길찾기와 충돌이 같은 목록을 쓴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Factory,
    Bank,
    House(usize),
    District(usize),
}

pub fn plan_of(place: Place) -> Plan {
    match place {
        Place::Factory => factory_plan(),
        Place::Bank => bank_plan(),
        Place::House(i) => house_plan(i.min(9)),
        Place::District(k) => district_plan(k.min(DISTRICT_COUNT - 1)),
    }
}

/// 건물 안 설비(충돌·그리기 공용).
pub fn solids_of(place: Place) -> Vec<Rect> {
    let p = plan_of(place);
    let list: &[(f32, f32, f32, f32, &str, f32)] = match place {
        Place::Factory => &FACTORY_PLAN,
        Place::Bank => &BANK_PLAN,
        Place::House(_) => &HOUSE_PLAN,
        Place::District(_) => &DISTRICT_PLAN,
    };
    list.iter().map(|&(u, v, hu, hv, _, _)| p.rect_at(u, v, hu, hv)).collect()
}

/// 설비 이름·높이까지 — 화면이 찍는다.
pub fn furniture_of(place: Place) -> Vec<(Rect, &'static str, f32)> {
    let p = plan_of(place);
    let list: &[(f32, f32, f32, f32, &str, f32)] = match place {
        Place::Factory => &FACTORY_PLAN,
        Place::Bank => &BANK_PLAN,
        Place::House(_) => &HOUSE_PLAN,
        Place::District(_) => &DISTRICT_PLAN,
    };
    list.iter().map(|&(u, v, hu, hv, k, h)| (p.rect_at(u, v, hu, hv), k, h)).collect()
}

/// 건물 창문 (로컬 u, v, 반폭, 아래 높이, 높이).
fn windows_of(place: Place) -> Vec<(f32, f32, f32, f32, f32)> {
    match place {
        // 큰 창문 4개 — 정면 2 + 양옆 1씩
        Place::Factory => vec![
            (5.0, 4.3, 1.3, 1.5, 1.7),
            (5.0, -4.3, 1.3, 1.5, 1.7),
            (0.0, 7.0, 2.4, 1.6, 1.8),
            (0.0, -7.0, 2.4, 1.6, 1.8),
        ],
        // 큰 유리창 — 양옆 1씩 + 정면 2
        Place::Bank => vec![
            (-0.4, 5.5, 2.5, 1.0, 1.9),
            (-0.4, -5.5, 2.5, 1.0, 1.9),
            (4.5, 3.7, 1.0, 1.0, 1.6),
            (4.5, -3.7, 1.0, 1.0, 1.6),
        ],
        Place::House(_) => vec![
            (3.5, 2.35, 0.75, 1.0, 1.0),
            (3.5, -2.35, 0.75, 1.0, 1.0),
            (-3.5, 0.0, 1.7, 1.05, 1.1),
            (0.0, 4.0, 1.0, 1.05, 1.0),
            (0.0, -4.0, 1.0, 1.05, 1.0),
        ],
        Place::District(_) => vec![
            (2.0, 1.15, 0.5, 0.9, 0.8),
            (2.0, -1.15, 0.5, 0.9, 0.8),
        ],
    }
}

/// 마을의 모든 건물(공장·은행·집 10·단지 5).
pub fn buildings() -> &'static [Place] {
    static B: OnceLock<Vec<Place>> = OnceLock::new();
    B.get_or_init(|| {
        let mut v = vec![Place::Factory, Place::Bank];
        for i in 0..10 {
            v.push(Place::House(i));
        }
        for k in 0..DISTRICT_COUNT {
            v.push(Place::District(k));
        }
        v
    })
}

/// 지금 있는 곳이 건물 안이고 갈 곳이 밖(또는 그 반대)이면, 문 안·문 밖 경유점을 돌려준다.
/// 같은 건물 안끼리거나 둘 다 밖이면 비어 있다.
pub fn route(from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    for &place in buildings() {
        let p = plan_of(place);
        let fi = p.inside(from.0, from.1);
        let ti = p.inside(to.0, to.1);
        if fi != ti {
            return if ti {
                vec![p.door_out(), p.door_in()]
            } else {
                vec![p.door_in(), p.door_out()]
            };
        }
    }
    Vec::new()
}

// ---------------------------------------------------------------- 길찾기(격자 흐름장)

/// 길찾기 격자 한 칸(m). 문(2.6m)·통로(2.8m)가 두 칸 이상 남는다.
pub const NAV_CELL: f32 = 0.6;
const NAV_W: usize = ((GROUND_X1 - GROUND_X0) / NAV_CELL) as usize;
const NAV_H: usize = ((GROUND_Z * 2.0) / NAV_CELL) as usize;
const NAV_FAR: u16 = u16::MAX;

fn nav_cell(x: f32, z: f32) -> (i32, i32) {
    (
        ((x - GROUND_X0) / NAV_CELL).floor() as i32,
        ((z + GROUND_Z) / NAV_CELL).floor() as i32,
    )
}

fn nav_center(ix: i32, iz: i32) -> (f32, f32) {
    (
        GROUND_X0 + (ix as f32 + 0.5) * NAV_CELL,
        -GROUND_Z + (iz as f32 + 0.5) * NAV_CELL,
    )
}

/// 상자를 몸 반지름만큼 넓혀서 안인가.
fn inside_rect_pad(x: f32, z: f32, r: &Rect, pad: f32) -> bool {
    let (sa, ca) = r.angle.sin_cos();
    let dx = x - r.cx;
    let dz = z - r.cz;
    let d = dx * -sa + dz * -ca;
    let l = dx * ca + dz * -sa;
    d.abs() < r.half_d + pad && l.abs() < r.half_w + pad
}

/// 이 칸을 로봇이 지나갈 수 있는가(벽·가구·나무 모두 피한다).
fn nav_free(sc: &Scenery, ix: i32, iz: i32) -> bool {
    if ix < 0 || iz < 0 || ix as usize >= NAV_W || iz as usize >= NAV_H {
        return false;
    }
    let (x, z) = nav_center(ix, iz);
    let pad = BODY_RADIUS + 0.05;
    for r in &sc.rects {
        if inside_rect_pad(x, z, r, pad) {
            return false;
        }
    }
    for &(cx, cz, rad) in &sc.circles {
        let rr = rad + BODY_RADIUS;
        if (x - cx).powi(2) + (z - cz).powi(2) < rr * rr {
            return false;
        }
    }
    true
}

fn free_grid() -> &'static Vec<bool> {
    static G: OnceLock<Vec<bool>> = OnceLock::new();
    G.get_or_init(|| {
        let sc = scenery();
        let mut g = vec![false; NAV_W * NAV_H];
        for iz in 0..NAV_H as i32 {
            for ix in 0..NAV_W as i32 {
                g[(iz as usize) * NAV_W + ix as usize] = nav_free(sc, ix, iz);
            }
        }
        g
    })
}

/// 목표 칸에서 모든 칸까지의 걸음 수(8방향 BFS). 지나갈 수 없는 칸은 NAV_FAR.
fn build_field(sx: i32, sz: i32) -> Vec<u16> {
    let free = free_grid();
    let mut dist = vec![NAV_FAR; NAV_W * NAV_H];
    // 목표가 막힌 칸이면 가장 가까운 빈 칸에서 시작한다.
    let (mut bx, mut bz, mut best) = (sx, sz, i32::MAX);
    if sx >= 0 && sz >= 0 && (sx as usize) < NAV_W && (sz as usize) < NAV_H && free[sz as usize * NAV_W + sx as usize] {
        bx = sx;
        bz = sz;
    } else {
        for dz in -4..=4i32 {
            for dx in -4..=4i32 {
                let (nx, nz) = (sx + dx, sz + dz);
                if nx < 0 || nz < 0 || nx as usize >= NAV_W || nz as usize >= NAV_H {
                    continue;
                }
                if !free[nz as usize * NAV_W + nx as usize] {
                    continue;
                }
                let d = dx * dx + dz * dz;
                if d < best {
                    best = d;
                    bx = nx;
                    bz = nz;
                }
            }
        }
        if best == i32::MAX {
            return dist;
        }
    }
    // BFS(8방향, 대각선은 양옆이 모두 뚫려야 한다)
    let mut queue = std::collections::VecDeque::with_capacity(NAV_W * NAV_H / 3);
    dist[bz as usize * NAV_W + bx as usize] = 0;
    queue.push_back((bx, bz));
    while let Some((x, z)) = queue.pop_front() {
        let d = dist[z as usize * NAV_W + x as usize];
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx as usize >= NAV_W || nz as usize >= NAV_H {
                continue;
            }
            if !free[nz as usize * NAV_W + nx as usize] {
                continue;
            }
            if dx != 0 && dz != 0 {
                if !free[z as usize * NAV_W + nx as usize] || !free[nz as usize * NAV_W + x as usize] {
                    continue;
                }
            }
            let i = nz as usize * NAV_W + nx as usize;
            if dist[i] == NAV_FAR {
                dist[i] = d.saturating_add(1);
                queue.push_back((nx, nz));
            }
        }
    }
    dist
}

/// 목표별 흐름장 캐시(최근 12개).
fn field_for(target: (f32, f32)) -> std::sync::MutexGuard<'static, Vec<((i32, i32), Vec<u16>)>> {
    static F: OnceLock<std::sync::Mutex<Vec<((i32, i32), Vec<u16>)>>> = OnceLock::new();
    let mut cache = F.get_or_init(|| std::sync::Mutex::new(Vec::new())).lock().unwrap_or_else(|e| e.into_inner());
    let key = nav_cell(target.0, target.1);
    if !cache.iter().any(|(k, _)| *k == key) {
        let field = build_field(key.0, key.1);
        if cache.len() >= 12 {
            cache.remove(0);
        }
        cache.push((key, field));
    }
    cache
}

/// 지금 자리에서 흐름장을 따라 실제로 걸어갈 수 있는 가장 가까운 칸.
fn field_step(grid: &[u16], from: (f32, f32), ix: i32, iz: i32) -> Option<(f32, f32)> {
    let free = free_grid();
    let _ = (ix, iz);
    let mut best: Option<(f32, (f32, f32))> = None;
    let (cx, cz) = nav_cell(from.0, from.1);
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let (nx, nz) = (cx + dx, cz + dz);
            if nx < 0 || nz < 0 || nx as usize >= NAV_W || nz as usize >= NAV_H {
                continue;
            }
            if !free[nz as usize * NAV_W + nx as usize] {
                continue;
            }
            let v = grid[nz as usize * NAV_W + nx as usize];
            if v == NAV_FAR {
                continue;
            }
            let c = nav_center(nx, nz);
            let d = ((c.0 - from.0).powi(2) + (c.1 - from.1).powi(2)).sqrt();
            if d > 2.2 {
                continue;
            }
            // 벽 너머 칸으로는 가지 않는다(문·열린 곳으로만).
            if segment_blocked_any(from.0, from.1, c.0, c.1) {
                continue;
            }
            let score = v as f32 + d * 0.5;
            if best.map_or(true, |(b, _)| score < b) {
                best = Some((score, c));
            }
        }
    }
    best.map(|(_, c)| c)
}

/// 이번에 향할 점 — 곧장 보이면 목표, 벽이 가리면 격자 흐름장을 따라 한 걸음.
pub fn nav_aim(from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    if !segment_blocked_any(from.0, from.1, to.0, to.1) {
        return to;
    }
    let cache = field_for(to);
    let key = nav_cell(to.0, to.1);
    let grid = match cache.iter().find(|(k, _)| *k == key) {
        Some((_, g)) => g,
        None => return to,
    };
    let (ix, iz) = nav_cell(from.0, from.1);
    field_step(grid, from, ix, iz).unwrap_or(to)
}

/// 이 점에서 목표까지 걸어갈 수 있는가(검증용) — 흐름장이 있으면 참.
pub fn nav_reachable(from: (f32, f32), to: (f32, f32)) -> bool {
    if !segment_blocked(from.0, from.1, to.0, to.1) {
        return true;
    }
    let cache = field_for(to);
    let key = nav_cell(to.0, to.1);
    let grid = match cache.iter().find(|(k, _)| *k == key) {
        Some((_, g)) => g,
        None => return false,
    };
    let (ix, iz) = nav_cell(from.0, from.1);
    if ix < 0 || iz < 0 || ix as usize >= NAV_W || iz as usize >= NAV_H {
        return false;
    }
    grid[iz as usize * NAV_W + ix as usize] != NAV_FAR
}

// ---------------------------------------------------------------- 놀이터

/// 놀이터 — 마을 안 북서쪽.
pub const PLAYGROUND_ANGLE: f32 = 198.0 * PI / 180.0;
pub const PLAYGROUND_RADIUS: f32 = 11.6;
/// 놀이터 기구 배치를 키우는 배율.
pub const PLAYGROUND_SCALE: f32 = 1.15;
/// 모래판 반지름.
pub const SANDBOX_RADIUS: f32 = 2.06 * PLAYGROUND_SCALE;

// ---------------------------------------------------------------- 트랙(서쪽, 마을과 떨어진 타원)

/// 타원 트랙 중심.
pub const TRACK_CX: f32 = -40.0;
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

/// 회전한 상자 — 집·상점·벽·가구 충돌용. `angle` 은 그 건물이 서 있는 방위(정면은 반대쪽, 즉 -방위 방향).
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
    /// 상자 충돌체(건물 벽·가구·상점)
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
        // 공장·은행·단지 둘레
        for (x, z, s) in [
            (18.6, -15.5, 0.7), (21.5, 13.0, 0.7), (17.6, 20.4, 0.66), (-19.5, 15.0, 0.76),
            (-19.8, -15.5, 0.76), (42.6, 2.0, 0.7), (8.0, -25.6, 0.76), (40.6, -9.0, 0.66),
            (25.0, -23.4, 0.64), (27.4, 21.6, 0.6), (36.4, 21.8, 0.62), (-6.5, 26.0, 0.6),
        ] {
            trees.push((x, z, s));
        }
        // 단지 집 뒤(남쪽) 가로수
        for i in 0..DISTRICT_COUNT {
            let (x, _) = district_center(i);
            trees.push((x + 2.4, DISTRICT_Z + 3.4, 0.58));
        }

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
            lamps.push(polar(a, HOUSE_STAND_RADIUS - 1.8));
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
        lamps.push((27.0, -9.8));
        lamps.push((40.0, -9.8));
        lamps.push((27.0, 5.2));
        lamps.push((37.2, 5.2));
        for k in 0..4 {
            lamps.push((4.3 + k as f32 * 5.0, DISTRICT_Z - 3.6));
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

        // 상자 충돌체 — 상점 6 + 모든 건물의 벽과 가구
        let mut rects = Vec::new();
        for s in &SHOPS {
            rects.push(Rect { cx: SHOP_X, cz: s.z, angle: SHOP_FACING, half_w: SHOP_HALF_W, half_d: SHOP_HALF_D });
        }
        for &place in buildings() {
            let p = plan_of(place);
            rects.extend(p.walls());
            rects.extend(solids_of(place));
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

/// 선분과 상자(벽)가 겹치는가 — 벽을 뚫는 한 걸음을 막는 검사.
pub fn segment_hits_rect(ax: f32, az: f32, bx: f32, bz: f32, r: &Rect) -> bool {
    let (sa, ca) = r.angle.sin_cos();
    let (ux, uz) = (-sa, -ca);
    let (vx, vz) = (ca, -sa);
    let (adx, adz) = (ax - r.cx, az - r.cz);
    let (bdx, bdz) = (bx - r.cx, bz - r.cz);
    let a = (adx * ux + adz * uz, adx * vx + adz * vz);
    let b = (bdx * ux + bdz * uz, bdx * vx + bdz * vz);
    // 아주 얇은 벽도 잡도록 여유를 조금만 둔다(경계에 붙어 지나가는 것은 통과).
    let hd = r.half_d - 0.015;
    let hl = r.half_w - 0.015;
    if hd <= 0.0 || hl <= 0.0 {
        return false;
    }
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (p, d, h) in [(a.0, b.0 - a.0, hd), (a.1, b.1 - a.1, hl)] {
        if d.abs() < 1e-6 {
            if p.abs() > h {
                return false;
            }
        } else {
            let (mut ta, mut tb) = ((-h - p) / d, (h - p) / d);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return false;
            }
        }
    }
    t1 > 1e-4 && t0 < 1.0 - 1e-4
}

/// 한 점에서 다른 점으로 곧장 가면 벽·가구를 가로지르는가.
pub fn segment_blocked(ax: f32, az: f32, bx: f32, bz: f32) -> bool {
    scenery().rects.iter().any(|r| segment_hits_rect(ax, az, bx, bz, r))
}

/// 선분이 원(나무·분수·벤치·놀이터 기구)을 스치는가 — 몸 반지름만큼 넉넉히.
pub fn segment_hits_circle(ax: f32, az: f32, bx: f32, bz: f32, cx: f32, cz: f32, r: f32) -> bool {
    let (dx, dz) = (bx - ax, bz - az);
    let len2 = dx * dx + dz * dz;
    if len2 < 1e-9 {
        return (ax - cx).powi(2) + (az - cz).powi(2) < r * r;
    }
    let t = (((cx - ax) * dx + (cz - az) * dz) / len2).clamp(0.0, 1.0);
    let (px, pz) = (ax + dx * t, az + dz * t);
    (px - cx).powi(2) + (pz - cz).powi(2) < r * r
}

/// 벽·가구 **그리고** 나무·분수 같은 원까지 — 몸이 지나갈 수 있는가.
pub fn segment_blocked_any(ax: f32, az: f32, bx: f32, bz: f32) -> bool {
    if segment_blocked(ax, az, bx, bz) {
        return true;
    }
    scenery()
        .circles
        .iter()
        .any(|&(cx, cz, r)| segment_hits_circle(ax, az, bx, bz, cx, cz, r + BODY_RADIUS))
}

/// 이 선분을 막는 원(나무·분수·벤치) 하나.
pub fn blocking_circle(ax: f32, az: f32, bx: f32, bz: f32) -> Option<(f32, f32, f32)> {
    scenery()
        .circles
        .iter()
        .find(|&&(cx, cz, r)| segment_hits_circle(ax, az, bx, bz, cx, cz, r + BODY_RADIUS))
        .copied()
}

/// 벽을 뚫지 않고 (dx, dz) 만큼 움직인다.
/// 막히면 원(나무·분수)은 접선으로 돌고, 벽은 따라 미끄러진다.
/// 돌려주는 값: 실제로 움직인 거리.
pub fn slide_step(p: &mut [f32; 3], dx: f32, dz: f32) -> f32 {
    let len = (dx * dx + dz * dz).sqrt();
    if len < 1e-6 {
        return 0.0;
    }
    if !segment_blocked_any(p[0], p[2], p[0] + dx, p[2] + dz) {
        p[0] += dx;
        p[2] += dz;
        return len;
    }
    // ① 원(나무·분수·벤치)에 막혔으면 그 둘레를 목표 쪽으로 돌아간다.
    if crate::layout::segment_blocked(p[0], p[2], p[0] + dx, p[2] + dz) == false {
        if let Some((cx, cz, _r)) = blocking_circle(p[0], p[2], p[0] + dx, p[2] + dz) {
            let nx = p[0] - cx;
            let nz = p[2] - cz;
            let n = (nx * nx + nz * nz).sqrt().max(1e-4);
            let mut tx = -nz / n;
            let mut tz = nx / n;
            if tx * dx + tz * dz < 0.0 {
                tx = -tx;
                tz = -tz;
            }
            let step = len.min(0.28);
            if !segment_blocked_any(p[0], p[2], p[0] + tx * step, p[2] + tz * step) {
                p[0] += tx * step;
                p[2] += tz * step;
                return step;
            }
            if !segment_blocked_any(p[0], p[2], p[0] - tx * step, p[2] - tz * step) {
                p[0] -= tx * step;
                p[2] -= tz * step;
                return step;
            }
        }
    }
    // ② 벽이면 잘게 나눠 미끄러진다 — 벽에 닿으면 축 하나만 움직여 본다.
    let n = ((len / 0.2).ceil() as usize).clamp(1, 48);
    let (sx, sz) = (dx / n as f32, dz / n as f32);
    let mut moved = 0.0;
    for _ in 0..n {
        let sub = (sx * sx + sz * sz).sqrt();
        if !segment_blocked_any(p[0], p[2], p[0] + sx, p[2] + sz) {
            p[0] += sx;
            p[2] += sz;
            moved += sub;
            continue;
        }
        let mut best = 0.0f32;
        let mut bx = 0.0f32;
        let mut bz = 0.0f32;
        for (ax, az) in [(sx, 0.0f32), (0.0f32, sz), (-sz, sx), (sz, -sx)] {
            if (ax * ax + az * az).sqrt() < 1e-6 {
                continue;
            }
            if !segment_blocked_any(p[0], p[2], p[0] + ax, p[2] + az) {
                let l = (ax * ax + az * az).sqrt();
                if l > best {
                    best = l;
                    bx = ax;
                    bz = az;
                }
            }
        }
        if best < sub * 0.35 {
            break;
        }
        p[0] += bx;
        p[2] += bz;
        moved += best;
    }
    clamp_ground(p);
    moved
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

fn rects_json(out: &mut String, rects: &[Rect]) {
    out.push('[');
    for (k, r) in rects.iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str(&format!("[{},{},{},{},{}]", n(r.cx), n(r.cz), n(r.angle), n(r.half_w), n(r.half_d)));
    }
    out.push(']');
}

fn building_json(out: &mut String, id: &str, kind: &str, extra: usize, place: Place) {
    let p = plan_of(place);
    out.push_str(&format!(
        "{{\"id\":\"{}\",\"kind\":\"{}\",\"extra\":{},\"cx\":{},\"cz\":{},\"angle\":{},\"halfW\":{},\"halfD\":{},\"door\":{},\"height\":{},\"wall\":{},\"doorIn\":{},\"doorOut\":{},\"doorMid\":{}",
        id,
        kind,
        extra,
        n(p.cx),
        n(p.cz),
        n(p.angle),
        n(p.half_w),
        n(p.half_d),
        n(p.door),
        n(p.height),
        n(p.wall),
        xz(p.door_in()),
        xz(p.door_out()),
        xz(p.door_mid())
    ));
    out.push_str(",\"walls\":");
    rects_json(out, &p.walls());
    out.push_str(",\"solids\":[");
    for (k, (r, key, h)) in furniture_of(place).iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "[{},{},{},{},{},\"{}\",{}]",
            n(r.cx),
            n(r.cz),
            n(r.angle),
            n(r.half_w),
            n(r.half_d),
            key,
            n(*h)
        ));
    }
    out.push_str("],\"windows\":[");
    for (k, w) in p.windows(&windows_of(place)).iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "[{},{},{},{},{},{}]",
            n(w.x),
            n(w.z),
            n(w.yaw),
            n(w.half),
            n(w.sill),
            n(w.h)
        ));
    }
    out.push_str("]}");
}

/// 화면이 마을을 짓는 데 필요한 모든 좌표(한 번만 보낸다).
pub fn layout_json() -> String {
    let s = scenery();
    let mut o = String::with_capacity(48_000);
    o.push_str("{\"ok\":true,\"version\":7");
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
    // 건물 17채 — 벽·문·창·가구. 화면은 이 목록만 보고 그린다.
    o.push_str(",\"buildings\":[");
    for (k, &place) in buildings().iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        let (id, kind, extra) = match place {
            Place::Factory => (String::from("factory"), "factory", 0usize),
            Place::Bank => (String::from("bank"), "bank", 0),
            Place::House(i) => (format!("house{i}"), "house", i),
            Place::District(k) => (format!("district{k}"), "district", k),
        };
        building_json(&mut o, &id, kind, extra, place);
    }
    o.push(']');
    o.push_str(",\"houses\":[");
    for i in 0..10 {
        if i > 0 {
            o.push(',');
        }
        // buildings 안의 집 위치(공장·은행 다음) — 화면이 바로 찾도록.
        let rest = house_rest(i);
        let door = house_plan(i).door_mid();
        o.push_str(&format!(
            "{{\"owner\":{},\"angle\":{},\"pos\":{},\"stand\":{},\"halfW\":{},\"halfD\":{},\"door\":{},\"building\":{},\"rest\":{},\"restFace\":{}}}",
            i,
            n(home_angle(i)),
            xz(house_center(i)),
            xz(house_stand(i)),
            n(HOUSE_HALF_W),
            n(HOUSE_HALF_D),
            n(HOUSE_DOOR),
            2 + i,
            xz(rest),
            n(yaw_to(rest.0, rest.1, door.0, door.1))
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
    // 협동조합 공장 — 14×10, 문·큰 창문·U자 순환 통로
    let fp = factory_plan();
    o.push_str(&format!(
        ",\"factory\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"door\":{},\"height\":{},\"inside\":[{},{},{},{}],\"doorIn\":{},\"doorOut\":{},\"building\":0,\"spots\":[",
        n(FACTORY_CX),
        n(FACTORY_CZ),
        n(FACTORY_HALF_W),
        n(FACTORY_HALF_D),
        n(FACTORY_FACING),
        xz(fp.door_mid()),
        n(FACTORY_HEIGHT),
        n(FACTORY_CX - FACTORY_HALF_W),
        n(FACTORY_CX + FACTORY_HALF_W),
        n(FACTORY_CZ - FACTORY_HALF_D),
        n(FACTORY_CZ + FACTORY_HALF_D),
        xz(fp.door_in()),
        xz(fp.door_out())
    ));
    for (k, &(x, z, kind)) in factory_spots().iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("{{\"pos\":[{},{}],\"kind\":\"{}\"}}", n(x), n(z), kind));
    }
    o.push_str("]}");
    // 마을 은행 — 11×9, 로비·창구 3칸·금고실
    let bp = bank_plan();
    o.push_str(&format!(
        ",\"bank\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"door\":{},\"height\":{},\"inside\":[{},{},{},{}],\"doorIn\":{},\"doorOut\":{},\"building\":1,\"post\":{},\"queue\":[",
        n(BANK_CX),
        n(BANK_CZ),
        n(BANK_HALF_W),
        n(BANK_HALF_D),
        n(BANK_FACING),
        xz(bp.door_mid()),
        n(BANK_HEIGHT),
        n(BANK_CX - BANK_HALF_W),
        n(BANK_CX + BANK_HALF_W),
        n(BANK_CZ - BANK_HALF_D),
        n(BANK_CZ + BANK_HALF_D),
        xz(bp.door_in()),
        xz(bp.door_out()),
        xz(bank_post())
    ));
    for k in 0..4 {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(bank_queue(k)));
    }
    o.push_str("]}");
    // 신규 주거 단지(남쪽) — 심판·상인·은행장 + 새 이웃
    o.push_str(&format!(
        ",\"district\":{{\"z\":{},\"step\":{},\"capacity\":{},\"door\":{},\"houses\":[",
        n(DISTRICT_Z),
        n(DISTRICT_STEP),
        DISTRICT_CAPACITY,
        n(DISTRICT_DOOR)
    ));
    const DISTRICT_ROLES: [&str; DISTRICT_COUNT] = ["referee", "merchant", "banker", "resident", "resident"];
    const DISTRICT_NAMES: [&str; DISTRICT_COUNT] = ["심판집", "상인집", "은행장집", "새 이웃 A동", "새 이웃 B동"];
    for i in 0..DISTRICT_COUNT {
        if i > 0 {
            o.push(',');
        }
        let (rx, rz) = district_rest(i);
        let (dx, dz) = district_plan(i).door_mid();
        o.push_str(&format!(
            "{{\"i\":{},\"role\":\"{}\",\"name\":\"{}\",\"pos\":{},\"stand\":{},\"halfW\":{},\"halfD\":{},\"building\":{},\"rest\":{},\"restFace\":{}}}",
            i,
            DISTRICT_ROLES[i],
            DISTRICT_NAMES[i],
            xz(district_center(i)),
            xz(district_stand(i)),
            n(DISTRICT_HALF_W),
            n(DISTRICT_HALF_D),
            buildings().len() - DISTRICT_COUNT + i,
            xz((rx, rz)),
            n(yaw_to(rx, rz, dx, dz))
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
            let shop = Rect { cx: SHOP_X, cz: SHOPS[k].z, angle: SHOP_FACING, half_w: SHOP_HALF_W, half_d: SHOP_HALF_D };
            assert!(inside_rect(cx, cz, &shop));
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
        for k in 0..DISTRICT_COUNT {
            pts.push(district_stand(k));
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
    fn the_three_buildings_have_real_doors_with_the_right_widths() {
        for (plan, want_w, want_d, want_door, name) in [
            (factory_plan(), 14.0, 10.0, 3.2, "공장"),
            (bank_plan(), 11.0, 9.0, 3.0, "은행"),
            (house_plan(0), 8.0, 7.0, 2.6, "집"),
        ] {
            assert!((plan.half_w * 2.0 - want_w).abs() < 1e-3, "{name} 폭");
            assert!((plan.half_d * 2.0 - want_d).abs() < 1e-3, "{name} 깊이");
            assert!((plan.door - want_door).abs() < 1e-3, "{name} 문");
            // 문 한가운데는 뚫려 있고, 문 옆 벽은 막혀 있다.
            let (mx, mz) = plan.door_mid();
            assert!(scenery().rects.iter().all(|r| !inside_rect(mx, mz, r)), "{name} 문이 막혔다");
            let (wx, wz) = plan.at(plan.half_d, plan.half_w - 0.2);
            assert!(scenery().rects.iter().any(|r| inside_rect(wx, wz, r)), "{name} 앞벽이 없다");
            // 좌우 옆벽
            let (lx, lz) = plan.at(0.0, plan.half_w);
            assert!(scenery().rects.iter().any(|r| inside_rect(lx, lz, r)), "{name} 옆벽이 없다");
            // 문 밖·문 안은 안팎으로 갈린다
            assert!(!plan.inside(plan.door_out().0, plan.door_out().1));
            assert!(plan.inside(plan.door_in().0, plan.door_in().1));
        }
    }

    #[test]
    fn walking_through_the_door_reaches_the_inside() {
        for &place in buildings() {
            let p = plan_of(place);
            let start = p.door_out();
            let goal = match place {
                Place::Factory => p.at(4.0, 2.4),
                Place::Bank => p.at(3.0, 0.0),
                Place::House(_) => p.at(0.6, 0.2),
                Place::District(_) => p.at(0.7, 0.0),
            };
            let mut pos = [start.0, 0.0, start.1];
            for _ in 0..600 {
                let aim = nav_aim((pos[0], pos[2]), goal);
                let dx = aim.0 - pos[0];
                let dz = aim.1 - pos[2];
                let d = (dx * dx + dz * dz).sqrt();
                if d < 0.2 {
                    break;
                }
                let step = 0.12;
                let before = (pos[0], pos[2]);
                slide_step(&mut pos, dx / d * step, dz / d * step);
                push_out(&mut pos);
                assert!(
                    !segment_blocked(before.0, before.1, pos[0], pos[2]),
                    "{place:?} 벽을 뚫었다: {:?} → {:?}",
                    before,
                    (pos[0], pos[2])
                );
            }
            assert!(dist((pos[0], pos[2]), goal) < 0.6, "{place:?} 안으로 못 들어갔다: {:?}", (pos[0], pos[2]));
            assert!(p.inside(pos[0], pos[2]), "{place:?} 안이 아니다");
        }
    }

    #[test]
    fn the_factory_has_a_u_shaped_aisle_around_the_conveyor() {
        let p = factory_plan();
        let conv = p.rect_at(FACTORY_PLAN[2].0, FACTORY_PLAN[2].1, FACTORY_PLAN[2].2, FACTORY_PLAN[2].3);
        // 컨베이어를 도는 U자 통로 — 서쪽·북쪽·동쪽 순서로 걸어 본다.
        let loop_pts = [
            p.at(4.0, 0.0),
            p.at(3.4, 2.4),
            p.at(-0.2, 2.4),
            p.at(-2.0, 2.4),
            p.at(-2.0, 0.0),
            p.at(-2.0, -2.4),
            p.at(-0.2, -2.4),
            p.at(3.4, -2.4),
            p.at(4.0, 0.0),
        ];
        for &(x, z) in &loop_pts {
            assert!(p.inside(x, z), "({x},{z}) 공장 밖");
            assert!(!inside_rect(x, z, &conv), "({x},{z}) 컨베이어 안");
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)), "({x},{z}) 통로가 막혔다");
            let mut pos = [x, 0.0, z];
            push_out(&mut pos);
            assert!(dist((pos[0], pos[2]), (x, z)) < 1e-3, "({x},{z}) 밀려났다");
        }
        // 통로 폭 — 컨베이어 옆 통로 한가운데서 가장 가까운 벽·설비까지 1.35m 이상(폭 2.7m 이상)
        for side in [1.0f32, -1.0] {
            for u in [-0.2f32, 1.2, 3.0] {
                let (x, z) = p.at(u, side * 2.4);
                let free = scenery()
                    .rects
                    .iter()
                    .map(|r| rect_gap(x, z, r))
                    .fold(f32::MAX, f32::min);
                assert!(free > 1.35, "u={u} side={side} 여유 {free}");
            }
        }
        // 북쪽 연결 통로도 2.8m — 기계와 컨베이어 사이 한가운데
        for v in [-1.0f32, 0.0, 1.0] {
            let (x, z) = p.at(-2.0, v);
            let free = scenery().rects.iter().map(|r| rect_gap(x, z, r)).fold(f32::MAX, f32::min);
            assert!(free > 1.35, "v={v} 여유 {free}");
        }
    }

    /// 점에서 상자까지의 거리(안이면 0).
    fn rect_gap(x: f32, z: f32, r: &Rect) -> f32 {
        let (sa, ca) = r.angle.sin_cos();
        let (ux, uz) = (-sa, -ca);
        let (vx, vz) = (ca, -sa);
        let dx = x - r.cx;
        let dz = z - r.cz;
        let u = (dx * ux + dz * uz).abs() - r.half_d;
        let v = (dx * vx + dz * vz).abs() - r.half_w;
        let (u, v) = (u.max(0.0), v.max(0.0));
        (u * u + v * v).sqrt()
    }

    #[test]
    fn each_house_has_room_to_walk_in_and_around_the_furniture() {
        for i in 0..10 {
            let p = house_plan(i);
            let rest = house_rest(i);
            assert!(p.inside(rest.0, rest.1), "집 {i} 쉬는 자리가 밖");
            assert!(scenery().rects.iter().all(|r| !inside_rect(rest.0, rest.1, r)), "집 {i} 쉬는 자리가 가구에 막힘");
            // 현관 → 거실 → 침대 앞까지 곧장 걸린다
            let door = p.door_in();
            for &(tx, tz) in &[rest, p.at(-1.2, 0.0), p.at(3.0, 1.6), p.at(3.0, -1.6)] {
                for k in 1..=40 {
                    let t = k as f32 / 40.0;
                    let x = door.0 + (tx - door.0) * t;
                    let z = door.1 + (tz - door.1) * t;
                    assert!(
                        scenery().rects.iter().all(|r| !inside_rect(x, z, r)),
                        "집 {i} 문→({tx},{tz}) 가 막혔다"
                    );
                }
            }
        }
    }

    #[test]
    fn the_south_district_has_five_walk_in_homes_in_a_row() {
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
            let plan = district_plan(i);
            assert!(plan.inside(x, z));
            assert!(!scenery().rects.iter().any(|r| inside_rect(district_rest(i).0, district_rest(i).1, r)));
        }
        assert!(DISTRICT_CAPACITY > DISTRICT_COUNT);
    }

    #[test]
    fn route_goes_through_the_door_only() {
        // 밖 → 집 안 : 문 밖, 문 안 순서
        let p = house_plan(3);
        let out = p.at(p.half_d + 3.0, 0.0);
        let inside = house_rest(3);
        assert!(!p.inside(out.0, out.1));
        let r = route(out, inside);
        assert_eq!(r.len(), 2);
        assert!(dist(r[0], p.door_out()) < 1e-4 && dist(r[1], p.door_in()) < 1e-4);
        // 안 → 밖 : 반대 순서
        let r = route(inside, out);
        assert_eq!(r.len(), 2);
        assert!(dist(r[0], p.door_in()) < 1e-4 && dist(r[1], p.door_out()) < 1e-4);
        // 둘 다 밖이면 경유점이 없다
        assert!(route(out, (0.0, 0.0)).is_empty());
    }

    #[test]
    fn walls_stop_a_step_that_would_pass_through() {
        let p = bank_plan();
        // 앞벽 한가운데(문 옆) 밖에서 안쪽으로 — 벽을 뚫지 못한다.
        let (wx, wz) = p.at(p.half_d + p.wall * 0.5, 2.4);
        let mut pos = [wx, 0.0, wz + 0.8];
        let _ = slide_step(&mut pos, 0.0, -1.6);
        assert!(pos[2] > p.at(p.half_d + p.wall, 2.4).1 - 0.02, "앞벽을 뚫었다: {pos:?}");
        // 옆벽도 마찬가지
        let (sx, sz) = p.at(0.0, p.half_w + p.wall);
        let mut pos = [sx + 0.8, 0.0, sz];
        let _ = slide_step(&mut pos, -1.6, 0.0);
        assert!(pos[0] > sx - 0.02, "옆벽을 뚫었다: {pos:?}");
    }

    /// 두 회전 상자가 겹치는가(분리축 정리).
    fn obb_overlap(a: &Rect, b: &Rect) -> bool {
        let axes = |r: &Rect| {
            let (sa, ca) = r.angle.sin_cos();
            [(-sa, -ca), (ca, -sa)]
        };
        let aa = axes(a);
        let ba = axes(b);
        for ax in [aa[0], aa[1], ba[0], ba[1]] {
            let proj = |r: &Rect| {
                let (sa, ca) = r.angle.sin_cos();
                let (ux, uz) = (-sa, -ca);
                let (vx, vz) = (ca, -sa);
                let c = (r.cx * ax.0 + r.cz * ax.1).abs();
                let hu = (ux * ax.0 + uz * ax.1).abs() * r.half_d;
                let hv = (vx * ax.0 + vz * ax.1).abs() * r.half_w;
                (c, hu + hv)
            };
            let (ca_, ra) = proj(a);
            let (cb_, rb) = proj(b);
            // 중심 투영 거리와 반경 합을 비교(중심이 원점 기준이므로 상대 거리 사용)
            let d = ((a.cx - b.cx) * ax.0 + (a.cz - b.cz) * ax.1).abs();
            let _ = (ca_, cb_);
            if d > ra + rb {
                return false;
            }
        }
        true
    }

    #[test]
    fn buildings_do_not_overlap_each_other() {
        let grow = 0.35; // 지붕·처마 여유
        let list = buildings();
        for i in 0..list.len() {
            for j in i + 1..list.len() {
                let pa = plan_of(list[i]);
                let pb = plan_of(list[j]);
                let ra = Rect { cx: pa.cx, cz: pa.cz, angle: pa.angle, half_w: pa.half_w + grow, half_d: pa.half_d + grow };
                let rb = Rect { cx: pb.cx, cz: pb.cz, angle: pb.angle, half_w: pb.half_w + grow, half_d: pb.half_d + grow };
                assert!(!obb_overlap(&ra, &rb), "{:?} 와 {:?} 가 겹친다", list[i], list[j]);
            }
        }
        // 상가·트랙과도 겹치지 않는다
        for &place in list {
            let p = plan_of(place);
            for s in SHOPS.iter() {
                let shop = Rect { cx: SHOP_X, cz: s.z, angle: SHOP_FACING, half_w: SHOP_HALF_W, half_d: SHOP_HALF_D };
                let r = Rect { cx: p.cx, cz: p.cz, angle: p.angle, half_w: p.half_w + grow, half_d: p.half_d + grow };
                assert!(!obb_overlap(&r, &shop), "{place:?} 가 상점과 겹친다");
            }
        }
        // 트랙(타원)과도 떨어져 있다
        for &place in list {
            let p = plan_of(place);
            let far = (p.cx - TRACK_CX).abs() > TRACK_AX + TRACK_HALF_WIDTH + 1.0 || (p.cz - TRACK_CZ).abs() > TRACK_AZ + TRACK_HALF_WIDTH + 1.0;
            assert!(far, "{place:?} 가 트랙과 겹친다");
        }
    }

    #[test]
    fn trees_lamps_and_benches_stay_out_of_buildings() {
        let s = scenery();
        for &(x, z, r) in &s.circles {
            assert!(on_ground([x, 0.0, z]), "({x},{z}) 대지 밖");
            for &place in buildings() {
                let p = plan_of(place);
                assert!(!p.inside(x, z), "({x},{z}) {place:?} 안에 나무·가로등이 있다");
            }
            for rect in &s.rects {
                assert!(!inside_rect_pad(x, z, rect, r), "({x},{z}) 벽·가구와 겹친다");
            }
        }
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
        assert!(j.contains("\"track\":{\"cx\":-40"));
        for key in [
            "\"version\":7",
            "\"factory\":{",
            "\"bank\":{",
            "\"district\":{",
            "\"spots\":[",
            "\"queue\":[",
            "\"buildings\":[",
            "\"solids\":[",
            "\"windows\":[",
            "\"doorIn\":",
            "\"doorOut\":",
            "\"height\":",
        ] {
            assert!(j.contains(key), "{key}");
        }
        assert!(j.contains("심판집") && j.contains("은행장집") && j.contains("새 이웃 A동"));
        // 건물 17채(공장·은행·집 10·단지 5)
        assert_eq!(j.matches("\"kind\":\"house\"").count(), 10);
        assert_eq!(j.matches("\"kind\":\"district\"").count(), DISTRICT_COUNT);
        assert!(scenery().trees.len() > 30, "{}", scenery().trees.len());
    }
}
