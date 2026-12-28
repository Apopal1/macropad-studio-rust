mod chrome;
mod deck;
mod editor;
mod home;
mod inspector;
mod pages;

use crate::theme::*;
use deck_domain::{Config, Profile, artwork::Artwork};
use deck_platform::ha::Catalog;
use deck_runtime::{Activity, Command, Event, Runtime, Status};
use eframe::egui::*;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Deck,
    Display,
    Home,
    Activity,
    Settings,
}

#[derive(Clone)]
enum Confirm {
    Revert,
    RevertArt,
    Import,
    DeleteProfile(String),
    MapProfile { id: String, slot: usize },
    Close,
}

// File dialogs are serialized by the controller. Their results must still
// describe the draft from which the user initiated the operation.
enum PendingFile {
    Config(Box<Config>),
    Art(Artwork),
    Export,
}

pub struct Studio {
    runtime: Runtime,
    draft: Config,
    saved: Config,
    imported: bool,
    art: Artwork,
    art_saved: Artwork,
    verified_key: Option<u8>,
    status: Status,
    ready: bool,
    fatal: bool,
    page: Page,
    profile: usize,
    key: u8,
    activity: VecDeque<Activity>,
    errors_only: bool,
    activity_search: String,
    notice: Option<(String, bool)>,
    confirm: Option<Confirm>,
    file: Option<PendingFile>,
    allow_close: bool,
    frame: usize,
    playing: bool,
    frame_started: Instant,
    eraser: bool,
    catalog: Catalog,
    ha_url: String,
    ha_editing: bool,
    ha_token: String,
    ha_search: String,
    ha_service: String,
    ha_data: String,
    ha_target: String,
    ha_advanced: bool,
    ha_index: Vec<String>,
    ha_matches: Vec<usize>,
    zoom: f32,
    action_search: String,
    mapping_table: bool,
    action_category: usize,
    preview_steps: bool,
    compact_library: bool,
}

impl Studio {
    pub fn new(cc: &eframe::CreationContext<'_>, demo: bool, root: Option<PathBuf>) -> Self {
        Self::create(&cc.egui_ctx, demo, root)
    }
    fn create(ctx: &Context, demo: bool, root: Option<PathBuf>) -> Self {
        setup(ctx);
        let ctx = ctx.clone();
        Self {
            runtime: Runtime::start(demo, root, Arc::new(move || ctx.request_repaint())),
            draft: Config::default(),
            saved: Config::default(),
            imported: false,
            art: Artwork::default(),
            art_saved: Artwork::default(),
            verified_key: None,
            status: Status {
                demo,
                ..Default::default()
            },
            ready: false,
            fatal: false,
            page: Page::Deck,
            profile: 0,
            key: 1,
            activity: VecDeque::new(),
            errors_only: false,
            activity_search: String::new(),
            notice: None,
            confirm: None,
            file: None,
            allow_close: false,
            frame: 0,
            playing: false,
            frame_started: Instant::now(),
            eraser: false,
            catalog: Catalog::default(),
            ha_url: String::new(),
            ha_editing: false,
            ha_token: String::new(),
            ha_search: String::new(),
            ha_service: String::new(),
            ha_data: "{}".into(),
            ha_target: String::new(),
            ha_advanced: false,
            ha_index: vec![],
            ha_matches: vec![],
            zoom: 1.0,
            action_search: String::new(),
            mapping_table: false,
            action_category: 4,
            preview_steps: false,
            compact_library: false,
        }
    }

    fn send(&mut self, c: Command) {
        let pending = match &c {
            Command::ImportConfig | Command::PickApplication { .. } => {
                Some(PendingFile::Config(Box::new(self.draft.clone())))
            }
            Command::ImportArtwork | Command::ImportImage(_) => {
                Some(PendingFile::Art(self.art.clone()))
            }
            Command::ExportArtwork(_) | Command::ExportConfig(_) => Some(PendingFile::Export),
            _ => None,
        };
        if pending.is_some() && self.file.is_some() {
            self.notice = Some(("Ολοκλήρωσε πρώτα την επιλογή αρχείου.".into(), true));
            return;
        }
        match self.runtime.send(c) {
            Ok(()) if pending.is_some() => self.file = pending,
            Ok(()) => {}
            Err(e) => self.notice = Some((e.to_string(), true)),
        }
    }
    fn events(&mut self) {
        while let Ok(event) = self.runtime.events.try_recv() {
            self.receive(event);
        }
    }

    fn receive(&mut self, e: Event) {
        match e {
            Event::Ready {
                config,
                artwork,
                status,
            } => {
                self.saved = config.clone();
                self.replace_profiles(config, false);
                self.art_saved = artwork.clone();
                self.art = artwork;
                self.status = status;
                self.ready = true;
            }
            Event::Saved(c) => {
                self.saved = c;
                if self.saved.profiles == self.draft.profiles {
                    self.imported = false;
                }
                self.notice = Some((
                    if self.dirty() {
                        "Αποθηκεύτηκε η προηγούμενη έκδοση. Υπάρχουν νεότερες αλλαγές."
                    } else {
                        "Τα πλήκτρα αποθηκεύτηκαν στο PC."
                    }
                    .into(),
                    false,
                ));
            }
            Event::ActiveChanged(id) => {
                self.saved.active_profile = id.clone();
                // Imported IDs have their own namespace. Preserve their active choice.
                if !self.imported && self.draft.profiles.iter().take(8).any(|p| p.id == id) {
                    self.draft.active_profile = id;
                }
            }
            Event::IoFinished => self.file = None,
            Event::Imported(c) => {
                if self.file_target_matches(false) {
                    self.replace_profiles(c, true);
                    self.notice = Some((
                        "Έλεγξε τα εισαγόμενα προφίλ πριν από την αποθήκευση.".into(),
                        false,
                    ));
                }
            }
            Event::ApplicationPicked {
                profile,
                key,
                step,
                path,
            } => {
                if self.file_target_matches(false)
                    && let Some(a) = self
                        .draft
                        .profiles
                        .iter_mut()
                        .find(|p| p.id == profile)
                        .and_then(|p| p.keys.iter_mut().find(|k| k.id == key))
                        .and_then(|k| k.actions.get_mut(step))
                    && a.kind == deck_domain::ActionKind::Application
                {
                    a.value = path;
                }
            }
            Event::ArtworkImported { key, clip } => {
                if self.file_target_matches(true)
                    && let Some(target) = self.art.keys.get_mut(usize::from(key).wrapping_sub(1))
                {
                    *target = clip;
                    self.frame = 0;
                    self.playing = false;
                }
            }
            Event::ArtworkBankImported(bank) => {
                if self.file_target_matches(true) {
                    self.art = bank;
                    self.playing = false;
                    self.frame = 0;
                }
            }
            Event::ArtworkVerified { key, clip } => {
                let index = usize::from(key).wrapping_sub(1);
                if self.art_saved.keys.get(index) != Some(&clip)
                    || self.art.keys.get(index) != Some(&clip)
                {
                    self.verified_key = None;
                    self.notice = Some((
                        format!(
                            "Το pad παρέλαβε παλαιότερη έκδοση του K{key}. Στείλε τη νέα έκδοση μετά την αποθήκευση."
                        ),
                        true,
                    ));
                    return;
                }
                self.verified_key = Some(key);
                self.notice = Some((
                    format!("Το pad επιβεβαίωσε την παραλαβή του K{key}."),
                    false,
                ));
            }
            Event::ArtworkSaved(a) => {
                self.art_saved = a;
                self.verified_key = None;
                self.notice = Some((
                    if self.art_dirty() {
                        "Υπάρχουν νεότερες αλλαγές στην OLED."
                    } else {
                        "Τα γραφικά αποθηκεύτηκαν στο PC."
                    }
                    .into(),
                    false,
                ));
            }
            Event::Status(s) => {
                // Never write a live connection back into an edited credentials form.
                if !self.ha_editing && self.ha_token.is_empty() && self.ha_url.is_empty() {
                    self.ha_url.clone_from(&s.ha_url);
                }
                if !s.usb_connected {
                    self.verified_key = None;
                }
                self.status = s;
            }
            Event::Catalog(c) => self.install_catalog(c),
            Event::Activity(a) => {
                if self.activity.len() >= 200 {
                    self.activity.pop_front();
                }
                if a.error {
                    self.notice = Some((a.message.clone(), true));
                }
                self.activity.push_back(a);
            }
            Event::Notice(s) => self.notice = Some((s, true)),
            Event::Fatal(s) => {
                self.file = None;
                self.notice = Some((s, true));
                self.fatal = true;
                self.ready = false;
            }
        }
    }

    fn file_target_matches(&mut self, artwork: bool) -> bool {
        let current = match &self.file {
            Some(PendingFile::Config(c)) => !artwork && c.as_ref() == &self.draft,
            Some(PendingFile::Art(a)) => artwork && a == &self.art,
            _ => false,
        };
        if !current {
            self.notice = Some((
                "Ο στόχος άλλαξε. Διατηρήθηκαν οι αλλαγές σου. Επίλεξε ξανά το αρχείο.".into(),
                true,
            ));
        }
        current
    }

    fn render(&mut self, ctx: &Context) {
        self.events();
        if self.page != Page::Display {
            self.playing = false;
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && (self.dirty() || self.art_dirty() || self.file.is_some())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.file.is_none() {
                self.confirm = Some(Confirm::Close);
            }
        }
        if self.ready
            && !self.preview_steps
            && self.confirm.is_none()
            && self.file.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S))
        {
            self.save_current();
        }
        self.navigation(ctx);
        self.footer(ctx);
        let margin = if self.page == Page::Deck {
            Margin::ZERO
        } else {
            Margin::symmetric(22, 16)
        };
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(margin))
            .show(ctx, |ui| {
                if !self.ready {
                    ui.heading(if self.fatal {
                        "Δεν ξεκίνησε η υπηρεσία."
                    } else {
                        "Φόρτωση τοπικών ρυθμίσεων…"
                    });
                    if self.fatal {
                        if let Some((msg, _)) = &self.notice {
                            ui.colored_label(RED, msg);
                        }
                    } else {
                        ui.spinner();
                    }
                    return;
                }
                match self.page {
                    Page::Deck => self.deck_page(ui),
                    Page::Display => self.display_page(ui),
                    Page::Home => self.home_page(ui),
                    Page::Activity => self.activity_page(ui),
                    Page::Settings => self.settings_page(ui),
                }
            });
        self.confirmation(ctx);
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }
}

#[cfg(test)]
mod headless;
#[cfg(test)]
mod integration_tests;
