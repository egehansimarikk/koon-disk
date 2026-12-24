mod smart;

use slint::{ComponentHandle, SharedString, VecModel};
use smart::{Drive, Health, Report};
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
                let hint =
                    "Sağlık bilgileri için SMART oku düğmesine basın. Yönetici onayı gerekebilir.";
                present(&ui, drive, None, "Okumaya hazır", hint);
            }
        }
    });
    ui.on_read_smart({
        let weak = ui.as_weak();
        move || {
            let ui = weak.unwrap();
            if ui.get_busy() {
                return;
            }
            let Some(drive) = drives.get(ui.get_selected() as usize).cloned() else {
                return;
            };
            ui.set_busy(true);
            present(
                &ui,
                &drive,
                None,
                "Okunuyor…",
                "Yetkilendirme ve SMART yanıtı bekleniyor.",
            );
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let result = smart::read(&drive);
                let _ = weak.upgrade_in_event_loop(move |ui| {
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

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.on_scan({
        let weak = ui.as_weak();

        move || {
            let ui = weak.unwrap();
            if ui.get_busy() {
                return;
            }
            ui.set_busy(true);
            ui.set_selected(-1);
            ui.set_discovery_error("Diskler aranıyor…".into());
            let weak = ui.as_weak();

            std::thread::spawn(move || {
                let result = smart::discover();
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_discovery_error("Disk bulunamadı.".into());
                    let list = result.unwrap_or_else(|error| {
                        ui.set_discovery_error(error.into());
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
                    bind_drives(&ui, list);
                    ui.set_busy(false);
                    ui.invoke_select_drive(0);
                });
            });
        }
    });
    ui.invoke_scan();
    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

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
