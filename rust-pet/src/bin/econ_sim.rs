//! 경제 시뮬레이션 도구 — 마을을 N시간 굴려 분배·불평등 지표를 표로 낸다.
//!
//! 앱에는 들어가지 않는다(APK 는 lib 만). 경제 개편 전후를 같은 조건에서 비교하는 용도.
//!
//! 사용:
//!   cargo run --release --bin econ_sim -- 24 [/tmp/econ.txt]

use std::env;
use std::fs;
use std::fmt::Write as _;

use rust_pet::world::{self, World, ACTOR_COUNT, BANKER, MERCHANT, PET_COUNT, REFEREE, VILLAGER_COUNT, VILLAGER_IDS};
use rust_pet::states::{EMOTION_COUNT, VARIANT_COUNT};

/// 긍정 감정 — 행복도 지표에 +로 센다. (기쁨~평온 · 안도 · 위로)
const POSITIVE: [usize; 14] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 20, 21];
/// 부정 감정 — −로 센다. (배고픔·당황·어리둥절·미안함·시무룩·삐짐·억울함·질투·경계·투덜거림·지침)
const NEGATIVE: [usize; 11] = [15, 18, 19, 22, 23, 24, 25, 26, 27, 28, 29];

fn happiness(p: &world::Pet) -> f32 {
    let mut sums = [0.0f32; EMOTION_COUNT];
    for (i, m) in p.mood.iter().enumerate() {
        sums[i / VARIANT_COUNT] += *m;
    }
    let pos: f32 = POSITIVE.iter().map(|&e| sums[e]).sum();
    let neg: f32 = NEGATIVE.iter().map(|&e| sums[e]).sum();
    let total: f32 = sums.iter().sum::<f32>().max(1e-6);
    ((pos - neg) / total + 1.0) * 50.0
}

/// 지금 가장 강한 감정의 이름.
fn mood_of(p: &world::Pet) -> &'static str {
    let mut sums = [0.0f32; EMOTION_COUNT];
    for (i, m) in p.mood.iter().enumerate() {
        sums[i / VARIANT_COUNT] += *m;
    }
    let mut best = 0;
    for e in 1..EMOTION_COUNT {
        if sums[e] > sums[best] {
            best = e;
        }
    }
    rust_pet::states::EMOTIONS[best]
}

fn stats(v: &[i64]) -> (i64, i64, i64, f64) {
    if v.is_empty() {
        return (0, 0, 0, 0.0);
    }
    let min = *v.iter().min().unwrap();
    let max = *v.iter().max().unwrap();
    let mean = v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64;
    (min, max, mean.round() as i64, mean)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let hours: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(24.0);
    let out = args.get(2).cloned().unwrap_or_else(|| "econ_sim.txt".to_string());
    // 틱 간격(초) — 앱은 0.5초, 백그라운드 서비스는 8초. 기본 1초.
    let dt: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.0);

    let mut w = World::new();
    w.time_override = Some(13.0);
    // 하루 동안의 평균(스냅숏 한 장은 흔들린다) — 30분마다 표본.
    let mut hap_samples: Vec<f32> = Vec::new();
    let mut cash_samples: Vec<i64> = Vec::new();
    let start = w.total_money();
    let seconds = hours * 3600.0;
    let steps = (seconds / dt) as usize;
    let sample_every = (1800.0 / dt) as usize;
    for k in 0..steps {
        w.tick(dt);
        if sample_every > 0 && k % sample_every == sample_every - 1 {
            let hs: Vec<f32> = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(happiness).collect();
            hap_samples.push(hs.iter().sum::<f32>() / hs.len() as f32);
            let cs: Vec<i64> = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.wallet.money).collect();
            cash_samples.push((cs.iter().sum::<i64>() as f64 / cs.len() as f64) as i64);
        }
    }

    let mut s = String::new();
    let _ = writeln!(s, "=== {}시간 시뮬레이션 · 틱 {} (dt {}초) · 마을 {}마리(생활 {} + 심판·상인·은행장) ===", hours, steps, dt, ACTOR_COUNT, VILLAGER_COUNT);

    let cash: Vec<i64> = w.pets.iter().map(|p| p.wallet.money).collect();
    let liquid: Vec<i64> = w.pets.iter().map(|p| p.wallet.liquid()).collect();
    let worth: Vec<i64> = w.pets.iter().map(|p| p.wallet.worth()).collect();
    let villager_cash: Vec<i64> = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.wallet.money).collect();
    let villager_liquid: Vec<i64> = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.wallet.liquid()).collect();

    let bankrupt = cash.iter().filter(|&&m| m <= 0).count();
    let poor = cash.iter().filter(|&&m| m <= rust_pet::econ::POOR_LINE).count();
    let v_bankrupt = villager_cash.iter().filter(|&&m| m <= 0).count();
    let v_poor = villager_cash.iter().filter(|&&m| m <= rust_pet::econ::POOR_LINE).count();
    let _ = writeln!(s, "파산(현금 0원 이하): 전체 {} / {}  · 생활 로봇 {} / {}", bankrupt, ACTOR_COUNT, v_bankrupt, VILLAGER_COUNT);
    let _ = writeln!(s, "빈곤(현금 {}원 이하): 전체 {} / {}  · 생활 로봇 {} / {}", rust_pet::econ::POOR_LINE, poor, ACTOR_COUNT, v_poor, VILLAGER_COUNT);

    let (mn, mx, av, _) = stats(&cash);
    let _ = writeln!(s, "현금 — 최저 {} · 평균 {} · 최고 {}", rust_pet::econ::short_money(mn), rust_pet::econ::short_money(av), rust_pet::econ::short_money(mx));
    let (mn, mx, av, _) = stats(&villager_cash);
    let _ = writeln!(s, "생활 로봇 현금 — 최저 {} · 평균 {} · 최고 {}", rust_pet::econ::short_money(mn), rust_pet::econ::short_money(av), rust_pet::econ::short_money(mx));
    let (mn, mx, av, _) = stats(&liquid);
    let _ = writeln!(s, "유동자산(현금+예금−대출) — 최저 {} · 평균 {} · 최고 {}", rust_pet::econ::short_money(mn), rust_pet::econ::short_money(av), rust_pet::econ::short_money(mx));
    let (mn, mx, av, _) = stats(&villager_liquid);
    let _ = writeln!(s, "생활 로봇 유동자산 — 최저 {} · 평균 {} · 최고 {}", rust_pet::econ::short_money(mn), rust_pet::econ::short_money(av), rust_pet::econ::short_money(mx));
    let (mn, mx, av, _) = stats(&worth);
    let _ = writeln!(s, "순자산(집·장비·가구 포함) — 최저 {} · 평균 {} · 최고 {}", rust_pet::econ::short_money(mn), rust_pet::econ::short_money(av), rust_pet::econ::short_money(mx));

    // 불평등 — 상위 20%(3마리) 몫 / 하위 50% 몫
    let mut sorted = villager_cash.clone();
    sorted.sort();
    let top3: i64 = sorted.iter().rev().take(3).sum();
    let bottom6: i64 = sorted.iter().take(6).sum();
    let all: i64 = sorted.iter().sum::<i64>().max(1);
    let _ = writeln!(s, "생활 로봇 현금 점유율 — 상위 3마리 {:.0}% · 하위 6마리 {:.0}%", top3 as f64 * 100.0 / all as f64, bottom6 as f64 * 100.0 / all as f64);

    let deposits: i64 = w.pets.iter().map(|p| p.wallet.deposit).sum();
    let loans: i64 = w.pets.iter().map(|p| p.wallet.loan).sum();
    let borrowers = w.pets.iter().filter(|p| p.wallet.loan > 0).count();
    let _ = writeln!(s, "예금 합계 {} · 대출 잔액 {} (빌린 로봇 {}마리)", rust_pet::econ::short_money(deposits), rust_pet::econ::short_money(loans), borrowers);

    let _ = writeln!(s, "고임 — 상인(장돌) {} · 심판(휘슬) {} · 은행 자기자본 {} · 공장 금고 {}",
        rust_pet::econ::short_money(w.pets[MERCHANT].wallet.money),
        rust_pet::econ::short_money(w.pets[REFEREE].wallet.money),
        rust_pet::econ::short_money(w.bank_capital),
        rust_pet::econ::short_money(w.factory_vault));
    let _ = writeln!(s, "누계 — 상가매출 {} · 상인수수료 {} · 공장적립 {} · 공장품삯 {} · 배당 {} · 환류 {} · 복지 {} · 은행이자 {} · 지원금 {}",
        rust_pet::econ::short_money(w.shop_revenue),
        rust_pet::econ::short_money(w.merchant_fees),
        rust_pet::econ::short_money(w.factory_sales),
        rust_pet::econ::short_money(w.factory_wages),
        rust_pet::econ::short_money(w.dividends_paid),
        rust_pet::econ::short_money(w.welfare_in),
        rust_pet::econ::short_money(w.welfare_out),
        rust_pet::econ::short_money(w.bank_interest),
        rust_pet::econ::short_money(w.support_total));
    let _ = writeln!(s, "활동 — 경기 {}회 · 상가 방문 {}회 · 총자산 {} → {} (지원금 제외 {} )",
        w.races_run, w.shop_visits, rust_pet::econ::short_money(start), rust_pet::econ::short_money(w.total_money()),
        rust_pet::econ::short_money(w.total_money() - start - w.support_total));

    let hap: Vec<f32> = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(happiness).collect();
    let hap_mean = hap.iter().sum::<f32>() / hap.len() as f32;
    let jobs: u32 = w.pets.iter().map(|p| p.wallet.jobs as u32).sum();
    let energy: f32 = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.energy).sum::<f32>() / VILLAGER_COUNT as f32;
    let _ = writeln!(s, "행복도(긍정−부정 감정 비중, 50=중립) 평균 {:.1} · 최저 {:.1} · 최고 {:.1} · 알바 {}회 · 기운 평균 {:.2}",
        hap_mean, hap.iter().cloned().fold(f32::INFINITY, f32::min), hap.iter().cloned().fold(0.0f32, f32::max), jobs, energy);

    let hap_avg = hap_samples.iter().sum::<f32>() / hap_samples.len().max(1) as f32;
    let hap_min_sample = hap_samples.iter().cloned().fold(f32::INFINITY, f32::min);
    let cash_avg = cash_samples.iter().sum::<i64>() / cash_samples.len().max(1) as i64;
    let _ = writeln!(s, "하루 평균(30분 표본 {}회) — 행복도 {:.1} (최저 표본 {:.1}) · 생활 로봇 현금 평균 {}", hap_samples.len(), hap_avg, hap_min_sample, rust_pet::econ::short_money(cash_avg));
    let house_avg = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.wallet.house as f64).sum::<f64>() / VILLAGER_COUNT as f64;
    let gear_avg = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.wallet.gear as f64).sum::<f64>() / VILLAGER_COUNT as f64;
    let furn: u32 = VILLAGER_IDS.iter().map(|&i| &w.pets[i]).map(|p| p.wallet.furniture_count()).sum();
    let _ = writeln!(s, "살림 — 집 단계 평균 {:.2} · 장비 평균 {:.2} · 가구 합계 {}개", house_avg, gear_avg, furn);

    let _ = writeln!(s, "\n이름      역할      현금        유동자산    순자산      집        장비      예금      대출      승/전   행복  기분");
    for p in w.pets.iter() {
        let _ = writeln!(s, "{:<8} {:<8} {:>11} {:>11} {:>11} {:<9} {:<8} {:>9} {:>9} {:>3}/{:<3} {:>5.1} {}",
            p.name, p.role,
            rust_pet::econ::short_money(p.wallet.money),
            rust_pet::econ::short_money(p.wallet.liquid()),
            rust_pet::econ::short_money(p.wallet.worth()),
            p.wallet.house_name(), p.wallet.gear_name(),
            rust_pet::econ::short_money(p.wallet.deposit),
            rust_pet::econ::short_money(p.wallet.loan),
            p.wallet.wins, p.wallet.races,
            happiness(p), mood_of(p));
    }
    for p in w.pets.iter() {
        if happiness(p) < 95.0 {
            let mut sums = [0.0f32; EMOTION_COUNT];
            for (i, m) in p.mood.iter().enumerate() {
                sums[i / VARIANT_COUNT] += *m;
            }
            let mut top: Vec<(usize, f32)> = sums.iter().cloned().enumerate().collect();
            top.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            let names: Vec<String> = top.iter().take(4).map(|(e, v)| format!("{} {:.2}", rust_pet::states::EMOTIONS[*e], v)).collect();
            let _ = writeln!(s, "  [감정] {} — {} (지금 상태 {})", p.name, names.join(" · "), rust_pet::states::state(p.state_id as usize).name);
        }
    }
    let _ = writeln!(s, "\n(PET_COUNT={} 은 고리 마을 기준값 — 지금 생활 로봇은 {}마리)", PET_COUNT, VILLAGER_COUNT);
    let _ = writeln!(s, "(은행장={} 상인={} 심판={})", BANKER, MERCHANT, REFEREE);

    fs::write(&out, &s).expect("쓰기");
    print!("{s}");
}
