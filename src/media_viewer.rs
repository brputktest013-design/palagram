//! Полноэкранный просмотрщик медиавложений.

use super::*;
use super::chat_media::FileMedia;
use crate::media;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

#[component]
pub fn MediaViewer() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        {move || {
            ctx.viewer
                .get()
                .map(|media| view! { <ViewerBody media=media/> }.into_any())
        }}
    }
}

#[component]
fn ViewerBody(media: Media) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let data = RwSignal::new(None::<String>);
    let missing = RwSignal::new(false);
    let kind = media.k.clone();
    let title = media.reply_label();
    let subtitle = media.n.clone();
    let needs_data = media.k != "file";

    if needs_data {
        let id = media.id.clone();
        spawn_local(async move {
            match media::load_cached(&id).await {
                Some(value) => data.set(Some(value)),
                None => missing.set(true),
            }
        });
    }

    let download_item = media.clone();
    let open_media = media.clone();
    let kind_for_view = kind.clone();
    let ctx_backdrop = ctx;

    view! {
        <div
            id="mview"
            class="mview"
            role="dialog"
            aria-modal="true"
            on:click=move |ev| {
                let backdrop = ev
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|element| element.id() == "mview");
                if backdrop {
                    ctx_backdrop.viewer.set(None);
                }
            }
        >
            <div class="mview-top glass">
                <div class="mview-title">
                    <b>{title}</b>
                    {if !subtitle.trim().is_empty() {
                        view! { <small>{subtitle}</small> }.into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                <button
                    class="ib"
                    type="button"
                    aria-label="Скачать"
                    on:click=move |_| {
                        let item = download_item.clone();
                        spawn_local(async move {
                            let source = if let Some(value) = data.get_untracked() {
                                Some(value)
                            } else {
                                media::load_cached(&item.id).await
                            };
                            match source {
                                Some(value) => {
                                    let name = if item.n.trim().is_empty() {
                                        "file".to_string()
                                    } else {
                                        item.n.clone()
                                    };
                                    media::download_data_url(&name, &value);
                                }
                                None => show_toast(ctx, "Вложение недоступно на этом устройстве"),
                            }
                        });
                    }
                >
                    {icon("download", 19, false)}
                </button>
                <button
                    class="ib"
                    type="button"
                    aria-label="Закрыть"
                    on:click=move |_| ctx.viewer.set(None)
                >
                    {icon("x", 19, false)}
                </button>
            </div>

            <div class="mview-body">
                {move || {
                    if kind_for_view == "file" {
                        return view! {
                            <div class="mview-filecard glass">
                                <FileMedia media=open_media.clone()/>
                            </div>
                        }
                        .into_any();
                    }
                    if missing.get() {
                        return view! {
                            <div class="mview-missing glass">
                                {icon("file", 34, false)}
                                <b>"Вложение недоступно"</b>
                                <span>"Файл был сохранён на другом устройстве или удалён из памяти."</span>
                            </div>
                        }
                        .into_any();
                    }
                    let Some(src) = data.get() else {
                        return view! {
                            <div class="mview-loading"><i class="mspin"></i></div>
                        }
                        .into_any();
                    };
                    match kind_for_view.as_str() {
                        "photo" => view! {
                            <img class="mview-photo" src=src alt="Фото"/>
                        }
                        .into_any(),
                        "video" | "circle" => view! {
                            <video
                                class="mview-video"
                                src=src
                                controls=true
                                autoplay=true
                                playsinline=true
                                preload="metadata"
                            ></video>
                        }
                        .into_any(),
                        "voice" => view! {
                            <div class="mview-voice glass">
                                <audio
                                    class="mview-audio"
                                    src=src
                                    controls=true
                                    autoplay=true
                                ></audio>
                            </div>
                        }
                        .into_any(),
                        _ => view! {
                            <div class="mview-filecard glass">
                                <FileMedia media=open_media.clone()/>
                            </div>
                        }
                        .into_any(),
                    }
                }}
            </div>
        </div>
    }
}
