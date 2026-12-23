//! Синхронизация Palagram с Firebase (Firestore + Auth) через REST.
//!
//! Работает без Firebase SDK: конфиг читается из `firebase-config.json`,
//! вход — анонимный или по ключу, который выдаёт Telegram-бот после проверки кода.
//! Если конфига нет или он пустой, приложение остаётся полностью локальным.

use gloo_net::http::Request;
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use wasm_bindgen::JsValue;

use crate::model::{
    builtin_groups, AppState, Gift, GiftClaim, Group, Msg, Post, User, Verification,
    DELETED_NAME, MAIN_CHANNEL_ID, MAIN_GROUP_ID, MAIN_OWNER,
};

const CONFIG_KEY: &str = "palagram_fb_config";
const AUTH_KEY: &str = "palagram_fb_auth";
const CREDS_KEY: &str = "palagram_fb_creds";
const SENT_KEY: &str = "palagram_fb_sent";

thread_local! {
    static CFG_CACHE: RefCell<Option<Config>> = RefCell::new(None);
    /// Группы, чьи теги сейчас отправляются напрямую — их не перезаписываем
    /// устаревшим ответом RTDB во время синхронизации.
    static PENDING_TAGS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// Группы, чей профиль (название, аватар, описание, права) только что
    /// отправлен напрямую: не даём устаревшему снимку RTDB откатить его.
    static PENDING_META: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
    /// Хэш последнего полученного дерева /palagram: если оно не изменилось,
    /// не разбираем и не перерисовываем состояние (меньше нагрузки на UI).
    static RTDB_TREE_HASH: RefCell<Option<u64>> = RefCell::new(None);
}

fn cache_config(config: &Config) {
    CFG_CACHE.with(|slot| *slot.borrow_mut() = Some(config.clone()));
}

fn cached_config() -> Option<Config> {
    CFG_CACHE.with(|slot| slot.borrow().clone())
}

fn tags_pending(gid: &str) -> bool {
    PENDING_TAGS.with(|set| set.borrow().contains(gid))
}

fn meta_pending(gid: &str) -> bool {
    PENDING_META.with(|map| map.borrow().contains_key(gid))
}

#[derive(Clone, Debug, Default, Deserialize)]
struct AccountMirror {
    #[serde(default)]
    bal: u64,
    #[serde(default)]
    pid: String,
    #[serde(default)]
    nick: String,
    #[serde(default)]
    nicks: Vec<String>,
    #[serde(default)]
    banner: String,
    #[serde(default)]
    banner_type: String,
    #[serde(default)]
    num: String,
    #[serde(default, alias = "deleted")]
    deleted: Option<bool>,
    #[serde(default)]
    blocked: Option<bool>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    vf: Option<Vec<String>>,
    #[serde(default)]
    rank: Option<u8>,
    #[serde(default)]
    premium: Option<bool>,
    #[serde(default)]
    verified: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    #[serde(rename = "apiKey", alias = "api_key", default)]
    api_key: String,
    #[serde(rename = "projectId", alias = "project_id", default)]
    project_id: String,
    #[serde(rename = "databaseURL", alias = "database_url", default)]
    database_url: String,
    #[serde(default)]
    api: String,
}

impl Config {
    fn valid(&self) -> bool {
        let rtdb = self.database_url.starts_with("https://");
        let firestore = self.api_key.len() > 20
            && !self.api_key.contains("YOUR_")
            && !self.project_id.is_empty()
            && !self.project_id.contains("YOUR_");
        rtdb || firestore
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Auth {
    id_token: String,
    refresh_token: String,
    expires_at: f64,
    uid: String,
    #[serde(default)]
    email: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Creds {
    email: String,
    password: String,
}

/* ------------------------------ запуск ------------------------------ */

pub fn start(state: RwSignal<AppState>, me: RwSignal<Option<String>>) {
    spawn_local(async move {
        let mut config = load_config().await;
        let mut tick: u32 = 0;
        let mut last_error = String::new();
        loop {
            if config.is_none() && tick % 4 == 0 {
                config = load_config().await;
            }
            if let Some(cfg) = config.clone() {
                match sync_once(state, me, &cfg).await {
                    Ok(()) => last_error.clear(),
                    Err(error) => {
                        if error != last_error {
                            log(&format!("firebase: {error}"));
                            last_error = error;
                        }
                    }
                }
            }
            tick = tick.wrapping_add(1);
            TimeoutFuture::new(if config.is_some() { 4_000 } else { 15_000 }).await;
        }
    });
}

/// Запоминает ключ Firebase, полученный от бота. Со следующего цикла
/// синхронизация пойдёт уже в аккаунт этого пользователя.
pub fn set_login(email: &str, password: &str) {
    if email.is_empty() || password.is_empty() {
        return;
    }
    let creds = Creds {
        email: email.to_string(),
        password: password.to_string(),
    };
    if let Ok(raw) = serde_json::to_string(&creds) {
        storage_set(CREDS_KEY, &raw);
    }
    storage_remove(AUTH_KEY);
}

/// Выход: облачная сессия больше не используется.
pub fn clear_login() {
    storage_remove(AUTH_KEY);
    storage_remove(CREDS_KEY);
}

/* --------------------------- конфигурация --------------------------- */

async fn load_config() -> Option<Config> {
    if let Some(source) = crate::app::query_param("fb") {
        let text = if source.trim_start().starts_with('{') {
            Some(source)
        } else {
            let response = Request::get(&source).send().await.ok()?;
            if !response.ok() {
                return None;
            }
            response.text().await.ok()
        };
        if let Some(text) = text {
            if let Ok(config) = serde_json::from_str::<Config>(&text) {
                if config.valid() {
                    storage_set(CONFIG_KEY, &text);
                    apply_api(&config);
                    cache_config(&config);
                    return Some(config);
                }
            }
        }
    }
    // Свежий конфиг важнее кэша: так адрес API и база обновляются
    // без очистки данных приложения.
    let url = format!("firebase-config.json?v={}", js_sys::Date::now() as u64);
    if let Ok(response) = Request::get(&url).send().await {
        if response.ok() {
            if let Ok(text) = response.text().await {
                if let Ok(config) = serde_json::from_str::<Config>(&text) {
                    if config.valid() {
                        storage_set(CONFIG_KEY, &text);
                        apply_api(&config);
                        cache_config(&config);
                        return Some(config);
                    }
                }
            }
        }
    }
    if let Some(raw) = storage_get(CONFIG_KEY) {
        if let Ok(config) = serde_json::from_str::<Config>(&raw) {
            if config.valid() {
                apply_api(&config);
                cache_config(&config);
                return Some(config);
            }
        }
    }
    None
}

fn apply_api(config: &Config) {
    let api = config.api.trim();
    if !api.is_empty() {
        storage_set("palagram_api", api);
    }
}

/* ------------------------------ запросы ------------------------------ */

async fn send(request: Request) -> Result<Value, String> {
    let response = request
        .send()
        .await
        .map_err(|error| format!("сеть: {error}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let message = value
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("HTTP ошибка");
        return Err(format!("{message} ({status})"));
    }
    Ok(value)
}

fn fs_base(config: &Config) -> String {
    format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents",
        enc(&config.project_id)
    )
}

fn id_base() -> String {
    "https://identitytoolkit.googleapis.com/v1".into()
}

async fn identity(config: &Config, method: &str, body: Value) -> Result<Value, String> {
    let url = format!("{}/{}?key={}", id_base(), method, enc(&config.api_key));
    let request = Request::post(&url)
        .json(&body)
        .map_err(|error| error.to_string())?;
    send(request).await
}

async fn token_refresh(config: &Config, refresh: &str) -> Result<Auth, String> {
    let url = format!(
        "https://securetoken.googleapis.com/v1/token?key={}",
        enc(&config.api_key)
    );
    let body = format!("grant_type=refresh_token&refresh_token={}", enc(refresh));
    let request = Request::post(&url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .map_err(|error| error.to_string())?;
    let value = send(request).await?;
    let expires = value
        .get("expires_in")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| v.as_f64())
        })
        .unwrap_or(3600.0);
    Ok(Auth {
        id_token: text_field(&value, "id_token"),
        refresh_token: text_field(&value, "refresh_token"),
        expires_at: now_sec() + expires,
        uid: text_field(&value, "user_id"),
        email: String::new(),
    })
}

async fn sign_in(config: &Config, creds: &Creds) -> Result<Auth, String> {
    let value = identity(
        config,
        "accounts:signInWithPassword",
        json!({
            "email": creds.email,
            "password": creds.password,
            "returnSecureToken": true,
        }),
    )
    .await?;
    Ok(auth_from_idp(&value))
}

async fn sign_up_email(config: &Config, creds: &Creds) -> Result<Auth, String> {
    let value = identity(
        config,
        "accounts:signUp",
        json!({
            "email": creds.email,
            "password": creds.password,
            "returnSecureToken": true,
        }),
    )
    .await?;
    Ok(auth_from_idp(&value))
}

async fn sign_up_unknown(config: &Config) -> Result<Auth, String> {
    let value = identity(
        config,
        "accounts:signUp",
        json!({ "returnSecureToken": true }),
    )
    .await?;
    Ok(auth_from_idp(&value))
}

fn auth_from_idp(value: &Value) -> Auth {
    let expires = value
        .get("expiresIn")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| v.as_f64())
        })
        .unwrap_or(3600.0);
    Auth {
        id_token: text_field(value, "idToken"),
        refresh_token: text_field(value, "refreshToken"),
        expires_at: now_sec() + expires,
        uid: text_field(value, "localId"),
        email: String::new(),
    }
}

fn text_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

async fn ensure_auth(config: &Config) -> Result<Auth, String> {
    let creds = load_creds();
    let cached = load_auth();
    if let Some(auth) = cached {
        let same_user = match &creds {
            Some(c) => auth.email == c.email,
            None => auth.email.is_empty(),
        };
        if same_user && auth.expires_at > now_sec() + 60.0 && !auth.id_token.is_empty() {
            return Ok(auth);
        }
        if same_user && !auth.refresh_token.is_empty() {
            if let Ok(mut refreshed) = token_refresh(config, &auth.refresh_token).await {
                refreshed.email = auth.email;
                save_auth(&refreshed);
                return Ok(refreshed);
            }
        }
    }
    if let Some(creds) = creds {
        match sign_in(config, &creds).await {
            Ok(mut auth) => {
                auth.email = creds.email;
                save_auth(&auth);
                Ok(auth)
            }
            Err(error) if error.starts_with("EMAIL_NOT_FOUND") => {
                match sign_up_email(config, &creds).await {
                    Ok(mut auth) => {
                        auth.email = creds.email;
                        save_auth(&auth);
                        Ok(auth)
                    }
                    Err(error) => {
                        if error.starts_with("EMAIL_EXISTS") {
                            Err("Ключ Firebase не совпадает с аккаунтом".into())
                        } else {
                            Err(error)
                        }
                    }
                }
            }
            Err(error) => Err(error),
        }
    } else {
        let auth = sign_up_unknown(config).await?;
        save_auth(&auth);
        Ok(auth)
    }
}

fn load_creds() -> Option<Creds> {
    let raw = storage_get(CREDS_KEY)?;
    serde_json::from_str(&raw).ok()
}

fn load_auth() -> Option<Auth> {
    let raw = storage_get(AUTH_KEY)?;
    serde_json::from_str(&raw).ok()
}

fn save_auth(auth: &Auth) {
    if let Ok(raw) = serde_json::to_string(auth) {
        storage_set(AUTH_KEY, &raw);
    }
}

/* ----------------------------- Firestore ----------------------------- */

async fn list_docs(auth: &Auth, config: &Config, collection: &str) -> Result<Vec<Value>, String> {
    let mut documents = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let mut url = format!("{}/{}?pageSize=300", fs_base(config), collection);
        if let Some(token) = &page {
            url.push_str("&pageToken=");
            url.push_str(&enc(token));
        }
        let value = send(
            Request::get(&url)
                .header("Authorization", &format!("Bearer {}", auth.id_token))
                .build()
                .map_err(|error| error.to_string())?,
        )
        .await?;
        if let Some(list) = value.get("documents").and_then(Value::as_array) {
            documents.extend(list.iter().cloned());
        }
        page = value
            .get("nextPageToken")
            .and_then(Value::as_str)
            .map(str::to_string);
        if page.is_none() || documents.len() > 3_000 {
            break;
        }
    }
    Ok(documents)
}

async fn push_doc(
    auth: &Auth,
    config: &Config,
    collection: &str,
    id: &str,
    payload: &str,
    chat: Option<&str>,
    sent: &mut HashMap<String, u64>,
) -> Result<(), String> {
    let key = format!("{collection}/{id}");
    let signature = hash(payload) ^ chat.map(hash).unwrap_or(0);
    if sent.get(&key) == Some(&signature) {
        return Ok(());
    }
    let mut url = format!(
        "{}/{}/{}?updateMask.fieldPaths=json",
        fs_base(config),
        collection,
        enc(id)
    );
    let mut fields = serde_json::Map::new();
    fields.insert("json".into(), json!({ "stringValue": payload }));
    if let Some(chat) = chat {
        fields.insert("chat".into(), json!({ "stringValue": chat }));
        url.push_str("&updateMask.fieldPaths=chat");
    }
    let body = json!({ "fields": fields });
    send(
        Request::patch(&url)
            .header("Authorization", &format!("Bearer {}", auth.id_token))
            .json(&body)
            .map_err(|error| error.to_string())?,
    )
    .await?;
    sent.insert(key, signature);
    Ok(())
}

/* --------------------------- синхронизация --------------------------- */

async fn sync_once(
    state: RwSignal<AppState>,
    me: RwSignal<Option<String>>,
    config: &Config,
) -> Result<(), String> {
    let Some(name) = me.get_untracked() else {
        return Ok(());
    };
    if !config.database_url.trim().is_empty() {
        return sync_rtdb(state, &name, me, config).await;
    }
    let auth = ensure_auth(config).await?;
    let user_docs = list_docs(&auth, config, "users").await?;
    let post_docs = list_docs(&auth, config, "posts").await?;
    let message_docs = list_docs(&auth, config, "messages").await?;

    let remote_users = parse_docs::<User>(&user_docs);
    let remote_posts = parse_docs::<Post>(&post_docs);
    let remote_messages = parse_messages(&message_docs);

    state.update(|s| {
        merge_users(s, &name, remote_users);
        merge_posts(s, remote_posts);
        merge_messages(s, remote_messages);
    });

    push_all(state, &name, config, &auth).await?;
    Ok(())
}

/* --------------------- Realtime Database (REST) --------------------- */

async fn get_rtdb<T: DeserializeOwned>(url: &str) -> Result<Option<T>, String> {
    let response = Request::get(url)
        .send()
        .await
        .map_err(|error| format!("сеть: {error}"))?;
    let status = response.status();
    if status == 404 {
        return Ok(None);
    }
    let text = response.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("HTTP ошибка");
        return Err(format!("{message} ({status})"));
    }
    if text.trim().is_empty() || text.trim() == "null" {
        return Ok(None);
    }
    let value: Value =
        serde_json::from_str(&text).map_err(|_| "Firebase вернул не JSON".to_string())?;
    serde_json::from_value(value)
        .map(Some)
        .map_err(|error| format!("Разбор Firebase: {error}"))
}

fn rtdb_or_default<T: DeserializeOwned + Default>(
    result: Result<Option<Value>, String>,
) -> Result<T, String> {
    match result? {
        None | Some(Value::Null) => Ok(T::default()),
        Some(value) => serde_json::from_value(value)
            .map_err(|error| format!("Разбор Firebase: {error}")),
    }
}

/// Ставит изменившиеся пути в общую пачку для одного multi-path PATCH.
fn queue_rtdb_update(
    updates: &mut Vec<(String, u64, String, Value)>,
    sent: &HashMap<String, u64>,
    path: &str,
    value: Value,
) -> Result<(), String> {
    let raw = serde_json::to_string(&value).map_err(|error| error.to_string())?;
    let key = format!("rtdb/{path}");
    let signature = hash(&raw);
    if sent.get(&key) == Some(&signature) {
        return Ok(());
    }
    let clean = path.strip_suffix(".json").unwrap_or(path).to_string();
    updates.push((key, signature, clean, value));
    Ok(())
}

/// Отправляет все накопленные изменения одним атомарным PATCH к корню /palagram.
async fn flush_rtdb_updates(
    base: &str,
    updates: &[(String, u64, String, Value)],
    sent: &mut HashMap<String, u64>,
) -> Result<(), String> {
    if updates.is_empty() {
        return Ok(());
    }
    let mut body = serde_json::Map::new();
    for (_, _, path, value) in updates {
        let relative = path.strip_prefix("palagram/").unwrap_or(path);
        body.insert(relative.to_string(), value.clone());
    }
    let url = format!("{base}/palagram.json");
    send(
        Request::patch(&url)
            .json(&Value::Object(body))
            .map_err(|error| error.to_string())?,
    )
    .await?;
    for (key, signature, _, _) in updates {
        sent.insert(key.clone(), *signature);
    }
    Ok(())
}

async fn fetch_rtdb_tree(base: &str) -> Result<Option<Value>, String> {
    let url = format!("{base}/palagram.json");
    let response = Request::get(&url)
        .send()
        .await
        .map_err(|error| format!("сеть: {error}"))?;
    let status = response.status();
    if status == 404 {
        return Ok(None);
    }
    let text = response.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("HTTP ошибка");
        return Err(format!("{message} ({status})"));
    }
    let signature = hash(text.trim());
    let unchanged = RTDB_TREE_HASH.with(|slot| *slot.borrow() == Some(signature));
    if unchanged {
        return Ok(None);
    }
    let value: Value = if text.trim().is_empty() || text.trim() == "null" {
        Value::Object(serde_json::Map::new())
    } else {
        serde_json::from_str(&text).map_err(|_| "Firebase вернул не JSON".to_string())?
    };
    RTDB_TREE_HASH.with(|slot| *slot.borrow_mut() = Some(signature));
    Ok(Some(value))
}

fn rtdb_node<T: DeserializeOwned + Default>(
    tree: &mut serde_json::Map<String, Value>,
    key: &str,
) -> Result<T, String> {
    match tree.remove(key) {
        None | Some(Value::Null) => Ok(T::default()),
        Some(value) => serde_json::from_value(value)
            .map_err(|error| format!("Разбор Firebase: {error}")),
    }
}

async fn sync_rtdb(
    state: RwSignal<AppState>,
    me: &str,
    me_signal: RwSignal<Option<String>>,
    config: &Config,
) -> Result<(), String> {
    let base = config.database_url.trim_end_matches('/');
    // Один GET всего дерева вместо девяти параллельных запросов. Если дерево
    // не изменилось с прошлого тика, разбор и обновление состояния пропускаются.
    let mut final_me = me_signal
        .get_untracked()
        .filter(|nick| !nick.trim().is_empty())
        .unwrap_or_else(|| me.to_string());
    if let Some(tree_value) = fetch_rtdb_tree(base).await? {
        let mut tree = match tree_value {
            Value::Object(map) => map,
            _ => serde_json::Map::new(),
        };
        let users: HashMap<String, User> = rtdb_node(&mut tree, "users")?;
        let posts: HashMap<String, Post> = rtdb_node(&mut tree, "posts")?;
        let messages: HashMap<String, HashMap<String, Msg>> = rtdb_node(&mut tree, "messages")?;
        let mut gifts: HashMap<String, Gift> = rtdb_node(&mut tree, "gifts")?;
        for (id, gift) in gifts.iter_mut() {
            if gift.id.is_empty() {
                gift.id = id.clone();
            }
        }
        let claims: HashMap<String, HashMap<String, GiftClaim>> =
            rtdb_node(&mut tree, "gift_claims")?;
        let mut gift_claims: HashMap<String, Vec<GiftClaim>> = HashMap::new();
        for (nick, list) in claims {
            let mut items: Vec<GiftClaim> = list
                .into_iter()
                .map(|(id, mut claim)| {
                    if claim.key.trim().is_empty() {
                        claim.key = id.clone();
                    }
                    if claim.id.is_empty() {
                        claim.id = id;
                    }
                    claim
                })
                .collect();
            items.sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
            gift_claims.insert(nick, items);
        }
        let mut verifications: HashMap<String, Verification> =
            rtdb_node(&mut tree, "verifications")?;
        for (id, verification) in verifications.iter_mut() {
            if verification.id.is_empty() {
                verification.id = id.clone();
            }
        }
        let balances: HashMap<String, AccountMirror> = rtdb_node(&mut tree, "accounts")?;
        let remote_groups: HashMap<String, Group> = rtdb_node(&mut tree, "groups")?;
        let remote_tags: HashMap<String, HashMap<String, String>> =
            rtdb_node(&mut tree, "group_tags")?;
        let me_pid = state.with_untracked(|s| {
            s.users
                .get(me)
                .map(|user| user.pid.clone())
                .unwrap_or_default()
        });
        let my_mirror = balances.values().find(|mirror| {
            (!me_pid.is_empty() && mirror.pid == me_pid)
                || mirror.nick.eq_ignore_ascii_case(me)
                || mirror.nicks.iter().any(|nick| nick.eq_ignore_ascii_case(me))
        });
        // Ник могли изменить в боте или админке — забираем его из зеркала.
        let renamed = my_mirror
            .map(|mirror| mirror.nick.trim().to_lowercase())
            .filter(|nick| {
                !nick.is_empty()
                    && nick.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !nick.eq_ignore_ascii_case(me)
            });
        final_me = renamed.clone().unwrap_or_else(|| me.to_string());
        let me_blocked = my_mirror
            .map(|mirror| mirror.blocked == Some(true))
            .unwrap_or(false);
        let my_gifts = gift_claims
            .iter()
            .find(|(nick, _)| nick.eq_ignore_ascii_case(&final_me))
            .map(|(_, items)| items.clone())
            .unwrap_or_else(|| {
                gift_claims
                    .iter()
                    .find(|(nick, _)| nick.eq_ignore_ascii_case(me))
                    .map(|(_, items)| items.clone())
                    .unwrap_or_default()
            });

        state.update(|s| {
            if let Some(nick) = renamed.as_deref() {
                s.rename_user(me, nick);
            }
            s.gifts = gifts;
            s.my_gifts = my_gifts;
            s.gift_claims = gift_claims;
            s.verifications = verifications;
            merge_users(s, &final_me, users.into_values().collect());
            let mirrors: HashMap<String, AccountMirror> = balances
                .into_values()
                .filter_map(|mirror| {
                    let nick = mirror.nick.trim().to_lowercase();
                    (!nick.is_empty()).then_some((nick, mirror))
                })
                .collect();
            for user in s.users.values_mut() {
                if let Some(mirror) = mirrors.get(&user.n.to_lowercase()) {
                    user.bal = mirror.bal;
                    user.nicks = crate::model::normalize_nicks(&user.n, &mirror.nicks);
                    user.banner = mirror.banner.clone();
                    user.banner_type = mirror.banner_type.clone();
                    if !mirror.pid.is_empty() {
                        user.pid = mirror.pid.clone();
                    }
                    if !mirror.num.is_empty() {
                        user.num = mirror.num.clone();
                    }
                    let owner = user.n.eq_ignore_ascii_case(crate::model::OWNER)
                        || user.n.eq_ignore_ascii_case(crate::model::MAIN_OWNER);
                    if mirror.deleted.unwrap_or(false) {
                        user.del = true;
                        user.dn = DELETED_NAME.into();
                        user.ver = false;
                        user.prem = false;
                        user.rank = 0;
                        user.vf.clear();
                    } else {
                        user.del = false;
                        if let Some(name) = mirror
                            .name
                            .as_deref()
                            .map(str::trim)
                            .filter(|name| !name.is_empty())
                        {
                            user.dn = name.to_string();
                        }
                        user.vf = mirror.vf.clone().unwrap_or_default();
                        if let Some(rank) = mirror.rank {
                            if !owner {
                                user.rank = rank;
                            }
                        }
                        if let Some(verified) = mirror.verified {
                            user.ver = verified || owner;
                        }
                        if let Some(premium) = mirror.premium {
                            user.prem = premium || owner;
                        }
                    }
                }
            }
            // Аккаунты, созданные через бота, тоже должны появляться в приложении.
            for (nick, mirror) in &mirrors {
                if mirror.deleted.unwrap_or(false) || mirror.blocked == Some(true) {
                    continue;
                }
                if let std::collections::hash_map::Entry::Vacant(entry) = s.users.entry(nick.clone())
                {
                    let display = mirror
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                        .unwrap_or(nick.as_str())
                        .to_string();
                    entry.insert(User {
                        n: nick.clone(),
                        dn: display,
                        num: mirror.num.clone(),
                        nicks: crate::model::normalize_nicks(&nick, &mirror.nicks),
                        banner: mirror.banner.clone(),
                        banner_type: mirror.banner_type.clone(),
                        pid: mirror.pid.clone(),
                        bal: mirror.bal,
                        rank: mirror.rank.unwrap_or(0),
                        prem: mirror.premium.unwrap_or(false),
                        ver: mirror.verified.unwrap_or(false),
                        hue: crate::model::hue(nick),
                        seen: js_sys::Date::now(),
                        ..Default::default()
                    });
                }
            }
            merge_posts(s, posts.into_values().collect());
            merge_remote_groups(s, &final_me, remote_groups, remote_tags);
            s.ensure_official_chats(&final_me);
            let mut flat = Vec::new();
            for (hex_chat, list) in messages {
                if let Some(chat) = unhex(&hex_chat) {
                    for msg in list.into_values() {
                        flat.push((chat.clone(), msg));
                    }
                }
            }
            merge_messages(s, flat);
        });

        if renamed.is_some() {
            crate::storage::save_me(Some(&final_me));
            me_signal.set(Some(final_me.clone()));
        }

        if me_blocked {
            // Блокировка из админки сразу завершает сессию в приложении.
            crate::storage::save_me(None);
            crate::storage::clear_profile();
            me_signal.set(None);
            return Ok(());
        }
    }

    let me = final_me.as_str();
    let snapshot = state.get_untracked();
    let mut sent = load_sent();
    // Все изменившиеся узлы отправляются одним multi-path PATCH.
    let mut updates: Vec<(String, u64, String, Value)> = Vec::new();
    if let Some(user) = snapshot.users.get(me) {
        let value = serde_json::to_value(user).map_err(|error| error.to_string())?;
        queue_rtdb_update(
            &mut updates,
            &sent,
            &format!("palagram/users/{}.json", enc(me)),
            value,
        )?;
    }
    for post in snapshot.feed.iter().rev().take(200) {
        let value = serde_json::to_value(post).map_err(|error| error.to_string())?;
        queue_rtdb_update(
            &mut updates,
            &sent,
            &format!("palagram/posts/{}.json", post.id),
            value,
        )?;
    }
    for (chat, messages) in snapshot.msgs.iter() {
        let mine = chat.starts_with('#') || chat.split('|').any(|part| part == me);
        if !mine {
            continue;
        }
        let chat_id = hex(chat);
        for msg in messages.iter().rev().take(200) {
            let value = serde_json::to_value(msg).map_err(|error| error.to_string())?;
            queue_rtdb_update(
                &mut updates,
                &sent,
                &format!("palagram/messages/{chat_id}/{}.json", msg.id),
                value,
            )?;
        }
    }
    for group in snapshot.groups.values() {
        let member = group.own == me || group.m.iter().any(|nick| nick == me);
        if !member {
            continue;
        }
        let can_push_meta = group.own == me
            || (group.is_builtin() && group.can_edit_info(me));
        if can_push_meta {
            let value = group_meta_value(group)?;
            queue_rtdb_update(
                &mut updates,
                &sent,
                &format!("palagram/groups/{}.json", enc(&group.id)),
                value,
            )?;
        }
    }
    flush_rtdb_updates(base, &updates, &mut sent).await?;
    save_sent(&sent);
    Ok(())
}

fn unhex(value: &str) -> Option<String> {
    if value.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for index in (0..value.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&value[index..index + 2], 16).ok()?);
    }
    String::from_utf8(bytes).ok()
}

fn parse_docs<T: for<'de> Deserialize<'de>>(docs: &[Value]) -> Vec<T> {
    docs.iter()
        .filter_map(|doc| {
            doc.pointer("/fields/json/stringValue")
                .and_then(Value::as_str)
        })
        .filter_map(|raw| serde_json::from_str::<T>(raw).ok())
        .collect()
}

fn parse_messages(docs: &[Value]) -> Vec<(String, Msg)> {
    docs.iter()
        .filter_map(|doc| {
            let chat = doc
                .pointer("/fields/chat/stringValue")
                .and_then(Value::as_str)?;
            let raw = doc.pointer("/fields/json/stringValue")?.as_str()?;
            let msg = serde_json::from_str::<Msg>(raw).ok()?;
            Some((chat.to_string(), msg))
        })
        .collect()
}

fn merge_users(state: &mut AppState, me: &str, remote: Vec<User>) {
    for mut user in remote {
        if user.n.is_empty() {
            continue;
        }
        if user.dn.is_empty() {
            user.dn = user.n.clone();
        }
        if let Some(local) = state.users.get_mut(&user.n) {
            if user.n == me {
                merge_me(local, &user);
            } else {
                let mute = local.mute.clone();
                *local = user;
                local.mute = mute;
            }
        } else {
            state.users.insert(user.n.clone(), user);
        }
    }
}

fn merge_me(local: &mut User, remote: &User) {
    // Публичные поля берём с сервера, только если там более свежая запись.
    if remote.seen <= local.seen {
        return;
    }
    if !remote.dn.is_empty() {
        local.dn = remote.dn.clone();
    }
    local.rank = if local.n.eq_ignore_ascii_case(crate::model::OWNER) {
        10
    } else {
        remote.rank
    };
    local.del = remote.del;
    local.ver = remote.ver;
    let owner = local.n.eq_ignore_ascii_case(crate::model::OWNER)
        || local.n.eq_ignore_ascii_case(crate::model::MAIN_OWNER);
    local.prem = remote.prem || owner;
    local.vf = remote.vf.clone();
    if !remote.bio.is_empty() {
        local.bio = remote.bio.clone();
    }
    local.hue = remote.hue;
    local.ts = remote.ts;
    local.nf = remote.nf.clone();
    local.tags = remote.tags.clone();
    local.seen = remote.seen;
}

fn group_meta_value(group: &Group) -> Result<Value, String> {
    let mut value = serde_json::to_value(group).map_err(|error| error.to_string())?;
    if let Some(object) = value.as_object_mut() {
        // Теги живут в отдельном узле group_tags и не должны затираться
        // при обновлении профиля группы.
        object.remove("tags");
        object.remove("left");
    }
    Ok(value)
}

async fn put_node(base: &str, path: &str, value: &Value) -> Result<(), String> {
    let url = format!("{base}/{path}");
    send(
        Request::put(&url)
            .json(value)
            .map_err(|error| error.to_string())?,
    )
    .await?;
    Ok(())
}

async fn ensure_config() -> Option<Config> {
    if let Some(config) = cached_config() {
        return Some(config);
    }
    let config = load_config().await?;
    cache_config(&config);
    Some(config)
}

/// Сразу отправляет профиль группы/канала (название, аватар, описание,
/// участники, админы) в RTDB. Официальные чаты может менять их владелец и
/// администраторы с правом редактирования, обычные — участники после
/// локального изменения состава или прав.
pub fn push_group_meta(state: RwSignal<AppState>, me: RwSignal<Option<String>>, gid: String) {
    let token = js_sys::Date::now();
    PENDING_META.with(|map| {
        map.borrow_mut().insert(gid.clone(), token);
    });
    spawn_local(async move {
        let mut pushed = false;
        let result = async {
            let Some(config) = ensure_config().await else {
                return;
            };
            let base = config.database_url.trim_end_matches('/');
            if !base.starts_with("https://") {
                return;
            }
            let current_me = me.get_untracked().unwrap_or_default();
            let group = state.with_untracked(|s| s.groups.get(&gid).cloned());
            let Some(group) = group else {
                return;
            };
            if group.is_builtin()
                && group.own != current_me
                && !group.is_admin(&current_me)
            {
                return;
            }
            if group.own != current_me
                && !group.m.iter().any(|nick| nick == &current_me)
                && !group.left
            {
                return;
            }
            if let Ok(value) = group_meta_value(&group) {
                pushed = put_node(
                    base,
                    &format!("palagram/groups/{}.json", enc(&gid)),
                    &value,
                )
                .await
                .is_ok();
            }
        };
        result.await;
        // Даём следующему циклу синхронизации (раз в 4 c) увидеть уже
        // записанные данные, затем снимаем защиту от устаревшего снимка.
        if pushed {
            TimeoutFuture::new(4_500).await;
        }
        PENDING_META.with(|map| {
            let mut map = map.borrow_mut();
            if map.get(&gid).copied() == Some(token) {
                map.remove(&gid);
            }
        });
    });
}

/// Сразу отправляет тег одного участника в RTDB, не затирая остальные теги.
pub fn push_group_tags(
    state: RwSignal<AppState>,
    me: RwSignal<Option<String>>,
    gid: String,
    nick: String,
    tag: String,
) {
    PENDING_TAGS.with(|set| {
        set.borrow_mut().insert(gid.clone());
    });
    spawn_local(async move {
        let result = async {
            let Some(config) = ensure_config().await else {
                return;
            };
            let base = config.database_url.trim_end_matches('/');
            if !base.starts_with("https://") {
                return;
            }
            let current_me = me.get_untracked().unwrap_or_default();
            let allowed = state.with_untracked(|s| {
                s.groups.get(&gid).is_some_and(|group| {
                    let member = group.m.iter().any(|m| m == &current_me);
                    let target_member = group.m.iter().any(|m| m == &nick);
                    (member && nick == current_me) || (group.own == current_me && target_member)
                })
            });
            if !allowed {
                return;
            }
            let value = Value::String(tag.trim().to_string());
            let _ = put_node(
                base,
                &format!(
                    "palagram/group_tags/{}/{}.json",
                    enc(&gid),
                    enc(&nick)
                ),
                &value,
            )
            .await;
        };
        result.await;
        PENDING_TAGS.with(|set| {
            set.borrow_mut().remove(&gid);
        });
    });
}

fn merge_remote_groups(
    state: &mut AppState,
    me: &str,
    remote_groups: HashMap<String, Group>,
    remote_tags: HashMap<String, HashMap<String, String>>,
) {
    for (gid, mut remote) in remote_groups {
        if gid.is_empty() || meta_pending(&gid) {
            continue;
        }
        remote.id = gid.clone();
        let builtin = gid == MAIN_GROUP_ID || gid == MAIN_CHANNEL_ID;
        let template = builtin_groups()
            .into_iter()
            .find(|group| group.id == gid);
        if !builtin && remote.own.trim().is_empty() && remote.m.is_empty() {
            continue;
        }
        if builtin {
            let Some(tpl) = template.clone() else {
                continue;
            };
            if let Some(local) = state.groups.get_mut(&gid) {
                // Официальные чаты: владелец — Хирос Клод, тип фиксирован,
                // название/аватар/описание меняют владелец и админы с правом
                // редактирования, а состав только пополняется.
                if !remote.dn.trim().is_empty() {
                    local.dn = remote.dn.clone();
                } else if local.dn.trim().is_empty() {
                    local.dn = tpl.dn.clone();
                }
                local.k = tpl.k.clone();
                local.own = MAIN_OWNER.into();
                local.hue = if remote.hue != 0 { remote.hue } else { tpl.hue };
                local.av = remote.av.clone();
                local.left = false;
                if !remote.d.trim().is_empty() {
                    local.d = remote.d.clone();
                }
                local.adm = remote.adm.clone();
                local.adm.remove(MAIN_OWNER);
                local.adm.retain(|nick, _| {
                    nick != MAIN_OWNER && local.m.iter().any(|m| m == nick)
                });
                for member in &remote.m {
                    if !local.m.iter().any(|m| m == member) {
                        local.m.push(member.clone());
                    }
                }
                local.adm.retain(|nick, _| local.m.iter().any(|m| m == nick));
            } else {
                let mut group = tpl;
                if !remote.dn.trim().is_empty() {
                    group.dn = remote.dn;
                }
                group.av = remote.av;
                if remote.hue != 0 {
                    group.hue = remote.hue;
                }
                group.adm = remote.adm.clone();
                group.adm.remove(MAIN_OWNER);
                if !remote.d.trim().is_empty() {
                    group.d = remote.d;
                }
                group.m = remote.m;
                state.groups.insert(gid.clone(), group);
            }
        } else if let Some(local) = state.groups.get_mut(&gid) {
            let still_member = remote.m.iter().any(|m| m == me);
            if local.left {
                // Пользователя снова добавили в группу/канал.
                if still_member {
                    local.left = false;
                    local.dn = remote.dn.clone();
                    local.k = if remote.k == "c" { "c".into() } else { "g".into() };
                    local.own = remote.own.clone();
                    local.hue = remote.hue;
                    local.av = remote.av.clone();
                    local.d = remote.d.clone();
                    local.adm = remote.adm.clone();
                    local.adm.remove(&local.own);
                    local.m = remote.m.clone();
                }
            } else if local.own != me {
                if !still_member && local.m.iter().any(|m| m == me) {
                    // Исключили из группы/канала.
                    local.left = true;
                    local.m.retain(|m| m != me);
                    local.adm.remove(me);
                    local.tags.remove(me);
                } else if still_member {
                    local.dn = if remote.dn.trim().is_empty() {
                        local.dn.clone()
                    } else {
                        remote.dn.clone()
                    };
                    local.k = if remote.k == "c" { "c".into() } else { "g".into() };
                    local.own = remote.own.clone();
                    local.hue = remote.hue;
                    local.av = remote.av.clone();
                    local.d = remote.d.clone();
                    local.adm = remote.adm.clone();
                    local.adm.remove(&local.own);
                    local.adm.retain(|nick, _| remote.m.iter().any(|m| m == nick));
                    local.m = remote.m.clone();
                    local.left = false;
                }
            } else if local.own == me {
                // Владелец подтягивает изменения состава (например, выход
                // участника), которые другой пользователь записал в RTDB.
                if !remote.dn.trim().is_empty() {
                    local.dn = remote.dn.clone();
                }
                local.k = if remote.k == "c" { "c".into() } else { "g".into() };
                local.hue = remote.hue;
                local.av = remote.av.clone();
                local.d = remote.d.clone();
                local.adm = remote.adm.clone();
                local.adm.remove(&local.own);
                local.adm.retain(|nick, _| remote.m.iter().any(|m| m == nick));
                local.m = remote.m.clone();
                local.left = false;
            }
        } else if remote.own == me || remote.m.iter().any(|m| m == me) {
            remote.tags.clear();
            remote.left = false;
            remote.adm.remove(&remote.own);
            state.groups.insert(gid.clone(), remote);
        }
    }
    for (gid, map) in remote_tags {
        if gid.is_empty() || tags_pending(&gid) {
            continue;
        }
        let Some(group) = state.groups.get_mut(&gid) else {
            continue;
        };
        for (nick, value) in map {
            if value.trim().is_empty() {
                group.tags.remove(&nick);
            } else {
                group.tags.insert(nick, value);
            }
        }
    }
}

fn merge_posts(state: &mut AppState, remote: Vec<Post>) {
    for post in remote {
        if post.id == 0 {
            continue;
        }
        if let Some(local) = state.feed.iter_mut().find(|p| p.id == post.id) {
            if !post.x.is_empty() {
                local.x = post.x;
            }
            if !post.n.is_empty() {
                local.n = post.n;
            }
            if post.ts > 0.0 {
                local.ts = post.ts;
            }
            union(&mut local.lk, &post.lk);
            union(&mut local.rt, &post.rt);
            union(&mut local.bm, &post.bm);
        } else {
            state.feed.push(post);
        }
    }
    state
        .feed
        .sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
}

fn merge_messages(state: &mut AppState, remote: Vec<(String, Msg)>) {
    for (chat, msg) in remote {
        if chat.is_empty() || msg.id == 0 {
            continue;
        }
        let list = state.msgs.entry(chat).or_default();
        if let Some(local) = list.iter_mut().find(|m| m.id == msg.id) {
            merge_msg(local, &msg);
        } else {
            list.push(msg);
        }
        list.sort_by_key(|m| m.id);
    }
}

fn merge_msg(local: &mut Msg, remote: &Msg) {
    if local.x.is_empty() {
        local.x = remote.x.clone();
    }
    if local.t.is_empty() {
        local.t = remote.t.clone();
    }
    if local.f.is_empty() {
        local.f = remote.f.clone();
    }
    local.rd |= remote.rd;
    local.ed |= remote.ed;
    if local.img.is_none() {
        local.img = remote.img.clone();
    }
    if local.v.is_none() {
        local.v = remote.v.clone();
    }
    if local.s.is_none() {
        local.s = remote.s.clone();
    }
}

fn union(target: &mut Vec<String>, source: &[String]) {
    for value in source {
        if !target.iter().any(|v| v == value) {
            target.push(value.clone());
        }
    }
}

async fn push_all(
    state: RwSignal<AppState>,
    me: &str,
    config: &Config,
    auth: &Auth,
) -> Result<(), String> {
    let snapshot = state.get_untracked();
    let mut sent = load_sent();
    if let Some(user) = snapshot.users.get(me) {
        if let Ok(raw) = serde_json::to_string(user) {
            push_doc(auth, config, "users", me, &raw, None, &mut sent).await?;
        }
    }
    for post in snapshot.feed.iter().rev().take(200) {
        if let Ok(raw) = serde_json::to_string(post) {
            push_doc(
                auth,
                config,
                "posts",
                &post.id.to_string(),
                &raw,
                None,
                &mut sent,
            )
            .await?;
        }
    }
    for (chat, messages) in snapshot.msgs.iter() {
        let mine = chat.starts_with('#') || chat.split('|').any(|part| part == me);
        if !mine {
            continue;
        }
        for msg in messages.iter().rev().take(200) {
            if let Ok(raw) = serde_json::to_string(msg) {
                let id = format!("{}_{}", hex(chat), msg.id);
                push_doc(auth, config, "messages", &id, &raw, Some(chat), &mut sent).await?;
            }
        }
    }
    save_sent(&sent);
    Ok(())
}

/* ------------------------------- утилиты ------------------------------ */

fn now_sec() -> f64 {
    js_sys::Date::now() / 1000.0
}

fn enc(value: &str) -> String {
    js_sys::encode_uri_component(value)
        .as_string()
        .unwrap_or_else(|| value.to_string())
}

fn hex(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn hash(value: &str) -> u64 {
    let mut hash = 1469598103934665603u64;
    for byte in value.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

fn log(message: &str) {
    web_sys::console::log_1(&JsValue::from_str(message));
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn storage_get(key: &str) -> Option<String> {
    storage()?.get_item(key).ok().flatten()
}

fn storage_set(key: &str, value: &str) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(key, value);
    }
}

fn storage_remove(key: &str) {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(key);
    }
}

fn load_sent() -> HashMap<String, u64> {
    storage_get(SENT_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_sent(sent: &HashMap<String, u64>) {
    let map = if sent.len() > 5_000 {
        HashMap::new()
    } else {
        sent.clone()
    };
    if let Ok(raw) = serde_json::to_string(&map) {
        storage_set(SENT_KEY, &raw);
    }
}
