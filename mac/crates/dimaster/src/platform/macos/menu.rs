//! Построитель нативного главного меню AppKit (`NSMenu`).
//!
//! Без системного меню в macOS перестают работать стандартные сочетания
//! `Cmd+Q`, `Cmd+W`, `Cmd+M`, `Cmd+C`, `Cmd+V`, `Cmd+N`, `Cmd+F` и панель
//! управления окнами.

use objc2::rc::Retained;
use objc2::{MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::{MainThreadMarker, NSString};

/// Устанавливает главное меню приложения (App, Edit, View, Window).
pub(crate) fn install_main_menu(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    let menu_bar = NSMenu::new(mtm);
    menu_bar.addItem(&submenu_item(mtm, build_app_menu(mtm)));
    menu_bar.addItem(&submenu_item(mtm, build_edit_menu(mtm)));
    menu_bar.addItem(&submenu_item(mtm, build_view_menu(mtm)));
    menu_bar.addItem(&submenu_item(mtm, build_window_menu(mtm)));
    app.setMainMenu(Some(&menu_bar));
}

fn submenu_item(mtm: MainThreadMarker, submenu: Retained<NSMenu>) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setSubmenu(Some(&submenu));
    item
}

fn new_menu(mtm: MainThreadMarker, title: &str) -> Retained<NSMenu> {
    NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title))
}

fn add_action_item(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    title: &str,
    action: objc2::runtime::Sel,
    key: &str,
    mods: NSEventModifierFlags,
) {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(key),
        )
    };
    item.setKeyEquivalentModifierMask(mods);
    menu.addItem(&item);
}

fn build_app_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = new_menu(mtm, "DimaSter");
    let cmd = NSEventModifierFlags::Command;
    add_action_item(mtm, &menu, "New Window", sel!(newWindow:), "n", cmd);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_action_item(mtm, &menu, "Hide DimaSter", sel!(hide:), "h", cmd);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_action_item(mtm, &menu, "Quit DimaSter", sel!(terminate:), "q", cmd);
    menu
}

fn build_edit_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = new_menu(mtm, "Edit");
    let cmd = NSEventModifierFlags::Command;
    add_action_item(mtm, &menu, "Copy", sel!(copy:), "c", cmd);
    add_action_item(mtm, &menu, "Paste", sel!(paste:), "v", cmd);
    add_action_item(mtm, &menu, "Select All", sel!(selectAll:), "a", cmd);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_action_item(mtm, &menu, "Find…", sel!(performFindPanelAction:), "f", cmd);
    menu
}

fn build_view_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = new_menu(mtm, "View");
    let fs_mods = NSEventModifierFlags::Command | NSEventModifierFlags::Control;
    add_action_item(
        mtm,
        &menu,
        "Toggle Full Screen",
        sel!(toggleFullScreen:),
        "f",
        fs_mods,
    );
    menu
}

fn build_window_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = new_menu(mtm, "Window");
    let cmd = NSEventModifierFlags::Command;
    add_action_item(mtm, &menu, "Minimize", sel!(performMiniaturize:), "m", cmd);
    add_action_item(mtm, &menu, "Close Window", sel!(performClose:), "w", cmd);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_action_item(
        mtm,
        &menu,
        "Zoom",
        sel!(performZoom:),
        "",
        NSEventModifierFlags::empty(),
    );
    menu
}
