# Control Deck Studio V4 · 2026-12-29

Rust 1.101.0, Linux host, locked dependencies. **50 passed, 0 failed**: desktop 12, domain 16 + 1 legacy fixture, platform 4, runtime 12, storage 5.

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu --locked -- -D warnings
DECK_CAPTURE_UI=1 cargo test -p deck-desktop --locked native_ui_renders_all_pages_and_key_selection
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --target x86_64-pc-windows-gnu --release --locked -p deck-desktop
```

All passed. The cross-build requires a MinGW-w64 linker. Verified GUI PE, Windows system imports and executable hash in [validation.json](validation.json). This build used the two release overrides above. On native Windows the standard MSVC build in the README is sufficient; hashes will differ.

The eight PNGs under verification/ come from Rust widgets rasterized in a headless demo, not a Windows desktop capture. Normal tests check the widget tree, key selection and drag/drop without rewriting PNGs. HA tests used local servers. No execution on Windows, ESP32, Bluetooth, physical OLED, active Discord or a live HA instance. See [remaining tests](WINDOWS_ACCEPTANCE.md).
