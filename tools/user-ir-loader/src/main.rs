//! Eleven Rack User IR Loader: fill and manage the eight User IR slots of an
//! Eleven Rack running firmware b150 or later, over its Rig MIDI port.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod midi;
mod record;
mod sysex;

use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysex::{Event, Link, Slots};

/// SysEx slot commands came with b150.
const FIRST_BUILD: u16 = 150;

#[derive(Default)]
struct Shared {
    port: Option<String>,
    info: Option<sysex::Info>,
    slots: [Option<(String, u32)>; 8],
    active: Option<u8>,
    busy: Option<String>,
    progress: Option<(usize, usize)>,
    log: Vec<String>,
}

type State = Arc<Mutex<Shared>>;

fn lock(state: &State) -> std::sync::MutexGuard<'_, Shared> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

enum Job {
    Store { slot: u8, record: Vec<u8>, label: String },
    Save { slot: u8, path: PathBuf },
    Erase { slot: u8 },
}

fn log(state: &State, line: impl Into<String>) {
    lock(state).log.push(line.into());
}

fn apply(state: &State, event: Event) {
    let mut s = lock(state);
    match event {
        Event::Active { slot, .. } => s.active = Some(slot),
        Event::Slot { slot, present, generation, name, .. } if (1..=8).contains(&slot) => {
            s.slots[slot as usize - 1] = (present & 1 << (slot - 1) != 0).then_some((name, generation));
        }
        _ => {}
    }
}

/// The worker owns the MIDI connection: it connects, lists the slots, runs jobs
/// and follows the device's events.
fn worker(state: State, jobs: Receiver<Job>, repaint: egui::Context) {
    loop {
        let port = match midi::RigPort::open() {
            Ok(port) => port,
            Err(error) => {
                {
                    let mut s = lock(&state);
                    s.port = None;
                    s.info = None;
                    if s.busy.is_none() {
                        s.busy = Some(format!("Looking for the Eleven Rack… ({error})"));
                    }
                }
                repaint.request_repaint();
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        let name = port.name.clone();
        let mut slots = Slots::new(port);
        if let Err(error) = connect(&state, &mut slots, &name) {
            log(&state, error);
            lock(&state).busy = Some("Not connected. Retrying…".into());
            repaint.request_repaint();
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        lock(&state).busy = None;
        repaint.request_repaint();
        // Connected: jobs and events until a request fails. While idle, INFO
        // every 3 s notices a device that went away or restarted (its events
        // stop on the old connection), so the next job finds a fresh one.
        let mut last_check = std::time::Instant::now();
        loop {
            let result = match jobs.try_recv() {
                Ok(job) => {
                    last_check = std::time::Instant::now();
                    run(&state, &mut slots, job, &repaint)
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                Err(_) if last_check.elapsed() >= Duration::from_secs(3) => {
                    last_check = std::time::Instant::now();
                    slots.info().map(|_| ())
                        .map_err(|_| "The Eleven Rack did not answer: reconnecting…".to_string())
                }
                Err(_) => {
                    if let Some(frame) = slots.link.receive(Duration::from_millis(200)) {
                        if let Some(event) = sysex::parse_event(&frame) {
                            if matches!(event, Event::Ready { .. }) {
                                let _ = list(&state, &mut slots);
                            }
                            apply(&state, event);
                            repaint.request_repaint();
                        }
                    }
                    Ok(())
                }
            };
            for event in slots.events.drain(..) {
                apply(&state, event);
            }
            {
                let mut s = lock(&state);
                s.progress = None;
                if !s.busy.as_deref().unwrap_or("").starts_with("Looking") {
                    s.busy = None;
                }
            }
            repaint.request_repaint();
            if let Err(error) = result {
                log(&state, error.clone());
                if error.contains("did not answer") || error.contains("MIDI send") {
                    break;      // reconnect
                }
            }
        }
    }
}

fn connect(state: &State, slots: &mut Slots<midi::RigPort>, name: &str) -> Result<(), String> {
    let info = slots.info()?;
    if info.build < FIRST_BUILD {
        return Err(format!("This Eleven Rack runs build {}; the User IR slots need build {FIRST_BUILD} or later.",
                           info.build));
    }
    {
        let mut s = lock(state);
        s.port = Some(name.to_string());
        s.info = Some(info.clone());
        s.log.push(format!("Connected to {name}: firmware build {}", info.build));
    }
    let mut info = info;
    for _ in 0..120 {
        if info.ready {
            break;
        }
        lock(state).busy = Some("Waiting for the Eleven Rack to open its User IR slots…".into());
        std::thread::sleep(Duration::from_secs(1));
        info = slots.info()?;
    }
    if !info.ready {
        return Err("The User IR slots did not open".into());
    }
    lock(state).info = Some(info);
    list(state, slots)
}

fn list(state: &State, slots: &mut Slots<midi::RigPort>) -> Result<(), String> {
    for slot in 1..=8u8 {
        let entry = slots.entry(slot)?;
        lock(state).slots[slot as usize - 1] = entry;
    }
    Ok(())
}

fn run(state: &State, slots: &mut Slots<midi::RigPort>, job: Job, repaint: &egui::Context) -> Result<(), String> {
    let progress = |done: usize, total: usize| {
        lock(state).progress = Some((done, total));
        repaint.request_repaint();
    };
    match job {
        Job::Store { slot, record, label } => {
            lock(state).busy = Some(format!("Uploading {label} to slot {slot}…"));
            slots.store(slot, &record, progress)?;
            log(state, format!("Slot {slot}: stored {label}"));
            let entry = slots.entry(slot)?;
            lock(state).slots[slot as usize - 1] = entry;
        }
        Job::Save { slot, path } => {
            lock(state).busy = Some(format!("Reading slot {slot}…"));
            let data = slots.read(slot, progress)?;
            record::parse_record(&data)?;
            std::fs::write(&path, &data).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
            log(state, format!("Slot {slot}: saved to {}", path.display()));
        }
        Job::Erase { slot } => {
            lock(state).busy = Some(format!("Removing slot {slot}…"));
            slots.erase(slot)?;
            lock(state).slots[slot as usize - 1] = None;
            log(state, format!("Slot {slot}: removed"));
        }
    }
    Ok(())
}

/// A file picked for a slot, waiting for the user's OK.
struct Pending {
    slot: u8,
    file: String,
    prepared: record::Prepared,
    name: String,
}

struct App {
    state: State,
    jobs: Sender<Job>,
    keep_level: bool,
    pending: Option<Pending>,
    confirm_erase: Option<u8>,
    message: Option<String>,
}

impl App {
    fn pick(&mut self, slot: u8) {
        let Some(path) = rfd::FileDialog::new().set_title(format!("IR for slot {slot}"))
            .add_filter("IR (WAV or saved slot)", &["wav", "WAV", "bin"]).pick_file() else { return };
        match record::prepare_file(&path, self.keep_level) {
            Ok(prepared) => {
                let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let name = prepared.name.clone();
                self.pending = Some(Pending { slot, file, prepared, name });
            }
            Err(error) => self.message = Some(error),
        }
    }

    fn save(&mut self, slot: u8, name: &str) {
        let file = format!("slot{slot}-{}.bin", name.replace(['/', '\\', ':'], "_"));
        if let Some(path) = rfd::FileDialog::new().set_file_name(file).add_filter("Slot record", &["bin"]).save_file() {
            let _ = self.jobs.send(Job::Save { slot, path });
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(pending) = &mut self.pending {
            let mut close = false;
            egui::Window::new(format!("Upload to slot {}", pending.slot)).collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(format!("File: {}", pending.file));
                    ui.label(&pending.prepared.note);
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        ui.text_edit_singleline(&mut pending.name);
                    });
                    let valid = record::valid_name(&pending.name);
                    if !valid {
                        ui.colored_label(egui::Color32::RED, "1-31 characters, plain ASCII");
                    }
                    ui.horizontal(|ui| {
                        if ui.add_enabled(valid, egui::Button::new("Upload")).clicked() {
                            match record::build_record(&pending.prepared.taps, pending.slot, &pending.name) {
                                Ok(record) => {
                                    let _ = self.jobs.send(Job::Store {
                                        slot: pending.slot, record, label: format!("\"{}\"", pending.name) });
                                }
                                Err(error) => self.message = Some(error),
                            }
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.pending = None;
            }
        }
        if let Some(slot) = self.confirm_erase {
            let mut close = false;
            egui::Window::new("Remove User IR").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(format!("Remove the IR in slot {slot}? Rigs that use it will play another slot."));
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            let _ = self.jobs.send(Job::Erase { slot });
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.confirm_erase = None;
            }
        }
        if let Some(message) = self.message.clone() {
            egui::Window::new("User IR").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(message);
                    if ui.button("OK").clicked() {
                        self.message = None;
                    }
                });
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (port, info, slots, active, busy, progress, log) = {
            let s = lock(&self.state);
            (s.port.clone(), s.info.clone(), s.slots.clone(), s.active, s.busy.clone(), s.progress, s.log.clone())
        };
        let idle = port.is_some() && busy.is_none() && self.pending.is_none() && self.confirm_erase.is_none()
            && self.message.is_none();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Eleven Rack User IRs");
            match (&port, &info) {
                (Some(port), Some(info)) => {
                    ui.label(format!("{port} · firmware build {}", info.build));
                    if let Some(uuid) = info.uuid {
                        let hex: String = uuid.iter().map(|b| format!("{b:02x}")).collect();
                        ui.small(format!("Device UUID {}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16],
                                         &hex[16..20], &hex[20..]));
                    }
                }
                _ => {
                    ui.label("Connect the Eleven Rack over USB. Close the Eleven Rack Editor and Pro Tools.");
                }
            }
            ui.separator();
            egui::Grid::new("slots").num_columns(5).spacing([12.0, 6.0]).striped(true).show(ui, |ui| {
                ui.strong("Slot");
                ui.strong("Name");
                ui.label("");
                ui.label("");
                ui.label("");
                ui.end_row();
                for slot in 1..=8u8 {
                    let entry = &slots[slot as usize - 1];
                    let playing = active == Some(slot);
                    ui.label(if playing { format!("▶ {slot}") } else { format!("  {slot}") });
                    match entry {
                        Some((name, _)) => ui.label(egui::RichText::new(name).strong()),
                        None => ui.weak("empty"),
                    };
                    if ui.add_enabled(idle, egui::Button::new("Upload…")).clicked() {
                        self.pick(slot);
                    }
                    if ui.add_enabled(idle && entry.is_some(), egui::Button::new("Save…")).clicked() {
                        let name = entry.as_ref().map(|e| e.0.clone()).unwrap_or_default();
                        self.save(slot, &name);
                    }
                    if ui.add_enabled(idle && entry.is_some(), egui::Button::new("Remove")).clicked() {
                        self.confirm_erase = Some(slot);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.checkbox(&mut self.keep_level, "No normalization (keep the file's level)");
            ui.small("Uploads are converted to 1,024 taps at 44.1 and 48 kHz and, unless checked, set to 0 dB energy.");
            ui.separator();
            if let Some(busy) = &busy {
                ui.label(busy);
            }
            if let Some((done, total)) = progress {
                ui.add(egui::ProgressBar::new(done as f32 / total as f32).show_percentage());
            }
            egui::ScrollArea::vertical().max_height(90.0).stick_to_bottom(true).show(ui, |ui| {
                for line in &log {
                    ui.monospace(line);
                }
            });
        });
        self.dialogs(ctx);
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

/// `user-ir-loader --prepare IR.wav SLOT NAME RECORD.bin [--no-normalize]`: the
/// conversion without a device, to check it or to prepare records elsewhere.
fn prepare_cli(args: &[String]) -> Result<(), String> {
    let [file, slot, name, output, rest @ ..] = args else {
        return Err("Usage: user-ir-loader --prepare IR.wav SLOT NAME RECORD.bin [--no-normalize]".into());
    };
    let keep_level = rest.iter().any(|a| a == "--no-normalize");
    let prepared = record::prepare_file(std::path::Path::new(file), keep_level)?;
    let slot = slot.parse().map_err(|_| "Expected slot 1-8")?;
    let data = record::build_record(&prepared.taps, slot, name)?;
    std::fs::write(output, data).map_err(|e| e.to_string())?;
    println!("{}: {}", output, prepared.note);
    Ok(())
}

fn main() -> Result<(), eframe::Error> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--prepare") {
        if let Err(error) = prepare_cli(&args[2..]) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([600.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Eleven Rack User IR Loader", options, Box::new(|cc| {
        let state = State::default();
        let (jobs, receiver) = channel();
        let worker_state = state.clone();
        let context = cc.egui_ctx.clone();
        std::thread::spawn(move || worker(worker_state, receiver, context));
        Ok(Box::new(App { state, jobs, keep_level: false, pending: None, confirm_erase: None, message: None }))
    }))
}
