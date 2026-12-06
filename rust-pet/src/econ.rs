//! 마을 경제 `v1.4.0` — 지갑(보유 금액·집 단계·장비·가구·전적), 1:1 트랙 내기와
//! 응원 배당 정산, 상가 5곳의 구매 판단, 고용주가 주는 알바, 거래 장부.
//!
//! 이 모듈은 **순수 계산만** 한다(좌표 이동·생활 틱은 `world.rs`, 좌표는 `layout.rs`).
//! 그래야 돈이 새거나 사라지지 않는지를 단위 테스트로 바로 확인할 수 있다.
//!
//! * 10마리 로봇은 각자 `1,000만 원`으로 시작한다. 심판·상인 로봇도 따로 잔고를 갖는다.
//! * 내기 판돈은 두 로봇이 각자 걸고, 이긴 쪽이 판돈 전부에서 심판 수수료를 뺀 상금을 받는다.
//! * 관전 로봇의 응원 투자는 **파리뮤추얼** — 이긴 쪽에 건 사람들이 진 쪽 응원금을 나눠 갖는다.
//! * 상가 5곳: 장비점·건축사무소·가구점·마트·카페. 판 돈은 상인 지갑으로 간다.
//! * **닫힌 경제**: 알바비는 허공에서 생기지 않고 상인(배달·공원 정리)과 심판(트랙 정비)이
//!   자기 지갑에서 준다. 둘 다 바닥일 때만 마을 지원금이 나온다(장부에 따로 남는다).
//! * 경주 속도는 출발 순간 고정되지 않는다 — **체력**이 떨어지고 **막판 스퍼트**가 터져 역전이 난다.

pub use crate::layout::{start_point, track_point, track_yaw, LAP_LENGTH};

/// 마을 로봇 한 마리의 시작 자본 — 1,000만 원.
pub const START_MONEY: i64 = 10_000_000;
/// 심판 로봇의 시작 잔고(수수료로 불어나고 트랙 정비 알바비로 풀린다).
pub const REFEREE_START: i64 = 2_500_000;
/// 상인 로봇의 시작 잔고(매출이 쌓이고 배달·정리 알바비로 풀린다).
pub const MERCHANT_START: i64 = 4_000_000;
/// 이 아래로 떨어지면 알바를 뛰는 선.
pub const POOR_LINE: i64 = 500_000;
/// 상점에서 사고도 남겨 두는 생활비.
pub const RESERVE: i64 = 400_000;
/// 알바 한 번의 품삯.
pub const JOB_PAY: i64 = 180_000;
/// 판돈 하한·상한 — 잔고의 5%를 걸되 이 범위로 자른다.
pub const STAKE_MIN: i64 = 200_000;
pub const STAKE_MAX: i64 = 1_000_000;
/// 응원 투자 하한·상한 — 잔고의 2.5%.
pub const CHEER_MIN: i64 = 50_000;
pub const CHEER_MAX: i64 = 100_000;
/// 심판 수수료 4% (판돈), 응원 배당 수수료 5% (진 쪽 응원금).
pub const FEE_BPS: i64 = 400;
pub const CHEER_FEE_BPS: i64 = 500;

/// 집 단계 이름 — 1단계 오두막에서 4단계 저택까지.
pub const HOUSE_NAMES: [&str; 4] = ["오두막", "2층집", "정원집", "저택"];
/// 집을 다음 단계로 올리는 값.
pub const HOUSE_COST: [i64; 4] = [0, 1_000_000, 2_500_000, 5_000_000];
/// 집 단계별로 들여놓을 수 있는 가구 수.
pub const HOUSE_ROOM: [u32; 4] = [2, 3, 5, 6];
/// 트랙 장비 이름 — 없음 → 운동화 → 터보칩 → 부스터.
pub const GEAR_NAMES: [&str; 4] = ["없음", "운동화", "터보칩", "부스터"];
/// 장비 값.
pub const GEAR_COST: [i64; 4] = [0, 500_000, 1_200_000, 2_400_000];
/// 장비가 올려 주는 트랙 속도(배율 보너스).
pub const GEAR_SPEED: [f32; 4] = [0.0, 0.06, 0.13, 0.21];

/// 가구 — (이름, 키, 값). 집 안 활동이 이것으로 정해진다.
pub const FURNITURE: [(&str, &str, i64); 6] = [
    ("침대", "bed", 300_000),
    ("화분", "plants", 200_000),
    ("책장", "books", 250_000),
    ("주방", "kitchen", 400_000),
    ("TV", "tv", 600_000),
    ("피아노", "piano", 1_200_000),
];

/// 마트 먹을거리 — (이름, 값, 채워 주는 기운).
pub const FOODS: [(&str, i64, f32); 3] = [("김밥", 8_000, 0.18), ("도시락", 12_000, 0.24), ("과일 바구니", 15_000, 0.3)];
/// 카페 메뉴 — (이름, 값).
pub const DRINKS: [(&str, i64); 3] = [("아이스티", 5_000), ("초코라떼", 7_000), ("딸기 케이크", 9_000)];
/// 충전소 배터리 충전 한 번 값(가득 찰 때까지).
pub const CHARGE_PRICE: i64 = 6_000;

// ---------------------------------------------------------------- 지갑

/// 로봇 한 마리의 살림 — 보유 금액·집 단계·장비·가구·전적.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wallet {
    pub money: i64,
    /// 1 = 오두막 … 4 = 저택
    pub house: u8,
    /// 0 = 없음, 1 = 운동화, 2 = 터보칩, 3 = 부스터
    pub gear: u8,
    /// 가진 가구(비트 i = FURNITURE[i])
    pub furniture: u8,
    pub wins: u16,
    pub races: u16,
    pub jobs: u16,
}

impl Wallet {
    pub fn new(money: i64) -> Self {
        Wallet {
            money,
            house: 1,
            gear: 0,
            furniture: 0,
            wins: 0,
            races: 0,
            jobs: 0,
        }
    }

    pub fn house_name(&self) -> &'static str {
        HOUSE_NAMES[(self.house.clamp(1, 4) - 1) as usize]
    }

    pub fn gear_name(&self) -> &'static str {
        GEAR_NAMES[self.gear.min(3) as usize]
    }

    pub fn has(&self, item: usize) -> bool {
        item < FURNITURE.len() && self.furniture & (1 << item) != 0
    }

    pub fn furniture_count(&self) -> u32 {
        (self.furniture & 0x3f).count_ones()
    }

    /// 지금 집에 더 들일 수 있는 가구 수.
    pub fn room_left(&self) -> u32 {
        HOUSE_ROOM[(self.house.clamp(1, 4) - 1) as usize].saturating_sub(self.furniture_count())
    }

    /// 다음 집 단계의 값(저택이면 None).
    pub fn next_house_cost(&self) -> Option<i64> {
        if self.house >= 4 {
            None
        } else {
            Some(HOUSE_COST[self.house.clamp(1, 3) as usize])
        }
    }

    /// 다음 장비의 값(부스터면 None).
    pub fn next_gear_cost(&self) -> Option<i64> {
        if self.gear >= 3 {
            None
        } else {
            Some(GEAR_COST[self.gear as usize + 1])
        }
    }

    /// 다음에 들일 가구(목록 순서대로) — 자리가 없거나 다 있으면 None.
    pub fn next_furniture(&self) -> Option<usize> {
        if self.room_left() == 0 {
            return None;
        }
        (0..FURNITURE.len()).find(|&i| !self.has(i))
    }

    /// 승률(0..1). 아직 경기가 없으면 0.5 로 본다.
    pub fn win_rate(&self) -> f32 {
        if self.races == 0 {
            0.5
        } else {
            self.wins as f32 / self.races as f32
        }
    }

    /// 장비가 올려 주는 트랙 속도 보너스.
    pub fn speed_bonus(&self) -> f32 {
        GEAR_SPEED[self.gear.min(3) as usize]
    }

    /// 집·장비·가구 값까지 더한 자산 — 순위표에 쓴다.
    pub fn worth(&self) -> i64 {
        let mut v = self.money;
        for t in 1..self.house.clamp(1, 4) as usize {
            v += HOUSE_COST[t];
        }
        for g in 1..=self.gear.min(3) as usize {
            v += GEAR_COST[g];
        }
        for (i, f) in FURNITURE.iter().enumerate() {
            if self.has(i) {
                v += f.2;
            }
        }
        v
    }
}

/// 이 로봇이 걸 판돈 — 잔고의 5%, 20만~100만 원.
pub fn stake_for(money: i64) -> i64 {
    (money / 20).clamp(STAKE_MIN, STAKE_MAX)
}

/// 응원 투자 금액 — 잔고의 2.5%, 5만~10만 원.
pub fn cheer_for(money: i64) -> i64 {
    (money / 40).clamp(CHEER_MIN, CHEER_MAX)
}

// ---------------------------------------------------------------- 내기

/// 트랙에서 벌어지는 내기 한 판의 단계.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// 제안을 받아들여 둘이 트랙으로 걸어가는 중
    Call,
    /// 출발선에서 달리는 중
    Run,
    /// 결승 — 심판 판정과 정산이 끝나 결과를 보여 주는 중
    Done,
}

impl Phase {
    pub fn key(self) -> &'static str {
        match self {
            Phase::Call => "call",
            Phase::Run => "run",
            Phase::Done => "done",
        }
    }
}

/// 관전 로봇 한 마리의 응원 투자.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cheer {
    /// 응원한 로봇
    pub who: usize,
    /// 어느 주자에게 걸었나 (0 = a, 1 = b)
    pub on: u8,
    pub amount: i64,
}

/// 한 주자의 달리기 성향 — 출발 때 정해지지만 속도는 달리는 내내 바뀐다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runner {
    /// 처음 속도(m/s) — 성격·장비·기운
    pub base: f32,
    /// 체력(0.55..1) — 낮을수록 뒤로 갈수록 처진다
    pub stamina: f32,
    /// 막판 스퍼트 세기(0..0.3)
    pub kick: f32,
    /// 스퍼트가 터지는 진행도(0.68..0.9)
    pub kick_at: f32,
    /// 속도 물결의 위상
    pub phase: f32,
}

impl Runner {
    /// 진행도 `p`, 달린 시간 `t` 에서의 순간 속도(m/s).
    pub fn pace(&self, p: f32, t: f32) -> f32 {
        let fatigue = 1.0 - (1.0 - self.stamina) * 0.42 * p.clamp(0.0, 1.0);
        let kick = if p >= self.kick_at {
            // 스퍼트는 0.04 구간에 걸쳐 차오른다.
            self.kick * ((p - self.kick_at) / 0.04).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wobble = 1.0 + 0.045 * (t * 1.35 + self.phase).sin();
        (self.base * fatigue * (1.0 + kick) * wobble).max(0.5)
    }
}

/// 1:1 내기 한 판.
#[derive(Clone, Debug)]
pub struct Race {
    pub seq: u64,
    pub a: usize,
    pub b: usize,
    pub phase: Phase,
    /// 지금 단계에서 흐른 시간(초)
    pub t: f32,
    /// 0..1 한 바퀴 진행도
    pub progress: [f32; 2],
    /// 지금 순간 속도(m/s) — 화면 중계용
    pub speed: [f32; 2],
    pub runners: [Runner; 2],
    /// 두 주자가 건 판돈(같은 값)
    pub stake: i64,
    pub bets: Vec<Cheer>,
    pub winner: Option<u8>,
    /// 화면·중계에 띄울 한 줄
    pub note: String,
    /// 제안한 쪽 (0 = a)
    pub proposer: u8,
    /// 지금 앞선 주자(0/1)
    pub leader: u8,
    /// 선두가 바뀐 횟수(역전)
    pub lead_changes: u16,
    /// 스퍼트가 터졌는가
    pub kicked: [bool; 2],
}

impl Race {
    pub fn new(seq: u64, a: usize, b: usize, stake: i64, proposer: u8) -> Self {
        let r = Runner {
            base: 4.0,
            stamina: 0.8,
            kick: 0.1,
            kick_at: 0.8,
            phase: 0.0,
        };
        Race {
            seq,
            a,
            b,
            phase: Phase::Call,
            t: 0.0,
            progress: [0.0, 0.0],
            speed: [r.base; 2],
            runners: [r, r],
            stake,
            bets: Vec::new(),
            winner: None,
            note: String::new(),
            proposer,
            leader: 0,
            lead_changes: 0,
            kicked: [false; 2],
        }
    }

    /// 슬롯(0/1) → 로봇 id
    pub fn racer(&self, slot: usize) -> usize {
        if slot == 0 {
            self.a
        } else {
            self.b
        }
    }

    pub fn slot_of(&self, id: usize) -> Option<usize> {
        if id == self.a {
            Some(0)
        } else if id == self.b {
            Some(1)
        } else {
            None
        }
    }

    /// 달리는 중 dt 초를 진행한다. 결승선을 먼저 지난 주자가 있으면 그 슬롯을 돌려준다.
    /// 역전(초반 15% 이후 선두 교체)이 나면 `lead_changes` 가 오른다.
    pub fn run(&mut self, dt: f32) -> Option<u8> {
        self.t += dt;
        for s in 0..2 {
            let v = self.runners[s].pace(self.progress[s], self.t);
            self.speed[s] = v;
            self.progress[s] += v / LAP_LENGTH * dt;
            if self.progress[s] >= self.runners[s].kick_at && !self.kicked[s] {
                self.kicked[s] = true;
            }
        }
        let lead = if self.progress[0] >= self.progress[1] { 0 } else { 1 };
        if lead != self.leader {
            if self.progress[0].max(self.progress[1]) > 0.15 {
                self.lead_changes += 1;
            }
            self.leader = lead;
        }
        if self.progress[0] >= 1.0 || self.progress[1] >= 1.0 {
            Some(lead)
        } else {
            None
        }
    }
}

/// 정산 결과 — 누가 얼마를 받고 심판이 얼마를 가져가는지.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settlement {
    /// 두 주자가 건 판돈 합계
    pub pot: i64,
    /// 심판이 가져가는 판돈 수수료
    pub fee: i64,
    /// 이긴 주자가 받는 상금
    pub prize: i64,
    /// 심판이 가져가는 응원 배당 수수료
    pub cheer_fee: i64,
    /// 응원한 로봇별 돌려받는 금액
    pub payouts: Vec<(usize, i64)>,
    /// 진 주자가 잃는 돈(= 판돈)
    pub stake: i64,
}

/// 심판 정산 — 판돈에서 수수료를 떼고, 응원 배당은 파리뮤추얼로 나눈다.
///
/// * 아무도 이긴 쪽에 걸지 않았으면 응원금은 그대로 돌려준다(수수료 없음).
/// * 진 쪽 응원금이 없으면(모두 같은 편) 응원금도 그대로 돌려준다.
/// * 나눗셈 끝전(몇 원)은 심판 수수료에 얹어 돈이 한 푼도 사라지지 않게 한다.
pub fn settle(stake: i64, winner: u8, bets: &[Cheer]) -> Settlement {
    let stake = stake.max(0);
    let pot = stake.saturating_mul(2);
    let fee = pot * FEE_BPS / 10_000;
    let prize = pot - fee;

    let total: i64 = bets.iter().map(|b| b.amount.max(0)).sum();
    let win_stake: i64 = bets
        .iter()
        .filter(|b| b.on == winner)
        .map(|b| b.amount.max(0))
        .sum();
    let lose_stake = total - win_stake;

    let mut out = Settlement {
        pot,
        fee,
        prize,
        cheer_fee: 0,
        payouts: Vec::new(),
        stake,
    };

    if win_stake > 0 && lose_stake > 0 {
        out.cheer_fee = lose_stake * CHEER_FEE_BPS / 10_000;
        let pool = lose_stake - out.cheer_fee;
        for b in bets {
            if b.on == winner && b.amount > 0 {
                // 건 돈은 돌려받고, 진 쪽 응원금을 건 비율대로 나눠 갖는다.
                out.payouts
                    .push((b.who, b.amount + pool * b.amount / win_stake));
            }
        }
        let paid: i64 = out.payouts.iter().map(|(_, v)| *v).sum();
        out.cheer_fee += total - out.cheer_fee - paid; // 끝전
    } else {
        // 맞힌 사람이 없거나 모두 같은 편 — 건 돈만 그대로 돌려준다.
        for b in bets {
            if b.amount > 0 {
                out.payouts.push((b.who, b.amount));
            }
        }
    }
    out
}

/// 내기 제안을 받아들일 확률 — 성격·기운·잔고·최근 승률·친밀도를 본다.
///
/// 상대가 훨씬 세 보이거나(승률 차) 판돈이 잔고에 비해 크면 꺼린다.
pub fn accept_score(
    my_win_rate: f32,
    rival_win_rate: f32,
    energy: f32,
    money: i64,
    stake: i64,
    affinity: f32,
    key: &str,
) -> f32 {
    let mut s = 0.26;
    s += race_urge(key) * 0.42;
    s += (energy.clamp(0.0, 1.0) - 0.45) * 0.55;
    s += (money as f32 / START_MONEY as f32).clamp(0.0, 1.0) * 0.14;
    s += affinity.clamp(0.0, 1.0) * 0.22;
    s -= (rival_win_rate - my_win_rate).max(0.0) * 1.5;
    if stake * 5 > money {
        s -= 0.45;
    }
    s.clamp(0.0, 0.97)
}

/// 성격별로 내기를 걸고 싶어 하는 정도 (0..1).
pub fn race_urge(key: &str) -> f32 {
    match key {
        "lively" => 0.95,
        "mischief" => 0.9,
        "curious" => 0.6,
        "strict" => 0.55,
        "hungry" => 0.5,
        "affectionate" => 0.4,
        "caring" => 0.34,
        "easygoing" => 0.32,
        "timid" => 0.22,
        _ => 0.15, // sleepy
    }
}

/// 성격별로 상가에 들르고 싶어 하는 정도.
pub fn shop_urge(key: &str) -> f32 {
    match key {
        "strict" => 1.35,
        "hungry" => 1.3,
        "curious" => 1.2,
        "lively" => 1.15,
        "affectionate" => 1.05,
        "caring" => 0.95,
        "mischief" => 0.9,
        "timid" => 0.85,
        "easygoing" => 0.7,
        _ => 0.6, // sleepy
    }
}

/// 성격별 카페 사랑.
pub fn cafe_urge(key: &str) -> f32 {
    match key {
        "affectionate" => 1.5,
        "caring" => 1.3,
        "easygoing" => 1.25,
        "curious" => 1.1,
        "hungry" => 1.0,
        "lively" => 0.9,
        "sleepy" => 0.9,
        "timid" => 0.7,
        "mischief" => 0.8,
        _ => 0.6, // strict
    }
}

/// 성격별 막판 스퍼트 성향(0..1).
pub fn kick_urge(key: &str) -> f32 {
    match key {
        "lively" => 0.95,
        "mischief" => 0.85,
        "strict" => 0.7,
        "curious" => 0.6,
        "hungry" => 0.55,
        "affectionate" => 0.5,
        "caring" => 0.45,
        "timid" => 0.4,
        "easygoing" => 0.3,
        _ => 0.25,
    }
}

// ---------------------------------------------------------------- 상가

/// 상가에서 사는 것. 어느 가게인지는 [`Purchase::shop`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purchase {
    Gear(u8),
    House(u8),
    Furniture(u8),
    Food(u8),
    Drink(u8),
    /// 충전소에서 배터리를 가득 채운다
    Charge,
}

impl Purchase {
    pub fn name(self) -> &'static str {
        match self {
            Purchase::Gear(g) => GEAR_NAMES[g.min(3) as usize],
            Purchase::House(h) => HOUSE_NAMES[(h.clamp(1, 4) - 1) as usize],
            Purchase::Furniture(f) => FURNITURE[(f as usize).min(FURNITURE.len() - 1)].0,
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].0,
            Purchase::Drink(d) => DRINKS[(d as usize).min(DRINKS.len() - 1)].0,
            Purchase::Charge => "배터리 충전",
        }
    }

    pub fn price(self) -> i64 {
        match self {
            Purchase::Gear(g) => GEAR_COST[g.min(3) as usize],
            Purchase::House(h) => HOUSE_COST[(h.clamp(1, 4) - 1) as usize],
            Purchase::Furniture(f) => FURNITURE[(f as usize).min(FURNITURE.len() - 1)].2,
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].1,
            Purchase::Drink(d) => DRINKS[(d as usize).min(DRINKS.len() - 1)].1,
            Purchase::Charge => CHARGE_PRICE,
        }
    }

    /// 파는 가게(layout::SHOPS 의 id) — 장비 0 · 건축 1 · 가구 2 · 마트 3 · 카페 4 · 충전소 5.
    pub fn shop(self) -> usize {
        match self {
            Purchase::Gear(_) => 0,
            Purchase::House(_) => 1,
            Purchase::Furniture(_) => 2,
            Purchase::Food(_) => 3,
            Purchase::Drink(_) => 4,
            Purchase::Charge => 5,
        }
    }

    /// 지갑에 반영한다(돈은 부르는 쪽이 옮긴다).
    pub fn apply(self, w: &mut Wallet) {
        match self {
            Purchase::Gear(g) => w.gear = g.min(3),
            Purchase::House(h) => w.house = h.clamp(1, 4),
            Purchase::Furniture(f) => w.furniture |= 1 << (f as usize).min(FURNITURE.len() - 1),
            Purchase::Food(_) | Purchase::Drink(_) | Purchase::Charge => {}
        }
    }

    /// 사면 기운이 얼마나 차는가.
    pub fn energy(self) -> f32 {
        match self {
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].2,
            Purchase::Drink(_) => 0.08,
            _ => 0.0,
        }
    }
}

/// 큰 살림(장비·집·가구) 중 지금 살 만한 것 — 가장 뒤처진 쪽부터. 사고도 `reserve` 는 남긴다.
pub fn plan_purchase(w: &Wallet, reserve: i64) -> Option<Purchase> {
    let afford = |p: i64| w.money - p >= reserve;
    let gear = w
        .next_gear_cost()
        .filter(|&p| afford(p))
        .map(|_| (w.gear as f32, Purchase::Gear(w.gear + 1)));
    let house = w
        .next_house_cost()
        .filter(|&p| afford(p))
        .map(|_| ((w.house - 1) as f32, Purchase::House(w.house + 1)));
    let furniture = w
        .next_furniture()
        .filter(|&i| afford(FURNITURE[i].2))
        // 가구는 두 개를 한 단계로 친다 — 장비·집보다 너무 앞서지 않게.
        .map(|i| (w.furniture_count() as f32 * 0.5, Purchase::Furniture(i as u8)));
    [gear, house, furniture]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, p)| p)
}

/// 기운이 떨어졌을 때 마트에서 살 먹을거리(배고플수록 큰 것).
pub fn plan_snack(w: &Wallet, energy: f32) -> Option<Purchase> {
    if energy > 0.8 {
        return None;
    }
    let pick = if energy < 0.45 { 2 } else if energy < 0.62 { 1 } else { 0 };
    let p = Purchase::Food(pick);
    (w.money - p.price() >= RESERVE / 4).then_some(p)
}

/// 카페 한 잔 — 메뉴는 로봇마다 다르게(id 로 고른다).
pub fn plan_drink(w: &Wallet, id: usize) -> Option<Purchase> {
    let p = Purchase::Drink((id % DRINKS.len()) as u8);
    (w.money - p.price() >= RESERVE / 4).then_some(p)
}

/// 지쳤을 때 어떻게 기운을 되찾을까 — 집에서 쉬기 · 마트에서 먹기 · 충전소에서 충전.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recover {
    Home,
    Food,
    Charge,
}

impl Recover {
    pub fn label(self) -> &'static str {
        match self {
            Recover::Home => "집에서 쉬기",
            Recover::Food => "마트에서 먹기",
            Recover::Charge => "충전소에서 충전",
        }
    }
}

/// 회복 방법 고르기 — 성격·가진 침대·잔고·거리(집까지 `d_home`, 상가까지 `d_shop`)로 점수를 매긴다.
/// `noise` 는 방법마다 0..1 난수 세 개.
pub fn plan_recovery(w: &Wallet, key: &str, d_home: f32, d_shop: f32, noise: [f32; 3]) -> Recover {
    let near = |d: f32| 1.0 / (1.0 + d / 18.0);
    let mut home = 1.0 + if w.has(0) { 0.6 } else { 0.0 };
    let mut food = 0.75;
    let mut charge = 0.85;
    match key {
        "sleepy" | "easygoing" => home += 0.7,
        "hungry" => food += 1.1,
        "lively" | "curious" | "strict" | "mischief" => charge += 0.5,
        "caring" | "affectionate" => food += 0.3,
        _ => {}
    }
    home *= near(d_home) * (0.75 + 0.5 * noise[0]);
    food *= near(d_shop) * (0.75 + 0.5 * noise[1]);
    charge *= near(d_shop) * (0.75 + 0.5 * noise[2]);
    if w.money - FOODS[2].1 < RESERVE / 4 {
        food = 0.0;
    }
    if w.money - CHARGE_PRICE < RESERVE / 4 {
        charge = 0.0;
    }
    if home >= food && home >= charge {
        Recover::Home
    } else if food >= charge {
        Recover::Food
    } else {
        Recover::Charge
    }
}

/// 잔고가 바닥에 가까워 알바가 필요한가.
pub fn needs_job(money: i64) -> bool {
    money < POOR_LINE
}

// ---------------------------------------------------------------- 알바

/// 알바 종류 — 누가 품삯을 주는지까지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// 상가 배달 — 상인이 준다
    Delivery,
    /// 공원 정리 — 상인(상가 번영회)이 준다
    Park,
    /// 트랙 정비 — 심판이 준다
    Track,
}

impl Job {
    pub fn from_u8(k: u8) -> Job {
        match k {
            0 => Job::Delivery,
            1 => Job::Park,
            _ => Job::Track,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Job::Delivery => 0,
            Job::Park => 1,
            Job::Track => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Job::Delivery => "상가 배달 알바",
            Job::Park => "공원 정리 알바",
            Job::Track => "트랙 정비 알바",
        }
    }

    /// 품삯을 주는 쪽 — true 면 심판, false 면 상인.
    pub fn paid_by_referee(self) -> bool {
        self == Job::Track
    }
}

/// 품삯 출처. 고용주에게 돈이 없으면 다른 고용주가, 둘 다 없으면 마을 지원금.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payer {
    Referee,
    Merchant,
    /// 마을 지원금 — 둘 다 바닥일 때만(새로 생기는 돈)
    Support,
}

/// 누가 품삯을 낼지 정한다. 고용주는 품삯을 주고도 `RESERVE` 를 남겨야 한다.
pub fn wage_payer(job: Job, referee_money: i64, merchant_money: i64) -> Payer {
    let can = |m: i64| m - JOB_PAY >= RESERVE;
    let first = if job.paid_by_referee() { Payer::Referee } else { Payer::Merchant };
    let money = |p: Payer| match p {
        Payer::Referee => referee_money,
        _ => merchant_money,
    };
    let second = if first == Payer::Referee { Payer::Merchant } else { Payer::Referee };
    if can(money(first)) {
        first
    } else if can(money(second)) {
        second
    } else {
        Payer::Support
    }
}

/// 어떤 알바를 할까 — 돈이 많은 고용주 쪽 일이 더 자주 난다.
pub fn pick_job(roll: f32, referee_money: i64, merchant_money: i64) -> Job {
    let total = (referee_money + merchant_money).max(1) as f32;
    let track_share = (referee_money as f32 / total).clamp(0.15, 0.7);
    if roll < track_share {
        Job::Track
    } else if roll < track_share + (1.0 - track_share) * 0.55 {
        Job::Delivery
    } else {
        Job::Park
    }
}

// ---------------------------------------------------------------- 트랙 속도

/// 처음 속도(m/s) — 성격 속도·장비·기운으로 정해진다. 한 바퀴(약 138 m)에 25~38초.
pub fn race_speed(design_speed: f32, gear: u8, energy: f32) -> f32 {
    let base = 3.6 + design_speed.clamp(0.0, 1.0) * 1.8;
    let gear_bonus = 1.0 + GEAR_SPEED[gear.min(3) as usize];
    let energy_bonus = (energy.clamp(0.0, 1.0) - 0.4).max(0.0) * 0.6;
    base * gear_bonus + energy_bonus
}

/// 주자 성향을 정한다. `r1..r3` 은 0..1 난수.
pub fn make_runner(design_speed: f32, gear: u8, energy: f32, key: &str, r1: f32, r2: f32, r3: f32) -> Runner {
    Runner {
        base: race_speed(design_speed, gear, energy),
        stamina: (0.55 + energy.clamp(0.0, 1.0) * 0.25 + r1 * 0.2).min(1.0),
        kick: (kick_urge(key) * 0.22 + r2 * 0.1).min(0.3),
        kick_at: 0.68 + r3 * 0.22,
        phase: r1 * std::f32::consts::TAU,
    }
}

/// 이 주자가 이길 것 같은 정도(관전 로봇의 응원 판단용).
pub fn form_score(speed: f32, win_rate: f32, noise: f32) -> f32 {
    speed * 0.7 + win_rate * 0.9 + noise
}

// ---------------------------------------------------------------- 거래 장부

/// 장부 한 줄의 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DealKind {
    /// 상가 구매 (who → 상인)
    Buy,
    /// 트랙 내기 상금/판돈
    Race,
    /// 응원 배당
    Cheer,
    /// 알바 품삯 (고용주 → who)
    Job,
    /// 마을 지원금
    Support,
}

impl DealKind {
    pub fn key(self) -> &'static str {
        match self {
            DealKind::Buy => "buy",
            DealKind::Race => "race",
            DealKind::Cheer => "cheer",
            DealKind::Job => "job",
            DealKind::Support => "support",
        }
    }

    pub fn from_u8(k: u8) -> DealKind {
        match k {
            0 => DealKind::Buy,
            1 => DealKind::Race,
            2 => DealKind::Cheer,
            3 => DealKind::Job,
            _ => DealKind::Support,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            DealKind::Buy => 0,
            DealKind::Race => 1,
            DealKind::Cheer => 2,
            DealKind::Job => 3,
            DealKind::Support => 4,
        }
    }
}

/// 거래 장부 한 줄 — `who` 의 돈이 `amount` 만큼 바뀌었다(+ 받음, - 냄).
#[derive(Clone, Debug, PartialEq)]
pub struct Deal {
    pub seq: u64,
    pub clock: f32,
    pub kind: DealKind,
    pub who: usize,
    /// 거래 상대(상인·심판·주자). 없으면 who 와 같다.
    pub other: usize,
    /// 상가 구매면 가게 id
    pub shop: Option<u8>,
    /// 산 물건·알바 이름 등
    pub item: String,
    pub amount: i64,
    /// 거래 뒤 who 의 잔고
    pub balance: i64,
}

/// 장부를 몇 줄까지 들고 있을지(저장도 이만큼).
pub const LEDGER_KEEP: usize = 80;

/// 가게별 장사 기록.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShopBook {
    pub revenue: i64,
    pub sales: u32,
}

/// 만 원 단위 짧은 표기 — "1,024만" / "82만" / "9,800원".
pub fn short_money(money: i64) -> String {
    let neg = money < 0;
    let m = money.abs();
    let body = if m >= 10_000 {
        let man = (m as f64 / 10_000.0).round() as i64;
        format!("{}만", grouped(man))
    } else {
        format!("{}원", grouped(m))
    };
    if neg {
        format!("-{body}")
    } else {
        body
    }
}

/// 천 단위 쉼표 — std 만으로(포맷 문자열은 `,` 그룹핑을 지원하지 않는다).
fn grouped(n: i64) -> String {
    let digits = n.abs().to_string();
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c as char);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_million_stake_and_cheer_are_small_share() {
        assert_eq!(stake_for(START_MONEY), 500_000);
        assert_eq!(stake_for(1_000_000), 200_000); // 하한
        assert_eq!(stake_for(200_000_000), STAKE_MAX);
        assert_eq!(cheer_for(START_MONEY), 100_000); // 상한
        assert_eq!(cheer_for(600_000), CHEER_MIN);
    }

    #[test]
    fn settlement_pays_prize_and_referee_fee_without_losing_money() {
        let s = settle(500_000, 0, &[]);
        assert_eq!(s.pot, 1_000_000);
        assert_eq!(s.fee, 40_000);
        assert_eq!(s.prize, 960_000);
        assert!(s.payouts.is_empty());
        // 이긴 쪽 순이익 = 상금 - 판돈 = 460,000, 심판 수수료 40,000 → 합이 판돈과 같다.
        assert_eq!(s.prize - s.stake + s.fee, s.stake);
    }

    #[test]
    fn cheering_on_the_winner_divides_the_loser_pool() {
        let bets = [
            Cheer { who: 3, on: 0, amount: 100_000 },
            Cheer { who: 4, on: 0, amount: 50_000 },
            Cheer { who: 5, on: 1, amount: 100_000 },
        ];
        let s = settle(500_000, 0, &bets);
        // 진 쪽 응원금 10만의 5% = 5,000 + 나눗셈 끝전 1원
        assert_eq!(s.cheer_fee, 5_001);
        let paid = |who: usize| s.payouts.iter().find(|(w, _)| *w == who).map(|(_, v)| *v);
        assert_eq!(paid(3), Some(163_333));
        assert_eq!(paid(4), Some(81_666));
        assert_eq!(paid(5), None, "진 쪽에 건 사람은 잃는다");
    }

    #[test]
    fn cheering_money_stays_inside_the_village_to_the_won() {
        let bets = [
            Cheer { who: 1, on: 0, amount: 100_000 },
            Cheer { who: 2, on: 1, amount: 70_000 },
            Cheer { who: 3, on: 1, amount: 30_000 },
        ];
        let s = settle(300_000, 1, &bets);
        let refunded: i64 = s.payouts.iter().map(|(_, v)| *v).sum();
        let paid_in: i64 = bets.iter().map(|b| b.amount).sum();
        // 돌려준 돈 + 심판이 가져간 수수료 = 들어온 응원금 (끝전까지 정확히)
        assert_eq!(refunded + s.cheer_fee, paid_in, "{s:?}");
    }

    #[test]
    fn nobody_on_the_winner_makes_a_full_refund() {
        let bets = [Cheer { who: 2, on: 1, amount: 60_000 }];
        let s = settle(200_000, 0, &bets);
        assert_eq!(s.cheer_fee, 0);
        assert_eq!(s.payouts, vec![(2, 60_000)]);
    }

    #[test]
    fn rival_strength_and_thin_wallet_make_a_robot_refuse() {
        let bold = accept_score(0.5, 0.5, 0.9, START_MONEY, 500_000, 0.6, "lively");
        let scared = accept_score(0.2, 0.95, 0.9, START_MONEY, 500_000, 0.6, "lively");
        let broke = accept_score(0.5, 0.5, 0.9, 600_000, 500_000, 0.6, "lively");
        let sleepy = accept_score(0.5, 0.5, 0.2, START_MONEY, 500_000, 0.0, "sleepy");
        assert!(bold > 0.6, "{bold}");
        assert!(scared < 0.3, "{scared}");
        assert!(broke < 0.65 && broke < bold, "{broke} {bold}");
        assert!(sleepy < 0.35, "{sleepy}");
    }

    #[test]
    fn shopping_raises_gear_house_and_furniture_in_turn_without_going_broke() {
        let mut w = Wallet::new(30_000_000);
        let mut bought = Vec::new();
        for _ in 0..20 {
            let Some(p) = plan_purchase(&w, RESERVE) else { break };
            assert!(w.money - p.price() >= RESERVE, "생활비를 남겨야 한다");
            w.money -= p.price();
            p.apply(&mut w);
            bought.push(p.name());
        }
        // 장비·집·가구가 골고루 오른다 — 한쪽만 먼저 다 사지 않는다.
        assert_eq!(&bought[..3], &["운동화", "2층집", "침대"], "{bought:?}");
        assert_eq!(w.gear, 3);
        assert_eq!(w.house, 4);
        assert_eq!(w.furniture_count(), 6, "저택에는 가구 6개가 다 들어간다");
        assert!(w.money > 0);
        assert_eq!(plan_purchase(&w, RESERVE), None, "다 사면 더 안 산다");
    }

    #[test]
    fn a_small_house_has_room_for_only_a_little_furniture() {
        let mut w = Wallet::new(START_MONEY);
        w.furniture = 0b11; // 침대·화분
        assert_eq!(w.room_left(), 0, "오두막은 가구 두 개");
        assert_eq!(w.next_furniture(), None);
        w.house = 2;
        assert_eq!(w.next_furniture(), Some(2), "2층집이면 책장을 들인다");
        assert!(w.worth() > START_MONEY);
    }

    #[test]
    fn a_poor_wallet_cannot_buy_anything() {
        let w = Wallet::new(POOR_LINE - 1);
        assert_eq!(plan_purchase(&w, RESERVE), None);
        assert!(needs_job(w.money));
        assert!(!needs_job(START_MONEY));
    }

    #[test]
    fn snacks_and_drinks_are_cheap_and_restore_energy() {
        let w = Wallet::new(START_MONEY);
        assert_eq!(plan_snack(&w, 0.95), None, "배부르면 안 산다");
        let big = plan_snack(&w, 0.2).unwrap();
        let small = plan_snack(&w, 0.65).unwrap();
        assert!(big.energy() > small.energy());
        assert_eq!(big.shop(), 3);
        let d = plan_drink(&w, 7).unwrap();
        assert_eq!(d.shop(), 4);
        assert!(d.price() < 10_000);
    }

    #[test]
    fn wages_come_from_the_employer_and_support_only_when_both_are_broke() {
        assert_eq!(wage_payer(Job::Track, 3_000_000, 3_000_000), Payer::Referee);
        assert_eq!(wage_payer(Job::Delivery, 3_000_000, 3_000_000), Payer::Merchant);
        // 고용주가 바닥이면 다른 고용주가 낸다.
        assert_eq!(wage_payer(Job::Track, 100_000, 3_000_000), Payer::Merchant);
        assert_eq!(wage_payer(Job::Park, 3_000_000, 100_000), Payer::Referee);
        assert_eq!(wage_payer(Job::Park, 100_000, 100_000), Payer::Support);
        // 돈 많은 고용주의 일이 더 자주 난다.
        let rich_ref = (0..100).filter(|k| pick_job(*k as f32 / 100.0, 9_000_000, 1_000_000) == Job::Track).count();
        let poor_ref = (0..100).filter(|k| pick_job(*k as f32 / 100.0, 1_000_000, 9_000_000) == Job::Track).count();
        assert!(rich_ref > poor_ref, "{rich_ref} {poor_ref}");
    }

    #[test]
    fn a_lap_takes_fifteen_to_thirty_seconds() {
        for (spd, gear, energy) in [(0.2, 0, 0.3), (0.85, 3, 1.0), (0.5, 1, 0.7)] {
            let v = race_speed(spd, gear, energy);
            let lap = LAP_LENGTH / v;
            assert!((13.0..30.0).contains(&lap), "{spd} {gear}: {lap}s");
        }
        assert!(race_speed(0.5, 3, 0.8) > race_speed(0.5, 0, 0.8));
    }

    #[test]
    fn stamina_and_kick_make_comebacks_possible() {
        // 빨리 출발하지만 지구력이 약한 주자 vs 느리지만 스퍼트가 센 주자
        let hare = Runner { base: 4.9, stamina: 0.55, kick: 0.0, kick_at: 0.95, phase: 0.0 };
        let tortoise = Runner { base: 4.55, stamina: 1.0, kick: 0.25, kick_at: 0.72, phase: 1.0 };
        let mut r = Race::new(1, 0, 1, 200_000, 0);
        r.runners = [hare, tortoise];
        let mut winner = None;
        let mut steps = 0;
        while winner.is_none() && steps < 10_000 {
            winner = r.run(0.05);
            steps += 1;
        }
        assert_eq!(winner, Some(1), "뒤에서 따라잡아 이긴다");
        assert!(r.lead_changes >= 1, "역전이 기록된다");
        assert!(r.kicked[1]);
        // 같은 처음 속도가 늘 같은 결과를 내지 않는다(물결·체력·스퍼트).
        assert!(hare.pace(0.9, 3.0) < hare.pace(0.1, 3.0));
        assert!(tortoise.pace(0.9, 3.0) > tortoise.pace(0.5, 3.0));
    }

    #[test]
    fn tired_robots_pick_a_way_to_recover_by_personality() {
        let w = Wallet::new(START_MONEY);
        let mid = [0.5; 3];
        assert_eq!(plan_recovery(&w, "hungry", 10.0, 10.0, mid), Recover::Food);
        assert_eq!(plan_recovery(&w, "sleepy", 10.0, 10.0, mid), Recover::Home);
        assert_eq!(plan_recovery(&w, "lively", 10.0, 10.0, mid), Recover::Charge);
        // 돈이 없으면 집으로
        let broke = Wallet::new(10_000);
        assert_eq!(plan_recovery(&broke, "lively", 10.0, 10.0, mid), Recover::Home);
        // 집이 아주 가깝고 상가가 멀면 집
        assert_eq!(plan_recovery(&w, "lively", 1.0, 40.0, mid), Recover::Home);
        assert_eq!(Purchase::Charge.shop(), 5);
        assert_eq!(Purchase::Charge.price(), CHARGE_PRICE);
    }

    #[test]
    fn purchases_name_their_shop() {
        assert_eq!(Purchase::Gear(1).shop(), 0);
        assert_eq!(Purchase::House(2).shop(), 1);
        assert_eq!(Purchase::Furniture(0).shop(), 2);
        assert_eq!(Purchase::Furniture(4).name(), "TV");
        assert_eq!(Purchase::House(2).price(), 1_000_000);
        let mut w = Wallet::new(START_MONEY);
        Purchase::Furniture(5).apply(&mut w);
        assert!(w.has(5));
    }

    #[test]
    fn money_reads_in_korean_units() {
        assert_eq!(short_money(10_000_000), "1,000만");
        assert_eq!(short_money(8_234_000), "823만");
        assert_eq!(short_money(9_800), "9,800원");
        assert_eq!(short_money(-180_000), "-18만");
    }
}
