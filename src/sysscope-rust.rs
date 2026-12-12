use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, RichText, Sense};
use sysinfo::{Disks, System};

const BACKGROUND: Color32 = Color32::from_rgb(0x18, 0x18, 0x25);
const CARD: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x2e);
const TRACK: Color32 = Color32::from_rgb(0x31, 0x32, 0x44);
const TEXT: Color32 = Color32::from_rgb(0xcd, 0xd6, 0xf4);
const MUTED: Color32 = Color32::from_rgb(0xa6, 0xad, 0xc8);
const CPU_ACCENT: Color32 = Color32::from_rgb(0xa6, 0xe3, 0xa1);
const MEMORY_ACCENT: Color32 = Color32::from_rgb(0x89, 0xb4, 0xfa);
const STORAGE_ACCENT: Color32 = Color32::from_rgb(0xcb, 0xa6, 0xf7);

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

    fn metric_card(
        ui: &mut egui::Ui,
        title: &str,
        detail: &str,
        value: f32,
        accent: Color32,
    ) {
        egui::Frame::NONE
            .fill(CARD)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).size(16.0).strong().color(TEXT));

                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.label(RichText::new(detail).size(13.0).color(MUTED));
                        },
                    );
                });

                ui.add_space(10.0);

                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(0.0), 24.0),
                    Sense::hover(),
                );

                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), TRACK);

                let percent = value.clamp(0.0, 100.0);
                let fill_width = rect.width() * (percent / 100.0);

                if fill_width > 0.0 {
                    let fill_rect = egui::Rect::from_min_max(
                        rect.min,
                        egui::pos2(rect.left() + fill_width, rect.bottom()),
                    );

                    ui.painter()
                        .rect_filled(fill_rect, CornerRadius::same(8), accent);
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
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("SysScope")
                                        .size(30.0)
                                        .strong()
                                        .color(TEXT),
                                );
                                ui.label(
                                    RichText::new("System overview")
                                        .size(14.0)
                                        .color(MUTED),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("LIVE")
                                            .size(13.0)
                                            .strong()
                                            .color(CPU_ACCENT),
                                    );
                                },
                            );
                        });

                        ui.add_space(22.0);

                        Self::metric_card(
                            ui,
                            "CPU Usage",
                            &format!("{:.1}% processor load", self.cpu),
                            self.cpu,
                            CPU_ACCENT,
                        );

                        ui.add_space(12.0);

                        Self::metric_card(
                            ui,
                            "RAM Usage",
                            &format!(
                                "{:.1} GB / {:.1} GB  ({}%)",
                                self.ram_used_gb,
                                self.ram_total_gb,
                                self.ram_percent
                            ),
                            self.ram_percent as f32,
                            MEMORY_ACCENT,
                        );

                        ui.add_space(12.0);

                        Self::metric_card(
                            ui,
                            "Storage",
                            &format!(
                                "{:.1}% used  |  {:.1} GB free",
                                self.storage_percent,
                                self.storage_free_gb
                            ),
                            self.storage_percent,
                            STORAGE_ACCENT,
                        );

                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("Metrics refresh every second")
                                .size(12.0)
                                .color(MUTED),
                        );
                    });
            });
    }
}

fn install_clean_font(ctx: &egui::Context) -> std::io::Result<()> {
    let font_paths = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];

    let font_path = font_paths
        .iter()
        .copied()
        .find(|path| Path::new(path).is_file())
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Install DejaVu Sans or Liberation Sans to use the SysScope font",
            )
        })?;

    let font_bytes = std::fs::read(font_path)?;
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "SysScopeSans".to_owned(),
        egui::FontData::from_owned(font_bytes).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "SysScopeSans".to_owned());

    ctx.set_fonts(fonts);
    Ok(())
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SysScope")
            .with_inner_size([640.0, 500.0])
            .with_min_inner_size([400.0, 400.0]),
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "SysScope",
        options,
        Box::new(|creation_context| {
            install_clean_font(&creation_context.egui_ctx)?;
            Ok(Box::new(SysScope::new()))
        }),
    )
}
