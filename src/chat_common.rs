//! Вспомогательные функции чата: превью, свайп-ответ, выбор файлов.

use super::*;
use leptos::html;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use web_sys::{File, HtmlElement};

pub(super) fn message_preview_text(message: &Msg) -> String {
    let caption = message.x.trim().replace('\n', " ");
    if let Some(media) = message.media.as_ref() {
        if caption.is_empty() {
            media.reply_label()
        } else {
            format!("{} · {}", media.reply_label(), caption)
        }
    } else if caption.is_empty() {
        if message.s.is_some() {
            "Стикер".into()
        } else if message.img.is_some() {
            "Фото".into()
        } else if let Some(voice) = message.v.as_ref() {
            format!("Голосовое сообщение {voice}")
        } else {
            "Вложение".into()
        }
    } else {
        caption
    }
}

pub(super) fn scroll_to_message(id: u64) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(element) = document.get_element_by_id(&format!("msg-{id}")) else {
        return;
    };
    element.scroll_into_view();
    let _ = element.class_list().add_1("hl");
    let cleanup = element;
    spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(1500).await;
        let _ = cleanup.class_list().remove_1("hl");
    });
}

pub(super) fn files_from_input(node: NodeRef<html::Input>) -> Vec<File> {
    let mut files = Vec::new();
    if let Some(input) = node.get() {
        if let Some(list) = input.files() {
            for index in 0..list.length() {
                if let Some(file) = list.get(index) {
                    files.push(file);
                }
            }
        }
        input.set_value("");
    }
    files
}

pub(super) fn clean_file_name(name: String, fallback: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

pub(super) fn approx_data_size(data_url: &str) -> u64 {
    let body = data_url
        .find(',')
        .map(|index| data_url.len().saturating_sub(index + 1))
        .unwrap_or(data_url.len());
    (body as u64).saturating_mul(3) / 4
}

/// Состояние свайпа вправо по сообщению — как в Telegram, свайп выбирает
/// сообщение для ответа. Индикатор рисуется существующим `.mr::before`.
/// Все поля — реактивные сигналы, поэтому состояние копируемое и `Send + Sync`.
#[derive(Clone, Copy)]
pub(super) struct SwipeState {
    x: RwSignal<f64>,
    y: RwSignal<f64>,
    tracking: RwSignal<bool>,
    active: RwSignal<bool>,
}

impl SwipeState {
    pub(super) fn new() -> Self {
        Self {
            x: RwSignal::new(0.0),
            y: RwSignal::new(0.0),
            tracking: RwSignal::new(false),
            active: RwSignal::new(false),
        }
    }

    pub(super) fn start(&self, ev: &web_sys::TouchEvent) {
        self.tracking.set(false);
        self.active.set(false);
        let Some(touch) = ev.touches().item(0) else {
            return;
        };
        self.x.set(touch.client_x() as f64);
        self.y.set(touch.client_y() as f64);
        self.tracking.set(true);
    }

    pub(super) fn move_(&self, ev: &web_sys::TouchEvent) {
        if !self.tracking.get_untracked() {
            return;
        }
        let Some(touch) = ev.touches().item(0) else {
            return;
        };
        let dx = touch.client_x() as f64 - self.x.get_untracked();
        let dy = touch.client_y() as f64 - self.y.get_untracked();
        if !self.active.get_untracked() {
            if dx <= 0.0 || dx < 8.0 {
                return;
            }
            if dy.abs() > dx * 1.15 {
                self.tracking.set(false);
                return;
            }
            self.active.set(true);
        }
        let distance = dx.clamp(0.0, 84.0);
        let Some(row) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        let _ = row
            .style()
            .set_property("--rp", &format!("{:.2}", (distance / 64.0).min(1.0)));
        if let Some(bubble) = row
            .query_selector(".m")
            .ok()
            .flatten()
            .and_then(|node| node.dyn_into::<HtmlElement>().ok())
        {
            let style = bubble.style();
            let _ = style.set_property("transition", "none");
            let _ = style.set_property(
                "transform",
                &format!("translate3d({:.0}px,0,0)", distance * 0.55),
            );
        }
    }

    pub(super) fn end(&self, ev: &web_sys::TouchEvent, reply_to: RwSignal<Option<u64>>, msg_id: u64) {
        let was_active = self.active.get_untracked();
        self.active.set(false);
        self.tracking.set(false);
        if !was_active {
            return;
        }
        let dx = ev
            .changed_touches()
            .item(0)
            .map(|touch| (touch.client_x() as f64 - self.x.get_untracked()).max(0.0))
            .unwrap_or(0.0);
        if let Some(row) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<HtmlElement>().ok())
        {
            let _ = row.style().set_property("--rp", "0");
            if let Some(bubble) = row
                .query_selector(".m")
                .ok()
                .flatten()
                .and_then(|node| node.dyn_into::<HtmlElement>().ok())
            {
                let style = bubble.style();
                let _ = style.set_property(
                    "transition",
                    "transform .22s cubic-bezier(.2,.9,.25,1)",
                );
                let _ = style.set_property("transform", "none");
            }
        }
        if dx >= 52.0 {
            reply_to.set(Some(msg_id));
        }
    }

    pub(super) fn cancel(&self, ev: &web_sys::TouchEvent) {
        self.active.set(false);
        self.tracking.set(false);
        if let Some(row) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<HtmlElement>().ok())
        {
            let _ = row.style().set_property("--rp", "0");
            if let Some(bubble) = row
                .query_selector(".m")
                .ok()
                .flatten()
                .and_then(|node| node.dyn_into::<HtmlElement>().ok())
            {
                let style = bubble.style();
                let _ = style.set_property(
                    "transition",
                    "transform .22s cubic-bezier(.2,.9,.25,1)",
                );
                let _ = style.set_property("transform", "none");
            }
        }
    }
}
