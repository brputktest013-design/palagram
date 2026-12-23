use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::HtmlDivElement;

use crate::gift_catalog;
use crate::icons::{avatar_style, icon};
use crate::model::*;
use crate::storage;

#[path = "chat_common.rs"]
mod chat_common;
#[path = "chat_circle.rs"]
mod chat_circle;
#[path = "chat_ui.rs"]
mod chat_ui;
#[path = "chat_media.rs"]
mod chat_media;
#[path = "media_viewer.rs"]
mod media_viewer;
#[path = "settings_ui.rs"]
mod settings_ui;
#[path = "blacklist.rs"]
mod blacklist;
pub use blacklist::BlacklistModal;
pub use chat_ui::ChatView;
pub use media_viewer::MediaViewer;
pub use settings_ui::SettingsPage;

#[derive(Clone, Copy)]
struct Ctx {
    state: RwSignal<AppState>,
    me: RwSignal<Option<String>>,
    page: RwSignal<u8>,
    open_chat: RwSignal<Option<String>>,
    modal: RwSignal<Option<Modal>>,
    toast: RwSignal<Option<String>>,
    viewer: RwSignal<Option<Media>>,
    upgrade: RwSignal<Option<UpgradeAnim>>,
    upgrade_skip: RwSignal<bool>,
    /// Подарок, который нужно открыть в карточке при следующем открытии вкладки подарков.
    gift_focus: RwSignal<Option<(String, Option<String>)>>,
}

/// Состояние Telegram-анимации улучшения подарка.
#[derive(Clone)]
struct UpgradeSpinState {
    gift_id: String,
    tg: String,
    gift_name: String,
    variants: Vec<String>,
    /// Seed фона подарка (не зависит от модели).
    bg_seed: String,
    /// Итоговый seed фона из ответа сервера (независим от выпавшей модели).
    landed_bg: Arc<std::sync::Mutex<String>>,
    /// Индекс выпавшей модели + 1 (0 — ответ сервера ещё не пришёл).
    target: Arc<AtomicUsize>,
    /// Останавливалась ли лента на выпавшей модели.
    landed: Arc<AtomicBool>,
}

impl PartialEq for UpgradeSpinState {
    fn eq(&self, other: &Self) -> bool {
        self.gift_id == other.gift_id
            && self.tg == other.tg
            && self.gift_name == other.gift_name
            && self.variants == other.variants
            && self.bg_seed == other.bg_seed
            && Arc::ptr_eq(&self.landed_bg, &other.landed_bg)
            && Arc::ptr_eq(&self.target, &other.target)
    }
}

#[derive(Clone, PartialEq)]
struct UpgradeDoneState {
    claim: GiftClaim,
    spin: UpgradeSpinState,
}

#[derive(Clone, PartialEq)]
enum UpgradeAnim {
    Spinning(UpgradeSpinState),
    Done(UpgradeDoneState),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BackLayer {
    Global,
    Chat,
    Modal,
}

type BackHandler = Box<dyn Fn() -> bool>;

thread_local! {
    static BACK_HANDLERS: RefCell<Vec<(u64, BackLayer, BackHandler)>> = const { RefCell::new(Vec::new()) };
    static NEXT_BACK_ID: Cell<u64> = const { Cell::new(1) };
}

fn register_back_handler<F>(layer: BackLayer, handler: F) -> u64
where
    F: Fn() -> bool + 'static,
{
    let id = NEXT_BACK_ID.with(|cell| {
        let id = cell.get();
        cell.set(id + 1);
        id
    });
    BACK_HANDLERS.with(|handlers| {
        handlers.borrow_mut().push((id, layer, Box::new(handler)));
    });
    id
}

fn unregister_back_handler(id: u64) {
    BACK_HANDLERS.with(|handlers| {
        handlers.borrow_mut().retain(|(handler_id, _, _)| *handler_id != id);
    });
}

fn run_back_handlers(layer: BackLayer) -> bool {
    let ids: Vec<u64> = BACK_HANDLERS.with(|handlers| {
        handlers
            .borrow()
            .iter()
            .rev()
            .filter(|(_, handler_layer, _)| *handler_layer == layer)
            .map(|(id, _, _)| *id)
            .collect()
    });
    for id in ids {
        let handled = BACK_HANDLERS.with(|handlers| {
            handlers
                .borrow()
                .iter()
                .find(|(handler_id, _, _)| *handler_id == id)
                .map(|(_, _, handler)| handler())
                .unwrap_or(false)
        });
        if handled {
            return true;
        }
    }
    false
}

/// Системная кнопка «Назад» в APK: закрывает верхний слой приложения,
/// а не само приложение. Возвращает true, если событие обработано.
fn handle_back(ctx: Ctx) -> bool {
    if ctx.upgrade.get_untracked().is_some() {
        ctx.upgrade_skip.set(true);
        ctx.upgrade.set(None);
        return true;
    }
    if ctx.viewer.get_untracked().is_some() {
        ctx.viewer.set(None);
        return true;
    }
    if ctx.modal.get_untracked().is_some() {
        if run_back_handlers(BackLayer::Modal) {
            return true;
        }
        ctx.modal.set(None);
        return true;
    }
    if ctx.open_chat.get_untracked().is_some() {
        if run_back_handlers(BackLayer::Chat) {
            return true;
        }
        close_chat(ctx);
        return true;
    }
    if run_back_handlers(BackLayer::Global) {
        return true;
    }
    if ctx.page.get_untracked() != 1 {
        ctx.page.set(1);
        return true;
    }
    false
}

fn install_back_bridge(ctx: Ctx) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = Closure::<dyn Fn() -> JsValue>::new(move || {
        JsValue::from_bool(handle_back(ctx))
    });
    let _ = js_sys::Reflect::set(
        &window,
        &JsValue::from_str("__palagramBack"),
        callback.as_ref().unchecked_ref(),
    );
    callback.forget();
}

#[derive(Clone, PartialEq)]
enum Modal {
    NewChat,
    NewGroup(String),
    EditProfile,
    ChangeCode,
    Gifts,
    ChatMenu(String),
    Profile(String),
    ConfirmClearChats,
    ConfirmDeleteAccount,
    ConfirmDeleteChat(String),
    ConfirmClearMedia,
    Blacklist,
}

thread_local! {
    static LAST_ID: Cell<u64> = const { Cell::new(0) };
    static FRESH_IDS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

fn mark_fresh(id: u64) {
    FRESH_IDS.with(|set| {
        set.borrow_mut().insert(id);
    });
}

fn take_fresh(id: u64) -> bool {
    FRESH_IDS.with(|set| set.borrow_mut().remove(&id))
}

fn nid() -> u64 {
    let now = js_sys::Date::now() as u64;
    LAST_ID.with(|cell| {
        let next = now.max(cell.get() + 1);
        cell.set(next);
        next
    })
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn now_time() -> String {
    let d = js_sys::Date::new_0();
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

fn ago(ts: f64) -> String {
    let minutes = ((now_ms() - ts) / 60_000.0).max(0.0) as u64;
    if minutes < 1 {
        "сейчас".into()
    } else if minutes < 60 {
        format!("{minutes} мин")
    } else if minutes < 1440 {
        format!("{} ч", minutes / 60)
    } else {
        format!("{} д", minutes / 1440)
    }
}

fn date_label(ts: f64) -> String {
    let months = [
        "янв.",
        "февр.",
        "мар.",
        "апр.",
        "мая",
        "июн.",
        "июл.",
        "авг.",
        "сент.",
        "окт.",
        "нояб.",
        "дек.",
    ];
    let d = js_sys::Date::new(&JsValue::from_f64(ts));
    let month = (d.get_month() as usize).min(11);
    format!("{} {} {}", d.get_date(), months[month], d.get_full_year())
}

pub(crate) fn query_param(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| {
            search
                .trim_start_matches('?')
                .split('&')
                .find_map(|pair| pair.split_once('='))
                .and_then(|(name, value)| (name == key).then(|| value.to_string()))
        })
        .map(|raw| {
            js_sys::decode_uri_component(&raw)
                .ok()
                .and_then(|value| value.as_string())
                .unwrap_or(raw)
        })
}

fn is_bundled_app() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let host = window.location().host().unwrap_or_default();
    if host == "appassets.androidplatform.net" {
        return true;
    }
    if host == "localhost" || host == "127.0.0.1" {
        let native = js_sys::Reflect::get(&window, &JsValue::from_str("__palagramNative"))
            .ok()
            .and_then(|value| value.as_string());
        return native.as_deref() == Some("ios");
    }
    false
}

/// В APK адрес API фиксирован: старое значение из localStorage могло
/// остаться от тестовой сборки и ломать вход. Снаружи APK адрес можно
/// переопределить для локальной разработки.
fn api_base() -> String {
    let candidate = query_param("api").or_else(|| {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .and_then(|storage| storage.get_item("palagram_api").ok().flatten())
    });
    if let Some(value) = candidate {
        let value = value.trim().trim_end_matches('/');
        if is_bundled_app() {
            if value == "https://gramcord.online/palagram/tgbot.php"
                || value == "https://gramcord.online/palagram/api.php"
            {
                return value.to_string();
            }
        } else if value.starts_with("https://") {
            return value.to_string();
        }
    }
    "https://gramcord.online/palagram/tgbot.php".into()
}

fn api_endpoint(action: &str) -> String {
    let base = api_base();
    let separator = if base.contains('?') { '&' } else { '?' };
    format!("{base}{separator}a={action}")
}

async fn api_call(action: &str, body: Value) -> Result<Value, String> {
    let request = Request::post(&api_endpoint(action))
        .json(&body)
        .map_err(|_| "Не удалось подготовить запрос".to_string())?;
    let response = request.send().await.map_err(|error| {
        format!("Сервер бота недоступен ({error}). Отключите VPN или смените сеть и повторите.")
    })?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|_| "Сервер вернул пустой ответ".to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|_| {
        format!("Сервер вернул не JSON (HTTP {status}). Проверьте, что tgbot.php загружен.")
    })?;
    Ok(value)
}

fn api_error_text(value: &Value) -> String {
    let code = value.get("err").and_then(Value::as_str).unwrap_or("");
    match code {
        "not_found" => "Номер не найден. Откройте бота и получите номер.".into(),
        "not_linked" => {
            let bot = value.get("bot").and_then(Value::as_str).unwrap_or("");
            if bot.is_empty() {
                "Номер не привязан к Telegram. Отправьте боту /start.".into()
            } else {
                format!("Номер не привязан. Откройте @{bot} и отправьте /start.")
            }
        }
        "blocked" => "Аккаунт заблокирован администратором.".into(),
        "deleted" => "Аккаунт удалён. Восстановить его может администратор.".into(),
        "wait" => format!(
            "Код уже отправлен. Повторите через {} сек.",
            value.get("wait").and_then(Value::as_u64).unwrap_or(10)
        ),
        "send" => "Telegram не принял сообщение. Попробуйте ещё раз.".into(),
        "expired" => "Код истёк. Запросите новый в боте.".into(),
        "many" => "Слишком много попыток. Новый код будет доступен через 5 минут.".into(),
        "wrong" => match value.get("left").and_then(Value::as_u64) {
            Some(left) if left > 0 => format!("Неверный код. Осталось попыток: {left}."),
            _ => "Неверный код. Запросите новый.".into(),
        },
        "bad" => "Введите код из бота.".into(),
        "auth" => "Требуется вход администратора.".into(),
        "token" | "off" => "Бот не настроен на сервере.".into(),
        _ => "Не удалось войти. Попробуйте ещё раз.".into(),
    }
}

fn login_with_bot(ctx: Ctx, value: &Value) -> Result<(), String> {
    let account = value
        .get("account")
        .ok_or_else(|| "Сервер не вернул аккаунт".to_string())?;
    let num = account
        .get("num")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let raw_nick = account
        .get("nick")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let extra_nicks: Vec<String> = account
        .get("nicks")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let nick = if !raw_nick.is_empty()
        && raw_nick
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        raw_nick
    } else {
        let tail = &num[num.len().saturating_sub(4)..];
        format!("p{tail}")
    };
    let display = account
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&nick)
        .to_string();
    let rank = account.get("rank").and_then(Value::as_u64).unwrap_or(0) as u8;
    let premium = account
        .get("premium")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let verified = account
        .get("verified")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let deleted = account
        .get("deleted")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let vf: Vec<String> = account
        .get("vf")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let created = account
        .get("created")
        .and_then(Value::as_f64)
        .map(|seconds| seconds * 1000.0)
        .unwrap_or_else(now_ms);
    let balance = account.get("bal").and_then(Value::as_u64).unwrap_or(0);
    let pid = account
        .get("pid")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let owner = nick.eq_ignore_ascii_case(OWNER);
    let nicks = crate::model::normalize_nicks(&nick, &extra_nicks);
    let banner = account
        .get("banner")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let banner_type = account
        .get("banner_type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let secret = format!("bot:{num}");

    ctx.state.update(|s| {
        let user = s.users.entry(nick.clone()).or_insert_with(|| User {
            n: nick.clone(),
            dn: display.clone(),
            h: code_hash(&nick, &secret),
            ts: created,
            hue: hue(&nick),
            seen: now_ms(),
            ..Default::default()
        });
        user.dn = if deleted {
            DELETED_NAME.into()
        } else {
            display.clone()
        };
        user.del = deleted;
        if user.h.is_empty() {
            user.h = code_hash(&nick, &secret);
        }
        if user.hue == 0 {
            user.hue = hue(&nick);
        }
        user.rank = if deleted {
            0
        } else if owner {
            10
        } else {
            rank
        };
        user.ver = !deleted && (verified || owner);
        user.prem = !deleted && (premium || owner);
        user.vf = if deleted { Vec::new() } else { vf.clone() };
        user.nicks = nicks.clone();
        user.banner = if deleted {
            String::new()
        } else {
            banner.clone()
        };
        user.banner_type = if deleted {
            String::new()
        } else {
            banner_type.clone()
        };
        user.bal = balance;
        if !pid.is_empty() {
            user.pid = pid.clone();
        }
        if !num.is_empty() {
            user.num = num.clone();
        }
        if owner && !deleted && user.bio.is_empty() {
            user.bio = "Создатель Palagram. Пишу на Rust и делаю интерфейсы.".into();
        }
        user.seen = now_ms();
    });
    if let Some(fb) = value.get("fb") {
        let email = fb.get("email").and_then(Value::as_str).unwrap_or("");
        let password = fb.get("password").and_then(Value::as_str).unwrap_or("");
        if !email.is_empty() && !password.is_empty() {
            crate::firebase::set_login(email, password);
        }
    }
    if let Some(session) = value.get("session").and_then(Value::as_str) {
        if !session.is_empty() {
            storage::save_profile(session, &num);
        }
    }
    storage::save_me(Some(&nick));
    ctx.me.set(Some(nick));
    ctx.page.set(1);
    ctx.open_chat.set(None);
    Ok(())
}

fn copy_text(text: &str) {
    if let Some(window) = web_sys::window() {
        let promise = window.navigator().clipboard().write_text(text);
        spawn_local(async move {
            let _ = JsFuture::from(promise).await;
        });
    }
}

fn show_toast(ctx: Ctx, message: impl Into<String>) {
    let message = message.into();
    ctx.toast.set(Some(message.clone()));
    let toast = ctx.toast;
    spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(2200).await;
        if toast.get_untracked().as_deref() == Some(message.as_str()) {
            toast.set(None);
        }
    });
}

fn profile_error_text(value: &Value) -> String {
    match value.get("err").and_then(Value::as_str).unwrap_or("") {
        "nick" => "Ник: 5–32 символов, латиница, цифры и _.".into(),
        "nick_busy" => "Этот ник уже занят.".into(),
        "name" => "Имя: от 1 до 40 символов.".into(),
        "auth" => "Сессия истекла. Выйдите и войдите заново.".into(),
        "blocked" => "Аккаунт заблокирован.".into(),
        "deleted" => "Аккаунт удалён.".into(),
        "upload_type" => "Поддерживаются фото JPG/PNG/WebP и видео MP4/WebM.".into(),
        "upload_size" => "Файл слишком большой: фото до 2 МБ, видео до 4 МБ.".into(),
        "upload_write" => "Не удалось сохранить баннер на сервере.".into(),
        _ => "Не удалось сохранить профиль.".into(),
    }
}

fn install_profile_banner(
    ctx: Ctx,
    file: web_sys::File,
    is_video: bool,
    banner: RwSignal<String>,
    banner_type: RwSignal<String>,
    busy: RwSignal<bool>,
    error: RwSignal<String>,
) {
    if busy.get_untracked() {
        return;
    }
    let Some((session, _)) = storage::load_profile() else {
        error.set("Чтобы менять баннер, войдите заново по коду из бота.".into());
        return;
    };
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    busy.set(true);
    error.set(String::new());
    spawn_local(async move {
        let prepared = if is_video {
            crate::media::prepare_banner_video(&file).await
        } else {
            crate::media::prepare_banner_photo(&file).await
        };
        let data = match prepared {
            Ok(data) => data,
            Err(message) => {
                busy.set(false);
                error.set(message);
                return;
            }
        };
        match api_call(
            "profile_banner",
            json!({ "session": session, "data": data.clone() }),
        )
        .await
        {
            Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                let new_banner = value
                    .get("banner")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let new_type = value
                    .get("banner_type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                banner_media_set(&new_banner, &data);
                banner.set(new_banner.clone());
                banner_type.set(new_type.clone());
                ctx.state.update(|s| {
                    if let Some(user) = s.users.get_mut(&me) {
                        user.banner = new_banner;
                        user.banner_type = new_type;
                    }
                });
                busy.set(false);
                show_toast(ctx, "Баннер установлен");
            }
            Ok(value) => {
                busy.set(false);
                error.set(profile_error_text(&value));
            }
            Err(message) => {
                busy.set(false);
                error.set(message);
            }
        }
    });
}

fn remove_profile_banner(
    ctx: Ctx,
    banner: RwSignal<String>,
    banner_type: RwSignal<String>,
    busy: RwSignal<bool>,
    error: RwSignal<String>,
) {
    if busy.get_untracked() {
        return;
    }
    let Some((session, _)) = storage::load_profile() else {
        error.set("Чтобы менять баннер, войдите заново по коду из бота.".into());
        return;
    };
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    busy.set(true);
    error.set(String::new());
    let old_banner = banner.get_untracked();
    spawn_local(async move {
        match api_call(
            "profile_banner",
            json!({ "session": session, "remove": true }),
        )
        .await
        {
            Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                banner_media_forget(&old_banner);
                banner.set(String::new());
                banner_type.set(String::new());
                ctx.state.update(|s| {
                    if let Some(user) = s.users.get_mut(&me) {
                        user.banner.clear();
                        user.banner_type.clear();
                    }
                });
                busy.set(false);
                show_toast(ctx, "Баннер удалён");
            }
            Ok(value) => {
                busy.set(false);
                error.set(profile_error_text(&value));
            }
            Err(message) => {
                busy.set(false);
                error.set(message);
            }
        }
    });
}

thread_local! {
    /// Готовые data URL баннеров по их публичному адресу. Храним только данные:
    /// сигналы привязаны к компоненту и уничтожаются вместе с ним.
    static BANNER_MEDIA: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

fn banner_file_name(url: &str) -> String {
    let clean = url.split(['?', '#']).next().unwrap_or(url);
    let name = clean.rsplit('/').next().unwrap_or("").trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
    {
        return String::new();
    }
    name.to_string()
}

fn banner_media_get(url: &str) -> Option<String> {
    BANNER_MEDIA.with(|cache| cache.borrow().get(url).cloned())
}

fn banner_media_set(url: &str, data: &str) {
    if url.is_empty() {
        return;
    }
    BANNER_MEDIA.with(|cache| {
        cache.borrow_mut().insert(url.to_string(), data.to_string());
    });
}

fn banner_media_forget(url: &str) {
    BANNER_MEDIA.with(|cache| {
        cache.borrow_mut().remove(url);
    });
}

/// Загружает баннер через API: в APK запрос идёт через нативный мост
/// с резервным маршрутом, поэтому работает даже если домен заблокирован.
async fn load_banner_media(url: &str) -> Result<String, String> {
    let name = banner_file_name(url);
    if name.is_empty() {
        return Err("not_found".into());
    }
    let value = api_call("banner_file", json!({ "file": name })).await?;
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("err")
            .and_then(Value::as_str)
            .unwrap_or("not_found")
            .to_string());
    }
    let data = value
        .get("data")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if data.is_empty() {
        return Err("not_found".into());
    }
    Ok(data)
}

/// Фон шапки профиля: фото или видео из баннера пользователя.
#[component]
fn BannerMedia(banner: String, banner_type: String) -> impl IntoView {
    let src = RwSignal::new(banner_media_get(&banner));
    if src.get_untracked().is_none() {
        let url = banner.clone();
        spawn_local(async move {
            let value = match load_banner_media(&url).await {
                Ok(data) => data,
                // Файл не найден — остаётся стандартная обложка, без иконки битой картинки.
                Err(err) if err == "not_found" => String::new(),
                // Сеть недоступна — пробуем прямой адрес как последний вариант.
                Err(_) => url.clone(),
            };
            banner_media_set(&url, &value);
            // Компонент мог исчезнуть, пока шёл запрос: не трогаем удалённый сигнал.
            if !src.is_disposed() {
                src.set(Some(value));
            }
        });
    }
    let is_video = banner_type == "video";
    move || {
        if src.is_disposed() {
            return ().into_any();
        }
        let Some(source) = src.get() else {
            return ().into_any();
        };
        if source.is_empty() {
            return ().into_any();
        }
        if is_video {
            view! {
                <video
                    class="cov-media"
                    src=source
                    autoplay=true
                    loop=true
                    muted=true
                    playsinline=true
                    preload="metadata"
                ></video>
            }
            .into_any()
        } else {
            view! { <img class="cov-media" src=source alt=""/> }.into_any()
        }
    }
}

/// Применяет изменения профиля локально, перенося чаты при смене ника.
fn apply_profile(
    ctx: Ctx,
    old_nick: &str,
    final_nick: &str,
    name: &str,
    bio: &str,
    hue_value: u16,
) {
    let target = if final_nick.is_empty() {
        old_nick
    } else {
        final_nick
    };
    if old_nick != target {
        ctx.state.update(|s| {
            s.rename_user(old_nick, target);
        });
        storage::save_me(Some(target));
        ctx.me.set(Some(target.to_string()));
    }
    ctx.state.update(|s| {
        if let Some(user) = s.users.get_mut(target) {
            user.dn = name.to_string();
            user.bio = bio.to_string();
            user.hue = hue_value;
            user.seen = now_ms();
            user.pu = now_ms();
        }
    });
}

fn ensure_user_chats(state: &mut AppState, me: &str) {
    state.msgs.entry(dm_key(me, me)).or_default();
    let robot_key = dm_key(me, ROBOT);
    if !state.msgs.contains_key(&robot_key) {
        state.msgs.insert(
            robot_key,
            vec![Msg {
                id: nid(),
                f: ROBOT.into(),
                x: "Привет! Я Palagram Robots 🤖\nЯ помогу создать собственного бота. Отправьте /newbot, чтобы начать, или /help — список команд.".into(),
                t: now_time(),
                rd: false,
                ..Default::default()
            }],
        );
    }
    state.ensure_official_chats(me);
}

fn mark_read(state: &mut AppState, me: &str, chat: &str) {
    let key = state.chat_key(me, chat);
    if let Some(messages) = state.msgs.get_mut(&key) {
        for message in messages.iter_mut() {
            if message.f != me {
                message.rd = true;
            }
        }
    }
}

fn open_chat(ctx: Ctx, name: &str) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let target = ctx.state.with_untracked(|s| {
        if s.users.contains_key(name) || s.groups.contains_key(name) {
            name.to_string()
        } else {
            s.resolve_nick(name)
        }
    });
    let name = target.as_str();
    if !ctx
        .state
        .with_untracked(|s| s.users.contains_key(name) || s.groups.contains_key(name))
    {
        return;
    }
    if !ctx.state.with_untracked(|s| s.is_group(name)) {
        let key = dm_key(&me, name);
        ctx.state.update(|s| {
            s.msgs.entry(key).or_default();
        });
    }
    ctx.state.update(|s| mark_read(s, &me, name));
    ctx.open_chat.set(Some(name.to_string()));
}

/// Закрывает чат с анимацией ухода вправо, как в Telegram.
fn close_chat(ctx: Ctx) {
    let Some(expected) = ctx.open_chat.get_untracked() else {
        return;
    };
    let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("chat"))
    else {
        ctx.open_chat.set(None);
        return;
    };
    let _ = element.class_list().add_1("closing");
    spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(220).await;
        if ctx.open_chat.get_untracked().as_deref() == Some(expected.as_str()) {
            ctx.open_chat.set(None);
        }
    });
}

fn send_message(ctx: Ctx, chat: &str, raw: &str) {
    let _ = send_message_full(ctx, chat, raw, None, None);
}

/// Добавляет сообщение в чат. Поддерживает ответ (`rp`) и вложение (`media`).
/// Возвращает `true`, если сообщение действительно отправлено.
fn send_message_full(
    ctx: Ctx,
    chat: &str,
    raw: &str,
    rp: Option<u64>,
    media: Option<Media>,
) -> bool {
    let Some(me) = ctx.me.get_untracked() else {
        return false;
    };
    let denied_channel = ctx.state.with_untracked(|s| {
        s.groups
            .get(chat)
            .is_some_and(|group| !group.can_post(&me))
    });
    if denied_channel {
        show_toast(ctx, "Публиковать могут только администраторы канала");
        return false;
    }
    let text = raw.trim_end().to_string();
    if media.is_none() && text.trim().is_empty() {
        return false;
    }
    let key = ctx.state.with_untracked(|s| s.chat_key(&me, chat));
    let rp = rp.filter(|target| {
        ctx.state.with_untracked(|s| {
            s.messages(&me, chat)
                .iter()
                .any(|message| message.id == *target)
        })
    });
    let own = me == chat;
    let id = nid();
    let has_media = media.is_some();
    let bot_text = if chat == ROBOT && !has_media && !text.trim().is_empty() {
        Some(text.clone())
    } else {
        None
    };
    let message = Msg {
        id,
        f: me.clone(),
        x: text,
        t: now_time(),
        rd: own,
        rp,
        media,
        ..Default::default()
    };
    mark_fresh(id);
    ctx.state.update(|s| {
        s.msgs.entry(key).or_default().push(message);
    });
    if let Some(text) = bot_text {
        bot_reply(ctx, me, text);
    }
    true
}

fn collect_media_ids<'a>(messages: impl Iterator<Item = &'a Msg>) -> Vec<String> {
    messages
        .filter_map(|message| message.media.as_ref().map(|media| media.id.clone()))
        .filter(|id| !id.is_empty())
        .collect()
}

fn delete_media_ids(ids: Vec<String>) {
    if ids.is_empty() {
        return;
    }
    spawn_local(async move {
        crate::media::delete_many(ids).await;
    });
}

fn bot_reply(ctx: Ctx, me: String, text: String) {
    spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(650).await;
        if ctx.me.get_untracked().as_deref() != Some(me.as_str()) {
            return;
        }
        let answer;
        let lower = text.to_lowercase();
        if lower.starts_with("/newbot") {
            let name = text
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .trim_start_matches('@')
                .to_lowercase();
            if name.is_empty() {
                answer = "Напишите так: /newbot имя_бота\nНапример: /newbot helper".into();
            } else if name.chars().count() < 3
                || name.chars().count() > 20
                || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                answer = "Ник бота: 3–20 символов, буквы, цифры и «_».".into();
            } else if ctx.state.with_untracked(|s| s.nick_taken(&name)) {
                answer = format!("Ник @{name} уже занят. Выберите другой.");
            } else {
                let n = name.clone();
                let owner = me.clone();
                let hue = hue(&n);
                ctx.state.update(|s| {
                    s.users.insert(
                        n.clone(),
                        User {
                            n: n.clone(),
                            dn: n.clone(),
                            h: "!".into(),
                            ts: now_ms(),
                            rank: 1,
                            ver: false,
                            prem: false,
                            bio: format!("Бот пользователя @{owner}."),
                            hue,
                            seen: now_ms(),
                            bot: true,
                            sys: false,
                            owner: Some(owner.clone()),
                            ..Default::default()
                        },
                    );
                });
                open_chat(ctx, &name);
                answer = format!(
                    "Готово! Бот @{name} создан.\nОн появился в ваших чатах. Управлять им можно здесь, в Palagram Robots."
                );
            }
        } else if lower.starts_with("/help") || text.trim() == "/start" {
            answer = "Команды Palagram Robots:\n/help — список команд\n/newbot ник — создать бота\n/about — о Palagram".into();
        } else if lower.starts_with("/about") {
            answer = "Palagram — локальный клиент с лентой, чатами, профилем и настройками. Эта версия написана на Rust + WebAssembly.".into();
        } else {
            answer =
                "Я понимаю команды. Отправьте /help, чтобы увидеть список, или /newbot ник — чтобы создать бота."
                    .into();
        }
        let open = ctx.open_chat.get_untracked().as_deref() == Some(ROBOT);
        let key = dm_key(&me, ROBOT);
        let id = nid();
        mark_fresh(id);
        ctx.state.update(|s| {
            s.msgs.entry(key).or_default().push(Msg {
                id,
                f: ROBOT.into(),
                x: answer,
                t: now_time(),
                rd: open,
                ..Default::default()
            });
        });
    });
}

fn is_online(user: &User) -> bool {
    !user.del && now_ms() - user.seen < 120_000.0
}

fn profile_id(name: &str) -> String {
    crate::model::pid(name)
}

fn group_digits(value: u64) -> String {
    let raw = value.to_string();
    let mut out = String::new();
    for (index, ch) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(ch);
    }
    out
}

fn grams_label(value: u64) -> String {
    let n = value % 100;
    let word = if (11..=14).contains(&n) {
        "грамм"
    } else {
        match value % 10 {
            2..=4 => "грамма",
            _ => "грамм",
        }
    };
    format!("{} {word}", group_digits(value))
}

fn gift_buy_error_text(value: &Value) -> String {
    match value.get("err").and_then(Value::as_str).unwrap_or("") {
        "auth" => "Сессия истекла. Выйдите и войдите заново по коду из бота.".into(),
        "blocked" => "Аккаунт заблокирован администратором.".into(),
        "deleted" => "Аккаунт удалён. Покупка недоступна.".into(),
        "owned" => "Этот подарок уже есть в вашей коллекции.".into(),
        "sold_out" => "Тираж подарка закончился.".into(),
        "no_money" => {
            let balance = value.get("balance").and_then(Value::as_u64).unwrap_or(0);
            let price = value.get("price").and_then(Value::as_u64).unwrap_or(0);
            if price > balance {
                format!(
                    "Недостаточно грамм: не хватает {}.",
                    grams_label(price - balance)
                )
            } else {
                "Недостаточно грамм на балансе.".into()
            }
        }
        "not_live" | "gift" => "Подарок недоступен для покупки.".into(),
        "off" => "Покупки временно недоступны: сервер не настроен.".into(),
        _ => "Не удалось оформить покупку. Попробуйте ещё раз.".into(),
    }
}

fn gift_upgrade_error_text(value: &Value) -> String {
    match value.get("err").and_then(Value::as_str).unwrap_or("") {
        "auth" => "Сессия истекла. Выйдите и войдите заново по коду из бота.".into(),
        "blocked" => "Аккаунт заблокирован администратором.".into(),
        "deleted" => "Аккаунт удалён. Улучшение недоступно.".into(),
        "not_owned" => "Сначала купите этот подарок.".into(),
        "no_upgrades" => "У этого подарка пока нет улучшений.".into(),
        "already_upgraded" => "Этот подарок уже улучшен. Улучшить его можно только один раз.".into(),
        "no_money" => {
            let balance = value.get("balance").and_then(Value::as_u64).unwrap_or(0);
            let price = value.get("price").and_then(Value::as_u64).unwrap_or(0);
            if price > balance {
                format!(
                    "Недостаточно грамм: не хватает {}.",
                    grams_label(price - balance)
                )
            } else {
                "Недостаточно грамм на балансе.".into()
            }
        }
        "gift" => "Подарок не найден.".into(),
        "off" => "Улучшения временно недоступны: сервер не настроен.".into(),
        _ => "Не удалось улучшить подарок. Попробуйте ещё раз.".into(),
    }
}

fn gift_give_error_text(value: &Value) -> String {
    match value.get("err").and_then(Value::as_str).unwrap_or("") {
        "auth" => "Сессия истекла. Выйдите и войдите заново по коду из бота.".into(),
        "blocked" => "Аккаунт заблокирован администратором.".into(),
        "deleted" => "Аккаунт удалён. Дарение недоступно.".into(),
        "to" => "Укажите корректный ник получателя (5–32 символов: латиница, цифры, _).".into(),
        "self" => "Нельзя подарить подарок самому себе.".into(),
        "user" => "Получатель не найден или недоступен.".into(),
        "not_owned" => "Этого подарка нет в вашей коллекции.".into(),
        "target_owned" => "У получателя уже есть такой подарок.".into(),
        "gift" | "off" => "Не удалось передать подарок. Попробуйте ещё раз.".into(),
        _ => "Не удалось подарить подарок. Попробуйте ещё раз.".into(),
    }
}

fn gift_status_error_text(value: &Value) -> String {
    match value.get("err").and_then(Value::as_str).unwrap_or("") {
        "auth" => "Сессия истекла. Выйдите и войдите заново по коду из бота.".into(),
        "blocked" => "Аккаунт заблокирован администратором.".into(),
        "deleted" => "Аккаунт удалён. Статус недоступен.".into(),
        "premium" => "Премиум-статус доступен только пользователям с Premium.".into(),
        "not_owned" => "Этого подарка нет в вашей коллекции.".into(),
        "gift" | "off" => "Не удалось изменить статус. Попробуйте ещё раз.".into(),
        _ => "Не удалось изменить премиум-статус. Попробуйте ещё раз.".into(),
    }
}

fn gift_claim_matches_key(claim: &GiftClaim, key: &str) -> bool {
    let key = key.trim();
    if key.is_empty() {
        return true;
    }
    claim.key_or_id() == key
}

fn apply_gift_status(ctx: Ctx, gid: &str, claim_key: &str, on: bool, value: &Value) {
    let me = ctx.me.get_untracked().unwrap_or_default();
    if me.is_empty() {
        return;
    }
    let account = value.get("account").cloned();
    ctx.state.update(|state| {
        let key = state
            .gift_claims
            .keys()
            .find(|key| key.eq_ignore_ascii_case(&me))
            .cloned()
            .unwrap_or_else(|| me.clone());
        if let Some(list) = state.gift_claims.get_mut(&key) {
            for claim in list.iter_mut() {
                claim.ps = on && claim.id == gid && gift_claim_matches_key(claim, claim_key);
            }
        }
        for claim in state.my_gifts.iter_mut() {
            claim.ps = on && claim.id == gid && gift_claim_matches_key(claim, claim_key);
        }
        if let Some(user) = state.users.get_mut(&me) {
            if let Some(account) = account.as_ref() {
                if let Some(bal) = account.get("bal").and_then(Value::as_u64) {
                    user.bal = bal;
                }
                if let Some(prem) = account.get("premium").and_then(Value::as_bool) {
                    user.prem = prem;
                }
            } else if on {
                user.prem = true;
            }
        }
    });
}

fn apply_gift_give(
    ctx: Ctx,
    me: &str,
    to: &str,
    gid: &str,
    source_key: &str,
    claim: &GiftClaim,
) {
    ctx.state.update(|state| {
        let me_key = state
            .gift_claims
            .keys()
            .find(|key| key.eq_ignore_ascii_case(me))
            .cloned()
            .unwrap_or_else(|| me.to_string());
        let remove_source = |item: &GiftClaim| {
            item.id == gid && gift_claim_matches_key(item, source_key)
        };
        if let Some(list) = state.gift_claims.get_mut(&me_key) {
            list.retain(|item| !remove_source(item));
        }
        state.my_gifts.retain(|item| !remove_source(item));
        let to_key = state
            .gift_claims
            .keys()
            .find(|key| key.eq_ignore_ascii_case(to))
            .cloned()
            .unwrap_or_else(|| to.to_string());
        let list = state.gift_claims.entry(to_key).or_default();
        let mut given = claim.clone();
        if given.key.trim().is_empty() {
            given.key = given.id.clone();
        }
        given.ps = false;
        given.gf = me.to_string();
        let given_key = given.key_or_id();
        list.retain(|item| item.key_or_id() != given_key);
        list.insert(0, given);
    });
}

fn apply_gift_claim_update(ctx: Ctx, gid: &str, value: &Value, bought: bool) {
    let new_balance = value.pointer("/account/bal").and_then(Value::as_u64);
    let new_claim: Option<GiftClaim> = value
        .get("claim")
        .cloned()
        .and_then(|raw| serde_json::from_value(raw).ok())
        .map(|mut claim: GiftClaim| {
            if claim.key.trim().is_empty() {
                claim.key = claim.id.clone();
            }
            claim
        });
    let new_left = value.pointer("/gift/left").and_then(Value::as_i64);
    let me = ctx.me.get_untracked().unwrap_or_default();
    if me.is_empty() {
        return;
    }
    ctx.state.update(|state| {
        if let Some(balance) = new_balance {
            if let Some(user) = state.users.get_mut(&me) {
                user.bal = balance;
            }
        }
        if let Some(claim) = new_claim {
            let claim_key = claim.key_or_id();
            let upsert = |list: &mut Vec<GiftClaim>| {
                if let Some(existing) = list
                    .iter_mut()
                    .find(|item| item.key_or_id() == claim_key)
                {
                    *existing = claim.clone();
                } else {
                    list.insert(0, claim.clone());
                }
                list.sort_by(|a, b| {
                    b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal)
                });
            };
            upsert(&mut state.my_gifts);
            let key = state
                .gift_claims
                .keys()
                .find(|key| key.eq_ignore_ascii_case(&me))
                .cloned()
                .unwrap_or_else(|| me.clone());
            let list = state.gift_claims.entry(key).or_default();
            upsert(list);
        }
        if bought {
            if let Some(gift) = state.gifts.get_mut(gid) {
                if gift.limited() {
                    if let Some(left) = new_left {
                        gift.left = left;
                    } else {
                        gift.left = (gift.left - 1).max(0);
                    }
                }
            }
        }
    });
}

fn apply_gift_purchase(ctx: Ctx, gid: &str, value: &Value) {
    apply_gift_claim_update(ctx, gid, value, true);
}

fn apply_gift_upgrade(ctx: Ctx, gid: &str, value: &Value) {
    apply_gift_claim_update(ctx, gid, value, false);
}

fn gift_variants(gift: &Gift) -> Vec<String> {
    if !gift.u.is_empty() {
        gift.u.clone()
    } else {
        gift_catalog::variants_for(&gift.tg)
    }
}

fn claim_variants(state: &AppState, claim: &GiftClaim) -> Vec<String> {
    if let Some(gift) = state.gifts.get(&claim.id) {
        let list = gift_variants(gift);
        if !list.is_empty() {
            return list;
        }
    }
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    gift_catalog::variants_for(&tg)
}

fn claim_status_label(state: &AppState, claim: &GiftClaim) -> (bool, String) {
    let can_upgrade =
        claim.up == 0 && claim.un == 0 && !claim_variants(state, claim).is_empty();
    let status = if can_upgrade {
        "Улучшить".to_string()
    } else if claim.up > 0 || claim.un > 0 {
        if claim.num > 0 {
            format!("улучшен · №{}", claim.num)
        } else {
            "улучшен".to_string()
        }
    } else {
        "в коллекции".to_string()
    };
    (can_upgrade, status)
}

/// Карточка подарка для записи из коллекции, даже если подарок больше не в каталоге.
fn gift_from_claim(claim: &GiftClaim) -> Gift {
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    Gift {
        id: claim.id.clone(),
        e: claim.e.clone(),
        n: claim.n.clone(),
        img: claim.img.clone(),
        live: true,
        ts: claim.ts,
        tg: tg.clone(),
        base: gift_base_tgs(&claim.id),
        up: if tg.is_empty() {
            String::new()
        } else {
            format!("models/{tg}/")
        },
        ..Default::default()
    }
}

/// Палитры и мотивы фона в духе подарочных карточек Telegram.
const GIFT_THEMES: [(&str, &str, &str, &str); 12] = [
    ("#5b21b6", "#be185d", "#fbbf24", "gft-dots"),
    ("#0e7490", "#1d4ed8", "#22d3ee", "gft-lines"),
    ("#065f46", "#0f766e", "#a3e635", "gft-waves"),
    ("#9a3412", "#b91c1c", "#f59e0b", "gft-stripes"),
    ("#312e81", "#7e22ce", "#c084fc", "gft-spark"),
    ("#164e63", "#0f172a", "#38bdf8", "gft-dots"),
    ("#831843", "#be123c", "#fb7185", "gft-spark"),
    ("#3f3f46", "#18181b", "#a1a1aa", "gft-lines"),
    ("#713f12", "#a16207", "#facc15", "gft-waves"),
    ("#134e4a", "#0d9488", "#5eead4", "gft-dots"),
    ("#1e3a8a", "#2563eb", "#93c5fd", "gft-stripes"),
    ("#4c1d95", "#2563eb", "#f472b6", "gft-lines"),
];

fn gift_theme(id: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let mut hash = 2166136261u32;
    for byte in id.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    GIFT_THEMES[(hash as usize) % GIFT_THEMES.len()]
}

fn gift_theme_style(id: &str, level: i64) -> String {
    gift_theme_style_for(id, level, "")
}

fn claim_backdrop_seed(claim: &GiftClaim) -> String {
    let stored = claim.bg.trim();
    let unique = crate::gift_bg::claim_seed(&claim.id, &claim.tg, claim.ts, claim.num);
    if stored.starts_with("v2:") || stored.starts_with("p:") {
        return stored.to_string();
    }
    if stored.is_empty() {
        // Старые коллекционные подарки без поля bg получают фон по независимому
        // от модели seed (уникальность подарка), а не по выпавшей модели.
        return unique;
    }
    if crate::gift_bg::uses_palette(&claim.id) {
        // Старые seed (например, «bg3») могли повторяться у разных копий —
        // смешиваем их с уникальным ключом копии, чтобы фоны различались.
        let key = claim.key.trim();
        return format!("{stored}:{key}:{unique}");
    }
    stored.to_string()
}

/// Каталожный Telegram-подарок (tg_<short>), а не кастомный подарок из админки.
fn is_catalog_tg_gift(id: &str) -> bool {
    let short = id.strip_prefix("tg_").unwrap_or("").trim();
    !short.is_empty()
        && !short.starts_with("gift_")
        && !short.chars().all(|ch| ch.is_ascii_digit())
}

/// Настоящий backdrop Telegram показываем у всех подарков: и в каталоге,
/// и в коллекции/профиле, чтобы фон был виден сразу и не зависел от модели.
fn gift_has_real_backdrop(_id: &str, _level: i64) -> bool {
    true
}

fn gift_theme_style_for(id: &str, level: i64, seed: &str) -> String {
    let (c1, c2, c3, _) = gift_theme(id);
    let mut style = format!("--g1:{c1};--g2:{c2};--g3:{c3};");
    if gift_has_real_backdrop(id, level) {
        if let Some(css) = crate::gift_bg::backdrop_css_for_seed(id, seed) {
            style.push_str("--gft-bg:");
            style.push_str(&css);
            style.push(';');
        }
    }
    style
}

fn gift_theme_class(id: &str, level: i64) -> String {
    gift_theme_class_for(id, level, "")
}

fn gift_theme_class_for(id: &str, level: i64, seed: &str) -> String {
    let (_, _, _, motif) = gift_theme(id);
    let real = if gift_has_real_backdrop(id, level)
        && crate::gift_bg::has_backdrop_for_seed(id, seed)
    {
        " gft-real"
    } else {
        ""
    };
    format!("gft-th {motif}{real}")
}

fn gift_short(id: &str) -> Option<&str> {
    let short = id.strip_prefix("tg_").unwrap_or(id).trim();
    if short.is_empty()
        || short.starts_with("gift_")
        || short.chars().all(|ch| ch.is_ascii_digit())
    {
        None
    } else {
        Some(short)
    }
}

fn gift_base_img(id: &str) -> Option<String> {
    gift_short(id).map(|short| format!("gifts/{short}.webp"))
}

fn gift_base_tgs(id: &str) -> String {
    gift_short(id)
        .map(|short| format!("tgs/by_name/{short}.tgs"))
        .unwrap_or_default()
}

fn gift_claim_tgs(claim: &GiftClaim) -> String {
    if !claim.tgs.trim().is_empty() {
        return claim.tgs.clone();
    }
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    if !claim.m.trim().is_empty() && !tg.is_empty() {
        format!("models/{tg}/{}.tgs", claim.m.trim())
    } else if !tg.is_empty() {
        format!("tgs/by_name/{tg}.tgs")
    } else {
        String::new()
    }
}

async fn fetch_tgs_json(url: &str) -> Option<JsValue> {
    let response = Request::get(url).send().await.ok()?;
    if !response.ok() {
        return None;
    }
    let bytes = response.binary().await.ok()?;
    let raw = if bytes.len() > 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut decoder = flate2::read::GzDecoder::new(&bytes[..]);
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut decoder, &mut out).ok()?;
        out
    } else {
        bytes
    };
    let text = String::from_utf8(raw).ok()?;
    js_sys::JSON::parse(&text).ok()
}

fn mount_lottie(el: &HtmlDivElement, data: JsValue) -> Option<JsValue> {
    let window = web_sys::window()?;
    let lottie = js_sys::Reflect::get(&window, &JsValue::from_str("lottie")).ok()?;
    if lottie.is_undefined() || lottie.is_null() {
        return None;
    }
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &JsValue::from_str("container"), el.as_ref()).ok()?;
    js_sys::Reflect::set(
        &options,
        &JsValue::from_str("renderer"),
        &JsValue::from_str("canvas"),
    )
    .ok()?;
    js_sys::Reflect::set(&options, &JsValue::from_str("loop"), &JsValue::TRUE).ok()?;
    js_sys::Reflect::set(&options, &JsValue::from_str("autoplay"), &JsValue::TRUE).ok()?;
    js_sys::Reflect::set(&options, &JsValue::from_str("animationData"), &data).ok()?;
    let settings = js_sys::Object::new();
    js_sys::Reflect::set(
        &settings,
        &JsValue::from_str("preserveAspectRatio"),
        &JsValue::from_str("xMidYMid meet"),
    )
    .ok()?;
    js_sys::Reflect::set(&settings, &JsValue::from_str("clearCanvas"), &JsValue::TRUE).ok()?;
    js_sys::Reflect::set(&options, &JsValue::from_str("rendererSettings"), &settings).ok()?;
    let load = js_sys::Reflect::get(&lottie, &JsValue::from_str("loadAnimation"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    load.call1(&lottie, &options).ok()
}

fn destroy_lottie(animation: JsValue) {
    if let Ok(destroy) = js_sys::Reflect::get(&animation, &JsValue::from_str("destroy")) {
        if let Some(destroy) = destroy.dyn_ref::<js_sys::Function>() {
            let _ = destroy.call0(&animation);
        }
    }
}

/// Живая TGS-модель поверх настоящего backdrop. Пока модель грузится,
/// показываем её webp-кадр, поэтому карточка никогда не остаётся пустой.
#[component]
fn GiftTgs(url: String, fallback: String) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    let loaded = RwSignal::new(false);
    let animation = send_wrapper::SendWrapper::new(std::rc::Rc::new(RefCell::new(None::<JsValue>)));

    {
        let animation = animation.clone();
        on_cleanup(move || {
            if let Some(animation) = animation.borrow_mut().take() {
                destroy_lottie(animation);
            }
        });
    }

    Effect::new(move |_| {
        let Some(el) = node.get() else {
            return;
        };
        let url = url.clone();
        let animation = animation.clone();
        if url.trim().is_empty() {
            return;
        }
        spawn_local(async move {
            let Some(data) = fetch_tgs_json(&url).await else {
                return;
            };
            if let Some(handle) = mount_lottie(&el, data) {
                *animation.borrow_mut() = Some(handle);
                gloo_timers::future::TimeoutFuture::new(60).await;
                loaded.set(true);
            }
        });
    });

    view! {
        <div class="gft-lottie" node_ref=node></div>
        {if fallback.trim().is_empty() {
            ().into_any()
        } else {
            view! {
                <img
                    class="gft-fallback"
                    class:gft-fallback-off=move || loaded.get()
                    src=fallback
                    alt=""
                />
            }
            .into_any()
        }}
    }
}

fn gift_claim_stage_art(claim: &GiftClaim) -> AnyView {
    let level = claim.un.max(0);
    let seed = claim_backdrop_seed(claim);
    let theme_class = format!("gft-art {}", gift_theme_class_for(&claim.id, level, &seed));
    let style = gift_theme_style_for(&claim.id, level, &seed);
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    let variant_img = if !claim.m.trim().is_empty() {
        gift_variant_img(&tg, &claim.m)
    } else {
        String::new()
    };
    let fallback = if !variant_img.trim().is_empty() {
        variant_img
    } else if claim.img.trim().is_empty() {
        gift_base_img(&claim.id).unwrap_or_default()
    } else {
        claim.img.clone()
    };
    let tgs = gift_model_url(&gift_claim_tgs(claim));
    view! {
        <div class=theme_class style=style>
            <GiftTgs url=tgs fallback=fallback/>
        </div>
    }
    .into_any()
}

fn gift_stage_art(gift: &Gift, claim: Option<&GiftClaim>) -> AnyView {
    if let Some(claim) = claim {
        return gift_claim_stage_art(claim);
    }
    let base_seed = format!("base:{}", gift.id);
    let theme_class = format!("gft-art {}", gift_theme_class_for(&gift.id, 0, &base_seed));
    let style = gift_theme_style_for(&gift.id, 0, &base_seed);
    let fallback = if gift.img.trim().is_empty() {
        gift_base_img(&gift.id).unwrap_or_default()
    } else {
        gift.img.clone()
    };
    let tgs = gift_model_url(&gift_base_tgs(&gift.id));
    view! {
        <div class=theme_class style=style>
            <GiftTgs url=tgs fallback=fallback/>
        </div>
    }
    .into_any()
}

fn gift_art(id: &str, img: &str, emoji: &str, class: &str) -> AnyView {
    gift_art_at(id, img, emoji, class, 0)
}

fn gift_static_art(
    id: &str,
    img: &str,
    _emoji: &str,
    class: &str,
    level: i64,
    seed: &str,
) -> AnyView {
    let theme_class = format!("{class} {}", gift_theme_class_for(id, level, seed));
    let style = gift_theme_style_for(id, level, seed);
    if img.trim().is_empty() {
        view! { <div class=theme_class style=style>{icon("gift", 40, false)}</div> }.into_any()
    } else {
        view! {
            <div class=theme_class style=style>
                <img src=img.to_string() alt="" loading="lazy"/>
            </div>
        }
        .into_any()
    }
}

fn gift_art_at(id: &str, img: &str, emoji: &str, class: &str, level: i64) -> AnyView {
    let fallback = if img.trim().is_empty() {
        gift_base_img(id).unwrap_or_default()
    } else {
        img.to_string()
    };
    let seed = format!("base:{id}:{level}");
    gift_static_art(id, &fallback, emoji, class, level, &seed)
}

const GIFT_MODEL_BASE: &str =
    "https://cdn.jsdelivr.net/gh/ssamy2/TelegramGiftsAssests@main/";

fn gift_model_url(path: &str) -> String {
    let path = path.trim();
    if path.starts_with("http://") || path.starts_with("https://") {
        path.to_string()
    } else {
        format!("{GIFT_MODEL_BASE}{}", path.trim_start_matches('/'))
    }
}

fn gift_variant_img(tg: &str, variant: &str) -> String {
    let tg = tg.trim();
    let variant = variant.trim();
    if tg.is_empty() || variant.is_empty() {
        String::new()
    } else {
        gift_model_url(&format!("models/{tg}/{variant}.webp"))
    }
}

fn gift_claim_art(claim: &GiftClaim, class: &str) -> AnyView {
    let base_img = if claim.img.trim().is_empty() {
        gift_base_img(&claim.id).unwrap_or_default()
    } else {
        claim.img.clone()
    };
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    let variant_img = if !claim.m.trim().is_empty() {
        gift_variant_img(&tg, &claim.m)
    } else {
        String::new()
    };
    let img = if variant_img.trim().is_empty() {
        base_img
    } else {
        variant_img
    };
    let seed = claim_backdrop_seed(claim);
    gift_static_art(&claim.id, &img, &claim.e, class, claim.un.max(1), &seed)
}

fn gift_static_img_src(id: &str, img: &str) -> String {
    if img.trim().is_empty() {
        gift_base_img(id).unwrap_or_default()
    } else {
        img.to_string()
    }
}

fn gift_claim_static_img(claim: &GiftClaim) -> String {
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    if !claim.m.trim().is_empty() {
        let variant = gift_variant_img(&tg, &claim.m);
        if !variant.trim().is_empty() {
            return variant;
        }
    }
    gift_static_img_src(&claim.id, &claim.img)
}

fn gift_card_backdrop(id: &str, level: i64, seed: &str) -> Option<(String, String)> {
    if !gift_has_real_backdrop(id, level) {
        return None;
    }
    Some((
        gift_theme_class_for(id, level, seed),
        gift_theme_style_for(id, level, seed),
    ))
}

/// Карточка подарка из коллекции в стиле сетки Telegram: стикер, лента №N
/// у улучшенных, без лишних подписей и кнопок.
fn gift_claim_grid_card(
    claim: &GiftClaim,
    can_upgrade: bool,
    show_backdrop: bool,
    onclick: impl Fn(web_sys::MouseEvent) + 'static,
) -> AnyView {
    let level = if show_backdrop {
        claim.un.max(1)
    } else {
        claim.un.max(0)
    };
    let seed = claim_backdrop_seed(claim);
    let (card_class, style) = match gift_card_backdrop(&claim.id, level, &seed) {
        Some((cls, style)) => (format!("gft-pcard {cls}"), style),
        None => ("gft-pcard".to_string(), String::new()),
    };
    let upgraded = claim.up > 0 || claim.un > 0;
    let ribbon = if upgraded {
        let text = if claim.num > 0 {
            format!("№{}", claim.num)
        } else {
            "улучшен".to_string()
        };
        view! { <span class="gft-pribbon"><span>{text}</span></span> }.into_any()
    } else {
        ().into_any()
    };
    let badge = if can_upgrade && !upgraded {
        view! { <span class="gft-pbadge up">"Улучшить"</span> }.into_any()
    } else {
        ().into_any()
    };
    let title = if claim.n.trim().is_empty() {
        "Подарок".to_string()
    } else {
        claim.n.clone()
    };
    let img = gift_claim_static_img(claim);
    let sticker = if img.trim().is_empty() {
        view! { icon("gift", 36, false) }.into_any()
    } else {
        view! { <img src=img loading="lazy" alt=""/> }.into_any()
    };
    view! {
        <button
            class=card_class
            style=style
            type="button"
            title=title
            on:click=onclick
        >
            {ribbon}
            <div class="gft-psticker">{sticker}</div>
            {badge}
        </button>
    }
    .into_any()
}

fn gift_live_sticker(gift: &Gift) -> AnyView {
    let fallback = gift_static_img_src(&gift.id, &gift.img);
    if fallback.trim().is_empty() {
        return view! {
            <div class="gft-dart">{icon("gift", 64, false)}</div>
        }
        .into_any();
    }
    let tgs = gift_model_url(&gift_base_tgs(&gift.id));
    view! {
        <div class="gft-dart">
            <GiftTgs url=tgs fallback=fallback/>
        </div>
    }
    .into_any()
}

fn gift_claim_live_sticker(claim: &GiftClaim) -> AnyView {
    let fallback = gift_claim_static_img(claim);
    if fallback.trim().is_empty() {
        return view! {
            <div class="gft-dart">{icon("gift", 64, false)}</div>
        }
        .into_any();
    }
    let tgs = gift_model_url(&gift_claim_tgs(claim));
    view! {
        <div class="gft-dart">
            <GiftTgs url=tgs fallback=fallback/>
        </div>
    }
    .into_any()
}

fn gift_claim_icon_src(claim: &GiftClaim) -> String {
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    if !claim.m.trim().is_empty() {
        let variant = gift_variant_img(&tg, &claim.m);
        if !variant.trim().is_empty() {
            return variant;
        }
    }
    if !claim.img.trim().is_empty() {
        return claim.img.clone();
    }
    gift_base_img(&claim.id).unwrap_or_default()
}

/// Оттенок (0–360) для hex-цвета фона подарка.
fn hex_hue(hex: &str) -> Option<u16> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()? as f64 / 255.0;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()? as f64 / 255.0;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()? as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d == 0.0 {
        return Some(0);
    }
    let h = if max == r {
        ((g - b) / d) % 6.0
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some(((h * 60.0).rem_euclid(360.0)).round() as u16)
}

/// Стиль обложки профиля: если в статус поставлен подарок, фон профиля
/// окрашивается в цвет его фона Telegram (как в профиле Telegram).
fn gift_cover_style(claim: Option<&GiftClaim>, hue: u16, enabled: bool) -> (String, bool) {
    if enabled {
        if let Some(claim) = claim {
            let seed = claim_backdrop_seed(claim);
            if let Some(css) = crate::gift_bg::backdrop_css_for_seed(&claim.id, &seed) {
                let base_hex = crate::gift_bg::backdrop_color_for_seed(&claim.id, &seed)
                    .unwrap_or("#7a4bb8");
                let cover_hue = hex_hue(base_hex).unwrap_or(hue);
                let (c1, c2, c3, _) = gift_theme(&claim.id);
                return (
                    format!(
                        "--h:{cover_hue};--gft-cover:{base_hex};--g1:{c1};--g2:{c2};--g3:{c3};--gft-bg:{css};"
                    ),
                    true,
                );
            }
        }
    }
    (format!("--h:{hue};"), false)
}

/// Значок Premium справа от ника: выбранный подарок вместо звёздочки.
fn premium_badge_view(claim: Option<&GiftClaim>) -> AnyView {
    match claim {
        Some(claim) => {
            let img = gift_claim_icon_src(claim);
            let title = if claim.n.trim().is_empty() {
                "Premium".to_string()
            } else {
                format!("Premium · {}", claim.n)
            };
            if img.trim().is_empty() {
                view! { <span class="pbadge pbg" title=title>{icon("gift", 13, false)}</span> }
                    .into_any()
            } else {
                view! {
                    <span class="pbadge pbg" title=title>
                        <img src=img alt=""/>
                    </span>
                }
                .into_any()
            }
        }
        None => view! { <span class="pbadge" title="Premium">"★"</span> }.into_any(),
    }
}

fn user_marks(
    user: Option<&User>,
    full: bool,
    state: &AppState,
    me: &str,
) -> AnyView {
    let mut marks: Vec<AnyView> = Vec::new();
    if let Some(user) = user {
        if user.del {
            return ().into_any();
        }
        if user.ver {
            marks.push(view! { <span class="vbadge" title="Верифицирован">"✓"</span> }.into_any());
        }
        for id in &user.vf {
            let Some(verification) = state.verifications.get(id) else {
                continue;
            };
            if !verification.live {
                continue;
            }
            let color = if verification.color.trim().is_empty() {
                "#4db8ff".to_string()
            } else {
                verification.color.trim().to_string()
            };
            let glyph = if verification.icon.trim().is_empty() {
                "✓".to_string()
            } else {
                verification.icon.trim().to_string()
            };
            let title = if verification.name.trim().is_empty() {
                "Верификация".to_string()
            } else {
                verification.name.trim().to_string()
            };
            let image = verification.image.trim().to_string();
            let is_image = !image.is_empty();
            marks.push(
                view! {
                    <span class="vbadge dyn" class:img=is_image style=format!("--c:{color}") title=title>
                        {if is_image {
                            view! { <img src=image alt="" loading="lazy"/> }.into_any()
                        } else {
                            glyph.into_any()
                        }}
                    </span>
                }
                .into_any(),
            );
        }
        if user.prem {
            let premium_gift = state.premium_gift_for(me, &user.n);
            marks.push(premium_badge_view(premium_gift.as_ref()));
        }
        if user.bot {
            marks.push(view! { <span class="botbadge">"BOT"</span> }.into_any());
        }
        let _ = full;
    }
    marks.collect_view().into_any()
}

/// Значок верификации поверх аватара: фото из админки, иначе эмодзи/галочка.
fn avatar_verification_mark(user: Option<&User>, state: &AppState) -> AnyView {
    let Some(user) = user else {
        return ().into_any();
    };
    if user.del {
        return ().into_any();
    }
    for id in &user.vf {
        let Some(verification) = state.verifications.get(id) else {
            continue;
        };
        if !verification.live {
            continue;
        }
        let title = if verification.name.trim().is_empty() {
            "Верификация".to_string()
        } else {
            verification.name.trim().to_string()
        };
        let image = verification.image.trim();
        if !image.is_empty() {
            return view! {
                <span class="av-vf" title=title>
                    <img src=image.to_string() alt=""/>
                </span>
            }
            .into_any();
        }
        let color = if verification.color.trim().is_empty() {
            "#4db8ff".to_string()
        } else {
            verification.color.trim().to_string()
        };
        let glyph = if verification.icon.trim().is_empty() {
            "✓".to_string()
        } else {
            verification.icon.trim().to_string()
        };
        return view! {
            <span class="av-vf" style=format!("--c:{color}") title=title>
                {glyph}
            </span>
        }
        .into_any();
    }
    if user.ver {
        return view! { <span class="av-vf" style="--c:#4db8ff" title="Верифицирован">"✓"</span> }
            .into_any();
    }
    ().into_any()
}

fn rich_text(text: &str) -> AnyView {
    let mut nodes: Vec<AnyView> = Vec::new();
    for (index, word) in text.split(' ').enumerate() {
        if index > 0 {
            nodes.push(view! { " " }.into_any());
        }
        if word.starts_with('#') || word.starts_with('@') {
            nodes.push(view! { <span class="tag">{word.to_string()}</span> }.into_any());
        } else {
            nodes.push(view! { {word.to_string()} }.into_any());
        }
    }
    nodes.collect_view().into_any()
}

/* ------------------------------- root ------------------------------- */

pub fn app_root() -> impl IntoView {
    let mut initial = storage::load();
    let initial_me = storage::load_me().filter(|name| initial.users.contains_key(name));
    if let Some(me) = initial_me.as_deref() {
        ensure_user_chats(&mut initial, me);
    }
    let state = RwSignal::new(initial);
    let me = RwSignal::new(initial_me);
    let page = RwSignal::new(
        web_sys::window()
            .and_then(|window| window.location().search().ok())
            .and_then(|search| {
                search
                    .trim_start_matches('?')
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("p="))
                    .and_then(|value| value.parse::<u8>().ok())
            })
            .filter(|value| *value <= 4)
            .unwrap_or(1),
    );
    let open_chat = RwSignal::new(None::<String>);
    if let Some(chat) = query_param("chat") {
        let exists =
            state.with_untracked(|s| s.users.contains_key(&chat) || s.groups.contains_key(&chat));
        if exists && me.get_untracked().is_some() {
            open_chat.set(Some(chat));
        }
    }
    let modal = RwSignal::new(None::<Modal>);
    let toast = RwSignal::new(None::<String>);
    let viewer = RwSignal::new(None::<Media>);
    let upgrade = RwSignal::new(None::<UpgradeAnim>);
    let upgrade_skip = RwSignal::new(false);
    let gift_focus = RwSignal::new(None::<(String, Option<String>)>);
    let ctx = Ctx {
        state,
        me,
        page,
        open_chat,
        modal,
        toast,
        viewer,
        upgrade,
        upgrade_skip,
        gift_focus,
    };
    provide_context(ctx);
    install_back_bridge(ctx);
    crate::firebase::start(state, me);

    Effect::new(move |_| {
        let Some(nick) = me.get() else {
            return;
        };
        if let Some((_, number)) = storage::load_profile() {
            state.update(|s| {
                if let Some(user) = s.users.get_mut(&nick) {
                    if user.num.is_empty() {
                        user.num = number;
                    }
                }
            });
        }
        spawn_local(async move {
            if let Ok(value) = api_call("account", json!({ "nick": nick })).await {
                if let Some(account) = value.get("account") {
                    let bal = account.get("bal").and_then(Value::as_u64).unwrap_or(0);
                    let premium = account
                        .get("premium")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let premium_price = account.get("premium_price").and_then(Value::as_u64);
                    let pid = account
                        .get("pid")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let deleted = account
                        .get("deleted")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let vf: Vec<String> = account
                        .get("vf")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    let extra_nicks: Vec<String> = account
                        .get("nicks")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    let nicks = crate::model::normalize_nicks(&nick, &extra_nicks);
                    let banner = account
                        .get("banner")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let banner_type = account
                        .get("banner_type")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    state.update(|s| {
                        if let Some(price) = premium_price {
                            s.premium_price = price;
                        }
                        let owner = nick.eq_ignore_ascii_case(OWNER)
                            || nick.eq_ignore_ascii_case(MAIN_OWNER);
                        if let Some(user) = s.users.get_mut(&nick) {
                            user.bal = bal;
                            user.nicks = nicks.clone();
                            user.banner = banner.clone();
                            user.banner_type = banner_type.clone();
                            if !pid.is_empty() {
                                user.pid = pid;
                            }
                            user.del = deleted;
                            if deleted {
                                user.dn = DELETED_NAME.into();
                                user.rank = 0;
                                user.ver = false;
                                user.prem = false;
                                user.vf.clear();
                                user.banner.clear();
                                user.banner_type.clear();
                            } else {
                                user.vf = vf;
                                user.prem = premium || owner;
                            }
                        }
                    });
                    if deleted {
                        show_toast(ctx, "Аккаунт удалён администратором");
                        me.set(None);
                    }
                }
            }
        });

        // Каталог аккаунтов из бота: чтобы в приложении были видны люди и номера.
        spawn_local(async move {
            if let Ok(value) = api_call("users", json!({})).await {
                let Some(items) = value.get("users").and_then(Value::as_array) else {
                    return;
                };
                state.update(|s| {
                    for item in items {
                        let nick = item
                            .get("nick")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_lowercase();
                        if nick.is_empty() {
                            continue;
                        }
                        let name = item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        let num = item
                            .get("num")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let pid = item
                            .get("pid")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let rank = item.get("rank").and_then(Value::as_u64).unwrap_or(0) as u8;
                        let prem = item
                            .get("premium")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let ver = item
                            .get("verified")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let seen = item.get("seen").and_then(Value::as_f64).unwrap_or(0.0)
                            * 1000.0;
                        let extra_nicks: Vec<String> = item
                            .get("nicks")
                            .and_then(Value::as_array)
                            .map(|list| {
                                list.iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_string)
                                    .collect()
                            })
                            .unwrap_or_default();
                        let nicks = crate::model::normalize_nicks(&nick, &extra_nicks);
                        let banner = item
                            .get("banner")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        let banner_type = item
                            .get("banner_type")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        let user = s.users.entry(nick.clone()).or_insert_with(|| User {
                            n: nick.clone(),
                            dn: if name.is_empty() {
                                nick.clone()
                            } else {
                                name.clone()
                            },
                            hue: hue(&nick),
                            seen: now_ms(),
                            ..Default::default()
                        });
                        if (user.dn.is_empty() || user.dn.eq_ignore_ascii_case(&user.n))
                            && !name.is_empty()
                        {
                            user.dn = name.clone();
                        }
                        if !num.is_empty() {
                            user.num = num.clone();
                        }
                        if !pid.is_empty() {
                            user.pid = pid.clone();
                        }
                        user.nicks = nicks;
                        user.banner = banner;
                        user.banner_type = banner_type;
                        user.rank = user.rank.max(rank);
                        user.prem = user.prem || prem;
                        user.ver = user.ver || ver;
                        if seen > user.seen {
                            user.seen = seen;
                        }
                    }
                });
            }
        });
    });

    Effect::new(move |_| {
        state.track();
        storage::save(&state.get_untracked());
    });

    Effect::new(move |_| {
        if let Some(name) = me.get() {
            state.update(|s| ensure_user_chats(s, &name));
        }
    });

    Effect::new(move |_| {
        let settings = state.with(|s| s.set.clone());
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        if let Some(root) = document.document_element() {
            if let Some(root) = root.dyn_ref::<web_sys::HtmlElement>() {
                let style = root.style();
                let _ = style.set_property("--ac", &settings.ac);
                let _ = style.set_property("--bl", &format!("{}px", settings.bl));
                let _ = style.set_property("--fs", &format!("{}px", settings.fs));
            }
        }
        if let Some(body) = document.body() {
            let classes = body.class_list();
            let _ = classes.toggle_with_force("lite", settings.lite);
            let _ = classes.toggle_with_force("cpt", settings.cpt);
        }
    });

    view! {
        <Show
            when=move || ctx.me.get().is_some()
            fallback=move || view! { <Login/> }
        >
            <Main/>
        </Show>
        <ToastBar/>
    }
}

#[component]
fn ToastBar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <Show when=move || ctx.toast.get().is_some()>
            <div id="toast" class="glass">
                {move || ctx.toast.get().unwrap_or_default()}
            </div>
        </Show>
    }
}

/* ------------------------------- login ------------------------------ */

fn phone_digits(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

#[component]
fn Login() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let number = RwSignal::new(String::new());
    let bot_code = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    // Ссылка на бота должна работать даже если /info временно недоступен.
    let bot = RwSignal::new("Isisisujesbot".to_string());

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(value) = api_call("info", json!({})).await {
                if let Some(name) = value.get("bot").and_then(Value::as_str) {
                    if !name.is_empty() {
                        bot.set(name.to_string());
                    }
                }
            }
        });
    });

    let request_code = move || {
        let value = phone_digits(&number.get());
        if !(1..=15).contains(&value.chars().count()) {
            error.set("Введите номер из бота (1–15 цифр).".into());
            return;
        }
        error.set(String::new());
        notice.set(String::new());
        busy.set(true);
        spawn_local(async move {
            match api_call("req", json!({ "num": value })).await {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    notice.set("Код отправлен в Telegram. Введите его ниже.".into());
                }
                Ok(value) => error.set(api_error_text(&value)),
                Err(message) => error.set(message),
            }
            busy.set(false);
        });
    };

    let submit = move || {
        let value = phone_digits(&number.get());
        let code = bot_code.get().trim().to_string();
        let code_digits = code.chars().all(|c| c.is_ascii_digit());
        if !(1..=15).contains(&value.chars().count()) {
            error.set("Введите номер из бота (1–15 цифр).".into());
            return;
        }
        if !(4..=8).contains(&code.chars().count()) || !code_digits {
            error.set("Введите код из бота (4–8 цифр).".into());
            return;
        }
        error.set(String::new());
        notice.set(String::new());
        busy.set(true);
        spawn_local(async move {
            match api_call("verify", json!({ "num": value, "code": code })).await {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    if let Err(message) = login_with_bot(ctx, &value) {
                        error.set(message);
                    }
                }
                Ok(value) => error.set(api_error_text(&value)),
                Err(message) => error.set(message),
            }
            busy.set(false);
        });
    };

    view! {
        <section id="login">
            <form
                class="glass"
                on:submit=move |ev| {
                    ev.prevent_default();
                    submit();
                }
            >
                <div class="brand">{icon("chat", 34, true)}</div>
                <h1>"Palagram"</h1>
                <p>"Откройте Telegram-бота, получите номер и код, затем введите их здесь."</p>
                <input
                    class="fld"
                    placeholder="Номер из бота, например +1 555…"
                    inputmode="tel"
                    autocomplete="off"
                    prop:value=move || number.get()
                    on:input=move |ev| number.set(event_target_value(&ev))
                />
                <input
                    class="fld"
                    placeholder="Код из бота"
                    type="password"
                    inputmode="numeric"
                    autocomplete="one-time-code"
                    maxlength="8"
                    prop:value=move || bot_code.get()
                    on:input=move |ev| bot_code.set(event_target_value(&ev))
                />
                <Show when=move || !notice.get().is_empty()>
                    <div style="color:#5ff0a2;font-size:13px;padding:2px 2px 4px">
                        {move || notice.get()}
                    </div>
                </Show>
                <div class="err">{move || error.get()}</div>
                <button class="btn" disabled=move || busy.get()>
                    {move || if busy.get() { "Проверяем…" } else { "Войти" }}
                </button>
                <div style="display:flex;gap:8px;margin-top:10px">
                    <button
                        type="button"
                        class="chip"
                        style="flex:1;justify-content:center"
                        disabled=move || busy.get()
                        on:click=move |_| request_code()
                    >
                        "Получить код"
                    </button>
                    <Show when=move || !bot.get().is_empty()>
                        <a
                            class="chip"
                            style="flex:1;justify-content:center;text-decoration:none"
                            target="_blank"
                            rel="noopener"
                            href=move || {
                                let digits = phone_digits(&number.get());
                                if (1..=15).contains(&digits.chars().count()) {
                                    format!("https://t.me/{}?start={digits}", bot.get())
                                } else {
                                    format!("https://t.me/{}", bot.get())
                                }
                            }
                        >
                            "Открыть бота"
                        </a>
                    </Show>
                </div>
                <div class="note">"Номер и код выдаёт Telegram-бот. Код действует 10 минут."</div>
            </form>
        </section>
    }
}

/* -------------------------------- main ------------------------------ */

#[component]
fn Main() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div id="app">
            <div
                id="pager"
                style=move || format!("transform: translate3d(-{}%,0,0)", ctx.page.get() as i32 * 100)
            >
                <section class="pg" id="p0"><FeedPage/></section>
                <section class="pg" id="p1"><ChatsPage/></section>
                <section class="pg" id="p2"><PeoplePage/></section>
                <section class="pg" id="p3"><ProfilePage/></section>
                <section class="pg" id="p4"><SettingsPage/></section>
            </div>
            <NavBar/>
            {move || {
                ctx.open_chat
                    .get()
                    .map(|name| view! { <ChatView name=name/> }.into_any())
            }}
            <ModalHost/>
            <MediaViewer/>
            <GiftUpgradeOverlayHost/>
        </div>
    }
}

#[component]
fn NavBar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let unread = move || {
        ctx.state
            .with(|s| ctx.me.get().map(|me| s.total_unread(&me)).unwrap_or(0))
    };
    let tabs = [
        ("feed", "Лента", 0u8),
        ("chat", "Чаты", 1u8),
        ("users", "Люди", 2u8),
        ("user", "Профиль", 3u8),
        ("gear", "Настройки", 4u8),
    ];
    view! {
        <nav
            class="nav glass"
            id="nav"
            style=move || format!("--i:{};--n:5", ctx.page.get())
        >
            <i class="ind"><b></b></i>
            {tabs
                .into_iter()
                .map(|(name, label, index)| {
                    view! {
                        <button
                            class:on=move || ctx.page.get() == index
                            on:click=move |_| ctx.page.set(index)
                        >
                            {icon(name, 19, false)}
                            <span>{label}</span>
                            {if index == 1 {
                                view! {
                                    <em
                                        class="bd nb"
                                        style=move || {
                                            if unread() > 0 { "display:block" } else { "display:none" }
                                        }
                                    >
                                        {move || unread()}
                                    </em>
                                }
                                .into_any()
                            } else {
                                ().into_any()
                            }}
                        </button>
                    }
                })
                .collect_view()}
        </nav>
    }
}

#[component]
fn Ava(
    name: String,
    #[prop(default = String::new())] label: String,
    #[prop(default = 48)] size: u32,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let name_for_state = name.clone();
    let info = ctx.state.with(|s| {
        let user = s.users.get(&name_for_state);
        let group = s.groups.get(&name_for_state);
        let h = user
            .map(|u| u.hue)
            .or_else(|| group.map(|g| g.hue))
            .unwrap_or_else(|| hue(&name_for_state));
        let rank = user.map(|u| u.rank).unwrap_or(0);
        let deleted = user.is_some_and(|u| u.del);
        let initial = if label.is_empty() {
            s.display(&name_for_state)
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string()
        } else {
            label
        };
        let av = group
            .map(|g| g.av.trim().to_string())
            .filter(|av| !av.is_empty())
            .unwrap_or_default();
        (h, rank, initial, deleted, av)
    });
    let (h, rank, initial, deleted, av) = info;
    if deleted {
        return view! {
            <i class="av del" style=avatar_style(h, 0, size)>
                {icon("user", (size as f32 * 0.55) as u32, true)}
            </i>
        }
        .into_any();
    }
    if !av.is_empty() {
        let class = if rank > 0 { "av rg ph" } else { "av ph" };
        let style = format!(
            "{};background-image:url('{}')",
            avatar_style(h, rank, size),
            av.replace('\'', "%27")
        );
        return view! { <i class=class style=style></i> }.into_any();
    }
    let class = if rank > 0 { "av rg" } else { "av" };
    view! {
        <i class=class style=avatar_style(h, rank, size)>{initial}</i>
    }
    .into_any()
}

fn name_style(user: Option<&User>) -> String {
    let Some(user) = user else {
        return "def".into();
    };
    if !user.nf.is_empty() {
        user.nf.clone()
    } else if user.rank > 5 {
        "rb".into()
    } else {
        "def".into()
    }
}

fn styled_name(text: &str, style: &str) -> AnyView {
    if style == "rb" {
        return text
            .chars()
            .enumerate()
            .map(|(index, character)| {
                let character = if character == ' ' {
                    "\u{00a0}".to_string()
                } else {
                    character.to_string()
                };
                let attr = character.clone();
                let glyph = character.clone();
                view! {
                    <span
                        class="lt"
                        data-c=attr
                        style=format!(
                            "--i:{index};--x:{}px;--y:{}px;--r:{}deg",
                            (index * 37) % 41 - 20,
                            (index * 53) % 37 - 26,
                            (index * 29) % 61 - 30,
                        )
                    >
                        <b>{glyph}</b>
                    </span>
                }
            })
            .collect_view()
            .into_any();
    }
    if style.is_empty() || style == "def" {
        return view! { {text.to_string()} }.into_any();
    }
    view! { <span class=format!("nf nf-{style}")>{text.to_string()}</span> }.into_any()
}

#[component]
fn UserName(name: String, #[prop(default = false)] full: bool) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let n1 = name.clone();
    view! {
        <span class="uname">
            {move || {
                ctx.state.with(|s| {
                    let me_now = ctx.me.get().unwrap_or_default();
                    let display = s.display(&n1);
                    let user = s.users.get(&n1);
                    let style = name_style(user);
                    view! {
                        <b class="nm-txt">{styled_name(&display, &style)}</b>
                        {user_marks(user, full, s, &me_now)}
                    }
                    .into_any()
                })
            }}
        </span>
    }
}

/* -------------------------------- feed ------------------------------ */

#[component]
fn FeedPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let tab = RwSignal::new(0u8);
    let draft = RwSignal::new(String::new());
    let tag_query = RwSignal::new(String::new());

    let publish = move || {
        let Some(me) = ctx.me.get_untracked() else {
            return;
        };
        let text = draft.get().trim().to_string();
        if text.is_empty() {
            show_toast(ctx, "Напишите текст поста");
            return;
        }
        let post = Post {
            id: nid(),
            n: me,
            x: text,
            ts: now_ms(),
            ..Default::default()
        };
        ctx.state.update(|s| s.feed.push(post));
        draft.set(String::new());
        show_toast(ctx, "Пост опубликован");
    };

    let filtered = move || {
        let Some(me) = ctx.me.get() else {
            return Vec::<Post>::new();
        };
        let state = ctx.state.get();
        let mut list = state.feed.clone();
        match tab.get() {
            1 => {
                let following = state
                    .users
                    .get(&me)
                    .map(|u| u.fol.clone())
                    .unwrap_or_default();
                list.retain(|post| following.contains(&post.n));
            }
            2 => {
                let me_tags = state
                    .users
                    .get(&me)
                    .map(|u| u.tags.clone())
                    .unwrap_or_default();
                let typed = tag_query
                    .get()
                    .trim()
                    .trim_start_matches('#')
                    .to_lowercase();
                let tags: Vec<String> = if typed.is_empty() {
                    me_tags
                } else {
                    vec![typed]
                };
                if tags.is_empty() {
                    return Vec::new();
                }
                list.retain(|post| {
                    let lower = post.x.to_lowercase();
                    tags.iter().any(|tag| lower.contains(&format!("#{tag}")))
                });
            }
            _ => {}
        }
        list
    };

    let add_tag = move || {
        let Some(me) = ctx.me.get_untracked() else {
            return;
        };
        let tag = tag_query
            .get()
            .trim()
            .trim_start_matches('#')
            .to_lowercase();
        if tag.is_empty() {
            return;
        }
        ctx.state.update(|s| {
            if let Some(user) = s.users.get_mut(&me) {
                if !user.tags.contains(&tag) {
                    user.tags.push(tag.clone());
                }
            }
        });
        tag_query.set(String::new());
    };
    let me_name = ctx.me.get_untracked().unwrap_or_default();

    view! {
        <div class="in">
            <div class="top"><h1 class="tt big">"Лента"</h1></div>
            <div class="stb" id="stb">
                <button
                    class="stc2"
                    on:click=move |_| show_toast(ctx, "Истории появятся в следующем обновлении")
                >
                    <span class="strg add">
                        <Ava name=me_name.clone() size=48/>
                        <b>"+"</b>
                    </span>
                    <span class="nmz">"Моя история"</span>
                </button>
            </div>
            <div class="seg3 fs">
                {["Все", "Подписки", "Теги"]
                    .into_iter()
                    .enumerate()
                    .map(|(index, label)| {
                        view! {
                            <button
                                class:on=move || tab.get() == index as u8
                                on:click=move |_| tab.set(index as u8)
                            >
                                {label}
                                {move || {
                                    let count = match index {
                                        1 => ctx.state.with(|s| {
                                            ctx.me
                                                .get()
                                                .and_then(|me| s.users.get(&me).map(|u| u.fol.len()))
                                                .unwrap_or(0)
                                        }),
                                        2 => ctx.state.with(|s| {
                                            ctx.me
                                                .get()
                                                .and_then(|me| s.users.get(&me).map(|u| u.tags.len()))
                                                .unwrap_or(0)
                                        }),
                                        _ => 0,
                                    };
                                    if count > 0 { format!(" · {count}") } else { String::new() }
                                }}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            <div class="compose">
                <Ava name=me_name.clone() size=48/>
                <div>
                    <textarea
                        maxlength="280"
                        placeholder="Что нового?"
                        prop:value=move || draft.get()
                        on:input=move |ev| draft.set(event_target_value(&ev))
                    ></textarea>
                    <div class="chips" style="margin:8px 0 0">
                        <button
                            class="chip"
                            on:click=move |_| show_toast(ctx, "Фото к постам пока не перенесены")
                        >
                            {icon("photo", 17, false)} "Фото"
                        </button>
                        <button
                            class="chip"
                            on:click=move |_| show_toast(ctx, "Видео к постам пока не перенесены")
                        >
                            {icon("video", 17, false)} "Видео"
                        </button>
                        <button
                            class="chip"
                            on:click=move |_| show_toast(ctx, "Музыка к постам пока не перенесена")
                        >
                            {icon("music", 17, false)} "Музыка"
                        </button>
                    </div>
                    <div class="row">
                        <span id="cnt" class=move || {
                            if draft.get().chars().count() > 260 { "warn" } else { "" }
                        }>
                            {move || 280usize.saturating_sub(draft.get().chars().count())}
                        </span>
                        <button class="btn" on:click=move |_| publish()>
                            "Опубликовать"
                        </button>
                    </div>
                </div>
            </div>
            {move || {
                if tab.get() == 2 {
                    view! {
                        <div class="card" style="margin-bottom:10px">
                            <div class="rw2"><label>"Посты по тегу"</label></div>
                            <div style="display:flex;gap:8px;padding-bottom:10px">
                                <input
                                    class="fld"
                                    style="flex:1;min-width:0"
                                    placeholder="Например, музыка"
                                    prop:value=move || tag_query.get()
                                    on:input=move |ev| tag_query.set(event_target_value(&ev))
                                    on:keydown=move |ev| {
                                        if ev.key() == "Enter" { add_tag(); }
                                    }
                                />
                                <button class="chip" on:click=move |_| add_tag()>"Добавить"</button>
                            </div>
                        </div>
                    }
                    .into_any()
                } else {
                    ().into_any()
                }
            }}
            <div id="posts">
                {move || {
                    let list = filtered();
                    if list.is_empty() {
                        let message = match tab.get() {
                            1 => "Подписок пока нет. Найдите людей в чатах — их посты появятся здесь.",
                            2 => "Постов с этими тегами пока нет.",
                            _ => "Пока пусто. Напишите первый пост!",
                        };
                        view! { <p class="mut">{message}</p> }.into_any()
                    } else {
                        list.into_iter()
                            .map(|post| view! { <PostCard post=post/> })
                            .collect_view()
                            .into_any()
                    }
                }}
            </div>
        </div>
    }
}

#[component]
fn PostCard(post: Post) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let me = ctx.me.get().unwrap_or_default();
    let author = post.n.clone();
    let author_for_click = partner_click_ctx(ctx);
    let author_for_click_name = author.clone();
    let id = post.id;
    let like = post.lk.iter().any(|n| n == &me);
    let reposted = post.rt.iter().any(|n| n == &me);
    let bookmarked = post.bm.iter().any(|n| n == &me);
    let own = author == me;
    let likes = post.lk.len();
    let reposts = post.rt.len();
    let text_for_share = post.x.clone();
    let text_for_reply = post.x.clone();
    let mention = author.clone();
    let me_rt = me.clone();
    let me_lk = me.clone();
    let me_bm = me.clone();

    view! {
        <article class="post">
            <button class="pva" on:click=move |_| author_for_click(author_for_click_name.clone())>
                <Ava name=author.clone()/>
            </button>
            <div class="pb">
                <div class="ph">
                    <UserName name=author.clone() full=true/>
                    <span class="ts">"@"{author.clone()}</span>
                    <span class="ts">{ago(post.ts)}</span>
                    {if own {
                        view! {
                            <button
                                class="x"
                                aria-label="Удалить"
                                on:click=move |_| {
                                    ctx.state.update(|s| s.feed.retain(|p| p.id != id));
                                    show_toast(ctx, "Пост удалён");
                                }
                            >
                                {icon("x", 15, false)}
                            </button>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                <p>{rich_text(&post.x)}</p>
                <div class="pa">
                    <button
                        aria-label="Ответить"
                        on:click=move |_| {
                            let _ = &text_for_reply;
                            show_toast(ctx, "Ответы к постам появятся позже");
                        }
                    >
                        {icon("reply", 18, false)}
                    </button>
                    <button
                        class:rt=move || reposted
                        aria-label="Репост"
                        on:click=move |_| {
                            ctx.state.update(|s| {
                                if let Some(p) = s.feed.iter_mut().find(|p| p.id == id) {
                                    toggle_list(&mut p.rt, &me_rt);
                                }
                            });
                        }
                    >
                        {icon("repost", 18, false)}
                        {if reposts > 0 { reposts.to_string() } else { String::new() }}
                    </button>
                    <button
                        class:lk=move || like
                        aria-label="Нравится"
                        on:click=move |_| {
                            ctx.state.update(|s| {
                                if let Some(p) = s.feed.iter_mut().find(|p| p.id == id) {
                                    toggle_list(&mut p.lk, &me_lk);
                                }
                            });
                        }
                    >
                        {icon("heart", 18, like)}
                        {if likes > 0 { likes.to_string() } else { String::new() }}
                    </button>
                    <button
                        class:on=move || bookmarked
                        aria-label="В закладки"
                        on:click=move |_| {
                            ctx.state.update(|s| {
                                if let Some(p) = s.feed.iter_mut().find(|p| p.id == id) {
                                    toggle_list(&mut p.bm, &me_bm);
                                }
                            });
                        }
                    >
                        {icon("bm", 18, bookmarked)}
                    </button>
                    <button
                        aria-label="Поделиться"
                        on:click=move |_| {
                            copy_text(&text_for_share);
                            show_toast(ctx, "Текст поста скопирован");
                        }
                    >
                        {icon("share", 18, false)}
                    </button>
                    <button
                        aria-label="Закрепить"
                        on:click=move |_| {
                            show_toast(ctx, "Закрепление постов появится позже");
                        }
                    >
                        {icon("pin", 18, false)}
                    </button>
                </div>
            </div>
        </article>
    }
    .into_any()
    .attr("data-mention", mention)
}

fn partner_click_ctx(ctx: Ctx) -> impl Fn(String) + Copy + 'static {
    move |name: String| {
        ctx.modal.set(Some(Modal::Profile(name)));
    }
}

fn toggle_list(list: &mut Vec<String>, value: &str) {
    if let Some(index) = list.iter().position(|n| n == value) {
        list.remove(index);
    } else {
        list.push(value.to_string());
    }
}

/* -------------------------------- chats ----------------------------- */

#[derive(Clone)]
struct PeerRow {
    name: String,
    is_self: bool,
    is_group: bool,
    last_id: u64,
    last_time: String,
    preview: String,
    unread: usize,
    pinned: bool,
    muted: bool,
}

fn peer_rows(ctx: Ctx) -> Vec<PeerRow> {
    let Some(me) = ctx.me.get() else {
        return Vec::new();
    };
    ctx.state.with(|s| {
        let mut rows: Vec<PeerRow> = s
            .peers(&me)
            .into_iter()
            .filter(|name| s.users.contains_key(name) || s.groups.contains_key(name))
            .map(|name| {
                let messages = s.messages(&me, &name);
                let last = messages.last();
                let group = s.groups.get(&name);
                let user = s.users.get(&name);
                let is_self = name == me;
                let preview = if let Some(message) = last {
                    if s.set.hpv && message.f != me && !message.sy {
                        "Новое сообщение".into()
                    } else {
                        let body = message.x.replace('\n', " ");
                        let body = if body.is_empty() {
                            if let Some(media) = message.media.as_ref() {
                                media.reply_label()
                            } else if message.s.is_some() {
                                "Стикер".into()
                            } else if message.img.is_some() {
                                "Фото".into()
                            } else if message.v.is_some() {
                                "Голосовое сообщение".into()
                            } else {
                                "Вложение".into()
                            }
                        } else {
                            body
                        };
                        let prefix = if is_self {
                            String::new()
                        } else if message.f == me {
                            "Вы: ".into()
                        } else if group.is_some_and(|g| g.k == "g") && !message.sy {
                            format!("{}: ", s.display(&message.f))
                        } else {
                            String::new()
                        };
                        format!("{prefix}{body}")
                    }
                } else {
                    "Нет сообщений".into()
                };
                PeerRow {
                    name: name.clone(),
                    is_self,
                    is_group: group.is_some(),
                    last_id: last.map(|m| m.id).unwrap_or(0),
                    last_time: last.map(|m| m.t.clone()).unwrap_or_default(),
                    preview,
                    unread: s.unread(&me, &name),
                    pinned: user.is_some_and(|u| u.pins.contains(&name)),
                    muted: user.is_some_and(|u| u.mute.contains(&name)),
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            b.is_self
                .cmp(&a.is_self)
                .then(b.pinned.cmp(&a.pinned))
                .then(b.last_id.cmp(&a.last_id))
        });
        rows
    })
}

#[component]
fn ChatsPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let query = RwSignal::new(String::new());
    let editing = RwSignal::new(false);

    let rows = move || {
        let q = query
            .get()
            .trim()
            .to_lowercase()
            .trim_start_matches('@')
            .to_string();
        let q_num: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
        let mut list = peer_rows(ctx);
        if !q.is_empty() {
            list.retain(|row| {
                row.name.to_lowercase().contains(&q)
                    || ctx
                        .state
                        .with(|s| s.display(&row.name).to_lowercase().contains(&q))
                    || ctx
                        .state
                        .with(|s| s.users.get(&row.name).is_some_and(|u| u.nick_matches(&q)))
                    || (!q_num.is_empty()
                        && ctx.state.with(|s| {
                            s.users
                                .get(&row.name)
                                .is_some_and(|u| u.num.contains(&q_num))
                        }))
            });
        }
        list
    };

    let search_users = move || {
        let Some(me) = ctx.me.get() else {
            return Vec::new();
        };
        let q = query
            .get()
            .trim()
            .to_lowercase()
            .trim_start_matches('@')
            .to_string();
        if q.is_empty() {
            return Vec::new();
        }
        let q_num: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
        let peers = ctx.state.with(|s| s.peers(&me));
        ctx.state.with(|s| {
            s.users
                .values()
                .filter(|u| {
                    u.n != me
                        && !peers.contains(&u.n)
                        && (u.nick_matches(&q)
                            || u.dn.to_lowercase().contains(&q)
                            || (!q_num.is_empty() && u.num.contains(&q_num)))
                })
                .map(|u| u.n.clone())
                .collect::<Vec<_>>()
        })
    };

    view! {
        <div class="in">
            <div class="top">
                <button
                    class="pillb"
                    on:click=move |_| editing.update(|v| *v = !*v)
                >
                    {move || if editing.get() { "Готово" } else { "Изм." }}
                </button>
                <h1 class="tt">{icon("chat", 20, false)}<span>"Чаты"</span></h1>
                <button
                    class="ib"
                    aria-label="Новый чат"
                    on:click=move |_| ctx.modal.set(Some(Modal::NewChat))
                >
                    {icon("pencil", 18, false)}
                </button>
            </div>
            <label class="srch">
                {icon("search", 19, false)}
                <input
                    placeholder="Поиск по нику, имени или группе"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| query.set(event_target_value(&ev))
                />
            </label>
            <div id="list">
                {move || {
                    let list = rows();
                    let extra = search_users();
                    if list.is_empty() && extra.is_empty() {
                        return view! {
                            <p class="mut">
                                "Найдите пользователя по нику, чтобы начать чат, или создайте группу через ✎"
                            </p>
                        }
                        .into_any();
                    }
                    let mut items: Vec<AnyView> = Vec::new();
                    for row in list {
                        let name = row.name.clone();
                        let label = if row.is_self {
                            "Избранное".to_string()
                        } else {
                            ctx.state.with(|s| s.display(&name))
                        };
                        let avatar_label = if row.is_self {
                            "★".to_string()
                        } else {
                            String::new()
                        };
                        let preview = row.preview.clone();
                        let time = row.last_time.clone();
                        let unread = row.unread;
                        let name_click = name.clone();
                        let pin_name = row.name.clone();
                        let del_name = row.name.clone();
                        items.push(
                            view! {
                                <div
                                    class="ch"
                                    class:on=move || {
                                        ctx.open_chat.get_untracked().as_deref() == Some(name.as_str())
                                    }
                                    on:click=move |_| open_chat(ctx, &name_click)
                                >
                                    <Ava name=row.name.clone() label=avatar_label size=48/>
                                    <div class="cm">
                                        <b class="nmr">
                                            {if row.is_self {
                                                view! { "Избранное" }.into_any()
                                            } else if row.is_group {
                                                view! {
                                                    <>
                                                        {label.clone()}
                                                        <span style="font-size:12px;color:var(--mut);margin-left:5px">
                                                            {if ctx.state.with(|s| s.groups.get(&row.name).is_some_and(|g| g.k == "c")) {
                                                                "📢"
                                                            } else {
                                                                "👥"
                                                            }}
                                                        </span>
                                                    </>
                                                }
                                                .into_any()
                                            } else {
                                                view! { <UserName name=row.name.clone()/> }.into_any()
                                            }}
                                        </b>
                                        <span class="lm">{preview}</span>
                                    </div>
                                    {if editing.get() {
                                        view! {
                                            <div class="ea">
                                                <button
                                                    class="ib sm"
                                                    aria-label="Закрепить"
                                                    on:click=move |ev| {
                                                        ev.stop_propagation();
                                                        let name = pin_name.clone();
                                                        if let Some(me) = ctx.me.get_untracked() {
                                                            ctx.state.update(|s| {
                                                                if let Some(u) = s.users.get_mut(&me) {
                                                                    toggle_list(&mut u.pins, &name);
                                                                    u.seen = now_ms();
                                                                }
                                                            });
                                                        }
                                                    }
                                                >
                                                    {icon("pin", 15, row.pinned)}
                                                </button>
                                                {if !row.is_self {
                                                    view! {
                                                        <button
                                                            class="ib sm dg"
                                                            aria-label="Удалить чат"
                                                            on:click=move |ev| {
                                                                ev.stop_propagation();
                                                                ctx.modal.set(Some(Modal::ConfirmDeleteChat(del_name.clone())));
                                                            }
                                                        >
                                                            {icon("trash", 15, false)}
                                                        </button>
                                                    }
                                                    .into_any()
                                                } else {
                                                    ().into_any()
                                                }}
                                            </div>
                                        }
                                        .into_any()
                                    } else {
                                        view! {
                                            <div class="mt">
                                                <small>{time}</small>
                                                {if unread > 0 {
                                                    view! { <em class="bd">{unread}</em> }.into_any()
                                                } else if row.muted {
                                                    view! { <span>"🔕"</span> }.into_any()
                                                } else if row.pinned {
                                                    view! { <span>{icon("pin", 13, true)}</span> }.into_any()
                                                } else {
                                                    ().into_any()
                                                }}
                                            </div>
                                        }
                                        .into_any()
                                    }}
                                </div>
                            }
                            .into_any(),
                        );
                    }
                    for name in extra {
                        let display = ctx.state.with(|s| s.display(&name));
                        items.push(
                            view! {
                                <div class="ch" on:click=move |_| open_chat(ctx, &name)>
                                    <Ava name=name.clone()/>
                                    <div class="cm">
                                        <b class="nmr"><UserName name=name.clone()/></b>
                                        <span class="lm">"@"{name.clone()}" · начать чат"</span>
                                    </div>
                                </div>
                            }
                            .into_any(),
                        );
                        let _ = display;
                    }
                    items.collect_view().into_any()
                }}
            </div>
        </div>
    }
}

/* -------------------------------- chat ------------------------------ */

const EMOJIS: &str = "😀 😃 😄 😁 😆 😅 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😋 😛 😜 🤪 😝 🤗 🤭 🤔 😐 😏 😒 🙄 😬 😌 😔 😴 😷 🤒 🤯 🥳 😎 🤓 🥺 😢 😭 😱 😤 😡 😈 💀 🤡 👻 👽 🤖 👍 👎 👌 ✌️ 🤞 🤟 🤘 🤙 👋 🤝 🙏 💪 👏 🙌 👀 ❤️ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💯 ✅ ❌ ✨ 💥 ⭐ 🔥 🎉 🎈 🎁 🚀 🌈 ☀️ 🌙 ⚡";

/* ------------------------------- people ----------------------------- */

#[component]
fn PeoplePage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let query = RwSignal::new(String::new());
    view! {
        <div class="in">
            <div class="top">
                <h1 class="tt">{icon("users", 20, false)}<span>"Люди"</span></h1>
            </div>
            <label class="srch">
                {icon("search", 19, false)}
                <input
                    placeholder="Ник, имя или номер"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| query.set(event_target_value(&ev))
                />
            </label>
            <div id="list">
                {move || {
                    let Some(me) = ctx.me.get() else {
                        return view! { <p class="mut">"Войдите, чтобы увидеть людей."</p> }
                            .into_any();
                    };
                    let q = query
                        .get()
                        .trim()
                        .to_lowercase()
                        .trim_start_matches('@')
                        .to_string();
                    let q_num: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
                    let mut names = ctx.state.with(|s| {
                        s.users
                            .values()
                            .filter(|u| !u.bot && !u.sys && u.n != me && !u.del)
                            .filter(|u| {
                                q.is_empty()
                                    || u.nick_matches(&q)
                                    || u.dn.to_lowercase().contains(&q)
                                    || (!q_num.is_empty() && u.num.contains(&q_num))
                            })
                            .map(|u| u.n.clone())
                            .collect::<Vec<_>>()
                    });
                    names.sort();
                    names.dedup();
                    if names.is_empty() {
                        return view! {
                            <p class="mut">
                                "Пока никого нет. Люди появляются здесь после регистрации в боте."
                            </p>
                        }
                        .into_any();
                    }
                    names
                        .into_iter()
                        .map(|name| {
                            let label = ctx.state.with(|s| s.display(&name));
                            let number = ctx.state.with(|s| {
                                s.users
                                    .get(&name)
                                    .map(|u| u.num.clone())
                                    .unwrap_or_default()
                            });
                            let open = name.clone();
                            view! {
                                <div
                                    class="ch"
                                    on:click=move |_| {
                                        ctx.modal.set(None);
                                        open_chat(ctx, &open);
                                    }
                                >
                                    <Ava name=name.clone() label=String::new() size=48/>
                                    <div class="cm">
                                        <b class="nmr">{label}</b>
                                        <span class="lm">
                                            {if number.is_empty() {
                                                format!("@{}", name)
                                            } else {
                                                format!("@{} · {}", name, number)
                                            }}
                                        </span>
                                    </div>
                                </div>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
        </div>
    }
}

/* ------------------------------ profile ----------------------------- */

/// Плавно сворачивает обложку профиля при прокрутке.
/// Работает без CSS scroll-driven animations, чтобы эффект был и в Android WebView.
fn attach_cover_scroll(root: NodeRef<leptos::html::Div>) {
    let state = send_wrapper::SendWrapper::new(std::rc::Rc::new(RefCell::new(
        None::<(web_sys::Element, Closure<dyn FnMut(web_sys::Event)>)>,
    )));
    let state_effect = state.clone();
    Effect::new(move |_| {
        if let Some((scroller, listener)) = state_effect.borrow_mut().take() {
            let _ = scroller.remove_event_listener_with_callback(
                "scroll",
                listener.as_ref().unchecked_ref(),
            );
        }
        let Some(host) = root.get() else {
            return;
        };
        let host: web_sys::Element = host.into();
        let Ok(Some(cov)) = host.query_selector(".cov") else {
            return;
        };
        let fade = host.query_selector(".cov .fade").ok().flatten();
        let mut scroller = None;
        let mut current = host.parent_element();
        while let Some(node) = current {
            let classes = node.get_attribute("class").unwrap_or_default();
            if classes
                .split_whitespace()
                .any(|part| part == "pg" || part == "mod")
            {
                scroller = Some(node);
                break;
            }
            current = node.parent_element();
        }
        let Some(scroller) = scroller else {
            return;
        };
        let existing = cov.get_attribute("class").unwrap_or_default();
        if !existing.split_whitespace().any(|part| part == "bn-ready") {
            let _ = cov.set_attribute("class", format!("{existing} bn-ready").trim());
        }
        let scroller_evt = scroller.clone();
        let cov_evt = cov.clone();
        let fade_evt = fade.clone();
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event| {
            let top = scroller_evt.scroll_top() as f64;
            let progress = (top / 230.0).clamp(0.0, 1.0);
            let points: [(f64, f64, f64, f64, f64); 11] = [
                (0.0, 0.0, 0.0, 0.0, 1.0),
                (0.1, 0.0, 10.0, 5.0, 1.0),
                (0.2, 1.8, 20.0, 15.0, 1.0),
                (0.3, 5.8, 30.0, 29.0, 1.0),
                (0.4, 10.9, 40.0, 39.0, 1.0),
                (0.5, 16.5, 50.0, 44.0, 0.97),
                (0.6, 21.4, 60.0, 44.0, 0.78),
                (0.7, 24.9, 70.0, 44.0, 0.5),
                (0.8, 26.0, 80.0, 44.0, 0.22),
                (0.9, 26.0, 90.0, 44.0, 0.03),
                (1.0, 26.0, 100.0, 44.0, 0.0),
            ];
            let mut side = 26.0;
            let mut bottom = 100.0;
            let mut radius = 44.0;
            let mut opacity = 0.0;
            for pair in points.windows(2) {
                let (p0, s0, b0, r0, o0) = pair[0];
                let (p1, s1, b1, r1, o1) = pair[1];
                if progress <= p1 || p1 >= 1.0 {
                    let span = (p1 - p0).max(1e-6);
                    let t = ((progress - p0) / span).clamp(0.0, 1.0);
                    side = s0 + (s1 - s0) * t;
                    bottom = b0 + (b1 - b0) * t;
                    radius = r0 + (r1 - r0) * t;
                    opacity = o0 + (o1 - o0) * t;
                    break;
                }
            }
            if let Some(style) = cov_evt
                .dyn_ref::<web_sys::HtmlElement>()
                .map(|element| element.style())
            {
                let _ = style.set_property(
                    "clip-path",
                    &format!(
                        "inset(0px {side:.2}% {bottom:.2}% {side:.2}% round 0px 0px {radius:.1}px {radius:.1}px)"
                    ),
                );
                let _ = style.set_property("opacity", &format!("{opacity:.3}"));
            }
            if let Some(fade) = fade_evt.as_ref() {
                if let Some(style) = fade
                    .dyn_ref::<web_sys::HtmlElement>()
                    .map(|element| element.style())
                {
                    let _ = style.set_property(
                        "transform",
                        &format!("translate3d(0, {:.1}px, 0)", -top),
                    );
                }
            }
        });
        let _ = scroller.add_event_listener_with_callback(
            "scroll",
            listener.as_ref().unchecked_ref(),
        );
        let call: &js_sys::Function = listener.as_ref().unchecked_ref();
        let _ = call.call0(&JsValue::NULL);
        *state_effect.borrow_mut() = Some((scroller, listener));
    });
    on_cleanup(move || {
        if let Some((scroller, listener)) = state.borrow_mut().take() {
            let _ = scroller.remove_event_listener_with_callback(
                "scroll",
                listener.as_ref().unchecked_ref(),
            );
        }
    });
}

#[component]
fn ProfilePage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        {move || {
            let _ = ctx.state.get();
            ctx.me.get().map(|me| view! { <ProfileBody me=me/> }.into_any())
        }}
    }
}

#[component]
fn ProfileBody(me: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let profile_root = NodeRef::<leptos::html::Div>::new();
    attach_cover_scroll(profile_root);
    let user = ctx
        .state
        .with(|s| s.users.get(&me).cloned())
        .unwrap_or_default();
    let verifications: Vec<Verification> = ctx.state.with(|s| {
        user.vf
            .iter()
            .filter_map(|id| s.verifications.get(id).cloned())
            .filter(|verification| verification.live)
            .collect()
    });
    let avatar_mark = ctx.state.with(|s| avatar_verification_mark(Some(&user), s));
    let followers = ctx
        .state
        .with(|s| s.users.values().filter(|u| u.fol.contains(&me)).count());
    let posts = ctx.state.with(|s| s.posts_by(&me));
    let bookmarks = ctx.state.with(|s| {
        s.feed
            .iter()
            .filter(|p| p.bm.iter().any(|n| n == &me))
            .cloned()
            .collect::<Vec<_>>()
    });
    let handle = me.clone();
    let handle_copy = me.clone();
    let handles_line = std::iter::once(handle.clone())
        .chain(user.nicks.iter().cloned())
        .map(|alias| format!("@{alias}"))
        .collect::<Vec<_>>()
        .join(" · ");
    let id = if user.pid.is_empty() {
        profile_id(&me)
    } else {
        user.pid.clone()
    };
    let id_copy = id.clone();
    let number = if !user.num.is_empty() {
        user.num.clone()
    } else {
        storage::load_profile()
            .map(|(_, number)| number)
            .unwrap_or_default()
    };
    let number_copy = number.clone();
    let bal_me = me.clone();
    let own = me.clone();
    let status_gift = ctx
        .state
        .with(|s| s.premium_gift_for(&me, &user.n));
    let (cover_style, cover_gift) =
        gift_cover_style(status_gift.as_ref(), user.hue, user.prem && !user.del);
    let banner = user.banner.trim().to_string();
    let banner_type = user.banner_type.trim().to_string();
    let show_banner = !user.del && !banner.is_empty();
    let cover_class = if show_banner {
        "cov custom"
    } else if cover_gift {
        "cov pm cov-gift"
    } else if user.prem {
        "cov pm"
    } else {
        "cov"
    };

    view! {
        <div class="profile" node_ref=profile_root>
            <div class=cover_class style=cover_style>
                {if show_banner {
                    view! {
                        <BannerMedia banner=banner.clone() banner_type=banner_type.clone()/>
                    }
                    .into_any()
                } else {
                    view! {
                        <>
                            <i class="orb o1"></i>
                            <i class="orb o2"></i>
                            <i class="orb o3"></i>
                            <i class="stars"></i>
                        </>
                    }
                    .into_any()
                }}
                <i class="fade"></i>
                <button
                    class="ib"
                    aria-label="Изменить профиль"
                    on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))
                >
                    {icon("pencil", 18, false)}
                </button>
            </div>
            <div class="pav">
                <div class="pavr">
                    <i class="ringg"></i>
                    <Ava name=own.clone() size=100/>
                    {avatar_mark}
                </div>
                {if is_online(&user) {
                    view! { <i class="dot"></i> }.into_any()
                } else {
                    ().into_any()
                }}
            </div>
            <div class="in">
                <h1 class="pname"><UserName name=me.clone() full=true/></h1>
                <div class="pills">
                    <span class="pill on">
                        {if is_online(&user) { "в сети" } else { "был(а) недавно" }}
                    </span>

                    {if user.bot {
                        view! { <span class="pill bt">"🤖 Бот"</span> }.into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                <div class="pacts">
                    <button class="pact" on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))>
                        {icon("pencil", 22, false)}<span>"Изменить"</span>
                    </button>
                    <button
                        class="pact"
                        on:click=move |_| {
                            copy_text(&format!("@{handle_copy}"));
                            show_toast(ctx, "Ник скопирован");
                        }
                    >
                        {icon("copy", 22, false)}<span>"Ник"</span>
                    </button>
                    <button class="pact" on:click=move |_| ctx.page.set(4)>
                        {icon("gear", 22, false)}<span>"Настройки"</span>
                    </button>
                </div>
                <div class="card">
                    <div class="irow">
                        <div>
                            <b>{handles_line.clone()}</b>
                            <span class="mut2">"Имя пользователя"</span>
                        </div>
                        <button
                            class="ib sm"
                            aria-label="Копировать"
                            on:click=move |_| {
                                copy_text(&format!("@{handle}"));
                                show_toast(ctx, "Ник скопирован");
                            }
                        >
                            {icon("copy", 15, false)}
                        </button>
                    </div>
                    <div class="irow">
                        <div><b>{id.clone()}</b><span class="mut2">"Идентификатор (ID)"</span></div>
                        <button
                            class="ib sm"
                            aria-label="Копировать"
                            on:click=move |_| {
                                copy_text(&id_copy);
                                show_toast(ctx, "ID скопирован");
                            }
                        >
                            {icon("copy", 15, false)}
                        </button>
                    </div>
                    {if !number.is_empty() {
                        view! {
                            <div class="irow">
                                <div><b>{number.clone()}</b><span class="mut2">"Номер"</span></div>
                                <button
                                    class="ib sm"
                                    aria-label="Копировать"
                                    on:click=move |_| {
                                        copy_text(&number_copy);
                                        show_toast(ctx, "Номер скопирован");
                                    }
                                >
                                    {icon("copy", 15, false)}
                                </button>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    <div class="irow">
                        <div>
                            <b>
                                {move || {
                                    ctx.state
                                        .with(|s| {
                                            s.users
                                                .get(&bal_me)
                                                .map(|user| grams_label(user.bal))
                                                .unwrap_or_else(|| "0 грамм".into())
                                        })
                                }}
                            </b>
                            <span class="mut2">"Баланс · граммы"</span>
                        </div>
                    </div>
                    {if !user.bio.is_empty() {
                        view! {
                            <div class="irow">
                                <div><b>{user.bio.clone()}</b><span class="mut2">"О себе"</span></div>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    <div class="irow">
                        <div><b>{icon("cal", 16, false)} " В Palagram с " {date_label(user.ts)}</b></div>
                    </div>
                </div>
                <div class="st4">
                    <span class="stt"><b>{followers}</b>"подписчиков"</span>
                    <span class="stt"><b>{user.fol.len()}</b>"подписок"</span>
                    <span class="stt"><b>{posts}</b>"постов"</span>
                    <span class="stt"><b>{user.views}</b>"просмотров"</span>
                </div>
                <div class="card" style="margin-top:14px">
                    <div class="cap2">"Значки"</div>
                    <div class="bdgs">
                        {if user.rank > 0 {
                            view! {
                                <div class="bi" data-tilt="1">
                                    <i class="hx" style=format!("--c:{}", rank_color(user.rank))>
                                        {user.rank}
                                    </i>
                                    <span>{rank_name(user.rank)}</span>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                        {if user.ver {
                            view! {
                                <div class="bi" data-tilt="1">
                                    <i class="hx" style="--c:#4db8ff">"✓"</i>
                                    <span>"Верифицирован"</span>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                        {if user.prem {
                            view! {
                                <div class="bi" data-tilt="1">
                                    <i class="hx pr">"★"</i><span>"Premium"</span>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                        {verifications
                            .iter()
                            .map(|verification| {
                                let color = if verification.color.trim().is_empty() {
                                    "#4db8ff".to_string()
                                } else {
                                    verification.color.trim().to_string()
                                };
                                let glyph = if verification.icon.trim().is_empty() {
                                    "✓".to_string()
                                } else {
                                    verification.icon.trim().to_string()
                                };
                                let title = if verification.name.trim().is_empty() {
                                    "Верификация".to_string()
                                } else {
                                    verification.name.trim().to_string()
                                };
                                let image = verification.image.trim().to_string();
                                let has_image = !image.is_empty();
                                view! {
                                    <div class="bi" data-tilt="1">
                                        <i class="hx" style=format!("--c:{color}")>
                                            {if has_image {
                                                view! { <img src=image alt=""/> }.into_any()
                                            } else {
                                                glyph.into_any()
                                            }}
                                        </i>
                                        <span>{title}</span>
                                    </div>
                                }
                            })
                            .collect_view()}
                        {if user.rank == 0 && !user.ver && !user.prem && verifications.is_empty() {
                            view! { <span class="mut2">"Пока нет значков"</span> }.into_any()
                        } else {
                            ().into_any()
                        }}
                    </div>
                </div>
                <div class="card" style="margin-top:14px">
                    <div class="cap2">
                        "Подарки "
                        <span class="mut2">
                            {move || ctx.state.with(|s| s.my_gifts.len())}
                        </span>
                    </div>
                    {move || {
                        let gifts: Vec<(GiftClaim, bool)> = ctx.state.with(|s| {
                            s.my_gifts
                                .iter()
                                .map(|claim| {
                                    let (can_upgrade, _) = claim_status_label(s, claim);
                                    (claim.clone(), can_upgrade)
                                })
                                .collect()
                        });
                        if gifts.is_empty() {
                            view! {
                                <div class="gft-empty">
                                    "Подарков пока нет. Загляните в маркет подарков — их можно купить за граммы."
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <div class="gft-pgrid">
                                    {gifts
                                        .into_iter()
                                        .map(|(gift, can_upgrade)| {
                                            let gid = gift.id.clone();
                                            let key = gift.key_or_id();
                                            gift_claim_grid_card(
                                                &gift,
                                                can_upgrade,
                                                true,
                                                move |_| {
                                                    ctx.gift_focus
                                                        .set(Some((gid.clone(), Some(key.clone()))));
                                                    ctx.modal.set(Some(Modal::Gifts));
                                                },
                                            )
                                        })
                                        .collect_view()}
                                </div>
                            }
                            .into_any()
                        }
                    }}
                    <button
                        class="rw"
                        on:click=move |_| {
                            ctx.gift_focus.set(None);
                            ctx.modal.set(Some(Modal::Gifts));
                        }
                    >
                        <i class="ri" style="--c:#ffd166">{icon("gift", 18, false)}</i>
                        <span>"Все подарки"<small>"Карточки, улучшение и маркет"</small></span>
                    </button>
                </div>
                <div class="cap">"ЗАКЛАДКИ"</div>
                <div id="posts2">
                    {if bookmarks.is_empty() {
                        view! {
                            <p class="mut">"Закладок пока нет — нажмите флажок под постом"</p>
                        }
                        .into_any()
                    } else {
                        bookmarks
                            .into_iter()
                            .map(|post| view! { <PostCard post=post/> })
                            .collect_view()
                            .into_any()
                    }}
                </div>
                <div style="height:24px"></div>
            </div>
        </div>
    }
}

/* ------------------------------ settings ---------------------------- */

fn get_toggle(settings: &Settings, key: &str) -> bool {
    match key {
        "snd" => settings.snd,
        "vib" => settings.vib,
        "fx" => settings.fx,
        "s3d" => settings.s3d,
        "cpt" => settings.cpt,
        "lite" => settings.lite,
        "hpv" => settings.hpv,
        "alk" => settings.alk,
        "shd" => settings.shd,
        _ => false,
    }
}

fn toggle_setting(settings: &mut Settings, key: &str) {
    let value = !get_toggle(settings, key);
    match key {
        "snd" => settings.snd = value,
        "vib" => settings.vib = value,
        "fx" => settings.fx = value,
        "s3d" => settings.s3d = value,
        "cpt" => settings.cpt = value,
        "lite" => settings.lite = value,
        "hpv" => settings.hpv = value,
        "alk" => settings.alk = value,
        "shd" => settings.shd = value,
        _ => {}
    }
}

fn get_privacy(settings: &AppState, me: &str, key: &str) -> String {
    settings
        .users
        .get(me)
        .map(|u| match key {
            "wr" => u.privacy.wr.clone(),
            "fw" => u.privacy.fw.clone(),
            "ls" => u.privacy.ls.clone(),
            "gr" => u.privacy.gr.clone(),
            _ => "all".into(),
        })
        .unwrap_or_else(|| "all".into())
}

fn set_privacy(settings: &mut AppState, me: &str, key: &str, value: &str) {
    if let Some(user) = settings.users.get_mut(me) {
        match key {
            "wr" => user.privacy.wr = value.into(),
            "fw" => user.privacy.fw = value.into(),
            "ls" => user.privacy.ls = value.into(),
            "gr" => user.privacy.gr = value.into(),
            _ => {}
        }
    }
}

/* ------------------------------- modals ----------------------------- */

#[component]
fn ModalHost() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <Show when=move || ctx.modal.get().is_some()>
            <div
                id="adm"
                on:click=move |ev| {
                    let on_backdrop = ev
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                        .is_some_and(|element| element.id() == "adm");
                    if on_backdrop {
                        ctx.modal.set(None);
                    }
                }
            >
                <div class="mod glass" id="mod">
                    {move || {
                        ctx.modal
                            .get()
                            .map(|modal| match modal {
                                Modal::NewChat => view! { <NewChatModal/> }.into_any(),
                                Modal::NewGroup(kind) => {
                                    view! { <NewGroupModal kind=kind/> }.into_any()
                                }
                                Modal::EditProfile => view! { <EditProfileModal/> }.into_any(),
                                Modal::ChangeCode => view! { <ChangeCodeModal/> }.into_any(),
                                Modal::Gifts => view! { <GiftsModal/> }.into_any(),
                                Modal::ChatMenu(name) => {
                                    view! { <ChatMenuModal name=name/> }.into_any()
                                }
                                Modal::Profile(name) => {
                                    let name = ctx
                                        .state
                                        .with_untracked(|s| s.resolve_nick(&name));
                                    let is_group = ctx
                                        .state
                                        .with_untracked(|s| s.is_group(&name));
                                    if is_group {
                                        view! { <GroupProfileModal name=name/> }.into_any()
                                    } else {
                                        view! { <ProfileModal name=name/> }.into_any()
                                    }
                                }
                                Modal::ConfirmClearChats => {
                                    view! { <ConfirmClearChatsModal/> }.into_any()
                                }
                                Modal::ConfirmDeleteAccount => {
                                    view! { <ConfirmDeleteAccountModal/> }.into_any()
                                }
                                Modal::ConfirmDeleteChat(name) => {
                                    view! { <ConfirmDeleteChatModal name=name/> }.into_any()
                                }
                                Modal::ConfirmClearMedia => {
                                    view! { <ConfirmClearMediaModal/> }.into_any()
                                }
                                Modal::Blacklist => view! { <BlacklistModal/> }.into_any(),
                            })
                    }}
                </div>
            </div>
        </Show>
    }
}

#[component]
fn ModalHead(title: &'static str) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="mh">
            <h2>{title}</h2>
            <button class="ib" aria-label="Закрыть" on:click=move |_| ctx.modal.set(None)>
                {icon("x", 18, false)}
            </button>
        </div>
    }
}

fn gift_variant_pretty(variant: &str) -> String {
    let mut out = String::new();
    let mut cap = true;
    for ch in variant.chars() {
        if ch == '_' || ch == '-' || ch.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            cap = true;
        } else if cap {
            out.extend(ch.to_uppercase());
            cap = false;
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn upgrade_backdrop_label(gift_id: &str, seed: &str) -> String {
    crate::gift_bg::background_name_for_seed(gift_id, seed)
        .unwrap_or("Фон Telegram")
        .to_string()
}

#[component]
fn GiftUpgradeOverlayHost() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div>
            {move || match ctx.upgrade.get() {
                None => ().into_any(),
                Some(UpgradeAnim::Spinning(state)) => {
                    view! { <GiftUpgradeSpin state=state/> }.into_any()
                }
                Some(UpgradeAnim::Done(state)) => {
                    view! { <GiftUpgradeResult state=state/> }.into_any()
                }
            }}
        </div>
    }
}

/// Карточка улучшения в стиле Telegram: модель крутится «рилом» на настоящем
/// фоне, строки модели и фона мигают, затем карточка останавливается на результате.
#[component]
fn GiftUpgradeSpin(state: UpgradeSpinState) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let UpgradeSpinState {
        gift_id,
        tg,
        gift_name,
        variants,
        bg_seed,
        landed_bg,
        target,
        landed,
    } = state;
    let len = variants.len();
    let spin_started = js_sys::Date::now();
    let start = if len > 0 {
        (js_sys::Date::now() as usize) % len
    } else {
        0
    };
    let pick = |offset: usize| -> String {
        if len == 0 {
            String::new()
        } else {
            variants[(start + offset) % len].clone()
        }
    };
    let cur_v = RwSignal::new(pick(0));
    let cur_bg = RwSignal::new(bg_seed.clone());
    let next_v = RwSignal::new(pick(1 % len.max(1)));
    let prev_v = RwSignal::new(pick(len.saturating_sub(1)));
    let idx = RwSignal::new(start);
    let stopped = Arc::new(AtomicBool::new(false));
    let stop_cleanup = stopped.clone();
    on_cleanup(move || stop_cleanup.store(true, Ordering::Relaxed));
    if len <= 1 {
        landed.store(true, Ordering::Relaxed);
    } else {
        let loop_stopped = stopped.clone();
        let loop_variants = variants.clone();
        let loop_landed_bg = landed_bg.clone();
        spawn_local(async move {
            // Быстрое вращение, пока сервер не вернул модель и не прошло ~1.45 c.
            loop {
                if loop_stopped.load(Ordering::Relaxed) {
                    return;
                }
                let target_raw = target.load(Ordering::Relaxed);
                let elapsed = js_sys::Date::now() - spin_started;
                if target_raw != 0 && elapsed >= 1450.0 {
                    break;
                }
                gloo_timers::future::TimeoutFuture::new(76).await;
                if loop_stopped.load(Ordering::Relaxed) {
                    return;
                }
                idx.update(|i| *i = (*i + 1) % len);
                let i = idx.get_untracked();
                cur_v.set(loop_variants[i].clone());
                prev_v.set(loop_variants[(i + len - 1) % len].clone());
                next_v.set(loop_variants[(i + 1) % len].clone());
            }
            let target_raw = target.load(Ordering::Relaxed);
            if target_raw == 0 {
                return;
            }
            // Плавно замедляемся и останавливаемся ровно на выпавшей модели.
            let target_idx = (target_raw - 1) % len;
            let delays: [u32; 8] = [44, 56, 72, 92, 118, 146, 182, 220];
            let steps = delays.len();
            for (k, delay) in delays.iter().enumerate() {
                if loop_stopped.load(Ordering::Relaxed) {
                    return;
                }
                gloo_timers::future::TimeoutFuture::new(*delay).await;
                if loop_stopped.load(Ordering::Relaxed) {
                    return;
                }
                let i = if k + 1 == steps {
                    target_idx
                } else {
                    (target_idx + len - (steps - 1 - k)) % len
                };
                idx.set(i);
                cur_v.set(loop_variants[i].clone());
                if k + 1 == steps {
                    let final_bg = loop_landed_bg
                        .lock()
                        .map(|seed| seed.clone())
                        .unwrap_or_default();
                    if !final_bg.trim().is_empty() {
                        cur_bg.set(final_bg);
                    }
                }
                prev_v.set(loop_variants[(i + len - 1) % len].clone());
                next_v.set(loop_variants[(i + 1) % len].clone());
            }
            landed.store(true, Ordering::Relaxed);
            while !loop_stopped.load(Ordering::Relaxed) {
                gloo_timers::future::TimeoutFuture::new(120).await;
            }
        });
    }
    let preload = variants
        .iter()
        .map(|variant| {
            let url = gift_variant_img(&tg, variant);
            view! { <img src=url alt=""/> }
        })
        .collect_view();
    let model_count = variants.len();
    let gid_style = gift_id.clone();
    // Фон во время улучшения фиксирован и не меняется вместе с моделью.
    // Уровень 1 нужен, чтобы у каталожных подарков сразу показывался
    // настоящий backdrop, а не дефолтный градиент.
    let hero_style = move || gift_theme_style_for(&gid_style, 1, &cur_bg.get());
    let model_label = move || {
        let v = cur_v.get();
        if v.is_empty() {
            "…".to_string()
        } else {
            gift_variant_pretty(&v)
        }
    };
    let gid_bg = gift_id;
    let bg_label = move || upgrade_backdrop_label(&gid_bg, &cur_bg.get());
    let tg_cur = tg.clone();
    let cur_src = move || gift_variant_img(&tg_cur, &cur_v.get());
    let tg_prev = tg.clone();
    let prev_src = move || gift_variant_img(&tg_prev, &prev_v.get());
    let next_src = move || gift_variant_img(&tg, &next_v.get());
    let skip = move |_| {
        ctx.upgrade_skip.set(true);
        ctx.upgrade.set(None);
    };
    let title = if gift_name.trim().is_empty() {
        "Подарок".to_string()
    } else {
        gift_name
    };
    view! {
        <div
            class="gft-rv-overlay"
            role="dialog"
            aria-modal="true"
            aria-label="Улучшение подарка"
        >
            <div class="gft-rv-sheet gft-rv-sheet-spin">
                <div class="gft-rv-preload" aria-hidden="true">{preload}</div>
                <div class="gft-rv-hero" style=hero_style>
                    <div class="gft-rv-top">
                        <button
                            class="gft-rv-x"
                            type="button"
                            aria-label="Пропустить анимацию"
                            on:click=skip
                        >
                            {icon("x", 16, false)}
                        </button>
                    </div>
                    <div class="gft-rv-stage">
                        <img class="gft-rv-ghost gft-rv-l" src=prev_src alt=""/>
                        <img class="gft-rv-ghost gft-rv-r" src=next_src alt=""/>
                        <img class="gft-rv-main" src=cur_src alt=""/>
                    </div>
                    <div class="gft-rv-heading">
                        <h2>{title}</h2>
                        <div class="gft-rv-sub">
                            {format!("Улучшаем подарок · {} моделей", model_count)}
                        </div>
                    </div>
                </div>
                <div class="gft-rv-panel">
                    <div class="gft-rv-table">
                        <div class="gft-rv-row">
                            <span>"Владелец"</span>
                            <b>"Вы"</b>
                        </div>
                        <div class="gft-rv-row">
                            <span>"Модель"</span>
                            <b class="gft-rv-reel-text">{model_label}</b>
                        </div>
                        <div class="gft-rv-row">
                            <span>"Фон"</span>
                            <b class="gft-rv-reel-text">{bg_label}</b>
                        </div>
                        <div class="gft-rv-row">
                            <span>"Статус"</span>
                            <b class="gft-rv-pending">"Улучшается…"</b>
                        </div>
                    </div>
                    <button class="gft-rv-btn" type="button" on:click=skip>"Пропустить"</button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn GiftUpgradeResult(state: UpgradeDoneState) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let UpgradeDoneState { claim, spin } = state;
    let UpgradeSpinState { gift_name, .. } = spin;
    let level = claim.un.max(1);
    let claim_seed = claim_backdrop_seed(&claim);
    let hero_style = gift_theme_style_for(&claim.id, level, &claim_seed);
    let tg = if claim.tg.trim().is_empty() {
        gift_short(&claim.id).unwrap_or("").to_string()
    } else {
        claim.tg.clone()
    };
    let variant_img = if !claim.m.trim().is_empty() {
        gift_variant_img(&tg, &claim.m)
    } else {
        String::new()
    };
    let fallback = if !variant_img.trim().is_empty() {
        variant_img
    } else if claim.img.trim().is_empty() {
        gift_base_img(&claim.id).unwrap_or_default()
    } else {
        claim.img.clone()
    };
    let tgs = gift_model_url(&gift_claim_tgs(&claim));
    let model_label = if claim.m.trim().is_empty() {
        claim.n.clone()
    } else {
        gift_variant_pretty(&claim.m)
    };
    let bg_label = upgrade_backdrop_label(&claim.id, &claim_seed);
    let sub_label = if claim.num > 0 {
        format!("Коллекционный №{}", claim.num)
    } else {
        "Улучшенный подарок".to_string()
    };
    let title = if gift_name.trim().is_empty() {
        claim.n.clone()
    } else {
        gift_name
    };
    let close = move |_| {
        ctx.upgrade_skip.set(false);
        ctx.upgrade.set(None);
    };
    view! {
        <div
            class="gft-rv-overlay"
            role="dialog"
            aria-modal="true"
            aria-label="Подарок улучшен"
        >
            <div class="gft-rv-sheet gft-rv-sheet-done">
                <div class="gft-rv-hero" style=hero_style>
                    <div class="gft-rv-top">
                        <button
                            class="gft-rv-x"
                            type="button"
                            aria-label="Закрыть"
                            on:click=close
                        >
                            {icon("x", 16, false)}
                        </button>
                    </div>
                    <div class="gft-rv-stage gft-rv-stage-done">
                        <div class="gft-rv-bloom" aria-hidden="true"></div>
                        <div class="gft-rv-final gft-art">
                            <GiftTgs url=tgs fallback=fallback/>
                        </div>
                    </div>
                    <div class="gft-rv-heading">
                        <h2>{title}</h2>
                        <div class="gft-rv-sub">{sub_label}</div>
                    </div>
                </div>
                <div class="gft-rv-panel">
                    <div class="gft-rv-table">
                        <div class="gft-rv-row">
                            <span>"Владелец"</span>
                            <b>"Вы"</b>
                        </div>
                        <div class="gft-rv-row">
                            <span>"Модель"</span>
                            <b class="gft-rv-final-val">{model_label}</b>
                        </div>
                        <div class="gft-rv-row">
                            <span>"Фон"</span>
                            <b>{bg_label}</b>
                        </div>
                        <div class="gft-rv-row">
                            <span>"Статус"</span>
                            <b class="gft-rv-ok">"Улучшен"</b>
                        </div>
                    </div>
                    <button class="gft-rv-btn" type="button" on:click=close>"Продолжить"</button>
                </div>
            </div>
        </div>
    }
}

fn gift_market_view(
    balance: u64,
    mine: Vec<GiftClaim>,
    catalog: Vec<Gift>,
    query: RwSignal<String>,
    selected: RwSignal<Option<String>>,
    selected_claim: RwSignal<Option<String>>,
    confirm: RwSignal<bool>,
    buy_error: RwSignal<String>,
    confirm_upgrade: RwSignal<bool>,
    upgrade_error: RwSignal<String>,
) -> AnyView {
    let mine_empty = mine.is_empty();
    let mine_count = mine.len();
    let mut owned_counts: HashMap<String, usize> = HashMap::new();
    for claim in &mine {
        *owned_counts.entry(claim.id.clone()).or_default() += 1;
    }
    let upgradable_ids: HashSet<String> = catalog
        .iter()
        .filter(|gift| {
            !gift_variants(gift).is_empty()
                && mine
                    .iter()
                    .any(|claim| claim.id == gift.id && claim.up == 0 && claim.un == 0)
        })
        .map(|gift| gift.id.clone())
        .collect();
    let mut upgradable_keys: HashMap<String, String> = HashMap::new();
    for gift in &catalog {
        if !upgradable_ids.contains(&gift.id) {
            continue;
        }
        if let Some(claim) = mine
            .iter()
            .find(|claim| claim.id == gift.id && claim.up == 0 && claim.un == 0)
        {
            upgradable_keys.insert(gift.id.clone(), claim.key_or_id());
        }
    }
    let live_count = catalog.len();
    let q = query.get().trim().to_lowercase();
    let has_query = !q.is_empty();
    let mut list = catalog;
    if has_query {
        list.retain(|gift| {
            gift.n.to_lowercase().contains(&q) || gift.id.to_lowercase().contains(&q)
        });
    }
    let count_label = if has_query {
        format!("найдено {}", list.len())
    } else {
        format!("{live_count} шт.")
    };
    view! {
        <div class="gft-market">
            <ModalHead title="Подарки"/>
            <div class="gft-wallet">
                <div class="gft-wallet-ic">{icon("spark", 19, true)}</div>
                <div class="gft-wallet-info">
                    <span>"Ваш баланс"</span>
                    <b>{grams_label(balance)}</b>
                </div>
                <small>"граммы"</small>
            </div>

            <div class="gft-sec-row">
                <div class="gft-sec">"Мои подарки"</div>
                <span class="gft-sec-note">{format!("{mine_count} шт.")}</span>
            </div>
            {if mine_empty {
                view! {
                    <div class="gft-empty">
                        "Пока пусто. Купите первый подарок в маркете ниже — он появится здесь и в профиле."
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <div class="gft-pgrid">
                        {mine
                            .into_iter()
                            .map(|claim| {
                                let can_upgrade = upgradable_ids.contains(&claim.id)
                                    && claim.up == 0
                                    && claim.un == 0;
                                let gid = claim.id.clone();
                                let key = claim.key_or_id();
                                gift_claim_grid_card(&claim, can_upgrade, false, move |_| {
                                    selected.set(Some(gid.clone()));
                                    selected_claim.set(Some(key.clone()));
                                    confirm.set(false);
                                    buy_error.set(String::new());
                                    confirm_upgrade.set(false);
                                    upgrade_error.set(String::new());
                                })
                            })
                            .collect_view()}
                    </div>
                }
                .into_any()
            }}

            <div class="gft-sec-row">
                <div class="gft-sec">"Маркет подарков"</div>
                <span class="gft-sec-note">{count_label}</span>
            </div>
            <div class="gft-search">
                {icon("search", 16, false)}
                <input
                    type="text"
                    placeholder="Поиск подарка"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| query.set(event_target_value(&ev))
                />
                {if has_query {
                    view! {
                        <button
                            class="gft-search-x"
                            type="button"
                            aria-label="Очистить поиск"
                            on:click=move |_| query.set(String::new())
                        >
                            "×"
                        </button>
                    }
                    .into_any()
                } else {
                    ().into_any()
                }}
            </div>
            {if live_count == 0 {
                view! {
                    <div class="gft-empty">
                        "Маркет пока пуст. Администратор выложит подарки в каталог — здесь появятся цены и покупка за граммы."
                    </div>
                }
                .into_any()
            } else if list.is_empty() {
                view! {
                    <div class="gft-empty">"По запросу ничего не найдено."</div>
                }
                .into_any()
            } else {
                view! {
                    <div class="gft-mgrid">
                        {list
                            .into_iter()
                            .map(|gift| {
                                let owned_count = owned_counts.get(&gift.id).copied().unwrap_or(0);
                                let owned = owned_count > 0;
                                let in_stock = gift.in_stock();
                                let limited = gift.limited();
                                let price = gift.price();
                                let ribbon = if !in_stock {
                                    view! {
                                        <span class="gft-pribbon sold">
                                            <span>"продано"</span>
                                        </span>
                                    }
                                    .into_any()
                                } else if limited {
                                    view! {
                                        <span class="gft-pribbon">
                                            <span>{format!("1 из {}", gift.q.max(0))}</span>
                                        </span>
                                    }
                                    .into_any()
                                } else {
                                    ().into_any()
                                };
                                let own_mark = if owned {
                                    let text = if owned_count > 1 {
                                        format!("×{owned_count}")
                                    } else {
                                        "✓".to_string()
                                    };
                                    view! { <span class="gft-mown">{text}</span> }.into_any()
                                } else {
                                    ().into_any()
                                };
                                let img = gift_static_img_src(&gift.id, &gift.img);
                                let sticker = if img.trim().is_empty() {
                                    view! { icon("gift", 34, false) }.into_any()
                                } else {
                                    view! { <img src=img loading="lazy" alt=""/> }.into_any()
                                };
                                let market_seed = format!("base:{}", gift.id);
                                let market_theme =
                                    gift_theme_class_for(&gift.id, 1, &market_seed);
                                let market_style =
                                    gift_theme_style_for(&gift.id, 1, &market_seed);
                                let card_class = if !in_stock {
                                    format!("gft-mcard sold {market_theme}")
                                } else if owned {
                                    format!("gft-mcard owned {market_theme}")
                                } else {
                                    format!("gft-mcard {market_theme}")
                                };
                                let title = if gift.n.trim().is_empty() {
                                    "Подарок".to_string()
                                } else {
                                    gift.n.clone()
                                };
                                let price_title = if price == 0 {
                                    "Бесплатно".to_string()
                                } else {
                                    grams_label(price)
                                };
                                let gid = gift.id.clone();
                                let upgrade_key = upgradable_keys.get(&gid).cloned();
                                view! {
                                    <button
                                        class=card_class
                                        style=market_style
                                        type="button"
                                        title=title
                                        on:click=move |_| {
                                            selected.set(Some(gid.clone()));
                                            selected_claim.set(upgrade_key.clone());
                                            confirm.set(false);
                                            buy_error.set(String::new());
                                            confirm_upgrade.set(false);
                                            upgrade_error.set(String::new());
                                        }
                                    >
                                        {ribbon}
                                        {own_mark}
                                        <div class="gft-msticker">{sticker}</div>
                                        {if price == 0 {
                                            view! { <span class="gft-price free">"Бесплатно"</span> }
                                                .into_any()
                                        } else {
                                            view! {
                                                <span class="gft-price" title=price_title>
                                                    <i class="gft-coin"></i>
                                                    {group_digits(price)}
                                                </span>
                                            }
                                            .into_any()
                                        }}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                }
                .into_any()
            }}
        </div>
    }
    .into_any()
}

fn gift_detail_view(
    ctx: Ctx,
    gift: Gift,
    owned_claims: Vec<GiftClaim>,
    selected_claim: RwSignal<Option<String>>,
    owners: usize,
    balance: u64,
    variants: Vec<String>,
    selected: RwSignal<Option<String>>,
    confirm: RwSignal<bool>,
    busy: RwSignal<bool>,
    buy_error: RwSignal<String>,
    confirm_upgrade: RwSignal<bool>,
    busy_upgrade: RwSignal<bool>,
    upgrade_error: RwSignal<String>,
    prev_gid: Option<String>,
    next_gid: Option<String>,
) -> AnyView {
    let selected_key = selected_claim.get();
    let owned_claim = owned_claims
        .iter()
        .find(|claim| {
            selected_key
                .as_deref()
                .is_some_and(|key| claim.key_or_id() == key)
        })
        .cloned()
        .or_else(|| owned_claims.first().cloned());
    let owned = !owned_claims.is_empty();
    let upgradable = owned_claim.as_ref().is_some_and(|claim| {
        !variants.is_empty() && claim.up == 0 && claim.un == 0
    });
    let claim_key = owned_claim
        .as_ref()
        .map(|claim| claim.key_or_id())
        .unwrap_or_default();
    let limited = gift.limited();
    let in_stock = gift.in_stock();
    let price = gift.price();
    let price_label = if price == 0 {
        "Бесплатно".to_string()
    } else {
        grams_label(price)
    };
    let enough = balance >= price;
    let shortfall = price.saturating_sub(balance);
    let upgrade_price = gift.upgrade_price();
    let upgrade_price_label = if upgrade_price == 0 {
        "бесплатно".to_string()
    } else {
        grams_label(upgrade_price)
    };
    let enough_upgrade = balance >= upgrade_price;
    let upgrade_shortfall = upgrade_price.saturating_sub(balance);
    let level = owned_claim.as_ref().map(|claim| claim.un.max(0)).unwrap_or(0);
    let upgraded = owned_claim
        .as_ref()
        .is_some_and(|claim| claim.up > 0 || claim.un > 0);
    let claim_num = owned_claim.as_ref().map(|claim| claim.num).unwrap_or(0);
    let stage_seed = owned_claim
        .as_ref()
        .map(claim_backdrop_seed)
        .unwrap_or_else(|| format!("base:{}", gift.id));
    let on_backdrop = gift_has_real_backdrop(&gift.id, level);
    let header_class = if on_backdrop {
        format!(
            "gft-dhead {}",
            gift_theme_class_for(&gift.id, level, &stage_seed)
        )
    } else {
        "gft-dhead".to_string()
    };
    let header_style = if on_backdrop {
        gift_theme_style_for(&gift.id, level, &stage_seed)
    } else {
        String::new()
    };
    let title = if !gift.n.trim().is_empty() {
        gift.n.clone()
    } else if let Some(claim) = owned_claim.as_ref().filter(|c| !c.n.trim().is_empty()) {
        claim.n.clone()
    } else {
        "Подарок".to_string()
    };
    let subtitle = if claim_num > 0 {
        view! {
            <div class="gft-dsub">
                {format!("№{}", group_digits(claim_num as u64))}
            </div>
        }
        .into_any()
    } else if upgraded {
        view! { <div class="gft-dsub">"Улучшенный подарок"</div> }.into_any()
    } else if price == 0 {
        view! { <div class="gft-dsub price">"Бесплатно"</div> }.into_any()
    } else {
        view! {
            <div class="gft-dsub price">
                <i class="gft-coin"></i>
                {grams_label(price)}
            </div>
        }
        .into_any()
    };
    let sticker = match owned_claim.as_ref() {
        Some(claim) => gift_claim_live_sticker(claim),
        None => gift_live_sticker(&gift),
    };
    let owner_label = if owned {
        "Вы".to_string()
    } else {
        "Не приобретён".to_string()
    };
    let model_label = match owned_claim.as_ref() {
        Some(claim) if !claim.m.trim().is_empty() => gift_variant_pretty(&claim.m),
        _ if variants.is_empty() => "—".to_string(),
        _ => "Базовая".to_string(),
    };
    let backdrop_label = if on_backdrop {
        upgrade_backdrop_label(&gift.id, &stage_seed)
    } else {
        "Стандартный".to_string()
    };
    let availability_label = if limited {
        format!("{} из {}", gift.left_count(), gift.q.max(0))
    } else {
        "Без ограничений".to_string()
    };
    let gifted_by = owned_claim
        .as_ref()
        .map(|claim| claim.gf.trim().to_string())
        .filter(|gf| !gf.is_empty());

    let buy_action = if owned {
        if price == 0 {
            "Получить ещё бесплатно".to_string()
        } else {
            format!("Купить ещё за {price_label}")
        }
    } else if price == 0 {
        "Получить бесплатно".to_string()
    } else {
        format!("Купить за {price_label}")
    };
    let buy_confirm_title = if owned {
        "Подтвердить покупку ещё одной копии"
    } else {
        "Подтвердить покупку"
    };
    let buy_confirm_text = if price == 0 {
        if owned {
            format!("Получить ещё одну копию «{}» бесплатно?", gift.n)
        } else {
            format!("Получить «{}» бесплатно?", gift.n)
        }
    } else if owned {
        format!(
            "Купить ещё одну копию «{}» за {}? Сумма спишется с баланса.",
            gift.n, price_label
        )
    } else {
        format!(
            "Купить «{}» за {}? Сумма спишется с баланса.",
            gift.n, price_label
        )
    };

    let give_open = RwSignal::new(false);
    let target = RwSignal::new(String::new());
    let busy_give = RwSignal::new(false);
    let give_error = RwSignal::new(String::new());
    let busy_status = RwSignal::new(false);
    let status_error = RwSignal::new(String::new());
    let is_status = owned_claim.as_ref().is_some_and(|claim| claim.ps);

    let back_click = move |_| {
        selected.set(None);
        selected_claim.set(None);
        confirm.set(false);
        buy_error.set(String::new());
        confirm_upgrade.set(false);
        upgrade_error.set(String::new());
    };
    let close_click = move |_| ctx.modal.set(None);

    let nav_prev = prev_gid.clone();
    let prev_click = move |_| {
        if let Some(gid) = nav_prev.clone() {
            selected.set(Some(gid));
            selected_claim.set(None);
            confirm.set(false);
            buy_error.set(String::new());
            confirm_upgrade.set(false);
            upgrade_error.set(String::new());
        }
    };
    let nav_next = next_gid.clone();
    let next_click = move |_| {
        if let Some(gid) = nav_next.clone() {
            selected.set(Some(gid));
            selected_claim.set(None);
            confirm.set(false);
            buy_error.set(String::new());
            confirm_upgrade.set(false);
            upgrade_error.set(String::new());
        }
    };
    let has_nav = prev_gid.is_some() || next_gid.is_some();

    let copies_dots = if owned_claims.len() > 1 {
        view! {
            <div class="gft-cdots">
                {owned_claims
                    .iter()
                    .enumerate()
                    .map(|(index, claim)| {
                        let key = claim.key_or_id();
                        let active = owned_claim
                            .as_ref()
                            .is_some_and(|current| current.key_or_id() == key);
                        let key_click = key.clone();
                        view! {
                            <button
                                type="button"
                                class=if active { "on" } else { "" }
                                aria-label=format!("Экземпляр {}", index + 1)
                                on:click=move |_| {
                                    selected_claim.set(Some(key_click.clone()));
                                    confirm.set(false);
                                    buy_error.set(String::new());
                                    confirm_upgrade.set(false);
                                    upgrade_error.set(String::new());
                                }
                            ></button>
                        }
                    })
                    .collect_view()}
            </div>
        }
        .into_any()
    } else {
        ().into_any()
    };

    let gid_status = gift.id.clone();
    let key_status = claim_key.clone();
    let status_click = move |_| {
        if busy_status.get_untracked() {
            return;
        }
        let Some((session, _)) = storage::load_profile() else {
            let message =
                "Сессия истекла. Выйдите и войдите заново по коду из бота.".to_string();
            status_error.set(message.clone());
            show_toast(ctx, message);
            return;
        };
        let on = !is_status;
        let gid_live = gid_status.clone();
        let key_live = key_status.clone();
        busy_status.set(true);
        status_error.set(String::new());
        spawn_local(async move {
            match api_call(
                "gift_status",
                json!({
                    "session": session,
                    "gift": gid_live.clone(),
                    "key": key_live.clone(),
                    "on": on
                }),
            )
            .await
            {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    apply_gift_status(ctx, &gid_live, &key_live, on, &value);
                    let activated = value
                        .get("activated")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    busy_status.set(false);
                    show_toast(
                        ctx,
                        if on && activated {
                            "Premium активирован, подарок установлен в статус"
                        } else if on {
                            "Подарок установлен в премиум-статус"
                        } else {
                            "Подарок убран из премиум-статуса"
                        },
                    );
                }
                Ok(value) => {
                    busy_status.set(false);
                    let message = gift_status_error_text(&value);
                    status_error.set(message.clone());
                    show_toast(ctx, message);
                }
                Err(message) => {
                    busy_status.set(false);
                    status_error.set(message.clone());
                    show_toast(ctx, message);
                }
            }
        });
    };

    let gid_give = gift.id.clone();
    let key_give = claim_key.clone();
    let give_click = move |_| {
        if busy_give.get_untracked() {
            return;
        }
        let Some((session, _)) = storage::load_profile() else {
            let message =
                "Сессия истекла. Выйдите и войдите заново по коду из бота.".to_string();
            give_error.set(message.clone());
            show_toast(ctx, message);
            return;
        };
        let to = target
            .get_untracked()
            .trim()
            .trim_start_matches('@')
            .to_lowercase();
        if to.is_empty() {
            give_error.set("Укажите ник получателя".into());
            return;
        }
        let me_live = ctx.me.get_untracked().unwrap_or_default();
        if to == me_live.to_lowercase() {
            give_error.set("Нельзя подарить подарок самому себе".into());
            return;
        }
        let gid_live = gid_give.clone();
        let key_live = key_give.clone();
        busy_give.set(true);
        give_error.set(String::new());
        spawn_local(async move {
            match api_call(
                "gift_give",
                json!({
                    "session": session,
                    "gift": gid_live.clone(),
                    "key": key_live.clone(),
                    "to": to.clone()
                }),
            )
            .await
            {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    let to_done = value
                        .get("to")
                        .and_then(Value::as_str)
                        .unwrap_or(&to)
                        .to_string();
                    let given = value
                        .get("claim")
                        .cloned()
                        .and_then(|raw| serde_json::from_value::<GiftClaim>(raw).ok());
                    if let Some(given) = given {
                        apply_gift_give(ctx, &me_live, &to_done, &gid_live, &key_live, &given);
                        show_toast(ctx, format!("Подарок подарен @{to_done}"));
                        give_open.set(false);
                        target.set(String::new());
                    } else {
                        give_error.set("Сервер не вернул данные подарка".into());
                    }
                    busy_give.set(false);
                }
                Ok(value) => {
                    busy_give.set(false);
                    let message = gift_give_error_text(&value);
                    give_error.set(message.clone());
                    show_toast(ctx, message);
                }
                Err(message) => {
                    busy_give.set(false);
                    give_error.set(message.clone());
                    show_toast(ctx, message);
                }
            }
        });
    };

    let suggestions = move || {
        let q = target
            .get()
            .trim()
            .trim_start_matches('@')
            .to_lowercase();
        if q.is_empty() {
            return ().into_any();
        }
        let me_local = ctx.me.get().unwrap_or_default();
        let mut list: Vec<(String, String)> = ctx.state.with(|s| {
            s.users
                .values()
                .filter(|u| {
                    u.n != me_local
                        && !u.bot
                        && !u.del
                        && (u.nick_matches(&q)
                            || u.dn.to_lowercase().contains(&q))
                })
                .map(|u| (u.n.clone(), s.display(&u.n)))
                .collect()
        });
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list.truncate(6);
        if list.is_empty() {
            return ().into_any();
        }
        view! {
            <div class="gp-candidates">
                {list
                    .into_iter()
                    .map(|(nick, display)| {
                        let pick = nick.clone();
                        view! {
                            <button
                                class="chip"
                                type="button"
                                on:click=move |_| target.set(pick.clone())
                            >
                                {format!("@{nick} · {display}")}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        }
        .into_any()
    };

    let buy_gift = gift.clone();
    let buy_click = move |_| {
        if busy.get_untracked() {
            return;
        }
        let Some((session, _)) = storage::load_profile() else {
            let message =
                "Сессия истекла. Выйдите и войдите заново по коду из бота.".to_string();
            buy_error.set(message.clone());
            show_toast(ctx, message);
            return;
        };
        let gid = buy_gift.id.clone();
        let gift_name = buy_gift.n.clone();
        let buy_price = buy_gift.price();
        busy.set(true);
        buy_error.set(String::new());
        spawn_local(async move {
            match api_call("gift_buy", json!({ "session": session, "gift": gid.clone() })).await {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    apply_gift_purchase(ctx, &gid, &value);
                    if let Some(key) = value
                        .get("claim")
                        .and_then(|claim| {
                            claim
                                .get("key")
                                .and_then(Value::as_str)
                                .or_else(|| claim.get("id").and_then(Value::as_str))
                        })
                        .filter(|key| !key.trim().is_empty())
                    {
                        selected_claim.set(Some(key.to_string()));
                    }
                    confirm_upgrade.set(false);
                    upgrade_error.set(String::new());
                    busy.set(false);
                    confirm.set(false);
                    buy_error.set(String::new());
                    if buy_price == 0 {
                        show_toast(ctx, format!("Подарок «{gift_name}» получен"));
                    } else {
                        show_toast(ctx, format!("Подарок «{gift_name}» куплен"));
                    }
                }
                Ok(value) => {
                    let message = gift_buy_error_text(&value);
                    busy.set(false);
                    buy_error.set(message.clone());
                    show_toast(ctx, message);
                }
                Err(message) => {
                    busy.set(false);
                    buy_error.set(message.clone());
                    show_toast(ctx, message);
                }
            }
        });
    };

    let upgrade_gid = gift.id.clone();
    let upgrade_key = claim_key.clone();
    let spin_bg_seed = owned_claim
        .as_ref()
        .map(claim_backdrop_seed)
        .filter(|seed| !seed.trim().is_empty())
        .unwrap_or_else(|| format!("spin:{}:{}", gift.id, now_ms() as u64));
    let upgrade_spin = UpgradeSpinState {
        gift_id: gift.id.clone(),
        tg: if gift.tg.trim().is_empty() {
            gift_short(&gift.id).unwrap_or("").to_string()
        } else {
            gift.tg.clone()
        },
        gift_name: gift.n.clone(),
        variants: variants.clone(),
        bg_seed: spin_bg_seed,
        landed_bg: Arc::new(std::sync::Mutex::new(String::new())),
        target: Arc::new(AtomicUsize::new(0)),
        landed: Arc::new(AtomicBool::new(false)),
    };
    let upgrade_click = move |_| {
        if busy_upgrade.get_untracked() {
            return;
        }
        let Some((session, _)) = storage::load_profile() else {
            let message =
                "Сессия истекла. Выйдите и войдите заново по коду из бота.".to_string();
            upgrade_error.set(message.clone());
            show_toast(ctx, message);
            return;
        };
        let gid = upgrade_gid.clone();
        let claim_key = upgrade_key.clone();
        let spin_state = upgrade_spin.clone();
        let spin_live = upgrade_spin.clone();
        let spin_done = upgrade_spin.clone();
        let started = now_ms();
        busy_upgrade.set(true);
        upgrade_error.set(String::new());
        ctx.upgrade_skip.set(false);
        ctx.upgrade.set(Some(UpgradeAnim::Spinning(spin_state)));
        spawn_local(async move {
            match api_call(
                "gift_upgrade",
                json!({
                    "session": session,
                    "gift": gid.clone(),
                    "key": claim_key.clone()
                }),
            )
            .await
            {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    let claim = value
                        .get("claim")
                        .cloned()
                        .and_then(|raw| serde_json::from_value::<GiftClaim>(raw).ok());
                    if let Some(claim) = claim.as_ref() {
                        let final_seed = claim_backdrop_seed(claim);
                        if let Ok(mut slot) = spin_live.landed_bg.lock() {
                            *slot = final_seed;
                        }
                    }
                    if let Some(target_idx) = claim
                        .as_ref()
                        .and_then(|claim| spin_live.variants.iter().position(|v| v == &claim.m))
                    {
                        spin_live
                            .target
                            .store(target_idx + 1, Ordering::Relaxed);
                    } else {
                        spin_live.landed.store(true, Ordering::Relaxed);
                    }
                    apply_gift_upgrade(ctx, &gid, &value);
                    loop {
                        if ctx.upgrade_skip.get_untracked() {
                            break;
                        }
                        let elapsed = now_ms() - started;
                        let landed = spin_live.landed.load(Ordering::Relaxed);
                        if (elapsed >= 2600.0 && landed) || elapsed >= 5200.0 {
                            break;
                        }
                        let wait = if elapsed < 2600.0 {
                            (2600.0 - elapsed).clamp(24.0, 70.0)
                        } else {
                            30.0
                        } as u32;
                        gloo_timers::future::TimeoutFuture::new(wait).await;
                    }
                    busy_upgrade.set(false);
                    confirm_upgrade.set(false);
                    upgrade_error.set(String::new());
                    if ctx.upgrade_skip.get_untracked() {
                        ctx.upgrade.set(None);
                    } else if let Some(claim) = claim {
                        ctx.upgrade
                            .set(Some(UpgradeAnim::Done(UpgradeDoneState {
                                claim,
                                spin: spin_done,
                            })));
                    } else {
                        ctx.upgrade.set(None);
                        show_toast(ctx, "Подарок улучшен");
                    }
                }
                Ok(value) => {
                    ctx.upgrade.set(None);
                    let message = gift_upgrade_error_text(&value);
                    busy_upgrade.set(false);
                    upgrade_error.set(message.clone());
                    show_toast(ctx, message);
                }
                Err(message) => {
                    ctx.upgrade.set(None);
                    busy_upgrade.set(false);
                    upgrade_error.set(message.clone());
                    show_toast(ctx, message);
                }
            }
        });
    };

    view! {
        <div class="gft-detail">
            <div class=header_class style=header_style>
                <div class="gft-dhead-top">
                    <button
                        class="gft-dicon"
                        type="button"
                        aria-label="К подаркам"
                        on:click=back_click.clone()
                    >
                        {icon("back", 18, false)}
                    </button>
                    <button
                        class="gft-dicon"
                        type="button"
                        aria-label="Закрыть"
                        on:click=close_click.clone()
                    >
                        {icon("x", 18, false)}
                    </button>
                </div>
                <div class="gft-dstage">
                    {if has_nav {
                        view! {
                            <button
                                class="gft-dicon"
                                type="button"
                                aria-label="Предыдущий подарок"
                                title="Предыдущий подарок"
                                on:click=prev_click
                            >
                                {icon("prev", 18, false)}
                            </button>
                        }
                        .into_any()
                    } else {
                        view! { <span class="gft-dnav-sp"></span> }.into_any()
                    }}
                    <div class="gft-dsticker">{sticker}</div>
                    {if has_nav {
                        view! {
                            <button
                                class="gft-dicon"
                                type="button"
                                aria-label="Следующий подарок"
                                title="Следующий подарок"
                                on:click=next_click
                            >
                                {icon("next", 18, false)}
                            </button>
                        }
                        .into_any()
                    } else {
                        view! { <span class="gft-dnav-sp"></span> }.into_any()
                    }}
                </div>
                <h2 class="gft-dtitle">{title.clone()}</h2>
                {subtitle}
                {copies_dots}
                {if owned {
                    view! {
                        <div class="gft-tiles">
                            <button
                                class="gft-tile"
                                type="button"
                                on:click=move |_| {
                                    give_open.update(|open| *open = !*open);
                                    give_error.set(String::new());
                                }
                            >
                                {icon("gift", 21, false)}
                                <span>"Подарить"</span>
                            </button>
                            <button
                                class="gft-tile"
                                class:on=move || is_status
                                type="button"
                                disabled=move || busy_status.get()
                                on:click=status_click.clone()
                            >
                                {icon("star", 21, is_status)}
                                <span>
                                    {move || {
                                        if busy_status.get() {
                                            if is_status {
                                                "Убираю…".to_string()
                                            } else {
                                                "Ставлю…".to_string()
                                            }
                                        } else if is_status {
                                            "В статусе".to_string()
                                        } else {
                                            "В статус".to_string()
                                        }
                                    }}
                                </span>
                            </button>
                        </div>
                    }
                    .into_any()
                } else {
                    ().into_any()
                }}
            </div>
            <div class="gft-dbody">
                <div class="gft-info">
                    <div class="gft-info-row">
                        <span>"Владелец"</span>
                        <b>{owner_label}</b>
                    </div>
                    <div class="gft-info-row">
                        <span>"Модель"</span>
                        <b>{model_label}</b>
                    </div>
                    <div class="gft-info-row">
                        <span>"Фон"</span>
                        <b>{backdrop_label}</b>
                    </div>
                    <div class="gft-info-row">
                        <span>"Тираж"</span>
                        <b>{availability_label}</b>
                    </div>
                    <div class="gft-info-row">
                        <span>"В коллекциях"</span>
                        <b>{owners.to_string()}</b>
                    </div>
                    {gifted_by
                        .map(|gf| {
                            view! {
                                <div class="gft-info-row">
                                    <span>"Подарок от"</span>
                                    <b>{format!("@{gf}")}</b>
                                </div>
                            }
                            .into_any()
                        })
                        .unwrap_or_else(|| ().into_any())}
                </div>
                {move || {
                    if give_open.get() {
                        view! {
                            <div class="gft-givebox">
                                <input
                                    class="fld gft-giveinput"
                                    maxlength="34"
                                    placeholder="@ник получателя"
                                    autocomplete="off"
                                    prop:value=move || target.get()
                                    on:input=move |ev| target.set(event_target_value(&ev))
                                />
                                {suggestions}
                                <button
                                    class="btn gft-btn-buy"
                                    type="button"
                                    disabled=move || busy_give.get()
                                    on:click=give_click.clone()
                                >
                                    {move || if busy_give.get() { "Дарю…".to_string() } else { "Передать подарок".to_string() }}
                                </button>
                                <div class="gft-givehint">
                                    "Подарок перейдёт получателю. Улучшение и серийный номер сохранятся."
                                </div>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }
                }}
                {move || {
                    let message = give_error.get();
                    if message.is_empty() {
                        ().into_any()
                    } else {
                        view! { <div class="gft-error">{message}</div> }.into_any()
                    }
                }}
                {move || {
                    let message = status_error.get();
                    if message.is_empty() {
                        ().into_any()
                    } else {
                        view! { <div class="gft-error">{message}</div> }.into_any()
                    }
                }}
                <div class="gft-dfoot">
                    {move || {
                        if confirm.get() {
                            view! {
                                <div class="gft-confirm">
                                    <b>{buy_confirm_title}</b>
                                    <span>{buy_confirm_text.clone()}</span>
                                    <div class="gft-actions">
                                        <button
                                            class="btn gft-btn-ghost"
                                            type="button"
                                            disabled=move || busy.get()
                                            on:click=move |_| confirm.set(false)
                                        >
                                            "Отмена"
                                        </button>
                                        <button
                                            class="btn gft-btn-buy"
                                            type="button"
                                            style="flex:1"
                                            disabled=move || busy.get()
                                            on:click=buy_click.clone()
                                        >
                                            {move || {
                                                if busy.get() {
                                                    "Покупаю…".to_string()
                                                } else if price == 0 {
                                                    "Получить".to_string()
                                                } else {
                                                    "Купить".to_string()
                                                }
                                            }}
                                        </button>
                                    </div>
                                </div>
                            }
                            .into_any()
                        } else if confirm_upgrade.get() {
                            view! {
                                <div class="gft-confirm">
                                    <b>"Подтвердить улучшение"</b>
                                    <span>
                                        {format!(
                                            "Улучшить «{}» за {}? Сумма спишется с баланса.",
                                            title, upgrade_price_label
                                        )}
                                    </span>
                                    <div class="gft-actions">
                                        <button
                                            class="btn gft-btn-ghost"
                                            type="button"
                                            disabled=move || busy_upgrade.get()
                                            on:click=move |_| confirm_upgrade.set(false)
                                        >
                                            "Отмена"
                                        </button>
                                        <button
                                            class="btn gft-btn-buy"
                                            type="button"
                                            style="flex:1"
                                            disabled=move || busy_upgrade.get()
                                            on:click=upgrade_click.clone()
                                        >
                                            {move || {
                                                if busy_upgrade.get() {
                                                    "Улучшаю…".to_string()
                                                } else {
                                                    "Улучшить".to_string()
                                                }
                                            }}
                                        </button>
                                    </div>
                                </div>
                            }
                            .into_any()
                        } else if upgradable {
                            view! {
                                {if !enough_upgrade {
                                    view! {
                                        <div class="gft-note warn">
                                            {format!(
                                                "Не хватает {} — пополните баланс.",
                                                grams_label(upgrade_shortfall)
                                            )}
                                        </div>
                                    }
                                    .into_any()
                                } else {
                                    ().into_any()
                                }}
                                <button
                                    class="gft-primary"
                                    type="button"
                                    disabled=!enough_upgrade
                                    on:click=move |_| {
                                        confirm_upgrade.set(true);
                                        upgrade_error.set(String::new());
                                    }
                                >
                                    {format!("Улучшить за {upgrade_price_label}")}
                                </button>
                                {if in_stock {
                                    view! {
                                        <button
                                            class="gft-secondary"
                                            type="button"
                                            on:click=move |_| {
                                                confirm.set(true);
                                                buy_error.set(String::new());
                                            }
                                        >
                                            {if price == 0 {
                                                "Получить ещё копию бесплатно".to_string()
                                            } else {
                                                format!("Купить ещё копию · {price_label}")
                                            }}
                                        </button>
                                    }
                                    .into_any()
                                } else {
                                    view! { <div class="gft-note">"Тираж закончился"</div> }
                                        .into_any()
                                }}
                            }
                            .into_any()
                        } else if !in_stock {
                            view! {
                                <button class="gft-primary" type="button" disabled=true>
                                    "Тираж закончился"
                                </button>
                            }
                            .into_any()
                        } else if !enough {
                            view! {
                                <div class="gft-note warn">
                                    {format!(
                                        "Не хватает {} — пополните баланс.",
                                        grams_label(shortfall)
                                    )}
                                </div>
                                <button class="gft-primary" type="button" disabled=true>
                                    {buy_action.clone()}
                                </button>
                            }
                            .into_any()
                        } else {
                            view! {
                                <button
                                    class="gft-primary"
                                    type="button"
                                    on:click=move |_| {
                                        confirm.set(true);
                                        buy_error.set(String::new());
                                    }
                                >
                                    {buy_action.clone()}
                                </button>
                            }
                            .into_any()
                        }
                    }}
                    {move || {
                        let message = upgrade_error.get();
                        if message.is_empty() {
                            ().into_any()
                        } else {
                            view! { <div class="gft-error">{message}</div> }.into_any()
                        }
                    }}
                    {move || {
                        let message = buy_error.get();
                        if message.is_empty() {
                            ().into_any()
                        } else {
                            view! { <div class="gft-error">{message}</div> }.into_any()
                        }
                    }}
                </div>
            </div>
        </div>
    }
    .into_any()
}

#[component]
fn GiftsModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let focus = ctx.gift_focus.get_untracked();
    ctx.gift_focus.set(None);
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(focus.as_ref().map(|(gid, _)| gid.clone()));
    let selected_claim = RwSignal::new(focus.and_then(|(_, key)| key));
    let confirm = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let buy_error = RwSignal::new(String::new());
    let confirm_upgrade = RwSignal::new(false);
    let busy_upgrade = RwSignal::new(false);
    let upgrade_error = RwSignal::new(String::new());
    let back_id = register_back_handler(BackLayer::Modal, move || {
        if selected.get_untracked().is_some() {
            selected.set(None);
            selected_claim.set(None);
            confirm.set(false);
            buy_error.set(String::new());
            confirm_upgrade.set(false);
            upgrade_error.set(String::new());
            true
        } else {
            false
        }
    });
    on_cleanup(move || unregister_back_handler(back_id));
    view! {
        <div class="mp gftmp">
            {move || {
                let state = ctx.state.get();
                let me = ctx.me.get().unwrap_or_default();
                let balance = state.users.get(&me).map(|user| user.bal).unwrap_or(0);
                let mine = state.my_gifts.clone();
                if let Some(gid) = selected.get() {
                    let owned_claims: Vec<GiftClaim> = mine
                        .iter()
                        .filter(|claim| claim.id == gid)
                        .cloned()
                        .collect();
                    if let Some(gift) = state
                        .gifts
                        .get(&gid)
                        .cloned()
                        .or_else(|| owned_claims.first().map(gift_from_claim))
                        .filter(|gift| gift.live || !owned_claims.is_empty())
                    {
                        let owners = state
                            .gift_claims
                            .values()
                            .flatten()
                            .filter(|claim| claim.id == gift.id)
                            .count();
                        let variants = gift_variants(&gift);
                        let mut order: Vec<Gift> = state
                            .gifts
                            .values()
                            .filter(|item| item.live)
                            .cloned()
                            .collect();
                        order.sort_by(|a, b| {
                            b.ts.partial_cmp(&a.ts)
                                .unwrap_or(std::cmp::Ordering::Equal)
                                .then_with(|| a.id.cmp(&b.id))
                        });
                        let q = query.get().trim().to_lowercase();
                        if !q.is_empty()
                            && order
                                .iter()
                                .any(|item| item.id == gift.id)
                        {
                            let filtered: Vec<Gift> = order
                                .iter()
                                .filter(|item| {
                                    item.n.to_lowercase().contains(&q)
                                        || item.id.to_lowercase().contains(&q)
                                })
                                .cloned()
                                .collect();
                            if filtered.iter().any(|item| item.id == gift.id) {
                                order = filtered;
                            }
                        }
                        let (prev_gid, next_gid) = if order.len() > 1 {
                            match order.iter().position(|item| item.id == gift.id) {
                                Some(index) => (
                                    Some(order[(index + order.len() - 1) % order.len()].id.clone()),
                                    Some(order[(index + 1) % order.len()].id.clone()),
                                ),
                                None => (None, None),
                            }
                        } else {
                            (None, None)
                        };
                        return gift_detail_view(
                            ctx,
                            gift,
                            owned_claims,
                            selected_claim,
                            owners,
                            balance,
                            variants,
                            selected,
                            confirm,
                            busy,
                            buy_error,
                            confirm_upgrade,
                            busy_upgrade,
                            upgrade_error,
                            prev_gid,
                            next_gid,
                        );
                    }
                }
                let mut catalog: Vec<Gift> = state
                    .gifts
                    .values()
                    .filter(|gift| gift.live)
                    .cloned()
                    .collect();
                catalog.sort_by(|a, b| {
                    b.ts.partial_cmp(&a.ts)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| a.id.cmp(&b.id))
                });
                gift_market_view(
                    balance,
                    mine,
                    catalog,
                    query,
                    selected,
                    selected_claim,
                    confirm,
                    buy_error,
                    confirm_upgrade,
                    upgrade_error,
                )
            }}
        </div>
    }
}

#[component]
fn NewChatModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="mp">
            <ModalHead title="Новый чат"/>
            <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::NewGroup("g".into())))>
                <i class="ri" style="--c:#0a84ff">"👥"</i>
                <span>"Новая группа"<small>"Общий чат с участниками"</small></span>
            </button>
            <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::NewGroup("c".into())))>
                <i class="ri" style="--c:#ff9f0a">"📢"</i>
                <span>"Новый канал"<small>"Публикует только владелец"</small></span>
            </button>
            <button
                class="rw"
                on:click=move |_| {
                    ctx.modal.set(None);
                    open_chat(ctx, ROBOT);
                }
            >
                <i class="ri" style="--c:#7dffea">"🤖"</i>
                <span>"Новый бот"<small>"Откройте Palagram Robots"</small></span>
            </button>
            <button
                class="rw"
                on:click=move |_| {
                    ctx.modal.set(None);
                    ctx.page.set(2);
                }
            >
                <i class="ri" style="--c:#30d158">{icon("search", 18, false)}</i>
                <span>"Найти пользователя"<small>"Поиск по нику, имени или номеру"</small></span>
            </button>
        </div>
    }
}

#[component]
fn NewGroupModal(kind: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let channel = kind == "c";
    let title = if channel {
        "Новый канал"
    } else {
        "Новая группа"
    };
    let name = RwSignal::new(String::new());
    let desc = RwSignal::new(String::new());
    let hue_value = RwSignal::new(190u16);
    let selected = RwSignal::new(Vec::<String>::new());
    let me = ctx.me.get_untracked().unwrap_or_default();
    let candidates = ctx.state.with(|s| {
        s.users
            .values()
            .filter(|user| !user.bot && user.n != me)
            .map(|user| user.n.clone())
            .collect::<Vec<_>>()
    });
    let me_for_create = me.clone();

    let create = move || {
        let title_text = name.get().trim().to_string();
        if title_text.is_empty() {
            show_toast(ctx, "Введите название");
            return;
        }
        let mut id = title_text
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect::<String>();
        while id.contains("__") {
            id = id.replace("__", "_");
        }
        let id = id.trim_matches('_').to_string();
        if id.is_empty() {
            show_toast(ctx, "Название должно содержать буквы или цифры");
            return;
        }
        let id = ctx.state.with(|s| {
            let mut candidate = id.clone();
            let mut index = 2;
            while s.nick_taken(&candidate) {
                candidate = format!("{id}_{index}");
                index += 1;
            }
            candidate
        });
        let mut members = vec![me_for_create.clone()];
        for name in selected.get() {
            if !members.contains(&name) {
                members.push(name);
            }
        }
        let group = Group {
            id: id.clone(),
            dn: title_text,
            k: if channel { "c".into() } else { "g".into() },
            own: me_for_create.clone(),
            m: members,
            hue: hue_value.get(),
            d: desc.get().trim().to_string(),
            ..Default::default()
        };
        ctx.state.update(|s| {
            s.groups.insert(id.clone(), group);
            s.msgs.entry(group_key(&id)).or_default();
        });
        crate::firebase::push_group_meta(ctx.state, ctx.me, id.clone());
        ctx.modal.set(None);
        open_chat(ctx, &id);
        show_toast(
            ctx,
            if channel {
                "Канал создан"
            } else {
                "Группа создана"
            },
        );
    };

    view! {
        <div class="mp">
            <ModalHead title=title/>
            <label class="lb">"Название"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="40"
                placeholder=if channel { "Мой канал" } else { "Моя группа" }
                autocomplete="off"
                prop:value=move || name.get()
                on:input=move |ev| name.set(event_target_value(&ev))
            />
            <label class="lb">"Описание"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="120"
                placeholder="Необязательно"
                autocomplete="off"
                prop:value=move || desc.get()
                on:input=move |ev| desc.set(event_target_value(&ev))
            />
            <label class="lb">"Цвет"</label>
            <div class="sw">
                {[0u16, 35, 75, 140, 190, 230, 275, 320]
                    .into_iter()
                    .map(|value| {
                        view! {
                            <button
                                class:on=move || hue_value.get() == value
                                style=format!("background:hsl({value} 70% 58%)")
                                aria-label="Цвет"
                                on:click=move |_| hue_value.set(value)
                            ></button>
                        }
                    })
                    .collect_view()}
            </div>
            <label class="lb">{if channel { "Подписчики" } else { "Участники" }}</label>
            <div class="chips" style="margin-top:0">
                {if candidates.is_empty() {
                    view! {
                        <span class="mut2">
                            "Других пользователей пока нет — они смогут найти вас через поиск."
                        </span>
                    }
                    .into_any()
                } else {
                    candidates
                        .into_iter()
                        .map(|candidate| {
                            let value = candidate.clone();
                            let value_for_state = value.clone();
                            let is_on = move || selected.get().contains(&value_for_state);
                            view! {
                                <button
                                    class="chip"
                                    class:on=is_on
                                    on:click=move |_| {
                                        selected.update(|list| toggle_list(list, &value));
                                    }
                                >
                                    "@"{candidate.clone()}
                                </button>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
            <button class="btn wide" on:click=move |_| create()>
                "Создать"
            </button>
        </div>
    }
}

#[component]
fn EditProfileModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let me = ctx.me.get_untracked().unwrap_or_default();
    let user = ctx
        .state
        .with(|s| s.users.get(&me).cloned())
        .unwrap_or_default();
    let name = RwSignal::new(user.dn.clone());
    let nick = RwSignal::new(me.clone());
    let bio = RwSignal::new(user.bio.clone());
    let hue_value = RwSignal::new(user.hue);
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let banner_url = RwSignal::new(user.banner.clone());
    let banner_type = RwSignal::new(user.banner_type.clone());
    let banner_busy = RwSignal::new(false);
    let banner_error = RwSignal::new(String::new());
    let banner_photo_input = NodeRef::<leptos::html::Input>::new();
    let banner_video_input = NodeRef::<leptos::html::Input>::new();
    let start_nick = me.clone();

    let on_banner_photo = move |_ev: web_sys::Event| {
        let files = chat_common::files_from_input(banner_photo_input);
        if let Some(file) = files.into_iter().next() {
            install_profile_banner(
                ctx,
                file,
                false,
                banner_url,
                banner_type,
                banner_busy,
                banner_error,
            );
        }
    };
    let on_banner_video = move |_ev: web_sys::Event| {
        let files = chat_common::files_from_input(banner_video_input);
        if let Some(file) = files.into_iter().next() {
            install_profile_banner(
                ctx,
                file,
                true,
                banner_url,
                banner_type,
                banner_busy,
                banner_error,
            );
        }
    };

    let save = move || {
        if busy.get_untracked() || banner_busy.get_untracked() {
            return;
        }
        let name_value = name.get().trim().to_string();
        if name_value.is_empty() {
            error.set("Имя не может быть пустым.".into());
            return;
        }
        if name_value.chars().count() > 40 {
            error.set("Имя: до 40 символов.".into());
            return;
        }
        let nick_value = nick
            .get()
            .trim()
            .trim_start_matches('@')
            .to_lowercase();
        let old = start_nick.clone();
        let same_nick = nick_value.eq_ignore_ascii_case(&old);
        let nick_len = nick_value.chars().count();
        let nick_len_ok = if same_nick {
            (1..=32).contains(&nick_len)
        } else {
            (5..=32).contains(&nick_len)
        };
        let nick_ok = nick_len_ok
            && nick_value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !nick_ok {
            error.set("Ник: 5–32 символов, латиница, цифры и _.".into());
            return;
        }
        let bio_value = bio.get().trim().to_string();
        let hue_v = hue_value.get();
        let session = storage::load_profile().map(|(session, _)| session);
        error.set(String::new());
        busy.set(true);

        let Some(session) = session else {
            busy.set(false);
            error.set("Чтобы менять профиль, войдите заново по коду из бота.".into());
            return;
        };

        spawn_local(async move {
            let mut body = json!({
                "session": session,
                "name": name_value.clone(),
            });
            if !same_nick {
                body["nick"] = json!(nick_value.clone());
            }
            match api_call("profile", body).await {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                    let final_nick = value
                        .pointer("/account/nick")
                        .and_then(Value::as_str)
                        .unwrap_or(&nick_value)
                        .to_string();
                    apply_profile(ctx, &old, &final_nick, &name_value, &bio_value, hue_v);
                    busy.set(false);
                    ctx.modal.set(None);
                    show_toast(ctx, "Профиль обновлён");
                }
                Ok(value) => {
                    error.set(profile_error_text(&value));
                    busy.set(false);
                }
                Err(message) => {
                    error.set(message);
                    busy.set(false);
                }
            }
        });
    };

    view! {
        <div class="mp">
            <ModalHead title="Редактировать"/>
            <label class="lb">"Имя"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="40"
                placeholder="Как вас зовут"
                prop:value=move || name.get()
                on:input=move |ev| name.set(event_target_value(&ev))
            />
            <label class="lb">"Ник (5–32 символов)"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="32"
                autocomplete="off"
                spellcheck="false"
                placeholder="ник"
                prop:value=move || nick.get()
                on:input=move |ev| nick.set(event_target_value(&ev))
            />
            {if !user.nicks.is_empty() {
                view! {
                    <div class="sub" style="margin:-2px 0 10px">
                        "Также доступны: "
                        {user
                            .nicks
                            .iter()
                            .map(|alias| format!("@{alias}"))
                            .collect::<Vec<_>>()
                            .join(" · ")}
                        " — выдаются в админке"
                    </div>
                }
                .into_any()
            } else {
                ().into_any()
            }}
            <label class="lb">"О себе"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="80"
                prop:value=move || bio.get()
                on:input=move |ev| bio.set(event_target_value(&ev))
            />
            <label class="lb">"Баннер профиля"</label>
            <div class="bn-prev">
                {move || {
                    let url = banner_url.get();
                    if url.is_empty() {
                        view! { <span>"Стандартная обложка"</span> }.into_any()
                    } else {
                        let kind = banner_type.get();
                        let label = if kind == "video" { "Видео" } else { "Фото" };
                        view! {
                            <>
                                <BannerMedia banner=url.clone() banner_type=kind/>
                                <span class="bn-tag">{label}</span>
                            </>
                        }
                        .into_any()
                    }
                }}
            </div>
            <div class="bn-actions">
                <button
                    class="chip"
                    type="button"
                    disabled=move || banner_busy.get() || busy.get()
                    on:click=move |_| {
                        if let Some(input) = banner_photo_input.get() {
                            input.click();
                        }
                    }
                >
                    {move || if banner_busy.get() { "Загрузка…" } else { "Фото" }}
                </button>
                <button
                    class="chip"
                    type="button"
                    disabled=move || banner_busy.get() || busy.get()
                    on:click=move |_| {
                        if let Some(input) = banner_video_input.get() {
                            input.click();
                        }
                    }
                >
                    {move || if banner_busy.get() { "Загрузка…" } else { "Видео" }}
                </button>
                {move || {
                    if banner_url.get().is_empty() {
                        ().into_any()
                    } else {
                        view! {
                            <button
                                class="chip"
                                type="button"
                                disabled=move || banner_busy.get() || busy.get()
                                on:click=move |_| {
                                    remove_profile_banner(
                                        ctx,
                                        banner_url,
                                        banner_type,
                                        banner_busy,
                                        banner_error,
                                    )
                                }
                            >
                                "Убрать"
                            </button>
                        }
                        .into_any()
                    }
                }}
            </div>
            <p class="mut2 bn-hint">
                "Фото до 2 МБ или короткое видео до 4 МБ. Баннер видят все в вашем профиле."
            </p>
            <Show when=move || !banner_error.get().is_empty()>
                <p class="hint err">{move || banner_error.get()}</p>
            </Show>
            <input
                class="hidden"
                type="file"
                accept="image/*"
                node_ref=banner_photo_input
                on:change=on_banner_photo
            />
            <input
                class="hidden"
                type="file"
                accept="video/*"
                node_ref=banner_video_input
                on:change=on_banner_video
            />
            <label class="lb">"Цвет аватара"</label>
            <div class="sw">
                {[0u16, 35, 75, 140, 190, 230, 275, 320]
                    .into_iter()
                    .map(|value| {
                        view! {
                            <button
                                class:on=move || hue_value.get() == value
                                style=format!("background:hsl({value} 70% 58%)")
                                aria-label="Цвет"
                                on:click=move |_| hue_value.set(value)
                            ></button>
                        }
                    })
                    .collect_view()}
            </div>
            <Show when=move || !error.get().is_empty()>
                <p class="hint err">{move || error.get()}</p>
            </Show>
            <button
                class="btn wide"
                disabled=move || busy.get() || banner_busy.get()
                on:click=move |_| save()
            >
                {move || if busy.get() { "Сохраняем…" } else { "Сохранить" }}
            </button>
        </div>
    }
}

#[component]
fn ChangeCodeModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let me = ctx.me.get_untracked().unwrap_or_default();
    let old = RwSignal::new(String::new());
    let new = RwSignal::new(String::new());
    let me_for_save = me.clone();

    let save = move || {
        let old_value = old.get();
        let new_value = new.get();
        let valid = ctx.state.with(|s| {
            s.users
                .get(&me_for_save)
                .is_some_and(|user| user.h == code_hash(&me_for_save, &old_value))
        });
        if !valid {
            show_toast(ctx, "Неверный текущий код");
            return;
        }
        if new_value.chars().count() < 4 {
            show_toast(ctx, "Минимум 4 символа");
            return;
        }
        ctx.state.update(|s| {
            if let Some(user) = s.users.get_mut(&me_for_save) {
                user.h = code_hash(&me_for_save, &new_value);
            }
        });
        ctx.modal.set(None);
        show_toast(ctx, "Код доступа изменён");
    };

    view! {
        <div class="mp">
            <ModalHead title="Сменить код доступа"/>
            <p class="mut2">"Код нужен для входа в аккаунт на этом устройстве."</p>
            <label class="lb">"Текущий код"</label>
            <input
                class="fld"
                style="width:100%"
                type="password"
                autocomplete="off"
                prop:value=move || old.get()
                on:input=move |ev| old.set(event_target_value(&ev))
            />
            <label class="lb">"Новый код"</label>
            <input
                class="fld"
                style="width:100%"
                type="password"
                autocomplete="off"
                prop:value=move || new.get()
                on:input=move |ev| new.set(event_target_value(&ev))
            />
            <button class="btn wide" on:click=move |_| save()>"Сохранить"</button>
        </div>
    }
}

#[component]
fn ChatMenuModal(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let me = ctx.me.get_untracked().unwrap_or_default();
    let chat = name.clone();
    let chat_for_mute = name.clone();
    let chat_for_profile = name.clone();
    let is_group = ctx.state.with(|s| s.is_group(&name));
    let is_channel = ctx
        .state
        .with(|s| s.groups.get(&name).is_some_and(|g| g.k == "c"));
    let can_leave = ctx.state.with(|s| {
        s.groups.get(&name).is_some_and(|g| {
            !g.is_builtin() && g.own != me && g.m.iter().any(|m| m == &me)
        })
    });
    let me_for_mute = me.clone();
    let me_for_clear = me.clone();
    let me_for_leave = me.clone();
    let chat_for_leave = name.clone();

    view! {
        <div class="mp">
            <ModalHead title="Чат"/>
            <button
                class="rw"
                on:click=move |_| {
                    ctx.modal.set(Some(Modal::Profile(chat_for_profile.clone())));
                }
            >
                <i class="ri" style="--c:#0a84ff">{icon("user", 18, false)}</i>
                <span>
                    {if is_group {
                        if is_channel { "О канале" } else { "О группе" }
                    } else {
                        "Профиль"
                    }}
                </span>
            </button>
            <button
                class="rw"
                on:click=move |_| {
                    ctx.modal.set(None);
                    show_toast(ctx, "Поиск по чату появится позже");
                }
            >
                <i class="ri" style="--c:#30d158">{icon("search", 18, false)}</i>
                <span>"Поиск по чату"</span>
            </button>
            <button
                class="rw"
                on:click=move |_| {
                    let muted = ctx.state.with(|s| {
                        s.users
                            .get(&me_for_mute)
                            .is_some_and(|u| u.mute.contains(&chat_for_mute))
                    });
                    ctx.state.update(|s| {
                        if let Some(user) = s.users.get_mut(&me_for_mute) {
                            toggle_list(&mut user.mute, &chat_for_mute);
                            user.seen = now_ms();
                        }
                    });
                    show_toast(
                        ctx,
                        if muted {
                            "Уведомления включены"
                        } else {
                            "Уведомления выключены"
                        },
                    );
                }
            >
                <i class="ri" style="--c:#ff9f0a">{icon("bell", 18, false)}</i>
                <span>"Без звука / включить"</span>
            </button>
            {if is_group {
                if can_leave {
                    view! {
                        <button
                            class="rw dg"
                            on:click=move |_| {
                                leave_group(ctx, &chat_for_leave, &me_for_leave);
                                ctx.open_chat.set(None);
                                ctx.modal.set(None);
                                show_toast(ctx, "Вы покинули чат");
                            }
                        >
                            <i class="ri" style="--c:#ff453a">{icon("x", 18, false)}</i>
                            <span>"Покинуть"</span>
                        </button>
                    }
                    .into_any()
                } else {
                    ().into_any()
                }
            } else {
                view! {
                    <button
                        class="rw dg"
                        on:click=move |_| {
                            let key = ctx.state.with(|s| s.chat_key(&me_for_clear, &chat));
                            let ids = ctx
                                .state
                                .with(|s| {
                                    s.msgs
                                        .get(&key)
                                        .map(|list| collect_media_ids(list.iter()))
                                        .unwrap_or_default()
                                });
                            ctx.state.update(|s| {
                                s.msgs.remove(&key);
                            });
                            delete_media_ids(ids);
                            show_toast(ctx, "История очищена");
                        }
                    >
                        <i class="ri" style="--c:#ff453a">{icon("trash", 18, false)}</i>
                        <span>"Очистить историю"</span>
                    </button>
                }
                .into_any()
            }}
        </div>
    }
}

/* --------------------- группы, каналы и теги ---------------------- */

fn normalize_chat_tag(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('#')
        .chars()
        .filter(|ch| !ch.is_control())
        .take(20)
        .collect::<String>()
        .trim()
        .to_string()
}

fn leave_group(ctx: Ctx, gid: &str, me: &str) {
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if group.is_builtin() || group.own == me {
                return;
            }
            let before = group.m.len();
            group.m.retain(|member| member != me);
            group.adm.remove(me);
            group.tags.remove(me);
            group.left = true;
            changed = group.m.len() != before;
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
    }
}

fn save_group_tag(
    ctx: Ctx,
    gid: &str,
    nick: &str,
    raw: &str,
    edit_tag: RwSignal<Option<String>>,
) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let tag = normalize_chat_tag(raw);
    let allowed = ctx.state.with_untracked(|s| {
        s.groups.get(gid).is_some_and(|group| {
            let target = group.m.iter().any(|member| member == nick);
            target && (nick == me || group.own == me)
        })
    });
    if !allowed {
        show_toast(ctx, "Недостаточно прав для изменения тега");
        return;
    }
    let stored = tag.clone();
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if stored.is_empty() {
                group.tags.remove(nick);
            } else {
                group.tags.insert(nick.to_string(), stored.clone());
            }
        }
    });
    crate::firebase::push_group_tags(
        ctx.state,
        ctx.me,
        gid.to_string(),
        nick.to_string(),
        stored,
    );
    edit_tag.set(None);
    show_toast(ctx, if tag.is_empty() { "Тег снят" } else { "Тег сохранён" });
}

fn set_group_admin(ctx: Ctx, gid: &str, nick: &str, make_admin: bool) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if group.own != me || nick == group.own || !group.m.iter().any(|m| m == nick) {
                return;
            }
            if make_admin {
                group.adm.insert(nick.to_string(), AdminRights::default());
            } else {
                group.adm.remove(nick);
            }
            changed = true;
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
        show_toast(
            ctx,
            if make_admin {
                "Назначен администратором"
            } else {
                "Снят с должности администратора"
            },
        );
    } else {
        show_toast(ctx, "Недостаточно прав");
    }
}

fn toggle_group_right(ctx: Ctx, gid: &str, nick: &str, kind: &'static str) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if group.own != me || nick == group.own {
                return;
            }
            if let Some(rights) = group.adm.get_mut(nick) {
                match kind {
                    "edit" => rights.edit = !rights.edit,
                    "delete" => rights.delete = !rights.delete,
                    "invite" => rights.invite = !rights.invite,
                    "pin" => rights.pin = !rights.pin,
                    "post" => rights.post = !rights.post,
                    _ => {}
                }
                changed = true;
            }
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
    }
}

fn add_group_member(ctx: Ctx, gid: &str, nick: &str) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            let allowed = group.can_invite(&me) && (!group.is_builtin() || group.own == me);
            if !allowed || group.m.iter().any(|m| m == nick) {
                return;
            }
            group.m.push(nick.to_string());
            changed = true;
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
        show_toast(ctx, "Участник добавлен");
    } else {
        show_toast(ctx, "Недостаточно прав");
    }
}

fn remove_group_member(ctx: Ctx, gid: &str, nick: &str) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            let allowed = group.own == me || (group.can_invite(&me) && !group.is_builtin());
            if !allowed
                || group.is_builtin()
                || nick == group.own
                || nick == me
                || !group.m.iter().any(|m| m == nick)
            {
                return;
            }
            group.m.retain(|m| m != nick);
            group.adm.remove(nick);
            group.tags.remove(nick);
            changed = true;
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
        show_toast(ctx, "Участник исключён");
    } else {
        show_toast(ctx, "Недостаточно прав");
    }
}

fn save_group_desc(ctx: Ctx, gid: &str, raw: &str, edit_desc: RwSignal<bool>) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let desc: String = raw.trim().chars().take(200).collect();
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if !group.can_edit_info(&me) {
                return;
            }
            group.d = desc;
            changed = true;
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
        edit_desc.set(false);
        show_toast(ctx, "Описание обновлено");
    } else {
        show_toast(ctx, "Недостаточно прав");
    }
}

fn save_group_name(ctx: Ctx, gid: &str, raw: &str, edit_name: RwSignal<bool>) {
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let title: String = raw.trim().chars().take(60).collect();
    if title.is_empty() {
        show_toast(ctx, "Введите название");
        return;
    }
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if !group.can_edit_info(&me) {
                return;
            }
            group.dn = title;
            changed = true;
        }
    });
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
        edit_name.set(false);
        show_toast(ctx, "Название обновлено");
    } else {
        show_toast(ctx, "Недостаточно прав");
    }
}

fn set_group_avatar(
    ctx: Ctx,
    gid: &str,
    data_url: String,
    av_busy: RwSignal<bool>,
    av_error: RwSignal<String>,
) {
    let Some(me) = ctx.me.get_untracked() else {
        av_busy.set(false);
        return;
    };
    let mut changed = false;
    ctx.state.update(|s| {
        if let Some(group) = s.groups.get_mut(gid) {
            if !group.can_edit_info(&me) {
                return;
            }
            group.av = data_url;
            changed = true;
        }
    });
    av_busy.set(false);
    if changed {
        crate::firebase::push_group_meta(ctx.state, ctx.me, gid.to_string());
        av_error.set(String::new());
        show_toast(ctx, "Аватар обновлён");
    } else {
        av_error.set("Недостаточно прав".into());
        show_toast(ctx, "Недостаточно прав");
    }
}

fn group_tag_editor(
    ctx: Ctx,
    gid: &str,
    nick: &str,
    edit_tag: RwSignal<Option<String>>,
    tag_draft: RwSignal<String>,
) -> AnyView {
    let gid_save = gid.to_string();
    let nick_save = nick.to_string();
    let gid_clear = gid.to_string();
    let nick_clear = nick.to_string();
    view! {
        <div class="gp-edit">
            <input
                class="fld gp-input"
                maxlength="20"
                placeholder="Тег в чате (до 20 символов)"
                autocomplete="off"
                prop:value=move || tag_draft.get()
                on:input=move |ev| tag_draft.set(event_target_value(&ev))
            />
            <div class="gp-edit-btns">
                <button
                    class="chip on"
                    type="button"
                    on:click=move |_| {
                        save_group_tag(
                            ctx,
                            &gid_save,
                            &nick_save,
                            &tag_draft.get_untracked(),
                            edit_tag,
                        );
                    }
                >
                    "Сохранить"
                </button>
                <button
                    class="chip"
                    type="button"
                    on:click=move |_| {
                        save_group_tag(ctx, &gid_clear, &nick_clear, "", edit_tag);
                    }
                >
                    "Снять"
                </button>
                <button
                    class="chip"
                    type="button"
                    on:click=move |_| edit_tag.set(None)
                >
                    "Отмена"
                </button>
            </div>
        </div>
    }
    .into_any()
}

#[component]
fn GroupProfileModal(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let gid = name.clone();
    let edit_tag = RwSignal::new(None::<String>);
    let tag_draft = RwSignal::new(String::new());
    let edit_desc = RwSignal::new(false);
    let desc_draft = RwSignal::new(String::new());
    let edit_name = RwSignal::new(false);
    let name_draft = RwSignal::new(String::new());
    let av_busy = RwSignal::new(false);
    let av_error = RwSignal::new(String::new());
    let avatar_input = NodeRef::<leptos::html::Input>::new();
    let add_open = RwSignal::new(false);
    let title_initial = ctx.state.with(|s| {
        s.groups
            .get(&name)
            .map(|group| if group.is_channel() { "Канал" } else { "Группа" })
            .unwrap_or("Чат")
    });

    view! {
        <div class="mp gp">
            <div class="mh">
                <h2>{title_initial}</h2>
                <button class="ib" aria-label="Закрыть" on:click=move |_| ctx.modal.set(None)>
                    {icon("x", 18, false)}
                </button>
            </div>
            {move || {
                let Some(group) = ctx.state.with(|s| s.groups.get(&gid).cloned()) else {
                    return view! { <p class="mut2">"Чат не найден"</p> }.into_any();
                };
                let me_now = ctx.me.get_untracked().unwrap_or_default();
                let channel = group.is_channel();
                let builtin = group.is_builtin();
                let owner = group.own.clone();
                let is_owner = me_now == owner;
                let can_edit_info = group.can_edit_info(&me_now);
                let can_invite = group.can_invite(&me_now) && (!builtin || is_owner);
                let is_member = group.m.iter().any(|m| m == &me_now);
                let member_count = group.m.len();
                let role_line = format!(
                    "{} · {}",
                    if channel { "канал" } else { "группа" },
                    plural(
                        member_count,
                        if channel { "подписчик" } else { "участник" },
                        if channel { "подписчика" } else { "участника" },
                        if channel { "подписчиков" } else { "участников" },
                    )
                );
                let owner_name = ctx.state.with(|s| s.display(&owner));
                let desc_text = if group.d.trim().is_empty() {
                    "Описание пока не добавлено.".to_string()
                } else {
                    group.d.clone()
                };
                let own_tag = group.tag_for(&me_now).unwrap_or("").to_string();

                let mut members: Vec<(String, String)> = group
                    .m
                    .iter()
                    .map(|nick| (nick.clone(), ctx.state.with(|s| s.display(nick))))
                    .collect();
                members.sort_by(|a, b| {
                    let rank_a = if a.0 == owner {
                        0
                    } else if group.adm.contains_key(&a.0) {
                        1
                    } else {
                        2
                    };
                    let rank_b = if b.0 == owner {
                        0
                    } else if group.adm.contains_key(&b.0) {
                        1
                    } else {
                        2
                    };
                    (rank_a, a.1.to_lowercase()).cmp(&(rank_b, b.1.to_lowercase()))
                });
                let candidates: Vec<String> = if can_invite {
                    let mut names: Vec<String> = ctx
                        .state
                        .with(|s| {
                            s.users
                                .values()
                                .filter(|user| {
                                    !user.bot
                                        && !user.del
                                        && !group.m.iter().any(|m| m == &user.n)
                                })
                                .map(|user| user.n.clone())
                                .collect()
                        });
                    names.sort();
                    names
                } else {
                    Vec::new()
                };

                let members_view = members
                    .iter()
                    .map(|(nick, display)| {
                        let nick = nick.clone();
                        let display = display.clone();
                        let tagged = group.tag_for(&nick).map(str::to_string);
                        let is_member_owner = nick == owner;
                        let is_admin = group.adm.contains_key(&nick);
                        let can_edit_tag = me_now == owner || nick == me_now;
                        let can_remove = is_owner
                            && !builtin
                            && !is_member_owner
                            && nick != me_now;
                        let can_remove_admin = !is_owner
                            && !builtin
                            && group.can_invite(&me_now)
                            && !is_member_owner
                            && nick != me_now;
                        let nick_edit = nick.clone();
                        let current_tag = tagged.clone().unwrap_or_default();
                        let nick_admin = nick.clone();
                        let nick_remove = nick.clone();
                        let gid_admin_down = gid.clone();
                        let gid_admin_up = gid.clone();
                        let gid_remove = gid.clone();
                        let editing = nick != me_now
                            && edit_tag.get().as_deref() == Some(nick.as_str());
                        let show_editor = if editing {
                            group_tag_editor(ctx, &gid, &nick, edit_tag, tag_draft)
                        } else {
                            ().into_any()
                        };
                        view! {
                            <div class="gp-item">
                                <div class="gp-row">
                                    <Ava name=nick.clone() size=36/>
                                    <div class="gp-info">
                                        <b>
                                            {display}
                                            {if let Some(tag) = tagged.clone() {
                                                view! { <span class="gtag">{tag}</span> }.into_any()
                                            } else {
                                                ().into_any()
                                            }}
                                            {if is_member_owner {
                                                view! { <span class="gp-badge own">"владелец"</span> }.into_any()
                                            } else if is_admin {
                                                view! { <span class="gp-badge">"админ"</span> }.into_any()
                                            } else {
                                                ().into_any()
                                            }}
                                        </b>
                                        <small>"@"{nick.clone()}</small>
                                    </div>
                                    <div class="gp-actions">
                                        {if can_edit_tag {
                                            view! {
                                                <button
                                                    class="gp-btn"
                                                    type="button"
                                                    title="Изменить тег"
                                                    on:click=move |_| {
                                                        tag_draft.set(current_tag.clone());
                                                        edit_tag.set(Some(nick_edit.clone()));
                                                    }
                                                >
                                                    "Тег"
                                                </button>
                                            }
                                            .into_any()
                                        } else {
                                            ().into_any()
                                        }}
                                        {if is_owner && !is_member_owner {
                                            if is_admin {
                                                view! {
                                                    <button
                                                        class="gp-btn"
                                                        type="button"
                                                        on:click=move |_| {
                                                            set_group_admin(ctx, &gid_admin_down, &nick_admin, false)
                                                        }
                                                    >
                                                        "Снять"
                                                    </button>
                                                }
                                                .into_any()
                                            } else {
                                                view! {
                                                    <button
                                                        class="gp-btn"
                                                        type="button"
                                                        on:click=move |_| {
                                                            set_group_admin(ctx, &gid_admin_up, &nick_admin, true)
                                                        }
                                                    >
                                                        "Админ"
                                                    </button>
                                                }
                                                .into_any()
                                            }
                                        } else {
                                            ().into_any()
                                        }}
                                        {if can_remove || can_remove_admin {
                                            view! {
                                                <button
                                                    class="gp-btn dg"
                                                    type="button"
                                                    on:click=move |_| {
                                                        remove_group_member(ctx, &gid_remove, &nick_remove)
                                                    }
                                                >
                                                    "Исключить"
                                                </button>
                                            }
                                            .into_any()
                                        } else {
                                            ().into_any()
                                        }}
                                    </div>
                                </div>
                                {show_editor}
                            </div>
                        }
                    })
                    .collect_view();

                let admin_rows: Vec<(String, String, bool)> = members
                    .iter()
                    .filter(|(nick, _)| nick == &owner || group.adm.contains_key(nick))
                    .map(|(nick, display)| {
                        (nick.clone(), display.clone(), nick == &owner)
                    })
                    .collect();
                let admins_view = admin_rows
                    .iter()
                    .map(|(nick, display, is_member_owner)| {
                        let nick = nick.clone();
                        let display = display.clone();
                        let is_member_owner = *is_member_owner;
                        let rights = group.rights_for(&nick);
                        let tag = group.tag_for(&nick).map(str::to_string);
                        let mut chips: Vec<AnyView> = Vec::new();
                        if is_member_owner {
                            chips.push(
                                view! { <span class="gp-right on">"все права"</span> }.into_any(),
                            );
                        } else {
                            let mut specs: Vec<(&'static str, &'static str, bool)> = vec![
                                ("edit", "Профиль", rights.edit),
                                ("delete", "Удаление", rights.delete),
                                ("invite", "Приглашения", rights.invite),
                                ("pin", "Закрепление", rights.pin),
                            ];
                            if channel {
                                specs.push(("post", "Публикация", rights.post));
                            }
                            for (kind, label, enabled) in specs {
                                let nick_right = nick.clone();
                                let gid_right = gid.clone();
                                let class = if enabled { "gp-right on" } else { "gp-right" };
                                chips.push(
                                    view! {
                                        <button
                                            class=class
                                            type="button"
                                            disabled=!is_owner
                                            on:click=move |_| {
                                                toggle_group_right(ctx, &gid_right, &nick_right, kind)
                                            }
                                        >
                                            {label}
                                        </button>
                                    }
                                    .into_any(),
                                );
                            }
                        }
                        let nick_demote = nick.clone();
                        let gid_demote = gid.clone();
                        view! {
                            <div class="gp-row">
                                <Ava name=nick.clone() size=36/>
                                <div class="gp-info">
                                    <b>
                                        {display}
                                        {if let Some(tag) = tag {
                                            view! { <span class="gtag">{tag}</span> }.into_any()
                                        } else {
                                            ().into_any()
                                        }}
                                        <span class="gp-badge own">
                                            {if is_member_owner { "владелец" } else { "админ" }}
                                        </span>
                                    </b>
                                    <div class="gp-rights">{chips.collect_view()}</div>
                                </div>
                                {if is_owner && !is_member_owner {
                                    view! {
                                        <div class="gp-actions">
                                            <button
                                                class="gp-btn"
                                                type="button"
                                                on:click=move |_| {
                                                    set_group_admin(ctx, &gid_demote, &nick_demote, false)
                                                }
                                            >
                                                "Снять"
                                            </button>
                                        </div>
                                    }
                                    .into_any()
                                } else {
                                    ().into_any()
                                }}
                            </div>
                        }
                    })
                    .collect_view();

                let add_view = if can_invite && !candidates.is_empty() {
                    if add_open.get() {
                        view! {
                            <div class="gp-candidates">
                                {candidates
                                    .iter()
                                    .map(|candidate| {
                                        let value = candidate.clone();
                                        let display = ctx.state.with(|s| s.display(&value));
                                        let nick_add = value.clone();
                                        let gid_add = gid.clone();
                                        view! {
                                            <button
                                                class="chip"
                                                type="button"
                                                on:click=move |_| {
                                                    add_group_member(ctx, &gid_add, &nick_add);
                                                    add_open.set(false);
                                                }
                                            >
                                                "+ "{display}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                        .into_any()
                    } else {
                        view! {
                            <button
                                class="gp-link"
                                type="button"
                                on:click=move |_| add_open.set(true)
                            >
                                "Добавить участника"
                            </button>
                        }
                        .into_any()
                    }
                } else {
                    ().into_any()
                };

                let desc_editor = if edit_desc.get() {
                    let gid_save = gid.clone();
                    view! {
                        <div class="gp-edit">
                            <textarea
                                class="fld gp-input"
                                rows="2"
                                maxlength="200"
                                placeholder="Описание группы или канала"
                                prop:value=move || desc_draft.get()
                                on:input=move |ev| desc_draft.set(event_target_value(&ev))
                            ></textarea>
                            <div class="gp-edit-btns">
                                <button
                                    class="chip on"
                                    type="button"
                                    on:click=move |_| {
                                        save_group_desc(
                                            ctx,
                                            &gid_save,
                                            &desc_draft.get_untracked(),
                                            edit_desc,
                                        );
                                    }
                                >
                                    "Сохранить"
                                </button>
                                <button
                                    class="chip"
                                    type="button"
                                    on:click=move |_| edit_desc.set(false)
                                >
                                    "Отмена"
                                </button>
                            </div>
                        </div>
                    }
                    .into_any()
                } else {
                    ().into_any()
                };

                let name_editor = if edit_name.get() {
                    let gid_save = gid.clone();
                    view! {
                        <div class="gp-edit">
                            <input
                                class="fld gp-input"
                                maxlength="60"
                                placeholder="Название чата или канала"
                                autocomplete="off"
                                prop:value=move || name_draft.get()
                                on:input=move |ev| name_draft.set(event_target_value(&ev))
                            />
                            <div class="gp-edit-btns">
                                <button
                                    class="chip on"
                                    type="button"
                                    on:click=move |_| {
                                        save_group_name(
                                            ctx,
                                            &gid_save,
                                            &name_draft.get_untracked(),
                                            edit_name,
                                        );
                                    }
                                >
                                    "Сохранить"
                                </button>
                                <button
                                    class="chip"
                                    type="button"
                                    on:click=move |_| edit_name.set(false)
                                >
                                    "Отмена"
                                </button>
                            </div>
                        </div>
                    }
                    .into_any()
                } else {
                    ().into_any()
                };

                let gid_avatar = gid.clone();
                let on_avatar_change = move |_ev: web_sys::Event| {
                    if av_busy.get_untracked() {
                        return;
                    }
                    let files = chat_common::files_from_input(avatar_input);
                    let Some(file) = files.into_iter().next() else {
                        return;
                    };
                    av_busy.set(true);
                    av_error.set(String::new());
                    let gid_saved = gid_avatar.clone();
                    spawn_local(async move {
                        match crate::media::prepare_avatar(&file).await {
                            Ok(data_url) => {
                                set_group_avatar(ctx, &gid_saved, data_url, av_busy, av_error)
                            }
                            Err(message) => {
                                av_busy.set(false);
                                av_error.set(message.clone());
                                show_toast(ctx, message);
                            }
                        }
                    });
                };

                let info_controls = if can_edit_info {
                    let dn_initial = group.dn.clone();
                    let has_av = !group.av.trim().is_empty();
                    let gid_remove_av = gid.clone();
                    view! {
                        <div class="gp-editrow">
                            {if !edit_name.get() {
                                view! {
                                    <button
                                        class="gp-link"
                                        type="button"
                                        on:click=move |_| {
                                            name_draft.set(dn_initial.clone());
                                            edit_name.set(true);
                                        }
                                    >
                                        "Изменить название"
                                    </button>
                                }
                                .into_any()
                            } else {
                                ().into_any()
                            }}
                            <button
                                class="gp-link"
                                type="button"
                                disabled=move || av_busy.get()
                                on:click=move |_| {
                                    if let Some(input) = avatar_input.get() {
                                        input.click();
                                    }
                                }
                            >
                                {move || {
                                    if av_busy.get() {
                                        "Загрузка…".to_string()
                                    } else {
                                        "Сменить аватар".to_string()
                                    }
                                }}
                            </button>
                            {if has_av {
                                view! {
                                    <button
                                        class="gp-link danger"
                                        type="button"
                                        disabled=move || av_busy.get()
                                        on:click=move |_| {
                                            av_busy.set(true);
                                            set_group_avatar(
                                                ctx,
                                                &gid_remove_av,
                                                String::new(),
                                                av_busy,
                                                av_error,
                                            );
                                        }
                                    >
                                        "Удалить аватар"
                                    </button>
                                }
                                .into_any()
                            } else {
                                ().into_any()
                            }}
                        </div>
                        <input
                            class="hidden"
                            type="file"
                            accept="image/*"
                            node_ref=avatar_input
                            on:change=on_avatar_change
                        />
                    }
                    .into_any()
                } else {
                    ().into_any()
                };

                let own_tag_view = if edit_tag.get().as_deref() == Some(me_now.as_str()) {
                    group_tag_editor(ctx, &gid, &me_now, edit_tag, tag_draft)
                } else {
                    let own_tag_click = own_tag.clone();
                    let me_click = me_now.clone();
                    view! {
                        <div class="gp-tagrow">
                            {if own_tag.is_empty() {
                                view! { <span class="mut2">"Без тега"</span> }.into_any()
                            } else {
                                view! { <span class="gtag">{own_tag.clone()}</span> }.into_any()
                            }}
                            {if is_member {
                                view! {
                                    <button
                                        class="chip"
                                        type="button"
                                        on:click=move |_| {
                                            tag_draft.set(own_tag_click.clone());
                                            edit_tag.set(Some(me_click.clone()));
                                        }
                                    >
                                        "Изменить"
                                    </button>
                                }
                                .into_any()
                            } else {
                                ().into_any()
                            }}
                        </div>
                    }
                    .into_any()
                };

                let leave_view = if !builtin && is_member && me_now != owner {
                    let gid_leave = gid.clone();
                    let me_leave = me_now.clone();
                    view! {
                        <button
                            class="rw dg gp-leave"
                            type="button"
                            on:click=move |_| {
                                leave_group(ctx, &gid_leave, &me_leave);
                                ctx.open_chat.set(None);
                                ctx.modal.set(None);
                                show_toast(
                                    ctx,
                                    if channel {
                                        "Вы отписались от канала"
                                    } else {
                                        "Вы покинули группу"
                                    },
                                );
                            }
                        >
                            <i class="ri" style="--c:#ff453a">{icon("x", 18, false)}</i>
                            <span>
                                {if channel { "Покинуть канал" } else { "Покинуть группу" }}
                            </span>
                        </button>
                    }
                    .into_any()
                } else {
                    ().into_any()
                };

                view! {
                    <div class="gp-head">
                        <Ava name=gid.clone() size=64/>
                        <div class="gp-head-info">
                            <b class="gp-title">{group.dn.clone()}</b>
                            <small>
                                {role_line.clone()}
                                {if builtin { " · официальный" } else { "" }}
                            </small>
                            <small class="gp-owner">"Владелец: "{owner_name.clone()}</small>
                        </div>
                    </div>
                    {info_controls}
                    {name_editor}
                    {move || {
                        let message = av_error.get();
                        if message.is_empty() {
                            ().into_any()
                        } else {
                            view! { <div class="gft-error">{message}</div> }.into_any()
                        }
                    }}
                    <p class="gp-desc">{desc_text}</p>
                    {if can_edit_info && !edit_desc.get() {
                        view! {
                            <button
                                class="gp-link"
                                type="button"
                                on:click=move |_| {
                                    desc_draft.set(group.d.clone());
                                    edit_desc.set(true);
                                }
                            >
                                "Изменить описание"
                            </button>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    {desc_editor}

                    <div class="gp-sec">
                        <h5>"Мой тег в чате"</h5>
                        {own_tag_view}
                        <small class="gp-hint">
                            "Тег виден рядом с вашим именем в сообщениях этого чата."
                        </small>
                    </div>

                    <div class="gp-sec">
                        <h5>
                            {if channel { "Администраторы канала" } else { "Администраторы" }}
                        </h5>
                        <div class="gp-list">{admins_view}</div>
                        {if is_owner {
                            view! {
                                <small class="gp-hint">
                                    "Нажмите на право, чтобы включить или выключить его для администратора."
                                </small>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                    </div>

                    <div class="gp-sec">
                        <h5>
                            {if channel {
                                format!("Подписчики · {}", group.m.len())
                            } else {
                                format!("Участники · {}", group.m.len())
                            }}
                        </h5>
                        {add_view}
                        <div class="gp-list">{members_view}</div>
                    </div>
                    {leave_view}
                }
                .into_any()
            }}
        </div>
    }
}

#[component]
fn ProfileModal(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let cover_root = NodeRef::<leptos::html::Div>::new();
    attach_cover_scroll(cover_root);
    let name = ctx
        .state
        .with_untracked(|s| s.resolve_nick(&name));
    let me = ctx.me.get_untracked().unwrap_or_default();
    let own = name == me;
    let user = ctx
        .state
        .with(|s| s.users.get(&name).cloned())
        .unwrap_or_default();
    let avatar_mark = ctx.state.with(|s| avatar_verification_mark(s.users.get(&name), s));
    let handle = name.clone();
    let handle_copy = name.clone();
    let handles_line = std::iter::once(handle.clone())
        .chain(user.nicks.iter().cloned())
        .map(|alias| format!("@{alias}"))
        .collect::<Vec<_>>()
        .join(" · ");
    let follow_name = name.clone();
    let mute_name = name.clone();
    let block_name = name.clone();
    let write_name = name.clone();
    let me_follow = me.clone();
    let me_mute = me.clone();
    let me_block = me.clone();
    let id = if user.pid.is_empty() {
        profile_id(&name)
    } else {
        user.pid.clone()
    };
    let id_copy = id.clone();
    let number = user.num.clone();
    let number_copy = number.clone();
    let created = date_label(user.ts);
    let followers = ctx
        .state
        .with(|s| s.users.values().filter(|u| u.fol.contains(&name)).count());
    let posts = ctx.state.with(|s| s.posts_by(&name));
    let following = ctx
        .state
        .with(|s| s.users.get(&me).is_some_and(|u| u.fol.contains(&name)));
    let muted = ctx
        .state
        .with(|s| s.users.get(&me).is_some_and(|u| u.mute.contains(&name)));
    let blocked = ctx
        .state
        .with(|s| s.users.get(&me).is_some_and(|u| u.blk.contains(&name)));
    let online = is_online(&user);
    let deleted = user.del;
    let name_for_gifts = name.clone();
    let verifications: Vec<Verification> = ctx.state.with(|s| {
        user.vf
            .iter()
            .filter_map(|id| s.verifications.get(id).cloned())
            .filter(|verification| verification.live)
            .collect()
    });
    let gifts: Vec<GiftClaim> = ctx.state.with(|s| s.claims_for(&name_for_gifts));
    let gifts_count = gifts.len();
    let status_gift = ctx
        .state
        .with(|s| s.premium_gift_for(&me, &name));
    let (cover_style, cover_gift) =
        gift_cover_style(status_gift.as_ref(), user.hue, user.prem && !deleted);
    let banner = user.banner.trim().to_string();
    let banner_type = user.banner_type.trim().to_string();
    let show_banner = !deleted && !banner.is_empty();
    let cover_class = if deleted {
        "cov del"
    } else if show_banner {
        "cov custom"
    } else if cover_gift {
        "cov pm cov-gift"
    } else if user.prem {
        "cov pm"
    } else {
        "cov"
    };

    view! {
        <div node_ref=cover_root>
            <div class=cover_class style=cover_style>
                {if show_banner {
                    view! {
                        <BannerMedia banner=banner.clone() banner_type=banner_type.clone()/>
                    }
                    .into_any()
                } else {
                    view! {
                        <>
                            <i class="orb o1"></i>
                            <i class="orb o2"></i>
                            <i class="orb o3"></i>
                            <i class="stars"></i>
                        </>
                    }
                    .into_any()
                }}
                <i class="fade"></i>
                <button
                    class="ib"
                    aria-label=if own && !deleted { "Изменить" } else { "Закрыть" }
                    on:click=move |_| {
                        if own && !deleted {
                            ctx.modal.set(Some(Modal::EditProfile));
                        } else {
                            ctx.modal.set(None);
                        }
                    }
                >
                    {if own && !deleted {
                        icon("pencil", 18, false)
                    } else {
                        icon("x", 18, false)
                    }}
                </button>
            </div>
            <div class="pav">
                <div class="pavr">
                    <i class="ringg"></i>
                    <Ava name=name.clone() label=String::new() size=100/>
                    {avatar_mark}
                </div>
                {if online {
                    view! { <i class="dot"></i> }.into_any()
                } else {
                    ().into_any()
                }}
            </div>
            <div class="in">
                <h1 class="pname"><UserName name=name.clone() full=true/></h1>
                <div class="pills">
                    <span class=if deleted { "pill bn" } else if online { "pill on" } else { "pill" }>
                        {if deleted {
                            "аккаунт удалён"
                        } else if online {
                            "в сети"
                        } else if user.bot {
                            "бот"
                        } else {
                            "был(а) недавно"
                        }}
                    </span>
                    {if user.bot {
                        view! { <span class="pill bt">"🤖 Бот"</span> }.into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                <div class="pacts">
                    {if deleted {
                        view! {
                            <span class="mut2">
                                "Аккаунт удалён. Подарки и ID сохранены."
                            </span>
                        }
                        .into_any()
                    } else if own {
                        view! {
                            <>
                                <button
                                    class="pact"
                                    on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))
                                >
                                    {icon("pencil", 22, false)}<span>"Изменить"</span>
                                </button>
                                <button
                                    class="pact"
                                    on:click=move |_| {
                                        copy_text(&format!("@{handle_copy}"));
                                        show_toast(ctx, "Ник скопирован");
                                    }
                                >
                                    {icon("copy", 22, false)}<span>"Ник"</span>
                                </button>
                                <button
                                    class="pact"
                                    on:click=move |_| {
                                        ctx.modal.set(None);
                                        ctx.page.set(4);
                                    }
                                >
                                    {icon("gear", 22, false)}<span>"Настройки"</span>
                                </button>
                            </>
                        }
                        .into_any()
                    } else {
                        view! {
                            <>
                                <button
                                    class="pact"
                                    on:click=move |_| {
                                        ctx.modal.set(None);
                                        open_chat(ctx, &write_name);
                                    }
                                >
                                    {icon("chat", 22, false)}<span>"Написать"</span>
                                </button>
                                {if !user.bot {
                                    view! {
                                        <button
                                            class=if following { "pact on" } else { "pact" }
                                            on:click=move |_| {
                                                ctx.state.update(|s| {
                                                    if let Some(me_user) = s.users.get_mut(&me_follow) {
                                                        toggle_list(&mut me_user.fol, &follow_name);
                                                        me_user.seen = now_ms();
                                                    }
                                                });
                                            }
                                        >
                                            {icon("users", 22, false)}
                                            <span>
                                                {if following { "Отписаться" } else { "Подписаться" }}
                                            </span>
                                        </button>
                                    }
                                    .into_any()
                                } else {
                                    ().into_any()
                                }}
                                <button
                                    class=if muted { "pact on" } else { "pact" }
                                    on:click=move |_| {
                                        ctx.state.update(|s| {
                                            if let Some(me_user) = s.users.get_mut(&me_mute) {
                                                toggle_list(&mut me_user.mute, &mute_name);
                                                me_user.seen = now_ms();
                                            }
                                        });
                                    }
                                >
                                    {icon("bell", 22, false)}
                                    <span>{if muted { "Включить" } else { "Без звука" }}</span>
                                </button>
                                <button
                                    class=if blocked { "pact dg on" } else { "pact dg" }
                                    on:click=move |_| {
                                        ctx.state.update(|s| {
                                            if let Some(me_user) = s.users.get_mut(&me_block) {
                                                toggle_list(&mut me_user.blk, &block_name);
                                                me_user.seen = now_ms();
                                            }
                                        });
                                    }
                                >
                                    {icon("block", 22, false)}
                                    <span>{if blocked { "Разблок." } else { "Блок" }}</span>
                                </button>
                            </>
                        }
                        .into_any()
                    }}
                </div>
                <div class="card">
                    {if !deleted {
                        view! {
                            <div class="irow">
                                <div>
                                    <b>{handles_line.clone()}</b>
                                    <span class="mut2">"Имя пользователя"</span>
                                </div>
                                <button
                                    class="ib sm"
                                    aria-label="Копировать"
                                    on:click=move |_| {
                                        copy_text(&format!("@{handle}"));
                                        show_toast(ctx, "Ник скопирован");
                                    }
                                >
                                    {icon("copy", 15, false)}
                                </button>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    <div class="irow">
                        <div><b>{id.clone()}</b><span class="mut2">"Идентификатор (ID)"</span></div>
                        <button
                            class="ib sm"
                            aria-label="Копировать"
                            on:click=move |_| {
                                copy_text(&id_copy);
                                show_toast(ctx, "ID скопирован");
                            }
                        >
                            {icon("copy", 15, false)}
                        </button>
                    </div>
                    {if !deleted && !number.is_empty() {
                        view! {
                            <div class="irow">
                                <div><b>{number.clone()}</b><span class="mut2">"Номер"</span></div>
                                <button
                                    class="ib sm"
                                    aria-label="Копировать"
                                    on:click=move |_| {
                                        copy_text(&number_copy);
                                        show_toast(ctx, "Номер скопирован");
                                    }
                                >
                                    {icon("copy", 15, false)}
                                </button>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    {if !deleted && !user.bio.is_empty() {
                        view! {
                            <div class="irow">
                                <div><b>{user.bio.clone()}</b><span class="mut2">"О себе"</span></div>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                    {if user.bot {
                        if let Some(owner) = user.owner.clone() {
                            view! {
                                <div class="irow">
                                    <div><b>"@"{owner}</b><span class="mut2">"Владелец бота"</span></div>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }
                    } else {
                        ().into_any()
                    }}
                    {if !deleted {
                        view! {
                            <div class="irow">
                                <div><b>{icon("cal", 16, false)} " В Palagram с " {created}</b></div>
                            </div>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                {if !deleted {
                    view! {
                        <div class="st4">
                            <span class="stt"><b>{followers}</b>"подписчиков"</span>
                            <span class="stt"><b>{user.fol.len()}</b>"подписок"</span>
                            <span class="stt"><b>{posts}</b>"постов"</span>
                            <span class="stt"><b>{user.views}</b>"просмотров"</span>
                        </div>
                    }
                    .into_any()
                } else {
                    ().into_any()
                }}
                <div class=if deleted { "card hidden" } else { "card" }>
                    <div class="cap2">"Значки"</div>
                    <div class="bdgs">
                        {if user.rank > 0 {
                            view! {
                                <div class="bi">
                                    <i class="hx" style=format!("--c:{}", rank_color(user.rank))>
                                        {user.rank}
                                    </i>
                                    <span>{rank_name(user.rank)}</span>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                        {if user.ver {
                            view! {
                                <div class="bi">
                                    <i class="hx" style="--c:#4db8ff">"✓"</i><span>"Верифицирован"</span>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                        {if user.prem {
                            view! {
                                <div class="bi">
                                    <i class="hx pr">"★"</i><span>"Premium"</span>
                                </div>
                            }
                            .into_any()
                        } else {
                            ().into_any()
                        }}
                        {verifications
                            .iter()
                            .map(|verification| {
                                let color = if verification.color.trim().is_empty() {
                                    "#4db8ff".to_string()
                                } else {
                                    verification.color.trim().to_string()
                                };
                                let glyph = if verification.icon.trim().is_empty() {
                                    "✓".to_string()
                                } else {
                                    verification.icon.trim().to_string()
                                };
                                let title = if verification.name.trim().is_empty() {
                                    "Верификация".to_string()
                                } else {
                                    verification.name.trim().to_string()
                                };
                                let image = verification.image.trim().to_string();
                                let has_image = !image.is_empty();
                                view! {
                                    <div class="bi" data-tilt="1">
                                        <i class="hx" style=format!("--c:{color}")>
                                            {if has_image {
                                                view! { <img src=image alt=""/> }.into_any()
                                            } else {
                                                glyph.into_any()
                                            }}
                                        </i>
                                        <span>{title}</span>
                                    </div>
                                }
                            })
                            .collect_view()}
                        {if !deleted && user.rank == 0 && !user.ver && !user.prem && verifications.is_empty() {
                            view! { <span class="mut2">"Пока нет значков"</span> }.into_any()
                        } else {
                            ().into_any()
                        }}
                    </div>
                </div>
                <div class="card" style="margin-top:14px">
                    <div class="cap2">
                        "Подарки "
                        <span class="mut2">{gifts_count}</span>
                    </div>
                    {if gifts.is_empty() {
                        view! {
                            <div class="gft-empty">
                                "Подарков пока нет."
                            </div>
                        }
                        .into_any()
                    } else {
                        view! {
                            <div class="gft-row">
                                {gifts
                                    .iter()
                                    .map(|gift| {
                                        view! {
                                            <div class="gft-mini" title=gift.n.clone()>
                                                {gift_claim_art(&gift, "gft-art")}
                                                <span>{gift.n.clone()}</span>
                                            </div>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                        .into_any()
                    }}
                </div>
                <div style="height:18px"></div>
            </div>
        </div>
    }
}

#[component]
fn ConfirmClearChatsModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="mp">
            <ModalHead title="Удалить переписки"/>
            <p class="mut2">
                "Все личные переписки на этом устройстве будут удалены. Это действие нельзя отменить."
            </p>
            <div style="display:flex;gap:10px;margin-top:16px">
                <button
                    class="btn"
                    style="flex:1;background:rgba(255,255,255,.1);color:var(--tx);box-shadow:none"
                    on:click=move |_| ctx.modal.set(None)
                >
                    "Отмена"
                </button>
                <button
                    class="btn"
                    style="flex:1;background:#ff453a;color:#fff"
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            let ids = ctx.state.with(|s| {
                                collect_media_ids(
                                    s.msgs
                                        .iter()
                                        .filter(|(key, _)| {
                                            !key.starts_with('#')
                                                && key.split('|').any(|part| part == me)
                                        })
                                        .flat_map(|(_, list)| list.iter()),
                                )
                            });
                            ctx.state.update(|s| {
                                s.msgs.retain(|key, _| {
                                    key.starts_with('#') || !key.split('|').any(|part| part == me)
                                });
                                s.msgs.entry(dm_key(&me, &me)).or_default();
                            });
                            ctx.state.update(|s| ensure_user_chats(s, &me));
                            delete_media_ids(ids);
                        }
                        ctx.modal.set(None);
                        show_toast(ctx, "Переписки удалены");
                    }
                >
                    "Удалить"
                </button>
            </div>
        </div>
    }
}

#[component]
fn ConfirmDeleteAccountModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="mp">
            <ModalHead title="Удалить аккаунт"/>
            <p class="mut2">
                "Аккаунт, профиль, посты и переписки будут удалены с этого устройства. Это действие нельзя отменить."
            </p>
            <div style="display:flex;gap:10px;margin-top:16px">
                <button
                    class="btn"
                    style="flex:1;background:rgba(255,255,255,.1);color:var(--tx);box-shadow:none"
                    on:click=move |_| ctx.modal.set(None)
                >
                    "Отмена"
                </button>
                <button
                    class="btn"
                    style="flex:1;background:#ff453a;color:#fff"
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            let ids = ctx.state.with(|s| {
                                collect_media_ids(
                                    s.msgs
                                        .iter()
                                        .filter(|(key, _)| key.split('|').any(|part| part == me))
                                        .flat_map(|(_, list)| list.iter()),
                                )
                            });
                            ctx.state.update(|s| {
                                s.users.remove(&me);
                                s.feed.retain(|post| post.n != me);
                                s.msgs.retain(|key, _| {
                                    !key.split('|').any(|part| part == me)
                                });
                                s.groups.retain(|_, group| {
                                    group.own != me && !group.m.iter().any(|m| m == &me)
                                });
                            });
                            delete_media_ids(ids);
                            crate::firebase::clear_login();
                            storage::clear_profile();
                            storage::save_me(None);
                            ctx.me.set(None);
                            ctx.page.set(1);
                            ctx.open_chat.set(None);
                        }
                        ctx.modal.set(None);
                    }
                >
                    "Удалить аккаунт"
                </button>
            </div>
        </div>
    }
}

#[component]
fn ConfirmClearMediaModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="mp">
            <ModalHead title="Очистить медиакэш"/>
            <p class="mut2">
                "Локальный кэш фотографий, видео, кружков, голосовых и файлов будет очищен. Вложения в сообщениях останутся, но при отсутствии исходников могут не открыться."
            </p>
            <div style="display:flex;gap:10px;margin-top:16px">
                <button
                    class="btn"
                    style="flex:1;background:rgba(255,255,255,.1);color:var(--tx);box-shadow:none"
                    on:click=move |_| ctx.modal.set(None)
                >
                    "Отмена"
                </button>
                <button
                    class="btn"
                    style="flex:1;background:#ff453a;color:#fff"
                    on:click=move |_| {
                        spawn_local(async move {
                            crate::media::clear_all().await;
                            show_toast(ctx, "Медиакэш очищен");
                        });
                        ctx.modal.set(None);
                    }
                >
                    "Очистить"
                </button>
            </div>
        </div>
    }
}

#[component]
fn ConfirmDeleteChatModal(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let display = ctx.state.with(|s| s.display(&name));
    view! {
        <div class="mp">
            <ModalHead title="Удалить чат"/>
            <p class="mut2">
                "Удалить переписку с «"{display.clone()}"»? Сообщения останутся у собеседника."
            </p>
            <div style="display:flex;gap:10px;margin-top:16px">
                <button
                    class="btn"
                    style="flex:1;background:rgba(255,255,255,.1);color:var(--tx);box-shadow:none"
                    on:click=move |_| ctx.modal.set(None)
                >
                    "Отмена"
                </button>
                <button
                    class="btn"
                    style="flex:1;background:#ff453a;color:#fff"
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            let key = ctx.state.with(|s| s.chat_key(&me, &name));
                            let ids = ctx
                                .state
                                .with(|s| {
                                    s.msgs
                                        .get(&key)
                                        .map(|list| collect_media_ids(list.iter()))
                                        .unwrap_or_default()
                                });
                            ctx.state.update(|s| {
                                s.msgs.remove(&key);
                            });
                            delete_media_ids(ids);
                            if ctx.open_chat.get_untracked().as_deref() == Some(name.as_str()) {
                                ctx.open_chat.set(None);
                            }
                        }
                        ctx.modal.set(None);
                        show_toast(ctx, "Чат удалён");
                    }
                >
                    "Удалить"
                </button>
            </div>
        </div>
    }
}
