//! 펫의 두뇌 — 예측·즉각 학습·기분 관성·저장.
//!
//! * `react`: 말 한 마디 → 120개 상태 확률 → 지금 표정. 최근 기분(mood)을 14% 섞어
//!   반응이 툭툭 끊기지 않고 이어지게 한다.
//! * `learn_reaction`: "이 말엔 이 반응이야" → Cross-Entropy 역전파 3걸음 → 즉시 저장.
//! * `praise`: "잘했어" → 지금 고른 반응을 조금 더 강하게.
//! * `reset`: 시드 뇌로 되돌리고 저장 파일을 지운다.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::corpus::seed_corpus;
use crate::encoder::{encode, DIM};
use crate::net::{decode, Net, OUT};
use crate::states::{default_state, state, EMOTION_COUNT, STATE_COUNT, VARIANT_COUNT};
use crate::store::{self, Snapshot, FILE_NAME};
use crate::teacher;

/// 시드 가중치는 빌드 시 `train_seed` 가 만든 것을 그대로 품는다.
#[cfg(has_seed)]
static SEED_BYTES: &[u8] = include_bytes!("../assets/seed.bin");
#[cfg(not(has_seed))]
static SEED_BYTES: &[u8] = &[];

const MOOD_BLEND: f32 = 0.14;
const MOOD_DECAY: f32 = 0.70;

#[derive(Clone)]
pub struct Reaction {
    pub state: usize,
    pub probs: [f32; OUT],
    /// 고른 감정 10개 변주의 확률 합 — 화면에 보여 줄 "확신도"
    pub emotion_confidence: f32,
    pub infer_ns: u64,
    pub learn_steps: u32,
    pub corrections: u32,
    pub praise: u32,
    pub mood_state: usize,
    pub learned: bool,
}

impl Reaction {
    pub fn confidence(&self) -> f32 {
        self.probs[self.state]
    }

    pub fn emotion_confidence(&self) -> f32 {
        self.emotion_confidence
    }
}

pub struct PetBrain {
    net: Net,
    mood: [f32; OUT],
    learn_steps: u32,
    corrections: u32,
    praise: u32,
    dir: Option<PathBuf>,
    /// 사용자가 가르친 파일을 실제로 불러왔는지
    pub learned: bool,
    /// "이 말엔 이 상태" — 신경망이 잊지 않게 정확히 기억하는 문장 목록.
    fixed: Vec<(String, u16)>,
}

fn seed_net() -> Net {
    if let Some(snap) = store::decode(SEED_BYTES) {
        return snap.net;
    }
    // 시드 파일이 손상된 최악의 경우: 교사 규칙으로 그 자리에서 짧게 학습한다.
    // (정상 배포본에서는 절대 일어나지 않지만, 앱이 엉뚱한 얼굴로 시작하지 않게.)
    let mut net = Net::seeded(120);
    let mut rng = crate::rng::Rng::new(100);
    let mut corpus = seed_corpus();
    for _ in 0..6 {
        rng.shuffle(&mut corpus);
        for s in &corpus {
            let x = encode(&s.text);
            let t = teacher::target(s.emotion, s.variant);
            net.backprop(&x, &t, 0.25, 0.05);
        }
    }
    net
}

fn default_mood() -> [f32; OUT] {
    let mut m = [0.0f32; OUT];
    let d = default_state();
    m[d] = 0.6;
    for v in 0..VARIANT_COUNT {
        m[11 * VARIANT_COUNT + v] += 0.04;
    }
    m
}

impl PetBrain {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE_NAME);
        if let Some(snap) = store::load_file(&path) {
            return PetBrain {
                net: snap.net,
                mood: normalize(&snap.mood),
                learn_steps: snap.learn_steps,
                corrections: snap.corrections,
                praise: snap.praise,
                fixed: snap.fixed,
                dir: Some(dir.to_path_buf()),
                learned: true,
            };
        }
        PetBrain {
            net: seed_net(),
            mood: default_mood(),
            learn_steps: 0,
            corrections: 0,
            praise: 0,
            dir: Some(dir.to_path_buf()),
            learned: false,
            fixed: Vec::new(),
        }
    }

    pub fn in_memory() -> Self {
        PetBrain {
            net: seed_net(),
            mood: default_mood(),
            learn_steps: 0,
            corrections: 0,
            praise: 0,
            dir: None,
            learned: false,
            fixed: Vec::new(),
        }
    }

    pub fn param_count(&self) -> usize {
        self.net.param_count()
    }

    pub fn counts(&self) -> (u32, u32, u32) {
        (self.learn_steps, self.corrections, self.praise)
    }

    /// 지금 기분(가장 확률 높은 상태)
    pub fn mood_state(&self) -> usize {
        decode(&self.mood).0
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            net: self.net.clone(),
            mood: self.mood,
            learn_steps: self.learn_steps,
            corrections: self.corrections,
            praise: self.praise,
            fixed: self.fixed.clone(),
        }
    }

    pub fn save(&self) -> std::io::Result<bool> {
        match &self.dir {
            Some(d) => {
                let bytes = store::encode(&self.snapshot());
                store::atomic_write(&d.join(FILE_NAME), &bytes)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// 학습 없이, 지금 가중치로 확률만.
    /// "모두에게" 가르친 문장 목록 — 마을이 비슷한 말을 떠올릴 때 쓴다.
    pub fn taught(&self) -> &[(String, u16)] {
        &self.fixed
    }

    pub fn predict(&self, text: &str, elapsed: &mut u64) -> [f32; OUT] {
        let x = encode(text);
        let t0 = Instant::now();
        let p = self.net.probs(&x);
        *elapsed = t0.elapsed().as_nanos() as u64;
        p
    }

    /// 신경망이 확신하지 못하는 처음 보는 말에서는 귀의 사전 지식을 절반 섞는다.
    fn effective(&self, x: &[f32; DIM], p: &[f32; OUT]) -> [f32; OUT] {
        let sums = crate::net::emotion_sums(p);
        let top = sums.iter().cloned().fold(0.0f32, f32::max);
        if top >= 0.35 {
            return *p;
        }
        match teacher::cue_distribution(x) {
            Some(rule) => {
                let mut out = [0.0f32; OUT];
                let mut total = 0.0f32;
                for i in 0..OUT {
                    out[i] = 0.45 * p[i] + 0.55 * rule[i];
                    total += out[i];
                }
                if total > 0.0 {
                    for v in out.iter_mut() {
                        *v /= total;
                    }
                }
                out
            }
            None => *p,
        }
    }

    /// 신경망 확률 + 문장 단서 사전확률로 최종 상태를 고른다.
    fn pick(&self, x: &[f32; DIM], p: &[f32; OUT]) -> (usize, f32) {
        let sums = crate::net::emotion_sums(p);
        let mut e = 0;
        for i in 1..EMOTION_COUNT {
            if sums[i] > sums[e] {
                e = i;
            }
        }
        let prior = teacher::variant_prior(x);
        let mut best = e * VARIANT_COUNT;
        let mut best_score = -1.0;
        for v in 0..VARIANT_COUNT {
            let score = p[e * VARIANT_COUNT + v] * prior[v];
            if score > best_score {
                best_score = score;
                best = e * VARIANT_COUNT + v;
            }
        }
        (best, sums[e])
    }

    /// 말을 듣고 100개 상태 중 하나로 즉시 반응한다.
    pub fn react(&mut self, text: &str) -> Reaction {
        let x = encode(text);
        let t0 = Instant::now();
        let p = self.net.probs(&x);
        let infer_ns = t0.elapsed().as_nanos() as u64;
        let effective = self.effective(&x, &p);
        let mut mixed = self.blend(&effective);
        let needle = crate::encoder::normalize(text);
        let forced = self
            .fixed
            .iter()
            .find(|(t, _)| *t == needle)
            .map(|&(_, id)| id as usize);
        let (best, econ) = match forced {
            Some(id) => {
                let id = id.min(STATE_COUNT - 1);
                // 가르친 상태를 88%로 고정한 분포 — 다른 말을 더 가르쳐도 흔들리지 않는다.
                let mut fixed_dist = [0.0f32; OUT];
                fixed_dist[id] = 0.88;
                let rest = 0.12 / (OUT - 1) as f32;
                for i in 0..OUT {
                    if i != id {
                        fixed_dist[i] = rest;
                    }
                }
                mixed = fixed_dist;
                (id, 0.88)
            }
            None => self.pick(&x, &mixed),
        };
        // 기분은 반응을 따라 조금씩 움직인다.
        for i in 0..OUT {
            self.mood[i] = MOOD_DECAY * self.mood[i] + (1.0 - MOOD_DECAY) * mixed[i];
        }
        normalize_mut(&mut self.mood);
        self.reaction_from(best, mixed, econ, infer_ns)
    }

    /// 기분 관성을 섞은 확률
    fn blend(&self, p: &[f32; OUT]) -> [f32; OUT] {
        let mut m = [0.0f32; OUT];
        for i in 0..OUT {
            m[i] = (1.0 - MOOD_BLEND) * p[i] + MOOD_BLEND * self.mood[i];
        }
        let sum: f32 = m.iter().sum();
        if sum > 0.0 {
            for x in m.iter_mut() {
                *x /= sum;
            }
        }
        m
    }

    /// "이 말엔 이 반응이야" — 목표 상태로 즉시 역전파하고 저장한다.
    pub fn learn_reaction(&mut self, text: &str, target: usize) -> Reaction {
        let target = target.min(STATE_COUNT - 1);
        let x = encode(text);
        let te = teacher::target(target / VARIANT_COUNT, target % VARIANT_COUNT);
        let mut goal = [0.0f32; OUT];
        // 92% 는 정확히 그 상태, 8% 는 교사 규칙의 이웃 구조를 남겨 둔다.
        for i in 0..OUT {
            goal[i] = 0.92 * if i == target { 1.0 } else { 0.0 } + 0.08 * te[i];
        }
        let mut last_loss = 0.0f32;
        for _ in 0..3 {
            last_loss = self.net.backprop(&x, &goal, 0.55, 0.10);
        }
        let _ = last_loss;

        // 정확히 가르친 문장은 따로 기억한다 — 다른 문장을 더 가르쳐도 잊지 않는다.
        let needle = crate::encoder::normalize(text);
        if let Some(slot) = self.fixed.iter_mut().find(|(t, _)| *t == needle) {
            slot.1 = target as u16;
        } else {
            self.fixed.push((needle, target as u16));
            if self.fixed.len() > 64 {
                self.fixed.remove(0);
            }
        }

        // 기분도 가르친 쪽으로 절반쯤 이동 — 다음 문장에서도 그 결이 남는다.
        for i in 0..OUT {
            self.mood[i] = 0.5 * self.mood[i] + 0.5 * if i == target { 1.0 } else { 0.0 };
        }
        normalize_mut(&mut self.mood);
        self.corrections += 1;
        self.learn_steps += 1;
        self.learned = true;
        let _ = self.save();

        let t0 = Instant::now();
        let p = self.net.probs(&x);
        let infer_ns = t0.elapsed().as_nanos() as u64;
        let effective = self.effective(&x, &p);
        let mixed = self.blend(&effective);
        let (best, econ) = self.pick(&x, &mixed);
        self.reaction_from(best, mixed, econ, infer_ns)
    }

    /// "잘했어" — 지금 반응을 조금 더 강하게(칭찬 강화).
    pub fn praise(&mut self, text: &str) -> Reaction {
        let mut infer_ns = 0u64;
        let before = self.predict(text, &mut infer_ns);
        let target = decode(&before).0;
        let mut goal = [0.0f32; OUT];
        for i in 0..OUT {
            goal[i] = 0.85 * if i == target { 1.0 } else { 0.0 } + 0.15 * before[i];
        }
        let x = encode(text);
        for _ in 0..2 {
            self.net.backprop(&x, &goal, 0.22, 0.05);
        }
        self.praise += 1;
        self.learn_steps += 1;
        self.learned = true;
        let _ = self.save();

        let t0 = Instant::now();
        let after = self.net.probs(&x);
        let infer_ns2 = t0.elapsed().as_nanos() as u64;
        let mixed = self.blend(&self.effective(&x, &after));
        let (chosen, econ) = self.pick(&x, &mixed);
        let _ = (target, infer_ns);
        self.reaction_from(chosen, mixed, econ, infer_ns2)
    }

    /// 시드 상태로 되돌린다. 사용자가 가르친 파일은 지운다.
    pub fn reset(&mut self) -> bool {
        self.net = seed_net();
        self.mood = default_mood();
        self.learn_steps = 0;
        self.corrections = 0;
        self.praise = 0;
        self.learned = false;
        self.fixed.clear();
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_file(d.join(FILE_NAME));
            let _ = std::fs::remove_file(d.join(format!(".{}.tmp", FILE_NAME)));
        }
        true
    }

    fn reaction_from(&self, best: usize, probs: [f32; OUT], emotion_confidence: f32, infer_ns: u64) -> Reaction {
        Reaction {
            state: best,
            probs,
            emotion_confidence,
            infer_ns,
            learn_steps: self.learn_steps,
            corrections: self.corrections,
            praise: self.praise,
            mood_state: self.mood_state(),
            learned: self.learned,
        }
    }

    /// 새로 켠 화면에 띄울 기본 반응 — 실제 신경망이 "안녕"에 반응한 결과.
    pub fn initial(&self) -> Reaction {
        let x = encode("안녕");
        let t0 = Instant::now();
        let real = self.net.probs(&x);
        let infer_ns = t0.elapsed().as_nanos() as u64;
        let (s, econ) = self.pick(&x, &real);
        self.reaction_from(s, real, econ, infer_ns)
    }
}

fn normalize(v: &[f32; OUT]) -> [f32; OUT] {
    let mut out = *v;
    normalize_mut(&mut out);
    out
}

fn normalize_mut(v: &mut [f32; OUT]) {
    let sum: f32 = v.iter().sum();
    if sum > 0.0 {
        for x in v.iter_mut() {
            *x /= sum;
        }
    } else {
        v[default_state()] = 1.0;
    }
}

/// 상태 id → 사람이 읽는 이름
pub fn state_name(id: usize) -> &'static str {
    &state(id).name
}

/// 100개 이름 목록(테스트·문서용)
pub fn all_names() -> Vec<&'static str> {
    (0..STATE_COUNT).map(|i| state_name(i)).collect()
}

/// 입력 차원 재노출(다른 모듈이 쓰기 편하게)
pub const INPUT_DIM: usize = DIM;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_loads_and_has_all_parameters() {
        let b = PetBrain::in_memory();
        assert_eq!(b.param_count(), 64_248);
        assert_eq!(b.counts(), (0, 0, 0));
        assert!(!b.learned);
    }

    #[test]
    fn first_reaction_is_sensible_for_common_korean() {
        let mut b = PetBrain::in_memory();
        let hello = b.react("안녕");
        let sad = b.react("너무 슬프고 힘들어");
        let sleepy = b.react("너무 졸려");
        let joy = b.react("오늘 진짜 기분 좋아");
        assert_eq!(hello.state / VARIANT_COUNT, 0, "안녕 -> {}", state_name(hello.state));
        assert_eq!(sad.state / VARIANT_COUNT, 21, "슬픔 -> {}", state_name(sad.state));
        assert_eq!(sleepy.state / VARIANT_COUNT, 13, "졸림 -> {}", state_name(sleepy.state));
        assert_eq!(joy.state / VARIANT_COUNT, 0, "기쁨 -> {}", state_name(joy.state));
    }

    #[test]
    fn confidence_is_a_probability() {
        let mut b = PetBrain::in_memory();
        let r = b.react("이게 뭐야?");
        assert!(r.confidence() > 0.0 && r.confidence() <= 1.0);
        assert!(r.emotion_confidence() >= r.confidence());
        let sum: f32 = r.probs.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3);
        assert_eq!(decode(&r.probs).0, r.state);
    }

    #[test]
    fn inference_is_under_one_millisecond() {
        let mut b = PetBrain::in_memory();
        let _ = b.react("워밍업");
        let mut worst = 0u64;
        let mut total = 0u64;
        let n = 200;
        for i in 0..n {
            let r = b.react(&format!("오늘은 정말 기분이 좋아 {i}"));
            worst = worst.max(r.infer_ns);
            total += r.infer_ns;
        }
        let avg = total / n;
        // 디버그 빌드는 최적화가 없어 느리므로 기준을 나눈다.
        let limit = if cfg!(debug_assertions) { 4_000_000 } else { 1_000_000 };
        assert!(avg < limit, "average {avg} ns");
        // 가장 느린 한 번은 다른 시험이 함께 돌 때 스케줄러에 밀릴 수 있어 넉넉히 본다(평균이 기준).
        assert!(worst < limit * 20, "worst {worst} ns");
    }

    #[test]
    fn teaching_changes_the_next_reaction_immediately() {
        let mut b = PetBrain::in_memory();
        let text = "블루베리 파이 먹을래";
        let before = b.react(text).state;
        let r = b.learn_reaction(text, 97); // 삐짐·조금
        assert_eq!(r.state, 97, "taught state should win, got {}", state_name(r.state));
        assert!(r.confidence() > 0.5, "{}", r.confidence());
        assert_eq!(b.counts(), (1, 1, 0));
        let again = b.react(text);
        assert_eq!(again.state / VARIANT_COUNT, 24);
        assert!(again.confidence() > 0.3);
        assert!(b.learned);
        // 같은 표현이 아닌 비슷한 말에도 결이 남는지(과하면 안 되지만 top-3 안에는)
        let near = b.react("블루베리 파이");
        let top = crate::net::top_k(&near.probs, 5);
        assert!(top.iter().any(|(id, _)| *id == 97) || near.state == before);
    }

    #[test]
    fn teaching_overrides_a_strong_dictionary_cue() {
        let mut b = PetBrain::in_memory();
        // 사전이 강하게 미는 감정(시무룩)으로 먼저 반응한다 — 가르치면 그걸 이긴다.
        assert_ne!(b.react("심심해").state / VARIANT_COUNT, 24);
        let r = b.learn_reaction("심심해", 97);
        assert_eq!(r.state, 97, "{}", state_name(r.state));
        assert_eq!(b.react("심심해").state, 97);
        assert!(r.emotion_confidence() > 0.6, "{}", r.emotion_confidence());
    }

    #[test]
    fn later_teaching_does_not_erase_earlier_ones() {
        let mut b = PetBrain::in_memory();
        b.learn_reaction("블루베리 파이", 97);
        b.learn_reaction("우주선 착륙", 70);
        assert_eq!(b.react("블루베리 파이").state, 97);
        assert_eq!(b.react("우주선 착륙").state, 70);
        assert_eq!(b.counts().1, 2);
    }

    #[test]
    fn praise_strengthens_current_reaction() {
        let mut b = PetBrain::in_memory();
        let text = "오늘 진짜 좋아";
        let first = b.react(text);
        let before = first.confidence();
        for _ in 0..6 {
            b.praise(text);
        }
        let after = b.react(text).confidence();
        assert!(after >= before, "{before} -> {after}");
        assert_eq!(b.counts().2, 6);
    }

    #[test]
    fn teaching_survives_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rustpet-brain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = "우주선이 착륙했어";
        {
            let mut b = PetBrain::open(&dir);
            assert!(!b.learned);
            b.learn_reaction(text, 70); // 놀람·많이
            assert!(dir.join(FILE_NAME).exists());
        }
        let mut b2 = PetBrain::open(&dir);
        assert!(b2.learned);
        assert_eq!(b2.counts(), (1, 1, 0));
        assert_eq!(b2.react(text).state, 70);
        b2.reset();
        assert!(!dir.join(FILE_NAME).exists());
        assert!(!PetBrain::open(&dir).learned);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mood_does_not_stop_learning() {
        let mut b = PetBrain::in_memory();
        for i in 0..20 {
            b.react(&format!("너무 졸려 {i}"));
        }
        let r = b.learn_reaction("고양이가 춤춰", 2); // 기쁨·많이
        assert_eq!(r.state, 2, "{}", state_name(r.state));
    }

    #[test]
    fn reaction_carries_display_state() {
        let mut b = PetBrain::in_memory();
        let r = b.react("안녕!");
        let s = state(r.state);
        assert_eq!(s.id as usize, r.state);
        assert_eq!(r.mood_state, b.mood_state());
        assert_eq!(all_names().len(), 120);
    }
}
