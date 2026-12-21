//! Local device draft. Opening another editor must never replace unsaved input.
use super::*;
use egui::{Button, Key, Modifiers, Ui, vec2};

pub(super) struct Edit {
    pub(super) original: Option<Device>,
    pub(super) device: Device,
    pub(super) port: String,
    first_frame: bool,
    more: bool,
    error: Option<String>,
}

impl App {
    pub(super) fn open_editor(&mut self, device: Device, original: Option<Device>) {
        if self.editor.is_none() && !self.locked {
            self.editor = Some(Edit {
                port: device.port.to_string(),
                more: !device.lan.is_empty() || !device.tailscale.is_empty(),
                device,
                original,
                first_frame: true,
                error: None,
            });
        }
    }

    pub(super) fn edit_window(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.editor.take() else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        let mut reload = false;
        let colors = theme::roles(ctx);
        // Ignore outside clicks. Cancel is explicit, including after validation fails.
        egui::Modal::new(egui::Id::new("device-editor"))
            .frame(
                egui::Frame::new()
                    .fill(colors.panel)
                    .inner_margin(18)
                    .corner_radius(12)
                    .stroke(egui::Stroke::new(1_f32, colors.border.gamma_multiply(0.5))),
            )
            .show(ctx, |ui| {
                cockpit::controls(ui);
                ui.set_width(474.);
                ui.spacing_mut().item_spacing = vec2(10., 9.);
                let title = if edit.original.is_some() { "Edit device" } else { "Add device" };
                ui.label(RichText::new(title).strong().size(21.));
                ui.weak("Use the SSH account on the device. Saving won’t start a connection.");
                let reserve = if self.inventory_conflict || edit.error.is_some() { 240. } else { 180. };
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - reserve).max(110.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| edit.fields(ui));
                ui.separator();
                if self.inventory_conflict {
                    ui.colored_label(
                        colors.error,
                        "The saved inventory changed. Reload to keep this draft and check it against the latest version.",
                    );
                    reload = ui.button("Reload saved inventory").clicked();
                }
                if let Some(error) = &edit.error {
                    ui.colored_label(colors.error, error);
                }
                ui.horizontal(|ui| {
                    let enabled = !self.inventory_conflict && !self.locked;
                    let shortcut = if cfg!(target_os = "macos") { "Cmd+S" } else { "Ctrl+S" };
                    save = theme::primary_button(ui, "Save device", enabled, vec2(134., 34.)).clicked()
                        || (enabled && !egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)));
                    ui.weak(shortcut);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        cancel = ui.add(Button::new("Cancel").min_size(vec2(82., 34.))).clicked();
                    });
                });
            });
        if cancel {
            return;
        }
        if reload {
            let result = self.reload_inventory(ctx);
            edit.error = result.as_ref().err().cloned();
            self.report(result);
        } else if save {
            match self.save_edit(&mut edit) {
                Ok(message) => {
                    self.report(Ok(message));
                    return;
                }
                Err(error) if !self.inventory_conflict => edit.error = Some(error),
                Err(_) => edit.error = None,
            }
        }
        self.editor = Some(edit);
    }

    fn save_edit(&mut self, edit: &mut Edit) -> Result<String, String> {
        for s in [
            &mut edit.device.alias,
            &mut edit.device.name,
            &mut edit.device.host,
            &mut edit.device.lan,
            &mut edit.device.tailscale,
            &mut edit.device.user,
            &mut edit.device.tags,
        ] {
            *s = s.trim().into();
        }

        edit.device.port = edit
            .port
            .trim()
            .parse()
            .map_err(|_| "SSH port must be 1–65535.")?;
        edit.device.validate()?;
        if let Some(original) = &edit.original
            && !self.book.devices.contains(original)
        {
            return Err("This device changed while you were editing. Your draft is still open. Copy any edits you want to keep before starting a new edit.".into());
        }
        if self.book.devices.iter().any(|d| {
            Some(d) != edit.original.as_ref() && d.alias.eq_ignore_ascii_case(&edit.device.alias)
        }) {
            return Err("That alias already belongs to a device.".into());
        }
        let mut b = self.book.clone();
        let mut changed_destination = false;
        if let Some(original) = &edit.original {
            let entry = b
                .devices
                .iter_mut()
                .find(|d| &**d == original)
                .ok_or("The original device is no longer available.")?;
            changed_destination = (
                &entry.alias,
                &entry.host,
                &entry.lan,
                &entry.tailscale,
                &entry.user,
                entry.port,
            ) != (
                &edit.device.alias,
                &edit.device.host,
                &edit.device.lan,
                &edit.device.tailscale,
                &edit.device.user,
                edit.device.port,
            );
            *entry = edit.device.clone();
        } else {
            b.devices.push(edit.device.clone());
        }
        self.replace(b)?;
        if let Some(old) = &edit.original {
            if changed_destination {
                self.routes.remove(&old.alias);
            }
        }
        self.reveal_device(&edit.device);
        Ok(if self.path.is_some() {
            "Device saved."
        } else {
            "Device saved for this demo only."
        }
        .into())
    }
}

// Tab can move to a field outside the compact editor’s scroll viewport.
fn follow_focus(response: egui::Response) -> egui::Response {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response
}

impl Edit {
    fn fields(&mut self, ui: &mut Ui) {
        ui.spacing_mut().interact_size.y = 28.;
        let d = &mut self.device;
        let mut changed = false;
        egui::Grid::new("device-fields")
            .num_columns(2)
            .spacing(vec2(14., 7.))
            .show(ui, |ui| {
                for (label, field, hint) in [
                    ("Short alias", &mut d.alias, "studio"),
                    ("Saved host", &mut d.host, "Hostname or IP address"),
                    ("SSH username", &mut d.user, "Account name"),
                    ("SSH port", &mut self.port, "22"),
                    ("Display name", &mut d.name, "Optional"),
                ] {
                    ui.label(label);
                    let response = ui.add(
                        TextEdit::singleline(field)
                            .id_salt(label)
                            .desired_width(315.)
                            .margin(egui::Margin::symmetric(8, 6))
                            .hint_text(hint),
                    );
                    if self.first_frame {
                        response.request_focus();
                        self.first_frame = false;
                    }
                    changed |= follow_focus(response).changed();
                    ui.end_row();
                }
            });
        let toggle = if self.more {
            "−  Hide alternate addresses and details"
        } else {
            "+  Alternate addresses, type, tags and notes"
        };
        if follow_focus(ui.button(toggle)).clicked() {
            self.more = !self.more;
        }
        if self.more {
            ui.weak("With no saved host, the default uses Tailscale first, then LAN.");
            egui::Grid::new("device-options")
                .num_columns(2)
                .spacing(vec2(14., 7.))
                .show(ui, |ui| {
                    for (label, field) in [
                        ("LAN address", &mut d.lan),
                        ("Tailscale name/IP", &mut d.tailscale),
                        ("Tags", &mut d.tags),
                    ] {
                        ui.label(label);
                        changed |= follow_focus(
                            ui.add(
                                TextEdit::singleline(field)
                                    .id_salt(label)
                                    .desired_width(315.),
                            ),
                        )
                        .changed();
                        ui.end_row();
                    }
                    ui.label("Device type");
                    follow_focus(
                        ComboBox::from_id_salt("device-kind")
                            .selected_text(d.kind.label())
                            .show_ui(ui, |ui| {
                                for kind in DeviceKind::ALL {
                                    ui.selectable_value(&mut d.kind, kind, kind.label());
                                }
                            })
                            .response,
                    );
                    ui.end_row();
                });
            ui.label("Notes");
            changed |= follow_focus(
                ui.add(
                    TextEdit::multiline(&mut d.notes)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                ),
            )
            .changed();
        }
        if changed {
            self.error = None;
        }
    }
}
