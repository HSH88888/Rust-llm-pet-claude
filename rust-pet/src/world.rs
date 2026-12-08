//! 3D 공간의 로봇 마을 — 성향·이동·친밀도·감정 전염·생활 틱 + 경제 순환(`v1.5.0`).
//!
//! * 각 펫은 고유한 이름·색·귀/꼬리 모양과 **성향 편향**(30감정 가중치)을 갖는다.
//! * 같은 말을 들어도 성향에 따라 서로 다른 감정으로 반응한다.
//! * 3D 좌표 (x, y, z) 위를 걷고, 가까워지면 서로 인식해 감정을 옮기거나 토닥인다.
//! * 마을을 한 바퀴 두르는 **순환 트랙**에서 1:1 내기를 하고, 동쪽 **상가 거리 6곳**에서
//!   장비·집·가구·먹을거리·음료·취미용품을 사며, 돈이 마르면 상인·심판·공장이 주는 알바로 종잣돈을 번다.
//! * 상가 매출의 82%는 **협동조합 공장 금고**로 모여 마을 로봇들에게 배당되고,
//!   모자란 로봇은 **마을 은행**에서 집·장비 값을 빌리고 예금 이자를 받는다.
//! * 실제 한국 시간에 맞춰 **낮과 밤**이 바뀐다 — 밤에는 모두 집에 들어가 잔다.
//! * 친밀도 행렬과 최근 교류 로그, 살림, 거래 장부를 `world_state.bin` 에 원자적으로 저장한다.
//!
//! 경제 계산은 [`econ`], 마을 좌표는 [`layout`] 에 있다(이 파일은 생활 틱과의 연결만 맡는다).

use std::path::{Path, PathBuf};

use crate::brain::PetBrain;
use crate::econ::{self, Cheer, Deal, DealKind, Job, Payer, Phase, Purchase, Race, Recover, ShopBook, Wallet};
use crate::encoder::encode;
use crate::layout::{self, SHOPS, SHOP_COUNT};
use crate::lexicon;
use crate::net::{emotion_sums, OUT};
use crate::rng::Rng;
use crate::signals::{self, Signal};
use crate::states::{state, EMOTION_COUNT, STATE_COUNT, VARIANT_COUNT};
use crate::store;
use crate::teacher;

pub use crate::layout::{
    home_angle, on_ground, playground_center, playground_world, GROUND_RADIUS as WORLD_RADIUS,
    HOUSE_HALF_D, HOUSE_RADIUS, HOUSE_STAND_RADIUS, PARK_RADIUS,
};

/// 마을 고리 집의 수 — 가운데 마을을 두르는 열 채.
pub const PET_COUNT: usize = 10;
/// 3D 에 사는 로봇 전부 — 고리 마을 열 마리 + 새 이웃 둘 + 심판 + 상인 + 은행장.
pub const ACTOR_COUNT: usize = 15;
/// 마을에서 생활하는 로봇(고리 집 열 마리 + 새 이웃 둘) — 경제 판단은 이들이 한다.
pub const VILLAGER_COUNT: usize = 12;
/// 생활 로봇의 id — 고리 마을 0..9 와 신규 주거 단지의 새 이웃 둘(10·11·12 는 심판·상인·은행장).
pub const VILLAGER_IDS: [usize; VILLAGER_COUNT] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, RESIDENT_A, RESIDENT_B];

/// 이 id 가 마을에서 생활하는(경제 판단을 하는) 로봇인가.
pub fn is_villager(i: usize) -> bool {
    VILLAGER_IDS.contains(&i)
}
/// 트랙 심판 로봇.
pub const REFEREE: usize = PET_COUNT;
/// 상가 상인 로봇.
pub const MERCHANT: usize = PET_COUNT + 1;
/// 마을 은행 은행장 로봇.
pub const BANKER: usize = PET_COUNT + 2;
/// 신규 주거 단지에 들어온 새 이웃.
pub const RESIDENT_A: usize = PET_COUNT + 3;
pub const RESIDENT_B: usize = PET_COUNT + 4;
pub const WORLD_FILE: &str = "world_state.bin";
pub const WORLD_MAGIC: &[u8; 8] = b"RUSTWLD1";
/// v4: 큰 마을·가구·거래 장부·마을 지원금 / v5: 마을 가운데 + 서쪽 트랙 + 동쪽 상가 6칸(충전소)
/// v6: 집 10단계·예금/대출·협동조합 공장·은행장·신규 주거 단지(로봇 15마리)
/// v7: 협동조합 환류·복지 누계(상인·심판·은행 → 금고). v6 저장도 그대로 읽는다.
pub const WORLD_VERSION: u32 = 7;
/// 서로 인식하는 거리
pub const MEET_DISTANCE: f32 = 1.0;
/// 한 번의 신호 대화가 이어지는 시간(초) — 이 동안 둘은 마주 서서 움직이지 않는다.
pub const TALK_SECONDS: f32 = 4.4;
/// 동시에 벌어질 수 있는 대화 수(화면 연출 부담을 제한)
pub const MAX_TALKS: usize = 3;
/// 가르친 문장과 이만큼 비슷하면(특징 코사인) 그 반응을 따른다.
pub const RECALL_SIMILARITY: f32 = 0.62;
/// 한국 표준시(UTC+9).
pub const KST_OFFSET_SECS: u64 = 9 * 3600;

/// 로봇끼리 주고받는 신호 대화 한 장면.
#[derive(Clone, Debug)]
pub struct Exchange {
    /// 신호를 먼저 보낸 로봇
    pub from: usize,
    /// 받아서 해독한 로봇
    pub to: usize,
    /// greet | comfort | spread_joy | friction (세계 사건의 종류)
    pub kind: &'static str,
    pub signal: Signal,
    pub reply: Signal,
    /// 수신 로봇이 해독한 감정(0..29)
    pub decoded: usize,
    pub started: f32,
    pub until: f32,
    pub seq: u64,
}

/// 성향 설명 + 30감정 가중치(1.0 = 보통, 높을수록 그 감정으로 잘 반응)
struct Design {
    name: &'static str,
    /// villager | referee | merchant
    role: &'static str,
    personality: &'static str,
    key: &'static str,
    color: [u8; 3],
    accent: [u8; 3],
    ear: &'static str,
    tail: &'static str,
    speed: f32,
    tweaks: &'static [(usize, f32)],
}

const DESIGNS: [Design; ACTOR_COUNT] = [
    Design {
        role: "villager", name: "모모", personality: "다정형", key: "caring",
        color: [255, 172, 196], accent: [255, 232, 240], ear: "soft", tail: "curl", speed: 0.45,
        tweaks: &[(21, 2.8), (2, 2.2), (3, 2.0), (5, 1.7), (22, 1.4), (24, 0.45), (26, 0.4)],
    },
    Design {
        role: "villager", name: "루루", personality: "활발형", key: "lively",
        color: [255, 168, 88], accent: [255, 226, 170], ear: "perk", tail: "wag", speed: 0.85,
        tweaks: &[(7, 2.8), (0, 2.2), (6, 2.0), (8, 1.7), (13, 0.30), (23, 0.4), (12, 0.35)],
    },
    Design {
        role: "villager", name: "코코", personality: "호기심형", key: "curious",
        color: [122, 196, 250], accent: [206, 236, 255], ear: "twitch", tail: "up", speed: 0.62,
        tweaks: &[(9, 3.0), (19, 2.0), (10, 1.5), (17, 1.3), (13, 0.5), (24, 0.5)],
    },
    Design {
        role: "villager", name: "보리", personality: "소심형", key: "timid",
        color: [222, 194, 154], accent: [248, 232, 210], ear: "droop", tail: "tuck", speed: 0.34,
        tweaks: &[(27, 2.8), (16, 2.2), (17, 1.8), (18, 1.5), (7, 0.4), (6, 0.5)],
    },
    Design {
        role: "villager", name: "나나", personality: "잠꾸러기", key: "sleepy",
        color: [184, 176, 232], accent: [226, 220, 252], ear: "droop", tail: "droop", speed: 0.20,
        tweaks: &[(13, 3.0), (12, 2.4), (11, 1.7), (14, 1.5), (7, 0.25), (8, 0.35)],
    },
    Design {
        role: "villager", name: "토토", personality: "장난형", key: "mischief",
        color: [140, 220, 170], accent: [212, 250, 224], ear: "twitch", tail: "swish", speed: 0.78,
        tweaks: &[(8, 2.8), (7, 1.7), (0, 1.5), (26, 1.2), (28, 0.9), (13, 0.5)],
    },
    Design {
        role: "villager", name: "깜이", personality: "깐깐형", key: "strict",
        color: [152, 166, 196], accent: [216, 224, 240], ear: "flat", tail: "swish", speed: 0.50,
        tweaks: &[(10, 2.6), (28, 2.3), (24, 1.7), (27, 1.4), (8, 0.4), (7, 0.6)],
    },
    Design {
        role: "villager", name: "별이", personality: "애교형", key: "affectionate",
        color: [255, 150, 184], accent: [255, 214, 228], ear: "soft", tail: "curl", speed: 0.55,
        tweaks: &[(2, 2.8), (16, 2.0), (1, 1.9), (5, 1.5), (23, 0.4), (24, 0.5)],
    },
    Design {
        role: "villager", name: "두두", personality: "느긋형", key: "easygoing",
        color: [172, 214, 190], accent: [226, 244, 232], ear: "soft", tail: "curl", speed: 0.24,
        tweaks: &[(11, 2.9), (20, 2.1), (12, 1.7), (14, 1.4), (7, 0.3), (24, 0.5)],
    },
    Design {
        role: "villager", name: "포포", personality: "먹보형", key: "hungry",
        color: [242, 206, 156], accent: [255, 238, 208], ear: "perk", tail: "wag", speed: 0.66,
        tweaks: &[(15, 2.9), (0, 1.6), (7, 1.4), (28, 1.3), (10, 0.6)],
    },
    // ---- 역할 로봇: 트랙 심판
    Design {
        name: "휘슬", role: "referee", personality: "심판형", key: "strict",
        color: [86, 96, 122], accent: [246, 226, 150], ear: "flat", tail: "swish", speed: 0.42,
        tweaks: &[(10, 2.8), (28, 2.4), (24, 1.6), (11, 1.4), (8, 0.5)],
    },
    // ---- 역할 로봇: 상점 상인
    Design {
        name: "장돌", role: "merchant", personality: "상인형", key: "hungry",
        color: [206, 158, 92], accent: [255, 236, 190], ear: "perk", tail: "curl", speed: 0.38,
        tweaks: &[(15, 2.4), (0, 2.0), (2, 1.5), (6, 1.4), (28, 1.2)],
    },
    // ---- 역할 로봇: 마을 은행 은행장
    Design {
        name: "금술", role: "banker", personality: "은행장형", key: "strict",
        color: [116, 156, 128], accent: [236, 244, 216], ear: "flat", tail: "curl", speed: 0.30,
        tweaks: &[(10, 2.2), (28, 2.0), (4, 1.8), (11, 1.6), (8, 0.4)],
    },
    // ---- 신규 주거 단지 새 이웃 두 마리
    Design {
        name: "보람", role: "villager", personality: "부지런형", key: "strict",
        color: [150, 206, 236], accent: [226, 244, 255], ear: "perk", tail: "wag", speed: 0.58,
        tweaks: &[(10, 2.4), (7, 2.0), (4, 1.7), (28, 1.4)],
    },
    Design {
        name: "솔이", role: "villager", personality: "상냥형", key: "caring",
        color: [246, 186, 210], accent: [255, 232, 242], ear: "soft", tail: "swish", speed: 0.48,
        tweaks: &[(21, 2.6), (2, 2.2), (3, 1.8), (9, 1.5), (13, 0.4)],
    },
];

fn bias_for(tweaks: &[(usize, f32)]) -> [f32; EMOTION_COUNT] {
    let mut b = [1.0f32; EMOTION_COUNT];
    for &(e, w) in tweaks {
        if e < EMOTION_COUNT {
            b[e] = w;
        }
    }
    b
}

pub fn pet_name(id: usize) -> &'static str {
    DESIGNS[id.min(ACTOR_COUNT - 1)].name
}

pub fn personality(id: usize) -> &'static str {
    DESIGNS[id.min(ACTOR_COUNT - 1)].personality
}

pub fn role_of(id: usize) -> &'static str {
    DESIGNS[id.min(ACTOR_COUNT - 1)].role
}

/// 지금 이 로봇이 하는 일 — 상가 심부름, 알바(배달·정리·트랙·공장·계산대),
/// 은행 예금·대출, 레이스는 `World::race` 가 정한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    /// 상가로 걸어가는 중 (살 것은 `Pet::errand`)
    ToShop,
    /// 가게 앞에 도착 — 잠시 뒤 산다
    Shop,
    /// 일감으로 걸어가는 중 (0 = 상가 배달, 1 = 공원 정리, 2 = 트랙 정비, 3 = 공장, 4 = 계산대)
    ToJob(u8),
    /// 일하는 중 — `mode_until` 까지
    Job(u8),
    /// 은행으로 걸어가는 중
    ToBank,
    /// 은행 창구 앞 — 잠시 뒤 예금·대출·상환을 한다
    Bank,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Idle => "idle",
            Mode::ToShop | Mode::Shop => "shop",
            Mode::ToJob(_) | Mode::Job(_) => "job",
            Mode::ToBank | Mode::Bank => "bank",
        }
    }

    pub fn busy(self) -> bool {
        self != Mode::Idle
    }
}

#[derive(Clone)]
pub struct Pet {
    pub id: usize,
    pub name: &'static str,
    pub personality: &'static str,
    pub key: &'static str,
    pub color: [u8; 3],
    pub accent: [u8; 3],
    /// 이 펫의 기본 귀·꼬리 모양(감정 상태가 거기에 얹힌다)
    pub base_ear: &'static str,
    pub base_tail: &'static str,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub yaw: f32,
    pub target: [f32; 3],
    pub energy: f32,
    /// 이 로봇의 개인 보금자리 — 집 앞마당 좌표와 집을 바라보는 방향
    pub home_x: f32,
    pub home_z: f32,
    pub home_yaw: f32,
    /// 지금 자기 보금자리에서 쉬는 중인가(사생활)
    pub at_home: bool,
    /// 보금자리에 들어온 시각(초) — 최소 휴식 시간을 지킨다(저장하지 않음)
    home_since: f32,
    /// villager | referee | merchant
    pub role: &'static str,
    /// 보유 금액·집 단계·장비·전적
    pub wallet: Wallet,
    /// 지금 하는 일
    pub mode: Mode,
    /// 그 일이 끝나는 시각(초)
    pub mode_until: f32,
    /// 다음에 상가에 들를 수 있는 시각(초, 저장하지 않음)
    pub shop_ready: f32,
    /// 상가에 가서 살 것(저장하지 않음)
    pub errand: Option<Purchase>,
    /// 집으로 가는 중(지쳐서·놀러·손님 맞으러) — 저장하지 않음
    pub homebound: bool,
    /// 집에 이 시각까지는 머문다(저장하지 않음)
    pub stay_until: f32,
    /// 다음에 알바를 뛸 수 있는 시각(초, 저장하지 않음)
    pub job_ready: f32,
    /// 은행에 가서 할 일(예금·대출·상환) — 저장하지 않음
    pub bank_op: Option<BankOp>,
    pub mood: [f32; OUT],
    pub state_id: u16,
    pub confidence: f32,
    /// 친밀도(이 펫 → 다른 로봇)
    pub affinity: [f32; ACTOR_COUNT],
    /// 이 펫에게만 가르친 반응 (문장 → 상태)
    pub learned: Vec<(String, u16)>,
    /// 최근 교류 한 줄
    pub hint: String,
    pub bias: [f32; EMOTION_COUNT],
}

#[derive(Clone)]
pub struct LogEntry {
    pub tick: u64,
    pub a: usize,
    pub b: usize,
    pub text: String,
}

/// 은행 창구에서 할 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BankOp {
    Deposit(i64),
    Borrow(i64),
    Repay(i64),
}

pub struct World {
    pub tick: u64,
    pub pets: Vec<Pet>,
    pub log: Vec<LogEntry>,
    pub selected: usize,
    /// 지금 벌어지고 있는 로봇 신호 대화들
    pub talks: Vec<Exchange>,
    talk_seq: u64,
    rng: Rng,
    dir: Option<PathBuf>,
    /// 쌍마다 마지막으로 마주친 틱(저장하지 않음)
    meet: [[u64; ACTOR_COUNT]; ACTOR_COUNT],
    /// 배경에서 흐른 누적 시간(초)
    pub clock: f32,
    /// 지금 벌어지고 있는 1:1 트랙 내기 (한 번에 한 판)
    pub race: Option<Race>,
    race_seq: u64,
    /// 다음 내기를 제안할 수 있는 시각(초)
    pub(crate) race_cool: f32,
    /// 시작부터 열린 경기 수
    pub races_run: u32,
    /// 상가 전체 매출·방문 수
    pub shop_revenue: i64,
    pub shop_visits: u32,
    /// 가게별 장사 기록 (layout::SHOPS 순서)
    pub shop_books: [ShopBook; SHOP_COUNT],
    /// 거래 장부(최근 econ::LEDGER_KEEP 줄)
    pub deals: Vec<Deal>,
    pub deal_seq: u64,
    /// 고용주가 모두 바닥일 때 나간 마을 지원금 누계(새로 생긴 돈)
    pub support_total: i64,
    /// 협동조합 공장 금고 — 상가 판매 대금의 82%가 모인다.
    pub factory_vault: i64,
    /// 공장 금고로 들어간 판매 대금 누계.
    pub factory_sales: i64,
    /// 상인(장돌)이 받은 판매 수수료 누계.
    pub merchant_fees: i64,
    /// 공장 금고에서 나간 알바 품삯 누계.
    pub factory_wages: i64,
    /// 마을 로봇들에게 나간 배당금 누계.
    pub dividends_paid: i64,
    /// 상인·심판·은행에서 협동조합 금고로 되돌아온 돈 누계(*환류*).
    pub welfare_in: i64,
    /// 금고에서 생활이 빠듯한 로봇에게 채워 준 복지 누계.
    pub welfare_out: i64,
    /// 다음 배당 시각(초, 저장하지 않음).
    pub(crate) next_dividend_at: f32,
    /// 다음 환류·복지 시각(초, 저장하지 않음).
    pub(crate) next_welfare_at: f32,
    /// 마을 은행 자기자본 — 예금 이자를 여기서 낸다.
    pub bank_capital: i64,
    /// 은행이 지급한 예금 이자 누계.
    pub bank_interest: i64,
    /// 은행이 빌려준 돈 누계.
    pub bank_loans: i64,
    /// 다음 예금 이자 지급 시각(초, 저장하지 않음).
    pub(crate) next_interest_at: f32,
    /// 시각을 고정한다(시험·미리보기용). None 이면 실제 한국 시각.
    pub time_override: Option<f32>,
    /// 마지막으로 들은 말과 그 이유(저장하지 않음)
    pub heard: Option<Heard>,
}

/// [`Race`] 가 걸치지 않은지 확인하기 위한 도우미.
fn invited(race: &Race, id: usize) -> bool {
    race.a == id || race.b == id
}

fn seed_mood(e: usize) -> [f32; OUT] {
    let mut m = [0.0f32; OUT];
    for v in 0..VARIANT_COUNT {
        m[e * VARIANT_COUNT + v] = 0.55 / VARIANT_COUNT as f32;
    }
    let calm = 11 * VARIANT_COUNT;
    for v in 0..VARIANT_COUNT {
        m[calm + v] += 0.08;
    }
    let sum: f32 = m.iter().sum();
    for x in m.iter_mut() {
        *x /= sum;
    }
    m
}

/// 집 i 의 **안** 쉬는 자리와, 현관 쪽을 바라보는 yaw.
/// 심판·상인·은행장·새 이웃은 남쪽 **신규 주거 단지**에 살고, 일할 때는 자기 자리로 간다.
pub fn home_point(i: usize) -> ([f32; 2], f32) {
    let (x, z) = if i < PET_COUNT {
        layout::house_rest(i)
    } else {
        // 심판·상인·은행장·새 이웃 → 단지 집 0..4
        let k = i - PET_COUNT;
        layout::district_rest(k.min(layout::DISTRICT_COUNT - 1))
    };
    let (plan_place, door) = if i < PET_COUNT {
        (layout::Place::House(i.min(9)), layout::house_plan(i.min(9)).door_mid())
    } else {
        let k = i - PET_COUNT;
        (
            layout::Place::District(k.min(layout::DISTRICT_COUNT - 1)),
            layout::district_plan(k.min(layout::DISTRICT_COUNT - 1)).door_mid(),
        )
    };
    let _ = plan_place;
    ([x, z], layout::yaw_to(x, z, door.0, door.1))
}

/// 일하는 자리 — 심판은 결승선, 상인은 상가 거리, 은행장은 은행 창구. 마을 로봇은 없다.
pub fn post_point(i: usize) -> Option<([f32; 2], f32)> {
    let p = match i {
        REFEREE => layout::referee_post(),
        MERCHANT => layout::merchant_post(),
        BANKER => layout::bank_post(),
        _ => return None,
    };
    Some(([p.0, p.1], layout::yaw_to_center(p.0, p.1)))
}

/// 혼자 쉬고 싶은 기분 — 나른함·졸림·시무룩·삐짐·지침.
fn solo_mood(e: usize) -> bool {
    matches!(e, 12 | 13 | 24 | 25 | 29)
}

/// 마을 구조물·집·상점과 겹치면 밖으로 부드럽게 밀어낸다.
fn avoid(p: &mut [f32; 3]) {
    layout::push_out(p);
}

/// 한 걸음 걸어 목표에 닿았는지 돌려준다. `speed` 는 초당 거리.
/// * 건물 안팎을 오갈 때는 **그 건물의 문**을 거친다([`layout::route`]).
/// * 집 고리를 넘어가야 하면 길목을 먼저 거친다.
/// * 벽은 [`layout::slide_step`] 이 막는다 — 얇은 벽도 뚫고 지나가지 못한다.
fn step_toward(pet: &mut Pet, tx: f32, tz: f32, speed: f32, dt: f32) -> bool {
    let here = (pet.pos[0], pet.pos[2]);
    // 곧장 갈 수 있으면 목표로, 벽에 막히면 문·집 사이 길목을 거친다.
    let aim = layout::nav_aim(here, (tx, tz));
    let dx = tx - pet.pos[0];
    let dz = tz - pet.pos[2];
    let d = (dx * dx + dz * dz).sqrt();
    pet.target = [tx, 0.0, tz];
    if d < 0.16 {
        pet.vel = [0.0; 3];
        pet.pos[0] = tx;
        pet.pos[2] = tz;
        return true;
    }
    let sx = aim.0 - pet.pos[0];
    let sz = aim.1 - pet.pos[2];
    let sd = (sx * sx + sz * sz).sqrt();
    if sd < 1e-4 {
        return false;
    }
    let step = (speed * dt).min(sd);
    // 벽에 막히면 벽을 따라 미끄러진다(문이 아닌 벽은 넘지 못한다).
    let _walked = layout::slide_step(&mut pet.pos, sx / sd * step, sz / sd * step);
    pet.vel[0] = sx / sd * speed;
    pet.vel[2] = sz / sd * speed;
    pet.yaw = sz.atan2(sx) + std::f32::consts::FRAC_PI_2;
    avoid(&mut pet.pos);
    false
}

/// 일감이 있는 자리 — 상가 배달·공원 정리·트랙 정비·공장 생산 라인·상점 계산대.
pub fn job_point(kind: u8, who: usize) -> (f32, f32) {
    match Job::from_u8(kind) {
        Job::Delivery => layout::shop_backyard(),
        Job::Park => (2.6, 4.6),
        Job::Track => {
            let (x, z) = layout::finish_point();
            (x + layout::TRACK_HALF_WIDTH + 1.0, z + 7.5)
        }
        Job::Factory => {
            let s = layout::factory_spots_arr()[who % 3];
            (s.0, s.1)
        }
        Job::ShopHelp => {
            let (x, z) = layout::shop_counter(who % SHOP_COUNT);
            (x - 0.7, z + 0.5)
        }
    }
}

pub fn job_name(kind: u8) -> &'static str {
    Job::from_u8(kind).name()
}

/// 로봇이 집 안에서 하는 일 — (키, 화면 문구). 가구·기분·기운·밤낮으로 정한다.
pub fn home_activity(p: &Pet, night: bool, clock: f32) -> (&'static str, &'static str) {
    let w = &p.wallet;
    let e = dominant(&p.mood);
    if night || p.energy < 0.45 || e == 13 {
        return if w.has(0) { ("sleep", "침대에서 쿨쿨 자는 중") } else { ("nap", "바닥에 웅크리고 자는 중") };
    }
    if e == 15 && w.has(3) {
        return ("cook", "주방에서 요리하는 중");
    }
    // 가진 가구를 시간대마다 돌아가며 쓴다.
    let owned: Vec<usize> = (1..econ::FURNITURE.len()).filter(|&k| w.has(k)).collect();
    let garden = w.house >= 3;
    let slots = owned.len() + garden as usize;
    if slots == 0 {
        return ("rest", "창밖을 보며 쉬는 중");
    }
    let k = ((clock / 24.0) as usize + p.id) % slots;
    if k == owned.len() {
        return ("garden", "텃밭을 가꾸는 중");
    }
    match owned[k] {
        1 => ("plants", "화분에 물 주는 중"),
        2 => ("books", "책장 앞에서 책 읽는 중"),
        3 => ("cook", "주방에서 간식 만드는 중"),
        4 => ("tv", "TV 보며 웃는 중"),
        5 => ("piano", "피아노 치는 중"),
        6 => ("sofa", "소파에 기대어 쉬는 중"),
        7 => ("lamp", "스탠드 켜고 노래 듣는 중"),
        8 => ("aquarium", "어항 속 물고기를 보는 중"),
        9 => ("telescope", "망원경으로 별을 보는 중"),
        10 => ("console", "게임기로 한 판 하는 중"),
        _ => ("art", "미술 도구로 그림 그리는 중"),
    }
}

/// 실제 한국 시각(0..24시).
pub fn kst_hour_now() -> f32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(12 * 3600);
    ((secs + KST_OFFSET_SECS) % 86_400) as f32 / 3600.0
}

/// 로봇 마을에는 밤이 없다 — 로봇은 시각이 아니라 자기 기운(배터리)을 보고 쉰다.
pub fn is_night(_hour: f32) -> bool {
    false
}

/// 하늘 밝기(0.55 = 저녁, 1 = 한낮) — 아침·낮·노을·저녁으로 하늘색만 은은하게 바뀐다(캄캄해지지 않는다).
pub fn daylight(hour: f32) -> f32 {
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let raw = if hour < 12.0 {
        smooth((hour - 5.5) / 2.0)
    } else {
        1.0 - smooth((hour - 17.5) / 2.5)
    };
    0.55 + 0.45 * raw
}

/// 하늘 빛깔 이름 — 화면이 색을 고른다.
pub fn sky_phase(hour: f32) -> &'static str {
    match hour {
        h if (5.0..9.0).contains(&h) => "morning",
        h if (9.0..17.0).contains(&h) => "day",
        h if (17.0..20.0).contains(&h) => "sunset",
        _ => "evening",
    }
}

/// 들은 말에서 감정을 움직인 단서 — "왜 이 표정이야?"
#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub text: String,
    /// (단서 단어, 감정, 부정되었나)
    pub cues: Vec<(&'static str, usize, bool)>,
    /// 신경망이 본 상위 감정 (감정, 확률)
    pub top: Vec<(usize, f32)>,
    /// 가르친 문장을 떠올렸다면 (그 문장, 유사도, 누구에게: None = 모두)
    pub recalled: Option<(String, f32, Option<usize>)>,
}

/// 문장 속 감정 단서를 찾는다(긴 단어 우선, 겹치는 짧은 단어는 뺀다).
pub fn explain_cues(text: &str) -> Vec<(&'static str, usize, bool)> {
    let norm = crate::encoder::normalize(text);
    let mut found: Vec<(usize, &'static str, usize, f32)> = Vec::new();
    for &(word, e, w) in lexicon::CUES {
        if let Some(at) = norm.find(word) {
            found.push((at, word, e, w));
        }
    }
    found.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    let mut kept: Vec<(usize, &'static str, usize, f32)> = Vec::new();
    for f in found {
        let span = f.0..f.0 + f.1.len();
        if kept.iter().any(|k| span.start < k.0 + k.1.len() && k.0 < span.end) {
            continue;
        }
        kept.push(f);
    }
    kept.sort_by_key(|k| k.0);
    kept.truncate(5);
    kept.into_iter()
        .map(|(at, word, e, _)| {
            let before = &norm[..at];
            let tail: String = before.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            let negated = lexicon::NEGATIONS.iter().any(|n| tail.ends_with(n) || tail.ends_with(&format!("{} ", n.trim())))
                || norm[at + word.len()..].starts_with("지 않")
                || norm[at + word.len()..].starts_with("지 마");
            (word, e, negated)
        })
        .collect()
}

/// 두 문장의 특징 코사인 유사도(0..1).
pub fn similarity(a: &str, b: &str) -> f32 {
    let (x, y) = (encode(a), encode(b));
    let mut dot = 0.0f32;
    let mut nx = 0.0f32;
    let mut ny = 0.0f32;
    for k in 0..x.len() {
        dot += x[k] * y[k];
        nx += x[k] * x[k];
        ny += y[k] * y[k];
    }
    if nx <= 0.0 || ny <= 0.0 {
        0.0
    } else {
        (dot / (nx.sqrt() * ny.sqrt())).clamp(0.0, 1.0)
    }
}

fn new_pet(id: usize, rng: &mut Rng) -> Pet {
    let d = &DESIGNS[id];
    let ([home_x, home_z], home_yaw) = home_point(id);
    // 첫 장면부터 마을이 살아 보이도록 — 분수 옆·산책로·나무 아래·놀이터·집 앞에
    // 10마리를 나눠 세운다(시안의 배치와 같은 자리).
    // 심판은 트랙 결승선 옆, 상인은 상점 앞, 은행장은 은행 창구에 선다. 새 이웃은 단지 집에서.
    let (pos, at_home) = if let Some((post, _)) = post_point(id) {
        ([post[0], 0.0, post[1]], false)
    } else {
        match id {
            0 => ([2.26, 0.0, 1.77], false),
            1 => ([3.43, 0.0, 2.64], false),
            2 => ([6.28, 0.0, 3.48], false),
            3 => ([-6.39, 0.0, 3.37], false),
            4 => ([-2.86, 0.0, -2.86], false),
            5 => ([-4.15, 0.0, 2.26], false),
            6 => {
                let (px, pz) = playground_world(-0.05, -1.12);
                ([px, 0.0, pz], false)
            }
            7 => {
                let (px, pz) = playground_world(-1.55, 0.42);
                ([px, 0.0, pz], false)
            }
            _ => ([home_x, 0.0, home_z], true),
        }
    };
    let favorite = d
        .tweaks
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|&(e, _)| e)
        .unwrap_or(11);
    let mut affinity = [0.25f32; ACTOR_COUNT];
    affinity[id] = 0.0;
    let wallet = match d.role {
        "referee" => Wallet::new(econ::REFEREE_START),
        "merchant" => Wallet::new(econ::MERCHANT_START),
        "banker" => Wallet::new(econ::BANK_START),
        _ => Wallet::new(econ::START_MONEY),
    };
    Pet {
        id,
        name: d.name,
        personality: d.personality,
        key: d.key,
        color: d.color,
        accent: d.accent,
        base_ear: d.ear,
        base_tail: d.tail,
        pos,
        vel: [0.0; 3],
        yaw: (-pos[2]).atan2(-pos[0]) + std::f32::consts::FRAC_PI_2,
        target: pos,
        energy: if id == REFEREE || id == MERCHANT {
            0.85
        } else if at_home {
            0.32
        } else {
            0.65 + rng.f32() * 0.3
        },
        home_x,
        home_z,
        home_yaw,
        at_home,
        home_since: 0.0,
        role: d.role,
        wallet,
        mode: Mode::Idle,
        mode_until: 0.0,
        shop_ready: 0.0,
        errand: None,
        homebound: false,
        stay_until: 0.0,
        job_ready: 0.0,
        bank_op: None,
        mood: seed_mood(favorite),
        state_id: (favorite * VARIANT_COUNT + 1) as u16,
        confidence: 0.5,
        affinity,
        learned: Vec::new(),
        hint: if at_home {
            format!("{}는 보금자리에서 쉬는 중이에요", d.name)
        } else {
            format!("{}는 {}예요", d.name, d.personality)
        },
        bias: bias_for(d.tweaks),
    }
}

impl World {
    pub fn new() -> Self {
        let mut rng = Rng::new(0x5EED_2026);
        let pets = (0..ACTOR_COUNT).map(|i| new_pet(i, &mut rng)).collect();
        World {
            tick: 0,
            pets,
            log: Vec::new(),
            selected: 0,
            talks: Vec::new(),
            talk_seq: 0,
            rng,
            dir: None,
            meet: [[0; ACTOR_COUNT]; ACTOR_COUNT],
            clock: 0.0,
            race: None,
            race_seq: 0,
            race_cool: 12.0,
            races_run: 0,
            shop_revenue: 0,
            shop_visits: 0,
            shop_books: [ShopBook::default(); SHOP_COUNT],
            deals: Vec::new(),
            deal_seq: 0,
            support_total: 0,
            factory_vault: 0,
            factory_sales: 0,
            merchant_fees: 0,
            factory_wages: 0,
            dividends_paid: 0,
            welfare_in: 0,
            welfare_out: 0,
            next_dividend_at: 45.0,
            next_welfare_at: 15.0,
            bank_capital: econ::BANK_START,
            bank_interest: 0,
            bank_loans: 0,
            next_interest_at: 120.0,
            // 시험은 늘 한낮에 돌린다(밤이면 모두 잠들어 경제가 멈춘다).
            time_override: if cfg!(test) { Some(13.0) } else { None },
            heard: None,
        }
    }

    /// 지금 시각(0..24시) — 고정 시각이 있으면 그것을.
    pub fn hour(&self) -> f32 {
        self.time_override.unwrap_or_else(kst_hour_now)
    }

    /// 로봇 마을에는 밤이 없다(하늘색만 바뀐다).
    pub fn night(&self) -> bool {
        is_night(self.hour())
    }

    /// 집 안 보기 — 주인 로봇을 집으로 불러 무엇을 하는지 보여 준다. 경기 중이면 부르지 않는다.
    pub fn call_home(&mut self, i: usize) -> bool {
        if !is_villager(i) || self.racing(i) {
            return false;
        }
        let clock = self.clock;
        let name = self.pets[i].name;
        let p = &mut self.pets[i];
        p.stay_until = p.stay_until.max(clock + 50.0);
        if p.at_home {
            return true;
        }
        if matches!(p.mode, Mode::ToShop | Mode::Shop) {
            p.errand = None;
            p.mode = Mode::Idle;
        }
        if matches!(p.mode, Mode::ToJob(_) | Mode::Job(_)) {
            return false; // 일하는 중에는 일을 마치고 온다
        }
        p.homebound = true;
        p.hint = format!("{}는 손님을 맞으러 집으로 가요", name);
        true
    }

    /// 장부에 한 줄 적는다.
    fn record(&mut self, kind: DealKind, who: usize, other: usize, shop: Option<u8>, item: String, amount: i64) {
        self.deal_seq += 1;
        let balance = self.pets[who.min(ACTOR_COUNT - 1)].wallet.money;
        self.deals.push(Deal {
            seq: self.deal_seq,
            clock: self.clock,
            kind,
            who,
            other,
            shop,
            item,
            amount,
            balance,
        });
        if self.deals.len() > econ::LEDGER_KEEP {
            let extra = self.deals.len() - econ::LEDGER_KEEP;
            self.deals.drain(..extra);
        }
    }

    pub fn in_memory() -> Self {
        Self::new()
    }

    pub fn open(dir: &Path) -> Self {
        if let Some(w) = store::load_world(&dir.join(WORLD_FILE)) {
            let mut w = w;
            w.dir = Some(dir.to_path_buf());
            w.resettle();
            return w;
        }
        let mut w = Self::new();
        w.dir = Some(dir.to_path_buf());
        w
    }

    pub fn attached(mut self, dir: &Path) -> Self {
        self.dir = Some(dir.to_path_buf());
        self.resettle();
        self
    }

    /// 저장된 옛 좌표를 지금 배치에 맞춘다 — 집·단지 자리가 바뀌었으니 home 을 다시 잡고,
    /// 벽·가구에 걸린 로봇은 밖으로 밀어낸다(돈·전적·가구·가르친 뇌는 그대로).
    pub fn resettle(&mut self) {
        for i in 0..self.pets.len() {
            let ([hx, hz], hyaw) = home_point(i);
            let p = &mut self.pets[i];
            p.home_x = hx;
            p.home_z = hz;
            p.home_yaw = hyaw;
            if p.at_home {
                p.pos = [hx, 0.0, hz];
                p.target = [hx, 0.0, hz];
            }
            layout::push_out(&mut p.pos);
        }
    }

    pub fn save(&self) -> std::io::Result<bool> {
        match &self.dir {
            Some(d) => {
                let bytes = store::encode_world(self);
                store::atomic_write(&d.join(WORLD_FILE), &bytes)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn reset(&mut self) {
        let dir = self.dir.clone();
        *self = World::new();
        self.dir = dir;
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_file(d.join(WORLD_FILE));
            let _ = std::fs::remove_file(d.join(format!(".{}.tmp", WORLD_FILE)));
        }
    }

    pub fn pet(&self, i: usize) -> &Pet {
        &self.pets[i.min(ACTOR_COUNT - 1)]
    }

    /// 마을 전체 자산(집·장비 값 포함).
    pub fn total_worth(&self) -> i64 {
        self.pets.iter().map(|p| p.wallet.worth()).sum()
    }

    /// 마을 전체 현금 — 사고팔아도 이 합은 변하지 않는다(돈이 새지 않는지 검사용).
    pub fn total_money(&self) -> i64 {
        // 현금 + 예금 − 대출 + 공장 금고 + 은행 자본 — 사고팔고 빌려도 이 합은 그대로다.
        let cash: i64 = self.pets.iter().map(|p| p.wallet.money).sum();
        let dep: i64 = self.pets.iter().map(|p| p.wallet.deposit).sum();
        let loan: i64 = self.pets.iter().map(|p| p.wallet.loan).sum();
        cash + dep - loan + self.factory_vault + self.bank_capital
    }

    /// 가장 부유한 로봇과 그 자산.
    pub fn richest(&self) -> (usize, i64) {
        let mut best = 0;
        let mut worth = -1;
        for p in &self.pets {
            if p.wallet.worth() > worth {
                worth = p.wallet.worth();
                best = p.id;
            }
        }
        (best, worth)
    }

    /// 지금 가장 신난(기쁨 계열 확률이 큰) 펫
    pub fn happiest(&self) -> usize {
        const POSITIVE: [usize; 8] = [0, 1, 2, 3, 4, 6, 7, 8];
        let mut best = 0;
        let mut best_score = -1.0f32;
        for p in &self.pets {
            let mut s = 0.0f32;
            for &e in &POSITIVE {
                for v in 0..VARIANT_COUNT {
                    s += p.mood[e * VARIANT_COUNT + v];
                }
            }
            if s > best_score {
                best_score = s;
                best = p.id;
            }
        }
        best
    }

    pub fn summary(&self) -> String {
        let h = self.happiest();
        let (rich, worth) = self.richest();
        let race = match &self.race {
            Some(r) if r.phase == Phase::Done => format!(" · 방금 {} 승", self.pets[r.racer(r.winner.unwrap_or(0) as usize)].name),
            Some(_) => " · 트랙 내기 중".to_string(),
            None if self.night() => " · 밤이라 모두 자는 중".to_string(),
            None => String::new(),
        };
        format!(
            "{}마리 생활 중 · 가장 신난 펫: {} · 1위 {} {}{}",
            self.pets.len(),
            self.pets[h].name,
            self.pets[rich].name,
            econ::short_money(worth),
            race
        )
    }

    // ------------------------------------------------------------ 반응

    /// 말을 듣고 10마리가 각자 성향대로 반응한다. 반환값은 반응한 펫 수.
    pub fn hear(&mut self, brain: &PetBrain, text: &str) -> usize {
        let mut ns = 0u64;
        let probs = brain.predict(text, &mut ns);
        let sums = emotion_sums(&probs);
        let x = encode(text);
        let prior = teacher::variant_prior(&x);
        let needle = crate::encoder::normalize(text);
        // 가르친 문장을 떠올린다 — 똑같은 말은 물론, 충분히 비슷한 말이어도.
        let recall = |list: &[(String, u16)]| -> Option<(usize, f32, String)> {
            let mut best: Option<(usize, f32, String)> = None;
            for (t, id) in list {
                let sim = if *t == needle { 1.0 } else { similarity(t, &needle) };
                if sim >= RECALL_SIMILARITY && best.as_ref().map(|b| sim > b.1).unwrap_or(true) {
                    best = Some((*id as usize, sim, t.clone()));
                }
            }
            best
        };
        let shared = recall(brain.taught());
        let target_override = self
            .pets
            .iter()
            .map(|p| recall(&p.learned))
            .collect::<Vec<_>>();

        let mut heard = Heard {
            text: text.to_string(),
            cues: explain_cues(text),
            top: Vec::new(),
            recalled: None,
        };
        let mut ranked_top: Vec<(usize, f32)> = sums.iter().copied().enumerate().collect();
        ranked_top.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        heard.top = ranked_top.into_iter().take(3).collect();
        if let Some((_, sim, t)) = &shared {
            heard.recalled = Some((t.clone(), *sim, None));
        }

        for i in 0..self.pets.len() {
            let own = target_override[i].clone();
            let pick = own.clone().or_else(|| shared.clone());
            let pet = &mut self.pets[i];
            if let Some((id, sim, taught)) = pick {
                // 직접 가르친(또는 모두에게 가르친) 반응을 따른다. 비슷한 말이면 조금 덜 확신한다.
                pet.state_id = id as u16;
                pet.confidence = if sim >= 0.999 { 0.97 } else { 0.55 + 0.4 * sim };
                let mut one = [0.0f32; OUT];
                one[id] = 1.0;
                blend(&mut pet.mood, &one, 0.45 * sim.max(0.6));
                pet.hint = if sim >= 0.999 {
                    format!("{}에게 배운 반응이에요", pet.name)
                } else {
                    format!("{}는 배운 말 '{}'이 떠올랐어요", pet.name, taught)
                };
                if own.is_some() && heard.recalled.is_none() {
                    heard.recalled = Some((taught, sim, Some(i)));
                }
                continue;
            }

            // 성향은 '말이 닿는 범위' 안에서만 고른다 — 신경망이 그럴듯하다고 본
            // 상위 8감정 중에서 성향이 끌리는 쪽으로. 그래야 기쁜 말에 위로가 튀지 않는다.
            let mut ranked: Vec<(usize, f32)> = sums.iter().copied().enumerate().collect();
            ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let cutoff = ranked
                .get(EMOTION_COUNT.min(8) - 1)
                .map(|(_, p)| *p)
                .unwrap_or(0.0);
            let mut biased = [0.0f32; EMOTION_COUNT];
            let mut total = 0.0f32;
            for e in 0..EMOTION_COUNT {
                if sums[e] + 1e-9 < cutoff {
                    continue;
                }
                biased[e] = (sums[e] + 0.0005).powf(0.20) * pet.bias[e].powf(1.4);
                total += biased[e];
            }
            if total <= 0.0 {
                for e in 0..EMOTION_COUNT {
                    biased[e] = (sums[e] + 0.0005).powf(0.20) * pet.bias[e].powf(1.4);
                    total += biased[e];
                }
            }
            if total <= 0.0 {
                continue;
            }
            let mut best_e = 0;
            for e in 1..EMOTION_COUNT {
                if biased[e] > biased[best_e] {
                    best_e = e;
                }
            }
            // 강도는 문장 단서 + 이 펫의 기분을 함께 본다.
            let mut best_v = 1;
            let mut best_score = -1.0f32;
            for v in 0..VARIANT_COUNT {
                let score = biased[best_e] * prior[v] + 0.25 * pet.mood[best_e * VARIANT_COUNT + v];
                if score > best_score {
                    best_score = score;
                    best_v = v;
                }
            }
            let id = best_e * VARIANT_COUNT + best_v;
            pet.state_id = id as u16;
            pet.confidence = (biased[best_e] / total).clamp(0.0, 1.0);

            let mut one = [0.0f32; OUT];
            one[id] = 0.7;
            for v in 0..VARIANT_COUNT {
                one[best_e * VARIANT_COUNT + v] += 0.3 / VARIANT_COUNT as f32;
            }
            blend(&mut pet.mood, &one, 0.28);
            pet.hint = format!("{}는 {}예요", pet.name, state(id).name);
        }
        self.heard = Some(heard);
        self.save().ok();
        self.pets.len()
    }

    /// 특정 펫(또는 전체)에게 감정을 가르친다.
    pub fn teach(&mut self, brain: &mut PetBrain, text: &str, pet: Option<usize>, state_id: usize) -> usize {
        let id = state_id.min(STATE_COUNT - 1) as u16;
        let needle = crate::encoder::normalize(text);
        match pet {
            Some(i) if i < ACTOR_COUNT => {
                let p = &mut self.pets[i];
                if let Some(slot) = p.learned.iter_mut().find(|(t, _)| *t == needle) {
                    slot.1 = id;
                } else {
                    p.learned.push((needle, id));
                    if p.learned.len() > 64 {
                        p.learned.remove(0);
                    }
                }
                p.state_id = id;
                p.confidence = 0.97;
                let mut one = [0.0f32; OUT];
                one[id as usize] = 1.0;
                blend(&mut p.mood, &one, 0.5);
                p.hint = format!("{}에게 직접 가르쳤어요", p.name);
                id as usize
            }
            _ => {
                brain.learn_reaction(text, id as usize);
                for p in self.pets.iter_mut() {
                    let mut one = [0.0f32; OUT];
                    one[id as usize] = 1.0;
                    blend(&mut p.mood, &one, 0.35);
                    p.state_id = id;
                    p.confidence = 0.9;
                    p.hint = format!("모두에게 가르친 반응이에요");
                }
                id as usize
            }
        }
    }

    // ------------------------------------------------------------ 생활 틱

    /// dt초 동안의 생활(이동·에너지·상호작용·경제)을 진행한다.
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 600.0);
        if dt <= 0.0 {
            return;
        }
        self.clock += dt;
        self.tick += 1;

        self.end_talks();
        let before: Vec<[f32; 3]> = self.pets.iter().map(|p| p.pos).collect();
        for i in 0..self.pets.len() {
            if !self.talking(i) {
                self.walk(i, dt);
            }
        }
        self.separate();
        for i in 0..self.pets.len() {
            if !self.pets[i].at_home && !self.racing(i) {
                avoid(&mut self.pets[i].pos);
            }
        }
        // 한 틱 사이에 벽을 지나갔다면 그 틱은 되돌린다 — 어떤 경우에도 벽을 뚫지 않는다.
        for i in 0..self.pets.len() {
            let b = before[i];
            let c = self.pets[i].pos;
            if b != c && layout::segment_blocked(b[0], b[2], c[0], c[2]) {
                self.pets[i].pos = b;
                self.pets[i].vel = [0.0; 3];
            }
        }
        self.interact();
        self.economy(dt);
        self.face_partners();
        self.drift(dt);
    }

    /// 지금 트랙 내기에 끼어 있는가(제안을 받아들인 뒤부터 결과가 끝날 때까지).
    pub fn racing(&self, i: usize) -> bool {
        self.race.as_ref().map(|r| invited(r, i)).unwrap_or(false)
    }

    /// 이 로봇이 지금 신호 대화 중인가.
    pub fn talking(&self, i: usize) -> bool {
        self.talks.iter().any(|t| t.from == i || t.to == i)
    }

    /// 이 로봇의 지금 대화(있으면).
    pub fn talk_of(&self, i: usize) -> Option<&Exchange> {
        self.talks.iter().find(|t| t.from == i || t.to == i)
    }

    /// 끝난 대화를 걷어 내고, 남은 대화의 두 로봇을 마주 보게 고정한다.
    fn end_talks(&mut self) {
        let now = self.clock;
        let before = self.talks.len();
        self.talks.retain(|t| t.until > now);
        if self.talks.len() != before {
            // 대화가 끝나면 잠시 뒤 다시 걸어간다.
            for p in self.pets.iter_mut() {
                p.vel = [0.0; 3];
            }
        }
        self.face_partners();
    }

    /// 대화 중인 두 로봇이 서로를 향해 몸을 돌리고, 그 자리에 멈춰 서게 한다.
    fn face_partners(&mut self) {
        let pairs: Vec<(usize, usize)> = self.talks.iter().map(|t| (t.from, t.to)).collect();
        for (a, b) in pairs {
            if a >= self.pets.len() || b >= self.pets.len() {
                continue;
            }
            let pa = self.pets[a].pos;
            let pb = self.pets[b].pos;
            let angle = (pb[2] - pa[2]).atan2(pb[0] - pa[0]);
            // yaw = 방향각 + 90도 (걸을 때와 같은 규약). 서로 반대 방향을 본다.
            let ya = angle + std::f32::consts::FRAC_PI_2;
            let yb = ya + std::f32::consts::PI;
            for (i, yaw) in [(a, ya), (b, yb)] {
                let p = &mut self.pets[i];
                p.yaw = yaw;
                p.target = p.pos;
                p.vel = [0.0; 3];
            }
        }
    }

    fn walk(&mut self, i: usize, dt: f32) {
        let clock = self.clock;

        // ---- 1:1 내기 — 두 주자는 트랙이 데리고 간다.
        let race_hint = self
            .race
            .as_ref()
            .and_then(|r| r.slot_of(i).map(|slot| (slot, r.phase, r.progress[slot].min(1.0))));
        if let Some((slot, phase, progress)) = race_hint {
            let p = &mut self.pets[i];
            let lane = if slot == 0 { 1.0 } else { -1.0 };
            match phase {
                Phase::Run | Phase::Done => {
                    let (x, z) = econ::track_point(progress, lane);
                    p.pos[0] = x;
                    p.pos[2] = z;
                    p.pos[1] = ((clock * 5.2 + i as f32).sin().abs()) * 0.06;
                    p.yaw = econ::track_yaw(progress);
                    p.target = [x, 0.0, z];
                    p.vel = [0.0; 3];
                    p.energy = (p.energy - dt * 0.0012).clamp(0.0, 1.0);
                    p.hint = format!("{}는 트랙을 달리는 중이에요", p.name);
                }
                Phase::Call => {
                    let (sx, sz) = econ::start_point(slot);
                    let name = p.name;
                    // 트랙이 마을 바깥을 두르니 출발선까지는 뛰어간다.
                    if step_toward(p, sx, sz, 2.6, dt) {
                        p.hint = format!("{}는 출발선에 섰어요", name);
                    } else {
                        p.hint = format!("{}는 트랙으로 달려가는 중이에요", name);
                    }
                    p.energy = (p.energy - dt * 0.0008).clamp(0.0, 1.0);
                }
            }
            return;
        }

        // ---- 하는 일(상점 들르기·알바)이 있으면 그 자리로 간다.
        match self.pets[i].mode {
            Mode::ToShop => {
                let shop = self.pets[i].errand.map(|e| e.shop()).unwrap_or(0);
                let (tx, tz) = layout::shop_counter(shop);
                // 계산대 앞에 줄을 선다 — 로봇마다 설 자리를 조금씩 달리해 서로 밀어내지 않게.
                let k = (i % 4) as f32;
                let (tx, tz) = (tx + (k - 1.5) * 0.42, tz + ((i % 2) as f32 - 0.5) * 0.55);
                let name = self.pets[i].name;
                let speed = (DESIGNS[i].speed + 0.55).min(1.3);
                let waited_out = self.pets[i].mode_until > 0.0 && clock > self.pets[i].mode_until;
                if step_toward(&mut self.pets[i], tx, tz, speed, dt) || waited_out {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Shop;
                    p.mode_until = clock + 1.6;
                    p.hint = format!("{}는 {} 앞에 섰어요", name, SHOPS[shop].name);
                } else {
                    self.pets[i].hint = format!("{}는 {}에 가는 중이에요", name, SHOPS[shop].name);
                }
                return;
            }
            Mode::Shop => {
                let errand = self.pets[i].errand;
                let shop = errand.map(|e| e.shop()).unwrap_or(0);
                let (cx, cz) = layout::shop_center(shop);
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.pos[1] = ((clock * 1.6 + i as f32).sin().abs()) * 0.015;
                // 가게 쪽을 바라본다.
                p.yaw = (cz - p.pos[2]).atan2(cx - p.pos[0]) + std::f32::consts::FRAC_PI_2;
                if errand == Some(Purchase::Charge) {
                    // 충전소 — 서 있는 동안 배터리가 빠르게 찬다. 가득 차면 값을 치른다.
                    p.energy = (p.energy + dt * 0.065).min(1.0);
                    p.mode_until = if p.energy >= 0.96 { clock } else { clock + 1.0 };
                    p.hint = format!("{}는 충전 중이에요 ⚡ {}%", p.name, (p.energy * 100.0) as i32);
                }
                return;
            }
            Mode::ToJob(kind) => {
                let (tx, tz) = job_point(kind, i);
                let name = self.pets[i].name;
                if step_toward(&mut self.pets[i], tx, tz, 1.2, dt) {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Job(kind);
                    p.mode_until = clock + 5.0;
                    p.hint = format!("{}는 {} 중이에요", name, job_name(kind));
                } else {
                    self.pets[i].hint = format!("{}는 {}하러 가는 중이에요", name, job_name(kind));
                }
                return;
            }
            Mode::Job(_) => {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.pos[1] = ((clock * 2.4 + i as f32).sin().abs()) * 0.03;
                return;
            }
            Mode::ToBank => {
                let (tx, tz) = layout::bank_queue(i % 4);
                let name = self.pets[i].name;
                if step_toward(&mut self.pets[i], tx, tz, 1.3, dt) {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Bank;
                    p.mode_until = clock + 1.6;
                    p.hint = format!("{}는 은행 창구에 섰어요", name);
                } else {
                    self.pets[i].hint = format!("{}는 마을 은행에 가는 중이에요", name);
                }
                return;
            }
            Mode::Bank => {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                let (px, pz) = layout::bank_post();
                p.yaw = (pz - p.pos[2]).atan2(px - p.pos[0]) + std::f32::consts::FRAC_PI_2;
                p.pos[1] = ((clock * 1.8 + i as f32).sin().abs()) * 0.015;
                return;
            }
            Mode::Idle => {}
        }

        // ---- 역할 로봇도 기운이 떨어지면 남쪽 단지 집으로 돌아가 쉰다.
        if self.pets[i].role != "villager" && !self.pets[i].at_home && (self.pets[i].energy < 0.3 || self.pets[i].homebound) {
            let (hx, hz) = (self.pets[i].home_x, self.pets[i].home_z);
            let d = ((hx - self.pets[i].pos[0]).powi(2) + (hz - self.pets[i].pos[2]).powi(2)).sqrt();
            let name = self.pets[i].name;
            if d < 0.4 {
                let p = &mut self.pets[i];
                p.at_home = true;
                p.home_since = clock;
                p.homebound = false;
                p.pos = [hx, 0.0, hz];
                p.target = [hx, 0.0, hz];
                p.vel = [0.0; 3];
                p.yaw = p.home_yaw;
                p.stay_until = clock + 22.0;
                p.hint = format!("{}는 단지 집에 들어가 쉬어요", name);
            } else {
                step_toward(&mut self.pets[i], hx, hz, 1.5, dt);
                self.pets[i].hint = format!("{}는 단지 집으로 가는 중이에요", name);
                return;
            }
        }

        // ---- 심판·상인·은행장은 자기 자리를 지킨다.
        if self.pets[i].role != "villager" && !self.pets[i].at_home {
            let (tx, tz, face) = match post_point(i) {
                Some((p, yaw)) => (p[0], p[1], yaw),
                None => (self.pets[i].home_x, self.pets[i].home_z, self.pets[i].home_yaw),
            };
            let name = self.pets[i].name;
            if step_toward(&mut self.pets[i], tx, tz, 1.6, dt) {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.pos[1] = ((clock * 1.2 + i as f32).sin().abs()) * 0.012;
                p.yaw = face;
                p.energy = (p.energy + dt * 0.01).min(1.0);
                p.hint = format!("{}는 {} 자리를 지키는 중이에요", name, p.personality);
            } else {
                self.pets[i].hint = format!("{}는 제자리로 돌아가는 중이에요", name);
            }
            return;
        }

        // ---- 자기 보금자리에서 쉬는 중: 그 자리에 머물며 에너지를 채운다.
        if self.pets[i].at_home {
            let (since, energy) = {
                let p = &mut self.pets[i];
                p.pos[0] = p.home_x;
                p.pos[2] = p.home_z;
                p.pos[1] = (self.clock * 1.1).sin().abs() * 0.012;
                p.target = [p.home_x, 0.0, p.home_z];
                p.vel = [0.0; 3];
                p.yaw = p.home_yaw;
                // 침대가 있으면 더 빨리 쉰다.
                let rate = if p.wallet.has(0) { 0.028 } else { 0.018 };
                p.energy = (p.energy + dt * rate).min(1.0);
                (self.clock - p.home_since, p.energy)
            };
            // 기운이 차거나(놀러 온 거면 머물 시간이 지나면) 다시 마을로 나온다.
            let stay = self.pets[i].stay_until;
            if since > 10.0 && self.clock >= stay && (energy >= 0.9 || since > 75.0) {
                let target = self.pick_target(i);
                let name = self.pets[i].name;
                let p = &mut self.pets[i];
                p.at_home = false;
                p.target = target;
                p.energy = energy.min(0.98);
                // 쉬고 났으니 평온한 기분으로 — 다시 곧바로 집으로 돌아가지 않게.
                set_state(p, 11 * VARIANT_COUNT + 1, 0.6);
                p.hint = format!("{}는 기운을 차려 마을로 나왔어요", name);
                self.push_log(i, i, format!("{}가 보금자리에서 나와 놀러 나왔어요", name));
            } else {
                let (_, label) = home_activity(&self.pets[i], false, self.clock);
                let name = self.pets[i].name;
                self.pets[i].hint = format!("{}는 보금자리에서 {}이에요", name, label);
            }
            return;
        }

        let mut energy = (self.pets[i].energy - dt * 0.0016).clamp(0.0, 1.0);
        let (hx, hz, hpos) = (self.pets[i].home_x, self.pets[i].home_z, self.pets[i].pos);
        // 집에 가기로 했거나(쉬러·놀러·손님 맞으러) 혼자 있고 싶은 기분이거나, 배터리가 바닥이면 집으로.
        if energy < 0.12 {
            self.pets[i].homebound = true;
        }
        let homebound = self.pets[i].homebound;
        let wants_home = homebound || solo_mood(dominant(&self.pets[i].mood));
        let hdx = hx - hpos[0];
        let hdz = hz - hpos[2];
        let home_dist = (hdx * hdx + hdz * hdz).sqrt();
        if wants_home {
            if home_dist < 0.3 {
                let name = self.pets[i].name;
                let p = &mut self.pets[i];
                p.at_home = true;
                p.home_since = self.clock;
                p.pos = [hx, 0.0, hz];
                p.target = [hx, 0.0, hz];
                p.vel = [0.0; 3];
                p.yaw = p.home_yaw;
                p.energy = energy.max(0.1);
                p.homebound = false;
                // 지쳐서 온 거면 기운이 찰 때까지, 놀러 온 거면 잠깐 머문다.
                let rest = energy < 0.5;
                if p.stay_until < self.clock {
                    p.stay_until = self.clock + if rest { 10.0 } else { 35.0 + (i as f32 * 7.3) % 30.0 };
                }
                p.hint = format!("{}는 보금자리에 들어왔어요", name);
                self.push_log(
                    i,
                    i,
                    if rest {
                        format!("{}가 지쳐서 집에 들어가 쉬어요", name)
                    } else {
                        format!("{}가 집에 들러 시간을 보내요", name)
                    },
                );
                return;
            }
            self.pets[i].target = [hx, 0.0, hz];
            self.pets[i].hint = format!("{}는 보금자리로 돌아가는 중이에요", self.pets[i].name);
        } else if let Some(k) = self.cheer_slot(i) {
            // 응원 투자를 건 로봇은 트랙 관중석으로 가서 본다.
            let (sx, sz) = layout::stand_point(k);
            self.pets[i].target = [sx, 0.0, sz];
            self.pets[i].hint = format!("{}는 관중석에서 응원하는 중이에요", self.pets[i].name);
        }
        energy = self.pets[i].energy;
        let tired = energy < 0.18;
        // 마을이 넓어진 만큼 조금 더 빨리 걷는다. 응원하러·집에 갈 때는 서두른다.
        let hurry = wants_home || self.cheer_slot(i).is_some();
        let speed = (DESIGNS[i].speed * 1.35 + if hurry { 0.45 } else { 0.0 }) * if tired { 0.55 } else { 1.0 };

        let pos = self.pets[i].pos;
        let target = self.pets[i].target;
        let dx = target[0] - pos[0];
        let dz = target[2] - pos[2];
        let dist = (dx * dx + dz * dz).sqrt();
        if dist < 0.18 && !wants_home && self.cheer_slot(i).is_none() {
            let next = self.pick_target(i);
            self.pets[i].target = next;
        }

        let target = self.pets[i].target;
        let dx = target[0] - pos[0];
        let dz = target[2] - pos[2];
        let dist = (dx * dx + dz * dz).sqrt();
        let pet = &mut self.pets[i];
        if dist >= 0.18 {
            // 구역을 넘어가야 하면 길목(포탈)을 먼저 거친다.
            step_toward(pet, target[0], target[2], speed, dt);
        } else {
            pet.vel = [0.0; 3];
        }
        // 통통 튀는 높이(감정의 바운스에 비례)
        let b = state(pet.state_id as usize).motion.bounce;
        pet.pos[1] = ((self.clock * (1.4 + b * 2.2) + i as f32).sin().abs()) * (0.02 + 0.06 * b);
        // 분수·나무·집·놀이터 기구와 겹치지 않게 밀어낸다.
        avoid(&mut pet.pos);
        pet.energy = energy;
    }

    /// 공원·분수·벤치·놀이터·산책로·상가 구경·다른 로봇 곁 중 한 곳을 새 목표로 고른다.
    fn pick_target(&mut self, i: usize) -> [f32; 3] {
        let roll = self.rng.f32();
        if roll < 0.18 {
            let other = VILLAGER_IDS[self.rng.below(VILLAGER_COUNT)];
            if other != i && !self.pets[other].at_home {
                let base = self.pets[other].pos;
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let r = self.rng.range(0.95, 1.4);
                return [base[0] + a.cos() * r, 0.0, base[2] + a.sin() * r];
            }
        }
        if roll < 0.32 {
            // 놀이터 모래판 — 기구를 피한 자리
            let s = layout::PLAY_SPOTS[self.rng.below(layout::PLAY_SPOTS.len())];
            let (x, z) = playground_world(s.0, s.1);
            return [x, 0.0, z];
        }
        if roll < 0.46 {
            // 분수 광장 둘레
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = self.rng.range(1.95, 3.4);
            return [a.sin() * r, 0.0, a.cos() * r];
        }
        if roll < 0.58 {
            // 벤치 앞
            let benches = &layout::scenery().benches;
            let (x, z, _) = benches[self.rng.below(benches.len())];
            let r = (x * x + z * z).sqrt().max(1e-3);
            let k = if r < PARK_RADIUS { (r - 0.75) / r } else { (r - 0.75) / r };
            return [x * k, 0.0, z * k];
        }
        if roll < 0.70 {
            // 산책로 한 바퀴
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            return [a.sin() * layout::WALKWAY_RADIUS, 0.0, a.cos() * layout::WALKWAY_RADIUS];
        }
        if roll < 0.80 {
            // 상가 거리 구경 — 진열창 앞
            let k = self.rng.below(SHOP_COUNT);
            let (cx, cz) = layout::shop_counter(k);
            return [cx - self.rng.range(0.4, 1.6), 0.0, cz + self.rng.range(-0.9, 0.9)];
        }
        if roll < 0.84 && i < PET_COUNT && self.pets[i].role == "villager" {
            // 가끔 자기 집에 들러 TV·피아노·요리 같은 일을 한다.
            self.pets[i].homebound = true;
            let (x, z) = (self.pets[i].home_x, self.pets[i].home_z);
            return [x, 0.0, z];
        }
        if roll < 0.88 {
            // 친한 로봇 집 앞마당에 놀러 간다
            let mut best = (0usize, -1.0f32);
            for j in 0..PET_COUNT {
                if j != i && self.pets[i].affinity[j] > best.1 {
                    best = (j, self.pets[i].affinity[j]);
                }
            }
            let (x, z) = layout::house_stand(best.0);
            let (cx, cz) = (x * 0.94, z * 0.94);
            return [cx, 0.0, cz];
        }
        // 공원 잔디
        let a = self.rng.range(0.0, std::f32::consts::TAU);
        let r = self.rng.range(3.4, PARK_RADIUS + 0.6);
        [a.sin() * r, 0.0, a.cos() * r]
    }

    /// 이 로봇이 지금 경기에 응원 투자를 걸었다면 관중석 자리 번호.
    pub fn cheer_slot(&self, i: usize) -> Option<usize> {
        let race = self.race.as_ref()?;
        if race.phase == Phase::Done && race.t > 5.0 {
            return None;
        }
        race.bets.iter().position(|b| b.who == i)
    }

    fn push_log(&mut self, a: usize, b: usize, text: String) {
        self.log.push(LogEntry {
            tick: self.tick,
            a,
            b,
            text,
        });
        if self.log.len() > 120 {
            self.log.remove(0);
        }
    }

    /// 서로 겹치지 않게 살짝 밀어낸다(집에서 쉬는 로봇·트랙을 달리는 로봇은 그 자리에).
    fn separate(&mut self) {
        for a in 0..self.pets.len() {
            for b in a + 1..self.pets.len() {
                if self.pets[a].at_home || self.pets[b].at_home {
                    continue;
                }
                if self.racing(a) || self.racing(b) {
                    continue;
                }
                let dx = self.pets[b].pos[0] - self.pets[a].pos[0];
                let dz = self.pets[b].pos[2] - self.pets[a].pos[2];
                let d2 = dx * dx + dz * dz;
                if d2 > 0.0001 && d2 < 1.0 {
                    let d = d2.sqrt();
                    let push = (1.0 - d) * 0.5;
                    let ux = dx / d;
                    let uz = dz / d;
                    // 서로 밀어낼 때도 벽을 뚫지 않는다(벽으로 밀리면 그 자리에 머문다).
                    layout::slide_step(&mut self.pets[a].pos, -ux * push, -uz * push);
                    layout::slide_step(&mut self.pets[b].pos, ux * push, uz * push);
                }
            }
        }
    }

    fn interact(&mut self) {
        let now = self.tick;
        for a in 0..self.pets.len() {
            for b in a + 1..self.pets.len() {
                // 집에서 쉬는 로봇·트랙을 달리는 로봇에게는 말을 걸지 않는다.
                if self.pets[a].at_home || self.pets[b].at_home {
                    continue;
                }
                if self.racing(a) || self.racing(b) {
                    continue;
                }
                if self.pets[a].mode.busy() || self.pets[b].mode.busy() {
                    continue;
                }
                if self.talking(a) || self.talking(b) {
                    continue;
                }
                if self.meet[a][b] != 0 && now.saturating_sub(self.meet[a][b]) < 6 {
                    continue;
                }
                let dx = self.pets[b].pos[0] - self.pets[a].pos[0];
                let dz = self.pets[b].pos[2] - self.pets[a].pos[2];
                if dx * dx + dz * dz > MEET_DISTANCE * MEET_DISTANCE {
                    continue;
                }
                if self.rng.f32() > 0.75 {
                    continue;
                }
                self.meet[a][b] = now;
                self.meet[b][a] = now;
                self.meet_once(a, b);
            }
        }
    }

    pub(crate) fn meet_once(&mut self, a: usize, b: usize) {
        // ---- 만나서 먼저 "트랙 내기 한 판 할래?" 를 꺼낼 수 있다.
        if self.try_race_proposal(a, b) {
            return;
        }
        let ea = dominant(&self.pets[a].mood);
        let eb = dominant(&self.pets[b].mood);
        let sad = |e: usize| matches!(e, 21 | 22 | 23 | 24 | 25 | 29);
        let caring = |e: usize| matches!(e, 2 | 3 | 5 | 21);
        let lively = |e: usize| matches!(e, 0 | 6 | 7 | 8);
        let angry = |e: usize| matches!(e, 24 | 25 | 26 | 28);

        // 누가 누구에게 무엇을 하는지 정한다.
        let (from, to, kind) = if caring(ea) && sad(eb) {
            (a, b, "comfort")
        } else if caring(eb) && sad(ea) {
            (b, a, "comfort")
        } else if lively(ea) && !lively(eb) {
            (a, b, "spread_joy")
        } else if lively(eb) && !lively(ea) {
            (b, a, "spread_joy")
        } else if angry(ea) && angry(eb) {
            (a, b, "friction")
        } else {
            (a, b, "greet")
        };

        // ---- 로봇 신호 언어: 보낸 쪽이 자기 감정·에너지를 짧은 기계 신호로 부호화한다.
        let from_emotion = dominant(&self.pets[from].mood);
        let hint = match kind {
            "comfort" => Some("comfort"),
            "spread_joy" => Some("joy"),
            "friction" => Some("bump"),
            _ => None, // 인사는 보낸 로봇의 지금 감정 신호를 그대로 쓴다.
        };
        let sig = signals::encode(from_emotion, self.pets[from].energy, hint);

        // ---- 받은 쪽은 자기 성향 가중치로 해독한다. 사이가 가까울수록 보낸 뜻대로.
        let affinity = self.pets[to].affinity[from];
        let roll = self.rng.f32();
        let pick = self.rng.f32();
        let decoded = signals::decode(&sig, &self.pets[to].bias, affinity, roll, pick);
        let heard_clearly = decoded == signals::signal_emotion(sig.kind);
        let rk = signals::reply_kind(decoded, heard_clearly, self.rng.f32());
        let reply = signals::encode(decoded, self.pets[to].energy, Some(rk));

        // 해독한 감정이 그대로 (조금씩) 옮는다 — 소리 없이도 얼굴이 바뀐다.
        let variant = ((reply.tone * 2.4) as usize).min(VARIANT_COUNT - 1);
        if kind != "friction" {
            set_state(
                &mut self.pets[to],
                decoded * VARIANT_COUNT + variant,
                0.55,
            );
            // 답신이 보낸 쪽에도 살짝 되돌아온다(쌍방 전염).
            let mut echo = [0.0f32; OUT];
            let back = ((sig.tone * 2.4) as usize).min(VARIANT_COUNT - 1);
            echo[decoded * VARIANT_COUNT + back] = 0.55;
            for v in 0..VARIANT_COUNT {
                echo[decoded * VARIANT_COUNT + v] += 0.45 / VARIANT_COUNT as f32;
            }
            blend(&mut self.pets[from].mood, &echo, 0.10);
        }

        self.pets[to].hint = format!(
            "{}에게서 '{}' 신호를 받았어요",
            self.pets[from].name, sig.code
        );
        self.pets[from].hint = format!(
            "{}에게 '{}' 신호를 보냈어요",
            self.pets[to].name, sig.code
        );

        let text = match kind {
            "comfort" => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] + 0.09).min(1.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] + 0.12).min(1.0);
                format!(
                    "{}{} {}{} 토닥여 줬어요",
                    self.pets[from].name,
                    subject_particle(self.pets[from].name),
                    self.pets[to].name,
                    object_particle(self.pets[to].name)
                )
            }
            "spread_joy" => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] + 0.05).min(1.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] + 0.05).min(1.0);
                format!(
                    "{}의 신남이 {}에게 옮았어요",
                    self.pets[from].name, self.pets[to].name
                )
            }
            "friction" => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] - 0.06).max(0.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] - 0.06).max(0.0);
                format!(
                    "{}와 {}{} 살짝 부딪혔어요",
                    self.pets[from].name,
                    self.pets[to].name,
                    subject_particle(self.pets[to].name)
                )
            }
            _ => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] + 0.03).min(1.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] + 0.03).min(1.0);
                format!(
                    "{}와 {}{} 코를 마주 대고 인사했어요",
                    self.pets[from].name,
                    self.pets[to].name,
                    subject_particle(self.pets[to].name)
                )
            }
        };
        let text = format!("{text} · 신호 '{}'", sig.code);

        self.log.push(LogEntry {
            tick: self.tick,
            a: from,
            b: to,
            text,
        });
        if self.log.len() > 120 {
            self.log.remove(0);
        }

        // ---- 마주 선 채로 몇 초 동안 신호를 주고받는 장면을 남긴다.
        self.talk_seq += 1;
        let span = 3.6 + 0.18 * sig.len as f32;
        self.talks.push(Exchange {
            from,
            to,
            kind,
            signal: sig,
            reply,
            decoded,
            started: self.clock,
            until: self.clock + span,
            seq: self.talk_seq,
        });
        if self.talks.len() > MAX_TALKS {
            self.talks.remove(0);
        }
        self.face_partners();
    }

    // ------------------------------------------------------------ 경제 순환

    /// 만난 두 로봇이 트랙 내기를 꺼내는지 — 꺼내서 실제로 시작됐으면 true.
    ///
    /// 제안은 성격이 정하고(활발·장난형은 자주), 받는 쪽은 순수 Rust 판단으로
    /// 체력·잔고·최근 승률·친밀도를 보고 `수락 / 거절` 을 스스로 고른다. 밤에는 경기가 없다.
    pub(crate) fn try_race_proposal(&mut self, a: usize, b: usize) -> bool {
        if self.race.is_some() || self.clock < self.race_cool || self.night() {
            return false;
        }
        if !is_villager(a) || !is_villager(b) {
            return false;
        }
        if self.pets[a].mode.busy() || self.pets[b].mode.busy() {
            return false;
        }
        let stake = econ::stake_for(self.pets[a].wallet.money.min(self.pets[b].wallet.money));
        if stake < econ::STAKE_MIN {
            return false; // 잃어도 생활이 무너지지 않는 만큼만 — 넉넉하지 않으면 내기 없음
        }
        for i in [a, b] {
            if self.pets[i].energy < 0.3 || self.pets[i].wallet.money < stake + econ::RESERVE {
                return false;
            }
        }

        let (prop, other) = if self.rng.f32() < 0.5 { (a, b) } else { (b, a) };
        let urge = econ::race_urge(self.pets[prop].key);
        if self.rng.f32() > 0.45 * urge {
            return false;
        }

        let score = econ::accept_score(
            self.pets[other].wallet.win_rate(),
            self.pets[prop].wallet.win_rate(),
            self.pets[other].energy,
            self.pets[other].wallet.money,
            stake,
            self.pets[other].affinity[prop],
            self.pets[other].key,
        );
        let accepted = self.rng.f32() < score;

        let prop_name = self.pets[prop].name;
        let other_name = self.pets[other].name;
        self.push_log(
            prop,
            other,
            format!(
                "{}: 마을 한 바퀴 트랙 내기 할래? (판돈 {})",
                prop_name,
                econ::short_money(stake)
            ),
        );
        if !accepted {
            self.push_log(
                other,
                prop,
                format!("{}: 지금은 좀… 다음에 하자", other_name),
            );
            self.pets[other].hint = format!("{}는 내기 제안을 정중히 거절했어요", other_name);
            self.race_cool = self.clock + 5.0;
            return false;
        }

        // ---- 두 주자의 달리기 성향 — 처음 속도·체력·막판 스퍼트.
        let mut runners = [econ::Race::new(0, 0, 0, 0, 0).runners[0]; 2];
        for (slot, id) in [(0usize, a), (1usize, b)] {
            let (r1, r2, r3) = (self.rng.f32(), self.rng.f32(), self.rng.f32());
            runners[slot] = econ::make_runner(
                DESIGNS[id].speed,
                self.pets[id].wallet.gear,
                self.pets[id].energy,
                self.pets[id].key,
                r1,
                r2,
                r3,
            );
        }
        let speed = [runners[0].base, runners[1].base];
        let bets = self.decide_cheers(a, b, speed);
        self.race_seq += 1;
        let mut race = Race::new(
            self.race_seq,
            a,
            b,
            stake,
            if prop == a { 0 } else { 1 },
        );
        race.runners = runners;
        race.speed = speed;
        race.bets = bets;
        race.note = format!("{} vs {}", self.pets[a].name, self.pets[b].name);
        let cheer_line = if race.bets.is_empty() {
            String::new()
        } else {
            let total: i64 = race.bets.iter().map(|c| c.amount).sum();
            format!(
                " · 관전 {}마리가 응원 {}를 걸었어요",
                race.bets.len(),
                econ::short_money(total)
            )
        };
        self.push_log(
            other,
            prop,
            format!(
                "{}: 콜! 둘이 트랙으로 달려가요 (판돈 {}){}",
                other_name,
                econ::short_money(stake),
                cheer_line
            ),
        );
        for i in [a, b] {
            let p = &mut self.pets[i];
            p.mode = Mode::Idle;
            p.errand = None;
            p.at_home = false;
            p.hint = format!("{}는 트랙 내기를 하러 가요", p.name);
        }
        self.race = Some(race);
        true
    }

    /// 관전 로봇들의 응원 투자 — 이길 것 같은 쪽에 소액을 건다.
    fn decide_cheers(&mut self, a: usize, b: usize, speed: [f32; 2]) -> Vec<Cheer> {
        let mut bets = Vec::new();
        for i in VILLAGER_IDS {
            if i == a || i == b {
                continue;
            }
            let (money, aff, key, busy, home) = {
                let p = &self.pets[i];
                (
                    p.wallet.money,
                    p.affinity[a].max(p.affinity[b]),
                    p.key,
                    p.mode.busy(),
                    p.at_home,
                )
            };
            if busy || home || money < econ::CHEER_MIN * 4 {
                continue;
            }
            let urge = 0.35 + aff * 0.4 + econ::race_urge(key) * 0.3;
            let noise_a = self.rng.range(-0.3, 0.3);
            let noise_b = self.rng.range(-0.3, 0.3);
            if self.rng.f32() > urge * 0.55 {
                continue;
            }
            let fa = econ::form_score(speed[0], self.pets[a].wallet.win_rate(), noise_a);
            let fb = econ::form_score(speed[1], self.pets[b].wallet.win_rate(), noise_b);
            let on = if fa >= fb { 0u8 } else { 1u8 };
            bets.push(Cheer {
                who: i,
                on,
                amount: econ::cheer_for(money),
            });
        }
        bets
    }

    /// 경제 틱 — 경기 진행, 상가 심부름, 알바, 새 일거리 판단.
    /// 경제 틱 — 경기 진행, 상가 심부름, 알바, 은행, 배당, 새 일거리 판단.
    fn economy(&mut self, dt: f32) {
        if let Some(mut race) = self.race.take() {
            // 결과를 보여 주는 시간이 끝나면 경기를 놓아 준다.
            if self.advance_race(&mut race, dt) {
                self.race = Some(race);
            }
        }

        // ---- 협동조합 환류·복지(자주) · 배당 · 은행 예금 이자 (닫힌 경제 안에서 옮겨진다)
        if self.clock >= self.next_welfare_at {
            self.next_welfare_at = self.clock + 25.0;
            self.reflux_hoards();
            self.pay_welfare();
        }
        if self.clock >= self.next_dividend_at {
            self.next_dividend_at = self.clock + 70.0;
            self.pay_dividend();
        }
        if self.clock >= self.next_interest_at {
            self.next_interest_at = self.clock + 300.0;
            self.pay_interest();
        }

        // ---- 하던 일 마무리
        for i in 0..ACTOR_COUNT {
            match self.pets[i].mode {
                Mode::Shop if self.clock >= self.pets[i].mode_until => self.finish_shopping(i),
                Mode::Job(kind) if self.clock >= self.pets[i].mode_until => self.finish_job(i, kind),
                Mode::Bank if self.clock >= self.pets[i].mode_until => self.finish_bank(i),
                _ => {}
            }
        }

        // ---- 새 일거리: 알바가 급하면 알바부터, 아니면 은행·상가에 들를까 판단한다.
        if self.night() {
            return;
        }
        let chance = dt.min(6.0);
        for i in VILLAGER_IDS {
            let (busy, money, key, job_ready, shop_ready, energy, at_home) = {
                let p = &self.pets[i];
                (
                    p.mode.busy(),
                    p.wallet.money,
                    p.key,
                    p.job_ready,
                    p.shop_ready,
                    p.energy,
                    p.at_home,
                )
            };
            if busy || self.racing(i) || self.talking(i) || self.cheer_slot(i).is_some() {
                continue;
            }
            if econ::needs_job(money) && self.clock >= job_ready && !at_home {
                self.start_job(i);
                continue;
            }
            // ---- 지쳤다 — 집에서 쉬기 · 마트에서 먹기 · 충전소에서 충전 중 하나를 스스로 고른다.
            let homebound = self.pets[i].homebound;
            if homebound {
                continue; // 집에 가는 길이면 쇼핑·은행에 들르지 않는다
            }
            if !at_home && !homebound && energy < 0.38 {
                let p = &self.pets[i];
                let d_home = ((p.home_x - p.pos[0]).powi(2) + (p.home_z - p.pos[2]).powi(2)).sqrt();
                let (sx, sz) = layout::shop_counter(3);
                let d_shop = ((sx - p.pos[0]).powi(2) + (sz - p.pos[2]).powi(2)).sqrt();
                let noise = [self.rng.f32(), self.rng.f32(), self.rng.f32()];
                let wallet = p.wallet;
                let way = econ::plan_recovery(&wallet, key, d_home, d_shop, noise);
                let name = self.pets[i].name;
                let pet = &mut self.pets[i];
                match way {
                    Recover::Home => pet.homebound = true,
                    Recover::Food => {
                        pet.mode = Mode::ToShop;
                        pet.mode_until = self.clock + 60.0;
                        pet.errand = Some(econ::plan_snack(&wallet, energy).unwrap_or(Purchase::Food(2)));
                    }
                    Recover::Charge => {
                        pet.mode = Mode::ToShop;
                        pet.mode_until = self.clock + 60.0;
                        pet.errand = Some(Purchase::Charge);
                    }
                }
                pet.hint = format!("{}는 배터리가 부족해서 {}를 골랐어요", name, way.label());
                self.push_log(i, i, format!("{}: 기운 {}% — {}를 하러 가요", name, (energy * 100.0) as i32, way.label()));
                continue;
            }
            if at_home || self.clock < shop_ready {
                continue;
            }
            let wallet = self.pets[i].wallet;
            // ---- 더 벌고 싶은 로봇은 스스로 공장·상점 알바에 나선다.
            //      금고에 품삯을 줄 돈이 없으면 일감을 만들지 않는다(허공에서 돈을 찍지 않는다).
            if self.clock >= job_ready
                && econ::wants_side_job(wallet.money, energy, key, self.rng.f32(), chance)
                && self.can_pay_wage()
            {
                self.start_side_job(i);
                continue;
            }
            // ---- 은행 — 남는 돈은 예금하고, 집·장비 값이 모자라면 대출, 빚이 있으면 상환.
            if self.rng.f32() < 0.01 * chance {
                let op = if let Some(amount) = econ::plan_repay(&wallet) {
                    Some(BankOp::Repay(amount))
                } else if let Some(amount) = econ::plan_loan(&wallet, econ::RESERVE) {
                    Some(BankOp::Borrow(amount))
                } else {
                    econ::plan_deposit(&wallet).map(BankOp::Deposit)
                };
                if let Some(op) = op {
                    let name = self.pets[i].name;
                    let label = match op {
                        BankOp::Deposit(_) => "예금",
                        BankOp::Borrow(_) => "대출",
                        BankOp::Repay(_) => "상환",
                    };
                    let pet = &mut self.pets[i];
                    pet.mode = Mode::ToBank;
                    pet.bank_op = Some(op);
                    pet.errand = None;
                    pet.hint = format!("{}는 마을 은행에 {}하러 가요", name, label);
                    continue;
                }
            }
            let hungry = if key == "hungry" { 1.8 } else { 1.0 };
            let errand = if let Some(p) = econ::plan_snack(&wallet, energy)
                .filter(|_| self.rng.f32() < 0.014 * hungry * chance)
            {
                Some(p)
            } else if let Some(p) = econ::plan_purchase(&wallet, econ::RESERVE)
                .filter(|_| self.rng.f32() < 0.006 * econ::shop_urge(key) * chance)
            {
                Some(p)
            } else if let Some(p) = econ::plan_hobby(&wallet, i)
                .filter(|_| self.rng.f32() < 0.004 * econ::home_urge(key) * chance)
            {
                Some(p)
            } else {
                econ::plan_drink(&wallet, i).filter(|_| self.rng.f32() < 0.0025 * econ::cafe_urge(key) * chance)
            };
            if let Some(p) = errand {
                let name = self.pets[i].name;
                let pet = &mut self.pets[i];
                pet.mode = Mode::ToShop;
                pet.mode_until = self.clock + 60.0;
                pet.errand = Some(p);
                pet.at_home = false;
                pet.hint = format!("{}는 {}에서 '{}'을 살 생각이에요", name, SHOPS[p.shop()].name, p.name());
            }
        }
    }

    /// 협동조합 배당 — 금고가 차면 **열다섯 마리 모두**에게 똑같이 나눈다.
    fn pay_dividend(&mut self) {
        // 이미 출발한 알바의 품삯과 복지 몫(생활비가 모자란 로봇)을 빼 두고 남는 돈만 배당한다.
        let welfare_need: i64 = (0..ACTOR_COUNT)
            .map(|i| econ::welfare_gap(self.pets[i].wallet.money))
            .sum();
        let cushion = self.wages_in_flight() + welfare_need + econ::RESERVE * 3;
        let receivers = ACTOR_COUNT;
        let Some((per, total)) = econ::dividend(self.factory_vault - cushion, receivers) else {
            return;
        };
        self.factory_vault -= total;
        self.dividends_paid += total;
        for i in 0..receivers {
            let name = self.pets[i].name;
            self.pets[i].wallet.money += per;
            self.record(DealKind::Dividend, i, BANKER, None, "협동조합 배당".to_string(), per);
            // 배당이 들어오면 기분이 좋아진다 — 풍요가 표정으로 보인다.
            if per >= econ::RESERVE / 2 {
                set_state(&mut self.pets[i], 7 * VARIANT_COUNT + 1, 0.45);
                self.pets[i].hint = format!("{}는 협동조합 배당 {}을 받아 신났어요", name, econ::short_money(per));
            }
        }
        self.push_log(
            MERCHANT,
            MERCHANT,
            format!(
                "협동조합 배당! 공장 금고에서 {}마리에게 각 {}을 나눴어요",
                receivers,
                econ::short_money(per)
            ),
        );
    }

    /// 상인·심판·은행에 `FLOAT` 넘게 쌓인 돈을 협동조합 금고로 되돌린다.
    ///
    /// 상인은 장사 밑천을, 심판은 트랙 유지비를, 은행은 예금 이자 재원을 남기고
    /// 나머지는 마을 모두의 배당·복지로 순환한다.
    fn reflux_hoards(&mut self) {
        for (id, cap, item) in [
            (MERCHANT, econ::MERCHANT_FLOAT, "상인 수입 환류"),
            (REFEREE, econ::REFEREE_FLOAT, "심판 수수료 환류"),
            (BANKER, econ::BANK_FLOAT, "은행 이익 환류"),
        ] {
            let back = econ::reflux(self.pets[id].wallet.money, cap);
            if back <= 0 {
                continue;
            }
            self.pets[id].wallet.money -= back;
            self.factory_vault += back;
            self.welfare_in += back;
            self.record(DealKind::Welfare, id, id, None, item.to_string(), -back);
        }
        // 은행 자기자본도 같은 선을 넘으면 금고로 돌린다.
        let back = econ::reflux(self.bank_capital, econ::BANK_FLOAT);
        if back > 0 {
            self.bank_capital -= back;
            self.factory_vault += back;
            self.welfare_in += back;
        }
    }

    /// 복지 — 현금이 `WELFARE_FLOOR` 아래로 떨어진 마을 로봇을 금고에서 채워 준다.
    fn pay_welfare(&mut self) {
        for i in 0..ACTOR_COUNT {
            let gap = econ::welfare_gap(self.pets[i].wallet.money);
            if gap <= 0 || self.factory_vault - gap < econ::RESERVE {
                continue;
            }
            self.factory_vault -= gap;
            self.welfare_out += gap;
            self.pets[i].wallet.money += gap;
            let name = self.pets[i].name;
            self.record(DealKind::Welfare, i, MERCHANT, None, "마을 복지".to_string(), gap);
            set_state(&mut self.pets[i], 20 * VARIANT_COUNT + 1, 0.45);
            self.pets[i].hint = format!("{}는 마을 복지로 {}을 받았어요", name, econ::short_money(gap));
        }
    }

    /// 예금 이자 — 은행 자기자본에서 낸다(자본이 모자라면 그만큼만).
    fn pay_interest(&mut self) {
        let mut paid = 0i64;
        for i in VILLAGER_IDS {
            if self.pets[i].wallet.deposit <= 0 {
                continue;
            }
            let want = econ::deposit_interest(self.pets[i].wallet.deposit, econ::DEPOSIT_RATE_BPS);
            let give = want.min(self.bank_capital).max(0);
            if give <= 0 {
                break;
            }
            self.bank_capital -= give;
            self.bank_interest += give;
            self.pets[i].wallet.deposit += give;
            // 예금 한도를 넘는 몫(이자로 불어난 돈)은 현금으로 돌려 마을에 다시 풀린다.
            let over = (self.pets[i].wallet.deposit - econ::DEPOSIT_MAX).max(0);
            if over > 0 {
                self.pets[i].wallet.deposit -= over;
                self.pets[i].wallet.money += over;
            }
            paid += give;
            self.record(DealKind::Interest, i, BANKER, None, "예금 이자".to_string(), give);
        }
        if paid > 0 {
            let name = self.pets[BANKER].name;
            self.push_log(
                BANKER,
                BANKER,
                format!("은행장 {}: 예금 이자 {}을 지급했어요", name, econ::short_money(paid)),
            );
        }
    }

    fn start_job(&mut self, i: usize) {
        let roll = self.rng.f32();
        let job = econ::pick_job(roll, &self.vaults());
        let kind = job.as_u8();
        let name = self.pets[i].name;
        let money = self.pets[i].wallet.money;
        let p = &mut self.pets[i];
        p.mode = Mode::ToJob(kind);
        p.errand = None;
        p.at_home = false;
        p.hint = format!("{}는 {}를 하러 가요", name, job.name());
        self.push_log(
            i,
            i,
            format!(
                "{}가 잔고 {}라 {}를 시작했어요",
                name,
                econ::short_money(money),
                job.name()
            ),
        );
    }

    /// 더 벌고 싶은 로봇이 스스로 나서는 알바 — 공장 생산 라인이나 상점 계산대.
    fn start_side_job(&mut self, i: usize) {
        let job = if self.pets[i].key == "hungry" || self.rng.f32() < 0.5 {
            Job::ShopHelp
        } else {
            Job::Factory
        };
        let name = self.pets[i].name;
        let p = &mut self.pets[i];
        p.mode = Mode::ToJob(job.as_u8());
        p.errand = None;
        p.at_home = false;
        p.hint = format!("{}는 더 벌려고 {}에 나서요", name, job.name());
        self.push_log(i, i, format!("{}: {} — 품삯 {} 더 벌자", name, job.name(), econ::short_money(job.pay())));
    }

    /// 마을 금고 네 곳의 잔고.
    pub fn vaults(&self) -> econ::Vaults {
        econ::Vaults {
            referee: self.pets[REFEREE].wallet.money,
            merchant: self.pets[MERCHANT].wallet.money,
            factory: self.factory_vault,
            bank: self.bank_capital,
        }
    }

    /// 지금 마을 금고 중 어느 곳이든 품삯을 줄 수 있는가 — 지원금(새 돈) 없이 일감을 낼 수 있는지.
    fn can_pay_wage(&self) -> bool {
        let need = self.wages_in_flight() + econ::SIDE_JOB_PAY + econ::RESERVE;
        self.factory_vault >= need
            || self.pets[MERCHANT].wallet.money >= need
            || self.pets[REFEREE].wallet.money >= need
    }

    /// 아직 마치지 못한 알바들의 품삯 합계 — 금고에서 나갈 돈을 미리 잡아 둔다.
    fn wages_in_flight(&self) -> i64 {
        let mut sum = 0;
        for p in &self.pets {
            if let Mode::ToJob(kind) | Mode::Job(kind) = p.mode {
                sum += Job::from_u8(kind).pay();
            }
        }
        sum
    }

    /// 알바 품삯 — 고용주 지갑에서 나온다. 모두 바닥일 때만 마을 지원금.
    fn finish_job(&mut self, i: usize, kind: u8) {
        let job = Job::from_u8(kind);
        let pay = job.pay();
        let payer = econ::wage_payer(job, &self.vaults());
        let employer = match payer {
            Payer::Referee => Some(REFEREE),
            Payer::Merchant => Some(MERCHANT),
            // 공장 금고·은행 자기자본은 지갑이 아니라 금고에서 낸다.
            Payer::Factory | Payer::Bank | Payer::Support => None,
        };
        match payer {
            Payer::Factory => {
                self.factory_vault -= pay;
                self.factory_wages += pay;
            }
            // 은행 품삯은 은행 자기자본에서 나간다(은행장 지갑을 마이너스로 만들지 않는다).
            Payer::Bank => self.bank_capital -= pay,
            Payer::Support => self.support_total += pay,
            _ => {
                if let Some(e) = employer {
                    self.pets[e].wallet.money -= pay;
                }
            }
        }
        let name = self.pets[i].name;
        {
            let p = &mut self.pets[i];
            p.wallet.money += pay;
            p.wallet.jobs += 1;
            p.mode = Mode::Idle;
            p.job_ready = self.clock + 7.0;
            p.hint = format!("{}는 {}로 {}을 벌었어요", name, job.name(), econ::short_money(pay));
            set_state(p, 7 * VARIANT_COUNT + 1, 0.55);
        }
        let money = self.pets[i].wallet.money;
        let from = match payer {
            Payer::Factory => "협동조합 공장 금고에서".to_string(),
            Payer::Bank => "마을 은행에서".to_string(),
            Payer::Support => "마을 지원금으로".to_string(),
            _ => match employer {
                Some(e) => format!("{}에게서", self.pets[e].name),
                None => "마을 지원금으로".to_string(),
            },
        };
        let (kind_deal, other) = match payer {
            Payer::Support => (DealKind::Support, i),
            Payer::Factory => (DealKind::Job, i),
            Payer::Bank => (DealKind::Job, BANKER),
            _ => (DealKind::Job, employer.unwrap_or(i)),
        };
        self.record(kind_deal, i, other, None, job.name().to_string(), pay);
        self.push_log(
            i,
            other,
            format!(
                "{}가 {} {} 품삯 {}을 받았어요 · 잔고 {}",
                name,
                job.name(),
                from,
                econ::short_money(pay),
                econ::short_money(money)
            ),
        );
    }

    /// 은행 창구에서 예금·대출·상환을 마친다.
    fn finish_bank(&mut self, i: usize) {
        let op = self.pets[i].bank_op.take();
        self.pets[i].mode = Mode::Idle;
        let name = self.pets[i].name;
        let Some(op) = op else {
            return;
        };
        let (kind, item, amount) = match op {
            BankOp::Deposit(want) => {
                let give = want.min(self.pets[i].wallet.money).max(0);
                self.pets[i].wallet.money -= give;
                self.pets[i].wallet.deposit += give;
                self.pets[i].hint = format!("{}는 은행에 {}을 예금했어요", name, econ::short_money(give));
                (DealKind::Deposit, "예금".to_string(), -give)
            }
            BankOp::Borrow(want) => {
                let give = want.min(econ::LOAN_MAX - self.pets[i].wallet.loan).max(0);
                self.pets[i].wallet.money += give;
                self.pets[i].wallet.loan += give;
                self.bank_loans += give;
                self.pets[i].hint = format!("{}는 은행에서 {}을 빌렸어요", name, econ::short_money(give));
                (DealKind::Loan, "대출".to_string(), give)
            }
            BankOp::Repay(want) => {
                let loan = self.pets[i].wallet.loan;
                // 현금이 모자라면 예금을 깨서 갚는다(이자까지 내고도 생활비는 남긴다).
                let cash = self.pets[i].wallet.money + self.pets[i].wallet.deposit;
                let cap = ((cash - econ::RESERVE * 2).max(0) * 10_000 / (10_000 + econ::LOAN_RATE_BPS)).max(0);
                let principal = want.min(loan).min(cap).max(0);
                let interest = (econ::loan_due_share(loan, principal) - principal).max(0);
                let pay = principal + interest;
                let from_cash = pay.min(self.pets[i].wallet.money);
                self.pets[i].wallet.money -= from_cash;
                let from_deposit = pay - from_cash;
                self.pets[i].wallet.deposit = (self.pets[i].wallet.deposit - from_deposit).max(0);
                self.pets[i].wallet.loan -= principal;
                self.bank_capital += interest;
                self.pets[i].hint = format!(
                    "{}는 은행 빚 {}을 갚았어요 (이자 {})",
                    name,
                    econ::short_money(principal),
                    econ::short_money(interest)
                );
                (DealKind::Loan, "대출 상환".to_string(), -pay)
            }
        };
        let balance = self.pets[i].wallet.money;
        self.record(kind, i, BANKER, None, item.clone(), amount);
        let _ = balance;
        self.push_log(i, BANKER, format!("{}: {} · {}", name, item, self.pets[i].hint));
    }

    /// 상가 구매 — 상인 매출이 쌓이고, 로봇의 장비·집·가구가 늘거나 기운·기분이 찬다.
    fn finish_shopping(&mut self, i: usize) {
        let errand = self.pets[i].errand.take();
        self.pets[i].mode = Mode::Idle;
        let Some(purchase) = errand else {
            self.pets[i].shop_ready = self.clock + 30.0;
            return;
        };
        // 가게 앞에 오는 사이 사정이 바뀌었으면(돈이 줄었거나 이미 샀거나) 그냥 돌아간다.
        let w = self.pets[i].wallet;
        let still = match purchase {
            Purchase::Gear(g) => g == w.gear + 1 && w.money - purchase.price() >= econ::RESERVE,
            Purchase::House(h) => h == w.house + 1 && w.money - purchase.price() >= econ::RESERVE,
            Purchase::Furniture(f) => !w.has(f as usize) && w.room_left() > 0 && w.money - purchase.price() >= econ::RESERVE,
            Purchase::Food(_) | Purchase::Drink(_) | Purchase::Hobby(_) | Purchase::Charge => {
                w.money >= purchase.price()
            }
        };
        let name = self.pets[i].name;
        let shop = purchase.shop();
        if !still {
            self.pets[i].shop_ready = self.clock + 20.0;
            self.pets[i].hint = format!("{}는 {}에서 구경만 하고 나왔어요", name, SHOPS[shop].name);
            return;
        }
        let price = purchase.price();
        {
            let w = &mut self.pets[i].wallet;
            w.money -= price;
            purchase.apply(w);
        }
        // 판매 대금은 상인 수수료(18%)와 협동조합 공장 금고(82%)로 나뉜다.
        let (fee, vault_share) = econ::factory_split(price);
        self.pets[MERCHANT].wallet.money += fee;
        self.merchant_fees += fee;
        self.factory_vault += vault_share;
        self.factory_sales += vault_share;
        self.shop_revenue += price;
        self.shop_visits += 1;
        self.shop_books[shop].revenue += price;
        self.shop_books[shop].sales += 1;

        let p = &mut self.pets[i];
        p.energy = (p.energy + purchase.energy()).min(1.0);
        let big = matches!(purchase, Purchase::Gear(_) | Purchase::House(_) | Purchase::Furniture(_));
        p.shop_ready = self.clock + if big { 45.0 + self.rng.range(0.0, 90.0) } else { 25.0 + self.rng.range(0.0, 40.0) };
        match purchase {
            // 집을 올리면 뿌듯함, 먹으면 기쁨, 카페에서는 평온
            Purchase::House(_) => set_state(p, 4 * VARIANT_COUNT + 3, 0.75),
            Purchase::Food(_) => set_state(p, 0 * VARIANT_COUNT + 2, 0.6),
            Purchase::Drink(_) => set_state(p, 11 * VARIANT_COUNT + 2, 0.6),
            Purchase::Charge => set_state(p, 20 * VARIANT_COUNT + 2, 0.65),
            Purchase::Hobby(_) => set_state(p, 6 * VARIANT_COUNT + 2, 0.66),
            _ => set_state(p, 7 * VARIANT_COUNT + 2, 0.62),
        }
        p.hint = format!("{}는 {}에서 '{}'을 샀어요", name, SHOPS[shop].name, purchase.name());
        self.record(DealKind::Buy, i, MERCHANT, Some(shop as u8), purchase.name().to_string(), -price);
        let extra = match purchase {
            Purchase::House(h) => format!(" — 집이 {}으로 바뀌었어요!", econ::HOUSE_NAMES[(h - 1) as usize]),
            _ => String::new(),
        };
        self.push_log(
            i,
            MERCHANT,
            format!(
                "{}가 {}에서 '{}'을 샀어요 · {}{}",
                name,
                SHOPS[shop].name,
                purchase.name(),
                econ::short_money(price),
                extra
            ),
        );
    }

    /// 경기 한 판의 단계를 진행한다. 계속 볼 경기면 true, 끝났으면 false.
    fn advance_race(&mut self, race: &mut Race, dt: f32) -> bool {
        let a_name = self.pets[race.a].name;
        let b_name = self.pets[race.b].name;
        match race.phase {
            Phase::Call => {
                race.t += dt;
                let (ax, az) = econ::start_point(0);
                let (bx, bz) = econ::start_point(1);
                let ready = {
                    let pa = self.pets[race.a].pos;
                    let pb = self.pets[race.b].pos;
                    let da = ((pa[0] - ax).powi(2) + (pa[2] - az).powi(2)).sqrt();
                    let db = ((pb[0] - bx).powi(2) + (pb[2] - bz).powi(2)).sqrt();
                    da < 0.65 && db < 0.65
                };
                if ready || race.t > 40.0 {
                    race.phase = Phase::Run;
                    race.t = 0.0;
                    race.note = format!("{} vs {} · 출발!", a_name, b_name);
                    for i in [race.a, race.b] {
                        self.pets[i].hint = format!("{}는 전력으로 달려요", self.pets[i].name);
                    }
                    self.push_log(
                        REFEREE,
                        REFEREE,
                        format!(
                            "심판 {}: 출발! {} vs {} · 마을 한 바퀴 (판돈 {})",
                            self.pets[REFEREE].name,
                            a_name,
                            b_name,
                            econ::short_money(race.stake)
                        ),
                    );
                } else if race.note.is_empty() {
                    race.note = format!("{} vs {}", a_name, b_name);
                }
            }
            Phase::Run => {
                let before_lead = race.lead_changes;
                let before_kick = race.kicked;
                let finished = race.run(dt);
                // 중계 — 역전과 막판 스퍼트
                if race.lead_changes > before_lead {
                    let leader = self.pets[race.racer(race.leader as usize)].name;
                    self.push_log(
                        REFEREE,
                        race.racer(race.leader as usize),
                        format!("중계: 역전! {}가 앞으로 나섰어요 ({}%)", leader, (race.progress[race.leader as usize] * 100.0) as i32),
                    );
                }
                for s in 0..2 {
                    if race.kicked[s] && !before_kick[s] && race.runners[s].kick > 0.08 {
                        let who = self.pets[race.racer(s)].name;
                        self.push_log(REFEREE, race.racer(s), format!("중계: {}의 막판 스퍼트!", who));
                    }
                }
                if finished.is_some() || race.t > 90.0 {
                    let win = finished.unwrap_or(if race.progress[0] >= race.progress[1] { 0 } else { 1 });
                    race.winner = Some(win);
                    self.settle_race(race);
                    race.phase = Phase::Done;
                    race.t = 0.0;
                } else {
                    let (lead, back) = if race.leader == 0 { (0, 1) } else { (1, 0) };
                    let gap = (race.progress[lead] - race.progress[back]) * econ::LAP_LENGTH;
                    race.note = format!(
                        "{} 선두 · {}m 앞섬 · {}%",
                        self.pets[race.racer(lead)].name,
                        gap.round() as i32,
                        (race.progress[lead] * 100.0).min(100.0) as i32
                    );
                }
            }
            Phase::Done => {
                race.t += dt;
                if race.t > 8.0 {
                    self.race_cool = self.clock + 24.0 + self.rng.range(0.0, 30.0);
                    for i in [race.a, race.b] {
                        self.pets[i].mode = Mode::Idle;
                        self.pets[i].target = self.pets[i].pos;
                    }
                    return false;
                }
            }
        }
        true
    }

    /// 심판 정산 — 판돈·응원 배당·수수료를 실제 지갑과 장부에 반영한다.
    fn settle_race(&mut self, race: &mut Race) {
        let win = race.winner.unwrap_or(0);
        let s = econ::settle(race.stake, win, &race.bets);
        let win_id = race.racer(win as usize);
        let lose_id = race.racer(1 - win as usize);

        // 판돈: 둘 다 판돈을 내고, 이긴 쪽이 상금(판돈 - 수수료 - 완주 수당 둘)을 받는다.
        self.pets[win_id].wallet.money += s.prize - s.stake;
        self.pets[lose_id].wallet.money -= s.stake;
        self.pets[REFEREE].wallet.money += s.fee + s.cheer_fee;

        // 완주 수당 — 이겨도 저도 판돈에서 같은 금액을 받는다(마을 금고를 쓰지 않는다).
        let mut paid_finish = 0i64;
        for i in [win_id, lose_id] {
            if s.finish <= 0 {
                continue;
            }
            self.pets[i].wallet.money += s.finish;
            paid_finish += s.finish;
            self.record(DealKind::Race, i, REFEREE, None, "완주 수당".to_string(), s.finish);
        }

        // 응원금: 건 돈을 빼고, 돌려받는 몫을 더한다(파리뮤추얼).
        let mut cheer_total = 0i64;
        let mut net: Vec<(usize, i64)> = Vec::new();
        for bet in &race.bets {
            if bet.who < ACTOR_COUNT {
                self.pets[bet.who].wallet.money -= bet.amount;
                cheer_total += bet.amount;
                net.push((bet.who, -bet.amount));
            }
        }
        let mut winners = 0;
        for (who, amount) in &s.payouts {
            if *who < ACTOR_COUNT {
                self.pets[*who].wallet.money += *amount;
                winners += 1;
                if let Some(slot) = net.iter_mut().find(|(w, _)| w == who) {
                    slot.1 += *amount;
                }
            }
        }

        // 전적
        self.pets[win_id].wallet.races += 1;
        self.pets[win_id].wallet.wins += 1;
        self.pets[lose_id].wallet.races += 1;
        self.races_run += 1;

        let win_name = self.pets[win_id].name;
        let lose_name = self.pets[lose_id].name;

        // 장부
        self.record(DealKind::Race, win_id, lose_id, None, format!("트랙 내기 승 vs {}", lose_name), s.prize - s.stake);
        self.record(DealKind::Race, lose_id, win_id, None, format!("트랙 내기 패 vs {}", win_name), -s.stake);
        self.record(DealKind::Race, REFEREE, win_id, None, "심판 수수료".to_string(), s.fee + s.cheer_fee);
        for (who, amount) in net.into_iter().filter(|(_, a)| *a != 0) {
            let item = if amount >= 0 { format!("{} 응원 적중", win_name) } else { format!("{} 응원 실패", lose_name) };
            self.record(DealKind::Cheer, who, win_id, None, item, amount);
        }

        set_state(&mut self.pets[win_id], 7 * VARIANT_COUNT + 2, 0.7);
        // 완주 수당을 받으므로 진 주자도 마음이 무너지지 않는다 — 시무룩이 아니라 안도.
        set_state(&mut self.pets[lose_id], 20 * VARIANT_COUNT + 2, 0.55);
        self.pets[win_id].hint = format!("{}는 트랙에서 이겼어요!", win_name);
        self.pets[lose_id].hint = format!("{}는 아쉽게 졌어요", lose_name);

        let cheer_line = if race.bets.is_empty() {
            "관전 응원 없음".to_string()
        } else {
            format!(
                "관전 {}명 응원 · 맞힌 {}명 배당 {}",
                race.bets.len(),
                winners,
                econ::short_money(cheer_total - s.cheer_fee)
            )
        };
        let comeback = if race.lead_changes > 0 { format!(" · 역전 {}번", race.lead_changes) } else { String::new() };
        race.note = format!(
            "{} 승! 상금 {} · 수수료 {}{}",
            win_name,
            econ::short_money(s.prize),
            econ::short_money(s.fee),
            comeback
        );
        self.push_log(
            REFEREE,
            win_id,
            format!(
                "심판 {} 판정: {} 승! 상금 {} · 완주 수당 {} · 심판 수수료 {} · {}{}",
                self.pets[REFEREE].name,
                win_name,
                econ::short_money(s.prize),
                econ::short_money(paid_finish),
                econ::short_money(s.fee + s.cheer_fee),
                cheer_line,
                comeback
            ),
        );
    }

    /// 에너지가 떨어지거나 오래 가만히 있으면 감정이 자연스럽게 흐른다.
    fn drift(&mut self, dt: f32) {
        for i in 0..self.pets.len() {
            let e = dominant(&self.pets[i].mood);
            let roll = self.rng.f32();
            if self.pets[i].energy < 0.2 && e != 13 && e != 12 && roll < dt * 0.05 {
                let id = 13 * VARIANT_COUNT + 1;
                set_state(&mut self.pets[i], id, 0.4);
            } else if self.pets[i].energy > 0.8 && matches!(e, 13 | 12) && roll < dt * 0.04 {
                let id = 11 * VARIANT_COUNT + 1;
                set_state(&mut self.pets[i], id, 0.4);
            }
        }
    }

    /// 지난 시간을 한 번에 보정한다(앱 복귀·백그라운드 틱).
    pub fn catch_up(&mut self, seconds: f32) {
        let seconds = seconds.clamp(0.0, 86_400.0);
        if seconds <= 0.0 {
            return;
        }
        // 하루까지도 한 번에 보정한다. 10초 단위로 쪼개되 최대 3000스텝.
        let steps = ((seconds / 10.0).ceil() as usize).clamp(1, 3000);
        let dt = (seconds / steps as f32).clamp(0.05, 60.0);
        for _ in 0..steps {
            self.tick(dt);
        }
    }
}

fn dominant(mood: &[f32; OUT]) -> usize {
    let mut sums = [0.0f32; EMOTION_COUNT];
    for (i, p) in mood.iter().enumerate() {
        sums[i / VARIANT_COUNT] += *p;
    }
    let mut best = 0;
    for e in 1..EMOTION_COUNT {
        if sums[e] > sums[best] {
            best = e;
        }
    }
    best
}

fn blend(mood: &mut [f32; OUT], add: &[f32; OUT], k: f32) {
    for i in 0..OUT {
        mood[i] = mood[i] * (1.0 - k) + add[i] * k;
    }
    let sum: f32 = mood.iter().sum();
    if sum > 0.0 {
        for m in mood.iter_mut() {
            *m /= sum;
        }
    }
}

fn set_state(p: &mut Pet, id: usize, confidence: f32) {
    p.state_id = id.min(STATE_COUNT - 1) as u16;
    p.confidence = confidence;
    let mut one = [0.0f32; OUT];
    one[p.state_id as usize] = 0.8;
    for v in 0..VARIANT_COUNT {
        one[(p.state_id as usize / VARIANT_COUNT) * VARIANT_COUNT + v] += 0.2 / VARIANT_COUNT as f32;
    }
    blend(&mut p.mood, &one, 0.3);
}

/// 받침 유무로 주격 조사를 고른다.
pub fn subject_particle(name: &str) -> &'static str {
    if has_coda(name) {
        "이"
    } else {
        "가"
    }
}

pub fn object_particle(name: &str) -> &'static str {
    if has_coda(name) {
        "을"
    } else {
        "를"
    }
}

fn has_coda(name: &str) -> bool {
    match name.chars().last() {
        Some(c) => {
            let code = c as u32;
            if (0xAC00..=0xD7A3).contains(&code) {
                (code - 0xAC00) % 28 != 0
            } else {
                false
            }
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ten_pets_have_distinct_identity() {
        let w = World::new();
        // 열 마리 + 심판 + 상인
        assert_eq!(w.pets.len(), ACTOR_COUNT);
        let names: HashSet<&str> = w.pets.iter().map(|p| p.name).collect();
        assert_eq!(names.len(), ACTOR_COUNT);
        let colors: HashSet<[u8; 3]> = w.pets.iter().map(|p| p.color).collect();
        assert_eq!(colors.len(), ACTOR_COUNT);
        let traits: HashSet<&str> = w.pets.iter().map(|p| p.personality).collect();
        assert_eq!(traits.len(), ACTOR_COUNT);
        assert_eq!(w.pets[REFEREE].role, "referee");
        assert_eq!(w.pets[MERCHANT].role, "merchant");
    }

    #[test]
    fn personality_changes_the_reaction_to_the_same_words() {
        let brain = PetBrain::in_memory();
        let mut w = World::new();
        w.hear(&brain, "너무 졸려 죽겠어");
        // 잠꾸러기 나나는 졸림, 활발형 루루는 다른 결로 반응한다.
        let nana = &w.pets[4];
        let lulu = &w.pets[1];
        assert_eq!(nana.state_id as usize / VARIANT_COUNT, 13, "{}", state(nana.state_id as usize).name);
        assert_ne!(lulu.state_id as usize / VARIANT_COUNT, 13, "{}", state(lulu.state_id as usize).name);
    }

    #[test]
    fn each_pet_reacts_with_its_own_face() {
        let brain = PetBrain::in_memory();
        let mut w = World::new();
        w.hear(&brain, "그냥 그래");
        let states: HashSet<u16> = w.pets.iter().map(|p| p.state_id).collect();
        assert!(states.len() >= 3, "all pets chose the same state");
    }

    #[test]
    fn walking_stays_inside_the_floor_and_moves() {
        let mut w = World::new();
        let start: Vec<[f32; 3]> = w.pets.iter().map(|p| p.pos).collect();
        for _ in 0..60 {
            w.tick(0.5);
        }
        for (i, p) in w.pets.iter().enumerate() {
            assert!(on_ground(p.pos), "pet {i} escaped: {:?}", p.pos);
            assert!(p.pos[1] >= 0.0);
        }
        let moved = w.pets.iter().zip(start.iter()).filter(|(p, s)| p.pos[0] != s[0]).count();
        assert!(moved >= 6, "only {moved} pets moved");
    }

    #[test]
    fn close_pets_interact_and_build_affinity() {
        let mut w = World::new();
        w.pets[0].pos = [0.0, 0.0, 0.0];
        w.pets[1].pos = [0.2, 0.0, 0.1];
        // 다정형 모모가 슬픈 펫을 만나면 위로한다.
        for _ in 0..8 {
            w.tick(0.5);
            w.pets[0].pos = [0.0, 0.0, 0.0];
            w.pets[1].pos = [0.2, 0.0, 0.1];
        }
        assert!(!w.log.is_empty(), "no interaction logged");
        assert!(w.pets[0].affinity[1] > 0.25);
        assert!(w.log.iter().any(|l| l.text.contains("토닥") || l.text.contains("옮았") || l.text.contains("인사")));
    }

    #[test]
    fn teaching_one_pet_does_not_touch_the_others() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.teach(&mut brain, "블루베리 파이", Some(3), 97);
        assert_eq!(w.pets[3].learned.len(), 1);
        assert!(w.pets[0].learned.is_empty());
        w.hear(&brain, "블루베리 파이");
        assert_eq!(w.pets[3].state_id, 97);
    }

    #[test]
    fn teaching_everyone_reaches_every_pet() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.teach(&mut brain, "우주선이 착륙했어", None, 70);
        assert!(w.pets.iter().all(|p| p.state_id == 70));
        assert_eq!(brain.counts().1, 1);
    }

    #[test]
    fn world_survives_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rustpet-world-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let mut w = World::open(&dir);
            w.pets[2].pos = [0.5, 0.0, -0.5];
            w.pets[2].learned.push(("테스트".to_string(), 70));
            for _ in 0..10 {
                w.tick(0.5);
            }
            w.save().unwrap();
        }
        let w = World::open(&dir);
        assert!(w.tick > 0);
        assert!(w.pets[2].learned.iter().any(|(t, id)| t == "테스트" && *id == 70));
        assert_eq!(w.pets.len(), ACTOR_COUNT);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn particles_follow_korean_final_consonants() {
        assert_eq!(subject_particle("모모"), "가");
        assert_eq!(subject_particle("곰"), "이");
        assert_eq!(object_particle("루루"), "를");
        assert_eq!(object_particle("밥"), "을");
    }

    #[test]
    fn catch_up_covers_a_long_absence() {
        let mut w = World::new();
        w.catch_up(3600.0);
        assert!((w.clock - 3600.0).abs() < 120.0, "clock {}", w.clock);
        w.catch_up(86_400.0);
        assert!(w.clock > 80_000.0, "clock {}", w.clock);
    }

    #[test]
    fn summary_names_a_pet() {
        let w = World::new();
        let s = w.summary();
        assert!(s.contains("마리 생활 중"));
        assert!(s.contains("가장 신난 펫"));
        assert!(w.pets.iter().any(|p| s.contains(p.name)));
    }

    #[test]
    fn meeting_sends_and_answers_a_robot_signal() {
        let mut w = World::new();
        w.pets[0].pos = [0.0, 0.0, 0.0];
        w.pets[1].pos = [0.4, 0.0, 0.0];
        w.pets[0].energy = 0.9;
        w.meet_once(0, 1);
        assert_eq!(w.talks.len(), 1, "one exchange should be running");
        let t = &w.talks[0];
        assert!(
            (t.from == 0 && t.to == 1) || (t.from == 1 && t.to == 0),
            "{} -> {}",
            t.from,
            t.to
        );
        // 보낸 신호와 답신이 둘 다 있다.
        assert!(!t.signal.code.is_empty() && !t.reply.code.is_empty());
        assert_eq!(t.signal.kind, "joy", "{} {}", t.signal.kind, t.kind);
        assert!(t.signal.tone > 0.5, "에너지가 높으면 높은 목소리: {}", t.signal.tone);
        assert!(t.signal.len >= 4);
        assert!(t.until > t.started);
        // 대화 기록에 신호 표기가 남는다.
        let last = w.log.last().expect("log");
        assert!(last.text.contains("신호 '"), "{}", last.text);
        assert!(last.text.contains(t.signal.code), "{}", last.text);
        // 받은 쪽의 얼굴이 해독한 감정으로 바뀐다.
        assert_eq!(
            w.pets[t.to].state_id as usize / VARIANT_COUNT,
            t.decoded
        );
    }

    #[test]
    fn talking_pets_turn_to_face_each_other() {
        let mut w = World::new();
        w.pets[2].pos = [-0.5, 0.0, 0.2];
        w.pets[5].pos = [0.5, 0.0, 0.2];
        w.meet_once(2, 5);
        w.tick(0.2);
        assert!(w.talk_of(2).is_some(), "2번 로봇이 대화 중이어야 한다");
        let facing = |p: &Pet| {
            let a = p.yaw - std::f32::consts::FRAC_PI_2;
            (a.cos(), a.sin())
        };
        let fa = facing(&w.pets[2]);
        let fb = facing(&w.pets[5]);
        let dot = fa.0 * fb.0 + fa.1 * fb.1;
        assert!(dot < -0.9, "서로 마주 봐야 한다: dot {dot}");
        // 둘 다 그 자리에 멈춰 있다.
        assert_eq!(w.pets[2].target, w.pets[2].pos);
        assert_eq!(w.pets[5].target, w.pets[5].pos);
    }

    #[test]
    fn a_signal_exchange_ends_after_a_few_seconds() {
        let mut w = World::new();
        w.pets[3].pos = [3.0, 0.0, -1.5];
        w.pets[4].pos = [3.4, 0.0, -1.5];
        w.meet_once(3, 4);
        let seq = w.talks[0].seq;
        assert_eq!(w.talks.len(), 1);
        // 서로 멀어지면 새 대화 없이 기존 대화만 끝난다.
        w.pets[4].pos = [7.5, 0.0, -1.5];
        w.tick(TALK_SECONDS + 0.5);
        assert!(
            !w.talks
                .iter()
                .any(|t| (t.from == 3 && t.to == 4) || (t.from == 4 && t.to == 3)),
            "멀어진 둘의 대화가 끝나야 한다"
        );
        assert!(w.talks.iter().all(|t| t.seq != seq), "같은 대화가 남아 있다");
    }

    #[test]
    fn ten_homes_sit_in_a_ring_around_the_park() {
        let mut seen: Vec<(i32, i32)> = Vec::new();
        for i in 0..PET_COUNT {
            // 앞마당 자리는 집 고리 안쪽 — 공원 바깥이다.
            let (sx, sz) = layout::house_stand(i);
            let rs = (sx * sx + sz * sz).sqrt();
            assert!((rs - HOUSE_STAND_RADIUS).abs() < 1.2, "{i}번 앞마당 반경 {rs}");
            assert!(rs > PARK_RADIUS + 2.0, "집이 공원 안에 있다");
            // 집 안 쉬는 자리는 8×7 집 안이고, 현관은 마을 가운데를 본다.
            let ([x, z], yaw) = home_point(i);
            let r = (x * x + z * z).sqrt();
            assert!((r - HOUSE_RADIUS).abs() < HOUSE_HALF_D, "{i}번 집 반경 {r}");
            assert!(layout::house_plan(i).inside(x, z), "{i}번 집 안이 아니다");
            // 건물 정면(문)이 마을 가운데를 향한다 — 집 방위 규약.
            let a = home_angle(i);
            let (fx, fz) = (-a.sin(), -a.cos());
            let (cx, cz) = layout::house_center(i);
            let dot = (fx * -cx + fz * -cz) / (cx * cx + cz * cz).sqrt();
            assert!(dot > 0.999, "{i}번 집 현관이 밖을 본다: {dot}");
            // 쉬는 자리에서 현관을 바라본다.
            let door = layout::house_plan(i).door_mid();
            let fx2 = (yaw - std::f32::consts::FRAC_PI_2).cos();
            let fz2 = (yaw - std::f32::consts::FRAC_PI_2).sin();
            let dl = ((door.0 - x).powi(2) + (door.1 - z).powi(2)).sqrt();
            let dot2 = (fx2 * (door.0 - x) + fz2 * (door.1 - z)) / dl;
            assert!(dot2 > 0.99, "{i}번이 현관 쪽을 보지 않는다: {dot2}");
            let key = ((x * 10.0) as i32, (z * 10.0) as i32);
            assert!(!seen.contains(&key), "{i}번 집이 겹친다");
            seen.push(key);
        }
        assert_eq!(seen.len(), PET_COUNT);
        assert_eq!(WORLD_RADIUS, 48.0, "대지가 예전(11.3)보다 훨씬 넓다");
    }

    #[test]
    fn tired_robot_walks_home_and_rests_without_being_disturbed() {
        let mut w = World::new();
        w.pets[0].pos = [w.pets[0].home_x, 0.0, w.pets[0].home_z];
        w.pets[0].energy = 0.12;
        w.tick(0.5);
        assert!(w.pets[0].at_home, "에너지가 바닥이면 집으로 돌아가 쉬어야 한다");
        let start = w.pets[0].energy;
        // 옆에 다른 로봇을 붙여도 집에서 쉬는 로봇에게는 말을 걸지 않는다.
        w.pets[1].pos = [w.pets[0].pos[0] + 0.3, 0.0, w.pets[0].pos[2]];
        for _ in 0..6 {
            w.tick(1.0);
        }
        assert!(w.pets[0].at_home);
        assert!(w.pets[0].energy > start + 0.05, "집에서 에너지가 회복돼야 한다");
        assert!(
            w.talks.iter().all(|t| t.from != 0 && t.to != 0),
            "집에서 쉬는 로봇에게 말이 걸렸다"
        );
        assert!(w.pets[0].hint.contains("보금자리"));
    }

    #[test]
    fn rested_robot_comes_back_out_to_the_village() {
        let mut w = World::new();
        w.pets[2].pos = [w.pets[2].home_x, 0.0, w.pets[2].home_z];
        w.pets[2].energy = 0.1;
        w.tick(0.5);
        assert!(w.pets[2].at_home);
        w.pets[2].energy = 0.99;
        for _ in 0..12 {
            w.tick(1.0);
        }
        assert!(!w.pets[2].at_home, "기운이 차면 다시 나와야 한다");
        assert!(!solo_mood(dominant(&w.pets[2].mood)), "나올 때는 평온한 기분");
        assert!(w.log.iter().any(|l| l.text.contains("놀러 나왔")));
    }

    /// 수천 틱 동안 집·공장·은행을 드나들어도 **벽을 뚫지 않고**, 안팎을 오갈 때는
    /// 반드시 **문 안쪽 폭 안**으로 지나가며, 어느 로봇도 오래 멈춰 서지 않는지.
    #[test]
    fn thousands_of_ticks_go_through_doors_without_crossing_walls() {
        let mut w = World::new();
        let mut prev: Vec<[f32; 3]> = w.pets.iter().map(|p| p.pos).collect();
        let mut entries = 0usize;
        let mut stuck = vec![0usize; w.pets.len()];
        let mut last: Vec<[f32; 3]> = prev.clone();
        let mut path = vec![0.0f32; w.pets.len()];
        for tick in 0..3000usize {
            // 60초마다 하는 일을 바꿔 집·공장·은행을 모두 드나들게 한다.
            if tick % 120 == 0 {
                let round = tick / 120;
                for i in 0..PET_COUNT {
                    let p = &mut w.pets[i];
                    p.at_home = false;
                    p.homebound = false;
                    p.errand = None;
                    p.mode = match (round + i) % 4 {
                        0 => {
                            p.homebound = true;
                            Mode::Idle
                        }
                        1 => Mode::ToJob(3), // 협동조합 공장
                        2 => Mode::ToBank,
                        _ => Mode::ToShop,
                    };
                    if (round + i) % 4 == 3 {
                        p.errand = Some(econ::Purchase::Food((i % 3) as u8));
                    }
                }
            }
            w.tick(0.5);
            for i in 0..w.pets.len() {
                let cur = w.pets[i].pos;
                let (ax, az) = (prev[i][0], prev[i][2]);
                let (bx, bz) = (cur[0], cur[2]);
                assert!(
                    !layout::segment_blocked(ax, az, bx, bz),
                    "{tick}틱 {i}번이 벽을 뚫었다: ({ax:.2},{az:.2}) → ({bx:.2},{bz:.2})"
                );
                for &place in layout::buildings() {
                    let plan = layout::plan_of(place);
                    let before = plan.inside(ax, az);
                    let now = plan.inside(bx, bz);
                    if before != now {
                        entries += 1;
                        // 정말로 벽 두께를 지나 안팎이 바뀐 경우만 본다 — 벽 띠 안에서 경계 상자만 넘은 것은
                        // 벽을 뚫은 것이 아니다(그것은 위의 segment_blocked 검사가 막는다).
                        let (u0, v0) = plan.uv(ax, az);
                        let (u1, v1) = plan.uv(bx, bz);
                        let ring = plan.half_d + plan.wall;
                        let was_out = u0.abs() > ring;
                        let now_out = u1.abs() > ring;
                        // 건물 바깥을 돌아 모서리 쪽을 스친 것도 문 문제가 아니다.
                        let corner = plan.half_w - plan.wall * 1.5;
                        if was_out == now_out || v0.abs() > corner || v1.abs() > corner {
                            continue;
                        }
                        // 벽면(u = ±half_d)을 지나는 바로 그 점의 옆 위치가 문 폭 안이어야 한다.
                        let plane = if u0 >= 0.0 { plan.half_d } else { -plan.half_d };
                        let t = if (u1 - u0).abs() < 1e-6 { 0.0 } else { ((plane - u0) / (u1 - u0)).clamp(0.0, 1.0) };
                        let (mx, mz) = (ax + (bx - ax) * t, az + (bz - az) * t);
                        let (_, v) = plan.uv(mx, mz);
                        // 흐름장 한 칸(0.25m)이 문기둥을 스칠 수 있어 조금 여유를 둔다.
                        assert!(
                            v.abs() < plan.door * 0.5 + 0.22,
                            "{tick}틱 {i}번이 {place:?}의 문이 아닌 곳으로 드나들었다(옆 {v:.2}m) ({ax:.2},{az:.2})→({bx:.2},{bz:.2})"
                        );
                    }
                }
                path[i] += ((bx - ax).powi(2) + (bz - az).powi(2)).sqrt();
                prev[i] = cur;
            }
            if tick % 300 == 299 {
                for i in 0..w.pets.len() {
                    let moved = ((prev[i][0] - last[i][0]).powi(2) + (prev[i][2] - last[i][2]).powi(2)).sqrt();
                    // 마을 로봇만 본다 — 심판·상인·은행장은 제자리에 서서 일하는 것이 정상.
                    let busy_standing = matches!(w.pets[i].mode, Mode::Job(_) | Mode::Shop | Mode::Bank);
                    if i < PET_COUNT && moved < 0.4 && !w.pets[i].at_home && !busy_standing {
                        stuck[i] += 1;
                    }
                    last[i] = prev[i];
                }
            }
        }
        assert!(entries > 60, "건물 출입이 {entries}번뿐");
        assert!(stuck.iter().all(|&s| s <= 3), "오래 멈춰 선 로봇: {stuck:?}");
        assert!(path.iter().filter(|d| **d > 20.0).count() >= 10, "거의 걷지 않았다: {path:?}");
    }

    #[test]
    fn ten_minutes_of_village_life_stays_inside_and_alive() {
        let mut w = World::new();
        let mut rested = 0usize;
        let mut moved = vec![0.0f32; PET_COUNT];
        let start: Vec<[f32; 3]> = w.pets.iter().map(|p| p.pos).collect();
        for _ in 0..600 {
            w.tick(1.0);
            if w.pets.iter().any(|p| p.at_home) {
                rested += 1;
            }
            for (i, p) in w.pets.iter().enumerate() {
                assert!(on_ground(p.pos), "{i}번이 마을 밖으로: {:?}", p.pos);
                // 어떤 집·상점의 몸통 안에도 들어가 있지 않다.
                for (h, r) in layout::scenery().rects.iter().enumerate() {
                    assert!(!layout::inside_rect(p.pos[0], p.pos[2], r), "{i}번이 {h}번 건물 안에 있다");
                }
                if i < PET_COUNT {
                    moved[i] += ((p.pos[0] - start[i][0]).powi(2)
                        + (p.pos[2] - start[i][2]).powi(2))
                        .sqrt();
                }
            }
        }
        assert!(rested > 20, "집에서 쉬는 장면이 {rested}번뿐");
        assert!(
            moved.iter().filter(|d| **d > 1.0).count() >= 6,
            "로봇들이 거의 움직이지 않았다: {moved:?}"
        );
        assert!(!w.log.is_empty(), "교류 로그가 없다");
    }

    #[test]
    fn robots_do_not_walk_through_the_fountain() {
        let mut w = World::new();
        w.pets[5].pos = [0.0, 0.0, 0.0];
        w.pets[5].energy = 0.9;
        w.tick(0.2);
        let r = (w.pets[5].pos[0] * w.pets[5].pos[0] + w.pets[5].pos[2] * w.pets[5].pos[2]).sqrt();
        assert!(r > 1.4, "분수 안으로 들어갔다: {r}");
    }

    #[test]
    fn signals_from_close_pairs_move_emotions() {
        let mut w = World::new();
        let mut starts = 0;
        // 두 로봇을 가까이 놓고 오래 생활시킨다.
        for _ in 0..140 {
            w.pets[0].pos = [0.0, 0.0, 0.0];
            w.pets[1].pos = [0.35, 0.0, 0.0];
            // 알바·은행에 나서지 않게 붙잡아 두고 신호 교류만 본다.
            for i in [0, 1] {
                w.pets[i].mode = Mode::Idle;
                w.pets[i].energy = 0.9;
                w.pets[i].job_ready = 1e9;
                w.pets[i].shop_ready = 1e9;
            }
            w.race_cool = 1e9; // 내기가 끼어들지 않게
            w.tick(0.5);
            if w.log.last().map(|l| l.text.contains("신호 '")).unwrap_or(false) {
                starts += 1;
            }
        }
        assert!(w.pets[0].affinity[1] > 0.25, "친밀도가 쌓여야 한다");
        assert!(starts >= 2, "신호 대화 {}회", starts);
    }

    // ---------------------------------------------------------------- v1.3.0 경제

    /// 내기가 확실히 열리도록 두 로봇의 기운·친밀도를 올리고 제안을 반복한다.
    fn forced_race(w: &mut World) -> bool {
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            w.pets[i].mode = Mode::Idle;
            w.pets[i].at_home = false;
            for j in 0..PET_COUNT {
                w.pets[i].affinity[j] = 0.9;
            }
        }
        for _ in 0..400 {
            w.race_cool = 0.0;
            if w.try_race_proposal(1, 5) {
                return true;
            }
        }
        false
    }

    #[test]
    fn every_robot_starts_with_ten_million_won() {
        let w = World::new();
        for p in w.pets.iter().take(PET_COUNT) {
            assert_eq!(p.wallet.money, 10_000_000, "{}", p.name);
            assert_eq!(p.role, "villager");
            assert_eq!(p.wallet.house, 1);
            assert_eq!(p.wallet.gear, 0);
            assert_eq!(p.wallet.house_name(), "텐트");
        }
        let ref_bot = &w.pets[REFEREE];
        let shop_bot = &w.pets[MERCHANT];
        assert_eq!(ref_bot.role, "referee");
        assert_eq!(shop_bot.role, "merchant");
        assert!(ref_bot.wallet.money > 0 && shop_bot.wallet.money > 0);
        // 심판·상인·은행장은 남쪽 단지 집에 살고, 일할 때는 자기 자리로 간다.
        let (rx, rz) = layout::district_rest(0);
        assert!((ref_bot.home_x - rx).abs() < 1e-4 && (ref_bot.home_z - rz).abs() < 1e-4);
        let (sx, sz) = layout::district_rest(1);
        assert!((shop_bot.home_x - sx).abs() < 1e-4 && (shop_bot.home_z - sz).abs() < 1e-4);
        assert_eq!(w.pets[BANKER].role, "banker");
        assert_eq!(w.pets[BANKER].wallet.money, econ::BANK_START);
        assert_eq!(w.pets[RESIDENT_A].role, "villager");
        assert_eq!(w.pets[RESIDENT_A].name, "보람");
        assert_eq!(w.pets[RESIDENT_B].name, "솔이");
        // 새 이웃도 단지 집에서 시작한다.
        assert!(w.pets[RESIDENT_A].at_home);
        assert!((w.pets[RESIDENT_A].home_z - layout::district_rest(3).1).abs() < 1e-3);
        assert!(w.pets[REFEREE].role == "referee");
        assert_eq!(w.pets.len(), 15);
        assert_eq!(w.pets.iter().filter(|p| p.role == "villager").count(), VILLAGER_COUNT);
        assert!(w.total_worth() >= 100_000_000);
    }

    #[test]
    fn a_challenge_is_accepted_and_the_referee_settles_the_pot() {
        let mut w = World::new();
        // 완주 수당은 마을 금고에서 — 심판 지갑은 수수료만 받는다.
        w.factory_vault = 2_000_000;
        assert!(forced_race(&mut w), "내기가 받아들여져야 한다");
        let race = w.race.clone().expect("race");
        let (a, b) = (race.a, race.b);
        let stake = race.stake;
        assert!(stake >= econ::STAKE_MIN);
        let before = [w.pets[a].wallet.money, w.pets[b].wallet.money];
        let ref_before = w.pets[REFEREE].wallet.money;
        let total_before = w.total_money();

        // 트랙으로 걸어가 달리고, 심판이 판정할 때까지
        let mut guard = 0;
        while w.race.as_ref().map(|r| r.phase) != Some(Phase::Done) {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 1200, "경기가 끝나지 않았다");
        }
        let done = w.race.clone().expect("race");
        let win = done.winner.expect("winner") as usize;
        let win_id = done.racer(win);
        let lose_id = done.racer(1 - win);

        // 전적
        assert_eq!(w.pets[win_id].wallet.races, 1);
        assert_eq!(w.pets[win_id].wallet.wins, 1);
        assert_eq!(w.pets[lose_id].wallet.races, 1);
        assert_eq!(w.pets[lose_id].wallet.wins, 0);
        assert_eq!(w.races_run, 1);

        // 돈: 이긴 쪽 +상금, 진 쪽 -판돈, 심판 +수수료 — 두 주자 모두 완주 수당도 받는다.
        let settled = econ::settle(done.stake, win as u8, &done.bets);
        let prize = settled.prize;
        let bonus = settled.finish;
        assert_eq!(w.pets[win_id].wallet.money, before[win] + prize - stake + bonus);
        assert_eq!(w.pets[lose_id].wallet.money, before[1 - win] - stake + bonus);
        // 판돈을 잃어도 빈곤선 아래로 추락하지 않는다.
        assert!(w.pets[lose_id].wallet.money >= econ::POOR_LINE, "{}", w.pets[lose_id].wallet.money);
        assert!(w.pets[REFEREE].wallet.money > ref_before, "심판 수수료가 쌓여야 한다");
        // 마을 밖으로 돈이 한 푼도 새지 않는다(알바 지원금 제외).
        assert_eq!(w.total_money() - total_before, w.support_total, "{} -> {}", total_before, w.total_money());
        // 장부에 상금·판돈·수수료가 남는다.
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Race && d.who == win_id && d.amount > 0));
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Race && d.who == lose_id && d.amount == -stake));
        // 중계 로그에 판정이 남는다.
        assert!(
            w.log.iter().any(|l| l.text.contains("판정") && l.text.contains("승")),
            "판정 로그가 없다: {:?}",
            w.log.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_robot_who_cannot_afford_the_stake_refuses() {
        let mut w = World::new();
        w.pets[1].wallet.money = 150_000; // 판돈보다 적다
        w.pets[1].energy = 1.0;
        w.race_cool = 0.0;
        for _ in 0..200 {
            w.race_cool = 0.0;
            assert!(!w.try_race_proposal(1, 5), "돈이 없으면 받지 않는다");
        }
        assert!(w.race.is_none());
        // 기운이 바닥이어도 받지 않는다.
        w.pets[1].wallet.money = 10_000_000;
        w.pets[5].energy = 0.05;
        for _ in 0..200 {
            w.race_cool = 0.0;
            assert!(!w.try_race_proposal(1, 5));
        }
        assert!(w.race.is_none());
    }

    #[test]
    fn spectators_invest_in_the_likely_winner() {
        let mut w = World::new();
        for p in w.pets.iter_mut() {
            for a in 0..PET_COUNT {
                p.affinity[a] = 0.95;
            }
        }
        // 2번 로봇이 부스터를 끼고 훨씬 빨라 보인다.
        w.pets[2].wallet.gear = 3;
        let speed = [
            econ::race_speed(0.34, 0, 0.9),
            econ::race_speed(0.34, 3, 0.9),
        ];
        let bets = w.decide_cheers(3, 2, speed);
        assert!(!bets.is_empty(), "관전 로봇이 응원을 걸어야 한다");
        assert!(bets.iter().all(|b| b.who != 2 && b.who != 3));
        assert!(bets
            .iter()
            .all(|b| b.amount >= econ::CHEER_MIN && b.amount <= econ::CHEER_MAX));
        let fast = bets.iter().filter(|b| b.on == 1).count();
        assert!(fast * 2 > bets.len(), "빠른 쪽에 더 건다: {bets:?}");
    }

    #[test]
    fn a_broke_robot_works_a_job_and_recovers() {
        let mut w = World::new();
        w.pets[0].wallet.money = 120_000;
        w.pets[0].energy = 0.9;
        // 첫 틱에 다른 로봇과 대화 중일 수 있으니 몇 초 안에 알바를 시작한다.
        let mut started = false;
        for _ in 0..12 {
            w.tick(1.0);
            if matches!(w.pets[0].mode, Mode::ToJob(_) | Mode::Job(_)) {
                started = true;
                break;
            }
        }
        assert!(started, "잔고 12만 원이면 알바를 시작해야 한다: {:?}", w.pets[0].mode);
        for _ in 0..600 {
            w.tick(1.0);
        }
        assert!(w.pets[0].wallet.money >= econ::POOR_LINE, "{}", w.pets[0].wallet.money);
        assert!(w.pets[0].wallet.jobs >= 1, "{}", w.pets[0].wallet.jobs);
        assert!(!econ::needs_job(w.pets[0].wallet.money));
        assert!(on_ground(w.pets[0].pos));
    }

    #[test]
    fn shopping_raises_gear_or_house_and_pays_the_merchant() {
        let mut w = World::new();
        for _ in 0..3600 {
            w.tick(1.0);
            let big = w.pets.iter().take(VILLAGER_COUNT).any(|p| p.wallet.house > 1 || p.wallet.gear > 0 || p.wallet.furniture > 0);
            if big && w.shop_books.iter().filter(|b| b.sales > 0).count() >= 3 && w.shop_visits >= 4 {
                break;
            }
        }
        assert!(w.shop_visits >= 4, "상가 방문 {}", w.shop_visits);
        assert!(w.shop_revenue > 0);
        assert_eq!(w.shop_books.iter().map(|b| b.revenue).sum::<i64>(), w.shop_revenue);
        assert!(w.shop_books.iter().filter(|b| b.sales > 0).count() >= 3, "여러 가게에서 산다: {:?}", w.shop_books);
        // 판매 대금은 상인 수수료와 공장 금고로 정확히 나뉘다 — 상인은 18%만 갖는다.
        assert_eq!(w.merchant_fees + w.factory_sales, w.shop_revenue);
        assert!(w.merchant_fees > 0 && w.merchant_fees * 5 < w.shop_revenue, "{} / {}", w.merchant_fees, w.shop_revenue);
        assert!(w.pets[MERCHANT].wallet.money < econ::MERCHANT_START + w.shop_revenue);
        assert_eq!(
            w.factory_vault + w.dividends_paid + w.factory_wages + w.welfare_out,
            w.factory_sales + w.welfare_in,
            "금고로 들어온 돈(매출+환류)은 배당·품삯·복지로 나가거나 금고에 남는다"
        );
        assert!(w
            .pets
            .iter()
            .take(PET_COUNT)
            .any(|p| p.wallet.house > 1 || p.wallet.gear > 0 || p.wallet.furniture > 0));
        assert!(w.log.iter().any(|l| l.text.contains("에서 '") && l.text.contains("샀어요")));
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Buy && d.shop.is_some() && d.amount < 0));
    }

    #[test]
    fn wages_come_out_of_the_village_vault() {
        let mut w = World::new();
        w.pets[0].wallet.money = 100_000;
        w.factory_vault = 6_000_000;
        let total = w.total_money();
        let (r0, m0) = (w.pets[REFEREE].wallet.money, w.pets[MERCHANT].wallet.money);
        // 마을 일감의 품삯은 협동조합 금고에서 나간다 — 상인·심판 지갑은 그대로.
        let vault = w.factory_vault;
        w.finish_job(0, Job::Track.as_u8());
        assert_eq!(w.factory_vault, vault - econ::JOB_PAY);
        assert_eq!(w.pets[REFEREE].wallet.money, r0, "심판 지갑은 그대로");
        w.finish_job(0, Job::Delivery.as_u8());
        assert_eq!(w.pets[MERCHANT].wallet.money, m0, "상인 지갑도 그대로");
        assert_eq!(w.total_money(), total, "품삯은 옮겨질 뿐 새로 생기지 않는다");
        assert_eq!(w.support_total, 0);
        w.finish_job(0, Job::Factory.as_u8());
        assert_eq!(w.total_money(), total);
        // 금고가 바닥이면 상인이 대신 주고, 모두 바닥이면 그때만 지원금.
        w.factory_vault = 0;
        let m1 = w.pets[MERCHANT].wallet.money;
        let total0 = w.total_money();
        w.finish_job(0, Job::Track.as_u8());
        assert_eq!(w.pets[MERCHANT].wallet.money, m1 - econ::JOB_PAY, "금고가 비면 상인이 낸다");
        assert_eq!(w.total_money(), total0);
        // 모두 바닥이면 그때만 지원금
        w.pets[REFEREE].wallet.money = 0;
        w.pets[MERCHANT].wallet.money = 0;
        w.pets[BANKER].wallet.money = 0;
        w.bank_capital = 0;
        w.factory_vault = 0;
        w.finish_job(0, Job::Park.as_u8());
        assert_eq!(w.support_total, econ::JOB_PAY);
        assert_eq!(w.deals.last().unwrap().kind, DealKind::Support);
    }

    #[test]
    fn there_is_no_night_robots_stay_out_at_any_hour() {
        let mut w = World::new();
        w.time_override = Some(23.5);
        for _ in 0..240 {
            w.tick(1.0);
        }
        let out = w.pets.iter().take(PET_COUNT).filter(|p| !p.at_home).count();
        assert!(out >= 5, "밤 11시 반에도 마을에 나와 논다: {out}");
        assert!(!w.night());
        assert!(!w.summary().contains("자는"));
    }

    #[test]
    fn a_tired_robot_rests_eats_or_charges_by_itself() {
        let mut ways = std::collections::HashSet::new();
        for id in 0..PET_COUNT {
            let mut w = World::new();
            w.pets[id].energy = 0.3;
            w.pets[id].mode = Mode::Idle;
            w.pets[id].at_home = false;
            for _ in 0..3 {
                w.tick(0.5);
                let p = &w.pets[id];
                if p.homebound || p.at_home {
                    ways.insert("home");
                    break;
                }
                match p.errand {
                    Some(Purchase::Charge) => { ways.insert("charge"); break; }
                    Some(Purchase::Food(_)) => { ways.insert("food"); break; }
                    _ => {}
                }
            }
        }
        assert!(ways.len() >= 2, "성격마다 다른 회복 방법을 골라야 한다: {ways:?}");
    }

    #[test]
    fn charging_fills_the_battery_and_pays_the_merchant() {
        let mut w = World::new();
        let i = 1; // 활발형 루루
        w.pets[i].energy = 0.2;
        w.pets[i].mode = Mode::ToShop;
        w.pets[i].errand = Some(Purchase::Charge);
        let total = w.total_money();
        let mut charged = false;
        for _ in 0..240 {
            w.tick(0.5);
            if w.deals.iter().any(|d| d.who == i && d.item == "배터리 충전") {
                charged = true;
                break;
            }
        }
        assert!(charged, "충전소에서 값을 치러야 한다: {}", w.pets[i].hint);
        assert!(w.pets[i].energy > 0.9, "{}", w.pets[i].energy);
        assert_eq!(w.shop_books[5].sales, 1);
        assert_eq!(w.total_money(), total, "충전 값은 상인에게 옮겨질 뿐");
    }

    #[test]
    fn opening_a_house_calls_its_owner_home() {
        let mut w = World::new();
        let i = 3;
        w.pets[i].energy = 0.95;
        assert!(w.call_home(i));
        for _ in 0..120 {
            w.tick(0.5);
            if w.pets[i].at_home {
                break;
            }
        }
        assert!(w.pets[i].at_home, "불러서 집에 와야 한다: {}", w.pets[i].hint);
        // 손님이 보는 동안은 금방 나가지 않는다.
        for _ in 0..30 {
            w.tick(0.5);
        }
        assert!(w.pets[i].at_home);
        assert!(!w.call_home(REFEREE));
    }

    #[test]
    fn furniture_decides_what_a_robot_does_at_home() {
        let mut w = World::new();
        let p = &mut w.pets[2];
        p.energy = 0.9;
        set_state(p, 11 * VARIANT_COUNT + 1, 0.6);
        assert_eq!(home_activity(p, false, 0.0).0, "rest", "가구가 없으면 창밖을 본다");
        p.wallet.furniture = 1 << 4; // TV
        assert_eq!(home_activity(p, false, 0.0).0, "tv");
        p.wallet.furniture |= 1 << 5; // 피아노
        let acts: std::collections::HashSet<&str> =
            (0..10).map(|k| home_activity(p, false, k as f32 * 24.0).0).collect();
        assert!(acts.contains("tv") && acts.contains("piano"), "{acts:?}");
        p.wallet.furniture |= 1; // 침대
        p.energy = 0.2;
        assert_eq!(home_activity(p, false, 0.0).0, "sleep");
    }

    #[test]
    fn spectators_walk_to_the_stands_to_watch() {
        let mut w = World::new();
        assert!(forced_race(&mut w));
        let bettors: Vec<usize> = w.race.as_ref().unwrap().bets.iter().map(|b| b.who).collect();
        if bettors.is_empty() {
            return; // 이번 판은 응원이 없었다 — 다른 시험이 응원을 확인한다.
        }
        for _ in 0..40 {
            w.tick(0.5);
        }
        // 고리 마을 로봇만 본다 — 새 이웃은 남쪽 단지라 20초 안에 관중석에 닿지 못한다.
        let ring: Vec<usize> = bettors.iter().cloned().filter(|b| *b < PET_COUNT).collect();
        if ring.is_empty() {
            return;
        }
        // 응원을 건 로봇은 보금자리에서 트랙 관중석 쪽으로 자리를 옮긴다.
        let moved = ring
            .iter()
            .filter(|&&b| {
                let p = &w.pets[b];
                let d = ((p.pos[0] - p.home_x).powi(2) + (p.pos[2] - p.home_z).powi(2)).sqrt();
                d > 6.0
            })
            .count();
        assert!(moved * 2 >= ring.len(), "응원하는 로봇들이 관중석 쪽으로 가야 한다 ({moved}/{})", ring.len());
    }

    #[test]
    fn races_can_turn_around_before_the_finish() {
        // 같은 마을에서 여러 판을 돌리면 역전이 한 번쯤은 난다.
        let mut w = World::new();
        let mut comebacks = 0;
        for _ in 0..6 {
            assert!(forced_race(&mut w));
            let mut guard = 0;
            while w.race.as_ref().map(|r| r.phase) != Some(Phase::Done) {
                w.tick(0.5);
                guard += 1;
                assert!(guard < 1200);
            }
            comebacks += w.race.as_ref().unwrap().lead_changes as usize;
            while w.race.is_some() {
                w.tick(0.5);
            }
        }
        assert!(comebacks >= 1, "여섯 판 동안 역전이 한 번도 없었다");
        assert!(w.log.iter().any(|l| l.text.contains("중계")));
    }

    #[test]
    fn hearing_explains_which_words_moved_the_face() {
        let brain = PetBrain::in_memory();
        let mut w = World::new();
        w.hear(&brain, "오늘 진짜 기분 좋아");
        let h = w.heard.as_ref().expect("heard");
        assert!(h.cues.iter().any(|(word, e, neg)| word.contains("좋") && *e == 0 && !neg), "{:?}", h.cues);
        assert_eq!(h.top.len(), 3);
        w.hear(&brain, "별로 안 좋아");
        let h = w.heard.as_ref().unwrap();
        assert!(h.cues.iter().any(|(_, _, neg)| *neg), "부정을 알아챈다: {:?}", h.cues);
    }

    #[test]
    fn a_taught_reaction_reaches_similar_sentences() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.teach(&mut brain, "블루베리 파이 먹고 싶어", Some(3), 97);
        w.hear(&brain, "블루베리 파이 먹고 싶다");
        assert_eq!(w.pets[3].state_id, 97, "비슷한 말에도 배운 반응: {}", w.pets[3].hint);
        assert!(w.pets[3].hint.contains("떠올랐"));
        let h = w.heard.as_ref().unwrap();
        assert_eq!(h.recalled.as_ref().map(|r| r.2), Some(Some(3)));
        // 전혀 다른 말에는 끼어들지 않는다.
        w.hear(&brain, "오늘 날씨가 맑네");
        assert_ne!(w.pets[3].hint, "");
        assert!(similarity("블루베리 파이 먹고 싶어", "오늘 날씨가 맑네") < RECALL_SIMILARITY);
    }

    #[test]
    fn economy_state_survives_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rustpet-econ-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (money, house, gear, wins, shop_revenue);
        {
            let mut w = World::open(&dir);
            w.pets[6].wallet.money = 8_120_000;
            w.pets[6].wallet.house = 3;
            w.pets[6].wallet.gear = 2;
            w.pets[6].wallet.wins = 3;
            w.pets[6].wallet.races = 4;
            w.shop_revenue = 2_100_000;
            w.save().unwrap();
            money = w.pets[6].wallet.money;
            house = w.pets[6].wallet.house;
            gear = w.pets[6].wallet.gear;
            wins = w.pets[6].wallet.wins;
            shop_revenue = w.shop_revenue;
        }
        let back = World::open(&dir);
        assert_eq!(back.pets.len(), ACTOR_COUNT);
        assert_eq!(back.pets[6].wallet.money, money);
        assert_eq!(back.pets[6].wallet.house, house);
        assert_eq!(back.pets[6].wallet.gear, gear);
        assert_eq!(back.pets[6].wallet.wins, wins);
        assert_eq!(back.shop_revenue, shop_revenue);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn factory_vault_pays_dividends_to_every_villager() {
        let mut w = World::new();
        w.factory_vault = econ::FACTORY_VAULT_GOAL * 2;
        let vault = w.factory_vault;
        let before: Vec<i64> = w.pets.iter().map(|p| p.wallet.money).collect();
        w.next_dividend_at = 0.0;
        w.tick(0.5);
        let paid = w.dividends_paid;
        // 배당은 품삯·복지 쿠션을 빼고 남는 돈에서 — 지금은 알바도 복지 수요도 없다.
        let cushion = econ::RESERVE * 3;
        let (per, total) = econ::dividend(vault - cushion, ACTOR_COUNT).expect("배당");
        assert!(paid > 0, "금고가 차면 배당한다");
        assert_eq!(paid, total);
        assert!(total < vault, "품삯·복지 쿠션은 금고에 남는다");
        for (i, b) in before.iter().enumerate() {
            assert_eq!(w.pets[i].wallet.money, *b + per, "{}번 — 열다섯 마리 모두 똑같이", i);
        }
        assert_eq!(w.factory_vault + w.dividends_paid, vault, "끝전은 금고에 남는다");
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Dividend && d.amount > 0));
        assert!(w.log.iter().any(|l| l.text.contains("배당")));
    }

    #[test]
    fn money_piled_up_in_the_shop_or_the_bank_flows_back_as_welfare() {
        let mut w = World::new();
        // 상인·심판·은행에 목돈이 쌓여 있다 — 그대로 두면 마을 돈이 한 곳에 갇힌다.
        w.pets[MERCHANT].wallet.money = 40_000_000;
        w.pets[REFEREE].wallet.money = 12_000_000;
        w.pets[BANKER].wallet.money = 20_000_000;
        w.bank_capital = 30_000_000;
        // 현금이 바닥난 이웃 하나.
        w.pets[4].wallet.money = 60_000;
        let total = w.total_money();
        w.factory_vault = 0;
        w.next_dividend_at = 0.0;
        w.next_welfare_at = 0.0;
        w.tick(0.5);
        let per = w.dividends_paid / ACTOR_COUNT as i64;
        assert!(w.welfare_in >= 78_000_000, "{} — 세 곳에 갇힌 돈이 금고로", w.welfare_in);
        // 환류 뒤 찾아온 몫은 배당까지 더해진다(다음 주기에 다시 환류된다).
        assert_eq!(w.pets[MERCHANT].wallet.money, econ::MERCHANT_FLOAT + per, "장사 밑천 + 배당");
        assert_eq!(w.pets[REFEREE].wallet.money, econ::REFEREE_FLOAT + per);
        assert_eq!(w.pets[BANKER].wallet.money, econ::BANK_FLOAT + per);
        assert_eq!(w.welfare_out, econ::WELFARE_FLOOR - 60_000, "모자란 만큼만 채운다");
        assert_eq!(w.pets[4].wallet.money, econ::WELFARE_FLOOR + per, "복지 뒤 배당까지 받는다");
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Welfare && d.amount > 0));
        assert!(w.total_money() >= total, "복지·환류는 옮기는 것이다: {} {}", total, w.total_money());
    }

    #[test]
    fn nothing_is_printed_when_the_village_fund_still_has_money() {
        // 금고가 넉넉하면 알바 품삯도 지원금(새 돈)이 아니다.
        let mut w = World::new();
        w.factory_vault = 5_000_000;
        w.support_total = 0;
        for _ in 0..600 {
            w.tick(1.0);
        }
        assert_eq!(w.support_total, 0, "금고가 있는 동안은 새 돈을 찍지 않는다");
        assert!(w.pets[BANKER].wallet.money >= 0, "은행장 지갑이 마이너스가 되면 안 된다");
    }

    #[test]
    fn a_race_pays_a_finish_allowance_even_to_the_loser() {
        let mut w = World::new();
        w.factory_vault = 3_000_000;
        assert!(forced_race(&mut w));
        let stake = w.race.as_ref().unwrap().stake;
        assert!(stake >= econ::STAKE_MIN && stake <= econ::STAKE_MAX, "{stake}");
        let mut guard = 0;
        while w.race.as_ref().map(|r| r.phase) != Some(Phase::Done) {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 1200);
        }
        // 이긴 쪽도 진 쪽도 결승선을 넘었으니 판돈에서 완주 수당을 받는다.
        let finish = econ::settle(stake, 0, &[]).finish;
        let bonuses = w.deals.iter().filter(|d| d.item == "완주 수당").count();
        assert_eq!(bonuses, 2, "두 주자 모두에게");
        assert!(w
            .deals
            .iter()
            .filter(|d| d.item == "완주 수당")
            .all(|d| d.amount == finish && d.amount > 0));
        let a = w.race.as_ref().unwrap().a;
        let b = w.race.as_ref().unwrap().b;
        assert!(w.pets[a].wallet.money > 0 && w.pets[b].wallet.money > 0);
    }

    #[test]
    fn a_robot_deposits_at_the_bank_and_keeps_its_wealth() {
        let mut w = World::new();
        let i = 1;
        w.pets[i].wallet.money = 12_000_000;
        let total = w.total_money();
        let mut done = false;
        for _ in 0..2400 {
            w.tick(0.5);
            if w.deals.iter().any(|d| d.kind == DealKind::Deposit && d.who == i) {
                done = true;
                break;
            }
            // 다른 로봇이 은행에 가도 이 로봇은 계속 대상이 되게 한다.
            if w.pets[i].mode == Mode::Idle {
                w.pets[i].wallet.money = w.pets[i].wallet.money.max(12_000_000);
                w.pets[i].energy = 0.9;
                w.pets[i].at_home = false;
            }
        }
        assert!(done, "예금하러 은행에 가야 한다: {}", w.pets[i].hint);
        assert!(w.pets[i].wallet.deposit >= econ::DEPOSIT_MIN);
        // 다른 로봇의 장사·배당이 함께 일어나므로 전체는 줄지 않기만 하면 된다.
        assert!(w.total_money() >= total, "예금은 자산을 옮길 뿐");
        assert_eq!(
            w.pets[i].wallet.liquid() >= 12_000_000 - 1,
            true,
            "현금+예금은 그대로"
        );
    }

    #[test]
    fn a_robot_borrows_from_the_bank_to_buy_a_big_house() {
        let mut w = World::new();
        let i = 2;
        w.pets[i].wallet.money = 1_500_000;
        w.pets[i].wallet.house = 8;
        w.pets[i].wallet.gear = 4;
        w.pets[i].wallet.furniture = 0x0fff;
        let total = w.total_money();
        let mut borrowed = false;
        for _ in 0..3000 {
            w.tick(0.5);
            if w.pets[i].wallet.loan > 0 {
                borrowed = true;
                break;
            }
            w.pets[i].wallet.house = 8;
            w.pets[i].wallet.gear = 4;
            w.pets[i].wallet.furniture = 0x0fff;
            w.pets[i].energy = 0.9;
            w.pets[i].at_home = false;
        }
        assert!(borrowed, "집 값이 모자라면 은행에서 빌려야 한다: {}", w.pets[i].hint);
        assert!(w.pets[i].wallet.loan >= econ::LOAN_MIN);
        // 다른 로봇의 장사·배당도 함께 일어나므로 전체는 줄지 않기만 하면 된다.
        assert!(w.total_money() >= total, "대출은 새 돈이 아니다");
        // 빚을 갚으면 이자가 은행 자본으로 간다.
        let capital = w.bank_capital;
        let loan = w.pets[i].wallet.loan;
        w.pets[i].wallet.money = 20_000_000;
        w.pets[i].bank_op = Some(BankOp::Repay(loan));
        w.finish_bank(i);
        assert!(w.pets[i].wallet.loan < loan, "빚이 줄어야 한다");
        assert!(w.pets[i].wallet.loan < 8_000_000);
        assert!(w.bank_capital >= capital);
    }

    #[test]
    fn role_robots_live_in_the_south_district_and_work_at_their_posts() {
        let w = World::new();
        for (id, slot) in [(REFEREE, 0usize), (MERCHANT, 1), (BANKER, 2)] {
            let (x, z) = layout::district_rest(slot);
            assert!((w.pets[id].home_x - x).abs() < 1e-3, "{}", w.pets[id].name);
            assert!((w.pets[id].home_z - z).abs() < 1e-3, "{}", w.pets[id].name);
            assert!(post_point(id).is_some(), "일할 자리가 있어야 한다");
        }
        assert_eq!(w.pets[RESIDENT_A].role, "villager");
        assert!(layout::district_center(4).0 > layout::district_center(0).0);
        assert!(layout::DISTRICT_CAPACITY > layout::DISTRICT_COUNT, "더 늘어날 로봇도 받는다");
    }

    #[test]
    fn half_a_day_leaves_nobody_broke_or_poor() {
        // 개편의 목표 — 열다섯 마리 모두 파산도 빈곤도 없고, 마을 돈은 새로 찍히지 않는다.
        let mut w = World::new();
        let start = w.total_money();
        for _ in 0..43_200 {
            w.tick(1.0);
        }
        for p in w.pets.iter() {
            assert!(p.wallet.money > econ::POOR_LINE, "{}가 빈곤선 아래: {}", p.name, p.wallet.money);
            assert!(p.wallet.liquid() > 0, "{}의 자산이 마이너스", p.name);
        }
        // 금고·은행이 마이너스 잔고로 돈을 찍지 않는다.
        assert!(w.pets[BANKER].wallet.money >= 0, "은행장 지갑 {}", w.pets[BANKER].wallet.money);
        assert!(w.bank_capital >= 0);
        assert!(w.factory_vault >= 0);
        // 닫힌 경제 — 새로 생긴 돈은 지원금 장부와 정확히 같다.
        assert_eq!(w.total_money() - start, w.support_total);
        assert!(
            w.support_total <= econ::JOB_PAY * 6,
            "지원금이 너무 많다: {}",
            w.support_total
        );
        // 배당은 열다섯 마리 모두에게 돌아간다.
        assert!(w.dividends_paid > 0, "배당이 아예 없었다");
        // 모두 살림을 늘렸다.
        for i in VILLAGER_IDS {
            let p = &w.pets[i];
            assert!(p.wallet.house > 1 || p.wallet.gear > 0 || p.wallet.furniture > 0, "{}", p.name);
        }
    }

    #[test]
    fn thirty_minutes_of_village_economy_keeps_circulating() {
        let mut w = World::new();
        let total_before = w.total_money();
        for _ in 0..1800 {
            w.tick(1.0);
        }
        assert!(w.races_run >= 1, "경기가 열려야 한다");
        assert!(w.shop_visits >= 1, "상점에서 사야 한다");
        assert!(w.shop_revenue > 0);
        // 돈은 마을 안에서만 돈다 — 새로 생긴 돈은 장부에 남은 지원금뿐이다.
        assert_eq!(
            w.total_money() - total_before,
            w.support_total,
            "돈이 새면 안 된다: {} -> {}",
            total_before,
            w.total_money()
        );
        // 상인·심판 금고도 바닥나지 않고 다시 풀린다.
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Buy));
        // 아무도 영구 교착에 빠지지 않는다.
        for p in w.pets.iter().take(PET_COUNT) {
            assert!(p.wallet.money > 0, "{}가 파산했다", p.name);
            assert!(on_ground(p.pos), "{}가 대지 밖", p.name);
        }
        // 저택·부스터까지 간 로봇이 하나는 있다.
        assert!(w
            .pets
            .iter()
            .take(PET_COUNT)
            .any(|p| p.wallet.house >= 3 || p.wallet.gear >= 2));
        assert!(w.log.iter().any(|l| l.text.contains("판정")));
        assert!(!w.summary().is_empty());
    }
}
