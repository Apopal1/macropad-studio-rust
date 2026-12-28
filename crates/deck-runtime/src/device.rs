//! Single owner of the HID handle. OLED transfers cannot stall physical key dispatch.
use super::*;
use deck_domain::{HARDWARE_MODES, oled_label, protocol::DeviceStatus};
use std::sync::Mutex;

fn matches_readback(c: &Config, s: &DeviceStatus, explicit: bool) -> bool {
    let count = c.profiles.len().min(HARDWARE_MODES);
    let bank = s.mode as usize;
    s.supports_modes
        && !s.busy
        && bank < count
        && s.mode_mask == ((1u16 << count) - 1) as u8
        && (!explicit || c.profiles[bank].id == c.active_profile)
        && s.mode_name == oled_label(&c.profiles[bank], bank)
}

#[derive(Clone)]
pub struct Update {
    pub connected: bool,
    pub synced: bool,
    pub message: String,
    pub firmware: String,
    pub mode: Option<u8>,
    pub revision: u64,
}
enum Work {
    Refresh,
    Upload(u8, Clip),
}
#[derive(Clone)]
struct Desired {
    config: Arc<Config>,
    revision: u64,
    select: bool,
}
pub struct DeviceWorker {
    desired: Arc<Mutex<Desired>>,
    tx: Sender<Work>,
}
impl DeviceWorker {
    pub fn start(config: Config, events: Sender<Internal>, stop: Arc<AtomicBool>) -> Self {
        let desired = Arc::new(Mutex::new(Desired {
            config: Arc::new(config),
            revision: 1,
            select: true,
        }));
        let (tx, rx) = bounded(4);
        let state = desired.clone();
        std::thread::spawn(move || {
            let mut device: Option<UsbDeck> = None;
            let mut applied = 0;
            let mut attempted = 0;
            let mut next_poll = Instant::now();
            while !stop.load(Ordering::Relaxed) {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Work::Refresh) => {
                        device = None;
                        applied = 0;
                        attempted = 0;
                        next_poll = Instant::now();
                    }
                    Ok(Work::Upload(key, clip)) => {
                        let r = device
                            .as_mut()
                            .context("Σύνδεσε πρώτα το USB-NATIVE.")
                            .and_then(|d| d.upload(key, &clip));
                        let _ = events.send(Internal::UploadDone(
                            key,
                            r.map(|()| clip)
                                .map_err(|e| format!("Αποτυχία μεταφοράς OLED: {e}")),
                        ));
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    _ => {}
                }
                if Instant::now() < next_poll {
                    continue;
                }
                next_poll = Instant::now() + Duration::from_secs(2);
                // Repeated idle polling shares a snapshot instead of copying all macros.
                let Desired {
                    config: c,
                    revision,
                    select,
                } = state.lock().unwrap().clone();
                let r = (|| -> Result<Update> {
                    if device.is_none() {
                        device = Some(UsbDeck::open()?);
                        applied = 0;
                        attempted = 0;
                    }
                    let d = device.as_mut().unwrap();
                    let mut s = d.status()?;
                    if attempted != revision && !s.busy {
                        d.configure(&c, select)?;
                        attempted = revision;
                        s = d.status()?;
                    }
                    // Never treat a previous bank as a fresh external selection until the
                    // explicit selection is verified. Don't blindly resend on mismatch.
                    let synced = attempted == revision
                        && matches_readback(&c, &s, applied != revision && select);
                    if synced {
                        applied = revision;
                    }
                    Ok(Update {
                        connected: true,
                        synced,
                        message: if synced {
                            "USB-NATIVE · modes συγχρονισμένα"
                        } else if s.busy {
                            "USB-NATIVE · αναμονή συγχρονισμού"
                        } else {
                            "USB-NATIVE · ασυμφωνία mode, μάσκας ή ονόματος. Κάνε επανέλεγχο."
                        }
                        .into(),
                        firmware: s.firmware,
                        mode: Some(s.mode),
                        revision,
                    })
                })();
                let u = match r {
                    Ok(u) => u,
                    Err(e) => {
                        device = None;
                        applied = 0;
                        attempted = 0;
                        Update {
                            connected: false,
                            synced: false,
                            message: e.to_string(),
                            firmware: String::new(),
                            mode: None,
                            revision,
                        }
                    }
                };
                let _ = events.send(Internal::Device(u));
            }
        });
        Self { desired, tx }
    }
    pub fn update(&self, config: &Config, select: bool) {
        let config = Arc::new(config.clone());
        let mut s = self.desired.lock().unwrap();
        let revision = s.revision + 1;
        *s = Desired {
            config,
            revision,
            select,
        };
    }
    pub fn revision(&self) -> u64 {
        self.desired.lock().unwrap().revision
    }
    pub fn refresh(&self) -> Result<()> {
        self.tx
            .try_send(Work::Refresh)
            .map_err(|_| anyhow::anyhow!("Η ουρά USB είναι γεμάτη."))
    }
    pub fn upload(&self, key: u8, clip: Clip) -> Result<()> {
        self.tx
            .try_send(Work::Upload(key, clip))
            .map_err(|_| anyhow::anyhow!("Η ουρά USB είναι γεμάτη."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readback_requires_mask_label_and_ack_before_following_external_mode() {
        let c = Config::default();
        let mut s = DeviceStatus {
            firmware: "3.0".into(),
            supports_modes: true,
            mode: 0,
            mode_mask: 7,
            mode_name: "Windows".into(),
            busy: false,
            command: 0,
            seq: 0,
            error: 0,
            saved_crc: 0,
            saved_slot: 0,
            slot_mask: 0,
        };
        assert!(matches_readback(&c, &s, true));
        s.busy = true;
        assert!(!matches_readback(&c, &s, true));
        s.busy = false;
        s.mode_mask = 1;
        assert!(!matches_readback(&c, &s, true));
        s.mode_mask = 7;
        s.mode = 1;
        assert!(!matches_readback(&c, &s, false));
        s.mode_name = "Media".into();
        assert!(!matches_readback(&c, &s, true));
        assert!(matches_readback(&c, &s, false));
        s.mode = 255;
        assert!(!matches_readback(&c, &s, false));
    }
}
