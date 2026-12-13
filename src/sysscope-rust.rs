use eframe::egui;
use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

const BG: egui::Color32 = egui::Color32::from_rgb(15, 17, 21);
const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(24, 27, 34);
const BORDER: egui::Color32 = egui::Color32::from_rgb(45, 50, 62);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(230, 234, 240);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(140, 148, 165);

const CPU_COLOR: egui::Color32 = egui::Color32::from_rgb(56, 189, 248);
const CPU_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(56, 189, 248, 35);

const RAM_COLOR: egui::Color32 = egui::Color32::from_rgb(52, 211, 153);
const RAM_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(52, 211, 153, 35);

const STORAGE_COLOR: egui::Color32 = egui::Color32::from_rgb(251, 191, 36);
const STORAGE_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(251, 191, 36, 35);

const HISTORY_LEN: usize = 60;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

struct SysScope {
    sys: System,
    disks: Disks,
    last_tick: Instant,

    cpu_hist: VecDeque<f32>,
    ram_hist: VecDeque<f32>,
    storage_hist: VecDeque<f32>,

    cpu_usage: f32,
    ram_used: f64,
    ram_total: f64,
    disk_used: f64,
    disk_total: f64,
}

impl SysScope {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.override_text_color = Some(TEXT_PRIMARY);
        cc.egui_ctx.set_visuals(visuals);

        let mut app = Self {
            sys: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            last_tick: Instant::now(),
            cpu_hist: VecDeque::from(vec![0.0; HISTORY_LEN]),
            ram_hist: VecDeque::from(vec![0.0; HISTORY_LEN]),
            storage_hist: VecDeque::from(vec![0.0; HISTORY_LEN]),
            cpu_usage: 0.0,
            ram_used: 0.0,
            ram_total: 0.0,
            disk_used: 0.0,
            disk_total: 0.0,
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh(true);

        self.cpu_usage = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        push_history(&mut self.cpu_hist, self.cpu_usage);

        self.ram_used = self.sys.used_memory() as f64 / GIB;
        self.ram_total = self.sys.total_memory() as f64 / GIB;
        push_history(&mut self.ram_hist, pct(self.ram_used, self.ram_total));

        let root = self
            .disks
            .iter()
            .find(|d| d.mount_point() == Path::new("/"))
            .or_else(|| self.disks.first());

        if let Some(d) = root {
            let total = d.total_space() as f64;
            let used = total - d.available_space() as f64;
            self.disk_used = used / GIB;
            self.disk_total = total / GIB;
        }
        push_history(&mut self.storage_hist, pct(self.disk_used, self.disk_total));
    }
}

impl eframe::App for SysScope {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_tick.elapsed() >= Duration::from_secs(1) {
            self.refresh();
            self.last_tick = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        let frame = egui::Frame::central_panel(&ctx.style())
            .fill(BG)
            .inner_margin(16.0);

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.label(egui::RichText::new("SysScope").size(26.0).strong());
            ui.add_space(10.0);

            let label_size = 17.0;
            let reserved_for_labels = 145.0;
            let graph_h = ((ui.available_height() - reserved_for_labels) / 3.0).max(55.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("CPU").size(label_size).color(TEXT_MUTED));
                ui.label(
                    egui::RichText::new(format!("{:.1}%", self.cpu_usage))
                        .size(label_size)
                        .strong(),
                );
            });
            draw_graph(ui, &self.cpu_hist, graph_h, CPU_COLOR, CPU_FILL);

            ui.add_space(10.0);

            let ram_pct = pct(self.ram_used, self.ram_total);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Memory")
                        .size(label_size)
                        .color(TEXT_MUTED),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{:.1} / {:.1} GB ({:.0}%)",
                        self.ram_used, self.ram_total, ram_pct
                    ))
                    .size(label_size)
                    .strong(),
                );
            });
            draw_graph(ui, &self.ram_hist, graph_h, RAM_COLOR, RAM_FILL);

            ui.add_space(10.0);

            let disk_pct = pct(self.disk_used, self.disk_total);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Storage")
                        .size(label_size)
                        .color(TEXT_MUTED),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{:.0} / {:.0} GB ({:.1}%)",
                        self.disk_used, self.disk_total, disk_pct
                    ))
                    .size(label_size)
                    .strong(),
                );
            });
            draw_graph(ui, &self.storage_hist, graph_h, STORAGE_COLOR, STORAGE_FILL);
        });
    }
}

fn pct(used: f64, total: f64) -> f32 {
    if total > 0.0 {
        ((used / total) * 100.0).clamp(0.0, 100.0) as f32
    } else {
        0.0
    }
}

fn push_history(buf: &mut VecDeque<f32>, val: f32) {
    if buf.len() >= HISTORY_LEN {
        buf.pop_front();
    }
    buf.push_back(val);
}

fn draw_graph(
    ui: &mut egui::Ui,
    samples: &VecDeque<f32>,
    height: f32,
    stroke_color: egui::Color32,
    fill_color: egui::Color32,
) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    let rounding = 4.0;

    painter.rect_filled(rect, rounding, PANEL_BG);
    painter.rect_stroke(
        rect,
        rounding,
        egui::Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );

    for step in [0.25, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * step;
        painter.line_segment(
            [egui::pos2(rect.left() + 1.0, y), egui::pos2(rect.right() - 1.0, y)],
            egui::Stroke::new(1.0, BORDER.linear_multiply(0.6)),
        );
    }

    if samples.len() < 2 {
        return;
    }

    let step_x = rect.width() / (samples.len() - 1) as f32;
    let mut points = Vec::with_capacity(samples.len());
    let mut mesh = egui::Mesh::default();

    for (i, &val) in samples.iter().enumerate() {
        let x = rect.left() + (i as f32 * step_x);
        let y = rect.bottom() - (val / 100.0) * rect.height();
        let top = egui::pos2(x, y);
        let bottom = egui::pos2(x, rect.bottom() - 1.0);

        points.push(top);

        let idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(top, fill_color);
        mesh.colored_vertex(bottom, fill_color);

        if i > 0 {
            mesh.add_triangle(idx - 2, idx - 1, idx);
            mesh.add_triangle(idx - 1, idx + 1, idx);
        }
    }

    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::line(points, egui::Stroke::new(1.75, stroke_color)));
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

