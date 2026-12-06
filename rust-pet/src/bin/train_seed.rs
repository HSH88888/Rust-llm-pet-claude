//! 시드 가중치 학습기 — 앱에 넣을 `assets/seed.bin` 을 만든다.
//!
//! 사람이 쓴 교사 규칙(`teacher`)으로 150(+증강)개 한국어 문장을 100-클래스 목표로
//! 학습한다. 결과는 재현 가능하다(같은 시드 → 같은 바이트).
//!
//!     cargo run --release --bin train_seed

use std::path::PathBuf;

use rust_pet::corpus::{seed_corpus, HELDOUT, SITUATION_HELDOUT};
use rust_pet::encoder::{encode, DIM};
use rust_pet::net::{argmax, decode, Net, OUT};
use rust_pet::rng::Rng;
use rust_pet::states::{default_state, state, VARIANT_COUNT};
use rust_pet::store::{self, Snapshot};
use rust_pet::teacher;

fn accuracy(net: &Net, corpus: &[rust_pet::corpus::Sample]) -> f32 {
    let mut ok = 0;
    for s in corpus {
        let p = net.probs(&encode(&s.text));
        if argmax(&p) == s.emotion * VARIANT_COUNT + s.variant {
            ok += 1;
        }
    }
    ok as f32 / corpus.len() as f32
}

fn emotion_accuracy(net: &Net, held: &[(&str, usize)]) -> f32 {
    let mut ok = 0;
    for &(text, e) in held {
        let p = net.probs(&encode(text));
        if decode(&p).0 / VARIANT_COUNT == e {
            ok += 1;
        }
    }
    ok as f32 / held.len() as f32
}

fn drop_hash(x: &mut [f32; DIM], rng: &mut Rng, rate: f32) {
    let keep = 1.0 / (1.0 - rate);
    for v in x.iter_mut().take(512) {
        if rng.f32() < rate {
            *v = 0.0;
        } else {
            *v *= keep;
        }
    }
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("assets/seed.bin"));

    let mut corpus = seed_corpus();
    let mut net = Net::seeded(20261019);
    let mut rng = Rng::new(777);

    println!("문장 {}개 / 파라미터 {}개", corpus.len(), net.param_count());
    let epochs = 320usize;
    for epoch in 0..epochs {
        rng.shuffle(&mut corpus);
        let decay = (epoch as f32 / epochs as f32).powf(1.5);
        let lr_out = 0.75 * (1.0 - 0.88 * decay) + 0.02;
        let lr_hidden = 0.16 * (1.0 - 0.85 * decay) + 0.004;
        let mut loss = 0.0f32;
        for s in &corpus {
            let mut x = encode(&s.text);
            // 해시 특징 일부를 일부러 지운다(dropout). 그래야 신경망이 문장을 통째로
            // 외우지 않고 "왜"·"슬펐" 같은 감정 단서 채널에 기대는 법을 배운다.
            drop_hash(&mut x, &mut rng, 0.35);
            let t = teacher::target(s.emotion, s.variant);
            loss += net.backprop(&x, &t, lr_out, lr_hidden);
        }
        if epoch % 40 == 0 || epoch + 1 == epochs {
            let acc = accuracy(&net, &corpus);
            let held = emotion_accuracy(&net, HELDOUT);
            let sit = emotion_accuracy(&net, SITUATION_HELDOUT);
            println!(
                "epoch {:2}/{}  loss {:.3}  정확도 {:.1}%  새 문장 감정 {:.1}%  일상 상황 {:.1}%",
                epoch + 1,
                epochs,
                loss / corpus.len() as f32,
                acc * 100.0,
                held * 100.0,
                sit * 100.0
            );
        }
    }

    let acc = accuracy(&net, &corpus);
    let held = emotion_accuracy(&net, HELDOUT);
    let sit = emotion_accuracy(&net, SITUATION_HELDOUT);
    println!(
        "최종: 학습 정확도 {:.1}% / 처음 보는 문장 감정 정확도 {:.1}% / 처음 보는 일상 상황 {:.1}%",
        acc * 100.0,
        held * 100.0,
        sit * 100.0
    );
    for &(text, want) in HELDOUT.iter().chain(SITUATION_HELDOUT.iter()) {
        let p = net.probs(&encode(text));
        let got = decode(&p).0 / VARIANT_COUNT;
        if got != want {
            println!("  X \"{}\" → {} (기대: {})", text, state(got).name, state(want * VARIANT_COUNT).emotion_name);
        }
    }
    if acc < 0.92 {
        eprintln!("경고: 학습 정확도가 낮습니다({:.1}%).", acc * 100.0);
    }

    // 기분은 평온 주변에서 시작한다.
    let mut mood = [0.0f32; OUT];
    let d = default_state();
    mood[d] = 0.6;
    for v in 0..VARIANT_COUNT {
        mood[11 * VARIANT_COUNT + v] += 0.04;
    }
    let sum: f32 = mood.iter().sum();
    for m in mood.iter_mut() {
        *m /= sum;
    }

    let snap = Snapshot {
        net,
        mood,
        learn_steps: 0,
        corrections: 0,
        praise: 0,
        fixed: Vec::new(),
    };
    let bytes = store::encode(&snap);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).expect("assets dir");
    }
    std::fs::write(&out, &bytes).expect("write seed");
    match store::decode(&bytes) {
        Some(back) => {
            let p = back.net.probs(&encode("오늘 너무 행복해"));
            println!(
                "저장 완료: {} ({} 바이트) — 확인 반응: {}",
                out.display(),
                bytes.len(),
                state(argmax(&p)).name
            );
        }
        None => eprintln!("저장한 파일을 다시 읽지 못했습니다!"),
    }
}
