//! One bounded background I/O operation at a time; native dialogs never block the input controller.
use super::*;
pub fn launch(
    busy: &mut bool,
    tx: Sender<Internal>,
    file: bool,
    task: impl FnOnce() -> Result<Option<Event>> + Send + 'static,
) -> Result<()> {
    anyhow::ensure!(!*busy, "Υπάρχει ήδη επιλογή αρχείου ή σύνδεση σε εξέλιξη.");
    // Controller owns the busy flag. A newer operation cannot overtake the result.
    *busy = true;
    std::thread::spawn(move || {
        let result = task().map_err(|e| e.to_string());
        let _ = tx.send(Internal::IoDone { file, result });
    });
    Ok(())
}

fn read_bank(text: &str) -> Result<Event> {
    let bank: Artwork =
        serde_json::from_str(text).context("ART01: Μη αναγνωρίσιμο αρχείο γραφικών.")?;
    bank.validate()?;
    Ok(Event::ArtworkBankImported(bank))
}
pub fn file_command(c: Command) -> Result<Option<Event>> {
    let mut result = None;
    match c {
        Command::ImportConfig => {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Ρυθμίσεις JSON", &["json"])
                .pick_file()
            {
                result = Some(Event::Imported(
                    Config::import(
                        &read_bounded(&p, deck_domain::MAX_CONFIG_BYTES)
                            .context("CFG01: Αδυναμία ανάγνωσης προφίλ (όριο 2 MiB).")?,
                    )
                    .context("CFG02: Μη έγκυρο αρχείο προφίλ.")?,
                ));
            }
        }
        Command::ExportConfig(c) => {
            let bytes = deck_storage::encode_config(&c)?;
            if let Some(p) = rfd::FileDialog::new()
                .set_file_name("macropad-profiles.json")
                .add_filter("JSON", &["json"])
                .save_file()
            {
                atomic_write(&p, &bytes, false).context("CFG03: Δεν αποθηκεύτηκε η εξαγωγή.")?;
            }
        }
        Command::ImportImage(key) => {
            anyhow::ensure!((1..=9).contains(&key), "Μη έγκυρο πλήκτρο.");
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Εικόνα / μικρό GIF", &["png", "jpg", "jpeg", "gif"])
                .pick_file()
            {
                result = Some(Event::ArtworkImported {
                    key,
                    clip: images::load_clip(&p)
                        .context("IMG01: Ελέγξτε μορφή και μέγεθος εικόνας ή GIF (έως 24 καρέ).")?,
                });
            }
        }
        Command::ExportArtwork(a) => {
            a.validate()?;
            if let Some(p) = rfd::FileDialog::new()
                .set_file_name("macropad-artwork.json")
                .add_filter("JSON", &["json"])
                .save_file()
            {
                atomic_write(&p, &serde_json::to_vec(&a)?, false)
                    .context("ART03: Δεν αποθηκεύτηκε η εξαγωγή.")?;
            }
        }
        Command::ImportArtwork => {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Γραφικά OLED · Studio 3 / 4", &["json"])
                .pick_file()
            {
                result = Some(read_bank(
                    &read_bounded(&p, 2 * 1024 * 1024)
                        .context("ART02: Αδυναμία ανάγνωσης γραφικών (όριο 2 MiB).")?,
                )?);
            }
        }
        Command::PickApplication { profile, key, step } => {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Windows application", &["exe", "lnk"])
                .pick_file()
            {
                result = Some(Event::ApplicationPicked {
                    profile,
                    key,
                    step,
                    path: p.to_string_lossy().into(),
                });
            }
        }
        _ => bail!("Μη έγκυρη εντολή αρχείων."),
    };
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_validated_bank_or_redacted_error() {
        let mut a = Artwork::default();
        for (i, key) in a.keys.iter_mut().enumerate() {
            key.frames[0].bitmap[250] = i as u8;
        }
        let event = read_bank(&serde_json::to_string(&a).unwrap()).unwrap();
        assert!(matches!(event,Event::ArtworkBankImported(b) if b == a));
        a.keys[8].frames.clear();
        assert!(read_bank(&serde_json::to_string(&a).unwrap()).is_err());
        let err = read_bank(r#"{"SECRET-SENTINEL":1}"#).err().unwrap();
        assert!(!err.to_string().contains("SECRET-SENTINEL"));
    }
}
