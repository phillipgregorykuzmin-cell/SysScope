use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontId, RichText, Rounding, Sense};
use sysinfo::{Disks, System};

const BACKGROUND: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x2e);
const TRACK: Color32 = Color32::from_rgb(0x31, 0x32, 0x44);
const CHUNK: Color32 = Color32::from_rgb(0x89, 0xb4, 0xfa);

struct SysScope {
    system: System,
    disks: Disks,
    last_refresh: Instant,
    cpu: f32,
    ram_percent: u32,
    ram_used_gb: f64,
    ram_total_gb: f64,
    storage_percent: f32,
}

impl SysScope {
    fn new() -> Self {
        let mut app = Self {
            system: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            last_refresh: Instant::now() - Duration::from_secs(1),
            cpu: 0.0,
            ram_percent: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            storage_percent: 0.0,
        };
        app.refresh_stats();
        app
    }

    fn refresh_stats(&mut self) {
        self.system.refresh_cpu();
        self.system.refresh_memory();
        self.disks = Disks::new_with_refreshed_list();

        self.cpu = self.system.global_cpu_info().cpu_usage();

        let used = self.system.used_memory();
        let total = self.system.total_memory();
        self.ram_percent = if total > 0 {
            ((used as f64 / total as f64) * 100.0).round() as u32
        } else {
            0
        };
        self.ram_used_gb = used as f64 / 1024_f64.powi(3);
        self.ram_total_gb = total as f64 / 1024_f64.powi(3);

        let root = Path::new("/");
        if let Some(disk) = self
            .disks
            .list()
            .iter()
            .find(|disk| disk.mount_point() == root)
            .or_else(|| self.disks.list().first())
        {
            let disk_total = disk.total_space();
            self.storage_percent = if disk_total > 0 {
                ((disk_total - disk.available_space()) as f64 / disk_total as f64 * 100.0)
                    as f32
            } else {
                0.0
            };
        }

        self.last_refresh = Instant::now();
    }

    fn add_label(ui: &mut egui::Ui, text: String, size: f32, bold: bool, width: f32) {
        let mut rich = RichText::new(text).size(size).color(Color32::WHITE);
        if bold {
            rich = rich.strong();
        }
        ui.add_sized(
            [width, size * 1.45],
            egui::Label::new(rich),
        );
    }

    fn add_bar(ui: &mut egui::Ui, value: f32, width: f32, height: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
        let rounding = Rounding::same(5.0);
        ui.painter().rect_filled(rect, rounding, TRACK);

        let filled_width = rect.width() * (value / 100.0).clamp(0.0, 1.0);
        if filled_width > 0.0 {
            let filled = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.left() + filled_width, rect.bottom()),
            );
            ui.painter().rect_filled(filled, rounding, CHUNK);
        }
    }
}

impl eframe::App for SysScope {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.refresh_stats();
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BACKGROUND)
                    .inner_margin(egui::Margin::same(9.0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let width = ui.available_width();
                let window_width = width + 18.0;
                let scale = (window_width / 600.0).clamp(0.75, 1.5);
                let title_size = 28.0 * scale;
                let label_size = 16.0 * scale;

                let label_height = title_size * 1.45 + label_size * 1.45 * 3.0;
                let gaps = ui.spacing().item_spacing.y * 6.0;
                let bar_height = ((ui.available_height() - label_height - gaps) / 3.0).max(18.0);

                Self::add_label(ui, "SysScope".to_owned(), title_size, true, width);
                Self::add_label(
                    ui,
                    format!("CPU Usage: {:.1}%", self.cpu),
                    label_size,
                    false,
                    width,
                );
                Self::add_bar(ui, self.cpu, width, bar_height);

                Self::add_label(
                    ui,
                    format!(
                        "RAM Usage: {:.1} GB / {:.1} GB ({}%)",
                        self.ram_used_gb, self.ram_total_gb, self.ram_percent
                    ),
                    label_size,
                    false,
                    width,
                );
                Self::add_bar(ui, self.ram_percent as f32, width, bar_height);

                Self::add_label(
                    ui,
                    format!("Storage Used: {:.1}%", self.storage_percent),
                    label_size,
                    false,
                    width,
                );
                Self::add_bar(ui, self.storage_percent, width, bar_height);
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SysScope System Analyzer")
            .with_inner_size([600.0, 450.0])
            .with_min_inner_size([400.0, 300.0]),
        persist_window: true,
        ..Default::default()
    };

    eframe::run_native(
        "SysScope System Analyzer",
        options,
        Box::new(|_creation_context| Box::new(SysScope::new())),
    )
}
