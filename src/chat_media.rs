//! Отрисовка сообщений и медиавложений в существующем стиле чата.

use super::chat_common::{message_preview_text, scroll_to_message, SwipeState};
use super::*;
use crate::media;
use leptos::task::spawn_local;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use send_wrapper::SendWrapper;
use web_sys::HtmlAudioElement;

fn reply_button(msg_id: u64, reply_to: RwSignal<Option<u64>>) -> AnyView {
    view! {
        <button
            class="mreply"
            type="button"
            aria-label="Ответить"
            on:click=move |ev| {
                ev.stop_propagation();
                reply_to.set(Some(msg_id));
            }
        >
            {icon("reply", 14, false)}
        </button>
    }
    .into_any()
}

fn reply_quote_view(ctx: Ctx, me: &str, chat: &str, message: &Msg) -> AnyView {
    let Some(target_id) = message.rp else {
        return ().into_any();
    };
    let found = ctx.state.with(|state| {
        state
            .messages(me, chat)
            .iter()
            .find(|item| item.id == target_id)
            .cloned()
    });
    match found {
        Some(original) => {
            let sender = if original.f == me {
                "Вы".to_string()
            } else {
                ctx.state.with(|state| state.display(&original.f))
            };
            let preview = message_preview_text(&original);
            view! {
                <button
                    class="rp"
                    type="button"
                    on:click=move |ev| {
                        ev.stop_propagation();
                        scroll_to_message(target_id);
                    }
                >
                    <b>{sender}</b>
                    <span>{preview}</span>
                </button>
            }
            .into_any()
        }
        None => view! {
            <div class="rp rp-missing">
                <b>"Сообщение"</b>
                <span>"Недоступно"</span>
            </div>
        }
        .into_any(),
    }
}

pub(super) fn message_view(
    ctx: Ctx,
    me: &str,
    chat: &str,
    message: Msg,
    reply_to: RwSignal<Option<u64>>,
) -> AnyView {
    let own = message.f == me;
    let group = ctx.state.with(|state| state.is_group(chat));
    let sender = ctx.state.with(|state| state.display(&message.f));
    let sender_tag = ctx.state.with(|state| {
        state
            .groups
            .get(chat)
            .and_then(|group| group.tag_for(&message.f))
            .map(str::to_string)
    });
    let sender_hue = ctx
        .state
        .with(|state| state.users.get(&message.f).map(|user| user.hue).unwrap_or(0));
    let sender_premium = ctx.state.with(|state| {
        let premium = state
            .users
            .get(&message.f)
            .is_some_and(|user| user.prem && !user.del);
        if !premium {
            return None;
        }
        Some(state.premium_gift_for(me, &message.f))
    });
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
    let msg_id = message.id;
    let quote = reply_quote_view(ctx, me, chat, &message);
    let sender_view = if group && !own {
        view! {
            <b class="sn" style=format!("color:hsl({sender_hue} 80% 72%)")>
                {sender}
                {if let Some(tag) = sender_tag {
                    view! { <span class="gtag">{tag}</span> }.into_any()
                } else {
                    ().into_any()
                }}
                {if let Some(gift) = sender_premium.as_ref() {
                    premium_badge_view(gift.as_ref())
                } else {
                    ().into_any()
                }}
            </b>
        }
        .into_any()
    } else {
        ().into_any()
    };

    if let Some(media_item) = message.media.clone() {
        let swipe = SwipeState::new();
        let body: AnyView = match media_item.k.as_str() {
            "photo" => view! { <PhotoMedia media=media_item.clone()/> }.into_any(),
            "video" => view! { <VideoMedia media=media_item.clone()/> }.into_any(),
            "circle" => view! { <CircleMedia media=media_item.clone()/> }.into_any(),
            "voice" => view! { <VoicePlayer media=media_item.clone()/> }.into_any(),
            _ => view! { <FileMedia media=media_item.clone()/> }.into_any(),
        };
        let caption = if text.is_empty() {
            ().into_any()
        } else {
            view! { <div class="mcap">{text}</div> }.into_any()
        };
        return view! {
            <div
                class=row_class
                id=format!("msg-{msg_id}")
                on:touchstart=move |ev| swipe.start(&ev)
                on:touchmove=move |ev| swipe.move_(&ev)
                on:touchend=move |ev| swipe.end(&ev, reply_to, msg_id)
                on:touchcancel=move |ev| swipe.cancel(&ev)
            >
                {if own { reply_button(msg_id, reply_to) } else { ().into_any() }}
                <div class=format!("{bubble} media-bubble")>
                    {sender_view}
                    {quote}
                    {body}
                    {caption}
                    <small>{time}</small>
                </div>
                {if !own { reply_button(msg_id, reply_to) } else { ().into_any() }}
            </div>
        }
        .into_any();
    }

        let swipe = SwipeState::new();
    view! {
        <div
            class=row_class
            id=format!("msg-{msg_id}")
            on:touchstart=move |ev| swipe.start(&ev)
            on:touchmove=move |ev| swipe.move_(&ev)
            on:touchend=move |ev| swipe.end(&ev, reply_to, msg_id)
            on:touchcancel=move |ev| swipe.cancel(&ev)
        >
            {if own { reply_button(msg_id, reply_to) } else { ().into_any() }}
            <div class=bubble>
                {sender_view}
                {quote}
                {if message.s.is_some() {
                    view! { <span style="font-size:42px">{message.s.clone().unwrap_or_default()}</span> }.into_any()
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
            {if !own { reply_button(msg_id, reply_to) } else { ().into_any() }}
        </div>
    }
    .into_any()
}

/* --------------------------- медиавложения ------------------------- */

#[component]
fn MissingMedia() -> impl IntoView {
    view! {
        <div class="md-missing">
            {icon("file", 22, false)}
            <span>"Вложение недоступно на этом устройстве"</span>
        </div>
    }
}

fn media_loader(media: &Media) -> (RwSignal<Option<String>>, RwSignal<bool>) {
    let data = RwSignal::new(None::<String>);
    let missing = RwSignal::new(false);
    let id = media.id.clone();
    Effect::new(move |_| {
        let id = id.clone();
        spawn_local(async move {
            match media::load_cached(&id).await {
                Some(value) => data.set(Some(value)),
                None => missing.set(true),
            }
        });
    });
    (data, missing)
}

fn media_aspect(media: &Media) -> String {
    if media.w > 0 && media.h > 0 {
        format!("aspect-ratio:{} / {};", media.w, media.h)
    } else {
        String::new()
    }
}

#[component]
fn PhotoMedia(media: Media) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let (data, missing) = media_loader(&media);
    let style = media_aspect(&media);
    let open_media = media.clone();
    view! {
        {move || {
            if missing.get() {
                return view! { <MissingMedia/> }.into_any();
            }
            if let Some(src) = data.get() {
                let open = open_media.clone();
                view! {
                    <img
                        class="md-photo"
                        style=style.clone()
                        src=src
                        alt="Фото"
                        loading="lazy"
                        on:click=move |_| ctx.viewer.set(Some(open.clone()))
                    />
                }
                .into_any()
            } else {
                view! {
                    <div class="md-loading" style=style.clone()><i class="mspin"></i></div>
                }
                .into_any()
            }
        }}
    }
}

#[component]
fn VideoMedia(media: Media) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let (data, missing) = media_loader(&media);
    let open_media = media.clone();
    let duration = media.d;
    let style = media_aspect(&media);
    view! {
        {move || {
            if missing.get() {
                return view! { <MissingMedia/> }.into_any();
            }
            if let Some(src) = data.get() {
                let open = open_media.clone();
                view! {
                    <div class="md-video-wrap" style=style.clone()>
                        <video
                            class="md-video"
                            src=src
                            controls=true
                            playsinline=true
                            preload="metadata"
                        ></video>
                        <button
                            class="md-open"
                            type="button"
                            aria-label="Открыть видео"
                            on:click=move |_| ctx.viewer.set(Some(open.clone()))
                        >
                            {icon("expand", 15, false)}
                        </button>
                        {if duration > 0.0 {
                            view! { <span class="md-dur">{format_duration(duration)}</span> }.into_any()
                        } else {
                            ().into_any()
                        }}
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <div class="md-loading video" style=style.clone()><i class="mspin"></i></div>
                }
                .into_any()
            }
        }}
    }
}

#[component]
fn CircleMedia(media: Media) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let (data, missing) = media_loader(&media);
    let open_media = media.clone();
    let duration = media.d;
    view! {
        {move || {
            if missing.get() {
                return view! { <MissingMedia/> }.into_any();
            }
            if let Some(src) = data.get() {
                let open = open_media.clone();
                let open_btn = open_media.clone();
                view! {
                    <div class="md-circle-wrap">
                        <video
                            class="md-circle"
                            src=src
                            autoplay=true
                            loop=true
                            muted=true
                            playsinline=true
                            preload="metadata"
                            on:click=move |_| ctx.viewer.set(Some(open.clone()))
                        ></video>
                        <button
                            class="md-circle-open"
                            type="button"
                            aria-label="Открыть кружок"
                            on:click=move |_| ctx.viewer.set(Some(open_btn.clone()))
                        >
                            {icon("expand", 14, false)}
                        </button>
                        {if duration > 0.0 {
                            view! { <span class="md-circle-dur">{format_duration(duration)}</span> }.into_any()
                        } else {
                            ().into_any()
                        }}
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <div class="md-loading circle"><i class="mspin"></i></div>
                }
                .into_any()
            }
        }}
    }
}

#[component]
pub(super) fn FileMedia(media: Media) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let name = if media.n.trim().is_empty() {
        "Файл".to_string()
    } else {
        media.n.clone()
    };
    let ext = media.ext();
    let size = media.size_label();
    let click_media = media.clone();
    view! {
        <div class="md-file">
            <span class="md-fext">{ext}</span>
            <span class="md-fmeta">
                <b>{name}</b>
                <small>{size}</small>
            </span>
            <button
                class="md-fdl"
                type="button"
                aria-label="Скачать файл"
                on:click=move |_| {
                    let item = click_media.clone();
                    spawn_local(async move {
                        let file_name = if item.n.trim().is_empty() {
                            "file".to_string()
                        } else {
                            item.n.clone()
                        };
                        match media::load_cached(&item.id).await {
                            Some(data) => media::download_data_url(&file_name, &data),
                            None => show_toast(ctx, "Файл недоступен на этом устройстве"),
                        }
                    });
                }
            >
                {icon("download", 19, false)}
            </button>
        </div>
    }
}

#[component]
fn VoicePlayer(media: Media) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let data = RwSignal::new(None::<String>);
    let missing = RwSignal::new(false);
    let playing = RwSignal::new(false);
    let progress = RwSignal::new(0.0_f64);
    let duration = RwSignal::new(media.d);
    let audio: SendWrapper<Rc<RefCell<Option<HtmlAudioElement>>>> =
        SendWrapper::new(Rc::new(RefCell::new(None)));
    let handlers: SendWrapper<Rc<RefCell<Vec<Closure<dyn FnMut()>>>>> =
        SendWrapper::new(Rc::new(RefCell::new(Vec::new())));
    let media_duration = media.d;
    let seed: usize = media.id.bytes().map(|byte| byte as usize).sum();

    {
        let id = media.id.clone();
        let data_slot = audio.clone();
        let handlers_slot = handlers.clone();
        spawn_local(async move {
            let Some(src) = media::load_cached(&id).await else {
                missing.set(true);
                return;
            };
            data.set(Some(src.clone()));
            let Ok(element) = HtmlAudioElement::new_with_src(&src) else {
                missing.set(true);
                return;
            };
            let audio_time = data_slot.clone();
            let on_time = Closure::<dyn FnMut()>::new(move || {
                if let Some(audio) = audio_time.borrow().as_ref() {
                    let total = {
                        let raw = audio.duration();
                        if raw.is_finite() && raw > 0.0 {
                            raw
                        } else {
                            duration.get_untracked()
                        }
                    };
                    if media_duration <= 0.0 && total > 0.0 && (duration.get_untracked() - total).abs() > 0.05 {
                        duration.set(total);
                    }
                    if total > 0.0 {
                        progress.set((audio.current_time() / total).clamp(0.0, 1.0));
                    }
                }
            });
            element.set_ontimeupdate(Some(on_time.as_ref().unchecked_ref()));
            handlers_slot.borrow_mut().push(on_time);

            let audio_end = data_slot.clone();
            let on_end = Closure::<dyn FnMut()>::new(move || {
                if let Some(audio) = audio_end.borrow().as_ref() {
                    let _ = audio.pause();
                    audio.set_current_time(0.0);
                }
                playing.set(false);
                progress.set(0.0);
            });
            element.set_onended(Some(on_end.as_ref().unchecked_ref()));
            handlers_slot.borrow_mut().push(on_end);
            *data_slot.borrow_mut() = Some(element);
        });
    }

    {
        let audio = audio.clone();
        let handlers = handlers.clone();
        on_cleanup(move || {
            if let Some(element) = audio.borrow_mut().take() {
                let _ = element.pause();
                element.set_ontimeupdate(None);
                element.set_onended(None);
            }
            handlers.borrow_mut().clear();
        });
    }

    let toggle = move || {
        if missing.get_untracked() {
            show_toast(ctx, "Голосовое сообщение недоступно");
            return;
        }
        let Some(element) = audio.borrow().as_ref().cloned() else {
            return;
        };
        if element.paused() {
            match element.play() {
                Ok(_) => playing.set(true),
                Err(_) => show_toast(ctx, "Не удалось воспроизвести запись"),
            }
        } else {
            let _ = element.pause();
            playing.set(false);
        }
    };

    view! {
        <div class="vp" class:missing=move || missing.get()>
            <button
                class="vp-btn"
                type="button"
                aria-label="Воспроизвести голосовое"
                on:click=move |_| toggle()
            >
                {move || {
                    if missing.get() {
                        icon("x", 16, false)
                    } else if playing.get() {
                        icon("pause", 15, false)
                    } else {
                        icon("play", 16, true)
                    }
                }}
            </button>
            <div class="vp-main">
                <div
                    class="vp-wave"
                    style=move || format!("--p:{:.1}%", progress.get() * 100.0)
                >
                    {(0..18usize)
                        .map(|index| {
                            let height = 6 + (seed + index * 7) % 15;
                            view! { <s style=format!("height:{height}px")></s> }
                        })
                        .collect_view()}
                </div>
                <div class="vp-time">
                    {move || {
                        if missing.get() {
                            "Недоступно".to_string()
                        } else if playing.get() {
                            format_duration(duration.get() * progress.get())
                        } else {
                            format_duration(duration.get())
                        }
                    }}
                </div>
            </div>
        </div>
    }
}
