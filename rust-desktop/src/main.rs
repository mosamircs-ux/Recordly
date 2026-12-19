#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod media;
mod model;

use eframe::egui;
use media::{CaptureSettings, Recording};
use model::Project;
use std::{path::PathBuf, sync::mpsc::{self, Receiver}, thread, time::{Duration, Instant}};

struct Studio {
    project: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    selected: usize,
    capture: CaptureSettings,
    recording: Option<Recording>,
    recording_started: Option<Instant>,
    countdown: Option<(Instant, PathBuf)>,
    delay: u64,
    export: Option<Receiver<Result<(), String>>>,
    status: String,
    split_at: f64,
    dark: bool,
}

impl Default for Studio {
    fn default() -> Self {
        Self { project: Project::default(), undo: vec![], redo: vec![], selected: 0,
            capture: CaptureSettings::default(), recording: None, recording_started: None,
            countdown: None, delay: 3, export: None, status: "Ready".into(), split_at: 0.0, dark: true }
    }
}

impl Studio {
    fn remember(&mut self, previous: Project) {
        if previous != self.project {
            self.undo.push(previous);
            if self.undo.len() > 64 { self.undo.remove(0); }
            self.redo.clear();
        }
    }
    fn select(&mut self, index: usize) {
        self.selected = index;
        if let Some(c) = self.project.clips.get(index) { self.split_at = (c.start + c.end)/2.0; }
    }
    fn import(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Video", &["mp4", "mov", "mkv", "webm", "avi"]).pick_files() {
            let before = self.project.clone();
            for path in paths {
                match media::import_clip(path) {
                    Ok(clip) => {
                        self.project.clips.push(clip);
                        self.status = "Clip imported".into();
                    }
                    Err(e) => self.status = e,
                }
            }
            self.select(self.project.clips.len().saturating_sub(1));
            self.remember(before);
        }
    }
    fn save(&mut self) {
        if let Some(path) = rfd::FileDialog::new().set_file_name("project.buildflow")
            .add_filter("Project", &["buildflow"]).save_file() {
            let result = serde_json::to_vec_pretty(&self.project).map_err(|e| e.to_string())
                .and_then(|data| std::fs::write(&path, data).map_err(|e| e.to_string()));
            self.status = match result {
                Ok(()) => format!("Saved {}", path.display()), Err(e) => e
            };
        }
    }
    fn open(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Project", &["buildflow"]).pick_file() {
            let result = std::fs::read(path).map_err(|e| e.to_string()).and_then(|data|
                serde_json::from_slice::<Project>(&data).map_err(|e| format!("Unsupported project: {e}")));
            match result {
                Ok(project) if project.version == 1 => {
                    let before = self.project.clone(); self.project = project;
                    self.select(0); self.remember(before); self.status = "Project opened".into();
                },
                Ok(_) => self.status = "Unsupported project version".into(),
                Err(e) => self.status = e
            }
        }
    }
    fn begin(&mut self) {
        if let Some(path) = rfd::FileDialog::new().set_file_name("recording.mp4")
            .add_filter("MP4", &["mp4"]).save_file() {
            self.countdown = Some((Instant::now() + Duration::from_secs(self.delay), path));
            self.status = "Recording countdown".into();
        }
    }
    fn finish(&mut self) {
        if let Some(mut rec) = self.recording.take() {
            match rec.stop() {
                Ok(clip) => {
                    let before = self.project.clone(); self.project.clips.push(clip);
                    self.select(self.project.clips.len()-1); self.remember(before);
                    self.status = "Recording saved to timeline".into();
                },
                Err(e) => self.status = e
            }
        }
        self.recording_started = None;
    }
    fn export(&mut self, gif: bool) {
        if let Err(e) = self.project.validate() { self.status = e; return; }
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(if gif {"demo.gif"} else {"demo.mp4"})
            .add_filter(if gif {"GIF"} else {"MP4"}, &[if gif {"gif"} else {"mp4"}])
            .save_file() {
            let project = self.project.clone();
            let (sender, receiver) = mpsc::channel();
            thread::spawn(move || {
                let result = media::export(project, path, gif);
                let _ = sender.send(result);
            });
            self.export = Some(receiver);
            self.status = "Rendering — please keep the app open".into();
        }
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some((when, _)) = &self.countdown {
            if Instant::now() >= *when {
                if let Some((_, path)) = self.countdown.take() {
                    match Recording::start(&self.capture, path) {
                        Ok(rec) => {
                            self.recording = Some(rec); self.recording_started = Some(Instant::now());
                            self.status = "Recording in progress (stop manually)".into();
                        },
                        Err(e) => self.status = e
                    }
                }
            }
        }
        if let Some(rec) = self.recording.as_mut() {
            if rec.exited().unwrap_or(false) { self.finish(); }
        }
        if let Some(receiver) = self.export.as_ref() {
            match receiver.try_recv() {
                Ok(result) => {
                    self.export = None;
                    self.status = result.map(|_| "Export completed".into()).unwrap_or_else(|e| e);
                },
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.export = None;
                    self.status = "Export worker stopped".into();
                },
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.recording.is_some() || self.countdown.is_some() || self.export.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        ctx.set_visuals(if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("BuildFlow Capture");
                ui.separator();
                if ui.button("New").clicked() {
                    let previous = self.project.clone(); self.project = Project::default();
                    self.select(0); self.remember(previous);
                }
                if ui.button("Open").clicked() { self.open(); }
                if ui.button("Save").clicked() { self.save(); }
                if ui.button("Import video").clicked() { self.import(); }
                if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo")).clicked() {
                    if let Some(previous) = self.undo.pop() {
                        self.redo.push(self.project.clone()); self.project = previous; self.select(0);
                    }
                }
                if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Redo")).clicked() {
                    if let Some(next) = self.redo.pop() {
                        self.undo.push(self.project.clone()); self.project = next; self.select(0);
                    }
                }
                ui.checkbox(&mut self.dark, "Dark");
            });
        });
        egui::TopBottomPanel::bottom("timeline").min_height(125.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Timeline");
                ui.label(format!("{:.1} s", self.project.duration()));
                let before = self.project.clone();
                let index = self.selected;
                let len = self.project.clips.len();
                if ui.add_enabled(index > 0 && index < len, egui::Button::new("← Move")).clicked() {
                    self.project.clips.swap(index, index-1); self.select(index-1);
                }
                if ui.add_enabled(index+1 < len, egui::Button::new("Move →")).clicked() {
                    self.project.clips.swap(index, index+1); self.select(index+1);
                }
                if ui.add_enabled(index < len, egui::Button::new("Remove")).clicked() {
                    self.project.clips.remove(index); self.select(index.min(len.saturating_sub(2)));
                }
                self.remember(before);
            });
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut clicked = None;
                    for (i, clip) in self.project.clips.iter().enumerate() {
                        let title = clip.path.file_name().unwrap_or_default().to_string_lossy();
                        let label = format!("{}\n{:.1}s · {:.1}×", title, clip.output_duration(), clip.speed);
                        let width = (clip.output_duration()*15.0).clamp(100.0, 300.0) as f32;
                        if ui.add_sized([width, 64.0], egui::Button::new(label).selected(self.selected == i)).clicked() {
                            clicked = Some(i);
                        }
                    }
                    if let Some(i) = clicked { self.select(i); }
                });
            });
            ui.label(&self.status);
        });
        egui::SidePanel::left("capture").min_width(240.0).show(ctx, |ui| {
            ui.heading("Capture");
            ui.label(if cfg!(target_os = "macos") {"AVFoundation screen index"}
                else if cfg!(target_os = "windows") {"desktop or title=Window title"}
                else {"X11 display, e.g. :0.0+0,0"});
            ui.add_enabled(self.recording.is_none() && self.countdown.is_none(),
                egui::TextEdit::singleline(&mut self.capture.source));
            ui.label("Audio source (optional)");
            ui.text_edit_singleline(&mut self.capture.microphone);
            ui.horizontal(|ui| {
                ui.label("Size");
                ui.add(egui::DragValue::new(&mut self.capture.width).range(2..=7680).speed(2));
                ui.add(egui::DragValue::new(&mut self.capture.height).range(2..=4320).speed(2));
            });
            ui.add(egui::Slider::new(&mut self.capture.fps, 15..=60).text("FPS"));
            ui.add(egui::Slider::new(&mut self.delay, 0..=10).text("Countdown (s)"));
            if let Some((when, _)) = &self.countdown {
                ui.heading(format!("Starting in {:.1}s", when.saturating_duration_since(Instant::now()).as_secs_f32()));
                if ui.button("Cancel").clicked() { self.countdown = None; self.status = "Cancelled".into(); }
            } else if let Some(started) = self.recording_started {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("● REC {:.1}s", started.elapsed().as_secs_f32()));
                if ui.button("Stop and save").clicked() { self.finish(); }
            } else if ui.button("Start recording").clicked() { self.begin(); }
            ui.separator();
            ui.heading("Export");
            let before = self.project.clone();
            ui.label("Output width / height");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.project.width).range(160..=3840).speed(2));
                ui.add(egui::DragValue::new(&mut self.project.height).range(160..=3840).speed(2));
            });
            ui.horizontal(|ui| {
                if ui.button("Landscape").clicked() { self.project.width=1920; self.project.height=1080; }
                if ui.button("Vertical").clicked() { self.project.width=1080; self.project.height=1920; }
            });
            ui.add(egui::Slider::new(&mut self.project.padding, 0..=72).step_by(2.0).text("Padding"));
            ui.label("Background (hex)");
            ui.text_edit_singleline(&mut self.project.background);
            ui.add(egui::Slider::new(&mut self.project.quality, 12..=35).text("CRF"));
            ui.add(egui::Slider::new(&mut self.project.fps, 15..=60).text("FPS"));
            self.remember(before);
            ui.add_enabled_ui(self.export.is_none() && self.recording.is_none() && self.countdown.is_none(), |ui| {
                if ui.button("Export MP4").clicked() { self.export(false); }
                if ui.button("Export GIF").clicked() { self.export(true); }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Editor");
            let previous = self.project.clone();
            ui.text_edit_singleline(&mut self.project.title);
            let index = self.selected;
            let mut split = None;
            if let Some(clip) = self.project.clips.get_mut(index) {
                ui.separator(); ui.heading(clip.path.file_name().unwrap_or_default().to_string_lossy());
                ui.label(format!("Source: {:.2} seconds", clip.duration));
                if ui.button("Preview source segment in FFplay").clicked() {
                    if let Err(e) = media::preview(clip) { self.status = e; }
                }
                ui.add(egui::Slider::new(&mut clip.start, 0.0..=(clip.end-0.01).max(0.0)).text("Trim in (s)"));
                ui.add(egui::Slider::new(&mut clip.end, (clip.start+0.01).min(clip.duration)..=clip.duration).text("Trim out (s)"));
                ui.add(egui::Slider::new(&mut clip.speed, 0.5..=2.0).text("Speed"));
                ui.add(egui::Slider::new(&mut clip.volume, 0.0..=2.0).text("Volume"));
                ui.add(egui::Slider::new(&mut clip.zoom, 1.0..=4.0).text("Static zoom"));
                ui.add(egui::Slider::new(&mut clip.focus_x, 0.0..=1.0).text("Focus X"));
                ui.add(egui::Slider::new(&mut clip.focus_y, 0.0..=1.0).text("Focus Y"));
                ui.add(egui::Slider::new(&mut self.split_at, clip.start..=clip.end).text("Split position"));
                if ui.button("Split clip").clicked() { split = Some(clip.split(self.split_at)); }
            } else { ui.label("Import a video or record your screen to start editing."); }
            if let Some(result) = split {
                match result {
                    Ok((a,b)) => {
                        self.project.clips[index]=a; self.project.clips.insert(index+1,b); self.select(index+1);
                    },
                    Err(e) => self.status=e
                }
            }
            self.remember(previous);
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native("BuildFlow Capture", eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(Studio::default()))))
}
