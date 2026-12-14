use crate::config::{Config, load_config};
use crate::menus::{show_bg_context_menu, show_item_context_menu};
use crate::state::ClipboardState;
use crate::utils::expand_path;

use glib::clone;
use gtk4::{
    Align, Application, ApplicationWindow, Box, GestureClick, Grid, Image, Label, Orientation,
    ScrolledWindow, prelude::*,
};
use gtk4_layer_shell::{Edge, Layer, LayerShell};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

pub fn build_ui(app: &Application) {
    let config = load_config();

    let window = ApplicationWindow::new(app);

    // Setup layer shell
    window.init_layer_shell();
    window.set_layer(Layer::Bottom); // Use Bottom or Background
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Bottom, true);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Right, true); // FULL screen
    window.set_exclusive_zone(0);

    let scrolled_window = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::External)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_width(false)
        .propagate_natural_height(false)
        .overlay_scrolling(true)
        .hexpand(true)
        .vexpand(true)
        .build();

    let main_grid = Grid::builder()
        .halign(Align::Fill)
        .valign(Align::Fill)
        .hexpand(true)
        .vexpand(true)
        .row_spacing(16)
        .column_spacing(16)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .column_homogeneous(true)
        .row_homogeneous(true)
        .build();

    scrolled_window.set_child(Some(&main_grid));
    window.set_child(Some(&scrolled_window));

    // Load custom CSS to ensure transparency
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(include_str!("style.css"));
    gtk4::style_context_add_provider_for_display(
        &gtk4::gdk::Display::default().expect("Could not connect to a display."),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let clipboard = Rc::new(RefCell::new(ClipboardState {
        path: None,
        is_cut: false,
    }));

    let bg_gesture = GestureClick::new();
    bg_gesture.set_button(3); // Right click
    bg_gesture.connect_pressed(clone!(
        #[strong]
        main_grid,
        #[strong]
        clipboard,
        #[strong]
        config,
        move |gesture, _n_press, x, y| {
            let widget = gesture.widget().unwrap();
            if let Some(first_folder) = config.folders.first() {
                let path = expand_path(&first_folder.path);
                show_bg_context_menu(&widget, path, &main_grid, &clipboard, &config, x, y);
            }
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    ));
    scrolled_window.add_controller(bg_gesture);

    refresh_panels(&main_grid, &config, &clipboard);

    window.present();
}

pub fn refresh_panels(main_grid: &Grid, config: &Config, clipboard: &Rc<RefCell<ClipboardState>>) {
    while let Some(child) = main_grid.first_child() {
        main_grid.remove(&child);
    }

    let mut index = 0;
    for folder_conf in &config.folders {
        let folder_path = expand_path(&folder_conf.path);

        if !folder_path.exists() || !folder_path.is_dir() {
            continue;
        }

        let panel = Box::builder()
            .orientation(Orientation::Vertical)
            .css_classes(vec!["folder-panel"])
            .hexpand(true)
            .vexpand(true)
            .build();

        let title_text = folder_conf.name.clone().unwrap_or_else(|| {
            folder_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        });

        let title = Label::builder()
            .label(&title_text)
            .halign(Align::Start)
            .css_classes(vec!["folder-title"])
            .build();
        panel.append(&title);

        let inner_grid = Grid::builder()
            .row_spacing(16)
            .column_spacing(16)
            .column_homogeneous(true)
            .hexpand(true)
            .build();

        populate_folder(
            &inner_grid,
            folder_path.clone(),
            main_grid,
            config,
            clipboard,
        );

        let inner_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .hexpand(true)
            .vexpand(true)
            .propagate_natural_width(false)
            .propagate_natural_height(false)
            .overlay_scrolling(true)
            .build();

        inner_scroll.set_child(Some(&inner_grid));
        panel.append(&inner_scroll);

        let panel_bg_gesture = GestureClick::new();
        panel_bg_gesture.set_button(3);
        panel_bg_gesture.connect_pressed(clone!(
            #[strong]
            main_grid,
            #[strong]
            clipboard,
            #[strong]
            config,
            #[strong]
            folder_path,
            move |gesture, _n_press, x, y| {
                let widget = gesture.widget().unwrap();
                show_bg_context_menu(
                    &widget,
                    folder_path.clone(),
                    &main_grid,
                    &clipboard,
                    &config,
                    x,
                    y,
                );
                gesture.set_state(gtk4::EventSequenceState::Claimed);
            }
        ));
        panel.add_controller(panel_bg_gesture);

        // 3 folders per row
        main_grid.attach(&panel, index % 3, index / 3, 1, 1);
        index += 1;
    }
}

pub fn populate_folder(
    inner_grid: &Grid,
    folder_path: PathBuf,
    main_grid: &Grid,
    config: &Config,
    clipboard: &Rc<RefCell<ClipboardState>>,
) {
    let entries = match fs::read_dir(&folder_path) {
        Ok(e) => e,
        Err(_) => return,
    };

    let mut paths: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();

    paths.sort_by(|a, b| {
        let a_is_dir = a.is_dir();
        let b_is_dir = b.is_dir();
        if a_is_dir && !b_is_dir {
            std::cmp::Ordering::Less
        } else if !a_is_dir && b_is_dir {
            std::cmp::Ordering::Greater
        } else {
            a.file_name().cmp(&b.file_name())
        }
    });

    let mut index = 0;
    for path in paths {
        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();

        let icon_name = if is_dir { "folder" } else { "text-x-generic" };

        let item_box = Box::builder()
            .orientation(Orientation::Vertical)
            .halign(Align::Center)
            .valign(Align::Start)
            .spacing(8)
            .css_classes(vec!["file-item"])
            .hexpand(true)
            .build();

        let image = Image::builder()
            .icon_name(icon_name)
            .pixel_size(48) // Medium icons for breathable grid
            .build();

        let label = Label::builder()
            .label(&name)
            .wrap(true)
            .wrap_mode(gtk4::pango::WrapMode::WordChar)
            .max_width_chars(12)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .lines(2)
            .justify(gtk4::Justification::Center)
            .halign(Align::Center)
            .build();

        item_box.append(&image);
        item_box.append(&label);

        let left_gesture = GestureClick::new();
        left_gesture.set_button(1);
        left_gesture.set_propagation_phase(gtk4::PropagationPhase::Capture);

        let path_clone = path.clone();
        left_gesture.connect_pressed(clone!(
            #[strong]
            path_clone,
            move |gesture, n_press, _x, _y| {
                if n_press == 2 {
                    if let Err(err) = Command::new("systemd-run")
                        .args(["--user", "xdg-open", &path_clone.to_string_lossy()])
                        .spawn()
                    {
                        eprintln!("Failed to open {:?}: {}", path_clone, err);
                    }
                    gesture.set_state(gtk4::EventSequenceState::Claimed);
                }
            }
        ));

        let right_gesture = GestureClick::new();
        right_gesture.set_button(3);
        right_gesture.set_propagation_phase(gtk4::PropagationPhase::Capture);

        let path_for_menu = path.clone();
        let folder_path_for_menu = folder_path.clone();
        right_gesture.connect_pressed(clone!(
            #[strong]
            main_grid,
            #[strong]
            clipboard,
            #[strong]
            config,
            move |gesture, _n_press, x, y| {
                let widget = gesture.widget().unwrap();
                show_item_context_menu(
                    &widget,
                    path_for_menu.clone(),
                    folder_path_for_menu.clone(),
                    &main_grid,
                    &clipboard,
                    &config,
                    x,
                    y,
                );
                gesture.set_state(gtk4::EventSequenceState::Claimed);
            }
        ));

        item_box.add_controller(left_gesture);
        item_box.add_controller(right_gesture);

        // 3 items per row inside the folder
        inner_grid.attach(&item_box, index % 3, index / 3, 1, 1);
        index += 1;
    }
}
