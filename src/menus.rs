use crate::config::Config;
use crate::state::ClipboardState;
use crate::ui::refresh_panels;
use crate::utils::get_unique_path;

use glib::clone;
use gtk4::{prelude::*, Box, Button, Entry, Grid, Orientation, Popover};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

pub fn show_item_context_menu(
    widget: &gtk4::Widget,
    path: PathBuf,
    parent_folder_path: PathBuf,
    main_grid: &Grid,
    clipboard: &Rc<RefCell<ClipboardState>>,
    config: &Config,
    x: f64,
    y: f64,
) {
    let popover = Popover::new();
    popover.set_parent(widget);
    popover.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.set_has_arrow(false);
    popover.connect_closed(|p| p.unparent());

    let vbox = Box::new(Orientation::Vertical, 0);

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

    let btn_delete = Button::with_label("Delete");
    btn_delete.add_css_class("flat");
    btn_delete.connect_clicked(clone!(
        #[strong] path,
        #[strong] popover,
        #[strong] main_grid,
        #[strong] clipboard,
        #[strong] config,
        move |_| {
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else {
                let _ = fs::remove_file(&path);
            }
            refresh_panels(&main_grid, &config, &clipboard);
            popover.popdown();
        }
    ));

    let btn_rename = Button::with_label("Rename");
    btn_rename.add_css_class("flat");
    let widget_ref = widget.clone();
    btn_rename.connect_clicked(clone!(
        #[strong] path,
        #[strong] parent_folder_path,
        #[strong] popover,
        #[strong] main_grid,
        #[strong] clipboard,
        #[strong] config,
        move |_| {
            popover.popdown();
            show_rename_popover(
                &widget_ref,
                path.clone(),
                parent_folder_path.clone(),
                &main_grid,
                &clipboard,
                &config,
            );
        }
    ));

    vbox.append(&btn_copy);
    vbox.append(&btn_cut);
    vbox.append(&btn_rename);
    vbox.append(&btn_delete);

    popover.set_child(Some(&vbox));
    popover.popup();
}

pub fn show_rename_popover(
    widget: &gtk4::Widget,
    path: PathBuf,
    parent_folder_path: PathBuf,
    main_grid: &Grid,
    clipboard: &Rc<RefCell<ClipboardState>>,
    config: &Config,
) {
    let popover = Popover::new();
    popover.set_parent(widget);
    popover.connect_closed(|p| p.unparent());
    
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
    let main_grid_clone = main_grid.clone();
    let parent_folder_path_clone = parent_folder_path.clone();
    let clipboard_clone = clipboard.clone();
    let config_clone = config.clone();
    let popover_clone = popover.clone();
    let entry_clone = entry.clone();
    
    btn_confirm.connect_clicked(move |_| {
        let new_name = entry_clone.text();
        if !new_name.is_empty() {
            let new_path = parent_folder_path_clone.join(new_name.as_str());
            let _ = fs::rename(&path_clone, &new_path);
            refresh_panels(&main_grid_clone, &config_clone, &clipboard_clone);
        }
        popover_clone.popdown();
    });
    
    let path_clone2 = path.clone();
    let main_grid_clone2 = main_grid.clone();
    let parent_folder_path_clone2 = parent_folder_path.clone();
    let clipboard_clone2 = clipboard.clone();
    let config_clone2 = config.clone();
    let popover_clone2 = popover.clone();
    let entry_clone2 = entry.clone();
    
    entry.connect_activate(move |_| {
        let new_name = entry_clone2.text();
        if !new_name.is_empty() {
            let new_path = parent_folder_path_clone2.join(new_name.as_str());
            let _ = fs::rename(&path_clone2, &new_path);
            refresh_panels(&main_grid_clone2, &config_clone2, &clipboard_clone2);
        }
        popover_clone2.popdown();
    });

    vbox.append(&entry);
    vbox.append(&btn_confirm);
    
    popover.set_child(Some(&vbox));
    popover.popup();
}

pub fn show_bg_context_menu(
    widget: &gtk4::Widget,
    target_folder_path: PathBuf,
    main_grid: &Grid,
    clipboard: &Rc<RefCell<ClipboardState>>,
    config: &Config,
    x: f64,
    y: f64,
) {
    let popover = Popover::new();
    popover.set_parent(widget);
    popover.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.set_has_arrow(false);
    popover.connect_closed(|p| p.unparent());

    let vbox = Box::new(Orientation::Vertical, 0);

    let btn_paste = Button::with_label("Paste");
    btn_paste.add_css_class("flat");
    let clip_state = clipboard.borrow().clone();
    btn_paste.set_sensitive(clip_state.path.is_some());
    btn_paste.connect_clicked(clone!(
        #[strong] popover,
        #[strong] main_grid,
        #[strong] clipboard,
        #[strong] config,
        #[strong] target_folder_path,
        move |_| {
            let state = clipboard.borrow().clone();
            if let Some(src_path) = state.path {
                let dest_path = target_folder_path.join(src_path.file_name().unwrap());
                
                if state.is_cut {
                    let _ = fs::rename(&src_path, &dest_path);
                    clipboard.borrow_mut().path = None;
                } else {
                    if src_path.is_dir() {
                        let _ = Command::new("cp")
                            .args(["-r", &src_path.to_string_lossy(), &dest_path.to_string_lossy()])
                            .status();
                    } else {
                        let _ = fs::copy(&src_path, &dest_path);
                    }
                }
                refresh_panels(&main_grid, &config, &clipboard);
            }
            popover.popdown();
        }
    ));

    let btn_new_file = Button::with_label("New File");
    btn_new_file.add_css_class("flat");
    btn_new_file.connect_clicked(clone!(
        #[strong] popover,
        #[strong] main_grid,
        #[strong] config,
        #[strong] target_folder_path,
        #[strong] clipboard,
        move |_| {
            let dest = get_unique_path(&target_folder_path, "New File", "");
            let _ = fs::File::create(dest);
            refresh_panels(&main_grid, &config, &clipboard);
            popover.popdown();
        }
    ));

    let btn_new_folder = Button::with_label("New Folder");
    btn_new_folder.add_css_class("flat");
    btn_new_folder.connect_clicked(clone!(
        #[strong] popover,
        #[strong] main_grid,
        #[strong] config,
        #[strong] target_folder_path,
        #[strong] clipboard,
        move |_| {
            let dest = get_unique_path(&target_folder_path, "New Folder", "");
            let _ = fs::create_dir(dest);
            refresh_panels(&main_grid, &config, &clipboard);
            popover.popdown();
        }
    ));

    vbox.append(&btn_paste);
    vbox.append(&btn_new_file);
    vbox.append(&btn_new_folder);

    popover.set_child(Some(&vbox));
    popover.popup();
}
