use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Rounding, Sense};
use sysinfo::{Disks, System};

const BACKGROUND: Color32 = Color32::from_rgb(0x11, 0x13, 0x18);
const CARD: Color32 = Color32::from_rgb(0x19, 0x1d, 0x24);
const TRACK: Color32 = Color32::from_rgb(0x2a, 0x30, 0x3a);
const ACCENT: Color32 = Color32::from_rgb(0x8b, 0xb4, 0xf8);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe9, 0xef);
const MUTED: Color32 = Color32::from_rgb(0x91, 0x98, 0xa6);
const STATUS: Color32 = Color32::from_rgb(0xa6, 0xda, 0x95);

struct SysScope {
    system: System,
    disks: Disks,
    last_refresh: Instant,
    cpu: f32,
    ram_percent: u32,
    ram_used_gb: f64,
    ram_total_gb: f64,
    storage_percent: f32,
    storage_free_gb: f64,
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
            storage_free_gb: 0.0,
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

        self.storage_percent = 0.0;
        self.storage_free_gb = 0.0;

        let root = Path::new("/");
        if let Some(disk) = self
            .disks
            .list()
            .iter()
            .find(|disk| disk.mount_point() == root)
            .or_else(|| self.disks.list().first())
        {
            let total = disk.total_space();
            let available = disk.available_space();

            self.storage_percent = if total > 0 {
                ((total.saturating_sub(available) as f64 / total as f64) * 100.0) as f32
            } else {
                0.0
            };
            self.storage_free_gb = available as f64 / 1024_f64.powi(3);
        }

        self.last_refresh = Instant::now();
    }

    fn metric_card(
        ui: &mut egui::Ui,
        title: &str,
        value: f32,
        detail: &str,
    ) {
        egui::Frame::none()
            .fill(CARD)
            .rounding(Rounding::same(10.0))
            .inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.set_min_height(142.0);

                ui.label(
                    RichText::new(title.to_uppercase())
                        .size(11.0)
                        .color(MUTED)
                        .monospace(),
                );

                ui.add_space(12.0);

                ui.label(
                    RichText::new(format!("{:.0}%", value.clamp(0.0, 100.0)))
                        .size(28.0)
                        .strong()
                        .color(TEXT)
                        .monospace(),
                );

                ui.add_space(4.0);

                ui.label(
                    RichText::new(detail)
                        .size(10.0)
                        .color(MUTED)
                        .monospace(),
                );

                ui.add_space(12.0);

                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 5.0),
                    Sense::hover(),
                );
                ui.painter()
                    .rect_filled(rect, Rounding::same(3.0), TRACK);

                let fill_width = rect.width() * (value / 100.0).clamp(0.0, 1.0);
                if fill_width > 0.0 {
                    let fill_rect = egui::Rect::from_min_max(
                        rect.min,
                        egui::pos2(rect.left() + fill_width, rect.bottom()),
                    );
                    ui.painter()
                        .rect_filled(fill_rect, Rounding::same(3.0), ACCENT);
                }
            });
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
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SysScope")
                            .size(24.0)
                            .strong()
                            .color(TEXT)
                            .monospace(),
                    );

                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new("LIVE")
                                    .size(10.0)
                                    .strong()
                                    .color(STATUS)
                                    .monospace(),
                            );
                        },
                    );
                });

                ui.label(
                    RichText::new("SYSTEM OVERVIEW")
                        .size(10.0)
                        .color(MUTED)
                        .monospace(),
                );

                ui.add_space(16.0);

                ui.columns(3, |columns| {
                    Self::metric_card(
                        &mut columns[0],
                        "CPU",
                        self.cpu,
                        "processor load",
                    );

                    Self::metric_card(
                        &mut columns[1],
                        "Memory",
                        self.ram_percent as f32,
                        &format!(
                            "{:.1} / {:.1} GB",
                            self.ram_used_gb, self.ram_total_gb
                        ),
                    );

                    Self::metric_card(
                        &mut columns[2],
                        "Storage",
                        self.storage_percent,
                        &format!("{:.0} GB free", self.storage_free_gb),
                    );
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SysScope")
            .with_inner_size([600.0, 320.0])
            .with_min_inner_size([400.0, 260.0]),
        persist_window: true,
        ..Default::default()
    };

    eframe::run_native(
        "SysScope",
        options,
        Box::new(|_creation_context| Box::new(SysScope::new())),
    )
}
