mod app;
mod browser;
mod light;
mod quote;
mod saved;
mod wall;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
