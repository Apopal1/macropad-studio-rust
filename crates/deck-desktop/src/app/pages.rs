use super::*;
use deck_domain::{
    artwork::{Frame as ArtFrame, pixel, set_pixel},
    oled_label,
};
impl Studio {
    // Advance against the original timeline. Input repaints must not reset the deadline.
    pub(super) fn playback_tick(&mut self, now: Instant) -> Duration {
        let frames = &self.art.keys[self.key as usize - 1].frames;
        let mut elapsed = now.saturating_duration_since(self.frame_started);
        let cycle: Duration = frames
            .iter()
            .map(|f| Duration::from_millis(f.duration_ms.into()))
            .sum();
        if elapsed >= cycle {
            elapsed = Duration::from_nanos((elapsed.as_nanos() % cycle.as_nanos()) as u64);
            self.frame_started = now - elapsed;
        }
        loop {
            let frame_duration = Duration::from_millis(frames[self.frame].duration_ms.into());
            if elapsed < frame_duration {
                return frame_duration - elapsed;
            }
            elapsed -= frame_duration;
            self.frame_started += frame_duration;
            self.frame = (self.frame + 1) % frames.len();
        }
    }

    pub(super) fn display_page(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .id_salt("display-page")
            .show(ui, |ui| self.oled_content(ui));
    }
    fn oled_content(&mut self, ui: &mut Ui) {
        ui.heading(format!("Γραφικό OLED · K{}", self.key));
        ui.horizontal_wrapped(|ui| {
            for id in 1..=9 {
                if ui
                    .selectable_label(self.key == id, format!("K{id}"))
                    .clicked()
                {
                    self.select_key(id);
                }
            }
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Εισαγωγή εικόνας / GIF…").clicked() {
                self.send(Command::ImportImage(self.key));
            }

            if self.art_dirty() {
                ui.colored_label(tint(3), "Μη αποθηκευμένες αλλαγές");
            } else if self.verified_key == Some(self.key) {
                ui.colored_label(MINT, "Το pad επιβεβαίωσε την παραλαβή.");
            } else {
                ui.colored_label(MUTED, "Αποθηκευμένο στο PC");
            }
            if ui
                .add_enabled(
                    !self.art_dirty() && self.status.usb_connected && !self.status.demo,
                    Button::new(format!("Αποστολή K{} στο pad", self.key)),
                )
                .clicked()
            {
                self.verified_key = None;
                self.send(Command::Upload {
                    key: self.key,
                    clip: self.art_saved.keys[self.key as usize - 1].clone(),
                });
            }
        });
        muted(
            ui,
            "Κοινό γραφικό ανά πλήκτρο για όλα τα modes · 128×64 · έως 24 καρέ. Η πάνω ζώνη δείχνει πάντα το mode.",
        );
        ui.add_space(14.0);

        let count = self.art.keys[self.key as usize - 1].frames.len();
        self.frame = self.frame.min(count - 1);
        if self.playing && count > 1 {
            ui.ctx()
                .request_repaint_after(self.playback_tick(Instant::now()));
        }
        card().show(ui, |ui| {
            let scale = ((ui.available_width() - 20.0) / 128.0).clamp(3.0, 6.0);
            let size = vec2(128.0 * scale, 64.0 * scale);
            let (r, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
            ui.painter().rect_filled(r, 0, Color32::from_rgb(4, 13, 14));
            let b = &self.art.keys[self.key as usize - 1].frames[self.frame].bitmap;

            for y in 14..64 {
                for x in 0..128 {
                    if pixel(b, x, y) {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                r.min + vec2(x as f32 * scale, y as f32 * scale),
                                vec2(scale, scale),
                            ),
                            0,
                            MINT,
                        );
                    }
                }
            }

            let header = Rect::from_min_size(r.min, vec2(size.x, 14.0 * scale));
            ui.painter()
                .rect_filled(header, 0, Color32::from_rgb(17, 42, 35));
            ui.painter().text(
                header.center(),
                Align2::CENTER_CENTER,
                format!(
                    "{}  {}",
                    self.profile + 1,
                    oled_label(self.profile(), self.profile)
                ),
                FontId::monospace(scale * 2.8),
                MINT,
            );
            if !self.playing
                && (response.dragged() || response.clicked())
                && let Some(pos) = response.interact_pointer_pos()
            {
                let x = ((pos.x - r.min.x) / scale) as usize;
                let y = ((pos.y - r.min.y) / scale) as usize;
                let erase = self.eraser || ui.input(|i| i.pointer.secondary_down());
                set_pixel(
                    &mut self.art.keys[self.key as usize - 1].frames[self.frame].bitmap,
                    x,
                    y,
                    !erase,
                );
            }

            response
                .on_hover_text("Σχεδίασε κάτω από την ένδειξη mode. Διάλεξε γόμα για διαγραφή.");
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    count > 1,
                    Button::new(if self.playing {
                        "Παύση"
                    } else {
                        "Αναπαραγωγή"
                    }),
                )
                .clicked()
            {
                self.playing = !self.playing;
                self.frame_started = Instant::now();
            }
            ui.selectable_value(&mut self.eraser, false, "Μολύβι");
            ui.selectable_value(&mut self.eraser, true, "Γόμα");
            ui.label(format!("Καρέ {} / {}", self.frame + 1, count));
            let mut f = self.frame as u32;
            if ui
                .add(Slider::new(&mut f, 0..=count as u32 - 1).show_value(false))
                .changed()
            {
                self.frame = f as usize;
                self.playing = false;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let clip = &mut self.art.keys[self.key as usize - 1];
            if ui
                .add_enabled(clip.frames.len() < 24, Button::new("Αντιγραφή καρέ"))
                .clicked()
            {
                let f = clip.frames[self.frame].clone();
                clip.frames.insert(self.frame + 1, f);
                self.frame += 1;
            }

            if ui
                .add_enabled(clip.frames.len() > 1, Button::new("Διαγραφή καρέ"))
                .clicked()
            {
                self.playing = false;
                clip.frames.remove(self.frame);
                self.frame = self.frame.saturating_sub(1);
            }

            if ui.button("Καθαρισμός καρέ").clicked() {
                clip.frames[self.frame] = ArtFrame::default();
            }
            ui.label("Διάρκεια");
            ui.add(
                Slider::new(&mut clip.frames[self.frame].duration_ms, 125..=2000)
                    .step_by(125.0)
                    .suffix(" ms"),
            );
        });

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Εξαγωγή artwork JSON…").clicked() {
                self.send(Command::ExportArtwork(self.art.clone()));
            }

            if ui.button("Εισαγωγή γραφικών JSON…").clicked() {
                if self.art_dirty() {
                    self.notice = Some(("Αποθήκευσε ή αναίρεσε πρώτα τα γραφικά.".into(), true));
                } else {
                    self.send(Command::ImportArtwork);
                }
            }
        });
        muted(
            ui,
            "GIF έως 512×512 και 24 καρέ. Διάρκεια καρέ 125–2.000 ms σε βήματα των 125 ms.",
        );
    }
    pub(super) fn activity_page(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Ζωντανή δραστηριότητα");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Καθαρισμός προβολής").clicked() {
                    self.activity.clear();
                }
            });
        });
        muted(
            ui,
            "Έως 200 εγγραφές στη μνήμη. Χωρίς tokens, περιεχόμενο κειμένου ή διαδρομές συσκευής.",
        );
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.activity_search)
                    .hint_text("Αναζήτηση μηνύματος ή #εργασίας")
                    .desired_width(300.0)
                    .margin(Margin::same(8)),
            );
            ui.checkbox(&mut self.errors_only, "Μόνο σφάλματα");
        });
        let q = self.activity_search.trim().to_lowercase();
        ui.add_space(8.0);
        card().show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("activity-log")
                .show(ui, |ui| {
                    let mut visible = false;
                    for a in self.activity.iter().rev() {
                        if self.errors_only && !a.error {
                            continue;
                        }
                        let job = a.job_id.map(|n| format!("#{n}")).unwrap_or_default();
                        if !q.is_empty()
                            && !job.contains(&q)
                            && !a.message.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        visible = true;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&a.time).monospace().size(12.0).color(MUTED));
                            if !job.is_empty() {
                                ui.colored_label(MINT, job);
                            }
                            ui.label(RichText::new(&a.message).color(if a.error {
                                RED
                            } else {
                                TEXT
                            }));
                        });
                        ui.separator();
                    }
                    if !visible {
                        muted(ui, "Δεν υπάρχουν καταχωρίσεις που ταιριάζουν.");
                    }
                });
        });
    }

    pub(super) fn settings_page(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .id_salt("settings-page")
            .show(ui, |ui| {
                ui.columns(2, |cols| {
                    card().show(&mut cols[0], |ui| self.mode_settings(ui));
                    card().show(&mut cols[1], |ui| self.import_settings(ui));
                });
                ui.add_space(8.);
                card().show(ui, |ui| self.diagnostics(ui));
            });
    }
    fn mode_settings(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        ui.heading("Διαχείριση modes");
        ComboBox::from_id_salt("mode-settings")
            .width(ui.available_width())
            .selected_text(format!("{} · {}", self.profile + 1, self.profile().name))
            .show_ui(ui, |ui| {
                for (i, p) in self.draft.profiles.iter().enumerate() {
                    ui.selectable_value(&mut self.profile, i, format!("{} · {}", i + 1, p.name));
                }
            });
        let mode = &mut self.draft.profiles[self.profile];
        let label = ui.label("Όνομα");
        ui.add(
            TextEdit::singleline(&mut mode.name)
                .char_limit(50)
                .desired_width(f32::INFINITY)
                .margin(Margin::same(6)),
        )
        .labelled_by(label.id);

        let label = ui.label("Όνομα OLED · έως 16 λατινικοί χαρακτήρες");
        ui.add(
            TextEdit::singleline(&mut mode.oled_name)
                .hint_text("Αυτόματη μεταγραφή")
                .char_limit(16)
                .desired_width(f32::INFINITY)
                .margin(Margin::same(6)),
        )
        .labelled_by(label.id);

        let id = mode.id.clone();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.draft.profiles.len() < 12, Button::new("Αντιγραφή"))
                .clicked()
            {
                self.add_profile(true);
            }

            if ui
                .add_enabled(
                    self.draft.profiles.len() > 1 && !self.protected(&id),
                    Button::new("Αφαίρεση"),
                )
                .clicked()
            {
                self.confirm = Some(Confirm::DeleteProfile(id.clone()));
            }

            ui.menu_button("Αντιστοίχιση σε θέση", |ui| {
                for (slot, p) in self.draft.profiles.iter().take(8).enumerate() {
                    if ui
                        .add_enabled(
                            slot != self.profile,
                            Button::new(format!("K9 + K{} · {}", slot + 1, p.name)),
                        )
                        .clicked()
                    {
                        self.confirm = Some(Confirm::MapProfile {
                            id: id.clone(),
                            slot,
                        });
                        ui.close();
                    }
                }
            });
        });
        ui.small("Θέσεις 1–8: pad. Θέσεις 9–12: βιβλιοθήκη.");
    }
    fn import_settings(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        ui.heading("Αντίγραφα και μεταφορά");
        muted(
            ui,
            "Εισαγωγή προφίλ V1, V3 και V4. Έλεγξε όλες τις ενέργειες πριν αποθηκεύσεις.",
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Εισαγωγή JSON…").clicked() {
                if self.dirty() {
                    self.confirm = Some(Confirm::Import);
                } else {
                    self.send(Command::ImportConfig);
                }
            }
            if ui.button("Εξαγωγή JSON…").clicked() {
                self.send(Command::ExportConfig(self.draft.clone()));
            }
        });
        ui.small("Χωρίς διαπιστευτήρια HA. Εξαγωγή γραφικών: Οθόνη OLED.");

        ui.separator();
        ui.heading("Εμφάνιση");
        if ui
            .add(
                Slider::new(&mut self.zoom, 0.8..=1.3)
                    .step_by(0.05)
                    .text("Κλίμακα UI"),
            )
            .changed()
        {
            ui.ctx().set_zoom_factor(self.zoom);
        }

        ui.small(format!("Control Deck Studio {}", env!("CARGO_PKG_VERSION")));
    }
    fn diagnostics(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        ui.heading("Σύνδεση και διάγνωση");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.status.demo, Button::new("Επανέλεγχος USB"))
                .clicked()
            {
                self.send(Command::RefreshDevice);
            }

            ui.label(&self.status.usb_message);
            if !self.status.firmware.is_empty() {
                ui.label(format!("Firmware {}", self.status.firmware));
            }
        });
        if self.status.demo {
            muted(
                ui,
                "Προσομοίωση · Είσοδοι ανενεργές. Οι αλλαγές αποθηκεύονται σε ξεχωριστό φάκελο.",
            );
        } else {
            let input = &self.status.input;
            ui.label(format!(
                "Είσοδοι Windows: {} / 72 · {} συγκρούσεις · {} χαμένες είσοδοι",
                input.registered,
                input.conflicts.len(),
                input.dropped
            ));
            for &id in &input.conflicts {
                if (1..=72).contains(&id) {
                    let bank = (id - 1) / 9;
                    let key = (id - 1) % 9 + 1;
                    let label = self
                        .saved
                        .profiles
                        .get(bank as usize)
                        .map(|p| p.name.as_str())
                        .unwrap_or("Χωρίς mode");

                    let prefix = [
                        "",
                        "Ctrl+",
                        "Shift+",
                        "Ctrl+Shift+",
                        "Alt+",
                        "Ctrl+Alt+",
                        "Alt+Shift+",
                        "Ctrl+Alt+Shift+",
                    ][bank as usize];

                    ui.colored_label(
                        RED,
                        format!(
                            "Σύγκρουση · {} · {label} · K{key} · {prefix}F{}",
                            bank + 1,
                            key + 12
                        ),
                    );
                }
            }
            ui.small(
                "Κλείσε το παλιό Studio και επανεκκίνησε τη V4 για τις δεσμευμένες συντομεύσεις.",
            );
        }
        ui.label(format!(
            "Home Assistant: {}",
            if self.status.ha_connected {
                &self.status.ha_url
            } else {
                "Εκτός σύνδεσης"
            }
        ));
        ui.separator();
        ui.label(format!("Φάκελος δεδομένων: {}", self.status.data_dir));
    }
}
