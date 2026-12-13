use eframe::egui;
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

const BG: egui::Color32 = egui::Color32::from_rgb(18, 20, 26);
const BOX_BG: egui::Color32 = egui::Color32::from_rgb(26, 30, 38);
const BOX_BORDER: egui::Color32 = egui::Color32::from_rgb(50, 56, 70);
const TEXT_COLOR: egui::Color32 = egui::Color32::from_rgb(235, 238, 245);
const SUBTEXT_COLOR: egui::Color32 = egui::Color32::from_rgb(145, 152, 168);

const CPU_LINE: egui::Color32 = egui::Color32::from_rgb(66, 165, 245);
const RAM_LINE: egui::Color32 = egui::Color32::from_rgb(76, 175, 80);
const DISK_LINE: egui::Color32 = egui::Color32::from_rgb(255, 167, 38);

const MAX_POINTS: usize = 60;
const GB: f64 = 1024.0 * 1024.0 * 1024.0;

struct SysScope {
    sys: System,
    disks: Disks,
    last_update: Instant,

    cpu_data: Vec<f32>,
    ram_data: Vec<f32>,
    disk_data: Vec<f32>,

    cpu_pct: f32,
    ram_used: f64,
    ram_total: f64,
    disk_used: f64,
    disk_total: f64,
}

impl SysScope {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.override_text_color = Some(TEXT_COLOR);
        cc.egui_ctx.set_visuals(visuals);

        let mut app = Self {
            sys: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            last_update: Instant::now(),
            cpu_data: vec![0.0; MAX_POINTS],
            ram_data: vec![0.0; MAX_POINTS],
            disk_data: vec![0.0; MAX_POINTS],
            cpu_pct: 0.0,
            ram_used: 0.0,
            ram_total: 0.0,
            disk_used: 0.0,
            disk_total: 0.0,
        };
        app.update_stats();
        app
    }

    fn update_stats(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh(true);

        self.cpu_pct = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        add_point(&mut self.cpu_data, self.cpu_pct);

        self.ram_used = self.sys.used_memory() as f64 / GB;
        self.ram_total = self.sys.total_memory() as f64 / GB;
        let ram_pct = if self.ram_total > 0.0 {
            ((self.ram_used / self.ram_total) * 100.0) as f32
        } else {
            0.0
        };
        add_point(&mut self.ram_data, ram_pct);

        let main_disk = self
            .disks
            .iter()
            .find(|d| d.mount_point() == Path::new("/"))
            .or_else(|| self.disks.first());

        if let Some(disk) = main_disk {
            let total = disk.total_space() as f64;
            let free = disk.available_space() as f64;
            self.disk_used = (total - free) / GB;
            self.disk_total = total / GB;
        }

        let disk_pct = if self.disk_total > 0.0 {
            ((self.disk_used / self.disk_total) * 100.0) as f32
        } else {
            0.0
        };
        add_point(&mut self.disk_data, disk_pct);
    }
}

impl eframe::App for SysScope {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_update.elapsed() >= Duration::from_secs(1) {
            self.update_stats();
            self.last_update = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        let frame = egui::Frame::central_panel(&ctx.style())
            .fill(BG)
            .inner_margin(16.0);

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.heading(egui::RichText::new("SysScope").size(24.0));
            ui.add_space(10.0);

            let graph_height = ((ui.available_height() - 145.0) / 3.0).max(55.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("CPU").size(17.0).color(SUBTEXT_COLOR));
                ui.label(
                    egui::RichText::new(format!("{:.1}%", self.cpu_pct))
                        .size(17.0)
                        .strong(),
                );
            });
            draw_chart(ui, &self.cpu_data, graph_height, CPU_LINE);

            ui.add_space(10.0);

            let ram_pct = (self.ram_used / self.ram_total.max(0.1)) * 100.0;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Memory").size(17.0).color(SUBTEXT_COLOR));
                ui.label(
                    egui::RichText::new(format!(
                        "{:.1} / {:.1} GB ({:.0}%)",
                        self.ram_used, self.ram_total, ram_pct
                    ))
                    .size(17.0)
                    .strong(),
                );
            });
            draw_chart(ui, &self.ram_data, graph_height, RAM_LINE);

            ui.add_space(10.0);

            let disk_pct = (self.disk_used / self.disk_total.max(0.1)) * 100.0;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Storage").size(17.0).color(SUBTEXT_COLOR));
                ui.label(
                    egui::RichText::new(format!(
                        "{:.0} / {:.0} GB ({:.1}%)",
                        self.disk_used, self.disk_total, disk_pct
                    ))
                    .size(17.0)
                    .strong(),
                );
            });
            draw_chart(ui, &self.disk_data, graph_height, DISK_LINE);
        });
    }
}

fn add_point(history: &mut Vec<f32>, value: f32) {
    if history.len() >= MAX_POINTS {
        history.remove(0);
    }
    history.push(value.clamp(0.0, 100.0));
}

fn draw_chart(ui: &mut egui::Ui, values: &[f32], height: f32, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();

    painter.rect_filled(rect, 4.0, BOX_BG);
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, BOX_BORDER),
        egui::StrokeKind::Inside,
    );

    let grid_color = egui::Color32::from_rgba_unmultiplied(50, 56, 70, 140);
    for pct in [0.25, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * pct;
        painter.line_segment(
            [egui::pos2(rect.left() + 1.0, y), egui::pos2(rect.right() - 1.0, y)],
            egui::Stroke::new(1.0, grid_color),
        );
    }

    if values.len() < 2 {
        return;
    }

    let step_x = rect.width() / (values.len() - 1) as f32;
    let fill_color = color.gamma_multiply(0.15);
    let mut points = Vec::with_capacity(values.len());

    for (i, &val) in values.iter().enumerate() {
        let x = rect.left() + (i as f32 * step_x);
        let y = rect.bottom() - (val / 100.0) * rect.height();
        let top = egui::pos2(x, y);
        let bottom = egui::pos2(x, rect.bottom() - 1.0);

        points.push(top);
        painter.line_segment([top, bottom], egui::Stroke::new(step_x.ceil(), fill_color));
    }

    painter.add(egui::Shape::line(points, egui::Stroke::new(1.75, color)));
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SysScope")
            .with_inner_size([560.0, 520.0])
            .with_min_inner_size([380.0, 360.0]),
        ..Default::default()
    };

    eframe::run_native(
        "SysScope",
        options,
        Box::new(|cc| Ok(Box::new(SysScope::new(cc)))),
    )
}
