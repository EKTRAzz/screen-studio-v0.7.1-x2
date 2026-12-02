//! MVP UI and capture supervisor. Recording and audio streams live off the UI thread.
use studio_core::advanced::VideoOptions;
use studio_core::performance::{Governor, Mode};
use crate::controls::{Controls, Command};
use studio_core::media::Codec;
use studio_core::audio::{Effects, EqBand, Processor, WavWriter, append_pcm16, limit_stereo, peak_db, drain_audio};
use studio_core::hardware::{CapturePreference, pack_bottom_up_bgra};
use windows_capture::dxgi_duplication_api::{DxgiDuplicationApi, DxgiDuplicationFormat, Error as DxgiError};
use slint::{ComponentHandle, SharedPixelBuffer, Rgba8Pixel, Timer, TimerMode};
use std::{cell::RefCell, collections::VecDeque, error::Error, path::{Path, PathBuf}, rc::Rc,
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI32, Ordering}, mpsc::{self, SyncSender, Sender}},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows_capture::{capture::{Context, GraphicsCaptureApiHandler},
    encoder::{AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder, VideoSettingsSubType},
    frame::Frame, graphics_capture_api::InternalCaptureControl, monitor::Monitor,
    settings::{ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings}};

slint::slint! { import { Button, CheckBox, LineEdit, ComboBox, Slider } from "std-widgets.slint";
    export component StudioWindow inherits Window {
        title: "Screen Studio";
        preferred-width: 1000px; preferred-height: 800px; min-width: 900px; min-height: 720px;
        background: root.eco-glass ? #101722 : @linear-gradient(125deg, #101d31, #101722 55%, #263449);
        in-out property <bool> professional: false;
        in-out property <int> performance-choice: 0;
        in-out property <bool> eco-glass: false;
        in-out property <bool> tray-available: false;
        in-out property <string> performance-info: "Auto · ready";
        in-out property <string> shell-info: "Shell controls initializing";
        in-out property <int> capture-choice: 0;
        in-out property <int> codec-choice: 0;
        in-out property <int> remux-choice: 0;
        in-out property <int> fps-choice: 1;
        in-out property <float> bitrate-mbps: 15;
        in-out property <string> gpu-info: "GPU detection pending";
        in-out property <string> active-capture: "Primary display";
        in-out property <bool> desktop-audio: true;
        in-out property <bool> microphone: false;
        in-out property <string> process-pid: "";
        in-out property <bool> stems: false;
        in-out property <bool> gate: false;
        in-out property <bool> denoise: false;
        in-out property <bool> compressor: false;
        in-out property <bool> limiter: true;
        in-out property <float> mic-gain: 0;
        in-out property <float> eq-gain: 0;
        in-out property <float> output-gain: 0;
        in-out property <string> audio-level: "Audio idle";
        in-out property <string> output-dir;
        in-out property <bool> busy: false;
        in-out property <bool> recording: false;
        in-out property <bool> stopping: false;
        in-out property <string> status: "Ready • primary display";
        in-out property <string> elapsed: "00:00";
        in-out property <bool> has-preview: false;
        in-out property <image> preview;
        callback start(); callback stop(); callback hide-to-tray();
        VerticalLayout { padding: 22px; spacing: 14px;
            HorizontalLayout { height: 50px; spacing: 12px;
                VerticalLayout { spacing: 2px;
                    Text { text: "Screen Studio"; font-size: 25px; font-weight: 700; color: #f5f8ff; }
                    Text { text: "NATIVE CAPTURE  /  WINDOWS"; font-size: 10px; color: #a2b4d3; }
                }
                Rectangle { horizontal-stretch: 1; }
                Button { text: "Tray"; enabled: root.tray-available; clicked => { root.hide-to-tray(); } }
                Button { text: root.professional ? "Minimal" : "Professional"; clicked => { root.professional = !root.professional; } }
            }
            HorizontalLayout { spacing: 14px; vertical-stretch: 1;
                Rectangle { background: #182639a0; border-width: 1px; border-color: #4b6380; border-radius: 18px; horizontal-stretch: 1;
                    VerticalLayout { padding: 12px; spacing: 8px;
                        HorizontalLayout { height: 26px; Text { text: "LIVE PREVIEW"; color: #9fb4d5; font-size: 11px; } Rectangle { horizontal-stretch: 1; } Text { text: root.active-capture; color: #a2b4d3; font-size: 12px; } }
                        Rectangle { background: #080e19; border-radius: 12px; clip: true; vertical-stretch: 1;
                            Image { source: root.preview; image-fit: contain; width: parent.width; height: parent.height; visible: root.has-preview; }
                            Text { visible: !root.has-preview; text: "Preview disabled or waiting for capture"; color: #8295b6; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                        }
                        HorizontalLayout { height: 28px; Text { text: root.recording ? "●  RECORDING" : "○  STANDBY"; color: root.recording ? #ff6476 : #8da0bd; font-weight: 600; } Rectangle { horizontal-stretch: 1; } Text { text: root.elapsed; color: #edf3ff; font-size: 18px; } }
                    }
                }
                if root.professional: Rectangle { width: 245px; background: #26354bb0; border-radius: 18px; border-width: 1px; border-color: #536881;
                    VerticalLayout { padding: 16px; spacing: 14px;
                        Text { text: "Recording details"; font-size: 19px; color: #f0f5ff; font-weight: 600; }
                        Text { text: "Source\n" + root.active-capture; color: #c6d4eb; }
                        Text { text: "Video\nNative resolution • SDR 8-bit\nWindows-managed encoding"; color: #c6d4eb; wrap: word-wrap; }
                        Text { text: "Audio\nAAC • 48 kHz stereo\nMixed track + optional WAV stems"; color: #c6d4eb; }
                        Text { text: "Container\nMP4 • Windows encoder"; color: #c6d4eb; }
                        Rectangle { vertical-stretch: 1; }
                        Text { text: root.gpu-info; wrap: word-wrap; color: #a2b4d3; font-size: 12px; }
                    }
                }
            }
            Rectangle { height: root.professional ? 345px : 170px; background: #213045b0; border-color: #526882; border-width: 1px; border-radius: 16px;
                VerticalLayout { padding: 12px; spacing: 8px;
                    HorizontalLayout { spacing: 12px;
                        Text { text: "AUDIO"; color: #a2b4d3; font-size: 12px; vertical-alignment: center; }
                        CheckBox { text: "System audio"; checked <=> root.desktop-audio; enabled: !root.busy; }
                        CheckBox { text: "Microphone"; checked <=> root.microphone; enabled: !root.busy; }
                        CheckBox { text: "Separate WAVs"; checked <=> root.stems; enabled: !root.busy; }
                        Rectangle { horizontal-stretch: 1; }
                    }
                    Text { text: root.audio-level; color: rgb(126, 230, 187); font-size: 12px; }
                    if root.professional: HorizontalLayout { spacing: 8px;
                        Text { text: "APP PID (disable system audio)"; color: #a2b4d3; vertical-alignment: center; font-size: 12px; }
                        LineEdit { text <=> root.process-pid; enabled: !root.busy; horizontal-stretch: 1; }
                        CheckBox { text: "Denoise"; checked <=> root.denoise; enabled: !root.busy; }
                        CheckBox { text: "Mic gate"; checked <=> root.gate; enabled: !root.busy; }
                        CheckBox { text: "Mic compressor"; checked <=> root.compressor; enabled: !root.busy; }
                        CheckBox { text: "Limiter"; checked <=> root.limiter; enabled: !root.busy; }
                    }
                    if root.professional: HorizontalLayout { spacing: 8px;
                        Text { text: "Mic gain"; color: #c6d4eb; vertical-alignment: center; }
                        Slider { minimum: -24; maximum: 12; value <=> root.mic-gain; enabled: !root.busy; }
                        Text { text: round(root.mic-gain) + " dB"; color: #c6d4eb; vertical-alignment: center; }
                        Text { text: "Voice EQ 2.5 kHz"; color: #c6d4eb; vertical-alignment: center; }
                        Slider { minimum: -12; maximum: 12; value <=> root.eq-gain; enabled: !root.busy; }
                        Text { text: round(root.eq-gain) + " dB"; color: #c6d4eb; vertical-alignment: center; }
                        Text { text: "System/app gain"; color: #c6d4eb; vertical-alignment: center; }
                        Slider { minimum: -24; maximum: 12; value <=> root.output-gain; enabled: !root.busy; }
                        Text { text: round(root.output-gain) + " dB"; color: #c6d4eb; vertical-alignment: center; }
                    }
                    HorizontalLayout { spacing: 10px;
                        Text { text: "CAPTURE"; color: #a2b4d3; font-size: 12px; vertical-alignment: center; }
                        ComboBox { model: ["Auto (WGC preferred)", "Windows Graphics Capture", "DXGI Desktop Duplication"]; current-index <=> root.capture-choice; enabled: !root.busy; horizontal-stretch: 1; }
                    }
                    if root.professional: HorizontalLayout { spacing: 8px;
                        Text { text: "AFTER SAVE"; color: #a2b4d3; vertical-alignment: center; }
                        ComboBox { model: ["Keep MP4 only", "Copy to MKV (FFmpeg)", "Copy to MOV (FFmpeg)"]; current-index <=> root.remux-choice; enabled: !root.busy; horizontal-stretch: 1; }
                    }
                    if root.professional: HorizontalLayout { spacing: 8px;
                        Text { text: "VIDEO"; color: #a2b4d3; vertical-alignment: center; }
                        ComboBox { model: ["H.264", "HEVC (if supported)"]; current-index <=> root.codec-choice; enabled: !root.busy; horizontal-stretch: 1; }
                        ComboBox { model: ["30 FPS", "60 FPS", "120 FPS"]; current-index <=> root.fps-choice; enabled: !root.busy; }
                        Text { text: "Bitrate"; color: #c6d4eb; vertical-alignment: center; }
                        Slider { minimum: 1; maximum: 200; value <=> root.bitrate-mbps; enabled: !root.busy; }
                        Text { text: round(root.bitrate-mbps) + " Mbps"; color: #c6d4eb; vertical-alignment: center; }
                    }
                    HorizontalLayout { spacing: 10px;
                        Text { text: "SAVE TO"; color: #a2b4d3; font-size: 12px; vertical-alignment: center; }
                        LineEdit { text <=> root.output-dir; enabled: !root.busy; horizontal-stretch: 1; }
                    }
                }
            }
            HorizontalLayout { height: 34px; spacing: 10px;
                Text { text: "PERFORMANCE"; color: #a2b4d3; font-size: 12px; vertical-alignment: center; }
                ComboBox { model: ["Auto", "High", "Balanced", "Eco", "Preview off"]; current-index <=> root.performance-choice; }
                Text { text: root.performance-info; color: #c6d4eb; vertical-alignment: center; horizontal-stretch: 1; }
            }
            Text { text: root.shell-info; color: #a2b4d3; font-size: 11px; }
            HorizontalLayout { height: 50px; spacing: 14px;
                Rectangle { horizontal-stretch: 1; Text { text: root.status; color: #cbd9ec; wrap: word-wrap; width: parent.width; vertical-alignment: center; height: parent.height; font-size: 12px; } }
                Button { text: "●  Start recording"; enabled: !root.busy; clicked => { root.start(); } }
                Button { text: "■  Stop & save"; enabled: root.busy && !root.stopping; clicked => { root.stop(); } }
            }
        }
    }
}

type AnyError = Box<dyn Error + Send + Sync>;
type Res<T> = Result<T, AnyError>;
const RATE: u32 = 48_000;
const MAX_QUEUE: usize = RATE as usize; // stereo frames, one second
const AUDIO_BATCH_MAX: u64 = 4800;
const AUDIO_BACKLOG_MAX: usize = RATE as usize * 120 / 1000;
#[derive(Default)]
struct AudioQueue { frames: VecDeque<[f32; 2]>, dropped: u64, missing: u64, stale: u64 }
type Queue = Arc<Mutex<AudioQueue>>;
struct Preview { width: u32, height: u32, pixels: Vec<u8> }
enum Event { Performance(String, bool, bool), Started(&'static str), AudioLevel(String), Saved(PathBuf), SavedWithNote(PathBuf, String), Failed(String) }
struct AudioOptions { pid: String, stems: bool, denoise: bool, mic: Effects, output: Effects, limiter: bool }
struct Track { label: &'static str, queue: Queue, dsp: Processor, stem: Option<WavWriter<std::io::BufWriter<std::fs::File>>>, denoise: Option<Box<nnnoiseless::DenoiseState<'static>>>, peak: f32 }
fn stem_path(base: &Path, label: &str) -> PathBuf { base.with_extension(format!("{label}.wav")) }
fn remove_partial_artifacts(partial: &Path, labels: &[&str], stems: bool) {
    if stems {
        for label in labels {
            let _ = std::fs::remove_file(stem_path(partial, label));
        }
    }
    let _ = std::fs::remove_file(partial);
}
fn track(label: &'static str, queue: Queue, effects: Effects, stems: bool, denoise: bool, partial: &Path) -> Res<Track> {
    let stem = if stems { Some(WavWriter::new(std::io::BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(stem_path(partial,label))?))?) } else { None };
    Ok(Track { label, queue, dsp: Processor::new(effects)?, stem, denoise: if denoise { Some(nnnoiseless::DenoiseState::new()) } else { None }, peak: 0.0 })
}
// COM lives entirely on each WASAPI worker thread. Process loopback replaces system loopback.
#[derive(Clone, Copy)]
enum AudioSource { SystemLoopback, Microphone, Process(u32) }
struct AudioWorker { stop: Arc<AtomicBool>, thread: Option<std::thread::JoinHandle<()>> }
impl Drop for AudioWorker {
    fn drop(&mut self) { self.stop.store(true, Ordering::Release); if let Some(t)=self.thread.take() { let _=t.join(); } }
}
fn audio_worker(source: AudioSource, queue: Queue, error: Arc<Mutex<Option<String>>>) -> Res<AudioWorker> {
    let stop=Arc::new(AtomicBool::new(false)); let flag=stop.clone();
    let (ready,rx)=mpsc::sync_channel::<Result<(),String>>(1);
    let thread=std::thread::spawn(move || {
        let result=(|| -> Res<()> {
            use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WasapiError, WaveFormat};
            wasapi::initialize_mta().ok()?;
            if flag.load(Ordering::Acquire) { return Ok(()); }
            let (mut client, buffer_duration_hns) = match source {
                AudioSource::SystemLoopback => {
                    let enumerator = DeviceEnumerator::new()?;
                    let device = enumerator.get_default_device(Direction::Render)?;
                    let client = device.get_iaudioclient()?;
                    let buffer = client.get_device_period().map(|(def, _)| def.max(200_000)).unwrap_or(200_000);
                    (client, buffer)
                }
                AudioSource::Microphone => {
                    let enumerator = DeviceEnumerator::new()?;
                    let device = enumerator.get_default_device(Direction::Capture)?;
                    let client = device.get_iaudioclient()?;
                    let buffer = client.get_device_period().map(|(def, _)| def.max(200_000)).unwrap_or(200_000);
                    (client, buffer)
                }
                AudioSource::Process(pid) => (AudioClient::new_application_loopback_client(pid, true)?, 200_000),
            };
            if flag.load(Ordering::Acquire) { return Ok(()); }
            let format=WaveFormat::new(32,32,SampleType::Float,RATE as usize,2,None);
            client.initialize_client(&format,Direction::Capture,StreamMode::EventsShared{autoconvert:true,buffer_duration_hns},None)?;
            if flag.load(Ordering::Acquire) { return Ok(()); }
            let event=client.set_get_eventhandle()?;
            let capture=client.get_audiocaptureclient()?;
            if flag.load(Ordering::Acquire) { return Ok(()); }
            client.start_stream()?;
            if flag.load(Ordering::Acquire) || ready.send(Ok(())).is_err() { let _=client.stop_stream(); return Ok(()); }
            let mut raw=VecDeque::new(); let mut samples=Vec::new();
            while !flag.load(Ordering::Acquire) {
                match event.wait_for_event(100) {
                    Ok(()) => {}
                    Err(WasapiError::EventTimeout) => {}
                    Err(e) => { let _=client.stop_stream(); return Err(e.into()); }
                }
                loop {
                    if flag.load(Ordering::Acquire) { break; }
                    let Some(packet_frames) = capture.get_next_packet_size()? else { break; };
                    if packet_frames == 0 { break; }
                    let prev_len = raw.len();
                    capture.read_from_device_to_deque(&mut raw)?;
                    let added = raw.len().saturating_sub(prev_len);
                    if !raw.len().is_multiple_of(8) { let _=client.stop_stream(); return Err("Unaligned WASAPI audio packet".into()); }
                    if added == 0 { break; }
                    samples.clear();
                    samples.reserve(raw.len() / 4);
                    for chunk in raw.make_contiguous().chunks_exact(4) {
                        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                    }
                    raw.clear();
                    push_audio(&queue,&samples,2,|x|x);
                }
            }
            let _=client.stop_stream(); Ok(())
        })();
        if let Err(e)=result { let msg=e.to_string(); let _=ready.try_send(Err(msg.clone())); if let Ok(mut v)=error.lock(){ *v=Some(msg); } }
    });
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(())) => Ok(AudioWorker{stop,thread:Some(thread)}),
        Ok(Err(e)) => { stop.store(true,Ordering::Release); let _=thread.join(); Err(e.into()) },
        Err(e) => {
            drop(rx);
            stop.store(true,Ordering::Release);
            for _ in 0..20 {
                if thread.is_finished() {
                    let _ = thread.join();
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(format!("Audio capture startup: {e}").into())
        }
    }
}

fn push_audio<T: Copy>(queue: &Queue, data: &[T], channels: usize, convert: impl Fn(T) -> f32) {
    if channels == 0 { return; }
    if let Ok(mut q) = queue.lock() {
        for samples in data.chunks_exact(channels) {
            if q.frames.len() == MAX_QUEUE { q.frames.pop_front(); q.dropped += 1; }
            let frame = match channels {
                1 => {
                    let s = convert(samples[0]);
                    [s, s]
                }
                2 => [convert(samples[0]), convert(samples[1])],
                _ => {
                    let (mut l_sum, mut l_n, mut r_sum, mut r_n) = (0.0f32, 0usize, 0.0f32, 0usize);
                    for (ch, &sample) in samples.iter().enumerate() {
                        if ch.is_multiple_of(2) {
                            l_sum += convert(sample);
                            l_n += 1;
                        } else {
                            r_sum += convert(sample);
                            r_n += 1;
                        }
                    }
                    [l_sum / l_n as f32, r_sum / r_n as f32]
                }
            };
            q.frames.push_back(frame);
        }
    }
}
#[derive(Default)]
struct PreviewPolicy { mode: AtomicI32, hidden: AtomicBool }
struct Flags { policy: Arc<PreviewPolicy>, width: u32, height: u32, output: PathBuf, audio: bool, video: VideoOptions,
    tracks: Vec<Track>, limiter: bool, preview: SyncSender<Preview>, events: Sender<Event> }
struct Capture { flags: Flags, encoder: Option<VideoEncoder>, first: Option<Instant>,
    governor: Governor, last_profile: Option<studio_core::performance::Profile>, last_preview: Instant, last_meter: Instant, audio_sent: u64, frames: u64 }
impl Capture {
    fn pump_audio(&mut self, flush: bool) -> Res<()> {
        if !self.flags.audio { return Ok(()); }
        let Some(start) = self.first else { return Ok(()); };
        let wanted = (start.elapsed().as_nanos() * RATE as u128 / 1_000_000_000) as u64;
        // Allow up to 40ms for the device callbacks during steady capture; flush completely on finalize.
        let goal = if flush { wanted } else { wanted.saturating_sub(1920) / 480 * 480 };
        while self.audio_sent < goal {
            let total_remaining = (goal - self.audio_sent) as usize;
            let n = total_remaining.min(AUDIO_BATCH_MAX as usize);
            let remaining_after_batch = total_remaining - n;
            let max_backlog = remaining_after_batch + AUDIO_BACKLOG_MAX;
            let mut mixed = vec![[0.0f32; 2]; n];
            let gain = if self.flags.tracks.len() > 1 { 0.5 } else { 1.0 };
            for t in &mut self.flags.tracks {
                // Release the callback queue lock before DSP and disk writes.
                let mut frames = vec![[0.0; 2]; n];
                {
                    let mut q = t.queue.lock().map_err(|_| "Audio queue poisoned")?;
                    let (stale, missing) = drain_audio(&mut q.frames, &mut frames, max_backlog);
                    q.stale = q.stale.saturating_add(stale as u64);
                    q.missing = q.missing.saturating_add(missing as u64);
                }
                // RNNoise is mono 48 kHz, 480 samples per call; zero-pad any <480 flush tail.
                if let Some(d) = &mut t.denoise {
                    let mut input = [0.0f32; 480];
                    let mut output = [0.0f32; 480];
                    for chunk in frames.chunks_mut(480) {
                        input.fill(0.0);
                        for (i, f) in chunk.iter().enumerate() {
                            let x = (f[0] + f[1]) * 0.5;
                            input[i] = if x.is_finite() { x.clamp(-1.0, 1.0) * 32767.0 } else { 0.0 };
                        }
                        d.process_frame(&mut output, &input);
                        for (i, f) in chunk.iter_mut().enumerate() {
                            *f = [output[i] / 32768.0; 2];
                        }
                    }
                }
                let mut stem = Vec::with_capacity(if t.stem.is_some() { n * 4 } else { 0 });
                for (dst, src) in mixed.iter_mut().zip(frames) {
                    let f = t.dsp.tick(src);
                    t.peak = t.peak.max(f[0].abs()).max(f[1].abs());
                    if t.stem.is_some() { append_pcm16(&mut stem, f); }
                    dst[0] += f[0] * gain;
                    dst[1] += f[1] * gain;
                }
                if let Some(w) = &mut t.stem { w.write_pcm(&stem)?; }
            }
            let mut bytes = Vec::with_capacity(n * 4);
            for f in mixed {
                append_pcm16(&mut bytes, if self.flags.limiter { limit_stereo(f, 0.8912509) } else { f });
            }
            self.encoder.as_mut().ok_or("Encoder closed")?.send_audio_buffer(&bytes, 0)?;
            self.audio_sent += n as u64;
        }
        if self.last_meter.elapsed() >= Duration::from_millis(150) {
            self.last_meter = Instant::now();
            let message = self.flags.tracks.iter_mut().map(|t| {
                let p = t.peak;
                t.peak = 0.0;
                format!("{}: {:.1} dBFS", t.label, peak_db(p))
            }).collect::<Vec<_>>().join("   |   ");
            let _ = self.flags.events.send(Event::AudioLevel(message));
        }
        Ok(())
    }
    fn finalize_capture(&mut self) -> (u64, Option<String>) {
        let mut errors = Vec::new();
        if self.frames > 0 {
            match self.pump_audio(true) {
                Ok(()) => {}
                Err(e) => errors.push(e.to_string()),
            }
        }
        if let Some(enc) = self.encoder.take() {
            match enc.finish() {
                Err(e) if self.frames > 0 => errors.push(e.to_string()),
                _ => {}
            }
        }
        for t in &mut self.flags.tracks {
            if let Ok(q) = t.queue.lock() {
                tracing::info!(source = t.label, overflow_frames = q.dropped, stale_frames = q.stale, silence_frames = q.missing, "Audio queue summary (not measured A/V sync)");
            }
            if let Some(w) = t.stem.take() {
                match w.finish() {
                    Ok(writer) if self.frames > 0 => {
                        if let Err(e) = writer.get_ref().sync_all() {
                            errors.push(e.to_string());
                        }
                    }
                    Ok(_) => {}
                    Err(e) if self.frames > 0 => errors.push(e.to_string()),
                    Err(_) => {}
                }
            }
        }
        let err = if errors.is_empty() { None } else { Some(errors.join("; ")) };
        (self.frames, err)
    }
}
impl GraphicsCaptureApiHandler for Capture {
    type Flags = Flags;
    type Error = AnyError;
    fn new(ctx: Context<Flags>) -> Res<Self> {
        Self::from_flags(ctx.flags)
    }
    fn on_frame_arrived(&mut self, frame: &mut Frame, _: InternalCaptureControl) -> Res<()> {
        let work = Instant::now();
        self.begin_frame()?;
        self.encoder.as_mut().ok_or("Encoder closed")?.send_frame(frame)?;
        self.frames += 1;
        self.pump_audio(false)?;
        if self.frames == 1 { let _ = self.flags.events.send(Event::Started("WGC")); }
        self.governor.observe(work.elapsed(), self.flags.video.fps);
        if let Some(max_width) = self.preview_due() {
            if let Ok(mut b) = frame.buffer() {
                let w = b.width(); let h = b.height(); let stride = b.row_pitch() as usize;
                publish_bgra_preview(&self.flags.preview, b.as_raw_buffer(), w, h, stride, false, max_width);
            }
        }
        Ok(())
    }
}
impl Capture {
    fn from_flags(f: Flags) -> Res<Self> {
        let enc = VideoEncoder::new(VideoSettingsBuilder::new(f.width, f.height)
            .sub_type(match f.video.codec { Codec::H264 => VideoSettingsSubType::H264, Codec::Hevc => VideoSettingsSubType::HEVC, Codec::Av1 => return Err("AV1 backend not implemented".into()) }).frame_rate(f.video.fps).bitrate(f.video.bitrate_bps),
            AudioSettingsBuilder::new().sample_rate(RATE).channel_count(2).bit_per_sample(16).disabled(!f.audio), ContainerSettingsBuilder::default(), &f.output)?;
        Ok(Self { flags: f, encoder: Some(enc), first: None, governor: Governor::default(), last_profile: None, last_preview: Instant::now() - Duration::from_secs(1), last_meter: Instant::now(), audio_sent: 0, frames: 0 })
    }
    fn preview_due(&mut self) -> Option<u32> {
        let profile = self.governor.effective(Mode::from_index(self.flags.policy.mode.load(Ordering::Relaxed)), self.flags.policy.hidden.load(Ordering::Relaxed));
        if self.last_profile != Some(profile) {
            use studio_core::performance::Profile;
            let _ = self.flags.events.send(Event::Performance(profile.label().into(), matches!(profile, Profile::Eco | Profile::Off), profile == Profile::Off));
            self.last_profile = Some(profile);
        }
        let (interval, width) = profile.preview()?;
        if self.last_preview.elapsed() < interval { return None; }
        self.last_preview = Instant::now();
        Some(width)
    }
    fn begin_frame(&mut self) -> Res<()> {
        if self.first.is_none() {
            for t in &self.flags.tracks { *t.queue.lock().map_err(|_| "Audio queue poisoned")? = AudioQueue::default(); }
            self.first = Some(Instant::now());
        }
        Ok(())
    }
}

fn publish_bgra_preview(tx: &SyncSender<Preview>, raw: &[u8], w: u32, h: u32, stride: usize, bottom_up: bool, max_width: u32) {
    if w == 0 || h == 0 { return; }
    let pw = w.min(max_width); let ph = ((h as u64 * pw as u64 / w as u64) as u32).max(1);
    let mut pixels = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph { for x in 0..pw {
        let sy = y as usize * h as usize / ph as usize;
        let sy = if bottom_up { h as usize - 1 - sy } else { sy };
        let i = sy * stride + (x as usize * w as usize / pw as usize) * 4;
        if let Some(p) = raw.get(i..i+4) { pixels.extend_from_slice(&[p[2],p[1],p[0],255]); } else { pixels.extend_from_slice(&[0,0,0,255]); }
    } }
    let _ = tx.try_send(Preview { width: pw, height: ph, pixels });
}

struct CaptureOutcome {
    frames: u64,
    reason: Option<String>,
}

/// Compatibility path: uses CPU-mapped BGRA, not a zero-copy GPU encode path.
fn record_dxgi(monitor: Monitor, flags: Flags, stop: &AtomicBool, audio_error: &Mutex<Option<String>>) -> Res<CaptureOutcome> {
    let mut duplication = DxgiDuplicationApi::new_options(monitor, &[DxgiDuplicationFormat::Bgra8])?;
    if duplication.width() != flags.width || duplication.height() != flags.height || duplication.format() != DxgiDuplicationFormat::Bgra8 || duplication.duplication_desc().Rotation.0 != 1 {
        return Err("DXGI geometry/rotation/format incompatible; use WGC for this display".into());
    }
    let mut capture = Capture::from_flags(flags)?;
    let mut packed = Vec::new();
    let opened = Instant::now();
    let interval = Duration::from_nanos(1_000_000_000 / capture.flags.video.fps as u64);
    let mut next_deadline: Option<Instant> = None;
    let mut reason: Option<String> = None;
    while !stop.load(Ordering::Acquire) {
        match audio_error.lock() {
            Ok(mut guard) => {
                if let Some(e) = guard.take() {
                    reason = Some(format!("Audio device failed: {e}"));
                    break;
                }
            }
            Err(_) => {
                reason = Some("Audio error lock poisoned".into());
                break;
            }
        }
        if let Some(deadline) = next_deadline {
            let now = Instant::now();
            if now < deadline {
                std::thread::sleep(deadline - now);
            }
        }
        if stop.load(Ordering::Acquire) { break; }
        match duplication.acquire_next_frame(if packed.is_empty() { 16 } else { 1 }) {
            Ok(mut frame) => {
                if frame.width() != capture.flags.width || frame.height() != capture.flags.height || frame.format() != DxgiDuplicationFormat::Bgra8 {
                    reason = Some("Display changed; restart recording".into());
                    break;
                }
                let mut b = match frame.buffer() {
                    Ok(b) => b,
                    Err(e) => { reason = Some(format!("DXGI buffer mapping failed: {e}")); break; }
                };
                let stride = b.row_pitch() as usize;
                if let Err(e) = pack_bottom_up_bgra(b.as_raw_buffer(), capture.flags.width, capture.flags.height, stride, &mut packed) {
                    reason = Some(format!("DXGI frame pack failed: {e}"));
                    break;
                }
            }
            Err(DxgiError::Timeout) => { /* unchanged desktop: reuse last image */ }
            Err(e) => { reason = Some(format!("DXGI capture ended: {e}; restart recording")); break; }
        }
        if packed.is_empty() {
            if opened.elapsed() > Duration::from_secs(10) { reason = Some("No DXGI frames arrived".into()); break; }
            continue;
        }
        let work = Instant::now();
        if let Err(e) = capture.begin_frame() { reason = Some(e.to_string()); break; }
        let timestamp = match capture.first.ok_or("Missing capture clock") {
            Ok(first) => match i64::try_from(first.elapsed().as_nanos() / 100) {
                Ok(ts) => ts,
                Err(_) => { reason = Some("Recording duration overflow".into()); break; }
            },
            Err(e) => { reason = Some(e.into()); break; }
        };
        let send_res = match capture.encoder.as_mut() {
            Some(enc) => enc.send_frame_buffer(&packed, timestamp),
            None => { reason = Some("Encoder closed".into()); break; }
        };
        if let Err(e) = send_res { reason = Some(format!("Video encode failed: {e}")); break; }
        let now = Instant::now();
        next_deadline = Some(match next_deadline {
            Some(prev) => {
                let next = prev + interval;
                if next + interval < now { now + interval } else { next }
            }
            None => now + interval,
        });
        capture.frames += 1;
        if let Err(e) = capture.pump_audio(false) { reason = Some(format!("Audio processing failed: {e}")); break; }
        if capture.frames == 1 { let _ = capture.flags.events.send(Event::Started("DXGI")); }
        capture.governor.observe(work.elapsed(), capture.flags.video.fps);
        if let Some(max_width) = capture.preview_due() {
            publish_bgra_preview(&capture.flags.preview, &packed, capture.flags.width, capture.flags.height, capture.flags.width as usize * 4, true, max_width);
        }
    }
    let (frames, fin_err) = capture.finalize_capture();
    let final_reason = reason.or(fin_err).or_else(|| (frames == 0).then(|| "No DXGI frames captured".to_string()));
    Ok(CaptureOutcome { frames, reason: final_reason })
}

fn output_path(dir: &Path) -> Res<PathBuf> {
    if dir.as_os_str().is_empty() { return Err("Choose an output folder".into()); }
    std::fs::create_dir_all(dir)?;
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = dir.join(format!("screen-{}-{unique}.mp4", std::process::id()));
    if path.exists() { return Err("Output file already exists".into()); }
    Ok(path)
}
fn record(dir: PathBuf, desktop: bool, mic: bool, options: AudioOptions, choice: i32, video: VideoOptions, policy: Arc<PreviewPolicy>, stop: Arc<AtomicBool>, events: Sender<Event>, preview: SyncSender<Preview>) -> Res<PathBuf> {
    let final_path = output_path(&dir)?;
    let partial = final_path.with_extension("partial.mp4");
    if partial.exists() { return Err("Partial recording already exists".into()); }
    if stop.load(Ordering::Acquire) { return Err("Cancelled before capture".into()); }
    let preference = CapturePreference::from_index(choice)?;
    let supported = if preference == CapturePreference::Dxgi { false } else { platform_windows::adapters::wgc_supported()? };
    let selected = preference.resolve(supported)?;
    let monitor = Monitor::primary()?;
    let width = monitor.width()?; let height = monitor.height()?;
    if !width.is_multiple_of(2) || !height.is_multiple_of(2) { return Err("Display dimensions must be even for this MVP".into()); }
    let audio_error = Arc::new(Mutex::new(None));
    let pid = if options.pid.trim().is_empty() { None } else { Some(options.pid.trim().parse::<u32>().map_err(|_| "Enter a valid process ID")?) };
    if pid==Some(0) || pid==Some(std::process::id()) { return Err("Choose a nonzero PID other than Screen Studio".into()); }
    if desktop && pid.is_some() { return Err("Disable system audio before using application capture to prevent duplicate sound".into()); }
    let mut workers = Vec::new();
    let mut labels = Vec::new();
    let capture_res: Res<CaptureOutcome> = (|| {
        let mut tracks = Vec::new();
        for (enabled, source, label, effects) in [
            (desktop, AudioSource::SystemLoopback, "system", options.output),
            (mic, AudioSource::Microphone, "mic", options.mic),
        ] {
            if enabled {
                let q = Queue::default();
                workers.push(audio_worker(source, q.clone(), audio_error.clone())?);
                labels.push(label);
                tracks.push(track(label, q, effects, options.stems, label == "mic" && options.denoise, &partial)?);
            }
        }
        if let Some(pid) = pid {
            let q = Queue::default();
            workers.push(audio_worker(AudioSource::Process(pid), q.clone(), audio_error.clone())?);
            labels.push("app");
            tracks.push(track("app", q, options.output, options.stems, false, &partial)?);
        }
        let flags = Flags { policy, width, height, output: partial.clone(), audio: !tracks.is_empty(), video, tracks, limiter: options.limiter, preview, events };
        if selected == CapturePreference::Dxgi {
            record_dxgi(monitor, flags, &stop, &audio_error)
        } else {
            let settings = Settings::new(
                monitor,
                CursorCaptureSettings::Default,
                DrawBorderSettings::Default,
                SecondaryWindowSettings::Default,
                MinimumUpdateIntervalSettings::Default,
                DirtyRegionSettings::Default,
                ColorFormat::Bgra8,
                flags,
            );
            let control = Capture::start_free_threaded(settings)?;
            let callback = control.callback();
            let start = Instant::now();
            let mut reason = None;
            while !stop.load(Ordering::Acquire) && !control.is_finished() {
                match audio_error.lock() {
                    Ok(mut guard) => {
                        if let Some(e) = guard.take() {
                            reason = Some(format!("Audio device failed: {e}"));
                            break;
                        }
                    }
                    Err(_) => {
                        reason = Some("Audio error lock poisoned".into());
                        break;
                    }
                }
                if let Some(mut cap) = callback.try_lock() {
                    if cap.frames > 0 {
                        if let Err(e) = cap.pump_audio(false) {
                            reason = Some(format!("Audio processing failed: {e}"));
                            break;
                        }
                    } else if start.elapsed() > Duration::from_secs(10) {
                        reason = Some("No capture frames arrived".into());
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let control_res = if control.is_finished() { control.wait() } else { control.stop() };
            let (frames, fin_err) = callback.lock().finalize_capture();
            let final_reason = reason
                .or_else(|| control_res.err().map(|e| e.to_string()))
                .or(fin_err)
                .or_else(|| (frames == 0).then(|| "No video frames captured".to_string()));
            Ok(CaptureOutcome { frames, reason: final_reason })
        }
    })();
    drop(workers);
    match capture_res {
        Err(e) => {
            remove_partial_artifacts(&partial, &labels, options.stems);
            return Err(e);
        }
        Ok(outcome) => {
            if outcome.frames == 0 {
                remove_partial_artifacts(&partial, &labels, options.stems);
                return Err(outcome.reason.unwrap_or_else(|| "No video frames captured".to_string()).into());
            }
            if let Some(reason) = outcome.reason {
                return Err(format!("{reason}; partial recording retained at {}", partial.display()).into());
            }
        }
    }
    if std::fs::metadata(&partial)?.len() == 0 {
        remove_partial_artifacts(&partial, &labels, options.stems);
        return Err("Encoder produced an empty file".into());
    }
    // Flush finalized data before publishing; this does not guarantee power-loss recovery.
    std::fs::OpenOptions::new().write(true).open(&partial)?.sync_all()?;
    // Publish without overwriting existing files. Hard links require a compatible filesystem (NTFS).
    // Publish stems first; leave partial files intact if any publication fails.
    let mut published=Vec::new();
    let publication=(|| -> Res<()> {
        if options.stems { for label in &labels { let dst=stem_path(&final_path,label); std::fs::hard_link(stem_path(&partial,label),&dst)?; published.push(dst); } }
        std::fs::hard_link(&partial,&final_path)?; Ok(())
    })();
    if let Err(e)=publication { for path in published { let _=std::fs::remove_file(path); } return Err(e); }
    if options.stems { for label in &labels { let _=std::fs::remove_file(stem_path(&partial,label)); } }
    if let Err(e) = std::fs::remove_file(&partial) { tracing::warn!(%e, "Saved recording but could not remove partial link"); }
    Ok(final_path)
}

pub fn run() -> Result<(), slint::PlatformError> {
    let ui = StudioWindow::new()?;
    let default_dir = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Videos").join("Screen Studio");
    ui.set_output_dir(default_dir.to_string_lossy().as_ref().into());
    match platform_windows::adapters::enumerate() {
        Ok(a) => {
            let names = a.iter().filter(|a| !a.software).map(|a| a.name.as_str()).collect::<Vec<_>>().join(" / ");
            ui.set_gpu_info(format!("GPU: {}\nEncoder: Windows managed (hardware unverified)", if names.is_empty() { "No hardware adapter reported" } else { &names }).into());
        }
        Err(e) => ui.set_gpu_info(format!("GPU detection failed: {e}").into()),
    }
    let (event_tx,event_rx) = mpsc::channel();
    let (preview_tx,preview_rx) = mpsc::sync_channel(1);
    let policy = Arc::new(PreviewPolicy::default());
    let controls = Controls::new();
    ui.set_tray_available(controls.tray_available());
    ui.set_shell_info(controls.description().into());
    let active = Rc::new(RefCell::new(None::<Arc<AtomicBool>>));
    let started = Rc::new(RefCell::new(None::<Instant>));
    let weak = ui.as_weak(); let a = active.clone();
    let start_policy = policy.clone();
    ui.on_start(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if a.borrow().is_some() { return; }
        let video = match VideoOptions::from_ui(ui.get_codec_choice(), ui.get_fps_choice(), ui.get_bitrate_mbps().round() as i32) {
            Ok(v) => v, Err(e) => { ui.set_status(e.to_string().into()); return; }
        };
        let stop = Arc::new(AtomicBool::new(false)); *a.borrow_mut() = Some(stop.clone());
        let dir = PathBuf::from(ui.get_output_dir().as_str()); let desktop = ui.get_desktop_audio(); let mic = ui.get_microphone(); let choice = ui.get_capture_choice();
        let pid = if ui.get_professional() { ui.get_process_pid().to_string() } else { String::new() };
        let options=AudioOptions { pid, stems:ui.get_stems(), denoise:ui.get_denoise(), limiter:ui.get_limiter(),
            mic:Effects{gain_db:ui.get_mic_gain(),gate:ui.get_gate(),eq:if ui.get_eq_gain().abs()>0.01 { Some(EqBand{hz:2500.0,q:0.9,gain_db:ui.get_eq_gain()}) } else { None },compressor:ui.get_compressor(),limiter:ui.get_limiter()},
            output:Effects{gain_db:ui.get_output_gain(),limiter:ui.get_limiter(),..Default::default()} };
        ui.set_audio_level(if desktop || mic || !options.pid.trim().is_empty() { "Audio starting…" } else { "Audio disabled" }.into());
        let remux_choice = ui.get_remux_choice();
        let tx = event_tx.clone(); let pv = preview_tx.clone(); let worker_policy = start_policy.clone();
        worker_policy.mode.store(ui.get_performance_choice(),Ordering::Relaxed);
        ui.set_active_capture("Primary display".into()); ui.set_busy(true); ui.set_stopping(false); ui.set_has_preview(false); ui.set_status("Starting capture…".into()); ui.set_elapsed("00:00".into());
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| record(dir,desktop,mic,options,choice,video,worker_policy,stop,tx.clone(),pv)));
            let event = match result { Ok(Ok(p)) => {
                let ext = match remux_choice { 1 => Some("mkv"), 2 => Some("mov"), _ => None };
                if let Some(ext) = ext {
                    let dst = p.with_extension(ext);
                    match crate::remux::remux(&p,&dst) {
                        Ok(()) => Event::SavedWithNote(p,format!("Remux: {}",dst.display())),
                        Err(e) => Event::SavedWithNote(p,format!("Optional remux failed: {e}")),
                    }
                } else { Event::Saved(p) }
            }, Ok(Err(e)) => Event::Failed(e.to_string()), Err(_) => Event::Failed("Capture worker panicked; partial file may remain".into()) };
            let _ = tx.send(event);
        });
    });
    let weak = ui.as_weak(); let a = active.clone();
    ui.on_stop(move || { if let Some(s) = a.borrow().as_ref() { s.store(true,Ordering::Release); } else { return; } if let Some(ui) = weak.upgrade() { ui.set_stopping(true); ui.set_recording(false); ui.set_status("Finalizing MP4 and optional remux…".into()); } });
    let weak = ui.as_weak(); let a = active.clone();
    ui.window().on_close_requested(move || { if a.borrow().is_some() { if let Some(ui) = weak.upgrade() { ui.set_status("Stop and save recording before closing.".into()); } slint::CloseRequestResponse::KeepWindowShown } else { let _ = slint::quit_event_loop(); slint::CloseRequestResponse::HideWindow } });
    let weak = ui.as_weak(); let hide_policy=policy.clone();
    ui.on_hide_to_tray(move || {
        if let Some(ui)=weak.upgrade() { if ui.get_tray_available() {
            match ui.hide() { Ok(())=>{hide_policy.hidden.store(true,Ordering::Relaxed);ui.set_has_preview(false);}, Err(e)=>ui.set_status(format!("Cannot hide window: {e}").into()) }
        } }
    });
    let last_shell_state = std::cell::Cell::new(None);
    let last_idle_state = std::cell::Cell::new(None::<i32>);
    let weak = ui.as_weak(); let timer = Timer::default();
    timer.start(TimerMode::Repeated,Duration::from_millis(100),move || {
        let Some(ui) = weak.upgrade() else { return; };
        policy.mode.store(ui.get_performance_choice(),Ordering::Relaxed);
        for cmd in controls.commands() { match cmd {
            Command::Start if !ui.get_busy() => ui.invoke_start(),
            Command::Stop if ui.get_busy() && !ui.get_stopping() => ui.invoke_stop(),
            Command::Show => { if ui.show().is_ok() { ui.window().set_minimized(false); policy.hidden.store(false,Ordering::Relaxed); } },
            Command::Hide => ui.invoke_hide_to_tray(),
            Command::Quit if !ui.get_busy() => { let _=slint::quit_event_loop(); return; },
            _ => {},
        } }
        while let Ok(e) = event_rx.try_recv() { match e {
            Event::Performance(label,eco,off) => { if ui.get_busy() { last_idle_state.set(None); ui.set_performance_info(label.into()); ui.set_eco_glass(eco); if off { ui.set_has_preview(false); } } }
            Event::Started(backend) => { if ui.get_busy() && !ui.get_stopping() { ui.set_active_capture(format!("Primary display ({backend})").into()); *started.borrow_mut() = Some(Instant::now()); ui.set_recording(true); ui.set_status(format!("Recording • {backend} • Windows encoder").into()); } }
            Event::AudioLevel(level) => { if ui.get_busy() { ui.set_audio_level(level.into()); } }
            Event::Saved(p) => { ui.set_audio_level("Audio idle".into()); *active.borrow_mut() = None; *started.borrow_mut() = None; last_idle_state.set(None); ui.set_busy(false); ui.set_stopping(false); ui.set_recording(false); ui.set_has_preview(false); ui.set_status(format!("Saved: {}",p.display()).into()); }
            Event::SavedWithNote(p,note) => { ui.set_audio_level("Audio idle".into()); *active.borrow_mut() = None; *started.borrow_mut() = None; last_idle_state.set(None); ui.set_busy(false); ui.set_stopping(false); ui.set_recording(false); ui.set_has_preview(false); ui.set_status(format!("Saved: {} | {note}",p.display()).into()); }
            Event::Failed(e) => { ui.set_audio_level("Audio idle".into()); *active.borrow_mut() = None; *started.borrow_mut() = None; last_idle_state.set(None); ui.set_busy(false); ui.set_stopping(false); ui.set_recording(false); ui.set_has_preview(false); ui.set_status(format!("Error: {e}").into()); }
        } }
        if let Ok(p) = preview_rx.try_recv() { if ui.get_busy() && !policy.hidden.load(Ordering::Relaxed) && ui.get_performance_choice()!=4 { let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&p.pixels,p.width,p.height); ui.set_preview(slint::Image::from_rgba8(buffer)); ui.set_has_preview(true); } }
        let hidden=policy.hidden.load(Ordering::Relaxed);
        let shell_state=(ui.get_busy(),ui.get_stopping(),hidden);
        if last_shell_state.get()!=Some(shell_state) { controls.update(shell_state.0,shell_state.1,shell_state.2); last_shell_state.set(Some(shell_state)); }
        if !ui.get_busy() {
            let perf_choice = ui.get_performance_choice();
            if last_idle_state.get() != Some(perf_choice) {
                let label = match perf_choice {
                    1 => "High · ready",
                    2 => "Balanced · ready",
                    3 => "Eco · ready",
                    4 => "Preview off · ready",
                    _ => "Auto · ready",
                };
                ui.set_performance_info(label.into());
                ui.set_eco_glass(matches!(perf_choice, 3 | 4));
                last_idle_state.set(Some(perf_choice));
            }
        } else {
            last_idle_state.set(None);
        }
        if ui.get_has_preview() && (hidden || ui.get_performance_choice()==4) { ui.set_has_preview(false); }
        if let Some(t) = *started.borrow() { let secs = t.elapsed().as_secs(); ui.set_elapsed(format!("{:02}:{:02}",secs/60,secs%60).into()); }
    });
    ui.show()?;
    slint::run_event_loop_until_quit()?;
    ui.hide()
}
