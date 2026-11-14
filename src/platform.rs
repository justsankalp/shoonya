//! Browser plumbing: storage, keep-screen-on and full screen. Deliberately no sound or vibration.
use js_sys::{Function, Promise, Reflect};
use serde::{de::DeserializeOwned, Serialize};
use std::cell::RefCell;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};

pub fn now() -> f64 {
    js_sys::Date::now()
}

/* ---------- storage (every access may fail in private mode) ---------- */

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&storage()?.get_item(key).ok()??).ok()
}
pub fn save<T: Serialize>(key: &str, v: &T) {
    if let (Some(s), Ok(txt)) = (storage(), serde_json::to_string(v)) {
        let _ = s.set_item(key, &txt);
    }
}
pub fn remove(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}

/* ---------- keep the screen on ---------- */

thread_local! {
    static WAKE: RefCell<Option<JsValue>> = const { RefCell::new(None) };
}

pub fn wake_lock_supported() -> bool {
    web_sys::window()
        .and_then(|w| Reflect::get(&w.navigator(), &"wakeLock".into()).ok())
        .is_some_and(|v| !v.is_undefined())
}

/// Ask the browser to keep the screen on (released automatically if the page is hidden).
pub fn keep_screen_on() {
    let Some(w) = web_sys::window() else { return };
    let Ok(wl) = Reflect::get(&w.navigator(), &"wakeLock".into()) else { return };
    if wl.is_undefined() {
        return;
    }
    let Some(req) = Reflect::get(&wl, &"request".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) else { return };
    let Some(p) = req.call1(&wl, &"screen".into()).ok().and_then(|p| p.dyn_into::<Promise>().ok()) else { return };
    spawn_local(async move {
        if let Ok(sentinel) = JsFuture::from(p).await {
            WAKE.with(|s| *s.borrow_mut() = Some(sentinel));
        }
    });
}

pub fn let_screen_sleep() {
    if let Some(sentinel) = WAKE.with(|s| s.borrow_mut().take()) {
        if let Some(f) = Reflect::get(&sentinel, &"release".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) {
            let _ = f.call0(&sentinel);
        }
    }
}

/* ---------- full screen (hides the status bar) ---------- */

pub fn enter_fullscreen() {
    if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) {
        let _ = el.request_fullscreen();
    }
}

pub fn exit_fullscreen() {
    if let Some(d) = web_sys::window().and_then(|w| w.document()) {
        if d.fullscreen_element().is_some() {
            d.exit_fullscreen();
        }
    }
}
