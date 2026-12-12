use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, RichText, Sense};
use sysinfo::{Disks, System};

const BACKGROUND: Color32 = Color32::from_rgb(0x0d, 0x14, 0x20);
const CARD: Color32 = Color32::from_rgb(0x16, 0x22, 0x32);
const TRACK: Color32 = Color32::from_rgb(0x2a, 0x3a, 0x4e);
const CPU_ACCENT: Color32 = Color32::from_rgb(0x59, 0xd6, 0xc3);
const MEMORY_ACCENT: Color32 = Color32::from_rgb(0x7d, 0xb5, 0xff);
const STORAGE_ACCENT: Color32 = Color32::from_rgb(0xb7, 0x9a, 0xff);
const TEXT: Color32 = Color32::from_rgb(0xe9, 0xf0, 0xf8);
const MUTED: Color32 = Color32::from_rgb(0x9b, 0xad, 0xc2);
const STATUS: Color32 = CPU_ACCENT;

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
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.disks = Disks::new_with_refreshed_list();

        self.cpu = self.system.global_cpu_usage();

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

    fn metric_card(ui: &mut egui::Ui, title: &str, value: f32, detail: &str, accent: Color32) {
        egui::Frame::NONE
            .fill(CARD)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_height(142.0);

                ui.label(
                    RichText::new(title.to_uppercase())
                        .size(11.0)
                        .strong()
                        .color(accent),
                );

                ui.add_space(12.0);

                ui.label(
                    RichText::new(format!("{:.0}%", value.clamp(0.0, 100.0)))
                        .size(28.0)
                        .strong()
                        .color(TEXT),
                );

                ui.add_space(4.0);
                ui.label(RichText::new(detail).size(10.0).color(MUTED));
                ui.add_space(12.0);

                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(0.0), 7.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(rect, CornerRadius::same(3), TRACK);

                let fill_width = rect.width() * (value / 100.0).clamp(0.0, 1.0);
                if fill_width > 0.0 {
                    let fill_rect = egui::Rect::from_min_max(
                        rect.min,
                        egui::pos2(rect.left() + fill_width, rect.bottom()),
                    );
                    ui.painter()
                        .rect_filled(fill_rect, CornerRadius::same(3), accent);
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
                egui::Frame::NONE
                    .fill(BACKGROUND)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.spacing_mut().item_spacing.x = 10.0;

                ui.horizontal(|ui| {
                    ui.label(RichText::new("SysScope").size(24.0).strong().color(TEXT));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("LIVE").size(10.0).strong().color(STATUS));
                    });
                });

                ui.label(RichText::new("SYSTEM OVERVIEW").size(10.0).color(MUTED));
                ui.add_space(16.0);

                ui.columns(3, |columns| {
                    Self::metric_card(
                        &mut columns[0],
                        "CPU",
                        self.cpu,
                        "processor load",
                        CPU_ACCENT,
                    );
                    Self::metric_card(
                        &mut columns[1],
                        "Memory",
                        self.ram_percent as f32,
                        &format!("{:.1} / {:.1} GB", self.ram_used_gb, self.ram_total_gb),
                        MEMORY_ACCENT,
                    );
                    Self::metric_card(
                        &mut columns[2],
                        "Storage",
                        self.storage_percent,
                        &format!("{:.0} GB free", self.storage_free_gb),
                        STORAGE_ACCENT,
                    );
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SysScope")
            .with_inner_size([680.0, 340.0])
            .with_min_inner_size([440.0, 300.0]),
        persist_window: true,
        ..Default::default()
    };

    eframe::run_native(
        "SysScope",
        options,
        Box::new(|creation_context| {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "Inter".to_owned(),
                egui::FontData::from_static(include_bytes!("../assets/Inter-Variable.ttf")).into(),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "Inter".to_owned());
            creation_context.egui_ctx.set_fonts(fonts);
            Ok(Box::new(SysScope::new()))
        }),
    )
}
