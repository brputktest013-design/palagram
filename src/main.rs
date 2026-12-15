mod app;
mod firebase;
mod icons;
mod media;
mod model;
mod storage;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::app_root);
}
