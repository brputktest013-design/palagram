//! Запись и предпросмотр видеосообщений (кружков).

use super::*;
use crate::media;
use leptos::html;
use leptos::task::spawn_local;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use send_wrapper::SendWrapper;
use web_sys::{HtmlVideoElement, MediaStream};

const CP_STARTING: u8 = 0;
const CP_READY: u8 = 1;
const CP_RECORDING: u8 = 2;
const CP_SAVING: u8 = 3;
const CP_PREVIEW: u8 = 4;
const CP_ERROR: u8 = 5;
const CIRCLE_MAX_SECS: u32 = 30;

#[derive(Clone)]
struct CircleShared {
    rec_slot: Rc<RefCell<Option<media::Recording>>>,
    stream_slot: Rc<RefCell<Option<MediaStream>>>,
    seconds: RwSignal<u32>,
    phase: RwSignal<u8>,
    pending: RwSignal<Option<Media>>,
    preview_data: RwSignal<Option<String>>,
    error_msg: RwSignal<String>,
}

impl CircleShared {
    fn stop_live(&self) {
        if let Some(recording) = self.rec_slot.borrow_mut().take() {
            recording.cancel();
        }
        if let Some(stream) = self.stream_slot.borrow_mut().take() {
            media::stop_stream(&stream);
        }
    }

    fn finalize(&self) {
        if self.phase.get_untracked() != CP_RECORDING {
            return;
        }
        self.phase.set(CP_SAVING);
        let Some(recording) = self.rec_slot.borrow_mut().take() else {
            self.phase.set(CP_READY);
            return;
        };
        // Дорожки потока остановит сам Recording::stop; слот лишь отпускаем.
        *self.stream_slot.borrow_mut() = None;
        let seconds = self.seconds.get_untracked().max(1) as f64;
        let shared = self.clone();
        spawn_local(async move {
            match recording.stop().await {
                Ok(recorded) => {
                    let id = format!("m{}", nid());
                    if let Err(error) = media::save_data(&id, &recorded.data_url).await {
                        shared.error_msg.set(error);
                        shared.phase.set(CP_ERROR);
                        return;
                    }
                    media::cache_put(&id, &recorded.data_url);
                    let ext = if recorded.mime.contains("mp4") {
                        "mp4"
                    } else {
                        "webm"
                    };
                    let item = Media {
                        k: "circle".into(),
                        id,
                        n: format!("circle.{ext}"),
                        m: recorded.mime.clone(),
                        sz: recorded.size,
                        d: seconds,
                        w: 0,
                        h: 0,
                    };
                    shared.pending.set(Some(item));
                    shared.preview_data.set(Some(recorded.data_url));
                    shared.phase.set(CP_PREVIEW);
                }
                Err(error) => {
                    shared.error_msg.set(error);
                    shared.phase.set(CP_ERROR);
                }
            }
        });
    }
}

#[component]
pub(super) fn CircleRecorder(
    on_sent: Callback<Media>,
    on_close: Callback<()>,
) -> impl IntoView {
    let shared = SendWrapper::new(CircleShared {
        rec_slot: Rc::new(RefCell::new(None)),
        stream_slot: Rc::new(RefCell::new(None)),
        seconds: RwSignal::new(0u32),
        phase: RwSignal::new(CP_STARTING),
        pending: RwSignal::new(None::<Media>),
        preview_data: RwSignal::new(None::<String>),
        error_msg: RwSignal::new(String::new()),
    });
    let closed = SendWrapper::new(Rc::new(Cell::new(false)));
    let cam_video = NodeRef::<html::Video>::new();

    // Запрос камеры. Если окно успели закрыть — сразу освобождаем поток.
    {
        let shared = shared.clone();
        let closed = closed.clone();
        spawn_local(async move {
            match media::camera_stream().await {
                Ok(stream) => {
                    if closed.get() {
                        media::stop_stream(&stream);
                        return;
                    }
                    *shared.stream_slot.borrow_mut() = Some(stream.clone());
                    gloo_timers::future::TimeoutFuture::new(60).await;
                    if closed.get() {
                        shared.stop_live();
                        return;
                    }
                    if let Some(node) = cam_video.get() {
                        let video: &HtmlVideoElement = &node;
                        video.set_src_object(Some(&stream));
                        let _ = video.play();
                    }
                    if shared.phase.get_untracked() == CP_STARTING {
                        shared.phase.set(CP_READY);
                    }
                }
                Err(error) => {
                    if !closed.get() {
                        shared.error_msg.set(error);
                        shared.phase.set(CP_ERROR);
                    }
                }
            }
        });
    }

    {
        let shared = shared.clone();
        let closed_cleanup = closed.clone();
        on_cleanup(move || {
            closed_cleanup.set(true);
            shared.stop_live();
        });
    }

    let begin_record = Callback::new({
        let shared = shared.clone();
        let closed_begin = closed.clone();
        move |_| {
            if shared.phase.get_untracked() != CP_READY {
                return;
            }
            let Some(stream) = shared.stream_slot.borrow().clone() else {
                return;
            };
            match media::start_recording(&stream, true) {
                Ok(recording) => {
                    *shared.rec_slot.borrow_mut() = Some(recording);
                    shared.seconds.set(0);
                    shared.phase.set(CP_RECORDING);
                    let shared_timer = shared.clone();
                    let closed_timer = closed_begin.clone();
                    spawn_local(async move {
                        loop {
                            gloo_timers::future::TimeoutFuture::new(1000).await;
                            if closed_timer.get()
                                || shared_timer.phase.get_untracked() != CP_RECORDING
                                || shared_timer.rec_slot.borrow().is_none()
                            {
                                break;
                            }
                            shared_timer.seconds.update(|value| *value += 1);
                            if shared_timer.seconds.get_untracked() >= CIRCLE_MAX_SECS {
                                shared_timer.finalize();
                                break;
                            }
                        }
                    });
                }
                Err(error) => {
                    shared.error_msg.set(error);
                    shared.phase.set(CP_ERROR);
                }
            }
        }
    });

    let stop_record = Callback::new({
        let shared = shared.clone();
        move |_| shared.finalize()
    });

    let send_record = Callback::new({
        let shared = shared.clone();
        let closed = closed.clone();
        move |_| {
            if shared.phase.get_untracked() != CP_PREVIEW {
                return;
            }
            if let Some(item) = shared.pending.get_untracked() {
                shared.pending.set(None);
                on_sent.run(item);
            }
            if !closed.replace(true) {
                on_close.run(());
            }
        }
    });

    let close_overlay = Callback::new({
        let shared = shared.clone();
        let closed = closed.clone();
        move |_| {
            if let Some(item) = shared.pending.get_untracked() {
                shared.pending.set(None);
                if !item.id.is_empty() {
                    let id = item.id.clone();
                    spawn_local(async move {
                        media::delete_many(vec![id]).await;
                    });
                }
            }
            shared.stop_live();
            if !closed.replace(true) {
                on_close.run(());
            }
        }
    });

    let closed_top = close_overlay;
    let _ = begin_record;
    let v_seconds = shared.seconds;
    let v_phase = shared.phase;
    let v_pending = shared.pending;
    let v_preview = shared.preview_data;
    let v_error = shared.error_msg;

    view! {
        <div id="circle-rec" class="circle-overlay">
            <div class="circle-top">
                <button
                    class="ib"
                    type="button"
                    aria-label="Закрыть"
                    on:click=move |_| closed_top.run(())
                >
                    {icon("x", 18, false)}
                </button>
                <b>"Кружок"</b>
                <span class="circle-top-hint">"до 30 сек"</span>
            </div>

            <div class="circle-stage">
                <div
                    class="circle-ring"
                    style=move || {
                        let fraction = (v_seconds.get() as f32 / CIRCLE_MAX_SECS as f32)
                            .clamp(0.0, 1.0);
                        format!("--p:{:.1}deg", fraction * 360.0)
                    }
                >
                    <div class="circle-video-box">
                        <video
                            class="circle-cam live"
                            class:hidden=move || {
                                matches!(v_phase.get(), CP_PREVIEW | CP_ERROR)
                            }
                            node_ref=cam_video
                            autoplay=true
                            muted=true
                            playsinline=true
                        ></video>
                        <video
                            class="circle-cam preview"
                            class:hidden=move || v_phase.get() != CP_PREVIEW
                            autoplay=true
                            loop=true
                            muted=true
                            playsinline=true
                            src=move || v_preview.get().unwrap_or_default()
                        ></video>
                        {move || {
                            if v_phase.get() == CP_ERROR {
                                view! {
                                    <div class="circle-error">
                                        {icon("video", 30, false)}
                                        <b>"Камера недоступна"</b>
                                        <span>{v_error.get()}</span>
                                    </div>
                                }
                                .into_any()
                            } else if v_phase.get() == CP_SAVING {
                                view! {
                                    <div class="circle-saving">
                                        <i class="mspin"></i>
                                        <span>"Сохраняем кружок…"</span>
                                    </div>
                                }
                                .into_any()
                            } else {
                                ().into_any()
                            }
                        }}
                    </div>
                </div>
                <div class="circle-timer">
                    {move || match v_phase.get() {
                        CP_STARTING => "Подключение…".to_string(),
                        CP_READY => "До 30 секунд".to_string(),
                        CP_RECORDING => format_duration(v_seconds.get() as f64),
                        CP_SAVING => "Сохранение…".to_string(),
                        CP_PREVIEW => {
                            let seconds = v_pending
                                .get()
                                .map(|item| item.d)
                                .unwrap_or(0.0);
                            format_duration(seconds)
                        }
                        _ => "Ошибка".to_string(),
                    }}
                </div>
            </div>

            {move || match v_phase.get() {
                CP_STARTING => {
                    view! {
                        <div class="circle-hint">"Разрешите доступ к камере и микрофону"</div>
                        <div class="circle-actions">
                            <div class="circle-loading"><i class="mspin"></i></div>
                        </div>
                    }
                    .into_any()
                }
                CP_READY => {
                    let click = begin_record.clone();
                    view! {
                        <div class="circle-hint">"Нажмите кнопку, чтобы записать кружок"</div>
                        <div class="circle-actions">
                            <button
                                class="circle-main"
                                type="button"
                                aria-label="Начать запись"
                                on:click=move |_| click.run(())
                            >
                                <i></i>
                            </button>
                        </div>
                    }
                    .into_any()
                }
                CP_RECORDING => {
                    let click = stop_record.clone();
                    view! {
                        <div class="circle-hint">"Идёт запись · нажмите, чтобы завершить"</div>
                        <div class="circle-actions">
                            <button
                                class="circle-stop"
                                type="button"
                                aria-label="Остановить запись"
                                on:click=move |_| click.run(())
                            >
                                <i></i>
                            </button>
                        </div>
                    }
                    .into_any()
                }
                CP_PREVIEW => {
                    let send = send_record.clone();
                    let close = close_overlay.clone();
                    view! {
                        <div class="circle-hint">"Кружок готов — можно отправить"</div>
                        <div class="circle-actions">
                            <button
                                class="circle-side"
                                type="button"
                                aria-label="Удалить кружок"
                                on:click=move |_| close.run(())
                            >
                                {icon("trash", 19, false)}
                            </button>
                            <button
                                class="circle-send"
                                type="button"
                                on:click=move |_| send.run(())
                            >
                                {icon("send", 18, false)}
                                <span>"Отправить"</span>
                            </button>
                        </div>
                    }
                    .into_any()
                }
                _ => {
                    let close = close_overlay.clone();
                    view! {
                        <div class="circle-hint">"Проверьте разрешение камеры в настройках"</div>
                        <div class="circle-actions">
                            <button
                                class="circle-side wide"
                                type="button"
                                on:click=move |_| close.run(())
                            >
                                "Закрыть"
                            </button>
                        </div>
                    }
                    .into_any()
                }
            }}
        </div>
    }
}
