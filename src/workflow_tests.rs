use super::*;
use eframe::App as _;

fn demo() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), true);
    (app, ctx)
}

// Inspect the actual visible labels, including clipping by the terminal panel.
fn screen(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Pos2)> {
    render(app, ctx, egui::vec2(1100., 720.), events)
}

fn render(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Pos2)> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let output = ctx.run(input, |ctx| {
        app.update(ctx, &mut eframe::Frame::_new_kittest())
    });
    output
        .shapes
        .into_iter()
        .filter_map(|s| {
            let egui::Shape::Text(text) = s.shape else {
                return None;
            };
            let rect = text.visual_bounding_rect();
            s.clip_rect
                .contains_rect(rect)
                .then(|| (text.galley.text().to_owned(), rect.center()))
        })
        .collect()
}

fn press(app: &mut App, ctx: &egui::Context, label: &str) -> egui::Event {
    let pos = screen(app, ctx, vec![])
        .into_iter()
        .find(|(s, _)| s == label)
        .unwrap_or_else(|| panic!("Missing visible control {label}"))
        .1;
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    screen(app, ctx, vec![egui::Event::PointerMoved(pos), button(true)]);
    button(false)
}

fn click(app: &mut App, ctx: &egui::Context, label: &str) {
    let release = press(app, ctx, label);
    screen(app, ctx, vec![release]);
}

#[test]
fn fresh_book_saves_without_starting_and_shows_exact_target() {
    let (mut app, ctx) = demo();
    app.book = Book::default();
    app.selected = None;
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "+ Add device");
    let edit = app.editor.as_mut().unwrap();
    edit.device.alias = "lab".into();
    edit.device.host = "lab.example".into();
    edit.device.user = "sam".into();
    edit.port = "2222".into();
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Save device");
    let view = screen(&mut app, &ctx, vec![]);
    assert_eq!(app.selected.as_deref(), Some("lab"));
    assert!(view.iter().any(|(s, _)| s.contains("sam@lab.example:2222")));
    assert!(!view.iter().any(|(s, _)| s == "SSH terminal"));
}

#[test]
fn hidden_selection_requires_clear_or_explicit_selection() {
    let (mut app, ctx) = demo();
    for query in ["pve", "no-such-device"] {
        app.query = query.into();
        let view = screen(&mut app, &ctx, vec![]);
        assert_eq!(app.selected.as_deref(), Some("fedora"));
        assert!(!view.iter().any(|(s, _)| matches!(
            s.as_str(),
            "Preview terminal" | "Copy command" | "Edit device" | "Set up SSH"
        )));
        click(&mut app, &ctx, "Clear search");
        assert!(app.query.is_empty());
        assert_eq!(app.selected.as_deref(), Some("fedora"));
    }
    app.query = "pve".into();
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Proxmox Mini");
    assert_eq!(app.selected.as_deref(), Some("pve"));
    click(&mut app, &ctx, "Preview terminal");
    let view = screen(&mut app, &ctx, vec![]);
    assert!(
        view.iter()
            .any(|(s, _)| s.contains("alex@proxmox-mini.example:22"))
    );
    click(&mut app, &ctx, "Collapse");
    click(&mut app, &ctx, "Return to preview");
    let view = screen(&mut app, &ctx, vec![]);
    assert_eq!(
        view.iter()
            .filter(|(s, _)| s.ends_with(" · Preview"))
            .count(),
        1
    );
    assert!(view.iter().any(|(s, _)| s == "Proxmox Mini · Preview"));

    let release = press(&mut app, &ctx, "Return to preview");
    app.terminal = Default::default(); // The tab vanished before pointer-up.
    screen(&mut app, &ctx, vec![release]);
    let view = screen(&mut app, &ctx, vec![]);
    assert!(!view.iter().any(|(s, _)| s == "SSH terminal"));
}

#[test]
fn reload_does_not_substitute_another_device() {
    let (mut app, ctx) = demo();
    let mut book = demo_book();
    let reload = |app: &mut App, book: &Book| {
        let file = tempfile::NamedTempFile::new().unwrap();
        serde_json::to_writer(&file, book).unwrap();
        app.path = Some(file.path().into());
        app.reload_inventory(&ctx).unwrap();
        app.path = None;
    };
    app.routes
        .insert("fedora".into(), (Route::Lan, book.devices[0].lan.clone()));
    reload(&mut app, &book);
    assert_eq!(connection_route(&app.routes, &book.devices[0]), Route::Lan);
    book.devices[0].user = "sam".into();
    reload(&mut app, &book);
    assert_eq!(app.selected, None);
    app.selected = Some("fedora".into());
    book.devices.remove(0);
    reload(&mut app, &book);
    assert_eq!(app.selected, None);
    let view = screen(&mut app, &ctx, vec![]);
    assert!(!view.iter().any(|(s, _)| s == "Preview terminal"));
}

#[test]
fn changing_target_during_a_click_cannot_open_the_replacement() {
    let (mut app, ctx) = demo();
    screen(&mut app, &ctx, vec![]);
    let release = press(&mut app, &ctx, "Preview terminal");
    app.book.devices[0].user = "sam".into();
    screen(&mut app, &ctx, vec![release]);
    let view = screen(&mut app, &ctx, vec![]);
    assert!(
        view.iter()
            .any(|(s, _)| s.contains("sam@framework-desktop.example:22"))
    );
    assert!(!view.iter().any(|(s, _)| s == "SSH terminal"));
}

#[test]
fn compact_window_keeps_a_result_and_return_visible() {
    let (mut app, ctx) = demo();
    app.terminal.start(&app.book.devices[0], Route::Saved, true);
    let size = egui::vec2(675., 460.);
    render(&mut app, &ctx, size, vec![]);
    let view = render(&mut app, &ctx, size, vec![]);
    assert!(
        view.iter()
            .any(|(s, p)| s == "Framework Desktop" && p.x < 318.)
    );
    assert!(view.iter().any(|(s, _)| s == "Return to preview"));
    assert!(
        view.iter()
            .any(|(s, _)| s.starts_with("alex@framework-desktop.example:22 ·"))
    );
}

#[test]
fn terminal_divider_expands_and_restores_with_two_previews() {
    let (mut app, ctx) = demo();
    for device in &app.book.devices[..2] {
        app.terminal.start(device, Route::Saved, true);
    }
    let tall = egui::vec2(1254., 1307.);
    let mut frame = |size, events| render(&mut app, &ctx, size, events);
    frame(tall, vec![]);
    let panel = || egui::panel::PanelState::load(&ctx, "homeops-terminal".into()).unwrap().rect;
    assert!((panel().height() - 266.).abs() < 1.);
    let start = panel().center_top();
    let end = egui::pos2(start.x, 12.);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(tall, vec![egui::Event::PointerMoved(start), button(start, true)]);
    frame(tall, vec![egui::Event::PointerMoved(end)]);
    frame(tall, vec![button(end, false)]);
    let expanded = panel();
    assert!((0.79..=0.85).contains(&(expanded.height() / tall.y)));
    for size in [tall, egui::vec2(1100., 720.), tall, egui::vec2(675., 460.), tall] {
        frame(size, vec![]);
        let view = frame(size, vec![]);
        let y = |label: &str| view.iter().find(|(s, _)| s.starts_with(label))
            .unwrap_or_else(|| panic!("Missing {label} at {size:?}")).1.y;
        assert!(y("Settings") < y("Tabs  2/8"));
        assert!(y("Framework Desktop · Preview") < y("Return to preview"));
        assert!(y("Proxmox Mini · Preview") < y("Return to preview"));
        assert!(y("Return to preview") < y("SSH terminal"));
        assert!(y("Collapse") < size.y);
        if size == tall {
            assert!((y("SSH terminal") - expanded.top()).abs() < 25.);
        }
    }
}

#[test]
fn hidden_setup_draft_pauses_only_for_the_same_destination() {
    let (mut app, ctx) = demo();
    let original = app.book.devices[0].clone();
    app.setup = Some(ssh_setup::Setup::new(original.clone(), Route::Saved));
    app.query = "pve".into();
    screen(&mut app, &ctx, vec![]);
    let view = screen(&mut app, &ctx, vec![]);
    assert!(view.iter().any(|(s, _)| s == "SSH setup paused"));
    assert!(!view.iter().any(|(s, _)| s == "Open new SSH tab"));
    // Even an identical host string can now come from a different field.
    app.book.devices[0].host = original.tailscale;
    screen(&mut app, &ctx, vec![]);
    assert!(app.setup.is_none());
    app.query.clear();
    screen(&mut app, &ctx, vec![]);
    assert!(app.setup.is_none());
}

#[test]
fn known_tailscale_peer_stays_unchecked_even_with_another_saved_host() {
    let (mut app, ctx) = demo();
    app.book.devices[1].host = "other.example".into();
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Find on Tailscale");
    let known = app
        .discovery_rows
        .iter_mut()
        .find(|row| row.0.online)
        .unwrap();
    known.3 = true;
    let view = screen(&mut app, &ctx, vec![]);
    assert!(view.iter().any(|(s, _)| s.contains("Already saved as pve")));
    assert!(view.iter().any(|(s, _)| s.contains("Offline in Tailscale")));
    assert!(app.discovery_rows.iter().all(|row| !row.3));
    assert!(app.discovery_rx.is_none());
}

#[test]
fn fallback_source_and_quick_actions_survive_preview_and_route_changes() {
    let (mut app, ctx) = demo();
    let default = "alex@framework-desktop.example:22";
    let view = screen(&mut app, &ctx, vec![]);
    assert!(
        view.iter()
            .any(|(s, _)| s == &format!("{default} · Tailscale (default)"))
    );
    for label in [
        "Copy command",
        "Copy details",
        "Open in external terminal",
        "Set up SSH",
    ] {
        assert!(view.iter().any(|(s, _)| s == label), "{label}");
    }
    click(&mut app, &ctx, "Preview terminal");
    let device = &app.book.devices[0];
    app.routes
        .insert(device.alias.clone(), (Route::Lan, device.lan.clone()));
    let view = screen(&mut app, &ctx, vec![]);
    assert!(view.iter().any(|(s, _)| s == "alex@192.0.2.16:22 · LAN"));
    assert!(
        view.iter()
            .any(|(s, _)| s == &format!("{default}  |  Tailscale (default)"))
    );
    assert!(view.iter().any(|(s, _)| s == "Preview terminal"));
    app.selected = Some("laptop".into());
    let view = screen(&mut app, &ctx, vec![]);
    assert!(
        view.iter()
            .any(|(s, _)| s == "alex@192.0.2.40:22 · LAN (default)")
    );
}

#[test]
fn pin_round_trip_preserves_old_books_and_selection() {
    let (mut app, ctx) = demo();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.json");
    let original = serde_json::to_string(&app.book).unwrap();
    assert!(!original.contains("pinned"));
    std::fs::write(&path, &original).unwrap();
    (app.book, app.revision) = Book::read(&path).unwrap();
    app.path = Some(path.clone());
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Proxmox Mini");
    click(&mut app, &ctx, "☆ Pin");
    let (saved, _) = Book::read(&path).unwrap();
    assert!(saved.devices[1].pinned);
    assert_eq!(saved.devices[0].alias, "fedora");
    let view = screen(&mut app, &ctx, vec![]);
    let y = |label: &str| {
        view.iter()
            .find(|(s, p)| s == label && p.x < 304.)
            .unwrap()
            .1
            .y
    };
    assert!(y("★  Proxmox Mini") < y("Framework Desktop"));
    assert_eq!(app.selected.as_deref(), Some("pve"));
    assert!(app.routes.is_empty());
    click(&mut app, &ctx, "★ Unpin");
    assert_eq!(
        serde_json::to_string(&Book::read(&path).unwrap().0).unwrap(),
        original
    );
}

#[test]
fn search_arrows_enter_and_escape_are_local() {
    use egui::{Key, Modifiers};
    let (mut app, ctx) = demo();
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    screen(&mut app, &ctx, vec![]);
    screen(&mut app, &ctx, vec![key(Key::K, Modifiers::COMMAND)]);
    screen(&mut app, &ctx, vec![key(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(app.selected.as_deref(), Some("fedora"));
    screen(&mut app, &ctx, vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(app.selected.as_deref(), Some("pve"));
    screen(&mut app, &ctx, vec![key(Key::K, Modifiers::COMMAND)]);
    screen(&mut app, &ctx, vec![egui::Event::Text("sensor".into())]);
    assert_eq!(app.query, "sensor");
    let view = screen(&mut app, &ctx, vec![key(Key::Escape, Modifiers::NONE)]);
    assert!(app.query.is_empty());
    assert_eq!(app.selected.as_deref(), Some("pve"));
    assert!(!view.iter().any(|(s, _)| s == "SSH terminal"));
}

#[test]
fn collapsed_tab_switch_is_independent_of_search_and_route() {
    let (mut app, ctx) = demo();
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "LAN    192.0.2.16");
    click(&mut app, &ctx, "Preview terminal");
    app.query = "pve".into();
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Proxmox Mini");
    click(&mut app, &ctx, "Preview terminal");
    click(&mut app, &ctx, "Collapse");
    click(&mut app, &ctx, "Framework Desktop · Preview");
    let view = screen(&mut app, &ctx, vec![]);
    assert!(view.iter().any(|(s, _)| s == "alex@192.0.2.16:22  |  LAN"));
    assert!(view.iter().any(|(s, _)| s == "Keyboard off"));
    assert!(view.iter().any(|(s, _)| s == "Collapse"));
    assert_eq!(app.query, "pve");
    assert_eq!(app.selected.as_deref(), Some("pve"));
    assert_eq!(
        view.iter()
            .filter(|(s, _)| s.ends_with(" · Preview"))
            .count(),
        2
    );
}

fn cold_profile(path: &std::path::Path) -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let app = App::from_inventory(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        false,
        Some(path.to_owned()),
    );
    (app, ctx)
}

fn command(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    }
}

#[test]
fn cold_save_restart_filter_rename_and_undo_preserve_pinned_data() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("book.json");
    {
        let (mut app, ctx) = cold_profile(&path);
        let view = screen(&mut app, &ctx, vec![]);
        assert_eq!(view.iter().filter(|(s, _)| s == "+ Add device").count(), 1);
        click(&mut app, &ctx, "+ Add device");
        let edit = app.editor.as_mut().unwrap();
        edit.device.alias = "studio".into();
        edit.device.host = "studio.example".into();
        edit.device.user = "sam".into();
        edit.port = "70000".into();
        screen(&mut app, &ctx, vec![]);
        screen(&mut app, &ctx, vec![command(egui::Key::S)]);
        assert!(!path.exists());
        app.open_editor(Device::default(), None);
        let edit = app.editor.as_mut().unwrap();
        assert_eq!(edit.device.alias, "studio");
        edit.port = "2222".into();
        click(&mut app, &ctx, "Save device");
        click(&mut app, &ctx, "☆ Pin");
    }
    let (mut app, ctx) = cold_profile(&path);
    assert!(app.book.devices[0].pinned);
    app.query = "studio".into();
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Edit device");
    let edit = app.editor.as_mut().unwrap();
    edit.device.alias = "lab".into();
    edit.device.host = "lab.example".into();
    click(&mut app, &ctx, "Save device");
    assert!(app.query.is_empty());
    assert_eq!(app.selected.as_deref(), Some("lab"));
    let view = screen(&mut app, &ctx, vec![]);
    assert!(
        view.iter()
            .any(|(s, _)| s == "sam@lab.example:2222 · Saved host")
    );
    click(&mut app, &ctx, "Remove device");
    screen(&mut app, &ctx, vec![]);
    // The confirmation and background button share a label.
    let modal = screen(&mut app, &ctx, vec![]);
    let pos = modal
        .iter()
        .rev()
        .find(|(s, _)| s == "Remove device")
        .unwrap()
        .1;
    let pointer = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    screen(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(true)],
    );
    screen(&mut app, &ctx, vec![pointer(false)]);
    assert!(Book::read(&path).unwrap().0.devices.is_empty());
    app.query = "outside".into();
    click(&mut app, &ctx, "Undo last device removal");
    assert!(app.query.is_empty());
    let (mut restarted, ctx) = cold_profile(&path);
    assert!(restarted.book.devices[0].pinned);
    assert_eq!(restarted.book.devices[0].port, 2222);
    assert_eq!(restarted.selected.as_deref(), Some("lab"));
    let view = screen(&mut restarted, &ctx, vec![]);
    assert!(!view.iter().any(|(s, _)| s == "SSH terminal"));
}

#[test]
fn failed_inventory_load_remains_locked_until_a_valid_file_is_restored() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("book.json");
    std::fs::write(&path, b"{").unwrap();
    let (mut app, ctx) = cold_profile(&path);
    let labels = screen(&mut app, &ctx, vec![]);
    assert!(labels.iter().any(|(s, _)| s == "Inventory unavailable"));
    assert!(!labels.iter().any(|(s, _)| s == "+ Add device"));
    click(&mut app, &ctx, "Retry loading");
    assert!(app.locked && app.replace(Book::default()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"{");
    std::fs::rename(&path, temp.path().join("broken")).unwrap();
    click(&mut app, &ctx, "Retry loading");
    assert!(app.locked && !path.exists());
    std::fs::write(&path, serde_json::to_vec(&demo_book()).unwrap()).unwrap();
    click(&mut app, &ctx, "Retry loading");
    assert!(!app.locked && app.error.is_none());
    assert_eq!(app.selected, None);
    assert_eq!(app.book.devices.len(), 4);
    click(&mut app, &ctx, "Proxmox Mini");
    click(&mut app, &ctx, "☆ Pin");
    assert!(Book::read(&path).unwrap().0.devices[1].pinned);
}

#[test]
fn save_conflict_reloads_inside_editor_without_losing_either_change() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("book.json");
    let (mut app, ctx) = cold_profile(&path);
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "+ Add device");
    let edit = app.editor.as_mut().unwrap();
    edit.device = Device {
        alias: "extra".into(),
        user: "sam".into(),
        host: "extra.example".into(),
        ..Device::default()
    };
    demo_book().save(&path, &Revision::default()).unwrap();
    click(&mut app, &ctx, "Save device");
    assert!(app.inventory_conflict);
    let view = screen(&mut app, &ctx, vec![]);
    assert_eq!(
        view.iter()
            .filter(|(s, _)| s == "Reload saved inventory")
            .count(),
        1
    );
    click(&mut app, &ctx, "Reload saved inventory");
    assert_eq!(app.editor.as_ref().unwrap().device.alias, "extra");
    assert!(!app.inventory_conflict);
    screen(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Save device");
    let saved = Book::read(&path).unwrap().0;
    assert_eq!(saved.devices.len(), 5);
    assert_eq!(saved.devices[4].alias, "extra");
}

#[test]
fn search_requires_a_fresh_activation_and_reuses_the_named_tab() {
    let (mut app, ctx) = demo();
    let enter = |pressed, repeat| egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat,
        modifiers: egui::Modifiers::NONE,
    };
    for _ in 0..2 {
        screen(&mut app, &ctx, vec![command(egui::Key::K)]);
        screen(&mut app, &ctx, vec![egui::Event::Text("pve".into())]);
        screen(&mut app, &ctx, vec![enter(true, false)]);
        assert_eq!(app.selected.as_deref(), Some("pve"));
        let held = screen(&mut app, &ctx, vec![enter(true, true)]);
        assert!(!held.iter().any(|(s, _)| s == "SSH terminal"));
        screen(&mut app, &ctx, vec![enter(false, false)]);
        screen(&mut app, &ctx, vec![enter(true, false)]);
        let active = screen(&mut app, &ctx, vec![enter(false, false)]);
        assert!(active.iter().any(|(s, _)| s == "SSH terminal"));
        assert_eq!(
            active
                .iter()
                .filter(|(s, _)| s.ends_with(" · Preview"))
                .count(),
            1
        );
        click(&mut app, &ctx, "Collapse");
    }
}

#[test]
fn narrow_strip_reveals_latest_session_and_lists_hidden_destinations() {
    let (mut app, ctx) = demo();
    for d in &app.book.devices {
        app.terminal.start(d, Route::Saved, true);
    }
    let size = egui::vec2(675., 460.);
    let frame = |app: &mut App, events| render(app, &ctx, size, events);
    for _ in 0..3 {
        frame(&mut app, vec![]);
    }
    let labels = frame(&mut app, vec![]);
    assert!(labels.iter().any(|(s, _)| s == "Workshop Sensor · Preview"));
    let pos = labels
        .iter()
        .find(|(s, _)| s.starts_with("Tabs  4/8"))
        .unwrap()
        .1;
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut app, vec![egui::Event::PointerMoved(pos), button(true)]);
    frame(&mut app, vec![button(false)]);
    let view = frame(&mut app, vec![]);
    assert!(view.iter().any(|(s, _)| {
        s.contains("Framework Desktop · Preview\nalex@framework-desktop.example:22")
    }));
}

#[test]
fn compact_editor_scrolls_to_keyboard_fields_and_keeps_save_visible() {
    let (mut app, ctx) = demo();
    ctx.style_mut(|style| style.animation_time = 0.);
    let device = app.book.devices[0].clone();
    app.open_editor(device.clone(), Some(device));
    let mut frame = |events| render(&mut app, &ctx, egui::vec2(675., 460.), events);
    for _ in 0..3 {
        frame(vec![]);
    }
    let tab = |pressed| egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for index in 1..=10 {
        frame(vec![tab(true)]);
        frame(vec![tab(false)]);
        let visible = frame(vec![]);
        let has = |label: &str| visible.iter().any(|(s, _)| s == label);
        assert!(has("Save device") && has("Cancel"));
        if index == 8 {
            assert!(has("Tags") && has("Workstations"));
        } else if index == 10 {
            assert!(has("Notes"));
        }
    }
}
