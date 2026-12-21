//! Device navigation and connection review. The terminal owns its own target.
use super::*;
use egui::{Align, Button, Color32, Frame, Key, Label, Stroke, Ui, vec2};

fn section(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text)
            .size(11.)
            .strong()
            .color(theme::roles(ui.ctx()).accent)
            .extra_letter_spacing(1.2),
    );
}

fn surface(ui: &Ui, pad: i8) -> Frame {
    let colors = theme::roles(ui.ctx());
    Frame::new()
        .fill(colors.panel)
        .corner_radius(10)
        .inner_margin(pad)
        .stroke(Stroke::new(1_f32, colors.border.gamma_multiply(0.26)))
}

// Keep the high-contrast keyboard and hover outlines in every palette.
pub(super) fn controls(ui: &mut Ui) {
    let colors = theme::roles(ui.ctx());
    ui.spacing_mut().button_padding = vec2(8., 4.);
    let state = &mut ui.visuals_mut().widgets.inactive;
    state.bg_stroke.color = colors.border.gamma_multiply(0.42);
    state.corner_radius = egui::CornerRadius::same(6);
}

struct SearchInput {
    focused: bool,
    step: isize,
    enter: bool,
    shortcut: bool,
}

impl App {
    pub(super) fn header(&mut self, ctx: &egui::Context) {
        let colors = theme::roles(ctx);
        egui::TopBottomPanel::top("top")
            .frame(
                Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .fill(colors.panel),
            )
            .show(ctx, |ui| {
                controls(ui);
                ui.horizontal(|ui| {
                    if let Some(icon) = &self.header_icon {
                        ui.add(
                            egui::Image::new((icon.id(), vec2(34., 34.)))
                                .alt_text("DrakOps dragon icon"),
                        );
                    }
                    ui.label(RichText::new("DrakOps").size(23.).strong());
                    if ui.available_width() > 680. {
                        ui.separator();
                        ui.label(RichText::new("Session desk").size(16.).color(colors.muted));
                    }
                    if self.path.is_none() && !self.locked {
                        ui.label(
                            RichText::new("DEMO  /  OFFLINE")
                                .size(11.)
                                .color(colors.accent),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().interact_size.y = 26.;
                        ui.menu_button("Settings", |ui| {
                            let mut enabled = self.book.copy_on_select;
                            if ui
                                .add_enabled(
                                    !self.locked,
                                    egui::Checkbox::new(&mut enabled, "Copy on select (terminal)"),
                                )
                                .on_hover_text("Copy highlighted terminal text on mouse release.")
                                .changed()
                            {
                                let mut book = self.book.clone();
                                book.copy_on_select = enabled;
                                let result = self
                                    .replace(book)
                                    .map(|_| "Terminal copy preference saved.".into());
                                self.report(result);
                            }
                            ui.separator();
                            if ui.button("About").clicked() {
                                self.show_about = true;
                                ui.close();
                            }
                        });

                        if self.locked {
                            return;
                        }
                        let mut selected = self.book.theme.clone();
                        ComboBox::from_id_salt("theme")
                            .width(152.)
                            .selected_text(&theme::find(&selected).name)
                            .show_ui(ui, |ui| {
                                for (i, t) in theme::inventory().iter().enumerate() {
                                    if i == 0 || theme::inventory()[i - 1].group != t.group {
                                        ui.weak(&t.group);
                                    }
                                    ui.selectable_value(&mut selected, t.id.clone(), &t.name);
                                }
                            });
                        ui.label("Theme");
                        if selected != self.book.theme {
                            self.apply_theme(ctx, selected);
                        }
                    });
                });
            });
    }

    fn search_available(&self) -> bool {
        self.editor.is_none()
            && self.removing.is_none()
            && !self.show_import
            && !self.show_discovery
            && !self.lan.open
            && !self.show_about
            && self.setup.is_none()
            && self.terminal.local_shortcuts()
    }

    pub(super) fn sidebar(&mut self, ctx: &egui::Context) {
        let colors = theme::roles(ctx);
        egui::SidePanel::left("devices")
            .default_width(304.)
            .width_range(245.0..=400.0)
            .frame(
                Frame::new()
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .fill(colors.panel),
            )
            .show(ctx, |ui| {
                controls(ui);
                let compact = ui.available_height() < 335.;
                let menu = compact || ui.available_width() < 248.;
                ui.spacing_mut().item_spacing = vec2(6., 6.);
                ui.horizontal(|ui| {
                    ui.heading("Devices");
                    ui.weak(self.book.devices.len().to_string());
                    if menu {
                        ui.menu_button("Add, import or find", |ui| self.device_actions(ui));
                    }
                });
                let id = ui.make_persistent_id("device-search");
                let SearchInput {
                    focused,
                    step,
                    enter,
                    shortcut,
                } = self.search_field(ui, id);
                let mut shown: Vec<_> = self
                    .book
                    .devices
                    .iter()
                    .filter(|d| d.matches(&self.query))
                    .collect();
                shown.sort_by_key(|d| !d.pinned);
                let reveal = std::mem::take(&mut self.reveal_selection);
                if (reveal || shortcut)
                    && let Some(index) = shown
                        .iter()
                        .position(|d| self.selected.as_ref() == Some(&d.alias))
                {
                    self.search_index = index;
                }
                self.search_index = self
                    .search_index
                    .saturating_add_signed(step)
                    .min(shown.len().saturating_sub(1));
                if enter && let Some(d) = shown.get(self.search_index) {
                    self.selected = Some(d.alias.clone());
                    self.focus_primary = true;
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
                if !compact {
                    let count = shown.iter().take_while(|d| d.pinned).count();
                    ui.add_space(4.);
                    if focused {
                        ui.weak("Arrows  Browse     Enter  Select     Esc  Clear");
                    } else if !self.query.is_empty() {
                        section(ui, format!("MATCHES   {}", shown.len()));
                    } else if count > 0 {
                        section(ui, format!("PINNED FIRST   {count}"));
                    } else {
                        section(ui, "SAVED DEVICES");
                    }
                }
                let height = (ui.available_height() - if menu { 0. } else { 94. }).max(45.);
                let row = if compact {
                    44.
                } else if height < 235. {
                    48.
                } else {
                    54.
                };
                if shown.is_empty() {
                    ui.weak("No matching devices.");
                } else {
                    let mut list = ScrollArea::vertical()
                        .max_height(height)
                        .auto_shrink([false, false])
                        .id_salt(("device-list", &self.query));
                    if step != 0 || shortcut || reveal {
                        list = list.vertical_scroll_offset(
                            ((row + 6.) * self.search_index as f32 - height * 0.4).max(0.),
                        );
                    }
                    list.show_rows(ui, row, shown.len(), |ui, range| {
                        for i in range {
                            let d = shown[i];
                            let open = self
                                .terminal
                                .matching_tab_info(
                                    d,
                                    connection_route(&self.routes, d),
                                    self.path.is_none(),
                                )
                                .is_some();
                            let current = self.selected.as_deref() == Some(&d.alias);
                            let response = device_row(
                                ui,
                                d,
                                row,
                                current,
                                focused && i == self.search_index,
                                open,
                            );
                            if response.clicked() {
                                self.selected = Some(d.alias.clone());
                                self.search_index = i;
                            }
                        }
                    });
                }
                if !menu {
                    ui.add_space(3.);
                    ui.separator();
                    self.device_actions(ui);
                }
            });
    }

    fn search_field(&mut self, ui: &mut Ui, id: egui::Id) -> SearchInput {
        let ctx = ui.ctx().clone();
        let shortcut = self.search_available()
            && !egui::Popup::is_any_open(&ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::K));
        if shortcut {
            use egui::text::{CCursor, CCursorRange};
            ctx.memory_mut(|m| m.request_focus(id));
            let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(self.query.chars().count()),
            )));
            state.store(&ctx, id);
        }
        let focused = ctx.memory(|m| m.has_focus(id));
        let step = if focused {
            ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                    1
                } else if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            })
        } else {
            0
        };
        if step != 0 {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let enter = focused && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        // egui surrenders text focus at frame start on Escape.
        let escape = ctx.memory(|m| m.had_focus_last_frame(id))
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if escape {
            self.query.clear();
            self.search_index = 0;
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        ui.horizontal(|ui| {
            let hint = if cfg!(target_os = "macos") {
                "Search devices    Cmd+K"
            } else {
                "Search devices    Ctrl+K"
            };
            let show_clear = !self.query.is_empty();
            let width = ui.available_width() - if show_clear { 34. } else { 0. };
            let field = ui
                .add_sized(
                    [width, 32.],
                    TextEdit::singleline(&mut self.query)
                        .id(id)
                        .margin(egui::Margin::symmetric(9, 7))
                        .hint_text(hint),
                )
                .on_hover_text("Search names, aliases, addresses, users, ports or tags. Use arrows to browse, Enter to select.");
            if field.changed() {
                self.search_index = 0;
            }
            if show_clear && ui.button("×").on_hover_text("Clear search").clicked() {
                self.query.clear();
                self.search_index = 0;
            }
        });

        SearchInput {
            focused,
            step,
            enter,
            shortcut,
        }
    }

    fn toggle_pin(&mut self, d: &Device) {
        let mut book = self.book.clone();
        let Some(entry) = book.devices.iter_mut().find(|entry| *entry == d) else {
            return;
        };
        entry.pinned = !d.pinned;
        let result = self.replace(book).map(|_| {
            self.reveal_selection = true;
            if d.pinned {
                "Device unpinned."
            } else {
                "Device pinned to the top."
            }
            .into()
        });
        self.report(result);
    }

    fn first_run(&mut self, ui: &mut Ui) {
        let colors = theme::roles(ui.ctx());
        let width = ui.available_width().min(560.);
        let space = (ui.available_height() - 300.).max(0.) * 0.38;
        ui.add_space(space);
        ui.horizontal(|ui| {
            ui.add_space(((ui.available_width() - width) * 0.5 + 7.).max(0.));
            ui.vertical(|ui| {
                ui.set_width(width - 15.);
                surface(ui, 22).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = vec2(10., 12.);
                    if self.locked {
                        section(ui, "LOCAL INVENTORY");
                        ui.label(RichText::new("Inventory unavailable").size(24.).strong());
                        if let Some(e) = &self.error {
                            ui.colored_label(colors.error, e);
                        }
                        if self.path.is_some() {
                            ui.label("Check access or restore a valid copy in Inventory storage. Saving stays disabled until the file loads.");
                            if theme::primary_button(ui, "Retry loading", true, vec2(150., 36.)).clicked() {
                                let result = self.reload_inventory(ui.ctx());
                                self.report(result);
                            }
                        }
                    } else if let Some((_, removed)) = &self.last_removed {
                        section(ui, "LOCAL INVENTORY");
                        ui.label(RichText::new("No devices left").size(24.).strong());
                        let name = if removed.title() == removed.alias {
                            removed.alias.clone()
                        } else {
                            format!("{} ({})", removed.title(), removed.alias)
                        };
                        ui.label(format!("You can restore {name} until you close DrakOps."));
                        if theme::primary_button(ui, "Undo last device removal", true, vec2(192., 36.)).clicked() {
                            self.undo_remove();
                        }
                        ui.separator();
                        self.device_actions(ui);
                    } else {
                        ui.horizontal(|ui| {
                            device_art::illustration(ui, DeviceKind::Server, 56.);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.;
                                section(ui, "LOCAL INVENTORY");
                                ui.label(RichText::new("Add your first device").size(25.).strong());
                            });
                        });
                        ui.label("Enter an alias, a host address and the SSH username. You’ll review the destination before connecting.");
                        self.device_actions(ui);
                    }
                    if let Some(p) = &self.path {
                        ui.collapsing("Inventory storage", |ui| {
                            ui.monospace(p.display().to_string());
                        });
                    }
                });
            });
        });
    }

    pub(super) fn details(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let compact = ui.available_height() < COMPACT_HEIGHT || ui.available_width() < 490.;
            controls(ui);
            let (pad, top, gap) = if compact {
                ui.spacing_mut().button_padding = vec2(5., 2.);
                (5, 0., vec2(5., 4.))
            } else if ui.available_height() < 390. {
                // Leave room for the device actions above an open terminal.
                (10, 4., vec2(9., 7.))
            } else {
                (15, 8., vec2(9., 10.))
            };
            ui.add_space(top);
            ScrollArea::vertical()
                .id_salt(("device-details", &self.selected, &self.query))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = gap;
                    if self.book.devices.is_empty() {
                        self.first_run(ui);
                        return;
                    }
                    let Some(d) =
                        visible_selection(&self.book, self.selected.as_deref(), &self.query)
                            .cloned()
                    else {
                        self.focus_primary = false;
                        let any = self.book.devices.iter().any(|d| d.matches(&self.query));
                        ui.heading(if any {
                            "Choose a device"
                        } else {
                            "No matching devices"
                        });
                        if let Some(hidden) = self.selected_device() {
                            ui.label(format!(
                                "{} ({}) is outside your search results.",
                                hidden.title(),
                                hidden.alias
                            ));
                        }
                        ui.weak(if any {
                            "Select a result to review the SSH destination."
                        } else {
                            "Try a different name, address or tag."
                        });
                        if !self.query.is_empty() && ui.button("Clear search").clicked() {
                            self.query.clear();
                            self.reveal_selection = true;
                        }
                        return;
                    };
                    ui.horizontal(|ui| {
                        if !compact {
                            device_art::illustration(ui, d.kind, 47.);
                        }
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 88.).max(60.));
                            ui.add(
                                Label::new(
                                    RichText::new(d.title())
                                        .size(if compact { 16. } else { 25. })
                                        .strong(),
                                )
                                .truncate(),
                            )
                            .on_hover_text(d.title());
                            if !compact {
                                ui.weak(format!("{}   /   {}", d.alias, d.kind.label()));
                            }
                        });
                        let pin = if d.pinned { "★ Unpin" } else { "☆ Pin" };
                        ui.push_id(&d.alias, |ui| {
                            if ui
                                .add_enabled(
                                    !self.locked && self.editor.is_none(),
                                    Button::new(pin)
                                        .min_size(vec2(67., if compact { 20. } else { 30. })),
                                )
                                .on_hover_text("Keep this device at the top of the list")
                                .clicked()
                            {
                                self.toggle_pin(&d);
                            }
                        });
                    });
                    self.destination(ui, &d, compact, pad);
                    self.device_details(ui, &d, pad);
                });
        });
    }

    fn destination(&mut self, ui: &mut Ui, d: &Device, compact: bool, pad: i8) {
        let colors = theme::roles(ui.ctx());
        let mut route = connection_route(&self.routes, d);
        let routes = connection_routes(d);
        if routes.is_empty() {
            ui.colored_label(
                colors.error,
                "Review the device address, username and port in Edit device.",
            );
            return;
        }
        surface(ui, pad).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !compact {
                section(ui, "SSH DESTINATION");
            }
            if routes.len() > 1 {
                let old = route;
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Route");
                    for next in routes {
                        ui.push_id((&d.alias, next.label(), d.address(next)), |ui| {
                            let label = if compact {
                                d.address_source(next).to_string()
                            } else {
                                format!("{}    {}", d.address_source(next), d.address(next))
                            };
                            let active = route == next;
                            let ink = if active { colors.accent } else { colors.text };
                            let border = if active {
                                ink
                            } else {
                                colors.border.gamma_multiply(0.45)
                            };
                            if ui
                                .add(
                                    Button::new(RichText::new(label).color(ink))
                                        .stroke(Stroke::new(1_f32, border))
                                        .min_size(vec2(0., if compact { 20. } else { 30. }))
                                        .wrap(),
                                )
                                .on_hover_text(endpoint(d, next))
                                .clicked()
                            {
                                route = next;
                            }
                        });
                    }
                });
                if old != route {
                    if route == Route::Saved {
                        self.routes.remove(&d.alias);
                    } else {
                        self.routes
                            .insert(d.alias.clone(), (route, d.address(route).into()));
                    }
                }
            }
            let target = endpoint(d, route);
            ui.add(
                Label::new(
                    RichText::new(format!("{target} · {}", d.address_source(route)))
                        .monospace()
                        .size(if compact { 12. } else { 18. })
                        .strong(),
                )
                .wrap(),
            );
            let demo = self.path.is_none();
            let tab = self
                .terminal
                .matching_tab_info(d, route, demo)
                .map(|(id, name)| (id, name.to_owned()));
            // A released click cannot activate a replacement endpoint or tab.
            let action = (
                &d.alias,
                &target,
                d.address_source(route),
                tab.as_ref().map(|t| t.0),
            );
            ui.push_id(action, |ui| {
                ui.horizontal_wrapped(|ui| {
                    self.connect_button(ui, d, route, tab.as_ref().map(|t| t.0));
                    if !compact && let Some((_, name)) = &tab {
                        ui.colored_label(colors.success, format!("Open tab · {name}"));
                    }
                    if !compact && demo && tab.is_none() {
                        ui.weak("Read-only preview · no SSH");
                    }
                });
            });
        });

        self.connection_actions(ui, d, route);
    }

    fn connection_actions(&mut self, ui: &mut Ui, d: &Device, route: Route) {
        if let Ok(command) = d.ssh(route) {
            ui.push_id((&d.alias, endpoint(d, route), d.address_source(route)), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = 29.;
                    if ui.button("Copy command").clicked() {
                        ui.ctx().copy_text(command.clone());
                        self.report(Ok("SSH command copied.".into()));
                    }
                    if ui.button("Copy details").clicked() {
                        ui.ctx().copy_text(format!(
                            "Device: {}\nAlias: {}\nHost: {}\nSSH username: {}\nPort: {}\nAddress source: {}",
                            d.title(),
                            d.alias,
                            d.address(route),
                            d.user,
                            d.port,
                            d.address_source(route)
                        ));
                        self.report(Ok("Connection details copied.".into()));
                    }
                    if ui
                        .add_enabled(self.path.is_some(), Button::new("Open in external terminal"))
                        .on_hover_text("Verify the fingerprint before accepting a first-time host.")
                        .clicked()
                    {
                        self.report(external_terminal::open(d, route).map(|_| "External terminal launch requested. Follow the prompts there.".into()));
                    }
                    if ui.add_enabled(self.path.is_some() && !self.locked, Button::new("Set up SSH")).clicked() {
                        self.setup = Some(ssh_setup::Setup::new(d.clone(), route));
                    }
                });
                ui.add(Label::new(RichText::new(command).weak().monospace()).wrap());
                if self.path.is_some() {
                    ui.collapsing("Verify this server", |ui| {
                        ssh_setup::verification_guidance(ui);
                        if ui.button("Open in external terminal").clicked() {
                            self.report(
                                external_terminal::open(d, route).map(|_| "External terminal launch requested. Verify the server identity there.".into()),
                            );
                        }
                    });
                }
            });
        }
    }

    fn device_details(&mut self, ui: &mut Ui, d: &Device, pad: i8) {
        ui.add_space(3.);
        surface(ui, pad).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                section(ui, "DEVICE DETAILS");
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let busy = self.terminal.refers_to(d);
                    if ui
                        .add_enabled(!self.locked && !busy, Button::new("Remove device"))
                        .on_disabled_hover_text(
                            "Disconnect this device's embedded SSH session before removing it.",
                        )
                        .clicked()
                    {
                        self.removing = Some(d.clone());
                    }
                    if ui
                        .add_enabled(!self.locked, Button::new("Edit device"))
                        .clicked()
                    {
                        self.open_editor(d.clone(), Some(d.clone()));
                    }
                });
            });
            for (label, value) in [
                ("Alias", d.alias.as_str()),
                ("SSH username", &d.user),
                ("Port", &d.port.to_string()),
                ("Saved host", &d.host),
                ("LAN address", &d.lan),
                ("Tailscale address", &d.tailscale),
                ("Tags", &d.tags),
            ] {
                if !value.is_empty() {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(126., 17.),
                            egui::Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_width(126.);
                                ui.weak(label);
                            },
                        );
                        ui.add(Label::new(RichText::new(value).monospace()).wrap());
                    });
                }
            }
            if !d.notes.is_empty() {
                ui.separator();
                ui.weak("Notes");
                ui.label(&d.notes);
            }
        });
    }

    fn connect_button(&mut self, ui: &mut Ui, d: &Device, route: Route, tab_id: Option<usize>) {
        let demo = self.path.is_none();
        let returning = tab_id.is_some();
        let (connect, options) = if !demo && !self.locked && returning {
            let (main, options) = theme::connect_split(ui);
            (main, Some(options))
        } else {
            let label = if !demo {
                "Connect"
            } else if returning {
                "Return to preview"
            } else {
                "Preview terminal"
            };
            (
                theme::primary_button(ui, label, !self.locked, egui::vec2(148., 35.)),
                None,
            )
        };
        let hint = if returning {
            "Show the existing tab without starting another connection."
        } else if demo {
            "Read-only preview. No SSH connection."
        } else {
            "Use an already verified SSH host. First connection or changed identity? See Verify this server."
        };
        // Search Enter selects only. A fresh activation is required after
        // the destination is displayed, even when the user holds Enter down.
        let focus = std::mem::take(&mut self.focus_primary);
        if focus && connect.enabled() {
            connect.request_focus();
            connect.scroll_to_me(Some(Align::Max));
        }
        if connect.has_focus() {
            ui.painter().rect_stroke(
                connect.rect.expand(2.),
                7.,
                Stroke::new(1.5_f32, theme::roles(ui.ctx()).text),
                egui::StrokeKind::Outside,
            );
            ui.weak("Enter");
        }
        let repeat = connect.has_focus()
            && ui.input(|input| {
                input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key {
                            key: Key::Enter | Key::Space,
                            pressed: true,
                            repeat: true,
                            ..
                        }
                    )
                })
            });
        if connect.on_hover_text(hint).clicked() && !focus && !repeat {
            if let Some(id) = tab_id {
                self.terminal.return_to_tab(d, route, demo, id);
            } else {
                self.terminal.start(d, route, demo);
            }
        }
        if let Some(options) = options {
            egui::Popup::menu(&options).show(|ui| {
                let space = self.terminal.has_tab_space();
                if ui
                    .add_enabled(space, egui::Button::new("Open new SSH tab"))
                    .clicked()
                {
                    self.terminal.start_new_tab(d, route);
                    ui.close();
                }
                if !space {
                    ui.weak("Close a tab to open another session.");
                }
            });
        }
    }
}

// Paint one full-width target per device. Keep the click id tied to the
// alias even when sorting pins or scrolling a virtualized list.
fn device_row(
    ui: &mut Ui,
    d: &Device,
    height: f32,
    current: bool,
    cursor: bool,
    open: bool,
) -> egui::Response {
    let colors = theme::roles(ui.ctx());
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), height));
    let hit = ui.interact(
        rect,
        ui.make_persistent_id(("device", &d.alias)),
        egui::Sense::click(),
    );
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, d.title()));
    let fill = if current {
        colors.control
    } else if hit.hovered() {
        colors.hover
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if cursor || hit.has_focus() {
        Stroke::new(1_f32, colors.accent)
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect, 8., fill, stroke, egui::StrokeKind::Inside);
    if current {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(rect.left_center() + vec2(2., 0.), vec2(3., height - 18.)),
            2.,
            colors.accent,
        );
    }
    let bounds = rect.shrink2(vec2(9., 0.));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(bounds)
            .layout(egui::Layout::left_to_right(Align::Center)),
        |ui| {
            ui.style_mut().interaction.selectable_labels = false;
            device_art::illustration(ui, d.kind, 32.);
            ui.vertical(|ui| {
                ui.add_space((height - 34.) * 0.5);
                ui.spacing_mut().item_spacing.y = 2.;
                let title = if d.pinned {
                    format!("★  {}", d.title())
                } else {
                    d.title().to_owned()
                };
                ui.add(
                    Label::new(RichText::new(title).strong().size(15.).color(if current {
                        colors.accent
                    } else {
                        colors.text
                    }))
                    .truncate(),
                );
                let caption = if d.tags.is_empty() {
                    d.kind.label()
                } else {
                    &d.tags
                };
                let hint = if open {
                    format!("Open   /   {}", d.alias)
                } else {
                    format!("{}   /   {caption}", d.alias)
                };
                ui.add(
                    Label::new(RichText::new(hint).size(12.).color(if open {
                        colors.success
                    } else {
                        colors.muted
                    }))
                    .truncate(),
                );
            });
        },
    );
    hit.on_hover_text(format!("{} · {}", d.title(), d.alias))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
