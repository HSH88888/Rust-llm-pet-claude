//! v1.4.2 미리보기용 장면 — 집 10단계·공장 작업 로봇·은행 예금이 한눈에 보이는 상태를 만든다.
//!
//!   cargo run --release --bin preview_v6 -- <world.json> <scene.json>

use std::env;
use std::fs;

use rust_pet::layout;
use rust_pet::world::{self, Mode, BANKER, MERCHANT, REFEREE};

fn main() {
    let args: Vec<String> = env::args().collect();
    let world_path = args.get(1).cloned().unwrap_or_else(|| "world.json".into());
    let scene_path = args.get(2).cloned().unwrap_or_else(|| "scene.json".into());

    fs::write(&scene_path, rust_pet::json::scene_json()).expect("scene");
    let mut w = world::World::new();
    w.time_override = Some(10.5);

    // 집 1~10단계가 골고루 보이게
    for i in 0..10 {
        w.pets[i].wallet.house = (i + 1) as u8;
        w.pets[i].wallet.gear = (i % 5) as u8;
        w.pets[i].wallet.furniture = if i >= 6 { 0x0fff } else { 0b00001011 };
        w.pets[i].wallet.money = 10_000_000 - (i as i64) * 350_000;
        w.pets[i].energy = 0.72 + (i as f32) * 0.02;
    }
    w.pets[0].wallet.deposit = 2_400_000;
    w.pets[3].wallet.loan = 1_800_000;
    w.factory_vault = 1_680_000;
    w.factory_sales = 12_400_000;
    w.dividends_paid = 6_400_000;
    w.merchant_fees = 2_720_000;
    w.bank_capital = 4_380_000;
    w.bank_interest = 126_000;
    w.shop_revenue = 15_120_000;

    // 공장 안에서 일하는 로봇 두 마리 + 은행에 가는 로봇
    for (k, id) in [5usize, 8].iter().enumerate() {
        let s = layout::factory_spots()[k];
        let p = &mut w.pets[*id];
        p.pos = [s.0, 0.0, s.1];
        p.at_home = false;
        p.mode = Mode::Job(3);
        p.hint = format!("{}는 협동조합 공장 알바 중이에요", p.name);
        p.yaw = std::f32::consts::PI;
    }
    {
        let p = &mut w.pets[2];
        let q = layout::bank_queue(0);
        p.pos = [q.0, 0.0, layout::bank_door().1 - 0.6];
        p.mode = Mode::ToBank;
        p.bank_op = Some(world::BankOp::Deposit(1_500_000));
        p.hint = "코코는 마을 은행에 가는 중이에요".to_string();
        p.yaw = 0.0;
    }
    // 역할 로봇은 자기 자리에
    for (id, post) in [
        (REFEREE, layout::referee_post()),
        (MERCHANT, layout::merchant_post()),
        (BANKER, layout::bank_post()),
    ] {
        let p = &mut w.pets[id];
        p.pos = [post.0, 0.0, post.1];
        p.mode = Mode::Idle;
    }
    // 새 이웃은 단지 광장에
    for (k, id) in [world::RESIDENT_A, world::RESIDENT_B].iter().enumerate() {
        let p = &mut w.pets[*id];
        let (x, z) = layout::district_stand(3 + k);
        p.pos = [x, 0.0, z];
        p.at_home = false;
        p.mode = Mode::Idle;
    }
    w.selected = 2;

    let json = rust_pet::json::world_json(&w);
    fs::write(&world_path, &json).expect("world");
    eprintln!(
        "미리보기 장면 → {world_path} ({} bytes), {scene_path}",
        json.len()
    );
}
