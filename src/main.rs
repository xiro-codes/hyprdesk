mod config;
mod menus;
mod state;
mod ui;
mod utils;

use gtk4::{prelude::*, Application};

const APP_ID: &str = "org.tod.hypr-desktop";

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(ui::build_ui);
    app.run();
}
