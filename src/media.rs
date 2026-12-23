//! Локальное медиахранилище и запись медиа для чатов.
//!
//! Вложения сохраняются в IndexedDB (data URL), чтобы не переполнять
//! localStorage. В сообщении остаётся только короткая ссылка `Media.id`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, CanvasRenderingContext2d, File, FileReader,
    HtmlAnchorElement, HtmlCanvasElement, HtmlImageElement, IdbDatabase, IdbRequest,
    IdbTransactionMode, MediaRecorder, MediaRecorderOptions, MediaStream,
    MediaStreamConstraints, MediaStreamTrack,
};

const DB_NAME: &str = "palagram_media";
const STORE: &str = "media";

pub const MAX_VIDEO_BYTES: f64 = 25.0 * 1024.0 * 1024.0;
pub const MAX_FILE_BYTES: f64 = 30.0 * 1024.0 * 1024.0;
pub const MAX_PHOTO_BYTES: f64 = 25.0 * 1024.0 * 1024.0;

thread_local! {
    /// Кэш уже прочитанных вложений, чтобы перерисовка чата не читала
    /// тяжёлые data URL из IndexedDB заново.
    static CACHE: RefCell<std::collections::HashMap<String, String>> =
        RefCell::new(std::collections::HashMap::new());
}

pub fn cache_put(id: &str, data: &str) {
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(id.to_string(), data.to_string());
    });
}

pub fn cache_get(id: &str) -> Option<String> {
    CACHE.with(|cache| cache.borrow().get(id).cloned())
}

pub fn cache_clear() {
    CACHE.with(|cache| cache.borrow_mut().clear());
}

fn err_text(_error: JsValue) -> String {
    "Ошибка хранилища медиа".into()
}

fn idb_promise(request: &IdbRequest) -> js_sys::Promise {
    js_sys::Promise::new(&mut |resolve, _reject| {
        let req_ok = request.clone();
        let ok_resolve = resolve.clone();
        let on_ok = Closure::once_into_js(move |_: JsValue| {
            let value = req_ok.result().unwrap_or(JsValue::UNDEFINED);
            let _ = ok_resolve.call1(&JsValue::UNDEFINED, &value);
        });
        request.set_onsuccess(Some(on_ok.unchecked_ref::<js_sys::Function>()));
        let err_resolve = resolve.clone();
        let on_err = Closure::once_into_js(move |_: JsValue| {
            let _ = err_resolve.call1(&JsValue::UNDEFINED, &JsValue::UNDEFINED);
        });
        request.set_onerror(Some(on_err.unchecked_ref::<js_sys::Function>()));
    })
}

async fn open_db() -> Result<IdbDatabase, String> {
    let window = web_sys::window().ok_or_else(|| err_text(JsValue::NULL))?;
    let factory = window
        .indexed_db()
        .map_err(err_text)?
        .ok_or_else(|| "IndexedDB недоступен в этом браузере".to_string())?;
    let request = factory
        .open_with_u32(DB_NAME, 1)
        .map_err(|_| err_text(JsValue::NULL))?;
    let upgrade_req = request.clone();
    let on_upgrade = Closure::once_into_js(move |_: JsValue| {
        if let Ok(value) = upgrade_req.result() {
            if let Ok(db) = value.dyn_into::<IdbDatabase>() {
                let _ = db.create_object_store(STORE);
            }
        }
    });
    request.set_onupgradeneeded(Some(on_upgrade.unchecked_ref::<js_sys::Function>()));
    let promise = idb_promise(request.unchecked_ref::<IdbRequest>());
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "Не удалось открыть хранилище медиа".to_string())?;
    value
        .dyn_into::<IdbDatabase>()
        .map_err(|_| "Не удалось открыть хранилище медиа".to_string())
}

pub async fn save_data(id: &str, data_url: &str) -> Result<(), String> {
    let db = open_db().await?;
    let tx = db
        .transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite)
        .map_err(|_| "Не удалось сохранить вложение".to_string())?;
    let store = tx
        .object_store(STORE)
        .map_err(|_| "Не удалось сохранить вложение".to_string())?;
    let request = store
        .put_with_key(&JsValue::from_str(data_url), &JsValue::from_str(id))
        .map_err(|_| "Не удалось сохранить вложение".to_string())?;
    let result = JsFuture::from(idb_promise(&request))
        .await
        .map_err(|_| "Не удалось сохранить вложение".to_string())?;
    db.close();
    if result.is_undefined() {
        Err("Не удалось сохранить вложение".into())
    } else {
        Ok(())
    }
}

pub async fn load_data(id: &str) -> Option<String> {
    let db = open_db().await.ok()?;
    let tx = db
        .transaction_with_str_and_mode(STORE, IdbTransactionMode::Readonly)
        .ok()?;
    let store = tx.object_store(STORE).ok()?;
    let request = store.get(&JsValue::from_str(id)).ok()?;
    let value = JsFuture::from(idb_promise(&request)).await.ok()?;
    db.close();
    value.as_string()
}

pub async fn load_cached(id: &str) -> Option<String> {
    if let Some(data) = cache_get(id) {
        return Some(data);
    }
    let data = load_data(id).await?;
    cache_put(id, &data);
    Some(data)
}

pub async fn delete_many(ids: Vec<String>) {
    if ids.is_empty() {
        return;
    }
    let Ok(db) = open_db().await else {
        return;
    };
    if let Ok(tx) = db.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite) {
        if let Ok(store) = tx.object_store(STORE) {
            for id in &ids {
                if let Ok(request) = store.delete(&JsValue::from_str(id)) {
                    let _ = JsFuture::from(idb_promise(&request)).await;
                }
            }
        }
    }
    db.close();
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        for id in &ids {
            cache.remove(id);
        }
    });
}

pub async fn clear_all() {
    if let Ok(db) = open_db().await {
        if let Ok(tx) = db.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite) {
            if let Ok(store) = tx.object_store(STORE) {
                if let Ok(request) = store.clear() {
                    let _ = JsFuture::from(idb_promise(&request)).await;
                }
            }
        }
        db.close();
    }
    cache_clear();
}

/* ----------------------------- файлы и фото ------------------------- */

async fn blob_to_data_url(blob: &Blob) -> Result<String, String> {
    let reader = FileReader::new().map_err(|_| "Не удалось прочитать файл".to_string())?;
    let loaded = js_sys::Promise::new(&mut |resolve, _reject| {
        let finish = resolve.clone();
        let on_load = Closure::once_into_js(move |_: JsValue| {
            let _ = finish.call0(&JsValue::UNDEFINED);
        });
        reader.set_onloadend(Some(on_load.unchecked_ref::<js_sys::Function>()));
    });
    reader
        .read_as_data_url(blob)
        .map_err(|_| "Не удалось прочитать файл".to_string())?;
    JsFuture::from(loaded)
        .await
        .map_err(|_| "Не удалось прочитать файл".to_string())?;
    reader
        .result()
        .ok()
        .and_then(|value| value.as_string())
        .ok_or_else(|| "Не удалось прочитать файл".to_string())
}

pub struct PreparedImage {
    pub data_url: String,
    pub w: u32,
    pub h: u32,
}

async fn resize_image(
    data_url: &str,
    max_side: f64,
    quality_value: f64,
) -> Result<PreparedImage, String> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| "Не удалось обработать изображение".to_string())?;
    let image = HtmlImageElement::new().map_err(|_| "Не удалось обработать изображение".to_string())?;
    image.set_src(data_url);
    JsFuture::from(image.decode())
        .await
        .map_err(|_| "Не удалось декодировать изображение".to_string())?;
    let width = image.natural_width();
    let height = image.natural_height();
    if width == 0 || height == 0 {
        return Err("Не удалось определить размер изображения".into());
    }
    let scale = (max_side / width.max(height) as f64).min(1.0);
    let new_w = ((width as f64 * scale).round() as u32).max(1);
    let new_h = ((height as f64 * scale).round() as u32).max(1);
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(|_| "Не удалось обработать изображение".to_string())?
        .dyn_into::<HtmlCanvasElement>()
        .map_err(|_| "Не удалось обработать изображение".to_string())?;
    canvas.set_width(new_w);
    canvas.set_height(new_h);
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .map_err(|_| "Не удалось обработать изображение".to_string())?
        .ok_or_else(|| "Не удалось обработать изображение".to_string())?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|_| "Не удалось обработать изображение".to_string())?;
    context.set_fill_style_str("#0b0b0d");
    context.fill_rect(0.0, 0.0, new_w as f64, new_h as f64);
    context
        .draw_image_with_html_image_element_and_dw_and_dh(
            &image,
            0.0,
            0.0,
            new_w as f64,
            new_h as f64,
        )
        .map_err(|_| "Не удалось обработать изображение".to_string())?;
    let quality = JsValue::from_f64(quality_value);
    let output = canvas
        .to_data_url_with_type_and_encoder_options("image/jpeg", &quality)
        .map_err(|_| "Не удалось сжать изображение".to_string())?;
    Ok(PreparedImage {
        data_url: output,
        w: new_w,
        h: new_h,
    })
}

async fn compress_image(data_url: &str) -> Result<PreparedImage, String> {
    resize_image(data_url, 1600.0, 0.84).await
}

/// Небольшой аватар чата/канала: квадрат до 256 px в JPEG data URL.
pub async fn prepare_avatar(file: &File) -> Result<String, String> {
    if file.size() > 8_000_000.0 {
        return Err("Аватар слишком большой (до 8 МБ)".into());
    }
    let data_url = blob_to_data_url(file).await?;
    match resize_image(&data_url, 256.0, 0.82).await {
        Ok(image) => Ok(image.data_url),
        Err(error) => Err(error),
    }
}

pub async fn prepare_photo(file: &File) -> Result<PreparedImage, String> {
    if file.size() > MAX_PHOTO_BYTES {
        return Err("Фото слишком большое (до 25 МБ)".into());
    }
    let data_url = blob_to_data_url(file).await?;
    let mime = file.type_();
    if mime == "image/gif" && file.size() < 2_500_000.0 {
        return Ok(PreparedImage {
            data_url,
            w: 0,
            h: 0,
        });
    }
    match compress_image(&data_url).await {
        Ok(image) => Ok(image),
        Err(_) => {
            if data_url.len() < 4_000_000 {
                Ok(PreparedImage {
                    data_url,
                    w: 0,
                    h: 0,
                })
            } else {
                Err("Не удалось обработать изображение".into())
            }
        }
    }
}

pub async fn prepare_video(file: &File) -> Result<String, String> {
    if file.size() > MAX_VIDEO_BYTES {
        return Err("Видео слишком большое (до 25 МБ)".into());
    }
    blob_to_data_url(file).await
}

/// Фото для баннера профиля: уменьшаем до ширины 1280 px и JPEG под лимит сервера.
pub async fn prepare_banner_photo(file: &File) -> Result<String, String> {
    if file.size() > 12_000_000.0 {
        return Err("Фото слишком большое (до 12 МБ)".into());
    }
    let data_url = blob_to_data_url(file).await?;
    let mut last_error = "Не удалось обработать фото (JPG, PNG или WebP)".to_string();
    for (side, quality) in [(1280.0, 0.82), (960.0, 0.72)] {
        match resize_image(&data_url, side, quality).await {
            Ok(image) => {
                let body_len = image
                    .data_url
                    .find(',')
                    .map(|index| image.data_url.len().saturating_sub(index + 1))
                    .unwrap_or(image.data_url.len());
                if body_len * 3 / 4 <= 2_000_000 {
                    return Ok(image.data_url);
                }
                last_error = "Фото не удалось уменьшить до 2 МБ".into();
            }
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

/// Видео для баннера профиля: только короткий ролик в пределах лимита сервера.
pub async fn prepare_banner_video(file: &File) -> Result<String, String> {
    if file.size() > 4_000_000.0 {
        return Err("Видео для баннера слишком большое (до 4 МБ)".into());
    }
    blob_to_data_url(file).await
}

pub async fn prepare_file(file: &File) -> Result<String, String> {
    if file.size() > MAX_FILE_BYTES {
        return Err("Файл слишком большой (до 30 МБ)".into());
    }
    blob_to_data_url(file).await
}

pub fn download_data_url(name: &str, data_url: &str) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Ok(element) = document.create_element("a") else {
        return;
    };
    let Ok(anchor) = element.dyn_into::<HtmlAnchorElement>() else {
        return;
    };
    anchor.set_href(data_url);
    anchor.set_download(name);
    if let Some(body) = document.body() {
        let _ = body.append_child(&anchor);
    }
    anchor.click();
    let _ = anchor.remove();
}

/* ------------------------------ запись медиа ------------------------ */

pub struct RecordedMedia {
    pub data_url: String,
    pub mime: String,
    pub size: u64,
}

pub struct Recording {
    stream: MediaStream,
    recorder: MediaRecorder,
    chunks: Rc<RefCell<Vec<Blob>>>,
    stop_promise: js_sys::Promise,
    stop_resolver: Rc<RefCell<Option<js_sys::Function>>>,
    mime: String,
    stopped: Rc<Cell<bool>>,
    _on_data: Closure<dyn FnMut(BlobEvent)>,
    _on_stop: Closure<dyn FnMut(web_sys::Event)>,
    _on_error: Closure<dyn FnMut(web_sys::Event)>,
}

fn stop_stream_tracks(stream: &MediaStream) {
    let tracks = stream.get_tracks();
    for index in 0..tracks.length() {
        if let Ok(track) = tracks.get(index).dyn_into::<MediaStreamTrack>() {
            track.stop();
        }
    }
}

fn pick_mime(video: bool) -> String {
    let candidates: &[&str] = if video {
        &[
            "video/webm;codecs=vp9,opus",
            "video/webm;codecs=vp8,opus",
            "video/webm",
            "video/mp4",
        ]
    } else {
        &[
            "audio/webm;codecs=opus",
            "audio/webm",
            "audio/mp4",
            "audio/ogg;codecs=opus",
        ]
    };
    for candidate in candidates {
        if MediaRecorder::is_type_supported(candidate) {
            return (*candidate).to_string();
        }
    }
    String::new()
}

pub fn start_recording(stream: &MediaStream, video: bool) -> Result<Recording, String> {
    let mime = pick_mime(video);
    let options = MediaRecorderOptions::new();
    if !mime.is_empty() {
        options.set_mime_type(&mime);
    }
    if video {
        options.set_video_bits_per_second(650_000);
        options.set_audio_bits_per_second(64_000);
    } else {
        options.set_audio_bits_per_second(64_000);
    }
    let recorder = MediaRecorder::new_with_media_stream_and_media_recorder_options(stream, &options)
        .map_err(|_| "Запись не поддерживается этим устройством".to_string())?;
    let chunks: Rc<RefCell<Vec<Blob>>> = Rc::new(RefCell::new(Vec::new()));
    let stop_resolver: Rc<RefCell<Option<js_sys::Function>>> = Rc::new(RefCell::new(None));
    let stop_promise = {
        let slot = stop_resolver.clone();
        js_sys::Promise::new(&mut |resolve, _reject| {
            *slot.borrow_mut() = Some(resolve.clone());
        })
    };

    let chunks_for_data = chunks.clone();
    let on_data = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
        if let Some(blob) = event.data() {
            if blob.size() > 0.0 {
                chunks_for_data.borrow_mut().push(blob);
            }
        }
    });
    recorder.set_ondataavailable(Some(on_data.as_ref().unchecked_ref()));

    let resolver_for_stop = stop_resolver.clone();
    let on_stop = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
        if let Some(resolve) = resolver_for_stop.borrow_mut().take() {
            let _ = resolve.call0(&JsValue::UNDEFINED);
        }
    });
    recorder.set_onstop(Some(on_stop.as_ref().unchecked_ref()));

    let resolver_for_error = stop_resolver.clone();
    let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
        if let Some(resolve) = resolver_for_error.borrow_mut().take() {
            let _ = resolve.call0(&JsValue::UNDEFINED);
        }
    });
    recorder.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    recorder
        .start()
        .map_err(|_| "Не удалось начать запись".to_string())?;
    let recorder_mime = recorder.mime_type();
    Ok(Recording {
        stream: stream.clone(),
        recorder,
        chunks,
        stop_promise,
        stop_resolver,
        mime: if recorder_mime.is_empty() {
            mime
        } else {
            recorder_mime
        },
        stopped: Rc::new(Cell::new(false)),
        _on_data: on_data,
        _on_stop: on_stop,
        _on_error: on_error,
    })
}

impl Recording {
    /// Останавливает запись и возвращает готовое вложение в виде data URL.
    pub async fn stop(self) -> Result<RecordedMedia, String> {
        if self.stopped.replace(true) {
            return Err("Запись уже остановлена".into());
        }
        let promise = self.stop_promise.clone();
        // Если дорожки уже остановлены, stop() может вернуть ошибку — это не страшно.
        let _ = self.recorder.stop();
        let _ = JsFuture::from(promise).await;
        stop_stream_tracks(&self.stream);
        let parts = js_sys::Array::new();
        let mut total = 0.0_f64;
        {
            let chunks = self.chunks.borrow();
            for blob in chunks.iter() {
                total += blob.size();
                let value: &JsValue = blob.unchecked_ref();
                parts.push(value);
            }
        }
        if total <= 0.0 {
            return Err("Запись пуста".into());
        }
        let parts_js: JsValue = parts.into();
        let bag = BlobPropertyBag::new();
        bag.set_type(&self.mime);
        let blob = Blob::new_with_blob_sequence_and_options(&parts_js, &bag)
            .map_err(|_| "Не удалось собрать запись".to_string())?;
        let data_url = blob_to_data_url(&blob).await?;
        Ok(RecordedMedia {
            data_url,
            mime: self.mime.clone(),
            size: blob.size() as u64,
        })
    }

    /// Отменяет запись и освобождает камеру/микрофон без чтения данных.
    pub fn cancel(self) {
        if !self.stopped.replace(true) {
            let _ = self.recorder.stop();
        }
        stop_stream_tracks(&self.stream);
        let _ = self.stop_resolver.borrow_mut().take();
    }
}

fn device_error(error: &JsValue, video: bool) -> String {
    let name = js_sys::Reflect::get(error, &JsValue::from_str("name"))
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_default();
    let target = if video { "камере" } else { "микрофону" };
    match name.as_str() {
        "NotAllowedError" | "PermissionDeniedError" | "SecurityError" => {
            format!("Разрешите доступ к {target} в настройках")
        }
        "NotFoundError" | "DevicesNotFoundError" => {
            format!("Устройство не найдено: проверьте {}", if video { "камеру" } else { "микрофон" })
        }
        "NotReadableError" | "TrackStartError" => {
            format!("{} занят другим приложением", if video { "Камера" } else { "Микрофон" })
        }
        _ => format!(
            "Не удалось получить доступ к {target}. Проверьте разрешения"
        ),
    }
}

async fn request_media(constraints: &MediaStreamConstraints, video: bool) -> Result<MediaStream, String> {
    let window = web_sys::window().ok_or_else(|| "Окно недоступно".to_string())?;
    let devices = window
        .navigator()
        .media_devices()
        .map_err(|_| {
            if video {
                "Камера недоступна в этом браузере".to_string()
            } else {
                "Микрофон недоступен в этом браузере".to_string()
            }
        })?;
    let promise = devices
        .get_user_media_with_constraints(constraints)
        .map_err(|_| {
            if video {
                "Камера недоступна в этом браузере".to_string()
            } else {
                "Микрофон недоступен в этом браузере".to_string()
            }
        })?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|error| device_error(&error, video))?;
    value
        .dyn_into::<MediaStream>()
        .map_err(|_| "Не удалось получить поток устройства".to_string())
}

pub async fn camera_stream() -> Result<MediaStream, String> {
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio_bool(true);
    let video = js_sys::JSON::parse(
        r#"{"facingMode":"user","width":{"ideal":480},"height":{"ideal":480}}"#,
    )
    .map_err(|_| "Камера недоступна".to_string())?;
    constraints.set_video(&video);
    request_media(&constraints, true).await
}

pub async fn microphone_stream() -> Result<MediaStream, String> {
    let constraints = MediaStreamConstraints::new();
    let audio = js_sys::JSON::parse(
        r#"{"echoCancellation":true,"noiseSuppression":true,"autoGainControl":true}"#,
    )
    .map_err(|_| "Микрофон недоступен".to_string())?;
    constraints.set_audio(&audio);
    constraints.set_video_bool(false);
    request_media(&constraints, false).await
}

pub fn stop_stream(stream: &MediaStream) {
    stop_stream_tracks(stream);
}
