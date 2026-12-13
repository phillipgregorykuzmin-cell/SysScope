use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, RichText, Stroke, StrokeKind};
use sysinfo::{Disks, System};

const BG: Color32 = Color32::from_rgb(20, 22, 27);
const CARD: Color32 = Color32::from_rgb(29, 32, 40);
const BORDER: Color32 = Color32::from_rgb(52, 57, 70);
const TEXT: Color32 = Color32::from_rgb(232, 235, 242);
const MUTED: Color32 = Color32::from_rgb(142, 149, 165);

const HISTORY_SIZE: usize = 60;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

struct SysScope {
    sys: System,
    disks: Disks,
    last_fast_poll: Instant,
    last_disk_poll: Instant,

    cpu_hist: VecDeque<f32>,
    ram_hist: VecDeque<f32>,
    disk_hist: VecDeque<f32>,

    cpu_pct: f32,
    ram_used: f64,
    ram_total: f64,
    ram_pct: f32,
    disk_used: f64,
    disk_total: f64,
    disk_pct: f32,
}

impl SysScope {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.override_text_color = Some(TEXT);
        cc.egui_ctx.set_visuals(visuals);

        let mut app = Self {
            sys: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            last_fast_poll: Instant::now(),
            last_disk_poll: Instant::now(),

            cpu_hist: VecDeque::from(vec![0.0; HISTORY_SIZE]),
            ram_hist: VecDeque::from(vec![0.0; HISTORY_SIZE]),
            disk_hist: VecDeque::from(vec![0.0; HISTORY_SIZE]),

            cpu_pct: 0.0,
            ram_used: 0.0,
            ram_total: 0.0,
            ram_pct: 0.0,
            disk_used: 0.0,
            disk_total: 0.0,
            disk_pct: 0.0,
        };

        // Initial read populates RAM/disk immediately; CPU settles after first 1s tick
        app.poll_fast();
        app.poll_disk();
        app
    }

    fn poll_fast(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();

        self.cpu_pct = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        push_sample(&mut self.cpu_hist, self.cpu_pct);

        self.ram_used = self.sys.used_memory() as f64 / GIB;
        self.ram_total = self.sys.total_memory() as f64 / GIB;
        self.ram_pct = calc_pct(self.ram_used, self.ram_total);
        push_sample(&mut self.ram_hist, self.ram_pct);
    }

    fn poll_disk(&mut self) {
        self.disks.refresh(true);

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
            self.disk_pct = calc_pct(self.disk_used, self.disk_total);
        }
    }
}

impl eframe::App for SysScope {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_fast_poll.elapsed() >= Duration::from_secs(1) {
            self.poll_fast();
            self.last_fast_poll = Instant::now();

            // Disk capacity barely moves; polling every 10s avoids unnecessary syscalls
            if self.last_disk_poll.elapsed() >= Duration::from_secs(10) {
                self.poll_disk();
                self.last_disk_poll = Instant::now();
            }
            push_sample(&mut self.disk_hist, self.disk_pct);
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        let frame = egui::Frame::central_panel(&ctx.style())
            .fill(BG)
            .inner_margin(16.0);

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.heading(RichText::new("SysScope").size(22.0));
            ui.add_space(10.0);

            let chart_h = ((ui.available_height() - 140.0) / 3.0).max(55.0);

            draw_metric(
                ui,
                "CPU",
                &format!("{:.1}%", self.cpu_pct),
                &self.cpu_hist,
                chart_h,
                Color32::from_rgb(72, 168, 240),
            );
            ui.add_space(10.0);

            draw_metric(
                ui,
                "Memory",
                &format!(
                    "{:.1} / {:.1} GB ({:.0}%)",
                    self.ram_used, self.ram_total, self.ram_pct
                ),
                &self.ram_hist,
                chart_h,
                Color32::from_rgb(74, 188, 120),
            );
            ui.add_space(10.0);

            draw_metric(
                ui,
                "Storage",
                &format!(
                    "{:.0} / {:.0} GB ({:.1}%)",
                    self.disk_used, self.disk_total, self.disk_pct
                ),
                &self.disk_hist,
                chart_h,
                Color32::from_rgb(240, 172, 56),
            );
        });
    }
}

fn calc_pct(used: f64, total: f64) -> f32 {
    if total > 0.0 {
        ((used / total) * 100.0).clamp(0.0, 100.0) as f32
    } else {
        0.0
    }
}

fn push_sample(buf: &mut VecDeque<f32>, val: f32) {
    if buf.len() >= HISTORY_SIZE {
        buf.pop_front();
    }
    buf.push_back(val);
}

fn draw_metric(
    ui: &mut egui::Ui,
    title: &str,
    summary: &str,
    samples: &VecDeque<f32>,
    height: f32,
    accent: Color32,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(16.0).color(MUTED));
        ui.label(RichText::new(summary).size(16.0).strong());
    });

    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, CARD);
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);

    let grid_stroke = Stroke::new(1.0, BORDER.linear_multiply(0.55));
    for step in [0.25, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * step;
        painter.line_segment(
            [Pos2::new(rect.left() + 1.0, y), Pos2::new(rect.right() - 1.0, y)],
            grid_stroke,
        );
    }

    if samples.len() < 2 {
        return;
    }

    let step_x = rect.width() / (samples.len() - 1) as f32;
    let fill = accent.gamma_multiply(0.14);
    let mut line_pts = Vec::with_capacity(samples.len());
    let mut mesh = egui::Mesh::default();

    for (i, &val) in samples.iter().enumerate() {
        let x = rect.left() + i as f32 * step_x;
        let y = rect.bottom() - (val / 100.0) * rect.height();
        let top = Pos2::new(x, y);
        let bottom = Pos2::new(x, rect.bottom() - 1.0);

        line_pts.push(top);

        let idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(top, fill);
        mesh.colored_vertex(bottom, fill);

        if i > 0 {
            mesh.add_triangle(idx - 2, idx - 1, idx);
            mesh.add_triangle(idx - 1, idx + 1, idx);
        }
    }

    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::line(line_pts, Stroke::new(1.75, accent)));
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
