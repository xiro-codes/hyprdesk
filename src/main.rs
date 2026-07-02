use dirs::desktop_dir;
use glib::clone;
use gtk4::{
    prelude::*, Application, ApplicationWindow, Box, Button, Entry, FlowBox, FlowBoxChild, GestureClick, Image, Label,
    Orientation, Popover, ScrolledWindow, SelectionMode, Align,
};
use gtk4_layer_shell::{Edge, Layer, LayerShell};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

const APP_ID: &str = "org.tod.hypr-desktop";

#[derive(Clone)]
struct ClipboardState {
    path: Option<PathBuf>,
    is_cut: bool,
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    let window = ApplicationWindow::new(app);

    // Setup layer shell
    window.init_layer_shell();
    window.set_layer(Layer::Bottom); // Use Bottom or Background
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Bottom, true);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Right, true);
    window.set_exclusive_zone(0);

    let scrolled_window = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .build();

    let flow_box = FlowBox::builder()
        .valign(Align::Start)
        .halign(Align::Start)
        .selection_mode(SelectionMode::None)
        .max_children_per_line(20) // Give it enough room
        .column_spacing(24)
        .row_spacing(24)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();

    scrolled_window.set_child(Some(&flow_box));
    window.set_child(Some(&scrolled_window));

    // Load custom CSS to ensure transparency
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        r#"
        window, .desktop-window, scrolledwindow, viewport, flowbox {
            background-color: transparent;
            background-image: none;
            border: none;
            box-shadow: none;
        }
        flowboxchild {
            padding: 8px;
            border-radius: 8px;
        }
        flowboxchild:hover {
            background-color: rgba(255, 255, 255, 0.2);
        }
        .flat {
            border: none;
            background-color: transparent;
            box-shadow: none;
        }
        .flat:hover {
            background-color: rgba(0, 0, 0, 0.1);
        }
        "#,
    );
    gtk4::style_context_add_provider_for_display(
        &gtk4::gdk::Display::default().expect("Could not connect to a display."),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let clipboard = Rc::new(RefCell::new(ClipboardState {
        path: None,
        is_cut: false,
    }));

    // Right-click on background (ScrolledWindow)
    let bg_gesture = GestureClick::new();
    bg_gesture.set_button(3); // Right click
    bg_gesture.connect_pressed(clone!(
        #[strong] flow_box,
        #[strong] clipboard,
        move |gesture, _n_press, x, y| {
            let widget = gesture.widget().unwrap();
            show_bg_context_menu(&widget, &flow_box, &clipboard, x, y);
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    ));
    scrolled_window.add_controller(bg_gesture);

    // Populate desktop items
    if let Some(desktop_path) = desktop_dir() {
        refresh_desktop(&flow_box, desktop_path, &clipboard);
    } else {
        eprintln!("Could not find the desktop directory.");
    }

    window.present();
}

fn refresh_desktop(
    flow_box: &FlowBox,
    desktop_path: PathBuf,
    clipboard: &Rc<RefCell<ClipboardState>>,
) {
    // Clear existing children
    while let Some(child) = flow_box.first_child() {
        flow_box.remove(&child);
    }

    let entries = match fs::read_dir(&desktop_path) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("Failed to read desktop directory: {}", err);
            return;
        }
    };

    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();

    // Sort directories first, then files alphabetically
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

    for path in paths {
        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();

        let icon_name = if is_dir {
            "folder"
        } else {
            "text-x-generic" // Fallback file icon, could use gio::content_type to be more specific
        };

        let item_box = Box::builder()
            .orientation(Orientation::Vertical)
            .halign(Align::Center)
            .valign(Align::Center)
            .spacing(4)
            .build();

        let image = Image::builder()
            .icon_name(icon_name)
            .pixel_size(64) // Large icon size for desktop
            .build();

        let label = Label::builder()
            .label(&name)
            .max_width_chars(12)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .lines(2)
            .justify(gtk4::Justification::Center)
            .build();

        item_box.append(&image);
        item_box.append(&label);

        // Click gesture for double-click
        let left_gesture = GestureClick::new();
        left_gesture.set_button(1); // Left click
        left_gesture.set_propagation_phase(gtk4::PropagationPhase::Capture);
        
        let path_clone = path.clone();
        left_gesture.connect_pressed(clone!(
            #[strong]
            path_clone,
            move |gesture, n_press, _x, _y| {
                if n_press == 2 {
                    // Double click to open via systemd-run to detach from parent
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

        // Click gesture for context menu
        let right_gesture = GestureClick::new();
        right_gesture.set_button(3); // Right click
        right_gesture.set_propagation_phase(gtk4::PropagationPhase::Capture);
        
        let path_for_menu = path.clone();
        right_gesture.connect_pressed(clone!(
            #[strong] flow_box,
            #[strong] clipboard,
            #[strong] desktop_path,
            move |gesture, _n_press, x, y| {
                let widget = gesture.widget().unwrap();
                show_item_context_menu(&widget, path_for_menu.clone(), desktop_path.clone(), &flow_box, &clipboard, x, y);
                gesture.set_state(gtk4::EventSequenceState::Claimed);
            }
        ));

        let flow_child = FlowBoxChild::new();
        flow_child.set_size_request(100, 100);
        flow_child.set_halign(Align::Fill);
        flow_child.set_valign(Align::Fill);
        flow_child.set_child(Some(&item_box));
        flow_child.add_controller(left_gesture);
        flow_child.add_controller(right_gesture);
        
        flow_box.insert(&flow_child, -1);
    }
}

fn show_item_context_menu(
    widget: &gtk4::Widget,
    path: PathBuf,
    desktop_path: PathBuf,
    flow_box: &FlowBox,
    clipboard: &Rc<RefCell<ClipboardState>>,
    x: f64,
    y: f64,
) {
    let popover = Popover::new();
    popover.set_parent(widget);
    popover.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.set_has_arrow(false);

    let vbox = Box::new(Orientation::Vertical, 0);

    // Copy
    let btn_copy = Button::with_label("Copy");
    btn_copy.add_css_class("flat");
    btn_copy.connect_clicked(clone!(
        #[strong] path,
        #[strong] clipboard,
        #[strong] popover,
        move |_| {
            clipboard.borrow_mut().path = Some(path.to_path_buf());
            clipboard.borrow_mut().is_cut = false;
            popover.popdown();
        }
    ));

    // Cut
    let btn_cut = Button::with_label("Cut");
    btn_cut.add_css_class("flat");
    btn_cut.connect_clicked(clone!(
        #[strong] path,
        #[strong] clipboard,
        #[strong] popover,
        move |_| {
            clipboard.borrow_mut().path = Some(path.to_path_buf());
            clipboard.borrow_mut().is_cut = true;
            popover.popdown();
        }
    ));

    // Delete
    let btn_delete = Button::with_label("Delete");
    btn_delete.add_css_class("flat");
    btn_delete.connect_clicked(clone!(
        #[strong] path,
        #[strong] popover,
        #[strong] flow_box,
        #[strong] desktop_path,
        #[strong] clipboard,
        move |_| {
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else {
                let _ = fs::remove_file(&path);
            }
            refresh_desktop(&flow_box, desktop_path.to_path_buf(), &clipboard);
            popover.popdown();
        }
    ));

    // Rename
    let btn_rename = Button::with_label("Rename");
    btn_rename.add_css_class("flat");
    let widget_ref = widget.clone();
    btn_rename.connect_clicked(clone!(
        #[strong] path,
        #[strong] popover,
        #[strong] flow_box,
        #[strong] desktop_path,
        #[strong] clipboard,
        move |_| {
            popover.popdown();
            show_rename_popover(&widget_ref, path.clone(), desktop_path.clone(), &flow_box, &clipboard);
        }
    ));

    vbox.append(&btn_copy);
    vbox.append(&btn_cut);
    vbox.append(&btn_rename);
    vbox.append(&btn_delete);

    popover.set_child(Some(&vbox));
    popover.popup();
}

fn show_rename_popover(
    widget: &gtk4::Widget,
    path: PathBuf,
    desktop_path: PathBuf,
    flow_box: &FlowBox,
    clipboard: &Rc<RefCell<ClipboardState>>,
) {
    let popover = Popover::new();
    popover.set_parent(widget);
    
    let vbox = Box::new(Orientation::Vertical, 4);
    vbox.set_margin_top(8);
    vbox.set_margin_bottom(8);
    vbox.set_margin_start(8);
    vbox.set_margin_end(8);
    
    let entry = Entry::builder()
        .text(&*path.file_name().unwrap_or_default().to_string_lossy())
        .build();
    
    let btn_confirm = Button::with_label("Rename");
    btn_confirm.add_css_class("suggested-action");
    
    let path_clone = path.clone();
    let flow_box_clone = flow_box.clone();
    let desktop_path_clone = desktop_path.clone();
    let clipboard_clone = clipboard.clone();
    let popover_clone = popover.clone();
    let entry_clone = entry.clone();
    
    btn_confirm.connect_clicked(move |_| {
        let new_name = entry_clone.text();
        if !new_name.is_empty() {
            let new_path = desktop_path_clone.join(new_name.as_str());
            let _ = fs::rename(&path_clone, &new_path);
            refresh_desktop(&flow_box_clone, desktop_path_clone.clone(), &clipboard_clone);
        }
        popover_clone.popdown();
    });
    
    // Also trigger on Enter
    let path_clone2 = path.clone();
    let flow_box_clone2 = flow_box.clone();
    let desktop_path_clone2 = desktop_path.clone();
    let clipboard_clone2 = clipboard.clone();
    let popover_clone2 = popover.clone();
    let entry_clone2 = entry.clone();
    entry.connect_activate(move |_| {
        let new_name = entry_clone2.text();
        if !new_name.is_empty() {
            let new_path = desktop_path_clone2.join(new_name.as_str());
            let _ = fs::rename(&path_clone2, &new_path);
            refresh_desktop(&flow_box_clone2, desktop_path_clone2.clone(), &clipboard_clone2);
        }
        popover_clone2.popdown();
    });

    vbox.append(&entry);
    vbox.append(&btn_confirm);
    
    popover.set_child(Some(&vbox));
    popover.popup();
}

fn show_bg_context_menu(
    widget: &gtk4::Widget,
    flow_box: &FlowBox,
    clipboard: &Rc<RefCell<ClipboardState>>,
    x: f64,
    y: f64,
) {
    let desktop_path = if let Some(p) = desktop_dir() { p } else { return };
    
    let popover = Popover::new();
    popover.set_parent(widget);
    popover.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.set_has_arrow(false);

    let vbox = Box::new(Orientation::Vertical, 0);

    // Paste
    let btn_paste = Button::with_label("Paste");
    btn_paste.add_css_class("flat");
    let clip_state = clipboard.borrow().clone();
    btn_paste.set_sensitive(clip_state.path.is_some());
    btn_paste.connect_clicked(clone!(
        #[strong] popover,
        #[strong] flow_box,
        #[strong] clipboard,
        #[strong] desktop_path,
        move |_| {
            let state = clipboard.borrow().clone();
            if let Some(src_path) = state.path {
                let dest_path = desktop_path.join(src_path.file_name().unwrap());
                
                if state.is_cut {
                    let _ = fs::rename(&src_path, &dest_path);
                    clipboard.borrow_mut().path = None; // Clear after cut
                } else {
                    // Copy
                    if src_path.is_dir() {
                        let _ = Command::new("cp")
                            .args(["-r", &src_path.to_string_lossy(), &dest_path.to_string_lossy()])
                            .status();
                    } else {
                        let _ = fs::copy(&src_path, &dest_path);
                    }
                }
                refresh_desktop(&flow_box, desktop_path.clone(), &clipboard);
            }
            popover.popdown();
        }
    ));

    // New File
    let btn_new_file = Button::with_label("New File");
    btn_new_file.add_css_class("flat");
    btn_new_file.connect_clicked(clone!(
        #[strong] popover,
        #[strong] flow_box,
        #[strong] desktop_path,
        #[strong] clipboard,
        move |_| {
            let dest = get_unique_path(&desktop_path, "New File", "");
            let _ = fs::File::create(dest);
            refresh_desktop(&flow_box, desktop_path.clone(), &clipboard);
            popover.popdown();
        }
    ));

    // New Folder
    let btn_new_folder = Button::with_label("New Folder");
    btn_new_folder.add_css_class("flat");
    btn_new_folder.connect_clicked(clone!(
        #[strong] popover,
        #[strong] flow_box,
        #[strong] desktop_path,
        #[strong] clipboard,
        move |_| {
            let dest = get_unique_path(&desktop_path, "New Folder", "");
            let _ = fs::create_dir(dest);
            refresh_desktop(&flow_box, desktop_path.clone(), &clipboard);
            popover.popdown();
        }
    ));

    vbox.append(&btn_paste);
    vbox.append(&btn_new_file);
    vbox.append(&btn_new_folder);

    popover.set_child(Some(&vbox));
    popover.popup();
}

fn get_unique_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut count = 0;
    loop {
        let name = if count == 0 {
            format!("{}{}", base, ext)
        } else {
            format!("{} ({}){}", base, count, ext)
        };
        let p = dir.join(&name);
        if !p.exists() {
            return p;
        }
        count += 1;
    }
}
