//! 저장소 규약 검사 — "순수 러스트, 외부 크레이트 0개"를 코드가 스스로 지킨다.

use std::path::PathBuf;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(crate_dir().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn dependencies_table_is_empty() {
    let manifest = read("Cargo.toml");
    let mut in_deps = false;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_deps = t == "[dependencies]";
            continue;
        }
        if in_deps && !t.is_empty() && !t.starts_with('#') {
            panic!("[dependencies] must stay empty, found: {t}");
        }
    }
    assert!(manifest.contains("[dependencies]"));
}

#[test]
fn only_the_standard_library_is_used() {
    let mut checked = 0;
    for entry in walk(&crate_dir().join("src")) {
        let src = std::fs::read_to_string(&entry).unwrap();
        checked += 1;
        for line in src.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("use ") {
                let root = rest.split("::").next().unwrap_or("");
                let allowed = root.starts_with("crate")
                    || root.starts_with("super")
                    || root.starts_with("self")
                    || root.starts_with("std")
                    || root.starts_with("core")
                    || root.starts_with("rust_pet")
                    || root.starts_with('{');
                assert!(allowed, "{}: external import {t}", entry.display());
            }
            assert!(!t.contains("extern crate"), "{}: {t}", entry.display());
        }
    }
    assert!(checked >= 12, "expected to scan the sources, got {checked}");
}

fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn seed_is_trained_and_reacts_to_unseen_sentences() {
    use rust_pet::brain::PetBrain;
    use rust_pet::corpus::HELDOUT;
    let mut b = PetBrain::in_memory();
    let mut ok = 0;
    for &(text, emotion) in HELDOUT {
        let r = b.react(text);
        if r.state / rust_pet::states::VARIANT_COUNT == emotion {
            ok += 1;
        }
    }
    let acc = ok as f32 / HELDOUT.len() as f32;
    assert!(acc >= 0.9, "held-out emotion accuracy {acc}");
}

#[test]
fn all_one_hundred_twenty_states_are_exposed_to_the_app() {
    let json = rust_pet::json::states_json();
    assert_eq!(json.matches("\"face\":{").count(), 120);
    assert_eq!(json.matches("\"motion\":{").count(), 120);
    assert!(json.contains("기쁨·조금"));
    assert!(json.contains("지침·아주"));
}

#[test]
fn no_network_or_platform_hacks_in_source() {
    for entry in walk(&crate_dir().join("src")) {
        let src = std::fs::read_to_string(&entry).unwrap();
        for bad in ["std::net", "TcpStream", "UdpSocket", "reqwest", "tokio"] {
            assert!(!src.contains(bad), "{}: {bad}", entry.display());
        }
    }
}

#[test]
fn version_and_shape_are_reported() {
    assert_eq!(rust_pet::VERSION, "1.5.0");
    assert_eq!(rust_pet::world::ACTOR_COUNT, 15);
    assert_eq!(rust_pet::econ::HOUSE_NAMES.len(), 10);
    assert_eq!(rust_pet::states::states().len(), 120);
    assert_eq!(rust_pet::states::EMOTION_COUNT, 30);
    assert_eq!(rust_pet::brain::INPUT_DIM, 656);
    assert_eq!(rust_pet::net::HIDDEN, 64);
    assert_eq!(rust_pet::net::OUT, 120);
    assert_eq!(rust_pet::net::PARAM_COUNT, 64_248);
}
