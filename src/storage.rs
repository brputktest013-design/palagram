use crate::model::AppState;

const KEY: &str = "palagram_rs_v1";
const ME_SESSION: &str = "palagram_rs_session";
const ME_LAST: &str = "palagram_rs_last";
const PROFILE: &str = "palagram_profile_v1";

fn local() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn session() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}

pub fn load() -> AppState {
    let Some(storage) = local() else {
        return AppState::default().normalized();
    };
    let Ok(Some(raw)) = storage.get_item(KEY) else {
        return AppState::default().normalized();
    };
    serde_json::from_str::<AppState>(&raw)
        .map(AppState::normalized)
        .unwrap_or_else(|_| AppState::default().normalized())
}

pub fn save(state: &AppState) {
    let Some(storage) = local() else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(state) {
        let _ = storage.set_item(KEY, &raw);
    }
}

pub fn load_me() -> Option<String> {
    let from_session = session().and_then(|s| s.get_item(ME_SESSION).ok().flatten());
    match from_session {
        Some(value) if !value.is_empty() => Some(value),
        _ => local()
            .and_then(|s| s.get_item(ME_LAST).ok().flatten())
            .filter(|v| !v.is_empty()),
    }
}

pub fn save_me(name: Option<&str>) {
    if let Some(storage) = session() {
        match name {
            Some(n) => {
                let _ = storage.set_item(ME_SESSION, n);
            }
            None => {
                let _ = storage.remove_item(ME_SESSION);
            }
        }
    }
    if let Some(storage) = local() {
        match name {
            Some(n) => {
                let _ = storage.set_item(ME_LAST, n);
            }
            None => {
                let _ = storage.remove_item(ME_LAST);
            }
        }
    }
}

/// Сессия профиля, полученная при входе по коду. Нужна для смены ника
/// и имени без повторного запроса кода.
pub fn save_profile(session: &str, num: &str) {
    let Some(storage) = local() else {
        return;
    };
    let _ = storage.set_item(PROFILE, &format!("{session}|{num}"));
}

pub fn load_profile() -> Option<(String, String)> {
    let storage = local()?;
    let raw = storage.get_item(PROFILE).ok().flatten()?;
    let (session, num) = raw.split_once('|')?;
    if session.is_empty() || num.is_empty() {
        return None;
    }
    Some((session.to_string(), num.to_string()))
}

pub fn clear_profile() {
    if let Some(storage) = local() {
        let _ = storage.remove_item(PROFILE);
    }
}
