<p align="center">
  <img src="assets/io.github.egehansimarikk.KoonDisk.svg" width="100" alt="Kōon Disk">
</p>
<h1 align="center">Kōon Disk</h1>
<p align="center">
  <a href="https://github.com/egehansimarikk/koon-disk/actions/workflows/ci.yml"><img src="https://github.com/egehansimarikk/koon-disk/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/version-0.1.2-23786c" alt="Version 0.1.2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue" alt="GPL-3.0-or-later"></a>
</p>

**Türkçe** — Linux’ta disk sağlığını inceleyin, NVMe aşınmasını takip edin ve bölümleri Türkçe bir arayüzden yönetin.

**English** — Inspect SMART health, track NVMe wear and manage partitions in a Turkish-language Linux desktop app built with Rust and Slint. Supports Wayland and X11 with software rendering.

## Screenshots

[Drive health and partition map screenshots](docs/screenshots/) are planned.

## Installation

For manual installation, download the matching x86_64 asset for version 0.1.2 from [GitHub Releases](https://github.com/egehansimarikk/koon-disk/releases). Run the command in your download directory.

| System | Installation |
| --- | --- |
| Debian, Ubuntu, PikaOS, Mint | `sudo apt install ./koon-disk-0.1.2-amd64.deb` |
| Fedora | `sudo dnf install ./koon-disk-0.1.2-x86_64.rpm` |
| Kōon OS | Kōon OS is atomic (`bootc`). Do not install the `.rpm` with `dnf`. Use the `.tar.gz` installer in **Kōon Store** or **Kōon Hub**, or run it portably with `tar -xzf koon-disk-0.1.2-x86_64.tar.gz && ./koon-disk-0.1.2/koon-disk`. |
| Arch, CachyOS | Download the release’s `PKGBUILD` to an empty directory, review it and run `makepkg -si` as a normal user with `base-devel` installed. |
| Portable | `tar -xzf koon-disk-0.1.2-x86_64.tar.gz && ./koon-disk-0.1.2/koon-disk` |

On other `rpm-ostree` or `bootc` systems, use the OS image or store when available.

On startup the GUI checks GitHub’s latest release once in the background.
It sends the application version in the User-Agent and no disk data. The notice
offers a link or package instructions. It never installs updates automatically.
For locally built Arch packages, rebuild with the new release’s PKGBUILD.

## Runtime dependencies

Packages declare their dependencies. For portable or source builds, use the matching command below and a desktop session with a Polkit authentication agent. The banner lists missing disk tools. If the banner shows a command, run it in a terminal, then choose **Yeniden denetle**. On Kōon OS, check the OS image for missing tools.

```sh
# Arch / CachyOS
sudo pacman -S --needed util-linux polkit fontconfig libxkbcommon smartmontools parted udisks2 dosfstools e2fsprogs btrfs-progs ntfs-3g exfatprogs
# Debian / Ubuntu / PikaOS / Mint
sudo apt install util-linux pkexec libfontconfig1 libxkbcommon0 smartmontools parted udisks2 dosfstools e2fsprogs btrfs-progs ntfs-3g exfatprogs
# Fedora
sudo dnf install util-linux polkit fontconfig libxkbcommon smartmontools parted udisks2 dosfstools e2fsprogs btrfs-progs ntfs-3g ntfsprogs exfatprogs
```

## Build from source

Install stable Rust with Cargo, a C/C++ toolchain, CMake, pkg-config and the development files for Fontconfig and libxkbcommon. Use smartmontools with JSON support.

```sh
cargo run --locked
```

Run as your normal user. Shortly after startup, Polkit asks to launch
`koon-disk --helper` once. The GUI stays unprivileged. Cancel to browse disks
and use **Yetki al** later to enable SMART and partition writes. Mount,
unmount and eject use your desktop UDisks session and its own permissions.

**SMART oku** uses the same helper for every USB fallback (sat, auto, sat,12,
usbjmicron). The helper accepts structured JSON lines over private pipes and
exits on EOF. A dropped connection disables privileged actions until you
authorize again. Check the refreshed layout before retrying any interrupted write.

**Yeniden tara** rediscovers drives after connecting or removing hardware.
Readings are snapshots and are cleared on selection or rescan. Both capacity
displays use decimal units and Turkish decimal commas. The selected disk
uses SMART `user_capacity.bytes` when available and `lsblk -b` otherwise.

## Desktop integration

From the project root, install the binary, launcher and scalable icon for your user.
Make sure `~/.local/bin` is on your desktop session's `PATH`.

```sh
cargo build --release --locked
install -Dm755 target/release/koon-disk ~/.local/bin/koon-disk
install -Dm644 assets/io.github.egehansimarikk.KoonDisk.desktop -t ~/.local/share/applications/
install -Dm644 assets/io.github.egehansimarikk.KoonDisk.svg -t ~/.local/share/icons/hicolor/scalable/apps/
```

Keep both asset filenames unchanged so Wayland can match the window to its launcher and icon.

## Bölümler

Select a disk and open **Bölümler** to see partition paths, decimal sizes,
filesystem types, labels and mount points. Select a colored segment to locate
its card. Mounted filesystems show used and total space when available.
Muted segments show estimated MiB-aligned free regions. Install UDisks2 (`udisksctl`) for
**Bağla**, **Ayır** and USB **Güvenli çıkar**. Unmount all volumes before
powering off a USB disk or changing its partition table.

Partition edits need GNU Parted and the formatter for the selected filesystem.

| Filesystem | Command | Package |
| --- | --- | --- |
| ext4 | `mkfs.ext4` | e2fsprogs |
| exFAT | `mkfs.exfat` | exfatprogs |
| FAT32 | `mkfs.vfat` | dosfstools |
| NTFS | `mkfs.ntfs` | ntfs-3g |
| Btrfs | `mkfs.btrfs` | btrfs-progs |

- **Bölüm Oluştur** defaults to the largest free region on an existing
  GPT or primary-only MBR table. Only regions with at least 4 MiB after
  alignment are offered. Click a muted segment or use the dialog’s range
  picker to choose another region. The size defaults to MB below 1 GB.
  Use the slider, decimal MB/GB input or presets. **Tümü** fills
  that region. Sizes round down to whole MiB. Parted verifies the selected
  range before any write.
  The app never initializes a partition table. Checking free space, creating
  and formatting share the authenticated helper session.
  If formatting fails, check the refreshed list before retrying.
- **Biçimlendir** formats an unmounted partition. **Sil** removes its partition
  entry. Back up data first. Check the path and size, then type the requested
  device name to confirm any write. Keep the device connected throughout
  authorization and execution. Each operation refreshes the disk list.
- **Sistem diski — korumalı** blocks writes across the entire disk for
  `/`, `/boot`, `/boot/efi`, `/home` and active swap, including nested devices.
  Discovery uses `lsblk` with `MOUNTPOINTS`, Linux procfs and sysfs.
  Writes require a disk sequence number. The app rechecks the snapshot
  before invoking each write tool. This cannot prevent concurrent changes
  between verification and the tool accessing the device.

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

`src/disks.rs` handles discovery and protection checks. `src/partitions.rs`
runs UDisks, Parted and formatters. `ui/partitions.slint` defines the list
and dialogs. `src/smart.rs` handles smartctl invocation, JSON and health rules.
`src/main.rs` runs commands off the UI thread and maps results to the Slint
models defined in `ui/main.slint`. Tests use simulated command output and
need no disk privileges.

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```

## License

Kōon Disk is free software under the [GNU GPL version 3 or later](LICENSE).
