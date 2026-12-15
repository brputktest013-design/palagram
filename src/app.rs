use gloo_net::http::Request;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::HtmlDivElement;

use crate::icons::{avatar_style, icon};
use crate::model::*;
use crate::storage;

#[derive(Clone, Copy)]
struct Ctx {
    state: RwSignal<AppState>,
    me: RwSignal<Option<String>>,
    page: RwSignal<u8>,
    open_chat: RwSignal<Option<String>>,
    modal: RwSignal<Option<Modal>>,
    toast: RwSignal<Option<String>>,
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
    web_sys::window()
        .and_then(|window| window.location().host().ok())
        .map(|host| host == "appassets.androidplatform.net")
        .unwrap_or(false)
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
        "nick" => "Ник: 1–5 символов, латиница, цифры и _.".into(),
        "nick_busy" => "Этот ник уже занят.".into(),
        "name" => "Имя: от 1 до 40 символов.".into(),
        "auth" => "Сессия истекла. Выйдите и войдите заново.".into(),
        "blocked" => "Аккаунт заблокирован.".into(),
        "deleted" => "Аккаунт удалён.".into(),
        _ => "Не удалось сохранить профиль.".into(),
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
    let Some(me) = ctx.me.get_untracked() else {
        return;
    };
    let text = raw.trim_end().to_string();
    if text.trim().is_empty() {
        return;
    }
    let key = ctx.state.with_untracked(|s| s.chat_key(&me, chat));
    let own = me == chat;
    let id = nid();
    let message = Msg {
        id,
        f: me.clone(),
        x: text.clone(),
        t: now_time(),
        rd: own,
        ..Default::default()
    };
    mark_fresh(id);
    ctx.state.update(|s| {
        s.msgs.entry(key).or_default().push(message);
    });
    if chat == ROBOT {
        bot_reply(ctx, me, text);
    }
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
            } else if ctx.state.with_untracked(|s| s.users.contains_key(&name)) {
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

fn grams_label(value: u64) -> String {
    let n = value % 100;
    if (11..=14).contains(&n) {
        return format!("{value} грамм");
    }
    match value % 10 {
        1 => format!("{value} грамм"),
        2..=4 => format!("{value} грамма"),
        _ => format!("{value} грамм"),
    }
}

fn gift_art(img: &str, emoji: &str, class: &str) -> AnyView {
    let class = class.to_string();
    if img.trim().is_empty() {
        let emoji = if emoji.trim().is_empty() {
            "🎁".to_string()
        } else {
            emoji.to_string()
        };
        view! { <div class=class><span>{emoji}</span></div> }.into_any()
    } else {
        let src = img.to_string();
        view! { <div class=class><img src=src alt="" loading="lazy"/></div> }.into_any()
    }
}

fn user_marks(user: Option<&User>, full: bool, catalog: &HashMap<String, Verification>) -> AnyView {
    let mut marks: Vec<AnyView> = Vec::new();
    if let Some(user) = user {
        if user.del {
            return ().into_any();
        }
        if user.ver {
            marks.push(view! { <span class="vbadge" title="Верифицирован">"✓"</span> }.into_any());
        }
        for id in &user.vf {
            let Some(verification) = catalog.get(id) else {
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
            marks.push(
                view! {
                    <span class="vbadge dyn" style=format!("--c:{color}") title=title>
                        {glyph}
                    </span>
                }
                .into_any(),
            );
        }
        if user.prem {
            marks.push(view! { <span class="pbadge" title="Premium">"★"</span> }.into_any());
        }
        if user.bot {
            marks.push(view! { <span class="botbadge">"BOT"</span> }.into_any());
        }
        let _ = full;
    }
    marks.collect_view().into_any()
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
    let ctx = Ctx {
        state,
        me,
        page,
        open_chat,
        modal,
        toast,
    };
    provide_context(ctx);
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
                    state.update(|s| {
                        if let Some(user) = s.users.get_mut(&nick) {
                            user.bal = bal;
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
                            } else {
                                user.vf = vf;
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
        (h, rank, initial, deleted)
    });
    let (h, rank, initial, deleted) = info;
    if deleted {
        return view! {
            <i class="av del" style=avatar_style(h, 0, size)>
                {icon("user", (size as f32 * 0.55) as u32, true)}
            </i>
        }
        .into_any();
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
                    let display = s.display(&n1);
                    let user = s.users.get(&n1);
                    let style = name_style(user);
                    view! {
                        <b class="nm-txt">{styled_name(&display, &style)}</b>
                        {user_marks(user, full, &s.verifications)}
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
                            if message.s.is_some() {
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
                        && (u.n.to_lowercase().contains(&q)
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

#[component]
fn ChatView(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let draft = RwSignal::new(String::new());
    let emoji = RwSignal::new(false);
    let scroller = NodeRef::<html::Div>::new();
    let me = ctx.me.get_untracked().unwrap_or_default();
    let chat = name.clone();
    let header_name = name.clone();
    let status_name = name.clone();
    let send_chat = name.clone();
    let greeting_chat = name.clone();
    let header_menu = name.clone();
    let back_chat = name.clone();

    let message_count = {
        let me = me.clone();
        let chat = chat.clone();
        move || ctx.state.with(|s| s.messages(&me, &chat).len())
    };

    let scroll_me = me.clone();
    let scroll_chat = chat.clone();
    let first_scroll = Cell::new(true);
    let last_scrolled_id = Cell::new(0u64);
    Effect::new(move |_| {
        let _ = message_count();
        let node = scroller;
        let first = first_scroll.replace(false);
        let last_id = ctx.state.with(|s| {
            s.messages(&scroll_me, &scroll_chat)
                .last()
                .map(|message| message.id)
                .unwrap_or(0)
        });
        let own_last = ctx.state.with(|s| {
            s.messages(&scroll_me, &scroll_chat)
                .last()
                .map(|message| message.f == scroll_me)
                .unwrap_or(false)
        });
        let changed = last_id != last_scrolled_id.get();
        last_scrolled_id.set(last_id);
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(if first { 60 } else { 30 }).await;
            if let Some(element) = node.get() {
                let element: &HtmlDivElement = &element;
                let distance =
                    element.scroll_height() - element.scroll_top() - element.client_height();
                if first {
                    let _ = element.set_scroll_top(element.scroll_height());
                } else if changed && (distance < 240 || own_last) {
                    let options = web_sys::ScrollToOptions::new();
                    options.set_top(element.scroll_height() as f64);
                    options.set_behavior(web_sys::ScrollBehavior::Smooth);
                    let _ = element.scroll_to_with_scroll_to_options(&options);
                }
            }
        });
    });

    let send_now = {
        let chat = send_chat.clone();
        move || {
            let value = draft.get();
            if value.trim().is_empty() {
                return;
            }
            send_message(ctx, &chat, &value);
            draft.set(String::new());
        }
    };
    let send_now_click = send_now.clone();
    let send_now_key = send_now;

    let subtitle = {
        let chat = status_name.clone();
        let me = me.clone();
        move || {
            if chat == me {
                return "Заметки для себя".to_string();
            }
            ctx.state.with(|s| {
                if let Some(group) = s.groups.get(&chat) {
                    return plural(
                        group.m.len(),
                        if group.k == "c" {
                            "подписчик"
                        } else {
                            "участник"
                        },
                        if group.k == "c" {
                            "подписчика"
                        } else {
                            "участника"
                        },
                        if group.k == "c" {
                            "подписчиков"
                        } else {
                            "участников"
                        },
                    );
                }
                if let Some(user) = s.users.get(&chat) {
                    if user.bot {
                        return "бот".into();
                    }
                    if is_online(user) {
                        return "в сети".into();
                    }
                    return "был(а) недавно".into();
                }
                String::new()
            })
        }
    };

    // Свайп от левого края закрывает чат, как в Telegram.
    // Rc<Cell<..>> нужен, чтобы все обработчики касаний видели одно состояние.
    let swipe_x = Rc::new(Cell::new(0.0f64));
    let swipe_y = Rc::new(Cell::new(0.0f64));
    let swipe_track = Rc::new(Cell::new(false));
    let swipe_active = Rc::new(Cell::new(false));

    let start_x = swipe_x.clone();
    let start_y = swipe_y.clone();
    let start_track = swipe_track.clone();
    let start_active = swipe_active.clone();
    let touch_start = move |ev: web_sys::TouchEvent| {
        start_track.set(false);
        start_active.set(false);
        let Some(element) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        if element.class_list().contains("sel") {
            return;
        }
        let Some(touch) = ev.touches().item(0) else {
            return;
        };
        let x = touch.client_x() as f64;
        let y = touch.client_y() as f64;
        if x <= 44.0 {
            start_track.set(true);
            start_x.set(x);
            start_y.set(y);
        }
    };

    let move_x = swipe_x.clone();
    let move_y = swipe_y.clone();
    let move_track = swipe_track.clone();
    let move_active = swipe_active.clone();
    let touch_move = move |ev: web_sys::TouchEvent| {
        if !move_track.get() {
            return;
        }
        let Some(touch) = ev.touches().item(0) else {
            return;
        };
        let dx = (touch.client_x() as f64 - move_x.get()).max(0.0);
        let dy = (touch.client_y() as f64 - move_y.get()).abs();
        if !move_active.get() {
            if dx < 12.0 || dy > dx * 1.15 {
                return;
            }
            move_active.set(true);
        }
        if let Some(element) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let style = element.style();
            let _ = style.set_property("transition", "none");
            let _ =
                style.set_property("transform", &format!("translate3d({:.0}px,0,0)", dx * 0.92));
        }
    };

    let end_x = swipe_x.clone();
    let end_track = swipe_track.clone();
    let end_active = swipe_active.clone();
    let touch_end = move |ev: web_sys::TouchEvent| {
        let active = end_active.get();
        end_track.set(false);
        end_active.set(false);
        if !active {
            return;
        }
        let Some(element) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        let dx = ev
            .changed_touches()
            .item(0)
            .map(|touch| (touch.client_x() as f64 - end_x.get()).max(0.0))
            .unwrap_or(0.0);
        let style = element.style();
        if dx > 96.0 {
            let _ = style.set_property("transition", "transform .2s cubic-bezier(.3,.9,.3,1)");
            let _ = style.set_property("transform", "translate3d(100%,0,0)");
            let expected = ctx.open_chat.get_untracked();
            spawn_local(async move {
                gloo_timers::future::TimeoutFuture::new(190).await;
                if ctx.open_chat.get_untracked() == expected {
                    ctx.open_chat.set(None);
                }
            });
        } else {
            let _ = style.set_property("transition", "transform .24s cubic-bezier(.2,1.2,.3,1)");
            let _ = style.set_property("transform", "translate3d(0,0,0)");
        }
    };

    let cancel_track = swipe_track.clone();
    let cancel_active = swipe_active.clone();
    let touch_cancel = move |ev: web_sys::TouchEvent| {
        cancel_track.set(false);
        cancel_active.set(false);
        if let Some(element) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let style = element.style();
            let _ = style.set_property("transition", "transform .2s ease");
            let _ = style.set_property("transform", "translate3d(0,0,0)");
        }
    };

    view! {
        <section
            id="chat"
            class="open"
            attr:data-bg=move || ctx.state.with(|s| s.set.bg.to_string())
            on:touchstart=touch_start
            on:touchmove=touch_move
            on:touchend=touch_end
            on:touchcancel=touch_cancel
        >
            <div class="chh">
                <button
                    class="ib"
                    aria-label="Назад"
                    on:click=move |_| {
                        let _ = &back_chat;
                        close_chat(ctx);
                    }
                >
                    {icon("back", 20, false)}
                </button>
                <button
                    class="npill glass"
                    on:click=move |_| {
                        if header_name != me {
                            ctx.modal.set(Some(Modal::Profile(header_name.clone())));
                        }
                    }
                >
                    <Ava name=name.clone() label=if name == me { "★".to_string() } else { String::new() } size=38/>
                    <span>
                        <b class="npill-name">
                            {if name == me {
                                "Избранное".to_string()
                            } else {
                                ctx.state.with(|s| s.display(&name))
                            }}
                        </b>
                        <small>{subtitle.clone()}</small>
                    </span>
                </button>
                <button
                    class="ib"
                    aria-label="Меню"
                    on:click=move |_| ctx.modal.set(Some(Modal::ChatMenu(header_menu.clone())))
                >
                    {icon("more", 20, false)}
                </button>
            </div>
            <div id="sc" node_ref=scroller>
                <div id="msgs">
                    {move || {
                        let me_now = ctx.me.get().unwrap_or_default();
                        let greeting = greeting_chat.clone();
                        let list = ctx.state.with(|s| s.messages(&me_now, &chat).to_vec());
                        if list.is_empty() {
                            view! {
                                <div class="greet glass">
                                    <h4>"Здесь пока ничего нет…"</h4>
                                    <p>"Отправьте сообщение или нажмите на приветствие ниже."</p>
                                    <button
                                        class="gw"
                                        aria-label="Приветствие"
                                        on:click=move |_| send_message(ctx, &greeting, "👋")
                                    >
                                        <span class="chat-empty-em">"👋"</span>
                                    </button>
                                </div>
                            }
                            .into_any()
                        } else {
                            list.into_iter()
                                .map(|message| message_view(ctx, &me_now, &chat, message))
                                .collect_view()
                                .into_any()
                        }
                    }}
                </div>
            </div>
            <div class="cw">
                <button
                    class="ib2"
                    aria-label="Фото"
                    on:click=move |_| show_toast(ctx, "Вложения пока не перенесены")
                >
                    {icon("clip", 21, false)}
                </button>
                <div class="inw">
                    <input
                        placeholder="Написать сообщение..."
                        autocomplete="off"
                        enterkeyhint="send"
                        prop:value=move || draft.get()
                        on:input=move |ev| draft.set(event_target_value(&ev))
                        on:keydown=move |ev| {
                            if ev.key() == "Enter" {
                                ev.prevent_default();
                                send_now_key();
                            }
                        }
                    />
                    <button
                        class="kb"
                        aria-label="Эмодзи"
                        on:click=move |_| emoji.update(|v| *v = !*v)
                    >
                        {icon("smile", 20, false)}
                    </button>
                </div>
                <button
                    class="ib2 go"
                    aria-label="Отправить"
                    on:click=move |_| {
                        if draft.get().trim().is_empty() {
                            show_toast(ctx, "Голосовые сообщения пока не перенесены");
                        } else {
                            send_now_click();
                        }
                    }
                >
                    {move || {
                        if draft.get().trim().is_empty() {
                            icon("mic", 21, false)
                        } else {
                            icon("send", 21, false)
                        }
                    }}
                </button>
            </div>
            <Show when=move || emoji.get()>
                <div class="emoji-row">
                    {EMOJIS
                        .split(' ')
                        .map(|emoji| {
                            let value = emoji.to_string();
                            let buffer = draft;
                            view! {
                                <button
                                    on:click=move |_| {
                                        let mut current = buffer.get();
                                        current.push_str(&value);
                                        buffer.set(current);
                                    }
                                >
                                    {emoji}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </Show>
        </section>
    }
}

fn message_view(ctx: Ctx, me: &str, chat: &str, message: Msg) -> AnyView {
    let own = message.f == me;
    let group = ctx.state.with(|s| s.is_group(chat));
    let sender = ctx.state.with(|s| s.display(&message.f));
    let sender_hue = ctx
        .state
        .with(|s| s.users.get(&message.f).map(|u| u.hue).unwrap_or(0));
    let tick = if own {
        if !group && !message.rd {
            " ✓"
        } else if group {
            " ✓"
        } else {
            " ✓✓"
        }
    } else {
        ""
    };
    let fresh = take_fresh(message.id);
    let bubble = match (own, fresh) {
        (true, true) => "m me nw",
        (true, false) => "m me",
        (false, true) => "m nw",
        (false, false) => "m",
    };
    let row_class = if own { "mr me" } else { "mr" };
    let text = message.x.clone();
    let time = format!("{}{}", message.t, tick);
    view! {
        <div class=row_class>
            <div class=bubble>
                {if group && !own {
                    view! {
                        <b class="sn" style=format!("color:hsl({sender_hue} 80% 72%)")>{sender}</b>
                    }
                    .into_any()
                } else {
                    ().into_any()
                }}
                {if message.s.is_some() {
                    view! { <span style="font-size:42px">{message.s.clone().unwrap_or_default()}</span> }
                        .into_any()
                } else if let Some(image) = message.img.clone() {
                    view! { <img src=image alt="" loading="lazy"/> }.into_any()
                } else if let Some(voice) = message.v.clone() {
                    view! {
                        <div class="vc">
                            "▶"
                            <i>
                                {(0..18)
                                    .map(|index| {
                                        view! {
                                            <s style=format!("height:{}px", 25 + (message.id as usize + index * 7) % 65)></s>
                                        }
                                    })
                                    .collect_view()}
                            </i>
                            {voice}
                        </div>
                    }
                    .into_any()
                } else if !text.is_empty() {
                    view! { <span>{text}</span> }.into_any()
                } else {
                    ().into_any()
                }}
                <small>{time}</small>
            </div>
        </div>
    }
    .into_any()
}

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
                                    || u.n.to_lowercase().contains(&q)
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
    let user = ctx
        .state
        .with(|s| s.users.get(&me).cloned())
        .unwrap_or_default();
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

    view! {
        <div class="profile">
            <div class=if user.prem { "cov pm" } else { "cov" } style=format!("--h:{}", user.hue)>
                <i class="orb o1"></i>
                <i class="orb o2"></i>
                <i class="orb o3"></i>
                <i class="stars"></i>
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
                <div class="pavr"><i class="ringg"></i><Ava name=own.clone() size=100/></div>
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
                        <div><b>"@"{handle.clone()}</b><span class="mut2">"Имя пользователя"</span></div>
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
                        {if user.rank == 0 && !user.ver && !user.prem {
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
                        let gifts = ctx.state.with(|s| s.my_gifts.clone());
                        if gifts.is_empty() {
                            view! {
                                <div class="gft-empty">
                                    "Пока нет подарков. Их выдаёт администратор в «Дропе подарков»."
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <div class="gft-row">
                                    {gifts
                                        .into_iter()
                                        .map(|gift| {
                                            view! {
                                                <div class="gft-mini" title=gift.n.clone()>
                                                    {gift_art(&gift.img, &gift.e, "gft-art")}
                                                    <span>{gift.n.clone()}</span>
                                                </div>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            }
                            .into_any()
                        }
                    }}
                    <button
                        class="rw"
                        on:click=move |_| ctx.modal.set(Some(Modal::Gifts))
                    >
                        <i class="ri" style="--c:#ffd166">"🎁"</i>
                        <span>"Все подарки"<small>"Каталог и моя коллекция"</small></span>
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

#[component]
fn SettingToggle(
    key: &'static str,
    color: String,
    icon_name: &'static str,
    title: String,
    desc: String,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <button
            class="rw tg"
            class:on=move || ctx.state.with(|s| get_toggle(&s.set, key))
            on:click=move |_| ctx.state.update(|s| toggle_setting(&mut s.set, key))
        >
            <i class="ri" style=format!("--c:{color}")>{icon_name}</i>
            <span>{title}<small>{desc}</small></span>
            <i class="sw2"></i>
        </button>
    }
}

#[component]
fn PrivacyRow(
    key: &'static str,
    color: String,
    icon_name: &'static str,
    title: String,
    desc: String,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="rw">
            <i class="ri" style=format!("--c:{color}")>{icon_name}</i>
            <span>{title}<small>{desc}</small></span>
            <div class="seg2">
                <button
                    class:on=move || {
                        ctx.state.with(|s| {
                            ctx.me
                                .get()
                                .map(|me| get_privacy(s, &me, key) == "all")
                                .unwrap_or(true)
                        })
                    }
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            ctx.state.update(|s| set_privacy(s, &me, key, "all"));
                        }
                    }
                >
                    "Все"
                </button>
                <button
                    class:on=move || {
                        ctx.state.with(|s| {
                            ctx.me
                                .get()
                                .map(|me| get_privacy(s, &me, key) == "none")
                                .unwrap_or(false)
                        })
                    }
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            ctx.state.update(|s| set_privacy(s, &me, key, "none"));
                        }
                    }
                >
                    "Никто"
                </button>
            </div>
        </div>
    }
}

#[component]
fn SettingsPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        {move || {
            let _ = ctx.state.get();
            ctx.me.get().map(|me| view! { <SettingsBody me=me/> }.into_any())
        }}
    }
}

#[component]
fn SettingsBody(me: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let user = ctx
        .state
        .with(|s| s.users.get(&me).cloned())
        .unwrap_or_default();
    let owners_bots = ctx.state.with(|s| {
        s.users
            .values()
            .filter(|u| u.bot && u.owner.as_deref() == Some(me.as_str()))
            .map(|u| u.n.clone())
            .collect::<Vec<_>>()
    });
    let my_groups = ctx.state.with(|s| {
        s.groups
            .values()
            .filter(|g| g.own == me)
            .map(|g| (g.id.clone(), g.dn.clone(), g.k.clone()))
            .collect::<Vec<_>>()
    });
    let accent = ctx.state.with(|s| s.set.ac.clone());
    let ac = accent.clone();
    let me_handle = me.clone();
    let me_number = user.num.clone();
    let me_logout = me.clone();

    view! {
        <div class="in">
            <div class="top">
                <h1 class="tt big">"Настройки"</h1>
            </div>
            <label class="srch">
                {icon("search", 19, false)}
                <input placeholder="Поиск по настройкам" autocomplete="off"/>
            </label>
            <button class="card prow" on:click=move |_| ctx.page.set(3)>
                <Ava name=me.clone() size=56/>
                <div>
                    <b><UserName name=me.clone() full=true/></b>
                    <div class="mut2">"@"{me_handle.clone()}</div>
                    {if !me_number.is_empty() {
                        view! { <div class="mut2">"Номер: "{me_number.clone()}</div> }.into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
            </button>

            <div class="cap">"ОФОРМЛЕНИЕ"</div>
            <div class="card">
                <div class="rw2"><label>"Цвет акцента"</label></div>
                <div class="sw">
                    {["#b98cff", "#a6dcff", "#6fe3a1", "#ffd166", "#ff6fa8", "#ff9f5a"]
                        .into_iter()
                        .map(|color| {
                            let color_value = color.to_string();
                            let is_on = ac == color;
                            view! {
                                <button
                                    class:on=move || is_on
                                    style=format!("background:{color}")
                                    aria-label=color
                                    on:click=move |_| {
                                        ctx.state.update(|s| s.set.ac = color_value.clone());
                                    }
                                ></button>
                            }
                        })
                        .collect_view()}
                </div>
                <div class="rw2">
                    <label>"Сила стекла " <b>{move || ctx.state.with(|s| s.set.bl)}</b></label>
                </div>
                <input
                    type="range"
                    min="8"
                    max="50"
                    prop:value=move || ctx.state.with(|s| s.set.bl.to_string())
                    on:input=move |ev| {
                        if let Ok(value) = event_target_value(&ev).parse::<u32>() {
                            ctx.state.update(|s| s.set.bl = value);
                        }
                    }
                />
                <div class="rw2">
                    <label>"Размер текста " <b>{move || ctx.state.with(|s| s.set.fs)}</b></label>
                </div>
                <input
                    type="range"
                    min="13"
                    max="19"
                    style="margin-bottom:10px"
                    prop:value=move || ctx.state.with(|s| s.set.fs.to_string())
                    on:input=move |ev| {
                        if let Ok(value) = event_target_value(&ev).parse::<u32>() {
                            ctx.state.update(|s| s.set.fs = value);
                        }
                    }
                />
                <div class="rw2"><label>"Фон чата"</label></div>
                <div class="chips" style="margin:0 0 12px">
                    {["Точки", "Аврора", "Чистый"]
                        .into_iter()
                        .enumerate()
                        .map(|(index, label)| {
                            let index = index as u8;
                            view! {
                                <button
                                    class="chip"
                                    class:on=move || ctx.state.with(|s| s.set.bg) == index
                                    on:click=move |_| ctx.state.update(|s| s.set.bg = index)
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
                <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))>
                    <i class="ri" style="--c:#ff6fa8">"Aa"</i>
                    <span>"Шрифт ника"<small>"Меняется в редакторе профиля"</small></span>
                </button>
            </div>

            <div class="cap">"КОНФИДЕНЦИАЛЬНОСТЬ"</div>
            <div class="card">
                <PrivacyRow key="wr" color="#0a84ff".to_string() icon_name="✉" title="Кто может мне писать".to_string() desc="Личные сообщения".to_string()/>
                <PrivacyRow key="fw" color="#ff9f0a".to_string() icon_name="↪" title="Пересылка сообщений".to_string() desc="Можно ли пересылать мои сообщения".to_string()/>
                <PrivacyRow key="ls" color="#30d158".to_string() icon_name="◔" title="Был(а) в сети".to_string() desc="Кто видит мой статус".to_string()/>
                <PrivacyRow key="gr" color="#bf5af2".to_string() icon_name="👥" title="Приглашения в группы".to_string() desc="Кто может добавлять меня".to_string()/>
                <button
                    class="rw"
                    on:click=move |_| show_toast(ctx, "Чёрный список пока пуст")
                >
                    <i class="ri" style="--c:#ff453a">"⛔"</i>
                    <span>
                        "Чёрный список"
                        <small>
                            {if user.blk.is_empty() {
                                "Пусто".to_string()
                            } else {
                                format!("{} {}", user.blk.len(), plural(user.blk.len(), "пользователь", "пользователя", "пользователей"))
                            }}
                        </small>
                    </span>
                </button>
            </div>

            <div class="cap">"БЕЗОПАСНОСТЬ"</div>
            <div class="card">
                <button
                    class="rw"
                    on:click=move |_| show_toast(ctx, "Код-пароль появится в следующем обновлении")
                >
                    <i class="ri" style="--c:#5e5ce6">"🔒"</i>
                    <span>
                        "Код-пароль"
                        <small>{if user.lock.is_empty() { "Выключен" } else { "Включён" }}</small>
                    </span>
                </button>
                <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::ChangeCode))>
                    <i class="ri" style="--c:#34c759">"🔑"</i>
                    <span>"Сменить код доступа"<small>"Пароль для входа в аккаунт"</small></span>
                </button>
                <SettingToggle key="alk" color="#0a84ff".to_string() icon_name="⏱" title="Блокировать при сворачивании".to_string() desc="Требовать код после выхода из приложения".to_string()/>
                <SettingToggle key="shd" color="#8e8e93".to_string() icon_name="🙈" title="Скрывать экран при сворачивании".to_string() desc="Размытие в списке приложений".to_string()/>
                <SettingToggle key="hpv" color="#ff9f0a".to_string() icon_name="👁" title="Скрывать текст в списке чатов".to_string() desc="Вместо превью — «Новое сообщение»".to_string()/>
            </div>

            <div class="cap">"ЧАТЫ"</div>
            <div class="card">
                <SettingToggle key="snd" color="#30d158".to_string() icon_name="🔔" title="Звуки".to_string() desc="Сигнал при отправке и входящих".to_string()/>
                <SettingToggle key="vib" color="#5e5ce6".to_string() icon_name="📳" title="Вибрация".to_string() desc="Отклик на свайпы и ответы".to_string()/>
                <SettingToggle key="fx" color="#ff375f".to_string() icon_name="✨" title="Эффекты стикеров".to_string() desc="Частицы и волны при отправке стикера".to_string()/>
                <SettingToggle key="s3d" color="#bf5af2".to_string() icon_name="🧊" title="3D-вращение стикеров".to_string() desc="Стикеры качаются в объёме".to_string()/>
                <SettingToggle key="cpt" color="#0a84ff".to_string() icon_name="📏" title="Компактные сообщения".to_string() desc="Меньше отступов в чатах".to_string()/>
                <SettingToggle key="lite" color="#ff9f0a".to_string() icon_name="⚡" title="Лёгкий режим".to_string() desc="Без размытия и анимаций — максимум скорости".to_string()/>
            </div>

            <div class="cap">"ГРУППЫ, КАНАЛЫ И БОТЫ"</div>
            <div class="card">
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
                        open_chat(ctx, &ROBOT);
                    }
                >
                    <i class="ri" style="--c:#7dffea">"🤖"</i>
                    <span>"Palagram Robots"<small>"Создать бота — /newbot"</small></span>
                </button>
                {owners_bots
                    .into_iter()
                    .map(|name| {
                        let open_name = name.clone();
                        view! {
                            <button class="rw" on:click=move |_| open_chat(ctx, &open_name)>
                                <i class="ri" style="--c:#64d2ff">"🤖"</i>
                                <span>"@"{name.clone()}<small>"Мой бот"</small></span>
                            </button>
                        }
                    })
                    .collect_view()}
                {my_groups
                    .into_iter()
                    .map(|(id, name, kind)| {
                        let open_id = id.clone();
                        let icon = if kind == "c" { "📢" } else { "👥" };
                        view! {
                            <button class="rw" on:click=move |_| open_chat(ctx, &open_id)>
                                <i class="ri" style="--c:#8e8e93">{icon}</i>
                                <span>{name}<small>{if kind == "c" { "Мой канал" } else { "Моя группа" }}</small></span>
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            <div class="cap">"PALAGRAM PREMIUM"</div>
            <div class="card">
                <button class="rw" on:click=move |_| show_toast(ctx, "Premium выдаёт разработчик")>
                    <i class="ri" style="--c:#bf5af2">"★"</i>
                    <span>
                        "Premium"
                        <small>
                            {if user.prem {
                                "Активен — стикеры Premium открыты".to_string()
                            } else {
                                "Не подключён — выдаёт разработчик".to_string()
                            }}
                        </small>
                    </span>
                </button>
            </div>

            <div class="cap">"ПОДАРКИ"</div>
            <div class="card">
                <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::Gifts))>
                    <i class="ri" style="--c:#ffd166">"🎁"</i>
                    <span>
                        "Мои подарки"
                        <small>
                            {move || {
                                let count = ctx.state.with(|s| s.my_gifts.len());
                                if count == 0 {
                                    "Пока пусто — подарки выдаёт администратор".to_string()
                                } else {
                                    format!("{} {}", count, plural(count, "подарок", "подарка", "подарков"))
                                }
                            }}
                        </small>
                    </span>
                </button>
            </div>

            <div class="cap">"АККАУНТ"</div>
            <div class="card">
                <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))>
                    <i class="ri" style="--c:#64d2ff">"✎"</i>
                    <span>"Редактировать профиль"</span>
                </button>
                <button class="rw" on:click=move |_| ctx.modal.set(Some(Modal::ConfirmClearChats))>
                    <i class="ri" style="--c:#8e8e93">"🗑"</i>
                    <span>"Удалить мои переписки"</span>
                </button>
                <button
                    class="rw"
                    on:click=move |_| {
                        copy_text(&ctx.state.with(|s| serde_json::to_string(s).unwrap_or_default()));
                        show_toast(ctx, "Данные скопированы");
                    }
                >
                    <i class="ri" style="--c:#34c759">"⧉"</i>
                    <span>"Скопировать мои данные"</span>
                </button>
                <button
                    class="rw"
                    on:click=move |_| {
                        let _ = &me_logout;
                        crate::firebase::clear_login();
                        storage::clear_profile();
                        storage::save_me(None);
                        ctx.me.set(None);
                        ctx.page.set(1);
                        ctx.open_chat.set(None);
                    }
                >
                    <i class="ri" style="--c:#ff9f0a">"⎋"</i>
                    <span>"Выйти"</span>
                </button>
                <button
                    class="rw dg"
                    on:click=move |_| ctx.modal.set(Some(Modal::ConfirmDeleteAccount))
                >
                    <i class="ri" style="--c:#ff453a">"✕"</i>
                    <span>"Удалить аккаунт"</span>
                </button>
            </div>
            <div style="height:28px"></div>
        </div>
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
                                    view! { <ProfileModal name=name/> }.into_any()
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

#[component]
fn GiftsModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="mp">
            <ModalHead title="Подарки"/>
            {move || {
                let state = ctx.state.get();
                let mine = state.my_gifts.clone();
                let owned: Vec<String> = mine.iter().map(|gift| gift.id.clone()).collect();
                let mut catalog: Vec<Gift> = state
                    .gifts
                    .values()
                    .filter(|gift| gift.live)
                    .cloned()
                    .collect();
                catalog.sort_by(|a, b| {
                    b.ts.partial_cmp(&a.ts)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                view! {
                    <div class="gft-sec">"Мои подарки"</div>
                    {if mine.is_empty() {
                        view! {
                            <div class="gft-empty">
                                "Пока пусто. Подарки выдаёт администратор в панели Palagram."
                            </div>
                        }
                        .into_any()
                    } else {
                        view! {
                            <div class="gft-grid">
                                {mine
                                    .into_iter()
                                    .map(|gift| {
                                        view! {
                                            <div class="gft-card on">
                                                {gift_art(&gift.img, &gift.e, "gft-art")}
                                                <b>{gift.n.clone()}</b>
                                                <small>
                                                    {if gift.up > 0 {
                                                        if gift.un > 0 {
                                                            format!("улучшен №{}", gift.un)
                                                        } else {
                                                            "улучшен".to_string()
                                                        }
                                                    } else {
                                                        "получен".to_string()
                                                    }}
                                                </small>
                                            </div>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                        .into_any()
                    }}
                    <div class="gft-sec">"Каталог"</div>
                    <div class="mut2" style="margin-bottom:10px">
                        "Здесь видно, какие подарки уже выложены в Palagram. Выдаёт их администратор."
                    </div>
                    {if catalog.is_empty() {
                        view! {
                            <div class="gft-empty">
                                "Каталог пока пуст. Администратор добавит подарки в разделе «Дроп подарков»."
                            </div>
                        }
                        .into_any()
                    } else {
                        view! {
                            <div class="gft-grid">
                                {catalog
                                    .into_iter()
                                    .map(|gift| {
                                        let has = owned.iter().any(|id| id == &gift.id);
                                        let status = if has {
                                            "у вас есть".to_string()
                                        } else if gift.q > 0 {
                                            format!("в наличии: {}", gift.left.max(0))
                                        } else {
                                            "в каталоге".to_string()
                                        };
                                        view! {
                                            <div class=if has { "gft-card on" } else { "gft-card" }>
                                                {gift_art(&gift.img, &gift.e, "gft-art")}
                                                <b>{gift.n.clone()}</b>
                                                <small>{status}</small>
                                            </div>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                        .into_any()
                    }}
                }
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
            while s.groups.contains_key(&candidate) || s.users.contains_key(&candidate) {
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
        };
        ctx.state.update(|s| {
            s.groups.insert(id.clone(), group);
            s.msgs.entry(group_key(&id)).or_default();
        });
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
    let start_nick = me.clone();

    let save = move || {
        if busy.get_untracked() {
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
        let nick_ok = (1..=5).contains(&nick_value.chars().count())
            && nick_value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !nick_ok {
            error.set("Ник: 1–5 символов, латиница, цифры и _.".into());
            return;
        }
        let bio_value = bio.get().trim().to_string();
        let hue_v = hue_value.get();
        let old = start_nick.clone();
        let same_nick = nick_value.eq_ignore_ascii_case(&old);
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
            <label class="lb">"Ник (1–5 символов)"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="5"
                autocomplete="off"
                spellcheck="false"
                placeholder="ник"
                prop:value=move || nick.get()
                on:input=move |ev| nick.set(event_target_value(&ev))
            />
            <label class="lb">"О себе"</label>
            <input
                class="fld"
                style="width:100%"
                maxlength="80"
                prop:value=move || bio.get()
                on:input=move |ev| bio.set(event_target_value(&ev))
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
            <button class="btn wide" disabled=move || busy.get() on:click=move |_| save()>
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
                view! {
                    <button
                        class="rw dg"
                        on:click=move |_| {
                            ctx.state.update(|s| {
                                if let Some(group) = s.groups.get_mut(&chat_for_leave) {
                                    group.m.retain(|member| member != &me_for_leave);
                                }
                            });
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
                view! {
                    <button
                        class="rw dg"
                        on:click=move |_| {
                            let key = ctx.state.with(|s| s.chat_key(&me_for_clear, &chat));
                            ctx.state.update(|s| {
                                s.msgs.remove(&key);
                            });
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

#[component]
fn ProfileModal(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let me = ctx.me.get_untracked().unwrap_or_default();
    let own = name == me;
    let user = ctx
        .state
        .with(|s| s.users.get(&name).cloned())
        .unwrap_or_default();
    let handle = name.clone();
    let handle_copy = name.clone();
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
    let gifts: Vec<GiftClaim> = ctx.state.with(|s| {
        s.gift_claims
            .get(&name_for_gifts)
            .cloned()
            .unwrap_or_default()
    });
    let gifts_count = gifts.len();

    view! {
        <div>
            <div
                class=if deleted {
                    "cov del"
                } else if user.prem {
                    "cov pm"
                } else {
                    "cov"
                }
                style=format!("--h:{}", user.hue)
            >
                <i class="orb o1"></i>
                <i class="orb o2"></i>
                <i class="orb o3"></i>
                <i class="stars"></i>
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
                <div class="pavr"><i class="ringg"></i><Ava name=name.clone() label=String::new() size=100/></div>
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
                                    <b>"@"{handle.clone()}</b>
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
                                view! {
                                    <div class="bi" data-tilt="1">
                                        <i class="hx" style=format!("--c:{color}")>{glyph}</i>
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
                                                {gift_art(&gift.img, &gift.e, "gft-art")}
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
                            ctx.state.update(|s| {
                                s.msgs.retain(|key, _| {
                                    key.starts_with('#') || !key.split('|').any(|part| part == me)
                                });
                                s.msgs.entry(dm_key(&me, &me)).or_default();
                            });
                            ctx.state.update(|s| ensure_user_chats(s, &me));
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
                            ctx.state.update(|s| {
                                s.msgs.remove(&key);
                            });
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
