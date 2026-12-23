//! Экран чата с ответами и вложениями. Разметка и стили сообщений,
//! шапки и панели ввода сохраняют исходный вид Palagram.

use super::chat_circle::CircleRecorder;
use super::chat_media::message_view;
use super::chat_common::{
    approx_data_size, clean_file_name, files_from_input, message_preview_text,
};
use super::*;
use crate::media;
use leptos::html;
use leptos::task::spawn_local;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use send_wrapper::SendWrapper;
use web_sys::File;

type SharedRec = SendWrapper<Rc<RefCell<Option<media::Recording>>>>;
type SharedGen = SendWrapper<Rc<Cell<u32>>>;

/* ------------------------ голосовые сообщения ----------------------- */

fn start_voice_recording(
    ctx: Ctx,
    rec_slot: SharedRec,
    rec_state: RwSignal<u8>,
    rec_secs: RwSignal<u32>,
    rec_gen: SharedGen,
) {
    if rec_state.get_untracked() != 0 {
        return;
    }
    let generation = rec_gen.get().wrapping_add(1);
    rec_gen.set(generation);
    rec_state.set(1);
    rec_secs.set(0);
    let stream_slot = rec_slot.clone();
    let stream_gen = rec_gen.clone();
    spawn_local(async move {
        match media::microphone_stream().await {
            Ok(stream) => {
                if stream_gen.get() != generation || rec_state.get_untracked() != 1 {
                    media::stop_stream(&stream);
                    return;
                }
                match media::start_recording(&stream, false) {
                    Ok(recording) => {
                        if stream_gen.get() != generation || rec_state.get_untracked() != 1 {
                            recording.cancel();
                            return;
                        }
                        *stream_slot.borrow_mut() = Some(recording);
                        rec_state.set(2);
                    }
                    Err(error) => {
                        media::stop_stream(&stream);
                        if stream_gen.get() == generation {
                            rec_state.set(0);
                            show_toast(ctx, error);
                        }
                    }
                }
            }
            Err(error) => {
                if stream_gen.get() == generation && rec_state.get_untracked() == 1 {
                    rec_state.set(0);
                    show_toast(ctx, error);
                }
            }
        }
    });
    let timer_gen = generation;
    let timer_slot = rec_slot;
    let timer_state_gen = rec_gen;
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(1000).await;
            if timer_state_gen.get() != timer_gen || rec_state.get_untracked() != 2 {
                break;
            }
            if timer_slot.borrow().is_none() {
                break;
            }
            rec_secs.update(|value| *value += 1);
        }
    });
}

fn stop_voice_recording(
    ctx: Ctx,
    chat: String,
    rec_slot: SharedRec,
    rec_state: RwSignal<u8>,
    rec_secs: RwSignal<u32>,
    rec_gen: SharedGen,
) {
    if rec_state.get_untracked() != 2 {
        return;
    }
    rec_gen.set(rec_gen.get().wrapping_add(1));
    rec_state.set(3);
    let duration = rec_secs.get_untracked().max(1) as f64;
    let Some(recording) = rec_slot.borrow_mut().take() else {
        rec_state.set(0);
        return;
    };
    spawn_local(async move {
        match recording.stop().await {
            Ok(recorded) => {
                let id = format!("m{}", nid());
                match media::save_data(&id, &recorded.data_url).await {
                    Ok(()) => {
                        media::cache_put(&id, &recorded.data_url);
                        let ext = if recorded.mime.contains("mp4") {
                            "m4a"
                        } else if recorded.mime.contains("ogg") {
                            "ogg"
                        } else {
                            "webm"
                        };
                        let item = Media {
                            k: "voice".into(),
                            id,
                            n: format!("voice.{ext}"),
                            m: recorded.mime,
                            sz: recorded.size,
                            d: duration,
                            w: 0,
                            h: 0,
                        };
                        let _ = send_message_full(ctx, &chat, "", None, Some(item));
                    }
                    Err(error) => show_toast(ctx, error),
                }
            }
            Err(error) => show_toast(ctx, error),
        }
        rec_state.set(0);
        rec_secs.set(0);
    });
}

fn cancel_voice_recording(
    rec_slot: SharedRec,
    rec_state: RwSignal<u8>,
    rec_secs: RwSignal<u32>,
    rec_gen: SharedGen,
) {
    rec_gen.set(rec_gen.get().wrapping_add(1));
    if let Some(recording) = rec_slot.borrow_mut().take() {
        recording.cancel();
    }
    rec_state.set(0);
    rec_secs.set(0);
}

async fn attach_single_file(
    kind: &'static str,
    file: File,
) -> Result<Media, String> {
    let fallback = if kind == "video" { "video.webm" } else { "file" };
    let name = clean_file_name(file.name(), fallback);
    let mime = file.type_();
    let size = file.size() as u64;
    let data = if kind == "video" {
        media::prepare_video(&file).await?
    } else {
        media::prepare_file(&file).await?
    };
    let id = format!("m{}", nid());
    media::save_data(&id, &data).await?;
    media::cache_put(&id, &data);
    let fallback_mime = if kind == "video" {
        "video/webm"
    } else {
        "application/octet-stream"
    };
    Ok(Media {
        k: kind.into(),
        id,
        n: name,
        m: if mime.is_empty() {
            fallback_mime.into()
        } else {
            mime
        },
        sz: size,
        d: 0.0,
        w: 0,
        h: 0,
    })
}

fn chat_can_post(ctx: Ctx, chat: &str, me: &str) -> bool {
    ctx.state.with(|state| {
        state
            .groups
            .get(chat)
            .map(|group| group.can_post(me))
            .unwrap_or(true)
    })
}

/* ------------------------------- ChatView --------------------------- */

#[component]
pub fn ChatView(name: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let draft = RwSignal::new(String::new());
    let emoji = RwSignal::new(false);
    let reply_to = RwSignal::new(None::<u64>);
    let attach_open = RwSignal::new(false);
    let uploading = RwSignal::new(None::<String>);
    let circle_open = RwSignal::new(false);
    let rec_state = RwSignal::new(0u8);
    let rec_secs = RwSignal::new(0u32);
    let rec_slot: SharedRec = SendWrapper::new(Rc::new(RefCell::new(None)));
    let rec_gen: SharedGen = SendWrapper::new(Rc::new(Cell::new(0u32)));
    let photo_input = NodeRef::<html::Input>::new();
    let video_input = NodeRef::<html::Input>::new();
    let file_input = NodeRef::<html::Input>::new();
    let scroller = NodeRef::<html::Div>::new();
    let me = ctx.me.get_untracked().unwrap_or_default();
    let chat = name.clone();
    let header_name = name.clone();
    let status_name = name.clone();
    let chat_base = name.clone();
    let greeting_chat = name.clone();
    let header_menu = name.clone();
    let back_chat = name.clone();
    let reply_chat = name.clone();

    {
        let rec_slot = rec_slot.clone();
        let rec_gen = rec_gen.clone();
        on_cleanup(move || {
            rec_gen.set(rec_gen.get().wrapping_add(1));
            if let Some(recording) = rec_slot.borrow_mut().take() {
                recording.cancel();
            }
        });
    }

    let back_id = register_back_handler(BackLayer::Chat, move || {
        if circle_open.get_untracked() {
            circle_open.set(false);
            return true;
        }
        if attach_open.get_untracked() {
            attach_open.set(false);
            return true;
        }
        if emoji.get_untracked() {
            emoji.set(false);
            return true;
        }
        if reply_to.get_untracked().is_some() {
            reply_to.set(None);
            return true;
        }
        false
    });
    on_cleanup(move || unregister_back_handler(back_id));

    let message_count = {
        let me = me.clone();
        let chat = chat.clone();
        move || ctx.state.with(|state| state.messages(&me, &chat).len())
    };

    let scroll_me = me.clone();
    let scroll_chat = chat.clone();
    let first_scroll = Cell::new(true);
    let last_scrolled_id = Cell::new(0u64);
    Effect::new(move |_| {
        let _ = message_count();
        let node = scroller;
        let first = first_scroll.replace(false);
        let last_id = ctx.state.with(|state| {
            state
                .messages(&scroll_me, &scroll_chat)
                .last()
                .map(|message| message.id)
                .unwrap_or(0)
        });
        let own_last = ctx.state.with(|state| {
            state
                .messages(&scroll_me, &scroll_chat)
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

    let send_now = Callback::new({
        let chat = chat_base.clone();
        move |_| {
            if uploading.get_untracked().is_some() || rec_state.get_untracked() != 0 {
                return;
            }
            let value = draft.get_untracked();
            if value.trim().is_empty() {
                return;
            }
            let reply = reply_to.get_untracked();
            if send_message_full(ctx, &chat, &value, reply, None) {
                draft.set(String::new());
                reply_to.set(None);
            }
        }
    });
    let send_click = send_now;
    let send_key = send_now;

    let start_voice = Callback::new({
        let slot = rec_slot.clone();
        let generation = rec_gen.clone();
        move |_| {
            start_voice_recording(
                ctx,
                slot.clone(),
                rec_state,
                rec_secs,
                generation.clone(),
            )
        }
    });
    let start_voice_click = start_voice;

    let stop_voice = Callback::new({
        let chat = chat_base.clone();
        let slot = rec_slot.clone();
        let generation = rec_gen.clone();
        move |_| {
            stop_voice_recording(
                ctx,
                chat.clone(),
                slot.clone(),
                rec_state,
                rec_secs,
                generation.clone(),
            )
        }
    });
    let stop_voice_click = stop_voice;

    let cancel_voice = Callback::new({
        let slot = rec_slot.clone();
        let generation = rec_gen.clone();
        move |_| {
            cancel_voice_recording(slot.clone(), rec_state, rec_secs, generation.clone())
        }
    });
    let cancel_voice_click = cancel_voice;

    let subtitle = {
        let chat = status_name.clone();
        let me = me.clone();
        move || {
            if chat == me {
                return "Заметки для себя".to_string();
            }
            ctx.state.with(|state| {
                if let Some(group) = state.groups.get(&chat) {
                    return plural(
                        group.m.len(),
                        if group.k == "c" { "подписчик" } else { "участник" },
                        if group.k == "c" { "подписчика" } else { "участника" },
                        if group.k == "c" { "подписчиков" } else { "участников" },
                    );
                }
                if let Some(user) = state.users.get(&chat) {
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

    // Выбор файлов из скрытых input[type=file].
    let photo_chat = name.clone();
    let on_photo_change = move |_ev: web_sys::Event| {
        let files = files_from_input(photo_input);
        if files.is_empty() {
            return;
        }
        attach_open.set(false);
        let chat = photo_chat.clone();
        spawn_local(async move {
            uploading.set(Some("Обработка фото…".into()));
            let mut first = true;
            let mut sent = false;
            for file in files {
                let name = clean_file_name(file.name(), "photo.jpg");
                uploading.set(Some(format!("Обработка фото · {name}")));
                let original_mime = file.type_();
                let original_size = file.size();
                match media::prepare_photo(&file).await {
                    Ok(prepared) => {
                        let id = format!("m{}", nid());
                        if let Err(error) = media::save_data(&id, &prepared.data_url).await {
                            show_toast(ctx, error);
                            continue;
                        }
                        media::cache_put(&id, &prepared.data_url);
                        let mime = if original_mime == "image/gif" && original_size < 2_500_000.0 {
                            "image/gif".to_string()
                        } else {
                            "image/jpeg".to_string()
                        };
                        let item = Media {
                            k: "photo".into(),
                            id,
                            n: name,
                            m: mime,
                            sz: approx_data_size(&prepared.data_url),
                            d: 0.0,
                            w: prepared.w,
                            h: prepared.h,
                        };
                        let caption = if first { draft.get_untracked() } else { String::new() };
                        let reply = if first { reply_to.get_untracked() } else { None };
                        if send_message_full(ctx, &chat, &caption, reply, Some(item)) {
                            first = false;
                            sent = true;
                        }
                    }
                    Err(error) => show_toast(ctx, error),
                }
            }
            if sent {
                draft.set(String::new());
                reply_to.set(None);
            }
            uploading.set(None);
        });
    };
    let video_chat = name.clone();
    let on_video_change = move |_ev: web_sys::Event| {
        let files = files_from_input(video_input);
        let Some(file) = files.into_iter().next() else {
            return;
        };
        attach_open.set(false);
        let chat = video_chat.clone();
        spawn_local(async move {
            uploading.set(Some("Обработка видео…".into()));
            match attach_single_file("video", file).await {
                Ok(item) => {
                    let caption = draft.get_untracked();
                    let reply = reply_to.get_untracked();
                    if send_message_full(ctx, &chat, &caption, reply, Some(item)) {
                        draft.set(String::new());
                        reply_to.set(None);
                    }
                }
                Err(error) => show_toast(ctx, error),
            }
            uploading.set(None);
        });
    };
    let file_chat = name.clone();
    let on_file_change = move |_ev: web_sys::Event| {
        let files = files_from_input(file_input);
        let Some(file) = files.into_iter().next() else {
            return;
        };
        attach_open.set(false);
        let chat = file_chat.clone();
        spawn_local(async move {
            uploading.set(Some("Обработка файла…".into()));
            match attach_single_file("file", file).await {
                Ok(item) => {
                    let caption = draft.get_untracked();
                    let reply = reply_to.get_untracked();
                    if send_message_full(ctx, &chat, &caption, reply, Some(item)) {
                        draft.set(String::new());
                        reply_to.set(None);
                    }
                }
                Err(error) => show_toast(ctx, error),
            }
            uploading.set(None);
        });
    };

    let circle_chat = name.clone();
    let circle_sent = Callback::new(move |item: Media| {
        let _ = send_message_full(ctx, &circle_chat, "", None, Some(item));
    });
    let circle_closed = Callback::new(move |_| circle_open.set(false));

    let reply_preview = Memo::new(move |_| {
        let id = reply_to.get()?;
        let me_now = ctx.me.get().unwrap_or_default();
        let found = ctx.state.with(|state| {
            state
                .messages(&me_now, &reply_chat)
                .iter()
                .find(|message| message.id == id)
                .cloned()
        });
        let (label, preview) = match found {
            Some(message) => {
                let name = if message.f == me_now {
                    "Вы".to_string()
                } else {
                    ctx.state.with(|state| state.display(&message.f))
                };
                (format!("Ответ · {name}"), message_preview_text(&message))
            }
            None => ("Ответ".to_string(), "Сообщение недоступно".to_string()),
        };
        Some((label, preview))
    });

    let header_me = me.clone();
    let header_chat = name.clone();
    let greeting_me = me.clone();
    let greeting_thread = chat.clone();
    let can_post_cw = {
        let chat = name.clone();
        let me = me.clone();
        move || chat_can_post(ctx, &chat, &me)
    };
    let can_post_rec = {
        let chat = name.clone();
        let me = me.clone();
        move || chat_can_post(ctx, &chat, &me)
    };
    let can_post_ro = {
        let chat = name.clone();
        let me = me.clone();
        move || chat_can_post(ctx, &chat, &me)
    };

    view! {
        <section
            id="chat"
            class="open"
            attr:data-bg=move || ctx.state.with(|state| state.set.bg.to_string())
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
                        if header_chat != header_me {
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
                                ctx.state.with(|state| state.display(&name))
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
                        let list = ctx.state.with(|state| state.messages(&me_now, &chat).to_vec());
                        if list.is_empty() {
                            let _ = &greeting_me;
                            let _ = &greeting_thread;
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
                                .map(|message| message_view(ctx, &me_now, &chat, message, reply_to))
                                .collect_view()
                                .into_any()
                        }
                    }}
                </div>
            </div>

            <div class="cwrap">
                <Show when=move || attach_open.get()>
                    <div class="attach-back" on:click=move |_| attach_open.set(false)></div>
                    <div class="attach-glass glass">
                        <button
                            class="attach-item"
                            type="button"
                            on:click=move |_| {
                                attach_open.set(false);
                                if let Some(input) = photo_input.get() {
                                    input.click();
                                }
                            }
                        >
                            <i class="attach-ic photo">{icon("photo", 22, false)}</i>
                            <span>"Фото"</span>
                        </button>
                        <button
                            class="attach-item"
                            type="button"
                            on:click=move |_| {
                                attach_open.set(false);
                                if let Some(input) = video_input.get() {
                                    input.click();
                                }
                            }
                        >
                            <i class="attach-ic video">{icon("video", 22, false)}</i>
                            <span>"Видео"</span>
                        </button>
                        <button
                            class="attach-item"
                            type="button"
                            on:click=move |_| {
                                attach_open.set(false);
                                circle_open.set(true);
                            }
                        >
                            <i class="attach-ic circle">{icon("circle", 22, false)}</i>
                            <span>"Кружок"</span>
                        </button>
                        <button
                            class="attach-item"
                            type="button"
                            on:click=move |_| {
                                attach_open.set(false);
                                if let Some(input) = file_input.get() {
                                    input.click();
                                }
                            }
                        >
                            <i class="attach-ic file">{icon("file", 22, false)}</i>
                            <span>"Файл"</span>
                        </button>
                    </div>
                </Show>

                <Show when=move || reply_to.get().is_some()>
                    <div class="reply-bar glass">
                        <div class="reply-bar-accent"></div>
                        <div class="reply-bar-main">
                            {move || match reply_preview.get() {
                                Some((label, preview)) => {
                                    view! {
                                        <b>{label}</b>
                                        <span>{preview}</span>
                                    }
                                    .into_any()
                                }
                                None => ().into_any(),
                            }}
                        </div>
                        <button
                            class="ib sm"
                            type="button"
                            aria-label="Отменить ответ"
                            on:click=move |_| reply_to.set(None)
                        >
                            {icon("x", 15, false)}
                        </button>
                    </div>
                </Show>

                {move || match uploading.get() {
                    Some(label) => view! {
                        <div class="upbar glass">
                            <i class="mspin"></i>
                            <span>{label}</span>
                        </div>
                    }
                    .into_any(),
                    None => ().into_any(),
                }}

                <div class="cw" class:hidden=move || rec_state.get() != 0 || !can_post_cw()>
                    <button
                        class="ib2"
                        aria-label="Вложения"
                        type="button"
                        on:click=move |_| attach_open.update(|value| *value = !*value)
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
                                    send_key.run(());
                                }
                            }
                        />
                        <button
                            class="kb"
                            aria-label="Эмодзи"
                            type="button"
                            on:click=move |_| emoji.update(|value| *value = !*value)
                        >
                            {icon("smile", 20, false)}
                        </button>
                    </div>
                    <button
                        class="ib2 go"
                        aria-label="Отправить"
                        type="button"
                        disabled=move || uploading.get().is_some()
                        on:click=move |_| {
                            if uploading.get_untracked().is_some() {
                                return;
                            }
                            if draft.get_untracked().trim().is_empty() {
                                start_voice_click.run(());
                            } else {
                                send_click.run(());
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

                <div class="cw rec-cw" class:hidden=move || rec_state.get() == 0 || !can_post_rec()>
                    <div class="recbar glass">
                        <button
                            class="ib2 rec-cancel"
                            type="button"
                            aria-label="Отменить запись"
                            disabled=move || rec_state.get() == 3
                            on:click=move |_| {
                                cancel_voice_click.run(());
                            }
                        >
                            {icon("trash", 19, false)}
                        </button>
                        <div class="rec-info">
                            <div class="rec-head">
                                <span class="recdot"></span>
                                <b>
                                    {move || match rec_state.get() {
                                        1 => "Доступ к микрофону…".to_string(),
                                        3 => "Отправка…".to_string(),
                                        _ => format_duration(rec_secs.get() as f64),
                                    }}
                                </b>
                            </div>
                            <div class="rec-wave">
                                {(0..22usize)
                                    .map(|index| {
                                        view! {
                                            <s style=format!("height:{}px", 5 + (index * 11) % 15)></s>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        </div>
                        <button
                            class="ib2 go"
                            type="button"
                            aria-label="Отправить голосовое"
                            disabled=move || rec_state.get() != 2
                            on:click=move |_| {
                                stop_voice_click.run(());
                            }
                        >
                            {move || {
                                if rec_state.get() == 2 {
                                    icon("check", 20, false)
                                } else if rec_state.get() == 3 {
                                    ().into_any()
                                } else {
                                    ().into_any()
                                }
                            }}
                            {move || {
                                if rec_state.get() == 2 {
                                    ().into_any()
                                } else {
                                    view! { <i class="mspin"></i> }.into_any()
                                }
                            }}
                        </button>
                    </div>
                </div>

                <Show when=move || !can_post_ro()>
                    <div class="cw ro">
                        <div class="inw ro-note">
                            <span>"📢 Публиковать сообщения могут только администраторы канала"</span>
                        </div>
                    </div>
                </Show>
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

            <input
                class="hidden"
                type="file"
                accept="image/*"
                multiple=true
                node_ref=photo_input
                on:change=on_photo_change
            />
            <input
                class="hidden"
                type="file"
                accept="video/*"
                node_ref=video_input
                on:change=on_video_change
            />
            <input
                class="hidden"
                type="file"
                accept="*/*"
                node_ref=file_input
                on:change=on_file_change
            />

            <Show when=move || circle_open.get()>
                <CircleRecorder on_sent=circle_sent on_close=circle_closed/>
            </Show>
        </section>
    }
}
