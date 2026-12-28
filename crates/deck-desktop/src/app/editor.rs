use super::*;
use deck_domain::{ActionKind, HARDWARE_MODES, MAX_PROFILES};

impl Studio {
    pub(super) fn dirty(&self) -> bool {
        self.draft != self.saved
    }
    pub(super) fn art_dirty(&self) -> bool {
        self.art != self.art_saved
    }
    pub(super) fn profile(&self) -> &Profile {
        &self.draft.profiles[self.profile]
    }
    pub(super) fn select_profile(&mut self, index: usize) {
        self.profile = index.min(self.draft.profiles.len() - 1);
    }
    pub(super) fn select_key(&mut self, key: u8) {
        self.key = key.clamp(1, 9);
        self.frame = 0;
        self.playing = false;
    }
    pub(super) fn replace_profiles(&mut self, config: Config, imported: bool) {
        let selection = &self.profile().id;
        self.profile = config
            .profiles
            .iter()
            .position(|p| p.id == *selection)
            .or_else(|| {
                config
                    .profiles
                    .iter()
                    .position(|p| p.id == config.active_profile)
            })
            .unwrap_or_default();
        self.draft = config;
        self.imported = imported;
    }
    pub(super) fn save(&mut self) {
        if !self.dirty() {
            return;
        }
        match self.draft.validate() {
            Ok(()) => self.send(Command::Save(self.draft.clone())),
            Err(e) => self.notice = Some((e.to_string(), true)),
        }
    }
    pub(super) fn save_current(&mut self) {
        if self.page == Page::Display {
            if self.art_dirty() {
                self.send(Command::SaveArtwork(self.art.clone()));
            }
        } else {
            self.save();
        }
    }
    pub(super) fn revert(&mut self) {
        self.confirm = Some(if self.page == Page::Display {
            Confirm::RevertArt
        } else {
            Confirm::Revert
        });
    }

    pub(super) fn add_profile(&mut self, duplicate: bool) {
        if self.draft.profiles.len() >= MAX_PROFILES {
            return;
        }
        let mut p = self.profile().clone();
        let mut n = 1;
        while self
            .draft
            .profiles
            .iter()
            .any(|p| p.id == format!("custom-{n}"))
        {
            n += 1;
        }
        p.id = format!("custom-{n}");
        p.name = if duplicate {
            format!("{} copy", p.name.chars().take(40).collect::<String>())
        } else {
            format!("Mode {}", self.draft.profiles.len() + 1)
        };
        p.oled_name.clear();
        if !duplicate {
            for k in &mut p.keys {
                k.label = "Χωρίς ενέργεια".into();
                k.actions.clear();
            }
        }
        self.draft.profiles.push(p);
        self.select_profile(self.draft.profiles.len() - 1);
    }

    pub(super) fn referenced(&self, id: &str, deleting: bool) -> bool {
        self.draft
            .profiles
            .iter()
            .filter(|p| !deleting || p.id != id)
            .flat_map(|p| &p.keys)
            .flat_map(|k| &k.actions)
            .any(|a| a.kind == ActionKind::Mode && a.value == id)
    }
    pub(super) fn protected(&self, id: &str) -> bool {
        self.saved.active_profile == id || self.draft.active_profile == id
    }
    pub(super) fn remove_profile(&mut self, id: &str) -> Result<(), &'static str> {
        let Some(index) = self.draft.profiles.iter().position(|p| p.id == id) else {
            return Err("Το mode δεν υπάρχει πλέον.");
        };
        if self.draft.profiles.len() == 1 || self.protected(id) {
            return Err("Άλλαξε ενεργό mode πριν από τη διαγραφή.");
        }
        if self.referenced(id, true) {
            return Err(
                "Υπάρχουν πλήκτρα που ενεργοποιούν αυτό το mode. Άλλαξε πρώτα τις αναθέσεις.",
            );
        }
        let selected = self.profile().id.clone();
        self.draft.profiles.remove(index);
        self.profile = self
            .draft
            .profiles
            .iter()
            .position(|p| p.id == selected)
            .or_else(|| {
                self.draft
                    .profiles
                    .iter()
                    .position(|p| p.id == self.draft.active_profile)
            })
            .unwrap_or_default();
        Ok(())
    }
    pub(super) fn map_profile(&mut self, id: &str, slot: usize) -> Result<(), &'static str> {
        let Some(index) = self.draft.profiles.iter().position(|p| p.id == id) else {
            return Err("Το mode δεν υπάρχει πλέον.");
        };
        if slot >= HARDWARE_MODES || slot >= self.draft.profiles.len() {
            return Err("Μη έγκυρη θέση.");
        }
        let other = &self.draft.profiles[slot].id;
        if index >= HARDWARE_MODES && (self.protected(other) || self.referenced(other, false)) {
            return Err(
                "Το mode που θα βγει από το pad είναι ενεργό ή χρησιμοποιείται σε macro. Διάλεξε άλλη θέση.",
            );
        }
        self.draft.profiles.swap(index, slot);
        self.select_profile(slot);
        Ok(())
    }
    pub(super) fn confirmation(&mut self, ctx: &Context) {
        if self.file.is_some() {
            Modal::new(Id::new("file-pending")).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Επιλογή αρχείου σε εξέλιξη…");
                });
            });
            return;
        }
        let Some(kind) = self.confirm.clone() else {
            return;
        };
        let (heading, details, action) = match &kind {
            Confirm::Revert => (
                "Αναίρεση αλλαγών",
                "Επαναφορά όλων των πλήκτρων και των modes στην τελευταία τοπική αποθήκευση."
                    .into(),
                "Επαναφορά",
            ),
            Confirm::RevertArt => (
                "Αναίρεση γραφικών",
                "Επαναφορά γραφικών όλων των πλήκτρων στην τελευταία τοπική αποθήκευση.".into(),
                "Επαναφορά",
            ),
            Confirm::Import => (
                "Εισαγωγή προφίλ",
                "Η εισαγωγή θα αντικαταστήσει τις εκκρεμείς αλλαγές των πλήκτρων.".into(),
                "Επιλογή αρχείου",
            ),
            Confirm::DeleteProfile(id) => {
                let Some(i) = self.draft.profiles.iter().position(|p| p.id == *id) else {
                    self.confirm = None;
                    return;
                };
                let mut summary = format!(
                    "Αφαίρεση «{}» ({id}) από τα προφίλ;",
                    self.draft.profiles[i].name
                );
                for (j, p) in self
                    .draft
                    .profiles
                    .iter()
                    .enumerate()
                    .skip(i + 1)
                    .take_while(|(j, _)| *j <= HARDWARE_MODES)
                {
                    summary.push_str(&format!("\nK9 + K{j} → {}", p.name));
                }
                ("Αφαίρεση mode", summary, "Αφαίρεση")
            }
            Confirm::MapProfile { id, slot } => {
                let Some(i) = self.draft.profiles.iter().position(|p| p.id == *id) else {
                    self.confirm = None;
                    return;
                };
                let Some(dest) = self.draft.profiles.get(*slot) else {
                    self.confirm = None;
                    return;
                };
                let previous = if i < HARDWARE_MODES {
                    format!("K9 + K{}", i + 1)
                } else {
                    "Βιβλιοθήκη".into()
                };
                (
                    "Αντιστοίχιση σε θέση",
                    format!(
                        "K9 + K{} → {}\n{previous} → {}\n\nΟι αλλαγές ισχύουν μετά την αποθήκευση.",
                        slot + 1,
                        self.draft.profiles[i].name,
                        dest.name
                    ),
                    "Ανταλλαγή",
                )
            }
            Confirm::Close => (
                "Κλείσιμο χωρίς αποθήκευση;",
                "Υπάρχουν μη αποθηκευμένες αλλαγές σε πλήκτρα ή γραφικά.".into(),
                "Κλείσιμο χωρίς αποθήκευση",
            ),
        };
        let mut accept = false;
        let mut cancel = false;
        let modal = Modal::new(Id::new("confirm")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.heading(heading);
            ui.label(details);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                cancel = ui.button("Ακύρωση").clicked();
                accept = primary(ui, action, true).clicked();
            });
        });
        if cancel || modal.should_close() {
            self.confirm = None;
        } else if accept {
            self.confirm = None;
            let result = match kind {
                Confirm::DeleteProfile(id) => self.remove_profile(&id),
                Confirm::MapProfile { id, slot } => self.map_profile(&id, slot),
                Confirm::Revert => {
                    self.replace_profiles(self.saved.clone(), false);
                    Ok(())
                }
                Confirm::RevertArt => {
                    self.art = self.art_saved.clone();
                    self.select_key(self.key);
                    Ok(())
                }
                Confirm::Import => {
                    self.send(Command::ImportConfig);
                    Ok(())
                }
                Confirm::Close => {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    Ok(())
                }
            };
            if let Err(message) = result {
                self.notice = Some((message.into(), true));
            }
        }
    }
}
