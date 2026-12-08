//! 마을 경제 `v1.5.0` — 지갑(보유 금액·예금·대출·집 10단계·장비·가구·전적), 1:1 트랙 내기와
//! 응원 배당 정산, 상가 6곳의 구매 판단, 협동조합 공장의 순환 정산·배당, 마을 은행의 예금·대출,
//! 알바, 거래 장부.
//!
//! 이 모듈은 **순수 계산만** 한다(좌표 이동·생활 틱은 `world.rs`, 좌표는 `layout.rs`).
//! 그래야 돈이 새거나 사라지지 않는지를 단위 테스트로 바로 확인할 수 있다.
//!
//! * 12마리 생활 로봇은 각자 `1,000만 원`으로 시작한다. 심판·상인·은행장도 따로 잔고를 갖는다.
//! * 내기 판돈은 두 로봇이 각자 걸고, 이긴 쪽이 판돈에서 심판 수수료와 **완주 수당 둘**을 뺀 상금을 받는다.
//! * 관전 로봇의 응원 투자는 **파리뮤추얼** — 이긴 쪽에 건 사람들이 진 쪽 응원금을 나눠 갖는다.
//! * 상가 6곳: 장비점·건축사무소·가구점·마트·카페·충전소. 물건값의 **82%는 협동조합 공장 금고**로,
//!   **18%만 상인(장돌) 수수료**로 간다. 금고가 차면 **열다섯 마리 모두**에게 똑같이 **배당**한다.
//! * **환류**: 상인·심판·은행에 일정액 넘게 쌓인 돈은 협동조합 금고로 되돌아가 배당·복지의 재원이 된다
//!   (한 곳에 돈이 갇히지 않는다).
//! * **마을 은행**: 예금에 이자를 주고, 집·장비를 살 때 모자란 돈을 대출해 준다(상환은 이자 포함).
//! * **닫힌 경제**: 알바비는 허공에서 생기지 않고 **협동조합 금고**(모자라면 상인·심판·은행)가
//!   자기 금고에서 준다. 모두 바닥일 때만 마을 지원금이 나온다(장부에 따로 남는다).
//! * **품삯 인상·이자 인하**: 하루 품삯 48만(자발적 알바 64만), 대출 이자 2%·예금 이자 0.12%.
//!   예금은 1인 300만까지 — 마을 돈이 금고 속에 갇히지 않는다.
//! * **경주 완주 수당**: 져도 완주하면 수당이 나오고, 판돈은 잔고의 2.5%(최대 50만)로 묶어
//!   한 판에 빈곤선 아래로 떨어지지 않는다.
//! * 경주 속도는 출발 순간 고정되지 않는다 — **체력**이 떨어지고 **막판 스퍼트**가 터져 역전이 난다.

pub use crate::layout::{start_point, track_point, track_yaw, LAP_LENGTH};

/// 마을 로봇 한 마리의 시작 자본 — 1,000만 원.
pub const START_MONEY: i64 = 10_000_000;
/// 심판 로봇의 시작 잔고(수수료로 불어나고 트랙 정비 알바비로 풀린다).
pub const REFEREE_START: i64 = 2_500_000;
/// 상인 로봇의 시작 잔고(수수료가 쌓이고 배달·정리 알바비로 풀린다).
pub const MERCHANT_START: i64 = 4_000_000;
/// 은행장 금고의 시작 자본 — 예금 이자를 여기서 낸다.
pub const BANK_START: i64 = 6_000_000;
/// 이 아래로 떨어지면 알바를 뛰는 선.
pub const POOR_LINE: i64 = 500_000;
/// 상점에서 사고도 남겨 두는 생활비.
pub const RESERVE: i64 = 400_000;
/// 알바 한 번의 품삯 — 집(40만~2,200만)·장비(50만~420만)값에 맞춘 하루 품삯.
pub const JOB_PAY: i64 = 480_000;
/// 공장·상점 자발적 알바는 조금 더 준다(더 벌고 싶은 로봇이 스스로 나선다).
pub const SIDE_JOB_PAY: i64 = 640_000;
/// 판돈 하한·상한 — 잔고의 2.5%를 걸되 이 범위로 자른다(한 판에 몰락하지 않게).
pub const STAKE_MIN: i64 = 100_000;
pub const STAKE_MAX: i64 = 500_000;
/// 응원 투자 하한·상한 — 잔고의 2.5%.
pub const CHEER_MIN: i64 = 50_000;
pub const CHEER_MAX: i64 = 100_000;
/// 경주 완주 수당 — 판돈(팟)의 이만큼을 두 주자가 나눠 갖는다(이겨도 져도).
pub const RACE_FINISH_BPS: i64 = 1_200;
/// 심판 수수료 4% (판돈), 응원 배당 수수료 5% (진 쪽 응원금).
pub const FEE_BPS: i64 = 400;
pub const CHEER_FEE_BPS: i64 = 500;
/// 상가 판매 대금 중 상인(장돌)이 갖는 수수료 몫 — 18%. 나머지 82%는 협동조합 공장 금고로.
pub const FACTORY_FEE_BPS: i64 = 1_800;
/// 공장 금고가 이만큼 쌓이면 마을 로봇들에게 배당한다.
pub const FACTORY_VAULT_GOAL: i64 = 1_500_000;
/// 배당은 금고의 이만큼(80%)만 풀고 나머지는 품삯·복지 쿠션으로 남긴다(만분율).
pub const DIVIDEND_SHARE_BPS: i64 = 8_000;
/// 한 곳에 갇히지 않도록 상인·심판·은행이 들고 있을 수 있는 최대 잔고 — 넘는 돈은 금고로 환류.
pub const MERCHANT_FLOAT: i64 = 5_000_000;
pub const REFEREE_FLOAT: i64 = 3_000_000;
pub const BANK_FLOAT: i64 = 8_000_000;
/// 복지 — 현금이 이 아래로 떨어진 마을 로봇은 금고에서 이만큼까지 채워 준다.
pub const WELFARE_FLOOR: i64 = 1_500_000;
/// 은행 — 예금 이자율(지급 주기마다 0.12%) · 대출 이자율(상환 시 0.2%).
pub const DEPOSIT_RATE_BPS: i64 = 120;
pub const LOAN_RATE_BPS: i64 = 200;
/// 예금·대출의 최소 단위.
pub const DEPOSIT_MIN: i64 = 300_000;
pub const LOAN_MIN: i64 = 600_000;
pub const LOAN_MAX: i64 = 5_000_000;
/// 한 로봇이 은행에 맡길 수 있는 최대액 — 마을 돈이 예금 속에 갇히지 않게.
pub const DEPOSIT_MAX: i64 = 3_000_000;

/// 집 단계 이름 — 1단계 텐트에서 10단계 스마트 타워까지.
pub const HOUSE_NAMES: [&str; 10] = [
    "텐트",
    "오두막",
    "원룸",
    "단층집",
    "2층집",
    "테라스집",
    "정원집",
    "복층빌라",
    "저택",
    "스마트 타워",
];
/// 집을 다음 단계로 올리는 값 — `HOUSE_COST[i]` 는 i단계 집을 가진 로봇이 다음 단계로 가는 값.
pub const HOUSE_COST: [i64; 10] = [
    0,
    400_000,
    900_000,
    1_600_000,
    2_600_000,
    4_000_000,
    6_000_000,
    9_000_000,
    14_000_000,
    22_000_000,
];
/// 집 단계별로 들여놓을 수 있는 가구 수.
pub const HOUSE_ROOM: [u32; 10] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 12];
/// 트랙 장비 이름 — 없음 → 운동화 → 터보칩 → 부스터 → 워프코어.
pub const GEAR_NAMES: [&str; 5] = ["없음", "운동화", "터보칩", "부스터", "워프코어"];
/// 장비 값.
pub const GEAR_COST: [i64; 5] = [0, 500_000, 1_200_000, 2_400_000, 4_200_000];
/// 장비가 올려 주는 트랙 속도(배율 보너스).
pub const GEAR_SPEED: [f32; 5] = [0.0, 0.06, 0.13, 0.21, 0.30];

/// 가구 — (이름, 키, 값). 집 안 활동이 이것으로 정해진다. (앞의 6개는 예전 저장과 같은 순서)
pub const FURNITURE: [(&str, &str, i64); 12] = [
    ("침대", "bed", 300_000),
    ("화분", "plants", 200_000),
    ("책장", "books", 250_000),
    ("주방", "kitchen", 400_000),
    ("TV", "tv", 600_000),
    ("피아노", "piano", 1_200_000),
    ("소파", "sofa", 550_000),
    ("스탠드", "lamp", 180_000),
    ("어항", "aquarium", 700_000),
    ("망원경", "telescope", 900_000),
    ("게임기", "console", 800_000),
    ("미술 도구", "art", 350_000),
];

/// 마트 먹을거리 — (이름, 값, 채워 주는 기운).
pub const FOODS: [(&str, i64, f32); 6] = [
    ("김밥", 8_000, 0.18),
    ("도시락", 12_000, 0.24),
    ("과일 바구니", 15_000, 0.30),
    ("샌드위치", 10_000, 0.21),
    ("떡볶이", 9_000, 0.19),
    ("삼겹살 세트", 22_000, 0.40),
];
/// 카페 메뉴 — (이름, 값).
pub const DRINKS: [(&str, i64); 6] = [
    ("아이스티", 5_000),
    ("초코라떼", 7_000),
    ("딸기 케이크", 9_000),
    ("레몬에이드", 5_500),
    ("크루아상", 6_500),
    ("티라미수", 8_500),
];
/// 취미용품 — 마트(3)에서 판다. (이름, 값, 채워 주는 기운, 기분 좋아지는 정도)
pub const HOBBIES: [(&str, i64, f32, f32); 6] = [
    ("연 만들기", 18_000, 0.05, 0.16),
    ("보드게임", 35_000, 0.04, 0.20),
    ("카메라 필름", 28_000, 0.03, 0.18),
    ("기타 줄", 22_000, 0.03, 0.17),
    ("퍼즐", 16_000, 0.02, 0.12),
    ("화방 물감", 26_000, 0.03, 0.19),
];
/// 충전소 배터리 충전 한 번 값(가득 찰 때까지).
pub const CHARGE_PRICE: i64 = 6_000;

// ---------------------------------------------------------------- 지갑

/// 로봇 한 마리의 살림 — 보유 금액·예금·대출·집 단계·장비·가구·전적.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wallet {
    pub money: i64,
    /// 1 = 텐트 … 10 = 스마트 타워
    pub house: u8,
    /// 0 = 없음, 1 = 운동화, 2 = 터보칩, 3 = 부스터, 4 = 워프코어
    pub gear: u8,
    /// 가진 가구(비트 i = FURNITURE[i])
    pub furniture: u16,
    pub wins: u16,
    pub races: u16,
    pub jobs: u16,
    /// 은행에 맡긴 예금(현금과 따로 센다)
    pub deposit: i64,
    /// 은행에서 빌린 대출 잔액(상환 전)
    pub loan: i64,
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
            deposit: 0,
            loan: 0,
        }
    }

    pub fn house_name(&self) -> &'static str {
        HOUSE_NAMES[(self.house.clamp(1, 10) - 1) as usize]
    }

    pub fn gear_name(&self) -> &'static str {
        GEAR_NAMES[self.gear.min(4) as usize]
    }

    pub fn has(&self, item: usize) -> bool {
        item < FURNITURE.len() && self.furniture & (1 << item) != 0
    }

    pub fn furniture_count(&self) -> u32 {
        (self.furniture & 0x0fff).count_ones()
    }

    /// 지금 집에 더 들일 수 있는 가구 수.
    pub fn room_left(&self) -> u32 {
        HOUSE_ROOM[(self.house.clamp(1, 10) - 1) as usize].saturating_sub(self.furniture_count())
    }

    /// 다음 집 단계의 값(스마트 타워면 None).
    pub fn next_house_cost(&self) -> Option<i64> {
        if self.house >= 10 {
            None
        } else {
            Some(HOUSE_COST[self.house.clamp(1, 9) as usize])
        }
    }

    /// 다음 장비의 값(워프코어면 None).
    pub fn next_gear_cost(&self) -> Option<i64> {
        if self.gear >= 4 {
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
        GEAR_SPEED[self.gear.min(4) as usize]
    }

    /// 현금 + 예금 − 대출. (집·장비·가구 값은 빼고)
    pub fn liquid(&self) -> i64 {
        self.money + self.deposit - self.loan
    }

    /// 집·장비·가구 값까지 더한 자산 — 순위표에 쓴다.
    pub fn worth(&self) -> i64 {
        let mut v = self.liquid();
        for t in 1..self.house.clamp(1, 10) as usize {
            v += HOUSE_COST[t];
        }
        for g in 1..=self.gear.min(4) as usize {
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

/// 이 로봇이 걸 판돈 — 잔고의 2.5%, 10만~50만 원.
///
/// 지고 나도 `POOR_LINE + RESERVE`(90만)는 남도록 잔고의 절반을 넘기지 않는다.
/// 그만큼도 걸 수 없으면 0 — 경주를 하지 않는다.
pub fn stake_for(money: i64) -> i64 {
    let spare = money - (POOR_LINE + RESERVE);
    if spare <= 0 {
        return 0;
    }
    (money / 40).clamp(STAKE_MIN, STAKE_MAX).min(spare / 2)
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
    /// 주자 한 명이 받는 완주 수당(이겨도 져도) — 판돈에서 뺀다.
    pub finish: i64,
    /// 심판이 가져가는 응원 배당 수수료
    pub cheer_fee: i64,
    /// 응원한 로봇별 돌려받는 금액
    pub payouts: Vec<(usize, i64)>,
    /// 진 주자가 잃는 돈(= 판돈)
    pub stake: i64,
}

/// 심판 정산 — 판돈에서 수수료와 완주 수당을 빼고, 응원 배당은 파리뮤추얼로 나눈다.
///
/// * 아무도 이긴 쪽에 걸지 않았으면 응원금은 그대로 돌려준다(수수료 없음).
/// * 진 쪽 응원금이 없으면(모두 같은 편) 응원금도 그대로 돌려준다.
/// * 나눗셈 끝전(몇 원)은 심판 수수료에 얹어 돈이 한 푼도 사라지지 않게 한다.
pub fn settle(stake: i64, winner: u8, bets: &[Cheer]) -> Settlement {
    let stake = stake.max(0);
    let pot = stake.saturating_mul(2);
    let fee = pot * FEE_BPS / 10_000;
    // 완주 수당은 판돈 안에서 — 마을 금고를 축내지 않는다.
    let finish = (pot * RACE_FINISH_BPS / 10_000).min((pot - fee) / 2).max(0);
    let prize = pot - fee - finish * 2;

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
        finish,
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

/// 성격별 카페 사랑 — v1.4.2 에서는 카페 쏠림을 줄이려고 조금 낮췄다.
pub fn cafe_urge(key: &str) -> f32 {
    match key {
        "affectionate" => 1.1,
        "caring" => 0.95,
        "easygoing" => 0.9,
        "curious" => 0.8,
        "hungry" => 0.75,
        "lively" => 0.65,
        "sleepy" => 0.65,
        "timid" => 0.5,
        "mischief" => 0.55,
        _ => 0.45, // strict
    }
}

/// 성격별 마트·집 꾸미기 사랑 — 카페 대신 마트·가구점으로 발길을 돌린다.
pub fn home_urge(key: &str) -> f32 {
    match key {
        "caring" => 1.5,
        "easygoing" => 1.4,
        "sleepy" => 1.3,
        "timid" => 1.2,
        "strict" => 1.2,
        "affectionate" => 1.1,
        "curious" => 1.05,
        "hungry" => 1.0,
        "lively" => 0.95,
        _ => 0.9, // mischief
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
    /// 마트에서 사는 취미용품
    Hobby(u8),
    /// 충전소에서 배터리를 가득 채운다
    Charge,
}

impl Purchase {
    pub fn name(self) -> &'static str {
        match self {
            Purchase::Gear(g) => GEAR_NAMES[g.min(4) as usize],
            Purchase::House(h) => HOUSE_NAMES[(h.clamp(1, 10) - 1) as usize],
            Purchase::Furniture(f) => FURNITURE[(f as usize).min(FURNITURE.len() - 1)].0,
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].0,
            Purchase::Drink(d) => DRINKS[(d as usize).min(DRINKS.len() - 1)].0,
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].0,
            Purchase::Charge => "배터리 충전",
        }
    }

    pub fn price(self) -> i64 {
        match self {
            Purchase::Gear(g) => GEAR_COST[g.min(4) as usize],
            Purchase::House(h) => HOUSE_COST[(h.clamp(1, 10) - 1) as usize],
            Purchase::Furniture(f) => FURNITURE[(f as usize).min(FURNITURE.len() - 1)].2,
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].1,
            Purchase::Drink(d) => DRINKS[(d as usize).min(DRINKS.len() - 1)].1,
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].1,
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
            Purchase::Hobby(_) => 3,
            Purchase::Drink(_) => 4,
            Purchase::Charge => 5,
        }
    }

    /// 지갑에 반영한다(돈은 부르는 쪽이 옮긴다).
    pub fn apply(self, w: &mut Wallet) {
        match self {
            Purchase::Gear(g) => w.gear = g.min(4),
            Purchase::House(h) => w.house = h.clamp(1, 10),
            Purchase::Furniture(f) => w.furniture |= 1 << (f as usize).min(FURNITURE.len() - 1),
            Purchase::Food(_) | Purchase::Drink(_) | Purchase::Hobby(_) | Purchase::Charge => {}
        }
    }

    /// 사면 기운이 얼마나 차는가.
    pub fn energy(self) -> f32 {
        match self {
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].2,
            Purchase::Drink(_) => 0.08,
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].2,
            _ => 0.0,
        }
    }

    /// 사면 기분이 얼마나 좋아지는가(0..1) — 대부분은 0.
    pub fn joy(self) -> f32 {
        match self {
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].3,
            Purchase::Furniture(_) => 0.12,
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
        .map(|_| (w.gear as f32 * 0.9, Purchase::Gear(w.gear + 1)));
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
    let pick = if energy < 0.3 {
        5
    } else if energy < 0.45 {
        2
    } else if energy < 0.55 {
        1
    } else if energy < 0.65 {
        3
    } else {
        0
    };
    let p = Purchase::Food(pick);
    (w.money - p.price() >= RESERVE / 4).then_some(p)
}

/// 카페 한 잔 — 메뉴는 로봇마다 다르게(id 로 고른다).
pub fn plan_drink(w: &Wallet, id: usize) -> Option<Purchase> {
    let p = Purchase::Drink((id % DRINKS.len()) as u8);
    (w.money - p.price() >= RESERVE / 4).then_some(p)
}

/// 마트에서 살 취미용품 — 기분이 처져 있을 때 하나 산다.
pub fn plan_hobby(w: &Wallet, id: usize) -> Option<Purchase> {
    let p = Purchase::Hobby((id % HOBBIES.len()) as u8);
    (w.money - p.price() >= RESERVE / 3).then_some(p)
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
    /// 협동조합 공장 생산 라인 — 공장 금고가 준다
    Factory,
    /// 상점 계산대 돕기 — 상인이 준다(자발적 알바)
    ShopHelp,
}

impl Job {
    pub fn from_u8(k: u8) -> Job {
        match k {
            0 => Job::Delivery,
            1 => Job::Park,
            2 => Job::Track,
            3 => Job::Factory,
            _ => Job::ShopHelp,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Job::Delivery => 0,
            Job::Park => 1,
            Job::Track => 2,
            Job::Factory => 3,
            Job::ShopHelp => 4,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Job::Delivery => "상가 배달 알바",
            Job::Park => "공원 정리 알바",
            Job::Track => "트랙 정비 알바",
            Job::Factory => "협동조합 공장 알바",
            Job::ShopHelp => "상점 계산대 알바",
        }
    }

    /// 품삯을 주는 쪽 — 마을의 일감은 모두 **협동조합 금고**(마을 공동 금전출납)가 고용한다.
    /// 금고가 비면 상인·심판·은행이 대신 주고, 그마저 없으면 마을 지원금.
    pub fn paid_by(self) -> Payer {
        Payer::Factory
    }

    /// 자발적으로 나서는 일(더 벌고 싶을 때)인가 — 품삯이 조금 더 크다.
    pub fn side(self) -> bool {
        matches!(self, Job::Factory | Job::ShopHelp)
    }

    pub fn pay(self) -> i64 {
        if self.side() {
            SIDE_JOB_PAY
        } else {
            JOB_PAY
        }
    }
}

/// 품삯 출처. 고용주에게 돈이 없으면 다른 고용주가, 모두 없으면 마을 지원금.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payer {
    Referee,
    Merchant,
    Factory,
    Bank,
    /// 마을 지원금 — 모두 바닥일 때만(새로 생기는 돈)
    Support,
}

/// 마을 금고 네 곳의 잔고 — 품삯을 낼 수 있는 곳을 고른다.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vaults {
    pub referee: i64,
    pub merchant: i64,
    pub factory: i64,
    pub bank: i64,
}

impl Vaults {
    pub fn get(&self, p: Payer) -> i64 {
        match p {
            Payer::Referee => self.referee,
            Payer::Merchant => self.merchant,
            Payer::Factory => self.factory,
            Payer::Bank => self.bank,
            Payer::Support => 0,
        }
    }
}

/// 누가 품삯을 낼지 정한다. 고용주는 품삯을 주고도 `RESERVE` 를 남겨야 한다.
pub fn wage_payer(job: Job, v: &Vaults) -> Payer {
    let pay = job.pay();
    let can = |p: Payer| v.get(p) - pay >= RESERVE;
    let first = job.paid_by();
    if can(first) {
        return first;
    }
    // 금고가 모자라면 상인 → 심판 → 은행이 대신 준다. 모두 바닥일 때만 마을 지원금.
    for p in [Payer::Merchant, Payer::Referee, Payer::Bank] {
        if p != first && can(p) {
            return p;
        }
    }
    Payer::Support
}

/// 어떤 알바를 할까 — 돈이 많은 고용주 쪽 일이 더 자주 난다.
pub fn pick_job(roll: f32, v: &Vaults) -> Job {
    let total = (v.referee + v.merchant + v.factory).max(1) as f32;
    let track_share = (v.referee as f32 / total).clamp(0.12, 0.55);
    let factory_share = (v.factory as f32 / total).clamp(0.12, 0.55);
    if roll < track_share {
        Job::Track
    } else if roll < track_share + factory_share {
        Job::Factory
    } else if roll < track_share + factory_share + (1.0 - track_share - factory_share) * 0.55 {
        Job::Delivery
    } else {
        Job::Park
    }
}

/// 더 벌고 싶은 로봇이 스스로 공장·상점 알바에 나설지 — 생활비가 빠듯하거나
/// 야망(활발·깐깐·먹보)이 큰 성격이 기운이 좋을 때.
pub fn wants_side_job(money: i64, energy: f32, key: &str, roll: f32, dt: f32) -> bool {
    if energy < 0.4 {
        return false;
    }
    let ambition = match key {
        "lively" => 0.95,
        "strict" => 0.9,
        "hungry" => 0.85,
        "mischief" => 0.7,
        "curious" => 0.6,
        "caring" => 0.5,
        "affectionate" => 0.45,
        "easygoing" => 0.35,
        "timid" => 0.3,
        _ => 0.25,
    };
    let thin = if money < START_MONEY / 2 { 1.0 } else { 0.0 };
    // 초당 확률 — 틱 간격(dt)이 달라도 하루에 나서는 횟수가 같다(앱은 0.5초, 시뮬은 1초 틱).
    roll < (0.012 * ambition + 0.02 * thin) * dt.min(6.0)
}

// ---------------------------------------------------------------- 협동조합 공장

/// 상가 판매 대금을 상인 수수료와 공장 금고 몫으로 나눈다(합이 정확히 price).
pub fn factory_split(price: i64) -> (i64, i64) {
    let price = price.max(0);
    let fee = price * FACTORY_FEE_BPS / 10_000;
    (fee, price - fee)
}

/// 공장 금고가 목표액을 넘었으면 로봇 수만큼 나눠 줄 몫을 돌려준다.
/// 금고의 `DIVIDEND_SHARE_BPS`(80%)만 풀어 품삯·복지 쿠션을 남기고,
/// 나눗셈 끝전은 금고에 남겨 한 푼도 새지 않는다.
pub fn dividend(vault: i64, receivers: usize) -> Option<(i64, i64)> {
    if receivers == 0 || vault < FACTORY_VAULT_GOAL {
        return None;
    }
    let pot = vault.max(0) * DIVIDEND_SHARE_BPS / 10_000;
    let per = pot / receivers as i64;
    if per <= 0 {
        return None;
    }
    Some((per, per * receivers as i64))
}

/// 한 곳에 갇힌 돈을 금고로 되돌린다 — `cap` 을 넘는 몫을 돌려준다(0이면 없음).
pub fn reflux(balance: i64, cap: i64) -> i64 {
    (balance - cap).max(0)
}

/// 복지 — 현금이 `WELFARE_FLOOR` 아래로 떨어진 로봇에게 채워 줄 금액.
pub fn welfare_gap(money: i64) -> i64 {
    (WELFARE_FLOOR - money).max(0)
}

// ---------------------------------------------------------------- 마을 은행

/// 예금 이자 — 은행 자본에서 낸다(없으면 0). `bps` 는 지급 주기 이자율.
pub fn deposit_interest(deposit: i64, bps: i64) -> i64 {
    (deposit.max(0) * bps / 10_000).max(0)
}

/// 대출 상환액 — 원금 + 이자(이자도 은행 자본으로 간다).
pub fn loan_due(loan: i64) -> i64 {
    let l = loan.max(0);
    l + l * LOAN_RATE_BPS / 10_000
}

/// 일부만 갚을 때의 상환액 — 갚는 원금에 붙는 이자까지.
pub fn loan_due_share(loan: i64, principal: i64) -> i64 {
    let p = principal.clamp(0, loan.max(0));
    p + p * LOAN_RATE_BPS / 10_000
}

/// 은행에 예금할 만한가 — 현금이 넉넉하고 예금이 현금의 절반보다 적을 때.
/// 생활비를 남기고도 크게 남는 돈의 35%만 맡긴다(장바구니 현금은 손에 쥐고 있게).
pub fn plan_deposit(w: &Wallet) -> Option<i64> {
    let spare = w.money - RESERVE * 8;
    let room = DEPOSIT_MAX - w.deposit;
    if spare < DEPOSIT_MIN * 2 || room < DEPOSIT_MIN || w.deposit * 2 >= w.money {
        return None;
    }
    Some((spare * 35 / 100).max(DEPOSIT_MIN).min(spare).min(room))
}

/// 다음에 사고 싶은 큰 살림의 값 — 돈이 모자라도 계획은 세운다(대출 판단용).
pub fn next_goal(w: &Wallet) -> Option<i64> {
    let gear = w.next_gear_cost().map(|p| (w.gear as f32 * 0.9, p));
    let house = w.next_house_cost().map(|p| ((w.house - 1) as f32, p));
    let furniture = w
        .next_furniture()
        .map(|i| (w.furniture_count() as f32 * 0.5, FURNITURE[i].2));
    [gear, house, furniture]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, p)| p)
}

/// 대출이 필요한가 — 사고 싶은 살림 값에 현금이 모자랄 때.
pub fn plan_loan(w: &Wallet, reserve: i64) -> Option<i64> {
    if w.loan > 0 || w.loan >= LOAN_MAX {
        return None;
    }
    let need = next_goal(w)?;
    let short = need + reserve - w.money;
    if short < LOAN_MIN {
        return None;
    }
    Some((short + LOAN_MIN / 2).min(LOAN_MAX))
}

/// 빚을 갚을 수 있는가 — 생활비를 남기고도 **원금과 이자를 한 번에** 갚을 수 있을 때만.
/// 잘게 여러 번 갚으면 이자가 자주 붙어 빚 굴레가 생기므로 한 번에 끝낸다.
pub fn plan_repay(w: &Wallet) -> Option<i64> {
    if w.loan <= 0 {
        return None;
    }
    let due = loan_due(w.loan);
    // 현금이 모자라도 예금을 깨서 갚을 수 있다(이자를 내고도 생활비는 남긴다).
    if w.money + w.deposit - due < RESERVE * 2 {
        return None;
    }
    Some(w.loan)
}

// ---------------------------------------------------------------- 트랙 속도

/// 처음 속도(m/s) — 성격 속도·장비·기운으로 정해진다. 한 바퀴(약 96 m)에 13~30초.
pub fn race_speed(design_speed: f32, gear: u8, energy: f32) -> f32 {
    // 성격 속도 차이는 절반으로 눌러 판을 뒤집을 여지를 남긴다(느린 로봇도 스퍼트로 이긴다).
    let d = 0.5 + (design_speed.clamp(0.0, 1.0) - 0.5) * 0.55;
    let base = 3.6 + d * 1.8;
    let gear_bonus = 1.0 + GEAR_SPEED[gear.min(4) as usize];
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
    /// 상가 판매 대금 중 공장 몫(공장 금고 → who 아님, 장부용)
    Factory,
    /// 협동조합 배당 (공장 금고 → who)
    Dividend,
    /// 은행 예금·출금 (who ↔ 은행)
    Deposit,
    /// 예금 이자 (은행 → who)
    Interest,
    /// 대출·상환 (은행 ↔ who)
    Loan,
    /// 마을 환류·복지 (상인·심판·은행 → 협동조합 금고, 금고 → who)
    Welfare,
}

impl DealKind {
    pub fn key(self) -> &'static str {
        match self {
            DealKind::Buy => "buy",
            DealKind::Race => "race",
            DealKind::Cheer => "cheer",
            DealKind::Job => "job",
            DealKind::Support => "support",
            DealKind::Factory => "factory",
            DealKind::Dividend => "dividend",
            DealKind::Deposit => "deposit",
            DealKind::Interest => "interest",
            DealKind::Loan => "loan",
            DealKind::Welfare => "welfare",
        }
    }

    pub fn from_u8(k: u8) -> DealKind {
        match k {
            0 => DealKind::Buy,
            1 => DealKind::Race,
            2 => DealKind::Cheer,
            3 => DealKind::Job,
            4 => DealKind::Support,
            5 => DealKind::Factory,
            6 => DealKind::Dividend,
            7 => DealKind::Deposit,
            8 => DealKind::Interest,
            9 => DealKind::Loan,
            _ => DealKind::Welfare,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            DealKind::Buy => 0,
            DealKind::Race => 1,
            DealKind::Cheer => 2,
            DealKind::Job => 3,
            DealKind::Support => 4,
            DealKind::Factory => 5,
            DealKind::Dividend => 6,
            DealKind::Deposit => 7,
            DealKind::Interest => 8,
            DealKind::Loan => 9,
            DealKind::Welfare => 10,
        }
    }

    /// 장부 카드에서 '큰 거래'로 묶어 보여 줄 종류인가.
    pub fn major(self) -> bool {
        !matches!(self, DealKind::Buy)
    }

    /// 마을 금고에 돈이 돌아오는 쪽인가(환류·복지 재원).
    pub fn into_fund(self) -> bool {
        matches!(self, DealKind::Welfare)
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
pub const LEDGER_KEEP: usize = 120;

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
        assert_eq!(stake_for(START_MONEY), 250_000);
        // 잃어도 빈곤선(50만)+생활비(40만)는 남는다 — 100만이면 5만까지만.
        assert_eq!(stake_for(1_000_000), 50_000);
        assert_eq!(stake_for(POOR_LINE + RESERVE), 0, "아슬아슬하면 안 건다");
        assert_eq!(stake_for(200_000_000), STAKE_MAX);
        assert_eq!(cheer_for(START_MONEY), 100_000); // 상한
        assert_eq!(cheer_for(600_000), CHEER_MIN);
    }

    #[test]
    fn a_lost_race_never_drops_a_robot_under_the_poor_line() {
        for money in [900_001, 1_000_000, 1_500_000, 3_000_000, 10_000_000, 400_000_000] {
            let stake = stake_for(money);
            assert!(stake <= STAKE_MAX, "{money}: {stake}");
            assert!(money - stake >= POOR_LINE + RESERVE / 2, "{money} - {stake}");
        }
        // 완주 수당을 받으면 한 판에 줄어드는 돈은 더 작다.
        for money in [900_001, 1_500_000, 3_000_000, 10_000_000] {
            let stake = stake_for(money);
            let finish = settle(stake, 0, &[]).finish;
            assert!(money - stake + finish >= POOR_LINE, "{money} - {stake} + {finish}");
        }
    }

    #[test]
    fn settlement_pays_prize_and_referee_fee_without_losing_money() {
        let s = settle(500_000, 0, &[]);
        assert_eq!(s.pot, 1_000_000);
        assert_eq!(s.fee, 40_000);
        // 완주 수당 12%씩 — 둘 몫을 빼고도 상금이 남는다.
        assert_eq!(s.finish, 120_000);
        assert_eq!(s.prize, 1_000_000 - 40_000 - 240_000);
        assert!(s.payouts.is_empty());
        // 판돈은 상금 + 완주 수당 둘 + 심판 수수료로 정확히 나뉜다(한 푼도 새지 않는다).
        assert_eq!(s.prize + s.finish * 2 + s.fee, s.pot);
        // 이긴 쪽 순이익 = 상금 + 완주 수당 - 판돈, 진 쪽 = 완주 수당 - 판돈.
        assert!(s.prize + s.finish - s.stake > 0);
        assert!(s.finish - s.stake < 0, "져도 잃는 돈은 판돈보다 작다");
        assert!(s.finish - s.stake >= -(s.stake * 8 / 10), "잃어도 판돈의 80%를 넘지 않는다");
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
    fn shopping_walks_a_house_all_the_way_to_ten_and_keeps_the_reserve() {
        let mut w = Wallet::new(120_000_000);
        let mut bought = Vec::new();
        for _ in 0..80 {
            let Some(p) = plan_purchase(&w, RESERVE) else { break };
            assert!(w.money - p.price() >= RESERVE, "생활비를 남겨야 한다");
            w.money -= p.price();
            p.apply(&mut w);
            bought.push(p.name());
        }
        // 장비·집·가구가 골고루 오른다 — 한쪽만 먼저 다 사지 않는다.
        assert_eq!(&bought[..3], &["운동화", "오두막", "침대"], "{bought:?}");
        assert_eq!(w.gear, 4, "워프코어까지");
        assert_eq!(w.house, 10, "스마트 타워까지");
        assert_eq!(w.furniture_count(), 12, "마지막 집에는 가구 12개가 다 들어간다");
        assert!(w.money >= RESERVE);
        assert_eq!(plan_purchase(&w, RESERVE), None, "다 사면 더 안 산다");
    }

    #[test]
    fn house_tiers_ten_have_rising_cost_and_room() {
        assert_eq!(HOUSE_NAMES.len(), 10);
        assert_eq!(HOUSE_NAMES[0], "텐트");
        assert_eq!(HOUSE_NAMES[9], "스마트 타워");
        for i in 1..10 {
            assert!(HOUSE_COST[i] > HOUSE_COST[i - 1], "{i}");
            assert!(HOUSE_ROOM[i] > HOUSE_ROOM[i - 1], "{i}");
        }
        let mut w = Wallet::new(START_MONEY);
        w.house = 10;
        assert_eq!(w.house_name(), "스마트 타워");
        assert_eq!(w.next_house_cost(), None);
        assert_eq!(HOUSE_ROOM[9], 12);
    }

    #[test]
    fn a_small_house_has_room_for_only_a_little_furniture() {
        let mut w = Wallet::new(START_MONEY);
        w.furniture = 0b11; // 침대·화분
        assert_eq!(w.room_left(), 0, "텐트는 가구 두 개");
        assert_eq!(w.next_furniture(), None);
        w.house = 2;
        assert_eq!(w.next_furniture(), Some(2), "오두막이면 책장을 들인다");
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
    fn snacks_drinks_and_hobbies_are_spread_across_the_mart() {
        let w = Wallet::new(START_MONEY);
        assert_eq!(plan_snack(&w, 0.95), None, "배부르면 안 산다");
        let big = plan_snack(&w, 0.2).unwrap();
        let small = plan_snack(&w, 0.65).unwrap();
        assert!(big.energy() > small.energy());
        assert_eq!(big.shop(), 3);
        assert_eq!(plan_snack(&w, 0.35).unwrap().name(), "과일 바구니");
        let d = plan_drink(&w, 7).unwrap();
        assert_eq!(d.shop(), 4);
        assert!(d.price() < 10_000);
        let h = plan_hobby(&w, 2).unwrap();
        assert_eq!(h.shop(), 3, "취미용품은 마트에서");
        assert!(h.joy() > 0.0);
        // 카페 쏠림 완화 — 마트·가구·집 쪽 성향이 카페보다 세다.
        for key in ["caring", "easygoing", "strict", "hungry"] {
            assert!(home_urge(key) >= cafe_urge(key), "{key}");
        }
        assert!(FOODS.len() >= 6 && DRINKS.len() >= 6 && HOBBIES.len() >= 6 && FURNITURE.len() >= 12);
    }

    #[test]
    fn a_job_now_pays_a_realistic_daily_wage() {
        // 집·장비·가구 값을 하루 일당 몇 번으로 살 수 있는지 — 짜지 않아야 한다.
        assert!(JOB_PAY >= HOUSE_COST[1], "오두막 한 채는 하루 품삯으로");
        assert!(SIDE_JOB_PAY >= GEAR_COST[1], "운동화는 공장 알바 한 번으로");
        assert!(JOB_PAY > RESERVE, "한 번 일하면 생활비를 남긴다");
        assert!(SIDE_JOB_PAY > JOB_PAY);
        // 예전 품삯(18만)으로는 최저 집(40만)도 하루에 못 샀다.
        assert!(JOB_PAY >= 180_000 * 2);
    }

    #[test]
    fn wages_come_from_the_employer_and_support_only_when_all_are_broke() {
        let rich = Vaults { referee: 3_000_000, merchant: 3_000_000, factory: 3_000_000, bank: 3_000_000 };
        // 마을 일감은 모두 협동조합 금고가 고용한다.
        for job in [Job::Track, Job::Delivery, Job::Park, Job::Factory, Job::ShopHelp] {
            assert_eq!(wage_payer(job, &rich), Payer::Factory, "{:?}", job);
        }
        // 금고가 바닥이면 상인·심판·은행이 대신 준다.
        let dry = Vaults { referee: 3_000_000, merchant: 3_000_000, factory: 0, bank: 0 };
        assert_eq!(wage_payer(Job::Track, &dry), Payer::Merchant);
        assert_eq!(wage_payer(Job::Park, &Vaults { referee: 3_000_000, merchant: 100_000, factory: 0, bank: 0 }), Payer::Referee);
        assert_eq!(wage_payer(Job::Park, &Vaults { referee: 0, merchant: 0, factory: 0, bank: 5_000_000 }), Payer::Bank);
        assert_eq!(wage_payer(Job::Park, &Vaults::default()), Payer::Support);
        // 돈 많은 고용주의 일이 더 자주 난다.
        let rich_ref = (0..100).filter(|k| pick_job(*k as f32 / 100.0, &rich) == Job::Track).count();
        let poor_ref = (0..100)
            .filter(|k| pick_job(*k as f32 / 100.0, &Vaults { referee: 1, merchant: 9_000_000, factory: 0, bank: 0 }) == Job::Track)
            .count();
        assert!(rich_ref > poor_ref, "{rich_ref} {poor_ref}");
        assert!(Job::Factory.pay() > Job::Delivery.pay(), "공장 알바는 품삯이 조금 더 크다");
    }

    #[test]
    fn ambitious_robots_take_side_jobs_when_they_want_more() {
        assert!(wants_side_job(3_000_000, 0.9, "lively", 0.001, 1.0));
        assert!(!wants_side_job(3_000_000, 0.2, "lively", 0.001, 1.0), "기운이 없으면 안 나선다");
        assert!(!wants_side_job(START_MONEY, 0.9, "sleepy", 0.5, 1.0));
        let thin = (0..1000).filter(|k| wants_side_job(200_000, 0.9, "caring", *k as f32 / 1000.0, 1.0)).count();
        let rich = (0..1000).filter(|k| wants_side_job(START_MONEY, 0.9, "caring", *k as f32 / 1000.0, 1.0)).count();
        // 틱 간격이 달라도 초당 확률은 같다 — 0.5초 틱 두 번 ≈ 1초 틱 한 번.
        let per_sec = (0..1000).filter(|k| wants_side_job(200_000, 0.9, "caring", *k as f32 / 1000.0, 1.0)).count();
        let twice = (0..1000)
            .filter(|k| {
                let r = *k as f32 / 1000.0;
                wants_side_job(200_000, 0.9, "caring", r, 0.5) || wants_side_job(200_000, 0.9, "caring", 1.0 - r, 0.5)
            })
            .count();
        assert!((per_sec as i32 - twice as i32).abs() <= 40, "{per_sec} {twice}");
        assert!(thin > rich, "{thin} {rich}");
    }

    #[test]
    fn a_lap_takes_fifteen_to_thirty_seconds() {
        for (spd, gear, energy) in [(0.2, 0, 0.3), (0.85, 4, 1.0), (0.5, 1, 0.7)] {
            let v = race_speed(spd, gear, energy);
            let lap = LAP_LENGTH / v;
            assert!((13.0..30.0).contains(&lap), "{spd} {gear}: {lap}s");
        }
        assert!(race_speed(0.5, 4, 0.8) > race_speed(0.5, 0, 0.8));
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
        assert_eq!(Purchase::House(2).price(), 400_000);
        assert_eq!(Purchase::House(10).price(), 22_000_000);
        assert_eq!(Purchase::Hobby(1).shop(), 3);
        let mut w = Wallet::new(START_MONEY);
        Purchase::Furniture(11).apply(&mut w);
        assert!(w.has(11), "12번째 가구도 들어간다");
        assert_eq!(w.furniture_count(), 1);
    }

    #[test]
    fn shop_money_is_split_between_the_merchant_and_the_coop_factory() {
        let (fee, pot) = factory_split(1_000_000);
        assert_eq!(fee + pot, 1_000_000, "한 푼도 새지 않는다");
        assert_eq!(fee, 180_000, "상인은 18%만");
        assert_eq!(pot, 820_000, "나머지 82%는 공장 금고로");
        let (f2, p2) = factory_split(8_000);
        assert_eq!(f2 + p2, 8_000);
        assert!(p2 > 0);
    }

    #[test]
    fn the_factory_pays_dividends_that_add_up_to_the_vault_share() {
        assert_eq!(dividend(100_000, 15), None, "금고가 모자라면 배당 없음");
        let (per, total) = dividend(1_500_000, 15).expect("배당");
        assert_eq!(per, 80_000, "금고의 80%만 15마리 몫으로");
        assert_eq!(total, 1_200_000);
        assert!(total < 1_500_000, "품삯·복지 쿠션은 금고에 남는다");
        // 끝전은 금고에 남는다.
        let (per, total) = dividend(1_500_001, 15).expect("배당");
        assert_eq!(per, 80_000);
        assert_eq!(total, 1_200_000);
        assert_eq!(dividend(2_000_000, 0), None);
    }

    #[test]
    fn money_heaped_in_one_place_flows_back_to_the_village_fund() {
        // 상인·심판·은행이 들고 있을 수 있는 몫을 넘으면 금고로 돌아간다.
        assert_eq!(reflux(4_000_000, MERCHANT_FLOAT), 0, "장사 밑천은 남긴다");
        assert_eq!(reflux(9_000_000, MERCHANT_FLOAT), 4_000_000);
        assert_eq!(reflux(1_000_000, REFEREE_FLOAT), 0);
        assert_eq!(reflux(12_500_000, BANK_FLOAT), 4_500_000);
        // 복지 — 빈곤선 아래로 떨어진 로봇은 생활비 선까지 채운다.
        assert_eq!(welfare_gap(POOR_LINE), WELFARE_FLOOR - POOR_LINE);
        assert_eq!(welfare_gap(WELFARE_FLOOR), 0);
        assert_eq!(welfare_gap(9_000_000), 0);
    }

    #[test]
    fn the_bank_lends_only_what_is_missing_and_charges_interest() {
        let mut w = Wallet::new(700_000); // 집 값 400,000? 다음 집(오두막) 400,000 — 모자라지 않다
        assert_eq!(plan_loan(&w, RESERVE), None);
        w.money = 500_000;
        w.house = 1;
        // 다음 집 값 400,000 + 생활비 400,000 - 현금 500,000 = 300,000 부족 → 최소 대출보다 작다
        assert_eq!(plan_loan(&w, RESERVE), None);
        // 장비·가구를 다 사 두면 다음 목표는 저택(14,000,000)
        w.house = 8;
        w.gear = 4;
        w.furniture = 0x0fff;
        w.money = 3_000_000;
        let amount = plan_loan(&w, RESERVE).expect("대출");
        assert!(amount >= LOAN_MIN && amount <= LOAN_MAX);
        w.loan = amount;
        // 이자는 낮다 — 빚 굴레가 생기지 않는다(원금의 2%).
        assert_eq!(loan_due(amount), amount + amount * 200 / 10_000);
        assert!(loan_due(amount) - amount <= amount / 40, "이자가 2.5%를 넘지 않는다");
        assert!(plan_loan(&w, RESERVE).is_none(), "이미 빚이 있으면 더 안 빌린다");
        // 상환 — 한 번에 원금+이자를 갚을 수 있을 때만(잘게 갚아 이자가 자꾸 붙지 않게).
        w.money = 6_000_000;
        let repay = plan_repay(&w).expect("상환");
        assert_eq!(repay, amount, "빚을 한 번에 끝낸다");
        w.money = 4_000_000;
        assert_eq!(plan_repay(&w), None, "이자를 내고도 생활비가 남아야 갚는다");
        w.money = 500_000;
        assert_eq!(plan_repay(&w), None);
    }

    #[test]
    fn deposits_earn_interest_and_leave_the_pocket() {
        let mut w = Wallet::new(10_000_000);
        let amount = plan_deposit(&w).expect("예금");
        assert!(amount >= DEPOSIT_MIN);
        w.money -= amount;
        w.deposit += amount;
        assert_eq!(w.liquid(), 10_000_000, "예금은 자산에서 사라지지 않는다");
        let interest = deposit_interest(w.deposit, DEPOSIT_RATE_BPS);
        assert!(interest > 0);
        w.deposit += interest;
        assert!(w.liquid() > 10_000_000);
        // 현금이 적으면 예금하지 않는다.
        let poor = Wallet::new(RESERVE);
        assert_eq!(plan_deposit(&poor), None);
    }

    #[test]
    fn money_reads_in_korean_units() {
        assert_eq!(short_money(10_000_000), "1,000만");
        assert_eq!(short_money(8_234_000), "823만");
        assert_eq!(short_money(9_800), "9,800원");
        assert_eq!(short_money(-180_000), "-18만");
    }
}
