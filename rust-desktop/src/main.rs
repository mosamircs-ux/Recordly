use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
struct Project {
    title: String,
    source: Option<PathBuf>,
    export_path: Option<PathBuf>,
    clips: Vec<PathBuf>,
}

#[derive(Default)]
struct Recordly {
    project: Project,
    status: String,
}

impl eframe::App for Recordly {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Recordly");
                if ui.button("New project").clicked() {
                    self.project = Project::default();
                    self.status = "New project created".into();
                }
                if ui.button("Import clip").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Video", &["mp4", "mov", "mkv", "webm"])
                        .pick_file() {
                        self.project.clips.push(path);
                    }
                }
                if ui.button("Save project").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Recordly project", &["recordly"])
                        .save_file() {
                        match serde_json::to_vec_pretty(&self.project)
                            .ok()
                            .and_then(|bytes| std::fs::write(&path, bytes).ok()) {
                            Some(()) => self.status = format!("Saved {}", path.display()),
                            None => self.status = "Unable to save project".into(),
                        }
                    }
                }
                if ui.button("Open project").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Recordly project", &["recordly"])
                        .pick_file() {
                        match std::fs::read(&path)
                            .ok()
                            .and_then(|bytes| serde_json::from_slice::<Project>(&bytes).ok()) {
                            Some(project) => {
                                self.project = project;
                                self.status = "Project loaded".into();
                            }
                            None => self.status = "Unable to open project".into(),
                        }
                    }
                }
            });
        });
        egui::SidePanel::left("library").show(ctx, |ui| {
            ui.heading("Clips");
            for (index, path) in self.project.clips.iter().enumerate() {
                ui.label(format!("{}. {}", index + 1, path.file_name().unwrap_or_default().to_string_lossy()));
            }
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Editor");
            ui.label("Native Rust editor foundation. Video capture, preview and export are not yet implemented.");
            ui.separator();
            ui.label("Project title");
            ui.text_edit_singleline(&mut self.project.title);
            ui.separator();
            ui.heading("Timeline");
            for (index, path) in self.project.clips.iter().enumerate() {
                ui.label(format!("Clip {}: {}", index + 1, path.display()));
            }
            ui.separator();
            ui.label(&self.status);
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "Recordly - Rust Desktop",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(Recordly::default()))),
    )
}
