mod app;
mod browser;
mod card;
mod light;
mod quote;
mod saved;
mod wall;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
