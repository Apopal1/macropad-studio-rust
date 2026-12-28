use super::deck::glyph;
use super::*;
use crate::icons::icon;
use deck_domain::{Action, ActionKind, Key as PadKey};

/// The filled check and separate focus ring work independently of the chosen tint.
fn swatches(ui: &mut Ui, key: &mut PadKey) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 9.0;
        ui.label(RichText::new("Χρώμα").font(bold(14.0)));
        for (i, name) in ["Αυτόματο", "Γαλάζιο", "Μοβ", "Πορτοκαλί", "Ροζ"]
            .iter()
            .enumerate()
        {
            let i = i as u8;
            let selected = key.tint == i;
            if i == 0 {
                if ui.selectable_label(selected, *name).clicked() {
                    key.tint = 0;
                }
                continue;
            }
            let color = tint(i);
            let (r, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), selected, name)
            });
            ui.painter().circle_filled(r.center(), 12.0, color);
            if selected {
                icon(ui, r.shrink(6.0), "check", BG);
            }
            if response.has_focus() || response.hovered() {
                ui.painter()
                    .circle_stroke(r.center(), 15.0, stroke(1.7, TEXT));
            }
            if response.on_hover_text(*name).clicked() {
                key.tint = i;
            }
        }
    });
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, limit: usize) {
    let l = ui.label(RichText::new(label).font(bold(13.0)));
    ui.add(
        TextEdit::singleline(value)
            .margin(Margin::symmetric(10, 8))
            .desired_width(f32::INFINITY)
            .char_limit(limit)
            .hint_text(hint),
    )
    .labelled_by(l.id);
}

fn discord_keys(ui: &mut Ui, mute: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, key) in ["Ctrl", "Alt", "Shift", if mute { "M" } else { "D" }]
            .iter()
            .enumerate()
        {
            if i > 0 {
                ui.label(RichText::new("+").color(MUTED));
            }
            Frame::new()
                .fill(CARD)
                .stroke(stroke(1.0, LINE))
                .corner_radius(5)
                .inner_margin(Margin::symmetric(9, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(*key).font(bold(13.0)));
                });
        }
    });
    ui.label(
        RichText::new("Όρισε την ίδια συντόμευση στο Discord.")
            .size(13.0)
            .color(MUTED),
    );
}

#[derive(Default)]
struct EditorRequest {
    remove: Option<usize>,
    swap: Option<(usize, usize)>,
    pick: Option<usize>,
    home: bool,
}

fn step(
    ui: &mut Ui,
    a: &mut Action,
    i: usize,
    count: usize,
    profiles: &[(String, String)],
    req: &mut EditorRequest,
) {
    use ActionKind::*;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let width = (ui.available_width() - if count > 1 { 110.0 } else { 38.0 }).max(75.0);
        let mut kind = a.kind;
        ComboBox::from_id_salt("action-kind")
            .width(width)
            .selected_text(kind.title())
            .show_ui(ui, |ui| {
                for choice in ActionKind::ALL {
                    ui.selectable_value(&mut kind, choice, choice.title());
                }
            });
        if kind != a.kind {
            if kind == HomeAssistant {
                // Target and service are chosen together in the guided editor.
                req.home = true;
            } else {
                *a = kind.default_action();
                if kind == Mode {
                    a.value = profiles.first().map(|p| p.0.clone()).unwrap_or_default();
                }
            }
        }
        let mut control = |glyph: &str, label: &str, enabled: bool| {
            let response = ui.add_enabled(enabled, Button::new("").min_size(Vec2::splat(30.0)));
            response.widget_info(|| {
                WidgetInfo::labeled(
                    WidgetType::Button,
                    enabled,
                    format!("{label}, βήμα {}", i + 1),
                )
            });
            icon(
                ui,
                Rect::from_center_size(response.rect.center(), Vec2::splat(16.0)),
                glyph,
                if !enabled {
                    LINE
                } else if response.hovered() && glyph == "trash-2" {
                    RED
                } else {
                    MUTED
                },
            );
            response.on_hover_text(label).clicked()
        };
        if count > 1 {
            if control("arrow-up", "Πάνω", i > 0) {
                req.swap = Some((i, i - 1));
            }
            if control("arrow-down", "Κάτω", i + 1 < count) {
                req.swap = Some((i, i + 1));
            }
        }
        if control("trash-2", "Αφαίρεση", true) {
            req.remove = Some(i);
        }
    });
    match a.kind {
        Hotkey => field(ui, "Συντόμευση", &mut a.value, "Ctrl+Shift+S", 100),
        Text => {
            let label = ui.label("Κείμενο");
            ui.add(
                TextEdit::multiline(&mut a.value)
                    .desired_rows(3)
                    .char_limit(4000)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        }
        Application => {
            field(ui, "Εφαρμογή", &mut a.value, r"C:\...\app.exe", 4000);
            if ui.button("Επιλογή αρχείου…").clicked() {
                req.pick = Some(i);
            }
            field(ui, "Ορίσματα (προαιρετικά)", &mut a.args, "", 8000);
        }
        Url => field(ui, "Διεύθυνση", &mut a.value, "https://…", 4000),
        Delay => field(ui, "Αναμονή (0–5000 ms)", &mut a.value, "250", 6),
        HomeAssistant => {
            ui.label(RichText::new(&a.value).monospace().color(tint(3)));
            if ui.button("Ρύθμιση στο Home Assistant").clicked() {
                req.home = true;
            }
            ui.collapsing("Για προχωρημένους", |ui| {
                field(ui, "Υπηρεσία", &mut a.value, "light.turn_off", 4000);
                let label = ui.label("Παράμετροι JSON");
                ui.add(
                    TextEdit::multiline(&mut a.args)
                        .code_editor()
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            });
        }
        Mode => {
            ComboBox::from_id_salt("target-mode")
                .width(ui.available_width())
                .selected_text(
                    profiles
                        .iter()
                        .find(|p| p.0 == a.value)
                        .map(|p| p.1.as_str())
                        .unwrap_or("Διάλεξε mode"),
                )
                .show_ui(ui, |ui| {
                    for (id, name) in profiles {
                        ui.selectable_value(&mut a.value, id.clone(), name);
                    }
                });
        }
        DiscordMute | DiscordDeafen => discord_keys(ui, a.kind == DiscordMute),
        _ => {}
    }
    if let Err(e) = a.validate() {
        ui.label(RichText::new(e.to_string()).color(RED).size(13.0));
    }
}

impl Studio {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        let Some(profile) = self.draft.profiles.get(self.profile) else {
            return;
        };
        let profile_id = profile.id.clone();
        let profile_names: Vec<_> = self
            .draft
            .profiles
            .iter()
            .take(8)
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect();
        let key_id = self.key;
        let Some(key) = self
            .draft
            .profiles
            .get_mut(self.profile)
            .and_then(|p| p.keys.iter_mut().find(|k| k.id == key_id))
        else {
            return;
        };
        let mut req = EditorRequest::default();
        let mut show_oled = false;
        ScrollArea::vertical()
            .id_salt(("inspector", &profile_id, key_id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 9.0;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    ui.painter().rect_filled(r, 10, SELECTED);
                    icon(ui, r.shrink(10.0), glyph(key), MINT);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new(format!("Πλήκτρο K{key_id}")).font(bold(20.0)));
                        if let Some((_, name)) = profile_names.iter().find(|p| p.0 == profile_id) {
                            ui.add(
                                Label::new(RichText::new(name).color(MUTED).size(13.0)).truncate(),
                            );
                        } else {
                            ui.small("Προφίλ βιβλιοθήκης");
                        }
                    });
                });
                ui.separator();
                field(ui, "Ετικέτα", &mut key.label, "Όνομα πλήκτρου", 40);
                swatches(ui, key);
                ui.separator();
                let count = key.actions.len();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ενέργειες").font(bold(16.0)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{count:02} / 12"))
                                .monospace()
                                .color(MUTED),
                        );
                    });
                });
                for (i, a) in key.actions.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        if count > 1 {
                            eyebrow(ui, &format!("ΒΗΜΑ {:02}", i + 1));
                        }
                        step(ui, a, i, count, &profile_names, &mut req);
                    });
                }
                if let Some(i) = req.remove {
                    key.actions.remove(i);
                }
                if let Some((a, b)) = req.swap {
                    key.actions.swap(a, b);
                }
                if count < 12 {
                    ui.menu_button(
                        RichText::new("+  Προσθήκη βήματος").color(MINT),
                        |ui| {
                            for kind in ActionKind::ALL {
                                if ui.button(kind.title()).clicked() {
                                    if kind == ActionKind::HomeAssistant {
                                        req.home = true;
                                    } else {
                                        let mut action = kind.default_action();
                                        if kind == ActionKind::Mode {
                                            action.value = profile_names
                                                .first()
                                                .map(|p| p.0.clone())
                                                .unwrap_or_default();
                                        }
                                        if key.actions.is_empty() && key.label == "Χωρίς ενέργεια"
                                        {
                                            key.label = kind.title().into();
                                        }
                                        key.actions.push(action);
                                    }
                                    ui.close();
                                }
                            }
                        },
                    );
                }
                ui.separator();
                show_oled = button_with_icon(
                    ui,
                    "monitor",
                    &format!("Γραφικό OLED του K{key_id}"),
                    ui.available_width(),
                    false,
                )
                .clicked();
            });
        if let Some(step) = req.pick {
            self.send(Command::PickApplication {
                profile: profile_id,
                key: key_id,
                step,
            });
        }
        if req.home {
            self.page = Page::Home;
        }
        if show_oled {
            self.page = Page::Display;
        }
    }

    pub(super) fn test_actions(&mut self, ui: &mut Ui) {
        let has_steps = self
            .profile()
            .keys
            .iter()
            .any(|k| k.id == self.key && !k.actions.is_empty());
        let dirty = self.dirty();
        let busy = self.status.running_jobs > 0 || self.status.test_deadline.is_some();
        let reason = if !has_steps {
            "Πρόσθεσε πρώτα μια ενέργεια."
        } else if dirty {
            "Αποθήκευσε πριν από τη δοκιμή."
        } else if self.status.demo {
            "Demo · Μόνο προεπισκόπηση."
        } else if self.status.paused {
            "Τα macros είναι σε παύση."
        } else if busy {
            "Εκτελείται άλλη ακολουθία."
        } else {
            "Η δοκιμή εκτελεί τις ενέργειες σε 3 s."
        };
        ui.label(RichText::new(reason).size(12.5).color(MUTED));
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 5.0;
            if ui
                .add_enabled(has_steps, Button::new("Προεπισκόπηση"))
                .clicked()
            {
                self.preview_steps = true;
            }
            if ui
                .add_enabled(
                    has_steps && !dirty && !self.status.paused && !self.status.demo && !busy,
                    Button::new("Δοκιμή σε 3 s"),
                )
                .clicked()
            {
                self.send(Command::Test {
                    profile: self.profile().id.clone(),
                    key: self.key,
                    simulate: false,
                });
            }
        });
        if self.preview_steps {
            let modal = Modal::new(Id::new("local-preview")).show(ui.ctx(), |ui| {
                ui.set_width(380.0);
                ui.heading(format!("Προεπισκόπηση K{}", self.key));
                muted(ui, "Προγραμματισμένες αναμονές, χωρίς εκτέλεση ενεργειών.");
                if let Some(k) = self.profile().keys.iter().find(|k| k.id == self.key) {
                    let mut delay = 0u32;
                    ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        for (i, a) in k.actions.iter().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                ui.monospace(format!("{:02}   +{delay} ms", i + 1));
                                ui.label(a.kind.title());
                                if a.kind == ActionKind::Delay
                                    && let Ok(ms) = a.value.parse::<u32>()
                                {
                                    ui.label(format!("{ms} ms"));
                                    delay = delay.saturating_add(ms);
                                }
                            });
                            if let Err(e) = a.validate() {
                                ui.colored_label(RED, e.to_string());
                            }
                        }
                    });
                    ui.label(format!("Συνολική αναμονή: {delay} ms"));
                }
                if ui.button("Κλείσιμο").clicked() {
                    ui.close();
                }
            });
            if modal.should_close() {
                self.preview_steps = false;
            }
        }
    }
}
