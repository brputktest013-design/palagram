mod app;
mod firebase;
mod gift_bg;
mod gift_catalog;
mod icons;
mod media;
mod model;
mod storage;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::app_root);
}
