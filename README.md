# Kōon Disk 0.1.1

A Turkish-language Linux SMART viewer built with Rust and Slint. It uses
winit on Wayland or X11 and the software renderer. The glass effect comes
from layered translucent panels and gradients inside the window.

## Run

Install Rust with Cargo, util-linux (`lsblk`), smartmontools with JSON support
(`smartctl`), and polkit (`pkexec`). Run in a desktop session with a polkit
authentication agent.

```sh
cargo run --locked
```

Run as your normal user. Select a disk and press **SMART oku** to read it.
Only smartctl runs through pkexec. USB bridges may require separate prompts
for sat, auto, sat,12 and usbjmicron in that order. Cancelling stops the read.
**Yeniden tara** rediscovers drives after connecting or removing hardware.
Readings are snapshots and are cleared on selection or rescan. Both capacity
displays use decimal units and Turkish decimal commas. The selected disk
uses SMART `user_capacity.bytes` when available and `lsblk -b` otherwise.

## Interpretation

- **Kritik** indicates a failed SMART check, a current prefailure threshold
  violation or a nonzero offline uncorrectable count (198).
- **Dikkat** covers reallocated (5) or pending sectors (197), CRC errors
  (199), historical error flags and partial SMART command failures.
- **Sağlıklı** requires an explicit SMART pass without these warnings.
  Missing health information alone is **Bilinmiyor**.
- ATA attributes vary by vendor. The table uses only `raw.string` for the
  raw column. **Öz sınamalar** shows the reported status and available
  short and extended estimates. It cannot start a test.
- **Dayanıklılık** shows NVMe life used (which may exceed 100%), writes
  (TBW), reads, spare capacity and its threshold when available. Each
  reported data unit represents 512,000 bytes.
- Temperature turns amber at 50 °C and coral at 65 °C. These colors
  do not affect the SMART health assessment.

## Development

`src/smart.rs` handles discovery, smartctl invocation, JSON and health rules.
`src/main.rs` runs commands off the UI thread and maps results to the Slint
models defined in `ui/main.slint`. Tests use simulated command output and
need no disk privileges.

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```
