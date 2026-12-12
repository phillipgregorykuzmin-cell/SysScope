use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

const REFRESH_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Deserialize, Serialize)]
struct WindowState {
    width: f32,
    height: f32,
    maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 600.0,
            height: 450.0,
            maximized: false,
        }
    }
}

#[derive(Debug, Default)]
struct Metrics {
    cpu_percent: f32,
    ram_used_bytes: u64,
    ram_total_bytes: u64,
    ram_percent: f32,
    storage_percent: f32,
}

fn percent_used(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as f32
    }
}

fn gibibytes(bytes: u64) -> f64 {
    bytes as f64 / 1024_f64.powi(3)
}

fn collect_metrics(system: &mut System) -> Metrics {
    system.refresh_memory();
    system.refresh_cpu_all();

    let ram_total = system.total_memory();
    let ram_used = system.used_memory();

    let disks = Disks::new_with_refreshed_list();
    let root_disk = disks
        .list()
        .iter()
        .find(|disk| disk.mount_point() == std::path::Path::new("/"));

    let storage_percent = root_disk
        .map(|disk| {
            let used = disk.total_space().saturating_sub(disk.available_space());
            percent_used(used, disk.total_space())
        })
        .unwrap_or(0.0);

    Metrics {
        cpu_percent: system.global_cpu_usage().clamp(0.0, 100.0),
        ram_used_bytes: ram_used,
        ram_total_bytes: ram_total,
        ram_percent: percent_used(ram_used, ram_total),
        storage_percent,
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|path| path.join("SysScope").join("window.json"))
}

fn load_window_state() -> WindowState {
    let Some(path) = config_path() else {
        return WindowState::default();
    };

    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            eprintln!("Could not read saved window settings: {error}");
            WindowState::default()
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            WindowState::default()
        }
        Err(error) => {
            eprintln!("Could not open saved window settings: {error}");
            WindowState::default()
        }
    }
}

fn save_window_state(state: &WindowState) {
    let Some(path) = config_path() else {
        eprintln!("Could not find a configuration directory to save window settings.");
        return;
    };

    let Some(parent) = path.parent() else {
        eprintln!("Could not determine where to save window settings.");
        return;
    };

    if let Err(error) = std::fs::create_dir_all(parent) {
        eprintln!("Could not create the settings directory: {error}");
        return;
    }

    let json = match serde_json::to_vec_pretty(state) {
        Ok(json) => json,
        Err(error) => {
            eprintln!("Could not encode window settings: {error}");
            return;
        }
    };

    if let Err(error) = std::fs::write(path, json) {
        eprintln!("Could not save window settings: {error}");
    }
}

struct SysScopeApp {
    system: System,
    metrics: Metrics,
    last_refresh: Instant,
    window_state: WindowState,
}

impl SysScopeApp {
    fn new(window_state: WindowState) -> Self {
        let mut system = System::new();
        system.refresh_memory();
        system.refresh_cpu_all();

        let mut app = Self {
            system,
            metrics: Metrics::default(),
            last_refresh: Instant::now(),
            window_state,
        };

        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.metrics = collect_metrics(&mut self.system);
        self.last_refresh = Instant::now();
    }
}

impl Drop for SysScopeApp {
    fn drop(&mut self) {
        save_window_state(&self.window_state);
    }
}

impl eframe::App for SysScopeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(REFRESH_INTERVAL);

        if self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }

        ctx.input(|input| {
            let viewport = input.viewport();

            if let Some(rect) = viewport.outer_rect {
                self.window_state.width = rect.width();
                self.window_state.height = rect.height();
            }

            if let Some(maximized) = viewport.maximized {
                self.window_state.maximized = maximized;
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;

            let scale = (ui.available_width() / 600.0).clamp(0.75, 1.5);
            let available_height = ui.available_height();
            let fixed_height = 8.0 + 34.0 * scale + 3.0 * (14.0 + 20.0 * scale);
            let bar_height = ((available_height - fixed_height) / 3.0).max(18.0);

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("SysScope")
                    .size(28.0 * scale)
                    .color(egui::Color32::WHITE)
                    .strong(),
            );

            add_metric(
                ui,
                &format!("CPU Usage: {:.1}%", self.metrics.cpu_percent),
                16.0 * scale,
                self.metrics.cpu_percent,
                bar_height,
            );

            add_metric(
                ui,
                &format!(
                    "RAM Usage: {:.1} GB / {:.1} GB ({:.0}%)",
                    gibibytes(self.metrics.ram_used_bytes),
                    gibibytes(self.metrics.ram_total_bytes),
                    self.metrics.ram_percent
                ),
                16.0 * scale,
                self.metrics.ram_percent,
                bar_height,
            );

            add_metric(
                ui,
                &format!("Storage Used: {:.1}%", self.metrics.storage_percent),
                16.0 * scale,
                self.metrics.storage_percent,
                bar_height,
            );
        });
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        save_window_state(&self.window_state);
    }
}

fn add_metric(
    ui: &mut egui::Ui,
    label: &str,
    font_size: f32,
    percent: f32,
    bar_height: f32,
) {
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(label)
            .size(font_size)
            .color(egui::Color32::WHITE),
    );
    ui.add(
        egui::ProgressBar::new((percent / 100.0).clamp(0.0, 1.0))
            .desired_height(bar_height)
            .fill(egui::Color32::from_rgb(137, 180, 250))
            .show_percentage(),
    );
}

fn main() -> eframe::Result {
    let saved_state = load_window_state();

    let viewport = egui::ViewportBuilder::default()
        .with_title("SysScope System Analyzer")
        .with_inner_size([saved_state.width, saved_state.height])
        .with_min_inner_size([400.0, 300.0])
        .with_maximized(saved_state.maximized);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "SysScope System Analyzer",
        options,
        Box::new(move |creation_context| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = egui::Color32::from_rgb(30, 30, 46);
            visuals.window_fill = egui::Color32::from_rgb(30, 30, 46);
            visuals.extreme_bg_color = egui::Color32::from_rgb(49, 50, 68);
            visuals.widgets.noninteractive.bg_fill =
                egui::Color32::from_rgb(49, 50, 68);
            creation_context.egui_ctx.set_visuals(visuals);

            Ok(Box::new(SysScopeApp::new(saved_state)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_used_calculates_normal_values() {
        assert_eq!(percent_used(25, 100), 25.0);
    }

    #[test]
    fn percent_used_handles_zero_total() {
        assert_eq!(percent_used(10, 0), 0.0);
    }

    #[test]
    fn percent_used_caps_values_at_one_hundred() {
        assert_eq!(percent_used(150, 100), 100.0);
    }

    #[test]
    fn gibibytes_converts_one_gibibyte() {
        let bytes = 1024_u64 * 1024 * 1024;
        assert!((gibibytes(bytes) - 1.0).abs() < f64::EPSILON);
    }
}
