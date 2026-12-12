// src/main.rs
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use eframe::egui::{self, Color32, ProgressBar, RichText};
use sysinfo::{Disks, System};

const BACKGROUND: Color32 = Color32::from_rgb(30, 30, 46);
const TRACK: Color32 = Color32::from_rgb(49, 50, 68);
const ACCENT: Color32 = Color32::from_rgb(137, 180, 250);

struct SysScope {
    system: System,
    cpu_percent: f32,
    ram_percent: f32,
    ram_used_gb: f64,
    ram_total_gb: f64,
    storage_percent: Option<f64>,
    last_update: Instant,
}

impl SysScope {
    fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_cpu_usage();
        system.refresh_memory();

        let mut app = Self {
            system,
            cpu_percent: 0.0,
            ram_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            storage_percent: None,
            last_update: Instant::now() - Duration::from_secs(1),
        };
        app.update_stats();
        app
    }

    fn update_stats(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();

        self.cpu_percent = self.system.global_cpu_usage().clamp(0.0, 100.0);

        let total_memory = self.system.total_memory();
        let used_memory = self.system.used_memory();

        if total_memory > 0 {
            self.ram_percent =
                (used_memory as f64 / total_memory as f64 * 100.0).round() as f32;
        }
        self.ram_used_gb = used_memory as f64 / 1_073_741_824.0;
        self.ram_total_gb = total_memory as f64 / 1_073_741_824.0;

        self.storage_percent = storage_usage_percent();
        self.last_update = Instant::now();
    }
}

fn system_root() -> PathBuf {
    #[cfg(windows)]
    {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        PathBuf::from(format!("{drive}\\"))
    }

    #[cfg(not(windows))]
    {
        PathBuf::from("/")
    }
}

fn storage_usage_percent() -> Option<f64> {
    let root = system_root();
    let disks = Disks::new_with_refreshed_list();

    let disk = disks
        .list()
        .iter()
        .filter(|disk| root.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())?;

    let total = disk.total_space();
    if total == 0 {
        return None;
    }

    let used = total.saturating_sub(disk.available_space());
    Some(used as f64 / total as f64 * 100.0)
}

fn progress_bar(ui: &mut egui::Ui, percent: f32) {
    ui.add(
        ProgressBar::new((percent / 100.0).clamp(0.0, 1.0))
            .fill(ACCENT)
            .desired_height(18.0),
    );
}

impl eframe::App for SysScope {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_update.elapsed() >= Duration::from_secs(1) {
            self.update_stats();
        }
        ctx.request_repaint_after(Duration::from_millis(100));

        let scale = (ctx.screen_rect().width() / 600.0).clamp(0.75, 1.5);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND))
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("SysScope")
                        .size(28.0 * scale)
                        .strong()
                        .color(Color32::WHITE),
                );

                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("CPU Usage: {:.1}%", self.cpu_percent))
                        .size(16.0 * scale)
                        .color(Color32::WHITE),
                );
                progress_bar(ui, self.cpu_percent);

                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "RAM Usage: {:.1} GB / {:.1} GB ({:.0}%)",
                        self.ram_used_gb, self.ram_total_gb, self.ram_percent
                    ))
                    .size(16.0 * scale)
                    .color(Color32::WHITE),
                );
                progress_bar(ui, self.ram_percent);

                ui.add_space(8.0);
                let storage_label = match self.storage_percent {
                    Some(percent) => format!("Storage Used: {percent:.1}%"),
                    None => "Storage Used: unavailable".to_owned(),
                };
                ui.label(
                    RichText::new(storage_label)
                        .size(16.0 * scale)
                        .color(Color32::WHITE),
                );
                progress_bar(ui, self.storage_percent.unwrap_or(0.0) as f32);
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([600.0, 450.0])
            .with_min_inner_size([400.0, 300.0]),
        ..Default::default()
    };

    eframe::run_native(
        "SysScope System Analyzer",
        options,
        Box::new(|_creation_context| {
            let mut style = egui::Style::default();
            style.visuals.dark_mode = true;
            style.visuals.panel_fill = BACKGROUND;
            style.visuals.window_fill = BACKGROUND;
            style.visuals.faint_bg_color = TRACK;
            style.visuals.widgets.noninteractive.bg_fill = TRACK;
            style.visuals.widgets.inactive.bg_fill = TRACK;
            style.visuals.widgets.hovered.bg_fill = TRACK;
            style.visuals.widgets.active.bg_fill = TRACK;

            let app = SysScope::new();
            // The context is set by eframe after this closure returns.
            let _ = style;
            Ok(Box::new(app))
        }),
    )
}
