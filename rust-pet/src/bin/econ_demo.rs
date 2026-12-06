//! 미리보기·검증용 도구 — 마을을 N초 굴린 뒤 월드 JSON 을 파일로 낸다.
//!
//! 앱에는 들어가지 않는다(APK 에는 lib 만 들어간다). 3D 화면이 엔진의 진짜 상태를
//! 그대로 그리는지 눈으로 확인하거나, 시연용 렌더를 만들 때 쓴다.
//!
//! 사용:
//!   cargo run --release --bin econ_demo -- 600 /tmp/world.json [race] [scene=/tmp/scene.json] [hour=21] [say=문장]

use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();
    let seconds: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(600.0);
    let out = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "world.json".to_string());
    let want_race = args.iter().any(|a| a == "race");
    let opt = |k: &str| {
        args.iter()
            .find_map(|a| a.strip_prefix(&format!("{k}=")).map(|v| v.to_string()))
    };

    // scene=<파일> — 화면이 처음 한 번 받는 마을 배치·가슴 LED 프레임 표
    if let Some(path) = opt("scene") {
        fs::write(&path, rust_pet::json::scene_json()).expect("scene 쓰기");
        eprintln!("장면 → {path}");
    }

    let mut w = rust_pet::world::World::new();
    // hour=<0..24> — 시각 고정(미리보기 렌더용). 없으면 한낮.
    w.time_override = Some(opt("hour").and_then(|h| h.parse().ok()).unwrap_or(13.0));
    w.catch_up(seconds);
    // say=<문장> — 말을 건 직후의 장면("왜 이 표정이야?"까지)
    if let Some(text) = opt("say") {
        let brain = rust_pet::brain::PetBrain::in_memory();
        w.hear(&brain, &text);
    }

    if want_race {
        // 결승선이 보이는 장면 — 경기가 달리는 중간을 잡는다.
        let mut guard = 0;
        loop {
            w.tick(0.25);
            guard += 1;
            let running = w
                .race
                .as_ref()
                .map(|r| {
                    r.phase == rust_pet::econ::Phase::Run
                        && r.progress[0] > 0.2
                        && r.progress[0] < 0.85
                })
                .unwrap_or(false);
            if running || guard > 6000 {
                break;
            }
        }
    }

    let json = rust_pet::json::world_json(&w);
    if let Err(e) = fs::write(&out, &json) {
        eprintln!("쓰기 실패 {out}: {e}");
        std::process::exit(1);
    }
    let race = match &w.race {
        Some(r) => format!("경기 {:?} {:.2}/{:.2}", r.phase, r.progress[0], r.progress[1]),
        None => "경기 없음".to_string(),
    };
    eprintln!(
        "{:.0}초 생활 → {out} ({} bytes) · 경기 {}회 · 상점 {}회 · {race}",
        seconds,
        json.len(),
        w.races_run,
        w.shop_visits
    );
    for p in &w.pets {
        eprintln!(
            "  {} {:>11}원 {} {} {}승/{}전",
            p.name,
            p.wallet.money,
            p.wallet.house_name(),
            p.wallet.gear_name(),
            p.wallet.wins,
            p.wallet.races
        );
    }
}
