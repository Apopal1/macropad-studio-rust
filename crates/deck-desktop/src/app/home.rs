//! Home Assistant is optional. This editor only stages actions for a saved profile.
use super::*;
use deck_domain::{Action, ActionKind};

impl Studio {
    pub(super) fn install_catalog(&mut self, mut catalog: Catalog) {
        catalog.services.sort_by(|a, b| a.id.cmp(&b.id));
        self.ha_index = catalog
            .entities
            .iter()
            .map(|e| format!("{} {}", e.id, e.name).to_lowercase())
            .collect();
        self.catalog = catalog;
        self.filter_entities();
        self.ha_service.clear();
        self.ha_target.clear();
        self.ha_data = "{}".into();
        self.ha_advanced = false;
    }

    pub(super) fn filter_entities(&mut self) {
        let q = self.ha_search.trim().to_lowercase();
        self.ha_matches.clear();
        self.ha_matches.extend(
            self.ha_index
                .iter()
                .enumerate()
                .filter_map(|(i, name)| name.contains(&q).then_some(i)),
        );
    }

    fn set_target(&mut self, id: String) {
        self.ha_service.clear();
        self.ha_target = id;
        self.ha_data = serde_json::json!({"entity_id": self.ha_target}).to_string();
        self.ha_advanced = false;
    }

    pub(super) fn ha_action(&self) -> Result<Action, &'static str> {
        if self.ha_service.is_empty() {
            return Err("Διάλεξε ενέργεια.");
        }
        if self.status.ha_connected
            && !self
                .catalog
                .services
                .iter()
                .any(|s| s.id == self.ha_service)
        {
            return Err("Η υπηρεσία δεν υπάρχει στον τρέχοντα κατάλογο.");
        }
        let args = if self.ha_advanced {
            self.ha_data.clone()
        } else {
            let domain = self.ha_service.split('.').next();
            let target_domain = self.ha_target.split('.').next();
            if self.ha_target.is_empty()
                || domain != target_domain
                || !self.catalog.entities.iter().any(|e| e.id == self.ha_target)
            {
                return Err("Διάλεξε συμβατή οντότητα.");
            }
            serde_json::json!({"entity_id": self.ha_target}).to_string()
        };
        let action = Action {
            kind: ActionKind::HomeAssistant,
            value: self.ha_service.clone(),
            args,
        };
        action
            .validate()
            .map_err(|_| "Έλεγξε την υπηρεσία και τις παραμέτρους JSON.")?;
        Ok(action)
    }

    fn connection(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Home Assistant");
            if self.status.ha_connected {
                ui.colored_label(MINT, format!("Σύνδεση: {}", self.status.ha_url));
            } else if self.status.demo {
                ui.colored_label(MUTED, "Προσομοίωση · Χωρίς σύνδεση");
            } else {
                ui.colored_label(MUTED, "Εκτός σύνδεσης");
            }
        });
        muted(
            ui,
            "Προαιρετική σύνδεση. Οι συντομεύσεις των Windows λειτουργούν ανεξάρτητα.",
        );
        ui.columns(2, |cols| {
            let url = cols[0].label("Διεύθυνση διακομιστή");
            let r = cols[0]
                .add(
                    TextEdit::singleline(&mut self.ha_url)
                        .hint_text("http://homeassistant.local:8123")
                        .desired_width(f32::INFINITY)
                        .margin(Margin::same(8)),
                )
                .labelled_by(url.id);
            if r.changed() {
                self.ha_editing = true;
                // Never re-use a token provided for another destination.
                self.ha_token.clear();
            }
            let token = cols[1].label("Token πρόσβασης");
            if cols[1]
                .add(
                    TextEdit::singleline(&mut self.ha_token)
                        .password(true)
                        .hint_text("Long-lived access token")
                        .desired_width(f32::INFINITY)
                        .margin(Margin::same(8)),
                )
                .labelled_by(token.id)
                .changed()
            {
                self.ha_editing = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let enabled = !self.status.demo && !self.status.io_busy;
            if primary(
                ui,
                "Έλεγχος και σύνδεση",
                enabled && !self.ha_url.trim().is_empty() && !self.ha_token.is_empty(),
            )
            .clicked()
            {
                let token = std::mem::take(&mut self.ha_token);
                self.send(Command::ConnectHa {
                    url: self.ha_url.trim().into(),
                    token,
                });
            }
            if self.status.ha_connected {
                if ui.add_enabled(enabled, Button::new("Ανανέωση")).clicked() {
                    self.send(Command::RefreshHa);
                }
                if ui.add_enabled(enabled, Button::new("Αποσύνδεση")).clicked() {
                    self.send(Command::DisconnectHa);
                }
            }
            ui.small("Home Assistant → Προφίλ → Ασφάλεια → Token μακράς διάρκειας");
        });
    }

    fn entities(&mut self, ui: &mut Ui) {
        ui.heading("Οντότητες");
        let label = ui.label(format!(
            "{} από {} οντότητες",
            self.ha_matches.len(),
            self.catalog.entities.len()
        ));
        if ui
            .add(
                TextEdit::singleline(&mut self.ha_search)
                    .hint_text("Όνομα ή entity_id")
                    .desired_width(f32::INFINITY)
                    .margin(Margin::same(8)),
            )
            .labelled_by(label.id)
            .changed()
        {
            self.filter_entities();
        }
        if self.ha_matches.is_empty() {
            muted(
                ui,
                if self.catalog.entities.is_empty() {
                    "Σύνδεσε το Home Assistant για να επιλέξεις συσκευή, σκηνή ή ρουτίνα."
                } else {
                    "Δεν βρέθηκε αποτέλεσμα."
                },
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt("ha-results")
            .max_height(380.)
            .show_rows(ui, 46., self.ha_matches.len(), |ui, range| {
                for i in range {
                    let entity = &self.catalog.entities[self.ha_matches[i]];
                    let selected = entity.id == self.ha_target && !self.ha_advanced;
                    let label = format!("{} · {}\n{}", entity.name, entity.state, entity.id);
                    if ui
                        .add_sized(
                            [ui.available_width(), 46.],
                            Button::new(&label).selected(selected).truncate(),
                        )
                        .on_hover_text(&label)
                        .clicked()
                    {
                        self.set_target(entity.id.clone());
                    }
                }
            });
    }

    fn assignment(&mut self, ui: &mut Ui) {
        ui.heading("Ανάθεση");
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("ha-profile")
                .selected_text(self.profile().name.clone())
                .show_ui(ui, |ui| {
                    for (i, p) in self.draft.profiles.iter().enumerate() {
                        ui.selectable_value(&mut self.profile, i, &p.name);
                    }
                });
            ComboBox::from_id_salt("ha-key")
                .selected_text(format!("K{}", self.key))
                .show_ui(ui, |ui| {
                    for i in 1..=9 {
                        if ui
                            .selectable_label(self.key == i, format!("K{i}"))
                            .clicked()
                        {
                            self.select_key(i);
                        }
                    }
                });
        });
        let Some(k) = self.profile().keys.iter().find(|k| k.id == self.key) else {
            return;
        };
        let count = k.actions.len();
        let steps = k
            .actions
            .iter()
            .map(|a| a.kind.title())
            .collect::<Vec<_>>()
            .join(" → ");
        muted(
            ui,
            if count == 0 {
                "Κενό πλήκτρο".to_string()
            } else {
                format!("Τώρα: {steps}")
            },
        );
        ui.separator();
        if ui
            .checkbox(&mut self.ha_advanced, "Προχωρημένες επιλογές · JSON")
            .changed()
            && !self.ha_advanced
        {
            self.set_target(self.ha_target.clone());
        }
        if self.ha_advanced {
            let title = ui.label("Υπηρεσία");
            ui.add(
                TextEdit::singleline(&mut self.ha_service)
                    .hint_text("light.turn_off")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(title.id);
            let title = ui.label("Παράμετροι JSON");
            ui.add(
                TextEdit::multiline(&mut self.ha_data)
                    .code_editor()
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(title.id);
            ui.small("Για όλα τα φώτα: light.turn_off με {\"entity_id\":\"all\"}.");
        } else {
            if self.ha_target.is_empty() {
                muted(
                    ui,
                    "Διάλεξε οντότητα από τον κατάλογο. Για χειροκίνητη ρύθμιση χρησιμοποίησε JSON.",
                );
                return;
            }
            ui.colored_label(MINT, &self.ha_target);
            let domain = self.ha_target.split('.').next();
            let mut services = self
                .catalog
                .services
                .iter()
                .filter(|s| s.id.split('.').next() == domain)
                .peekable();
            if services.peek().is_none() {
                muted(ui, "Δεν βρέθηκε διαθέσιμη ενέργεια για αυτή την οντότητα.");
                return;
            }
            ComboBox::from_id_salt("ha-services")
                .width(ui.available_width())
                .selected_text(if self.ha_service.is_empty() {
                    "Διάλεξε ενέργεια"
                } else {
                    &self.ha_service
                })
                .show_ui(ui, |ui| {
                    for s in services {
                        ui.selectable_value(
                            &mut self.ha_service,
                            s.id.clone(),
                            format!("{} · {}", s.id, s.name),
                        );
                    }
                });
        }
        let action = match self.ha_action() {
            Ok(a) => a,
            Err(e) => {
                ui.colored_label(tint(3), e);
                return;
            }
        };
        ui.label(format!(
            "{} / K{}  →  {}",
            self.profile().name,
            self.key,
            action.value
        ));
        let mut append = false;
        let mut replace = false;
        ui.horizontal_wrapped(|ui| {
            append = primary(ui, "Προσθήκη βήματος", count < 12).clicked();
            if count != 0 {
                replace = ui.button(format!("Αντικατάσταση ({count})")).clicked();
            }
        });
        if append || replace {
            let Some(k) = self.draft.profiles[self.profile]
                .keys
                .iter_mut()
                .find(|k| k.id == self.key)
            else {
                return;
            };
            if replace {
                k.actions.clear();
            }
            if k.actions.is_empty() {
                k.label = action.value.chars().take(40).collect();
                k.tint = 3;
            }
            k.actions.push(action);
            self.notice = Some((
                format!(
                    "Η ανάθεση στο K{} έγινε χωρίς εκτέλεση. Αποθήκευσε τα πλήκτρα.",
                    self.key
                ),
                false,
            ));
            self.page = Page::Deck;
        }
    }

    pub(super) fn home_page(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().id_salt("home-page").show(ui, |ui| {
            card().show(ui, |ui| self.connection(ui));
            ui.add_space(8.);
            ui.columns(2, |cols| {
                card().show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    self.entities(ui);
                });
                card().show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    self.assignment(ui);
                });
            });
        });
    }
}
