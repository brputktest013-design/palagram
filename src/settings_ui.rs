//! Экран настроек в стеклянном стиле Palagram.

use super::*;

/* ------------------------- поиск по настройкам ---------------------- */

fn norm_query(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .replace('ё', "е")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn hit(query: &str, keywords: &str) -> bool {
    let q = norm_query(query);
    if q.is_empty() {
        return true;
    }
    let hay = keywords.to_lowercase().replace('ё', "е");
    q.split_whitespace().all(|token| hay.contains(token))
}

const KW_LOOK: &str = "оформление внешний вид тема цвет акцент палитра стекло размытие фон чата текст шрифт ник предпросмотр стиль интерфейса iphone ios айфон android андроид";
const KW_PRIVACY: &str = "конфиденциальность приватность сообщения пересылка статус онлайн приглашения группы чёрный список черный список блокировка";
const KW_SECURITY: &str = "безопасность код пароль доступ блокировать сворачивание скрывать экран список чатов";
const KW_CHATS: &str = "чаты звуки вибрация эффекты стикеры 3d вращение компактные сообщения лёгкий легкий режим скорость";
const KW_MEDIA: &str = "память данные кэш медиафайлы фото видео кружки голосовые файлы хранилище очистить";
const KW_GROUPS: &str = "группы каналы боты новая группа новый канал palagram robots мои боты";
const KW_PREMIUM: &str = "premium премиум подписка стикеры";
const KW_GIFTS: &str = "подарки подарок gifts коллекция маркет купить покупка граммы";
const KW_ACCOUNT: &str = "аккаунт профиль редактировать переписки скопировать данные выйти удалить";
const KW_ABOUT: &str = "о приложении версия palagram локальные данные устройство android iphone ios айфон андроид";

const ALL_KEYWORDS: [&str; 10] = [
    KW_LOOK,
    KW_PRIVACY,
    KW_SECURITY,
    KW_CHATS,
    KW_MEDIA,
    KW_GROUPS,
    KW_PREMIUM,
    KW_GIFTS,
    KW_ACCOUNT,
    KW_ABOUT,
];

/* --------------------------- компоненты ----------------------------- */

#[component]
fn GlassSlider(
    key: &'static str,
    min: u32,
    max: u32,
    unit: &'static str,
    label: String,
    desc: String,
    keywords: &'static str,
    query: RwSignal<String>,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let value = move || {
        ctx.state.with(|state| match key {
            "bl" => state.set.bl,
            "fs" => state.set.fs,
            _ => min,
        })
    };
    let percent = move || {
        let current = value();
        if max <= min {
            0.0
        } else {
            ((current.saturating_sub(min)) as f64 / (max - min) as f64 * 100.0).clamp(0.0, 100.0)
        }
    };
    view! {
        <div class="rw2 st-row st-slider-row" class:hidden=move || !hit(&query.get(), keywords)>
            <div class="st-slider-head">
                <span class="st-slider-label">
                    <b>{label}</b>
                    <small>{desc}</small>
                </span>
                <em class="st-slider-val">{move || format!("{}{}", value(), unit)}</em>
            </div>
            <div class="st-slider-track" style=move || format!("--p:{:.1}%", percent())>
                <input
                    type="range"
                    min=min.to_string()
                    max=max.to_string()
                    step="1"
                    prop:value=move || value().to_string()
                    aria-label=move || format!("{}{}", value(), unit)
                    on:input=move |ev| {
                        if let Ok(next) = event_target_value(&ev).parse::<u32>() {
                            let next = next.clamp(min, max);
                            ctx.state.update(|state| match key {
                                "bl" => state.set.bl = next,
                                "fs" => state.set.fs = next,
                                _ => {}
                            });
                        }
                    }
                />
            </div>
        </div>
    }
}

#[component]
fn SettingToggle(
    key: &'static str,
    color: &'static str,
    icon_name: &'static str,
    title: String,
    desc: String,
    keywords: &'static str,
    query: RwSignal<String>,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <button
            class="rw st-row st-toggle"
            type="button"
            class:on=move || ctx.state.with(|state| get_toggle(&state.set, key))
            class:hidden=move || !hit(&query.get(), keywords)
            on:click=move |_| ctx.state.update(|state| toggle_setting(&mut state.set, key))
        >
            <i class="ri st-ri" style=format!("--c:{color}")>{icon(icon_name, 18, false)}</i>
            <span>{title}<small>{desc}</small></span>
            <i class="sw2 st-sw"></i>
        </button>
    }
}

#[component]
fn PrivacyRow(
    key: &'static str,
    color: &'static str,
    icon_name: &'static str,
    title: String,
    desc: String,
    keywords: &'static str,
    query: RwSignal<String>,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let aria_label = title.clone();
    let is_value = move |wanted: &'static str| {
        ctx.state.with(|state| {
            ctx.me
                .get()
                .map(|me| get_privacy(state, &me, key) == wanted)
                .unwrap_or(wanted == "all")
        })
    };
    view! {
        <div class="rw st-row st-privacy-row" class:hidden=move || !hit(&query.get(), keywords)>
            <i class="ri st-ri" style=format!("--c:{color}")>{icon(icon_name, 18, false)}</i>
            <span>{title}<small>{desc}</small></span>
            <div class="seg2 st-seg" role="group" aria-label=aria_label>
                <button
                    type="button"
                    class:on=move || is_value("all")
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            ctx.state.update(|state| set_privacy(state, &me, key, "all"));
                        }
                    }
                >
                    "Все"
                </button>
                <button
                    type="button"
                    class:on=move || is_value("none")
                    on:click=move |_| {
                        if let Some(me) = ctx.me.get_untracked() {
                            ctx.state.update(|state| set_privacy(state, &me, key, "none"));
                        }
                    }
                >
                    "Никто"
                </button>
            </div>
        </div>
    }
}

/* ------------------------- стиль интерфейса ------------------------ */

fn dom_ios_enabled() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
        .map(|root| root.class_list().contains("ios"))
        .unwrap_or(false)
}

fn set_ui_style(ios: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Some(root) = window.document().and_then(|document| document.document_element()) {
        let _ = root.class_list().toggle_with_force("ios", ios);
        let _ = root.set_attribute("data-style", if ios { "ios" } else { "android" });
    }
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set_item("palagram_style", if ios { "ios" } else { "android" });
    }
}

/* ------------------------------ страница ---------------------------- */

fn premium_buy_error_text(value: &Value) -> String {
    match value.get("err").and_then(Value::as_str).unwrap_or("") {
        "auth" => "Сессия истекла. Выйдите и войдите заново по коду из бота.".into(),
        "blocked" => "Аккаунт заблокирован администратором.".into(),
        "deleted" => "Аккаунт удалён. Покупка Premium недоступна.".into(),
        "already" => "Premium уже активен.".into(),
        "no_money" => {
            let balance = value
                .get("balance")
                .and_then(Value::as_u64)
                .unwrap_or(0);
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
        "off" => "Покупка Premium временно недоступна: сервер не настроен.".into(),
        _ => "Не удалось активировать Premium. Попробуйте ещё раз.".into(),
    }
}

fn start_premium_buy(
    ctx: Ctx,
    nick: String,
    busy: RwSignal<bool>,
    confirm: RwSignal<bool>,
    error: RwSignal<String>,
) {
    if busy.get_untracked() {
        return;
    }
    let Some((session, _)) = storage::load_profile() else {
        let message =
            "Сессия истекла. Выйдите и войдите заново по коду из бота.".to_string();
        error.set(message.clone());
        show_toast(ctx, message);
        return;
    };
    busy.set(true);
    error.set(String::new());
    spawn_local(async move {
        match api_call("premium_buy", json!({ "session": session })).await {
            Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => {
                let account = value.get("account");
                let bal = account
                    .and_then(|acc| acc.get("bal"))
                    .and_then(Value::as_u64);
                let premium = account
                    .and_then(|acc| acc.get("premium"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let price = value.get("price").and_then(Value::as_u64);
                ctx.state.update(|state| {
                    if let Some(price) = price {
                        state.premium_price = price;
                    }
                    if let Some(user) = state.users.get_mut(&nick) {
                        if let Some(bal) = bal {
                            user.bal = bal;
                        }
                        user.prem = premium;
                    }
                });
                busy.set(false);
                confirm.set(false);
                show_toast(
                    ctx,
                    match price {
                        Some(price) if price > 0 => {
                            format!("Premium активирован за {}", grams_label(price))
                        }
                        _ => "Premium активирован".to_string(),
                    },
                );
            }
            Ok(value) => {
                let code = value.get("err").and_then(Value::as_str).unwrap_or("");
                if code == "already" {
                    ctx.state.update(|state| {
                        if let Some(user) = state.users.get_mut(&nick) {
                            user.prem = true;
                        }
                    });
                } else if code == "no_money" {
                    if let Some(bal) = value.get("balance").and_then(Value::as_u64) {
                        ctx.state.update(|state| {
                            if let Some(user) = state.users.get_mut(&nick) {
                                user.bal = bal;
                            }
                        });
                    }
                }
                let message = premium_buy_error_text(&value);
                busy.set(false);
                confirm.set(false);
                error.set(message.clone());
                show_toast(ctx, message);
            }
            Err(message) => {
                busy.set(false);
                error.set(message.clone());
                show_toast(ctx, message);
            }
        }
    });
}

#[component]
fn PremiumSettingsCard(me: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let confirm = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let back_id = register_back_handler(BackLayer::Global, move || {
        if confirm.get_untracked() {
            confirm.set(false);
            error.set(String::new());
            true
        } else {
            false
        }
    });
    on_cleanup(move || unregister_back_handler(back_id));

    view! {
        {move || {
            let (active, balance, price) = ctx.state.with(|state| {
                (
                    state.users.get(&me).is_some_and(|user| user.prem && !user.del),
                    state.users.get(&me).map(|user| user.bal).unwrap_or(0),
                    state.premium_price,
                )
            });
            let nick_click = me.clone();
            if active {
                view! {
                    <div class="rw st-row st-premium-on">
                        <i class="ri st-ri" style="--c:#bf5af2">{icon("star", 18, false)}</i>
                        <span>
                            "Premium"
                            <small>"Активен — стикеры Premium и премиум-статус открыты"</small>
                        </span>
                        <span class="st-premium-badge">"Активен"</span>
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <>
                        <button
                            class="rw st-row st-premium-row"
                            type="button"
                            disabled=move || busy.get()
                            on:click=move |_| {
                                confirm.update(|value| *value = !*value);
                                error.set(String::new());
                            }
                        >
                            <i class="ri st-ri" style="--c:#bf5af2">{icon("star", 18, false)}</i>
                            <span>
                                "Premium"
                                <small>
                                    {format!(
                                        "Не подключён · {} · баланс {}",
                                        grams_label(price),
                                        grams_label(balance)
                                    )}
                                </small>
                            </span>
                            <i class="st-arrow">{icon("back", 15, false)}</i>
                        </button>
                        {move || {
                            if !confirm.get() {
                                return ().into_any();
                            }
                            let nick_buy = nick_click.clone();
                            view! {
                                <div class="gft-confirm st-premium-confirm">
                                    <b>"Подтвердить покупку Premium"</b>
                                    <span>
                                        {format!(
                                            "Активировать Premium за {}? Сумма спишется с баланса ({}).",
                                            grams_label(price),
                                            grams_label(balance)
                                        )}
                                    </span>
                                    {if balance < price {
                                        view! {
                                            <div class="gft-buyhint warn">
                                                {format!(
                                                    "Не хватает {} — пополните баланс у администратора.",
                                                    grams_label(price.saturating_sub(balance))
                                                )}
                                            </div>
                                        }
                                        .into_any()
                                    } else {
                                        ().into_any()
                                    }}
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
                                            disabled=move || busy.get() || balance < price
                                            on:click=move |_| {
                                                start_premium_buy(
                                                    ctx,
                                                    nick_buy.clone(),
                                                    busy,
                                                    confirm,
                                                    error,
                                                );
                                            }
                                        >
                                            {move || if busy.get() {
                                                "Активирую…".to_string()
                                            } else {
                                                format!("Купить за {}", grams_label(price))
                                            }}
                                        </button>
                                    </div>
                                </div>
                            }
                            .into_any()
                        }}
                    </>
                }
                .into_any()
            }
        }}
        {move || {
            let message = error.get();
            if message.is_empty() {
                ().into_any()
            } else {
                view! { <div class="gft-error st-premium-error">{message}</div> }.into_any()
            }
        }}
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    // Отслеживаем только текущего пользователя. Обновления состояния
    // не пересоздают тело настроек — поиск и прокрутка сохраняются.
    let ctx = expect_context::<Ctx>();
    view! {
        {move || {
            ctx.me
                .get()
                .map(|me| view! { <SettingsBody me=me/> }.into_any())
        }}
    }
}

#[component]
fn SettingsBody(me: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let query = RwSignal::new(String::new());
    let style_ios = RwSignal::new(dom_ios_enabled());
    let me_sv = StoredValue::new(me.clone());

    let owners_bots = Memo::new(move |_| {
        me_sv.with_value(|me| {
            ctx.state.with(|state| {
                let mut names: Vec<String> = state
                    .users
                    .values()
                    .filter(|user| user.bot && user.owner.as_deref() == Some(me.as_str()))
                    .map(|user| user.n.clone())
                    .collect();
                names.sort();
                names
            })
        })
    });
    let my_groups = Memo::new(move |_| {
        me_sv.with_value(|me| {
            ctx.state.with(|state| {
                let mut groups: Vec<(String, String, String)> = state
                    .groups
                    .values()
                    .filter(|group| group.own == *me)
                    .map(|group| (group.id.clone(), group.dn.clone(), group.k.clone()))
                    .collect();
                groups.sort_by(|a, b| a.1.cmp(&b.1));
                groups
            })
        })
    });

    let palette: [(&str, &str); 8] = [
        ("#b98cff", "Лаванда"),
        ("#a6dcff", "Лёд"),
        ("#6fe3a1", "Мята"),
        ("#ffd166", "Янтарь"),
        ("#ff6fa8", "Роза"),
        ("#ff9f5a", "Закат"),
        ("#7dffea", "Аква"),
        ("#ff5d73", "Коралл"),
    ];
    let bg_tiles: [(&str, &str); 3] = [
        ("0", "Точки"),
        ("1", "Аврора"),
        ("2", "Чистый"),
    ];

    view! {
        <div class="in st-in">
            <div class="st-ambient" aria-hidden="true">
                <i class="st-blob a"></i>
                <i class="st-blob b"></i>
                <i class="st-blob c"></i>
            </div>

            <div class="st-top">
                <div class="st-top-text">
                    <h1 class="st-title">"Настройки"</h1>
                    <p class="st-subtitle">"Стиль, приватность и память устройства"</p>
                </div>
                <span class="st-top-chip glass">{icon("spark", 15, false)}"Palagram"</span>
            </div>

            <label class="srch st-search glass">
                {icon("search", 18, false)}
                <input
                    placeholder="Поиск по настройкам"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| query.set(event_target_value(&ev))
                />
                <Show when=move || !query.get().trim().is_empty()>
                    <button
                        class="st-search-clear"
                        type="button"
                        aria-label="Очистить поиск"
                        on:click=move |_| query.set(String::new())
                    >
                        {icon("x", 14, false)}
                    </button>
                </Show>
            </label>

            <Show when=move || {
                let text = query.get();
                !text.trim().is_empty()
                    && !ALL_KEYWORDS.iter().any(|keywords| hit(&text, keywords))
            }>
                <div class="st-empty glass">
                    <span class="st-empty-ic">{icon("search", 24, false)}</span>
                    <b>"Ничего не найдено"</b>
                    <small>"Попробуйте: звук, фон, стекло, чёрный список или подарки"</small>
                    <button
                        class="st-empty-btn"
                        type="button"
                        on:click=move |_| query.set(String::new())
                    >
                        "Сбросить поиск"
                    </button>
                </div>
            </Show>

            /* ------------------------- профиль ------------------------ */
            <button
                class="st-hero glass"
                type="button"
                class:hidden=move || !query.get().trim().is_empty()
                on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))
            >
                <div class="st-hero-ava">
                    <i class="ringg st-ring"></i>
                    <i
                        class="av st-ava"
                        style=move || {
                            me_sv.with_value(|name| {
                                ctx.state.with(|state| {
                                    let user = state.users.get(name);
                                    let h = user.map(|u| u.hue).unwrap_or_else(|| hue(name));
                                    let rank = user.map(|u| u.rank).unwrap_or(0);
                                    avatar_style(h, rank, 72)
                                })
                            })
                        }
                    >
                        {move || {
                            me_sv.with_value(|name| {
                                ctx.state.with(|state| {
                                    state
                                        .display(name)
                                        .chars()
                                        .next()
                                        .unwrap_or('?')
                                        .to_uppercase()
                                        .to_string()
                                })
                            })
                        }}
                    </i>
                    <i class="st-online"></i>
                </div>
                <div class="st-hero-main">
                    <span class="st-hero-name">
                        <UserName name=me.clone() full=true/>
                    </span>
                    <span class="st-hero-sub">
                        <span class="st-nick">{move || me_sv.with_value(|name| format!("@{name}"))}</span>
                        <span class="st-hero-dot">"•"</span>
                        <span>
                            {move || {
                                me_sv.with_value(|name| {
                                    ctx.state.with(|state| {
                                        let num = state
                                            .users
                                            .get(name)
                                            .map(|user| user.num.clone())
                                            .unwrap_or_default();
                                        if num.is_empty() {
                                            "Номер не указан".to_string()
                                        } else {
                                            format!("Номер {num}")
                                        }
                                    })
                                })
                            }}
                        </span>
                    </span>
                    <span class="st-hero-bio">
                        {move || {
                            me_sv.with_value(|name| {
                                ctx.state.with(|state| {
                                    let bio = state
                                        .users
                                        .get(name)
                                        .map(|user| user.bio.trim().to_string())
                                        .unwrap_or_default();
                                    if bio.is_empty() {
                                        "Добавьте имя, био и стиль ника".to_string()
                                    } else {
                                        bio
                                    }
                                })
                            })
                        }}
                    </span>
                    <span class="st-hero-pills">
                        <span
                            class="st-pill"
                            class:on=move || {
                                me_sv.with_value(|name| {
                                    ctx.state.with(|state| {
                                        state.users.get(name).is_some_and(|user| user.prem)
                                    })
                                })
                            }
                        >
                            {icon("star", 12, true)}
                            "Premium"
                        </span>
                        <span class="st-pill">
                            {icon("user", 12, false)}
                            "Профиль"
                        </span>
                        <span class="st-pill edit">
                            {icon("pencil", 12, false)}
                            "Изменить"
                        </span>
                    </span>
                </div>
            </button>

            /* ------------------------ оформление ---------------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_LOOK)>
                {icon("paint", 14, false)}
                <span>"ОФОРМЛЕНИЕ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_LOOK)>
                <div
                    class="rw2 st-row st-style-row"
                    class:hidden=move || {
                        !hit(
                            &query.get(),
                            "стиль интерфейса вид оформление android iphone ios айфон андроид тема",
                        )
                    }
                >
                    <div class="st-row-head">
                        <span class="st-row-title">
                            <b>"Стиль интерфейса"</b>
                            <small>"Android или iPhone — меняет вид всего приложения"</small>
                        </span>
                    </div>
                    <div class="seg2 st-seg" role="group" aria-label="Стиль интерфейса">
                        <button
                            type="button"
                            class:on=move || !style_ios.get()
                            on:click=move |_| {
                                style_ios.set(false);
                                set_ui_style(false);
                            }
                        >
                            "Android"
                        </button>
                        <button
                            type="button"
                            class:on=move || style_ios.get()
                            on:click=move |_| {
                                style_ios.set(true);
                                set_ui_style(true);
                            }
                        >
                            "iPhone"
                        </button>
                    </div>
                </div>
                <div
                    class="rw2 st-row st-accent-row"
                    class:hidden=move || !hit(&query.get(), "цвет акцент тема оформление палитра")
                >
                    <div class="st-row-head">
                        <span class="st-row-title">
                            <b>"Цвет акцента"</b>
                            <small>"Кнопки, иконки и активные элементы"</small>
                        </span>
                        <em class="st-accent-code">
                            {move || ctx.state.with(|state| state.set.ac.clone())}
                        </em>
                    </div>
                    <div class="st-swatches">
                        {palette
                            .into_iter()
                            .map(|(color, name)| {
                                let color_sv = StoredValue::new(color.to_string());
                                view! {
                                    <button
                                        class="st-swatch"
                                        type="button"
                                        title=name
                                        aria-label=name
                                        style=format!("--c:{color}")
                                        class:on=move || {
                                            color_sv.with_value(|value| {
                                                ctx.state.with(|state| state.set.ac == *value)
                                            })
                                        }
                                        on:click=move |_| {
                                            ctx.state.update(|state| {
                                                state.set.ac = color_sv.get_value();
                                            });
                                        }
                                    >
                                        {icon("check", 14, false)}
                                    </button>
                                }
                            })
                            .collect_view()}
                        <label class="st-swatch st-swatch-custom" title="Свой цвет">
                            <input
                                type="color"
                                aria-label="Свой цвет акцента"
                                prop:value=move || ctx.state.with(|state| state.set.ac.clone())
                                on:input=move |ev| {
                                    let value = event_target_value(&ev);
                                    if !value.is_empty() {
                                        ctx.state.update(|state| state.set.ac = value);
                                    }
                                }
                            />
                            {icon("plus", 15, false)}
                        </label>
                    </div>
                </div>

                <GlassSlider
                    key="bl"
                    min=8
                    max=50
                    unit="px"
                    label="Сила стекла".to_string()
                    desc="Размытие панелей и карточек".to_string()
                    keywords="стекло размытие blur сила эффект"
                    query=query
                />
                <GlassSlider
                    key="fs"
                    min=13
                    max=19
                    unit="px"
                    label="Размер текста".to_string()
                    desc="Масштаб интерфейса".to_string()
                    keywords="текст шрифт размер масштаб"
                    query=query
                />

                <div
                    class="rw2 st-row st-bg-row"
                    class:hidden=move || !hit(&query.get(), "фон чата обои рисунок точки аврора чистый")
                >
                    <div class="st-row-head">
                        <span class="st-row-title">
                            <b>"Фон чата"</b>
                            <small>"Рисунок за сообщениями"</small>
                        </span>
                    </div>
                    <div class="st-bg-grid">
                        {bg_tiles
                            .into_iter()
                            .enumerate()
                            .map(|(index, (_, label))| {
                                let index = index as u8;
                                view! {
                                    <button
                                        class="st-bgtile"
                                        type="button"
                                        class:on=move || ctx.state.with(|state| state.set.bg) == index
                                        on:click=move |_| ctx.state.update(|state| state.set.bg = index)
                                    >
                                        <span class=format!("st-bg-prev bg-{index}")></span>
                                        <b>{label}</b>
                                        <i class="st-bgtile-check">{icon("check", 12, false)}</i>
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                </div>

                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "шрифт ника имя профиль редактор")
                    on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))
                >
                    <i class="ri st-ri" style="--c:#ff6fa8">{icon("pencil", 18, false)}</i>
                    <span>"Шрифт ника"<small>"Меняется в редакторе профиля"</small></span>
                    <i class="st-arrow">{icon("back", 15, false)}</i>
                </button>
            </div>

            <div class="st-preview glass" class:hidden=move || !hit(&query.get(), KW_LOOK)>
                <div class="st-prev-head">
                    <span class="st-prev-title">
                        {icon("eye", 15, false)}
                        <b>"Живой предпросмотр"</b>
                    </span>
                    <span class="st-prev-live">
                        <i class="st-live-dot"></i>
                        "Обновляется сразу"
                    </span>
                </div>
                <div
                    class=move || {
                        format!(
                            "st-prev-chat st-prev-bg-{}",
                            ctx.state.with(|state| state.set.bg.min(2))
                        )
                    }
                >
                    <div class="st-prev-bubble in">"Как тебе новый стеклянный стиль?"<small>"12:40"</small></div>
                    <div class="st-prev-bubble out">"Стекло и акцент — огонь 🔥"<small>"12:41 ✓✓"</small></div>
                </div>
                <div class="st-prev-chips">
                    <span class="st-prev-chip">
                        <i class="st-chip-dot"></i>
                        {move || ctx.state.with(|state| state.set.ac.clone())}
                    </span>
                    <span class="st-prev-chip">
                        {move || format!("Стекло {} px", ctx.state.with(|state| state.set.bl))}
                    </span>
                    <span class="st-prev-chip">
                        {move || format!("Текст {} px", ctx.state.with(|state| state.set.fs))}
                    </span>
                </div>
            </div>

            /* ---------------------- конфиденциальность ---------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_PRIVACY)>
                {icon("shield", 14, false)}
                <span>"КОНФИДЕНЦИАЛЬНОСТЬ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_PRIVACY)>
                <PrivacyRow
                    key="wr"
                    color="#0a84ff"
                    icon_name="chat"
                    title="Кто может мне писать".to_string()
                    desc="Личные сообщения".to_string()
                    keywords="сообщения писать личные"
                    query=query
                />
                <PrivacyRow
                    key="fw"
                    color="#ff9f0a"
                    icon_name="fwd"
                    title="Пересылка сообщений".to_string()
                    desc="Можно ли пересылать мои сообщения".to_string()
                    keywords="пересылка переслать сообщения"
                    query=query
                />
                <PrivacyRow
                    key="ls"
                    color="#30d158"
                    icon_name="eye"
                    title="Был(а) в сети".to_string()
                    desc="Кто видит мой статус".to_string()
                    keywords="статус онлайн был в сети видимость"
                    query=query
                />
                <PrivacyRow
                    key="gr"
                    color="#bf5af2"
                    icon_name="users"
                    title="Приглашения в группы".to_string()
                    desc="Кто может добавлять меня".to_string()
                    keywords="приглашения группы добавлять"
                    query=query
                />
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "чёрный черный список блокировка заблокированные")
                    on:click=move |_| ctx.modal.set(Some(Modal::Blacklist))
                >
                    <i class="ri st-ri" style="--c:#ff453a">{icon("block", 18, false)}</i>
                    <span>
                        "Чёрный список"
                        <small>
                            {move || {
                                me_sv.with_value(|name| {
                                    ctx.state.with(|state| {
                                        let count = state
                                            .users
                                            .get(name)
                                            .map(|user| user.blk.len())
                                            .unwrap_or(0);
                                        if count == 0 {
                                            "Пусто".to_string()
                                        } else {
                                            format!(
                                                "{} {}",
                                                count,
                                                plural(count, "пользователь", "пользователя", "пользователей")
                                            )
                                        }
                                    })
                                })
                            }}
                        </small>
                    </span>
                    <i class="st-arrow">{icon("back", 15, false)}</i>
                </button>
            </div>

            /* -------------------------- безопасность ------------------ */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_SECURITY)>
                {icon("lock", 14, false)}
                <span>"БЕЗОПАСНОСТЬ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_SECURITY)>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "код пароль блокировка вход")
                    on:click=move |_| show_toast(ctx, "Код-пароль появится в следующем обновлении")
                >
                    <i class="ri st-ri" style="--c:#5e5ce6">{icon("lock", 18, false)}</i>
                    <span>
                        "Код-пароль"
                        <small>
                            {move || {
                                me_sv.with_value(|name| {
                                    ctx.state.with(|state| {
                                        state
                                            .users
                                            .get(name)
                                            .is_some_and(|user| !user.lock.is_empty())
                                    })
                                })
                                .then_some("Включён")
                                .unwrap_or("Выключен")
                            }}
                        </small>
                    </span>
                </button>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "сменить код доступа пароль вход")
                    on:click=move |_| ctx.modal.set(Some(Modal::ChangeCode))
                >
                    <i class="ri st-ri" style="--c:#34c759">{icon("key", 18, false)}</i>
                    <span>"Сменить код доступа"<small>"Пароль для входа в аккаунт"</small></span>
                    <i class="st-arrow">{icon("back", 15, false)}</i>
                </button>
                <SettingToggle
                    key="alk"
                    color="#0a84ff"
                    icon_name="lock"
                    title="Блокировать при сворачивании".to_string()
                    desc="Требовать код после выхода из приложения".to_string()
                    keywords="блокировать сворачивание приложение код"
                    query=query
                />
                <SettingToggle
                    key="shd"
                    color="#8e8e93"
                    icon_name="eye"
                    title="Скрывать экран при сворачивании".to_string()
                    desc="Размытие в списке приложений".to_string()
                    keywords="скрывать экран сворачивание размытие"
                    query=query
                />
                <SettingToggle
                    key="hpv"
                    color="#ff9f0a"
                    icon_name="chat"
                    title="Скрывать текст в списке чатов".to_string()
                    desc="Вместо превью — «Новое сообщение»".to_string()
                    keywords="скрывать текст превью список чатов"
                    query=query
                />
            </div>

            /* ---------------------------- чаты ------------------------ */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_CHATS)>
                {icon("chat", 14, false)}
                <span>"ЧАТЫ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_CHATS)>
                <SettingToggle
                    key="snd"
                    color="#30d158"
                    icon_name="bell"
                    title="Звуки".to_string()
                    desc="Сигнал при отправке и входящих".to_string()
                    keywords="звуки сигнал входящие уведомления"
                    query=query
                />
                <SettingToggle
                    key="vib"
                    color="#5e5ce6"
                    icon_name="vibrate"
                    title="Вибрация".to_string()
                    desc="Отклик на свайпы и ответы".to_string()
                    keywords="вибрация свайпы ответы отклик"
                    query=query
                />
                <SettingToggle
                    key="fx"
                    color="#ff375f"
                    icon_name="spark"
                    title="Эффекты стикеров".to_string()
                    desc="Частицы и волны при отправке стикера".to_string()
                    keywords="эффекты стикеры частицы волны"
                    query=query
                />
                <SettingToggle
                    key="s3d"
                    color="#bf5af2"
                    icon_name="star"
                    title="3D-вращение стикеров".to_string()
                    desc="Стикеры качаются в объёме".to_string()
                    keywords="3d вращение стикеры объём"
                    query=query
                />
                <SettingToggle
                    key="cpt"
                    color="#0a84ff"
                    icon_name="feed"
                    title="Компактные сообщения".to_string()
                    desc="Меньше отступов в чатах".to_string()
                    keywords="компактные сообщения отступы"
                    query=query
                />
                <SettingToggle
                    key="lite"
                    color="#ff9f0a"
                    icon_name="zap"
                    title="Лёгкий режим".to_string()
                    desc="Без размытия и анимаций — максимум скорости".to_string()
                    keywords="лёгкий легкий режим размытие анимации скорость"
                    query=query
                />
            </div>

            /* ---------------------- память и данные ------------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_MEDIA)>
                {icon("database", 14, false)}
                <span>"ПАМЯТЬ И ДАННЫЕ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_MEDIA)>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "очистить кэш медиа память данные фото видео файлы хранилище")
                    on:click=move |_| ctx.modal.set(Some(Modal::ConfirmClearMedia))
                >
                    <i class="ri st-ri" style="--c:#ff9f0a">{icon("database", 18, false)}</i>
                    <span>
                        "Очистить медиакэш"
                        <small>"Фото, видео, кружки, голосовые и файлы в локальном хранилище"</small>
                    </span>
                    <i class="st-arrow">{icon("back", 15, false)}</i>
                </button>
            </div>

            /* ------------------- группы, каналы и боты ---------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_GROUPS)>
                {icon("users", 14, false)}
                <span>"ГРУППЫ, КАНАЛЫ И БОТЫ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_GROUPS)>
                <button
                    class="rw st-row"
                    type="button"
                    on:click=move |_| ctx.modal.set(Some(Modal::NewGroup("g".into())))
                >
                    <i class="ri st-ri" style="--c:#0a84ff">{icon("users", 18, false)}</i>
                    <span>"Новая группа"<small>"Общий чат с участниками"</small></span>
                </button>
                <button
                    class="rw st-row"
                    type="button"
                    on:click=move |_| ctx.modal.set(Some(Modal::NewGroup("c".into())))
                >
                    <i class="ri st-ri" style="--c:#ff9f0a">{icon("mega", 18, false)}</i>
                    <span>"Новый канал"<small>"Публикует только владелец"</small></span>
                </button>
                <button class="rw st-row" type="button" on:click=move |_| open_chat(ctx, &ROBOT)>
                    <i class="ri st-ri" style="--c:#7dffea">{icon("bot", 18, false)}</i>
                    <span>"Palagram Robots"<small>"Создать бота — /newbot"</small></span>
                </button>
                {move || {
                    owners_bots
                        .get()
                        .into_iter()
                        .map(|name| {
                            let open_name = name.clone();
                            view! {
                                <button
                                    class="rw st-row st-dyn-row"
                                    type="button"
                                    on:click=move |_| open_chat(ctx, &open_name)
                                >
                                    <i class="ri st-ri" style="--c:#64d2ff">{icon("bot", 18, false)}</i>
                                    <span>"@"{name}<small>"Мой бот"</small></span>
                                </button>
                            }
                        })
                        .collect_view()
                }}
                {move || {
                    my_groups
                        .get()
                        .into_iter()
                        .map(|(id, name, kind)| {
                            let open_id = id.clone();
                            let icon_name = if kind == "c" { "mega" } else { "users" };
                            let sub = if kind == "c" { "Мой канал" } else { "Моя группа" };
                            let tint = if kind == "c" { "#ff9f0a" } else { "#8e8e93" };
                            view! {
                                <button
                                    class="rw st-row st-dyn-row"
                                    type="button"
                                    on:click=move |_| open_chat(ctx, &open_id)
                                >
                                    <i class="ri st-ri" style=format!("--c:{tint}")>{icon(icon_name, 18, false)}</i>
                                    <span>{name}<small>{sub}</small></span>
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>

            /* -------------------------- premium ----------------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_PREMIUM)>
                {icon("star", 14, false)}
                <span>"PALAGRAM PREMIUM"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_PREMIUM)>
                <PremiumSettingsCard me=me_sv.get_value()/>
            </div>

            /* -------------------------- подарки ----------------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_GIFTS)>
                {icon("heart", 14, false)}
                <span>"ПОДАРКИ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_GIFTS)>
                <button
                    class="rw st-row"
                    type="button"
                    on:click=move |_| ctx.modal.set(Some(Modal::Gifts))
                >
                    <i class="ri st-ri" style="--c:#ffd166">{icon("heart", 18, false)}</i>
                    <span>
                        "Мои подарки"
                        <small>
                            {move || {
                                let count = ctx.state.with(|state| state.my_gifts.len());
                                if count == 0 {
                                    "Маркет подарков — покупка за граммы".to_string()
                                } else {
                                    format!(
                                        "{} {}",
                                        count,
                                        plural(count, "подарок", "подарка", "подарков")
                                    )
                                }
                            }}
                        </small>
                    </span>
                    <i class="st-arrow">{icon("back", 15, false)}</i>
                </button>
            </div>

            /* -------------------------- аккаунт ----------------------- */
            <div class="st-cap" class:hidden=move || !hit(&query.get(), KW_ACCOUNT)>
                {icon("user", 14, false)}
                <span>"АККАУНТ"</span>
            </div>
            <div class="st-card glass" class:hidden=move || !hit(&query.get(), KW_ACCOUNT)>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "редактировать профиль имя био ник")
                    on:click=move |_| ctx.modal.set(Some(Modal::EditProfile))
                >
                    <i class="ri st-ri" style="--c:#64d2ff">{icon("pencil", 18, false)}</i>
                    <span>"Редактировать профиль"<small>"Имя, био и шрифт ника"</small></span>
                </button>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "удалить мои переписки история чаты")
                    on:click=move |_| ctx.modal.set(Some(Modal::ConfirmClearChats))
                >
                    <i class="ri st-ri" style="--c:#8e8e93">{icon("trash", 18, false)}</i>
                    <span>"Удалить мои переписки"<small>"Очистить личные чаты на устройстве"</small></span>
                </button>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "скопировать данные резервная копия json")
                    on:click=move |_| {
                        copy_text(&ctx.state.with(|state| serde_json::to_string(state).unwrap_or_default()));
                        show_toast(ctx, "Данные скопированы");
                    }
                >
                    <i class="ri st-ri" style="--c:#34c759">{icon("copy", 18, false)}</i>
                    <span>"Скопировать мои данные"<small>"JSON-копия профиля и чатов"</small></span>
                </button>
                <button
                    class="rw st-row"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "выйти logout аккаунт")
                    on:click=move |_| {
                        crate::firebase::clear_login();
                        storage::clear_profile();
                        storage::save_me(None);
                        ctx.me.set(None);
                        ctx.page.set(1);
                        ctx.open_chat.set(None);
                    }
                >
                    <i class="ri st-ri" style="--c:#ff9f0a">{icon("key", 18, false)}</i>
                    <span>"Выйти"<small>"Завершить сеанс на устройстве"</small></span>
                </button>
                <button
                    class="rw st-row dg"
                    type="button"
                    class:hidden=move || !hit(&query.get(), "удалить аккаунт навсегда")
                    on:click=move |_| ctx.modal.set(Some(Modal::ConfirmDeleteAccount))
                >
                    <i class="ri st-ri" style="--c:#ff453a">{icon("x", 18, false)}</i>
                    <span>"Удалить аккаунт"<small>"Без возможности восстановления"</small></span>
                </button>
            </div>

            /* -------------------------- о приложении ------------------ */
            <div class="st-foot glass" class:hidden=move || !hit(&query.get(), KW_ABOUT)>
                <i class="st-foot-ic">{icon("spark", 18, false)}</i>
                <span>
                    <b>
                        {move || {
                            if style_ios.get() {
                                "Palagram для iPhone"
                            } else {
                                "Palagram для Android"
                            }
                        }}
                    </b>
                    <small>"Локальные чаты и медиа хранятся только на этом устройстве"</small>
                </span>
                <em>"Rust · WASM"</em>
            </div>
            <div class="st-bottom-space"></div>
        </div>
    }
}
