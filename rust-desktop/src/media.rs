use crate::model::{Clip, Project};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

fn binary(name: &str) -> String {
    let key = format!("RECORDLY_{}", name.to_uppercase());
    if let Ok(path) = std::env::var(key) { return path; }
    if cfg!(target_os = "macos") {
        for directory in ["/opt/homebrew/bin", "/usr/local/bin"] {
            let path = Path::new(directory).join(name);
            if path.is_file() { return path.to_string_lossy().into_owned(); }
        }
    }
    name.to_string()
}

fn run(program: &str, args: &[String]) -> Result<(), String> {
    let result = Command::new(binary(program)).args(args).stdin(Stdio::null())
        .output().map_err(|e| format!("Could not start {program}: {e}"))?;
    if result.status.success() { Ok(()) }
    else {
        let err = String::from_utf8_lossy(&result.stderr);
        Err(format!("{program}: {}", err.lines().rev().take(8).collect::<Vec<_>>().join("\n")))
    }
}

fn probe(path: &Path, args: &[&str]) -> Result<String, String> {
    let result = Command::new(binary("ffprobe")).args(["-v", "error"]).args(args)
        .arg(path).output().map_err(|e| format!("ffprobe unavailable: {e}"))?;
    if result.status.success() {
        Ok(String::from_utf8_lossy(&result.stdout).trim().into())
    } else { Err(String::from_utf8_lossy(&result.stderr).into()) }
}

pub fn import_clip(path: PathBuf) -> Result<Clip, String> {
    let path = path.canonicalize().map_err(|e| format!("Cannot access media: {e}"))?;
    let video = probe(&path, &["-select_streams", "v:0", "-show_entries",
        "stream=codec_type", "-of", "csv=p=0"])?;
    if video != "video" { return Err("File contains no video stream".into()); }
    let duration: f64 = probe(&path, &["-show_entries", "format=duration",
        "-of", "default=noprint_wrappers=1:nokey=1"])?
        .parse().map_err(|_| "Unknown media duration".to_string())?;
    if !duration.is_finite() || duration <= 0.0 {
        return Err("Invalid media duration".into());
    }
    Ok(Clip::new(path, duration))
}

fn has_audio(path: &Path) -> Result<bool, String> {
    Ok(!probe(path, &["-select_streams", "a:0", "-show_entries",
        "stream=codec_type", "-of", "csv=p=0"])?.is_empty())
}

#[derive(Clone)]
pub struct CaptureSettings {
    pub source: String,
    pub microphone: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self { source: if cfg!(target_os = "windows") { "desktop".into() }
                else if cfg!(target_os = "macos") { "1".into() }
                else { std::env::var("DISPLAY").unwrap_or_else(|_| ":0.0".into()) },
            microphone: String::new(), width: 1920, height: 1080, fps: 30 }
    }
}

pub struct Recording {
    child: Child,
    pub path: PathBuf,
    pub log: PathBuf,
}

impl Recording {
    pub fn start(settings: &CaptureSettings, path: PathBuf) -> Result<Self, String> {
        if path.exists() { return Err("Choose an unused recording filename".into()); }
        if settings.width < 2 || settings.height < 2 || settings.width % 2 != 0 ||
            settings.height % 2 != 0 || settings.width > 7680 || settings.height > 4320 ||
            !(15..=60).contains(&settings.fps) || settings.source.trim().is_empty() {
            return Err("Invalid capture settings".into());
        }
        let fps = settings.fps.to_string();
        let size = format!("{}x{}", settings.width, settings.height);
        let mic = settings.microphone.trim();
        let mut args: Vec<String> = vec!["-hide_banner".into(), "-n".into(),
            "-loglevel".into(), "warning".into()];
        let mut push = |a: &[&str]| args.extend(a.iter().map(|s| s.to_string()));
        if cfg!(target_os = "windows") {
            push(&["-f", "gdigrab", "-framerate", &fps, "-video_size", &size, "-i", &settings.source]);
            if !mic.is_empty() { push(&["-f", "dshow", "-i", &format!("audio={mic}")]); }
        } else if cfg!(target_os = "macos") {
            if !settings.source.chars().all(|c| c.is_ascii_digit()) ||
                (!mic.is_empty() && !mic.chars().all(|c| c.is_ascii_digit())) {
                return Err("macOS requires numeric AVFoundation video and audio device indexes".into());
            }
            let input = format!("{}:{}", settings.source, if mic.is_empty() {"none"} else {mic});
            push(&["-f", "avfoundation", "-framerate", &fps, "-capture_cursor", "1", "-i", &input]);
        } else if cfg!(target_os = "linux") {
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                return Err("Wayland capture is not yet supported. Use X11.".into());
            }
            push(&["-f", "x11grab", "-framerate", &fps, "-video_size", &size, "-i", &settings.source]);
            if !mic.is_empty() { push(&["-f", "pulse", "-i", mic]); }
        } else {
            return Err("Unsupported capture platform".into());
        }
        push(&["-map", "0:v:0"]);
        if !mic.is_empty() {
            if cfg!(target_os = "macos") { push(&["-map", "0:a:0"]); }
            else { push(&["-map", "1:a:0"]); }
            push(&["-c:a", "aac", "-b:a", "128k"]);
        }
        push(&["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-c:v", "libx264",
            "-preset", "ultrafast", "-crf", "23", "-pix_fmt", "yuv420p"]);
        let log = path.with_extension("capture.log");
        let log_file = File::options().write(true).create_new(true).open(&log)
            .map_err(|e| format!("Cannot create log: {e}"))?;
        let child = Command::new(binary("ffmpeg")).args(&args).arg(&path)
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(log_file)
            .spawn().map_err(|e| format!("ffmpeg unavailable: {e}"))?;
        Ok(Self { child, path, log })
    }
    pub fn exited(&mut self) -> Result<bool, String> {
        self.child.try_wait().map(|s| s.is_some()).map_err(|e| e.to_string())
    }
    pub fn stop(&mut self) -> Result<Clip, String> {
        if let Some(mut stdin) = self.child.stdin.take() { let _ = stdin.write_all(b"q\n"); }
        let deadline = Instant::now() + Duration::from_secs(8);
        let status = loop {
            match self.child.try_wait().map_err(|e| e.to_string())? {
                Some(status) => break status,
                None if Instant::now() >= deadline => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    return Err(format!("Recorder did not stop gracefully. See {}", self.log.display()));
                },
                None => std::thread::sleep(Duration::from_millis(100)),
            }
        };
        if !status.success() {
            return Err(format!("Capture failed. See {}", self.log.display()));
        }
        import_clip(self.path.clone())
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if let Some(mut stdin) = self.child.stdin.take() { let _ = stdin.write_all(b"q\n"); }
        for _ in 0..20 {
            if matches!(self.child.try_wait(), Ok(Some(_))) { return; }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn preview(clip: &Clip) -> Result<(), String> {
    let path = clip.path.canonicalize().map_err(|e| format!("Media missing: {e}"))?;
    Command::new(binary("ffplay")).args(["-autoexit", "-ss", &clip.start.to_string(),
        "-t", &(clip.end - clip.start).to_string()]).arg(&path)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("ffplay unavailable: {e}"))?;
    Ok(())
}

fn filters(p: &Project, c: &Clip) -> String {
    let inner_w = p.width - 2*p.padding;
    let inner_h = p.height - 2*p.padding;
    format!("crop=trunc(iw/{z}/2)*2:trunc(ih/{z}/2)*2:(iw-ow)*{x}:(ih-oh)*{y},scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={ow}:{oh}:(ow-iw)/2:(oh-ih)/2:color=0x{bg},setsar=1,setpts=(PTS-STARTPTS)/{speed},fps={fps},format=yuv420p",
        z=c.zoom, x=c.focus_x, y=c.focus_y, w=inner_w, h=inner_h, ow=p.width,
        oh=p.height, bg=p.background, speed=c.speed, fps=p.fps)
}

pub fn export(project: Project, output: PathBuf, gif: bool) -> Result<(), String> {
    project.validate()?;
    if output.exists() {
        return Err("Output already exists. Choose a new filename.".into());
    }
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut manifest = String::new();
    for (i, clip) in project.clips.iter().enumerate() {
        let segment = directory.path().join(format!("segment-{i}.mp4"));
        let source = clip.path.canonicalize().map_err(|e| format!("Cannot access media: {e}"))?;
        let audio = has_audio(&source)?;
        let mut args = vec!["-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-n".into(), "-ss".into(), clip.start.to_string(), "-i".into(),
            source.to_string_lossy().into_owned()];
        if !audio { args.extend(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"].map(String::from)); }
        args.extend(["-map", "0:v:0", "-map", if audio {"0:a:0"} else {"1:a:0"}, "-t"].map(String::from));
        args.push(clip.output_duration().to_string());
        args.extend(["-vf".into(), filters(&project, clip), "-af".into(),
            format!("atempo={},volume={},aresample=48000,apad", clip.speed, clip.volume)]);
        args.extend(["-c:v", "libx264", "-preset", "fast", "-crf"].map(String::from));
        args.push(project.quality.to_string());
        args.extend(["-pix_fmt", "yuv420p", "-c:a", "aac", "-ar", "48000", "-ac", "2"].map(String::from));
        args.push(segment.to_string_lossy().into_owned());
        run("ffmpeg", &args)?;
        manifest.push_str(&format!("file segment-{i}.mp4\n"));
    }
    let list = directory.path().join("concat.txt");
    std::fs::write(&list, manifest).map_err(|e| e.to_string())?;
    let joined = directory.path().join("joined.mp4");
    run("ffmpeg", &vec!["-hide_banner".into(), "-loglevel".into(), "error".into(),
        "-f".into(), "concat".into(), "-safe".into(), "1".into(), "-i".into(),
        list.to_string_lossy().into_owned(), "-c".into(), "copy".into(),
        joined.to_string_lossy().into_owned()])?;
    // Prepare the final artifact beside the output, then persist it without clobbering.
    let parent = output.parent().ok_or("Missing output directory")?;
    let temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    if gif {
        run("ffmpeg", &vec!["-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-y".into(), "-i".into(), joined.to_string_lossy().into_owned(),
            "-vf".into(), "fps=15,scale=960:-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse".into(),
            "-loop".into(), "0".into(), "-f".into(), "gif".into(),
            temp.path().to_string_lossy().into_owned()])?;
    } else { std::fs::copy(&joined, temp.path()).map_err(|e| e.to_string())?; }
    temp.persist_noclobber(&output).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // CI Linux installs FFmpeg. Other platforms can run this with FFmpeg on PATH.
    #[test]
    fn ffmpeg_export_smoke_when_available() {
        if Command::new(binary("ffmpeg")).arg("-version").stdout(Stdio::null())
            .stderr(Stdio::null()).status().map_or(true, |s| !s.success()) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("synthetic.mp4");
        run("ffmpeg", &vec!["-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-f".into(), "lavfi".into(), "-i".into(), "testsrc2=size=320x240:rate=30".into(),
            "-t".into(), "2".into(), "-c:v".into(), "libx264".into(), "-pix_fmt".into(),
            "yuv420p".into(), source.to_string_lossy().into_owned()]).unwrap();
        let mut clip = import_clip(source).unwrap();
        clip.start = 0.25;
        clip.end = 1.75;
        clip.speed = 1.5;
        clip.zoom = 1.25;
        let mut project = Project::default();
        project.width = 320;
        project.height = 240;
        project.clips.push(clip.clone());
        project.clips.push(clip);
        let mp4 = dir.path().join("out.mp4");
        export(project.clone(), mp4.clone(), false).unwrap();
        let c = import_clip(mp4).unwrap();
        assert!((c.duration - 2.0).abs() < 0.2);
        let gif = dir.path().join("out.gif");
        export(project, gif.clone(), true).unwrap();
        assert!(std::fs::metadata(gif).unwrap().len() > 0);
    }
}
