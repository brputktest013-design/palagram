//! Чёрный список: просмотр, добавление и разблокировка пользователей.

use super::*;

#[component]
pub fn BlacklistModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let query = RwSignal::new(String::new());
    let me = ctx.me.get_untracked().unwrap_or_default();

    let add_user = Callback::new({
        let me = me.clone();
        move |name: String| {
            let me = me.clone();
            let name_for_update = name.clone();
            ctx.state.update(|state| {
                if let Some(user) = state.users.get_mut(&me) {
                    if !user.blk.iter().any(|item| item == &name_for_update) {
                        user.blk.push(name_for_update.clone());
                    }
                    user.seen = now_ms();
                }
            });
            show_toast(ctx, format!("@{name} добавлен в чёрный список"));
        }
    });
    let remove_user = Callback::new({
        let me = me.clone();
        move |name: String| {
            let me = me.clone();
            let target = name.clone();
            ctx.state.update(|state| {
                if let Some(user) = state.users.get_mut(&me) {
                    user.blk.retain(|item| item != &target);
                    user.seen = now_ms();
                }
            });
            show_toast(ctx, format!("@{name} разблокирован"));
        }
    });
    let me_blocked = me.clone();
    let me_candidates = me.clone();

    view! {
        <div class="mp blk-modal">
            <ModalHead title="Чёрный список"/>
            <p class="mut2 blk-note">
                "Заблокированные пользователи не смогут писать вам и добавлять в группы."
            </p>

            <div class="blk-list">
                {move || {
                    let state = ctx.state.get();
                    let blocked = state
                        .users
                        .get(&me_blocked)
                        .map(|user| user.blk.clone())
                        .unwrap_or_default();
                    if blocked.is_empty() {
                        return view! {
                            <div class="blk-empty">
                                {icon("shield", 26, false)}
                                <b>"Чёрный список пуст"</b>
                                <span>"Добавьте пользователя по нику ниже."</span>
                            </div>
                        }
                        .into_any();
                    }
                    blocked
                        .into_iter()
                        .map(|name| {
                            let display = state.display(&name);
                            let handle = name.clone();
                            let avatar_name = name.clone();
                            let target = name.clone();
                            let remove = remove_user;
                            view! {
                                <div class="blk-row">
                                    <Ava name=avatar_name size=40/>
                                    <div class="blk-meta">
                                        <b>{display}</b>
                                        <small>"@"{handle}</small>
                                    </div>
                                    <button
                                        class="chip blk-btn"
                                        type="button"
                                        on:click=move |_| remove.run(target.clone())
                                    >
                                        "Разблокировать"
                                    </button>
                                </div>
                            }
                            .into_any()
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>

            <label class="srch blk-search">
                {icon("search", 18, false)}
                <input
                    placeholder="Найти пользователя по нику или имени"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| query.set(event_target_value(&ev))
                />
                <Show when=move || !query.get().is_empty()>
                    <button
                        class="blk-clear"
                        type="button"
                        aria-label="Очистить поиск"
                        on:click=move |_| query.set(String::new())
                    >
                        {icon("x", 14, false)}
                    </button>
                </Show>
            </label>

            <div class="blk-candidates">
                {move || {
                    let state = ctx.state.get();
                    let search = query
                        .get()
                        .trim()
                        .to_lowercase()
                        .trim_start_matches('@')
                        .to_string();
                    let blocked = state
                        .users
                        .get(&me_candidates)
                        .map(|user| user.blk.clone())
                        .unwrap_or_default();
                    let mut rows: Vec<(String, String)> = state
                        .users
                        .values()
                        .filter(|user| {
                            user.n != me_candidates
                                && !user.bot
                                && !user.sys
                                && !user.del
                                && !blocked.contains(&user.n)
                        })
                        .filter(|user| {
                            search.is_empty()
                                || user.n.to_lowercase().contains(&search)
                                || user.dn.to_lowercase().contains(&search)
                        })
                        .map(|user| {
                            let display = if user.dn.trim().is_empty() {
                                user.n.clone()
                            } else {
                                user.dn.clone()
                            };
                            (user.n.clone(), display)
                        })
                        .collect();
                    rows.sort_by(|a, b| a.0.cmp(&b.0));
                    if rows.is_empty() {
                        let message = if search.is_empty() {
                            "Нет доступных пользователей для добавления."
                        } else {
                            "Никого не найдено."
                        };
                        return view! { <p class="mut2 blk-none">{message}</p> }.into_any();
                    }
                    rows.into_iter()
                        .take(40)
                        .map(|(name, display)| {
                            let handle = name.clone();
                            let avatar_name = name.clone();
                            let target = name.clone();
                            let add = add_user;
                            view! {
                                <div class="blk-row">
                                    <Ava name=avatar_name size=36/>
                                    <div class="blk-meta">
                                        <b>{display}</b>
                                        <small>"@"{handle}</small>
                                    </div>
                                    <button
                                        class="chip blk-btn danger"
                                        type="button"
                                        on:click=move |_| add.run(target.clone())
                                    >
                                        "Заблокировать"
                                    </button>
                                </div>
                            }
                            .into_any()
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
        </div>
    }
}
