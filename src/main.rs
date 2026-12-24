mod deps;
mod disks;
mod helper;
mod partitions;
mod smart;
mod updater;
use disks::Drive;

use slint::{ComponentHandle, Model, SharedString, VecModel};
use smart::{Health, Report};
use std::rc::Rc;

slint::include_modules!();

fn number(value: Option<impl std::fmt::Display>, unit: &str) -> SharedString {
    value.map_or_else(|| "—".into(), |n| format!("{n}{unit}").into())
}

fn capacity(bytes: u128) -> SharedString {
    let gb = bytes as f64 / 1e9;
    if gb >= 1000. {
        format!("{:.2} TB", gb / 1000.)
    } else if gb >= 1. {
        format!("{gb:.1} GB")
    } else {
        format!("{:.1} MB", gb * 1000.)
    }
    .replace('.', ",")
    .into()
}

fn data_volume(units: u64) -> SharedString {
    capacity(u128::from(units) * 512_000)
}

fn endurance(log: &smart::NvmeHealth) -> Vec<Stat> {
    let percent = |n: u8| SharedString::from(format!("%{n}"));
    [
        ("Kullanılan ömür", log.percentage_used.map(percent)),
        ("Yazılan (TBW)", log.data_units_written.map(data_volume)),
        ("Okunan", log.data_units_read.map(data_volume)),
        ("Yedek alan", log.available_spare.map(percent)),
        (
            "Yedek alan eşiği",
            log.available_spare_threshold.map(percent),
        ),
    ]
    .into_iter()
    .filter_map(|(caption, value)| {
        Some(Stat {
            caption: caption.into(),
            value: value?,
        })
    })
    .collect()
}

fn present(ui: &MainWindow, drive: &Drive, report: Option<&Report>, status: &str, note: &str) {
    let mut d = Details {
        title: drive.title().into(),
        subtitle: format!("{}   ·   {}", drive.path(), drive.bus()).into(),
        status: status.into(),
        note: note.into(),
        level: 0,
        temp: "—".into(),
        hours: "—".into(),
        cycles: "—".into(),
        capacity: capacity(drive.size.into()),
        nvme: drive.tran.as_deref() == Some("nvme") || drive.name.starts_with("nvme"),
        ..Default::default()
    };
    let mut entries = Vec::new();
    if let Some(r) = report {
        let (health, summary) = r.health();
        (d.level, d.status) = match health {
            Health::Healthy => (1, "Sağlıklı".into()),
            Health::Warning => (2, "Dikkat".into()),
            Health::Critical => (3, "Kritik".into()),
            Health::Unknown => (0, "Bilinmiyor".into()),
        };
        d.note = summary.into();
        if let Some(model) = &r.model_name {
            d.title = model.as_str().into();
        }
        d.subtitle = format!(
            "{}   ·   {}   ·   {}   ·   Seri no. {}",
            drive.path(),
            drive.bus(),
            r.kind(),
            r.serial_number.as_deref().unwrap_or("—")
        )
        .into();
        let temperature = r.temperature.as_ref().and_then(|t| t.current);
        d.temp = number(temperature, " °C");
        d.celsius = temperature.unwrap_or_default();
        d.hours = number(r.power_on_time.as_ref().and_then(|t| t.hours), " sa");
        d.cycles = number(r.power_cycle_count, "");
        if let Some(c) = &r.user_capacity {
            d.capacity = capacity(c.bytes.into());
        }
        d.loaded = true;
        d.nvme |= r.nvme.is_some();
        if let Some(log) = &r.nvme {
            d.stats = Rc::new(VecModel::from(endurance(log))).into();
        }
        if let Some(m) = r.minutes() {
            d.short_time = m
                .short
                .map(|n| format!("Kısa · {n} dk").into())
                .unwrap_or_default();
            d.long_time = m
                .extended
                .map(|n| format!("Genişletilmiş · {n} dk").into())
                .unwrap_or_default();
        }
        d.test_status = r
            .self_test()
            .and_then(|t| t.status.as_ref())
            .and_then(smart::TestStatus::description)
            .unwrap_or("Durum bildirilmedi")
            .into();
        entries = r
            .rows()
            .iter()
            .map(|a| Entry {
                code: a.id.to_string().into(),
                label: a.name.as_str().into(),
                info: a.description().into(),
                current: number(a.value, ""),
                worst: number(a.worst, ""),
                threshold: number(a.thresh, ""),
                raw: a.display_raw().into(),
            })
            .collect();
    }
    ui.set_details(d);
    ui.set_rows(Rc::new(VecModel::from(entries)).into());
}

fn tint(fs: &str) -> slint::Color {
    let rgb = match fs {
        "ext4" => 0x83e6d1,
        "btrfs" => 0xb4a0ff,
        "exfat" => 0xffba89,
        "fat32" | "vfat" => 0xb2dc86,
        "ntfs" => 0x82c4ff,
        "swap" => 0xf398b2,
        _ => 0xb0baca,
    };
    slint::Color::from_argb_encoded(0xff000000 | rgb)
}

fn preview(layout: &partitions::Layout, index: i32, input: &str, gb: bool, ratio: f32) -> Preview {
    let Some(region) = layout.region(index) else {
        return Preview::default();
    };
    let Some(selection) = region.sized(input, gb, ratio) else {
        return Preview {
            feedback: format!("Geçerli aralık: 1 MiB – {}", region.label()).into(),
            ..Default::default()
        };
    };
    Preview {
        mb: selection.decimal(false).into(),
        gb: selection.decimal(true).into(),
        default_gb: region.use_gb(),
        ratio: selection.len as f32 / region.len as f32,
        feedback: format!(
            "Kalan ayrılmamış alan: {}",
            capacity((layout.free - selection.len).into())
        )
        .into(),
    }
}

fn show_partitions(ui: &MainWindow, d: &Drive) {
    let rows: Vec<_> = d
        .partitions()
        .map(|p| {
            let mounts = p.mounts().collect::<Vec<_>>().join(" · ");
            let usage = p
                .fsused
                .zip(p.fssize)
                .filter(|&(used, total)| p.mounted() && total > 0 && used <= total);
            Partition {
                tint: tint(p.badge()),
                usage: usage
                    .map(|(used, total)| {
                        format!("{} / {}", capacity(used.into()), capacity(total.into())).into()
                    })
                    .unwrap_or_default(),
                fraction: usage.map_or(0., |(used, total)| used as f32 / total as f32),
                name: p.name.as_str().into(),
                size: capacity(p.size.into()),
                fs: p.badge().into(),
                label: p.label.as_deref().unwrap_or("Etiketsiz").into(),
                mounts: if mounts.is_empty() {
                    "Bağlı değil".into()
                } else {
                    mounts.into()
                },
                mounted: p.mounted(),
                can_mount: d.can_mount(p),
                can_format: d.can_format(p),
                can_delete: d.can_delete(p),
            }
        })
        .collect();
    let layout = partitions::Layout::new(d);
    ui.set_free_label(layout.as_ref().map_or_else(
        || "Disk düzeni belirlenemedi".into(),
        |l| {
            if l.free == 0 {
                "Kullanılabilir ayrılmamış alan yok".into()
            } else {
                format!("Ayrılmamış alan: {}", capacity(l.free.into())).into()
            }
        },
    ));
    let layout = layout.unwrap_or_default();
    let largest = layout.largest_gap().map_or(-1, |i| i as i32);
    let mut choices = Vec::<SharedString>::new();
    let segments = layout
        .segments
        .iter()
        .map(|s| {
            let (offset, fraction) = s.proportions(d.size);
            let part = s.part.map(|i| &rows[i]);
            let gap_index = choices.len() as i32;
            if part.is_none() {
                choices.push(s.range.choice().into());
            }
            Segment {
                gap_index,
                offset,
                fraction,
                row: s.part.map_or(-1, |i| i as i32),
                tint: part.map_or(slint::Color::from_rgb_u8(62, 76, 96), |p| p.tint),
                title: part.map_or_else(
                    || capacity(s.range.len.into()),
                    |p| format!("{} · {}", p.name, p.fs).into(),
                ),
            }
        })
        .collect::<Vec<_>>();
    // Keep repeater instances alive so Slint can interpolate changed geometry.
    let old = ui.get_segments();
    if ui.get_disk_name() == d.name.as_str()
        && let Some(model) = old.as_any().downcast_ref::<VecModel<Segment>>()
    {
        while model.row_count() > segments.len() {
            model.remove(model.row_count() - 1);
        }
        for (i, segment) in segments.into_iter().enumerate() {
            if i < model.row_count() {
                model.set_row_data(i, segment);
            } else {
                model.push(segment);
            }
        }
    } else {
        ui.set_segments(Rc::new(VecModel::from(segments)).into());
    }
    ui.set_gap_choices(Rc::new(VecModel::from(choices)).into());
    ui.set_largest(largest);
    ui.on_preview(move |index, text, gb, ratio| preview(&layout, index, &text, gb, ratio));
    ui.set_parts(Rc::new(VecModel::from(rows)).into());
    ui.set_disk_name(d.name.as_str().into());
    ui.set_usb(d.tran.as_deref() == Some("usb"));
    ui.set_can_eject(d.can_eject());
    ui.set_can_create(d.can_create() && largest >= 0);
    ui.set_disk_info(if d.system() {
        "Sistem diski — korumalı".into()
    } else if !d.writable() {
        "Disk yazmaya karşı korumalı".into()
    } else if !d.idle() {
        "Tabloyu değiştirmek için tüm bölümleri ayırın.".into()
    } else if !d.simple_table() {
        "GPT veya basit MBR tablosu gerekli.".into()
    } else if !d.can_create() {
        "MBR bölüm sınırına ulaşıldı.".into()
    } else if d.pttype.as_deref() == Some("gpt") {
        "GPT".into()
    } else {
        "MBR".into()
    });
}

fn bind_drives(ui: &MainWindow, list: Vec<Drive>) {
    let drives = Rc::new(list);
    ui.on_select_drive({
        let weak = ui.as_weak();
        let drives = drives.clone();
        move |index| {
            let ui = weak.unwrap();
            if ui.get_busy() {
                return;
            }
            if let Some(drive) = drives.get(index as usize) {
                ui.set_selected(index);
                ui.set_feedback("".into());
                show_partitions(&ui, drive);
                present(&ui, drive, None, "Okumaya hazır", "");
            }
        }
    });
    ui.on_operate({
        let weak = ui.as_weak();
        let drives = drives.clone();
        move |action, target, confirmation, filesystem, label, size, region| {
            let ui = weak.unwrap();
            if ui.get_busy() {
                return;
            }
            let Some(disk) = drives.get(ui.get_selected() as usize).cloned() else {
                return;
            };
            let req = partitions::Request {
                action: action.to_string(),
                target: target.to_string(),
                confirmation: confirmation.to_string(),
                filesystem: filesystem.to_string(),
                label: label.to_string(),
                allocation: partitions::Layout::new(&disk)
                    .and_then(|layout| layout.region(region))
                    .and_then(|gap| gap.sized(&size, false, -1.)),
            };
            let success = match req.action.as_str() {
                "mount" => "Bağlama durumu güncellendi",
                "eject" => "Disk güvenle çıkarıldı",
                _ if !ui.get_authorized() => return,
                "create" => "Bölüm oluşturuldu",
                "format" => "Bölüm biçimlendirildi",
                "delete" => "Bölüm silindi",
                _ => return,
            };
            ui.set_busy(true);
            ui.set_feedback("".into());
            ui.set_stage("Aygıt doğrulanıyor…".into());
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let stage = |text: String| {
                    let _ = weak.upgrade_in_event_loop(move |ui| ui.set_stage(text.into()));
                };
                let local = matches!(req.action.as_str(), "mount" | "eject");
                let result = if local {
                    stage("Bağlantı güncelleniyor…".into());
                    partitions::udisks(&disk, &req)
                } else {
                    helper::write(disk.clone(), req, stage)
                };
                let lost = !local && !helper::connected();
                stage("Diskler yenileniyor…".into());
                partitions::settle();
                let list = disks::discover();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    if lost {
                        ui.set_authorized(false);
                    }
                    ui.set_stage("".into());
                    if result.is_ok() {
                        ui.invoke_notify(success.into());
                    }
                    update(&ui, list, &disk.name, &result.err().unwrap_or_default());
                });
            });
        }
    });
    ui.on_read_smart({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            if ui.get_busy() || !ui.get_authorized() {
                return;
            }
            let Some(drive) = drives.get(ui.get_selected() as usize).cloned() else {
                return;
            };
            ui.set_busy(true);
            present(&ui, &drive, None, "Okunuyor…", "SMART yanıtı bekleniyor.");
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let result = helper::read(drive.clone());
                let authorized = helper::connected();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_authorized(authorized);
                    ui.set_busy(false);
                    match result {
                        Ok(report) => present(&ui, &drive, Some(&report), "", ""),
                        Err(error) => present(&ui, &drive, None, "Okunamadı", &error),
                    }
                });
            });
        }
    });
}

fn update(ui: &MainWindow, result: Result<Vec<Drive>, String>, preferred: &str, feedback: &str) {
    ui.set_selected(-1);
    ui.set_discovery_error(format!("{feedback} Disk bulunamadı.").trim().into());
    let list = result.unwrap_or_else(|error| {
        ui.set_discovery_error(format!("{feedback} {error}").trim().into());
        Vec::new()
    });
    let items: Vec<_> = list
        .iter()
        .map(|d| Device {
            title: d.title().into(),
            path: d.path().into(),
            size: capacity(d.size.into()),
            bus: d.bus().into(),
        })
        .collect();
    ui.set_drives(Rc::new(VecModel::from(items)).into());

    ui.set_busy(false);
    let index = list.iter().position(|d| d.name == preferred).unwrap_or(0);
    bind_drives(ui, list);
    ui.invoke_select_drive(index as i32);
    ui.set_feedback(feedback.into());
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let uid = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|ids| ids.split_whitespace().nth(1))
        .ok_or("UID okunamadı.")?;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--helper")) {
        if uid != "0" {
            return Err("Yardımcı için yönetici yetkisi gerekli.".into());
        }
        return Ok(helper::run()?);
    }
    if uid == "0" {
        return Err("Kōon Disk'i normal kullanıcı olarak başlatın.".into());
    }
    let ui = MainWindow::new()?;
    slint::set_xdg_app_id("io.github.egehansimarikk.KoonDisk")?;
    deps::refresh(&ui);
    let weak = ui.as_weak();
    ui.on_recheck(move || deps::refresh(&weak.unwrap()));
    updater::start(ui.as_weak());
    ui.on_scan({
        let weak = ui.as_weak();

        move || {
            let ui = weak.unwrap();
            if ui.get_busy() {
                return;
            }
            ui.set_busy(true);
            ui.set_discovery_error("Diskler aranıyor…".into());
            let preferred = ui.get_disk_name().to_string();
            let weak = ui.as_weak();

            std::thread::spawn(move || {
                let result = disks::discover();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    update(&ui, result, &preferred, "");
                });
            });
        }
    });
    ui.on_unlock({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            if ui.get_authorizing() || ui.get_authorized() {
                return;
            }
            ui.set_authorizing(true);
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let result = helper::unlock();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_authorizing(false);
                    ui.set_authorized(result.is_ok());
                    ui.set_auth_error(result.err().unwrap_or_default().into());
                });
            });
        }
    });
    ui.window().on_close_requested({
        let weak = ui.as_weak();
        move || {
            if !weak.unwrap().get_stage().is_empty() {
                slint::CloseRequestResponse::KeepWindowShown
            } else {
                slint::CloseRequestResponse::HideWindow
            }
        }
    });
    ui.invoke_scan();
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(450), move || {
        if let Some(ui) = weak.upgrade()
            && ui.get_auth_error().is_empty()
        {
            ui.invoke_unlock();
        }
    });
    let result = ui.run();
    helper::close();
    Ok(result?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_slider_matches_decimal_header_and_both_units() {
        for (mib, gb, label) in [
            (4, false, "4,194304 MB"),
            (953, false, "999,292928 MB"),
            (954, true, "1,000341504 GB"),
            (1024, true, "1,073741824 GB"),
        ] {
            let disk = Drive {
                size: (mib + 1) << 20,
                ..Default::default()
            };
            let layout = partitions::Layout::new(&disk).unwrap();
            let gap = layout.region(0).unwrap();
            let plan = preview(&layout, 0, "", gb, 1.);
            assert_eq!(plan.default_gb, gb);
            let header = if gb {
                format!("{} GB", plan.gb)
            } else {
                format!("{} MB", plan.mb)
            };
            assert_eq!(header, label);
            assert_eq!(gap.label(), header);
            assert_eq!(plan.ratio, 1.);
            assert_eq!(gap.sized(&plan.mb, false, -1.), Some(gap));
            assert_eq!(gap.sized(&plan.gb, true, -1.), Some(gap));
            assert_eq!(gap.sized("1.048576", false, -1.).unwrap().len, 1 << 20);
            assert_eq!(gap.sized("0,001048576", true, -1.).unwrap().len, 1 << 20);
            if mib == 4 {
                assert_eq!(gap.sized("4,194305", false, -1.), None);
                assert_eq!(gap.sized("0,004194305", true, -1.), None);
            }
        }
    }

    #[test]
    fn sizing_round_trips_and_reports_other_gaps() {
        let disk = Drive {
            size: 1024 << 20,
            children: vec![Drive {
                kind: "part".into(),
                start: Some(101 * 2048),
                size: 200 << 20,
                ..Default::default()
            }],
            ..Default::default()
        };
        let layout = partitions::Layout::new(&disk).unwrap();
        let gap = layout.region(1).unwrap();
        for ratio in [0., 0.25, 0.5, 1.] {
            let plan = preview(&layout, 1, "", true, ratio);
            let expected = gap.sized("", true, ratio);
            assert_eq!(gap.sized(&plan.mb, false, -1.), expected);
            assert_eq!(gap.sized(&plan.gb, true, -1.), expected);
        }
        assert_eq!(
            preview(&layout, 1, "", true, 1.).feedback,
            "Kalan ayrılmamış alan: 104,9 MB"
        );
        assert!(preview(&layout, 1, "999", true, -1.).mb.is_empty());
    }

    #[test]
    fn decimal_capacity_uses_turkish_separator() {
        assert_eq!(capacity(250_059_350_016), "250,1 GB");
        assert_eq!(capacity(1_000_000_000_000), "1,00 TB");
        assert_eq!(capacity(512_000_000), "512,0 MB");
    }

    #[test]
    fn partial_log_shows_only_reported_stats() {
        let log = serde_json::from_str(
            r#"{"percentage_used":0,"data_units_written":2000000,"data_units_read":500000}"#,
        )
        .unwrap();
        let stats = endurance(&log);
        assert_eq!(stats.len(), 3);
        assert_eq!(stats[0].value, "%0");
        assert_eq!(stats[1].value, "1,02 TB");
        assert_eq!(stats[2].value, "256,0 GB");
    }
}
