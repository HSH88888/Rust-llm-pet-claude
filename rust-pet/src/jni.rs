//! 안드로이드 JNI 경계 — C 셰임 없이 러스트에서 직접 JNIEnv 함수 테이블을 호출한다.
//!
//! JNIEnv 는 "함수 포인터 테이블의 포인터"다. 아래 인덱스는 jni.h 의
//! `struct JNINativeInterface_` 필드 순서에서 가져온 표준 값이다.
//!   NewStringUTF=167, GetStringUTFLength=168, GetStringUTFChars=169, ReleaseStringUTFChars=170
//! `--features jni-host` 로 PC에서 빌드하면 같은 심볼을 실제 JDK JVM에 올려 시험할 수 있다
//! (tests/jni_host/ 참고). 인덱스가 틀리면 그 자리에서 죽으므로, 호스트 JVM 검증이 곧 회귀 테스트다.

use std::collections::HashSet;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::brain::PetBrain;
use crate::json;
use crate::states::{state, STATE_COUNT};
use crate::world::{World, VILLAGER_COUNT};

pub type JniEnv = *const *const usize;
type JObject = *mut c_void;
type JString = *mut c_void;

const IDX_NEW_STRING_UTF: usize = 167;
const IDX_GET_STRING_UTF_CHARS: usize = 169;
const IDX_RELEASE_STRING_UTF_CHARS: usize = 170;

#[inline]
unsafe fn fn_ptr(env: JniEnv, idx: usize) -> usize {
    let table = unsafe { *env };
    unsafe { *table.add(idx) }
}

pub unsafe fn get_string(env: JniEnv, s: JString) -> Option<String> {
    if s.is_null() || env.is_null() {
        return None;
    }
    let f: unsafe extern "system" fn(JniEnv, JString, *mut u8) -> *const c_char =
        unsafe { std::mem::transmute(fn_ptr(env, IDX_GET_STRING_UTF_CHARS)) };
    let p = unsafe { f(env, s, std::ptr::null_mut()) };
    if p.is_null() {
        return None;
    }
    let out = unsafe { CStr::from_ptr(p) }.to_string_lossy().to_string();
    let rel: unsafe extern "system" fn(JniEnv, JString, *const c_char) =
        unsafe { std::mem::transmute(fn_ptr(env, IDX_RELEASE_STRING_UTF_CHARS)) };
    unsafe { rel(env, s, p) };
    Some(out)
}

pub unsafe fn new_string(env: JniEnv, s: &str) -> JString {
    if env.is_null() {
        return std::ptr::null_mut();
    }
    let c = CString::new(s.replace('\0', " ")).unwrap_or_default();
    let f: unsafe extern "system" fn(JniEnv, *const c_char) -> JString =
        unsafe { std::mem::transmute(fn_ptr(env, IDX_NEW_STRING_UTF)) };
    unsafe { f(env, c.as_ptr()) }
}

/// 한 핸들 = 한 펫의 언어 두뇌 + 10마리 월드.
struct Session {
    brain: PetBrain,
    world: World,
}

struct Handle {
    session: Mutex<Session>,
}

/// 살아 있는 핸들 목록. 닫힌 핸들(또는 엉뚱한 값)로 들어온 호출이 해제된 메모리를
/// 건드리지 않도록, 포인터를 역참조하기 전에 여기서 확인한다.
fn live() -> &'static Mutex<HashSet<i64>> {
    static LIVE: OnceLock<Mutex<HashSet<i64>>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(HashSet::new()))
}

fn handle_ref<'a>(h: i64) -> Option<&'a Handle> {
    if h == 0 {
        return None;
    }
    let known = live().lock().ok().map(|set| set.contains(&h)).unwrap_or(false);
    if !known {
        return None;
    }
    unsafe { (h as *const Handle).as_ref() }
}

macro_rules! json_guard {
    ($env:expr, $body:expr) => {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| $body)) {
            Ok(s) => unsafe { new_string($env, &s) },
            Err(_) => unsafe { new_string($env, &json::error_json("jni panic")) },
        }
    };
}

fn with_session(h: i64, f: impl FnOnce(&mut Session) -> String) -> String {
    match handle_ref(h) {
        Some(handle) => match handle.session.lock() {
            Ok(mut s) => f(&mut s),
            Err(_) => json::error_json("brain lock poisoned"),
        },
        None => json::error_json("pet not open"),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeVersion(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::version_json())
}

/// 마을 배치 + 가슴 LED 120상태 프레임 — 화면이 처음 한 번 받아 둔다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeScene(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::scene_json())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeOpen(
    env: JniEnv,
    _class: JObject,
    dir: JString,
) -> i64 {
    let path = unsafe { get_string(env, dir) };
    let session = match path {
        Some(p) if !p.trim().is_empty() => {
            let d = PathBuf::from(p);
            Session {
                brain: PetBrain::open(&d),
                world: World::open(&d),
            }
        }
        _ => Session {
            brain: PetBrain::in_memory(),
            world: World::in_memory(),
        },
    };
    let handle = Box::new(Handle {
        session: Mutex::new(session),
    });
    let raw = Box::into_raw(handle) as i64;
    if let Ok(mut set) = live().lock() {
        set.insert(raw);
    }
    raw
}

/// 월드만 여는 핸들 — 서비스가 쓴다. 두뇌를 메모리로만 들고 있어서 닫아도
/// 앱이 가르친 `pet_brain.bin` 을 덮어쓰지 않는다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldOpen(
    env: JniEnv,
    _class: JObject,
    dir: JString,
) -> i64 {
    let path = unsafe { get_string(env, dir) };
    let world = match path {
        Some(p) if !p.trim().is_empty() => World::open(&PathBuf::from(p)),
        _ => World::in_memory(),
    };
    let handle = Box::new(Handle {
        session: Mutex::new(Session {
            brain: PetBrain::in_memory(),
            world,
        }),
    });
    let raw = Box::into_raw(handle) as i64;
    if let Ok(mut set) = live().lock() {
        set.insert(raw);
    }
    raw
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeReact(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.react(&text);
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeLearn(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
    target: i32,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    let target = target.max(0) as usize % STATE_COUNT;
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.learn_reaction(&text, target);
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativePraise(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.praise(&text);
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeReset(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.brain.reset();
        let r = s.brain.initial();
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeSave(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
) -> u8 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok()) {
        Some(s) => match s.brain.save() {
            Ok(saved) => saved as u8,
            Err(_) => 0,
        },
        None => 0,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeState(
    env: JniEnv,
    _class: JObject,
    id: i32,
) -> JString {
    let id = id.max(0) as usize % STATE_COUNT;
    json_guard!(env, json::state_by_id_json(id))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeStates(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::states_json())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeNames(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::names_json())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeStats(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        let (steps, corrections, praise) = s.brain.counts();
        json::stats_json(steps, corrections, praise, s.brain.mood_state(), s.brain.learned)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeInitial(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.initial();
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeStateName(
    env: JniEnv,
    _class: JObject,
    id: i32,
) -> JString {
    let id = id.max(0) as usize % STATE_COUNT;
    json_guard!(env, state(id).name.to_string())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeClose(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
) {
    if handle == 0 {
        return;
    }
    let known = live().lock().map(|mut set| set.remove(&handle)).unwrap_or(false);
    if known {
        unsafe {
            // 닫기 전에 지금까지의 생활을 저장한다.
            if let Some(h) = (handle as *const Handle).as_ref() {
                if let Ok(s) = h.session.lock() {
                    let _ = s.brain.save();
                    let _ = s.world.save();
                }
            }
            drop(Box::from_raw(handle as *mut Handle));
        }
    }
}

// ---------------------------------------------------------------- 3D 월드

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorld(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| json::world_json(&s.world)))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldTick(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    seconds: f32,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.world.catch_up(seconds);
        if s.world.tick % 8 == 0 {
            let _ = s.world.save();
        }
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldSay(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    json_guard!(env, with_session(handle, |s| {
        s.world.hear(&s.brain, &text);
        let _ = s.world.save();
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldTeach(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
    pet_index: i32,
    state_id: i32,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    let pet = if pet_index < 0 {
        None
    } else {
        Some(pet_index as usize % VILLAGER_COUNT)
    };
    let state = state_id.max(0) as usize % STATE_COUNT;
    json_guard!(env, with_session(handle, |s| {
        s.world.teach(&mut s.brain, &text, pet, state);
        let _ = s.world.save();
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldVisit(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    pet_index: i32,
) -> JString {
    // 집 안 보기 — 그 로봇을 고르고 집으로 부른다.
    json_guard!(env, with_session(handle, |s| {
        if pet_index >= 0 && (pet_index as usize) < VILLAGER_COUNT {
            let i = pet_index as usize;
            s.world.selected = i;
            s.world.call_home(i);
        }
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldSelect(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    pet_index: i32,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.world.selected = if pet_index < 0 {
            s.world.selected
        } else {
            pet_index as usize % VILLAGER_COUNT
        };
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldReset(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.brain.reset();
        s.world.reset();
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldSave(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
) -> u8 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok()) {
        Some(s) => match s.world.save() {
            Ok(saved) => saved as u8,
            Err(_) => 0,
        },
        None => 0,
    }
}
