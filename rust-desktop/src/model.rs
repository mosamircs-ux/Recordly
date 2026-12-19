use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Clip {
    pub path: PathBuf,
    pub duration: f64,
    pub start: f64,
    pub end: f64,
    pub speed: f64,
    pub zoom: f64,
    pub focus_x: f64,
    pub focus_y: f64,
    pub volume: f64,
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            path: PathBuf::new(), duration: 0.0, start: 0.0, end: 0.0,
            speed: 1.0, zoom: 1.0, focus_x: 0.5, focus_y: 0.5, volume: 1.0,
        }
    }
}

impl Clip {
    pub fn new(path: PathBuf, duration: f64) -> Self {
        Self { path, duration, end: duration, ..Self::default() }
    }
    pub fn validate(&self) -> Result<(), String> {
        let fields = [self.duration, self.start, self.end, self.speed, self.zoom,
            self.focus_x, self.focus_y, self.volume];
        if fields.iter().any(|x| !x.is_finite()) ||
            self.duration < 0.01 || self.start < 0.0 || self.end > self.duration ||
            self.end - self.start < 0.01 || !(0.5..=2.0).contains(&self.speed) ||
            !(1.0..=4.0).contains(&self.zoom) || !(0.0..=1.0).contains(&self.focus_x) ||
            !(0.0..=1.0).contains(&self.focus_y) || !(0.0..=2.0).contains(&self.volume) {
            return Err("Invalid clip duration or effects".into());
        }
        if !self.path.is_file() { return Err(format!("Media missing: {}", self.path.display())); }
        Ok(())
    }
    pub fn output_duration(&self) -> f64 { (self.end - self.start) / self.speed }
    pub fn split(&self, at: f64) -> Result<(Self, Self), String> {
        if !at.is_finite() || at <= self.start || at >= self.end {
            return Err("Split must be inside clip".into());
        }
        let mut left = self.clone();
        let mut right = self.clone();
        left.end = at;
        right.start = at;
        Ok((left, right))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Project {
    pub version: u32,
    pub title: String,
    pub clips: Vec<Clip>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub padding: u32,
    pub background: String,
    pub quality: u32,
}

impl Default for Project {
    fn default() -> Self {
        Self { version: 1, title: "Untitled project".into(), clips: vec![],
            width: 1920, height: 1080, fps: 30, padding: 32,
            background: "172033".into(), quality: 23 }
    }
}

impl Project {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.width < 160 || self.height < 160 ||
            self.width > 3840 || self.height > 3840 || self.width % 2 != 0 ||
            self.height % 2 != 0 || !(15..=60).contains(&self.fps) ||
            self.padding % 2 != 0 || self.padding.saturating_mul(2) >= self.width.min(self.height) - 2 ||
            self.background.len() != 6 || !self.background.chars().all(|c| c.is_ascii_hexdigit()) ||
            !(12..=35).contains(&self.quality) || self.clips.is_empty() {
            return Err("Invalid project configuration or empty timeline".into());
        }
        for clip in &self.clips { clip.validate()?; }
        Ok(())
    }
    pub fn duration(&self) -> f64 {
        self.clips.iter().map(Clip::output_duration).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_preserves_timeline_duration_and_effects() {
        let mut clip = Clip::new("demo.mp4".into(), 10.0);
        clip.speed = 2.0;
        clip.zoom = 1.5;
        let (a, b) = clip.split(4.0).unwrap();
        assert_eq!(a.end, b.start);
        assert_eq!(a.output_duration() + b.output_duration(), 5.0);
        assert_eq!(b.zoom, 1.5);
        assert!(clip.split(0.0).is_err());
        assert!(clip.split(f64::NAN).is_err());
    }

    #[test]
    fn project_roundtrip() {
        let mut p = Project::default();
        p.clips.push(Clip::new("clip.mp4".into(), 4.0));
        let data = serde_json::to_string(&p).unwrap();
        assert_eq!(p, serde_json::from_str(&data).unwrap());
    }
}
