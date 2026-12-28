//! Typed application boundary. All blocking work is owned by background threads.
mod device;
mod images;
mod io;
use anyhow::{Context, Result, bail};
use crossbeam_channel::{Receiver, Sender, bounded, never, select};
use deck_domain::{
    Action, ActionKind, Config,
    artwork::{Artwork, Clip},
};
use deck_platform::{
    InputListener, InputStatus, PadInput,
    ha::{Catalog, HaSessionId, HomeAssistant},
    usb::UsbDeck,
};
use deck_storage::{Store, atomic_write, read_bounded};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
#[derive(Clone, Default)]
pub struct Status {
    pub usb_connected: bool,
    pub usb_synced: bool,
    /// Last reported zero-based device bank, not the editor selection.
    pub pad_mode: Option<u8>,
    pub test_deadline: Option<Instant>,
    pub usb_message: String,
    pub firmware: String,
    pub input: InputStatus,
    pub paused: bool,
    pub ha_connected: bool,
    pub ha_url: String,
    pub demo: bool,
    pub data_dir: String,
    pub running_jobs: usize,
    pub io_busy: bool,
}
#[derive(Clone)]
pub struct Activity {
    pub message: String,
    pub error: bool,
    pub time: String,
    pub job_id: Option<u64>,
}
#[allow(clippy::large_enum_variant)]
pub enum Event {
    Ready {
        config: Config,
        artwork: Artwork,
        status: Status,
    },
    Saved(Config),
    ActiveChanged(String),
    ArtworkBankImported(Artwork),
    ArtworkVerified {
        key: u8,
        clip: Clip,
    },
    IoFinished,
    Imported(Config),
    ArtworkImported {
        key: u8,
        clip: Clip,
    },
    ArtworkSaved(Artwork),
    Status(Status),
    Catalog(Catalog),
    Activity(Activity),
    ApplicationPicked {
        profile: String,
        key: u8,
        step: usize,
        path: String,
    },
    Notice(String),
    Fatal(String),
}
pub enum Command {
    Save(Config),
    Activate(String),
    Pause(bool),
    CancelTest,
    Test {
        profile: String,
        key: u8,
        simulate: bool,
    },
    ImportConfig,
    ExportConfig(Config),
    SaveArtwork(Artwork),
    ImportImage(u8),
    ExportArtwork(Artwork),
    ImportArtwork,
    Upload {
        key: u8,
        clip: Clip,
    },
    ConnectHa {
        url: String,
        token: String,
    },
    RefreshHa,
    DisconnectHa,
    RefreshDevice,
    PickApplication {
        profile: String,
        key: u8,
        step: usize,
    },
    Shutdown,
}
// File selection results contain no user data in activity logs.
#[allow(clippy::large_enum_variant)]
enum Internal {
    Device(device::Update),
    IoDone {
        file: bool,
        result: std::result::Result<Option<Event>, String>,
    },
    UploadDone(u8, std::result::Result<Clip, String>),
    Mode {
        id: Option<String>,
        generation: u64,
        cancelled: Arc<AtomicBool>,
        reply: Sender<Result<()>>,
    },
    Done {
        job_id: u64,
        error: bool,
        message: String,
    },
}
struct Request {
    submitted: Instant,
    command: Command,
    test_token: Option<Arc<AtomicBool>>,
}

pub struct Runtime {
    pub events: Receiver<Event>,
    tx: Sender<Request>,
    test_token: Mutex<Arc<AtomicBool>>,
    stop: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
}
impl Runtime {
    pub fn start(demo: bool, root: Option<PathBuf>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = bounded(32);
        let (ev, events) = bounded(128);
        let stop = Arc::new(AtomicBool::new(false));
        let epoch = Arc::new(AtomicU64::new(0));
        let thread_stop = stop.clone();
        let thread_epoch = epoch.clone();
        std::thread::spawn(move || {
            if let Err(e) = controller(
                demo,
                root,
                rx,
                ev.clone(),
                wake.clone(),
                thread_stop,
                thread_epoch,
            ) {
                let _ = ev.send(Event::Fatal(e.to_string()));
                wake();
            }
        });
        Self {
            events,
            tx,
            test_token: Mutex::default(),
            stop,
            epoch,
        }
    }
    pub fn send(&self, c: Command) -> Result<()> {
        let submitted = Instant::now();
        // The controller can be waiting on disk or backpressure. Invalidate tests
        // at the caller, including a Test request that has not been dequeued yet.
        let test_token = match &c {
            Command::Test { .. } => Some(self.test_token.lock().unwrap().clone()),
            Command::CancelTest | Command::Pause(true) => {
                let old = std::mem::take(&mut *self.test_token.lock().unwrap());
                old.store(true, Ordering::Release);
                if matches!(c, Command::Pause(true)) {
                    self.epoch.fetch_add(1, Ordering::AcqRel);
                }
                None
            }
            _ => None,
        };
        self.tx
            .try_send(Request {
                submitted,
                command: c,
                test_token,
            })
            .map_err(|_| {
                anyhow::anyhow!(
                    "Η ουρά είναι γεμάτη ή η υπηρεσία σταμάτησε. Περίμενε και δοκίμασε ξανά."
                )
            })
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.epoch.fetch_add(1, Ordering::Relaxed);
        let _ = self.send(Command::Shutdown);
    }
}

struct Out {
    tx: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
}
impl Out {
    fn send(&self, event: Event) {
        // Only the background controller writes this bounded queue. Wake the consumer
        // before waiting for capacity, and again after delivery to avoid lost wakeups.
        if self.tx.is_full() {
            (self.wake)();
        }
        if self.tx.send(event).is_ok() {
            (self.wake)();
        }
    }
    fn log(&self, message: impl Into<String>, error: bool) {
        self.record(None, message, error);
    }
    fn record(&self, job_id: Option<u64>, message: impl Into<String>, error: bool) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            % 86400;
        self.send(Event::Activity(Activity {
            job_id,
            message: message.into(),
            error,
            time: format!(
                "{:02}:{:02}:{:02} UTC",
                secs / 3600,
                secs / 60 % 60,
                secs % 60
            ),
        }));
    }
}

struct Job {
    id: u64,
    actions: Vec<Action>,
    simulate: bool,
    epoch: u64,
    ha_session: Option<HaSessionId>,
    deadline: Option<Instant>,
    cancelled: Arc<AtomicBool>,
}

/// Reject events captured before a transition finished, even if they were
/// dequeued after the acknowledgement. Repeated polls must not move this fence.
#[derive(Default)]
struct InputGate(Option<Instant>);
impl InputGate {
    fn block(&mut self) {
        self.0 = None;
    }
    fn confirm(&mut self, now: Instant) {
        self.0.get_or_insert(now);
    }
    fn accepts(&self, at: Instant) -> bool {
        self.0.is_some_and(|since| at >= since)
    }
}

fn mapping_changed(before: &Config, after: &Config) -> bool {
    fn banks(c: &Config) -> impl Iterator<Item = (&str, &str, &str)> {
        c.profiles
            .iter()
            .take(deck_domain::HARDWARE_MODES)
            .map(|p| (p.id.as_str(), p.name.as_str(), p.oled_name.as_str()))
    }
    !banks(before).eq(banks(after))
}

struct Controller {
    config: Config,
    store: Store,
    ha: HomeAssistant,
    status: Status,
    device: Option<device::DeviceWorker>,
    out: Out,
    internal: Sender<Internal>,
    jobs: Sender<Job>,
    paused: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
    next_id: u64,
    active_test: Option<u64>,
    mapping_gate: InputGate,
    ha_gate: InputGate,
}

fn controller(
    demo: bool,
    root: Option<PathBuf>,
    commands: Receiver<Request>,
    events: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    stop: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
) -> Result<()> {
    let store = if demo {
        Store::open_demo(root)?
    } else {
        Store::open(root)?
    };
    let config = store.load_config()?;
    let artwork = store
        .load_artwork()
        .context("ART04: Δεν φορτώθηκαν τα γραφικά. Έλεγξε το artwork.previous.json.")?;
    let ha = HomeAssistant::new()?;
    // Keep legacy hotkeys available at startup without a native USB handle.
    let mapping_gate = InputGate(Some(Instant::now()));
    let listener = (!demo).then(InputListener::start);
    let mut inputs = listener
        .as_ref()
        .map(|l| l.inputs.clone())
        .unwrap_or_else(never);
    let (jobs, jobs_rx) = bounded(8);
    let (tx, internal) = bounded(32);
    let paused = Arc::new(AtomicBool::new(false));
    {
        let ha = ha.clone();
        let tx = tx.clone();
        let stop = stop.clone();
        let epoch = epoch.clone();
        let paused = paused.clone();
        std::thread::spawn(move || executor(jobs_rx, tx, ha, stop, epoch, paused));
    }
    let device = (!demo && cfg!(windows))
        .then(|| device::DeviceWorker::start(config.clone(), tx.clone(), stop.clone()));
    let status = Status {
        demo,
        data_dir: store.root.to_string_lossy().into(),
        usb_message: if demo {
            "Προσομοίωση · χωρίς πρόσβαση σε συσκευή"
        } else if cfg!(windows) {
            "USB δεν έχει ελεγχθεί"
        } else {
            "Προεπισκόπηση Linux · USB/Windows adapter μη διαθέσιμος"
        }
        .into(),
        ..Default::default()
    };
    let mut state = Controller {
        config,
        store,
        ha,
        status,
        device,
        out: Out { tx: events, wake },
        internal: tx,
        jobs,
        paused,
        epoch,
        next_id: 1,
        active_test: None,
        mapping_gate,
        ha_gate: InputGate::default(),
    };
    if !demo && state.store.secret_path().exists() {
        let h = state.ha.clone();
        let path = state.store.secret_path();
        io::launch(
            &mut state.status.io_busy,
            state.internal.clone(),
            false,
            move || {
                let bytes =
                    std::fs::read(path).context("HA01: Αδύνατη η ανάκτηση των στοιχείων HA.")?;
                Ok(Some(Event::Catalog(h.restore(&bytes)?)))
            },
        )?;
    }
    state.out.send(Event::Ready {
        config: state.config.clone(),
        artwork,
        status: state.status.clone(),
    });
    state.out.log(
        if demo {
            "Η προσομοίωση χρησιμοποιεί ξεχωριστά δεδομένα. Δεν εκτελούνται εξωτερικές ενέργειες."
        } else {
            "Το Studio ξεκίνησε."
        },
        false,
    );
    while !stop.load(Ordering::Acquire) {
        if let Some(l) = &listener {
            let dropped = l.drop_count();
            let update = l.status.try_recv().ok();
            if update.is_some() || dropped != state.status.input.dropped {
                if let Some(s) = update {
                    state.status.input = s;
                }
                state.status.input.dropped = dropped;
                state.publish();
            }
        }
        select! {
            recv(commands)->c=>match c {
                Err(_) | Ok(Request { command: Command::Shutdown, .. })=>break,
                Ok(request)=>if let Err(e)=state.command(request){
                    state.out.log(e.to_string(),true);
                    state.out.send(Event::Notice(e.to_string()));
                }
            },
            recv(inputs)->v=>match v {
                Ok(key)=>if let Err(e)=state.physical(key){state.out.log(e.to_string(),true);},
                Err(_)=>{inputs=never();state.status.input.available=false;
                    if cfg!(windows){state.out.log("Η υπηρεσία εισόδων σταμάτησε.",true);}
                }
            },
            recv(internal)->v=>if let Ok(v)=v{state.handle(v);},
            default(Duration::from_millis(100))=>continue,
        }
        state.publish();
    }
    stop.store(true, Ordering::Release);
    state.epoch.fetch_add(1, Ordering::AcqRel);
    Ok(())
}

impl Controller {
    fn publish(&self) {
        self.out.send(Event::Status(self.status.clone()));
    }

    fn sync(&mut self, select: bool) {
        if let Some(d) = &self.device {
            d.update(&self.config, select);
            self.status.usb_synced = false;
            self.status.usb_message = "USB-NATIVE · αναμονή συγχρονισμού".into();
        }
    }

    fn activate(&mut self, id: String, select: bool) -> Result<()> {
        let mut next = self.config.clone();
        next.active_profile = id.clone();
        self.store
            .save_config(&next)
            .context("Δεν αποθηκεύτηκε η αλλαγή mode.")?;
        self.config = next;
        self.sync(select);
        self.out.send(Event::ActiveChanged(id));
        Ok(())
    }

    fn command(
        &mut self,
        Request {
            submitted,
            command: c,
            test_token,
        }: Request,
    ) -> Result<()> {
        match c {
            Command::Shutdown => unreachable!(),
            Command::Save(c) => {
                self.store.save_config(&c)?;
                let remapped = self.device.is_some() && mapping_changed(&self.config, &c);
                if remapped {
                    self.mapping_gate.block();
                }
                self.config = c;
                self.sync(true);
                self.out.send(Event::Saved(self.config.clone()));
                self.out.log("Αποθηκεύτηκαν τα modes τοπικά.", false);
                if remapped {
                    self.out.send(Event::Notice("Νέα αντιστοίχιση modes. Τα πλήκτρα περιμένουν επιβεβαίωση μέσω USB-NATIVE.".into()));
                }
            }
            Command::Activate(id) => {
                self.activate(id, true)?;
                self.out.log("Άλλαξε το ενεργό mode της εφαρμογής.", false);
            }
            Command::Pause(value) => {
                self.paused.store(value, Ordering::Release);
                self.epoch.fetch_add(1, Ordering::AcqRel);
                self.status.paused = value;
                self.status.test_deadline = None;
                self.out.log(
                    if value {
                        "Τα macros τέθηκαν σε παύση. Οι εκκρεμείς ακολουθίες ακυρώθηκαν."
                    } else {
                        "Τα macros συνεχίζονται."
                    },
                    false,
                );
            }
            Command::Test {
                profile,
                key,
                simulate,
            } => {
                anyhow::ensure!(
                    self.status.running_jobs == 0,
                    "Υπάρχει ενεργή ακολουθία. Δοκίμασε όταν ολοκληρωθεί."
                );
                self.queue(
                    &profile,
                    key,
                    simulate || self.status.demo,
                    submitted,
                    test_token,
                )?;
            }
            Command::CancelTest => {
                self.status.test_deadline = None;
            }
            Command::SaveArtwork(a) => {
                self.store.save_artwork(&a)?;
                self.out.send(Event::ArtworkSaved(a));
                self.out
                    .log("Αποθηκεύτηκαν τα γραφικά στον υπολογιστή.", false);
            }
            file @ (Command::ImportConfig
            | Command::ExportConfig(_)
            | Command::ImportImage(_)
            | Command::ExportArtwork(_)
            | Command::ImportArtwork
            | Command::PickApplication { .. }) => {
                if let Err(e) = io::launch(
                    &mut self.status.io_busy,
                    self.internal.clone(),
                    true,
                    move || io::file_command(file),
                ) {
                    self.out.send(Event::IoFinished);
                    return Err(e);
                }
            }
            Command::Upload { key, clip } => {
                self.device
                    .as_ref()
                    .context("USB adapter μη διαθέσιμος.")?
                    .upload(key, clip)?;
                self.out.log(
                    "Η μεταφορά OLED μπήκε στην ουρά. Αναμονή επιβεβαίωσης από το pad.",
                    false,
                );
            }
            Command::ConnectHa { url, token } => {
                anyhow::ensure!(
                    !self.status.demo,
                    "Η προσομοίωση δεν συνδέεται σε Home Assistant."
                );
                let h = self.ha.clone();
                let path = self.store.secret_path();
                io::launch(
                    &mut self.status.io_busy,
                    self.internal.clone(),
                    false,
                    move || {
                        let catalog = h.connect_persisted(&url, token, |protected| {
                            if let Some(bytes) = protected {
                                atomic_write(&path, bytes, false).context(
                                    "HA02: Δεν αποθηκεύτηκαν τα στοιχεία HA. Η σύνδεση δεν άλλαξε.",
                                )?;
                            }
                            Ok(())
                        })?;
                        Ok(Some(Event::Catalog(catalog)))
                    },
                )?;
                self.ha_gate.block();
            }
            Command::RefreshHa => {
                anyhow::ensure!(
                    !self.status.demo,
                    "Η προσομοίωση δεν συνδέεται σε Home Assistant."
                );
                let h = self.ha.clone();
                io::launch(
                    &mut self.status.io_busy,
                    self.internal.clone(),
                    false,
                    move || Ok(Some(Event::Catalog(h.refresh()?))),
                )?;
            }
            Command::DisconnectHa => {
                anyhow::ensure!(
                    !self.status.demo && !self.status.io_busy,
                    "Η αποσύνδεση δεν είναι διαθέσιμη τώρα."
                );
                if let Err(e) = std::fs::remove_file(self.store.secret_path())
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    bail!("HA03: Δεν αφαιρέθηκαν τα αποθηκευμένα στοιχεία. Η σύνδεση δεν άλλαξε.");
                }
                self.ha.disconnect();
                self.ha_gate.block();
                self.status.ha_connected = false;
                self.status.ha_url.clear();
                self.out.send(Event::Catalog(Catalog::default()));
                self.out.log("Αφαιρέθηκε η σύνδεση HA.", false);
            }
            Command::RefreshDevice => {
                self.device
                    .as_ref()
                    .context("USB adapter μη διαθέσιμος.")?
                    .refresh()?;
                self.status.usb_synced = false;
                self.status.usb_message = "Έλεγχος USB…".into();
            }
        }
        Ok(())
    }

    fn physical(
        &mut self,
        PadInput {
            bank,
            key,
            captured_at,
        }: PadInput,
    ) -> Result<()> {
        anyhow::ensure!(
            self.mapping_gate.accepts(captured_at),
            "Το πάτημα αγνοήθηκε. Η νέα αντιστοίχιση χρειάζεται επιβεβαίωση USB-NATIVE."
        );
        let id = self
            .config
            .profiles
            .get(bank as usize)
            .context("Άγνωστο mode πλήκτρου.")?
            .id
            .clone();
        if self.config.active_profile != id {
            self.activate(id.clone(), false)?;
        }
        self.queue(&id, key, false, captured_at, None)
    }

    fn queue(
        &mut self,
        profile: &str,
        key: u8,
        simulate: bool,
        captured_at: Instant,
        test_token: Option<Arc<AtomicBool>>,
    ) -> Result<()> {
        anyhow::ensure!(!self.status.paused, "Τα macros είναι σε παύση.");
        let index = self
            .config
            .profiles
            .iter()
            .position(|p| p.id == profile)
            .context("Δεν βρέθηκε mode.")?;
        let k = self.config.profiles[index]
            .keys
            .iter()
            .find(|k| k.id == key)
            .context("Δεν βρέθηκε πλήκτρο.")?;
        anyhow::ensure!(
            !k.actions.is_empty(),
            "Το πλήκτρο δεν έχει ανατεθειμένη ενέργεια."
        );
        let id = self.next_id;
        if !simulate
            && k.actions
                .iter()
                .any(|a| a.kind == ActionKind::HomeAssistant)
        {
            anyhow::ensure!(
                self.ha_gate.accepts(captured_at),
                "Η σύνδεση HA άλλαξε ή δεν ήταν έτοιμη στο πάτημα. Έλεγξε τη σύνδεση και δοκίμασε ξανά."
            );
        }
        let test = test_token.is_some();
        let cancelled = test_token.unwrap_or_default();
        anyhow::ensure!(!cancelled.load(Ordering::Acquire), "Η δοκιμή ακυρώθηκε.");
        // Anchor the countdown to the user's click, not a possibly delayed dequeue.
        // A backlogged controller must not start a test in a different foreground app.
        let deadline = (test && !simulate).then(|| captured_at + Duration::from_secs(3));
        if let Some(deadline) = deadline {
            anyhow::ensure!(
                deadline.saturating_duration_since(Instant::now()) >= Duration::from_secs(2),
                "Η δοκιμή καθυστέρησε και ακυρώθηκε. Δοκίμασε ξανά."
            );
        }
        let job = Job {
            id,
            actions: k.actions.clone(),
            simulate,
            epoch: self.epoch.load(Ordering::Acquire),
            ha_session: self.ha.session_id(),
            deadline,
            cancelled,
        };
        self.jobs.try_send(job).map_err(|_| {
            anyhow::anyhow!("Η ουρά macros είναι γεμάτη. Το πάτημα δεν εκτελέστηκε.")
        })?;
        self.next_id += 1;
        self.status.running_jobs += 1;
        if test {
            self.active_test = Some(id);
            self.status.test_deadline = deadline;
        }
        let kind = if simulate {
            "Προσομοίωση"
        } else if test {
            "Προγραμματισμένη δοκιμή"
        } else {
            "Πάτημα"
        };
        self.out.record(
            Some(id),
            format!("{kind} · K{key} · mode {}.", index + 1),
            false,
        );
        Ok(())
    }

    fn handle(&mut self, v: Internal) {
        match v {
            Internal::Done {
                job_id,
                error,
                message,
            } => {
                self.status.running_jobs = self.status.running_jobs.saturating_sub(1);
                if self.active_test == Some(job_id) {
                    self.active_test = None;
                    self.status.test_deadline = None;
                }
                self.out.record(Some(job_id), message, error);
            }
            Internal::UploadDone(key, result) => match result {
                Ok(clip) => {
                    self.out.send(Event::ArtworkVerified { key, clip });
                    self.out.log(
                        format!("Το pad επιβεβαίωσε την αποθήκευση γραφικού K{key}."),
                        false,
                    );
                }
                Err(e) => self.out.log(e, true),
            },
            Internal::IoDone { file, result } => {
                self.status.io_busy = false;
                match result {
                    Ok(Some(event)) => {
                        self.out.send(event);
                        self.out.log("Η εργασία ολοκληρώθηκε.", false);
                    }
                    Ok(None) => {}
                    Err(e) => self.out.log(e, true),
                }
                if file {
                    self.out.send(Event::IoFinished);
                }
                self.status.ha_connected = self.ha.connected();
                self.status.ha_url = self.ha.url();
                if self.status.ha_connected {
                    self.ha_gate.confirm(Instant::now());
                }
            }
            Internal::Device(u) => {
                if self
                    .device
                    .as_ref()
                    .is_none_or(|d| d.revision() != u.revision)
                {
                    return;
                }
                self.status.usb_connected = u.connected;
                self.status.usb_synced = u.synced;
                self.status.usb_message = u.message;
                self.status.firmware = u.firmware;
                self.status.pad_mode = u.mode;
                if u.synced {
                    self.mapping_gate.confirm(Instant::now());
                }
                if u.synced
                    && let Some(mode) = u.mode
                    && let Some(p) = self.config.profiles.get(mode as usize)
                    && self.config.active_profile != p.id
                    && let Err(e) = self.activate(p.id.clone(), false)
                {
                    self.status.usb_synced = false;
                    self.status.usb_message = "Διαφορετικό ενεργό mode στο PC και στο pad.".into();
                    self.out.log(e.to_string(), true);
                }
            }
            Internal::Mode {
                id,
                generation,
                cancelled,
                reply,
            } => {
                let result = if self.status.paused
                    || self.epoch.load(Ordering::Acquire) != generation
                    || cancelled.load(Ordering::Acquire)
                {
                    Err(anyhow::anyhow!("Η αλλαγή mode ακυρώθηκε."))
                } else {
                    let target = id.unwrap_or_else(|| {
                        let i = self
                            .config
                            .profiles
                            .iter()
                            .position(|p| p.id == self.config.active_profile)
                            .unwrap_or(0);
                        self.config.profiles
                            [(i + 1) % self.config.profiles.len().min(deck_domain::HARDWARE_MODES)]
                        .id
                        .clone()
                    });
                    self.activate(target, true)
                };
                let _ = reply.send(result);
            }
        }
    }
}

fn wait(
    duration: Duration,
    job: &Job,
    stop: &AtomicBool,
    epoch: &AtomicU64,
    paused: &AtomicBool,
) -> Result<()> {
    let start = Instant::now();
    loop {
        if stop.load(Ordering::Acquire)
            || paused.load(Ordering::Acquire)
            || job.cancelled.load(Ordering::Acquire)
            || epoch.load(Ordering::Acquire) != job.epoch
        {
            bail!("Η ακολουθία ακυρώθηκε.");
        }
        let left = duration.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(Duration::from_millis(30)));
    }
}

fn preview(actions: &[Action]) -> Result<String> {
    use std::fmt::Write;
    let mut time = 0u64;
    let mut msg = String::from("Προσομοίωση χωρίς εκτέλεση:");
    for (i, a) in actions.iter().enumerate() {
        a.validate()?;
        write!(msg, "\n{}. +{time} ms: {}", i + 1, a.kind.title())?;
        if a.kind == ActionKind::Delay {
            time += a.value.parse::<u64>()?;
        }
    }
    write!(msg, "\nΣυνολική αναμονή: {time} ms.")?;
    Ok(msg)
}

fn run_job(
    job: &Job,
    tx: &Sender<Internal>,
    ha: &HomeAssistant,
    stop: &AtomicBool,
    epoch: &AtomicU64,
    paused: &AtomicBool,
) -> Result<String> {
    let check = |duration| wait(duration, job, stop, epoch, paused);
    check(Duration::ZERO)?;
    if job.simulate {
        return preview(&job.actions);
    }
    if let Some(deadline) = job.deadline {
        check(deadline.saturating_duration_since(Instant::now()))?;
        anyhow::ensure!(
            deadline.elapsed() < Duration::from_millis(250),
            "Η δοκιμή έληξε χωρίς εκτέλεση. Δοκίμασε ξανά."
        );
    }
    for a in &job.actions {
        check(Duration::ZERO)?;
        match a.kind {
            ActionKind::Delay => check(Duration::from_millis(a.value.parse()?))?,
            ActionKind::HomeAssistant => ha.call_in_session(job.ha_session, &a.value, &a.args)?,
            ActionKind::Mode | ActionKind::ModeNext => {
                let (reply, ack) = bounded(1);
                let id = (a.kind == ActionKind::Mode).then(|| a.value.clone());
                tx.send(Internal::Mode {
                    id,
                    generation: job.epoch,
                    cancelled: job.cancelled.clone(),
                    reply,
                })
                .map_err(|_| anyhow::anyhow!("Ο ελεγκτής mode σταμάτησε."))?;
                ack.recv().context("Η αλλαγή mode δεν επιβεβαιώθηκε.")??;
            }
            _ => deck_platform::execute(a)?,
        }
    }
    Ok(format!(
        "Ολοκληρώθηκε ακολουθία {} βημάτων.",
        job.actions.len()
    ))
}
fn executor(
    rx: Receiver<Job>,
    tx: Sender<Internal>,
    ha: HomeAssistant,
    stop: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
    paused: Arc<AtomicBool>,
) {
    while let Ok(job) = rx.recv() {
        let result = run_job(&job, &tx, &ha, &stop, &epoch, &paused);
        let error = result.is_err();
        let message = result.unwrap_or_else(|e| format!("Η ακολουθία σταμάτησε: {e}"));
        if tx
            .send(Internal::Done {
                job_id: job.id,
                error,
                message,
            })
            .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn job() -> Job {
        Job {
            id: 1,
            actions: vec![ActionKind::ModeNext.default_action(); 2],
            simulate: false,
            epoch: 1,
            ha_session: None,
            deadline: None,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn cancel_reaches_test_even_with_full_command_queue() {
        let (tx, rx) = bounded(1);
        let runtime = Runtime {
            events: never(),
            tx,
            test_token: Mutex::default(),
            stop: Arc::default(),
            epoch: Arc::default(),
        };
        let test = || Command::Test {
            profile: "test".into(),
            key: 1,
            simulate: false,
        };
        runtime.send(test()).unwrap();
        assert!(runtime.send(Command::CancelTest).is_err());
        let first = rx.recv().unwrap().test_token.unwrap();
        assert!(first.load(Ordering::Acquire));
        runtime.send(test()).unwrap();
        let second = rx.recv().unwrap().test_token.unwrap();
        assert!(!second.load(Ordering::Acquire));
        runtime.send(Command::Pause(true)).unwrap();
        assert!(second.load(Ordering::Acquire));
        assert_ne!(runtime.epoch.load(Ordering::Acquire), 0);
    }

    #[test]
    fn queued_press_cannot_cross_a_session_or_mapping_change() {
        let start = Instant::now();
        let mut gate = InputGate(Some(start));
        let pressed = start + Duration::from_secs(1);
        assert!(gate.accepts(pressed));
        gate.block();
        assert!(!gate.accepts(pressed));
        gate.confirm(start + Duration::from_secs(2));
        assert!(!gate.accepts(pressed));
        let new_press = start + Duration::from_secs(3);
        gate.confirm(start + Duration::from_secs(4));
        assert!(gate.accepts(new_press));
    }

    #[test]
    fn bank_edits_require_confirmation_but_action_edits_do_not() {
        let before = Config::default();
        let mut after = before.clone();
        after.profiles[0].keys[0].actions.clear();
        after.active_profile = after.profiles[1].id.clone();
        assert!(!mapping_changed(&before, &after));
        after.profiles.swap(0, 1);
        assert!(mapping_changed(&before, &after));
        after.profiles.swap(0, 1);
        after.profiles[0].oled_name = "GAMES".into();
        assert!(mapping_changed(&before, &after));
    }

    #[test]
    fn pause_and_test_cancellation_are_independent() {
        let j = job();
        let stop = AtomicBool::new(false);
        let epoch = AtomicU64::new(1);
        let paused = AtomicBool::new(false);
        j.cancelled.store(true, Ordering::Release);
        assert!(wait(Duration::ZERO, &j, &stop, &epoch, &paused).is_err());
        let next = job();
        assert!(wait(Duration::ZERO, &next, &stop, &epoch, &paused).is_ok());
        epoch.fetch_add(1, Ordering::AcqRel);
        assert!(wait(Duration::ZERO, &next, &stop, &epoch, &paused).is_err());
    }

    #[test]
    fn failed_mode_ack_stops_second_action() {
        let (tx, rx) = bounded(2);
        let worker = std::thread::spawn(move || {
            run_job(
                &job(),
                &tx,
                &HomeAssistant::new().unwrap(),
                &AtomicBool::new(false),
                &AtomicU64::new(1),
                &AtomicBool::new(false),
            )
        });
        let Internal::Mode {
            reply, generation, ..
        } = rx.recv_timeout(Duration::from_secs(3)).unwrap()
        else {
            panic!()
        };
        assert_eq!(generation, 1);
        assert!(rx.try_recv().is_err());
        reply.send(Err(anyhow::anyhow!("disk full"))).unwrap();
        assert_eq!(worker.join().unwrap().unwrap_err().to_string(), "disk full");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn late_test_never_sends_a_mode_command() {
        let mut j = job();
        j.deadline = Some(Instant::now() - Duration::from_secs(2));
        let (tx, rx) = bounded(1);
        // A dropped receiver fails the test immediately if a command is attempted.
        drop(rx);
        let error = run_job(
            &j,
            &tx,
            &HomeAssistant::new().unwrap(),
            &AtomicBool::new(false),
            &AtomicU64::new(j.epoch),
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(error.to_string().contains("έληξε χωρίς εκτέλεση"));
    }

    #[test]
    fn pause_while_mode_is_pending_prevents_the_next_step() {
        let (tx, rx) = bounded(1);
        let epoch = Arc::new(AtomicU64::new(1));
        let worker_epoch = epoch.clone();
        let worker = std::thread::spawn(move || {
            run_job(
                &job(),
                &tx,
                &HomeAssistant::new().unwrap(),
                &AtomicBool::new(false),
                &worker_epoch,
                &AtomicBool::new(false),
            )
        });
        let Internal::Mode { reply, .. } = rx.recv_timeout(Duration::from_secs(3)).unwrap() else {
            panic!()
        };
        // A completed first step cannot be undone. Even if resume happens before
        // the executor wakes, the next step from this obsolete job must not run.
        epoch.fetch_add(2, Ordering::AcqRel);
        reply.send(Ok(())).unwrap();
        drop(rx);
        assert!(
            worker
                .join()
                .unwrap()
                .unwrap_err()
                .to_string()
                .contains("ακυρώθηκε")
        );
    }

    #[test]
    fn simulation_lists_timing_without_user_values() {
        let mut text = ActionKind::Text.default_action();
        text.value = "PRIVATE_SENTINEL".into();
        let msg = preview(&[ActionKind::Delay.default_action(), text]).unwrap();
        assert!(msg.contains("2. +250 ms: Κείμενο"));
        assert!(!msg.contains("PRIVATE_SENTINEL"));
    }

    #[test]
    fn saturated_ui_queue_delivers_ack_in_order() {
        let (tx, rx) = bounded(1);
        let (wake, woken) = bounded(2);
        let out = Out {
            tx,
            wake: Arc::new(move || {
                let _ = wake.try_send(());
            }),
        };
        out.send(Event::IoFinished);
        let worker = std::thread::spawn(move || out.send(Event::Saved(Config::default())));
        for _ in 0..2 {
            woken.recv_timeout(Duration::from_secs(3)).unwrap();
        }
        assert!(matches!(rx.recv().unwrap(), Event::IoFinished));
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            Event::Saved(_)
        ));
        worker.join().unwrap();
    }
}
