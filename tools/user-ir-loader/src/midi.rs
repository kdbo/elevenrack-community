//! The Eleven Rack's Rig MIDI port through midir (CoreMIDI, WinMM, ALSA).
use crate::sysex::Link;
use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub struct RigPort {
    out: MidiOutputConnection,
    _input: MidiInputConnection<()>,
    frames: Receiver<Vec<u8>>,
    pub name: String,
}

/// The Rig port's index: macOS names it "Eleven Rack (R11 MIDI) Rig", Windows
/// just "Eleven Rack" (next to "External", the MIDI DIN port).
fn rig_index(names: &[String]) -> Option<usize> {
    let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    lower.iter().position(|n| n.contains("eleven") && n.contains("rig"))
        .or_else(|| lower.iter().position(|n| n.contains("eleven")))
}

fn index_of<T>(names: Vec<String>, ports: Vec<T>) -> Option<T> {
    rig_index(&names).and_then(|i| ports.into_iter().nth(i))
}

/// All port names, for the "not found" message.
pub fn port_names() -> Vec<String> {
    MidiOutput::new("Eleven Rack User IR Loader")
        .map(|out| out.ports().iter().filter_map(|p| out.port_name(p).ok()).collect())
        .unwrap_or_default()
}

/// macOS delivers MIDI setup changes (a port gone, back after a restart) only
/// on the run loop of the thread that created the process's first MIDI
/// client. Without one, ports that came back keep empty names (2026-12-04:
/// the updater's restore after the restart found no Rig port). This thread
/// creates that first client and runs its run loop for the process.
#[cfg(target_os = "macos")]
fn notifications() {
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRunLoopRun();
    }
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let (ready, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _client = MidiOutput::new("Eleven Rack MIDI notifications");
            let _ = ready.send(());
            loop {
                unsafe { CFRunLoopRun() };
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let _ = wait.recv();
    });
}

impl RigPort {
    pub fn open() -> Result<RigPort, String> {
        #[cfg(target_os = "macos")]
        notifications();
        let output = MidiOutput::new("Eleven Rack User IR Loader").map_err(|e| e.to_string())?;
        let mut input = MidiInput::new("Eleven Rack User IR Loader").map_err(|e| e.to_string())?;
        input.ignore(Ignore::None);
        let out_names = output.ports().iter().map(|p| output.port_name(p).unwrap_or_default()).collect();
        let out_port = index_of(out_names, output.ports())
            .ok_or_else(|| format!("No Eleven Rack Rig MIDI port among: {}", port_names().join(", ")))?;
        let in_names = input.ports().iter().map(|p| input.port_name(p).unwrap_or_default()).collect();
        let in_port = index_of(in_names, input.ports()).ok_or("No Eleven Rack Rig MIDI input found")?;
        let name = output.port_name(&out_port).unwrap_or_default();
        let (sender, frames) = channel();
        let mut partial: Vec<u8> = Vec::new();
        // Some systems deliver a long SysEx in pieces: join them from F0 to F7.
        let _input = input.connect(&in_port, "rig-in", move |_, bytes, _| {
            for &byte in bytes {
                if byte == 0xf0 {
                    partial.clear();
                    partial.push(byte);
                } else if !partial.is_empty() {
                    if byte >= 0x80 && byte != 0xf7 {
                        if byte < 0xf8 {
                            partial.clear();    // another status byte ends the SysEx
                        }
                        continue;               // real-time bytes may sit inside it
                    }
                    partial.push(byte);
                    if byte == 0xf7 {
                        let _ = sender.send(std::mem::take(&mut partial));
                    }
                }
            }
        }, ()).map_err(|e| format!("Cannot open the Rig MIDI input ({e}). Close the Eleven Rack Editor and Pro Tools."))?;
        let out = output.connect(&out_port, "rig-out")
            .map_err(|e| format!("Cannot open the Rig MIDI output ({e}). Close the Eleven Rack Editor and Pro Tools."))?;
        Ok(RigPort { out, _input, frames, name })
    }
}

impl Link for RigPort {
    fn send(&mut self, frame: &[u8]) -> Result<(), String> {
        self.out.send(frame).map_err(|e| format!("MIDI send failed: {e}"))
    }

    fn receive(&mut self, timeout: Duration) -> Option<Vec<u8>> {
        self.frames.recv_timeout(timeout).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::rig_index;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn the_rig_port_on_macos_and_windows() {
        assert_eq!(rig_index(&names(&["Eleven Rack (R11 MIDI) External", "Eleven Rack (R11 MIDI) Rig"])), Some(1));
        assert_eq!(rig_index(&names(&["Microsoft GS Wavetable Synth", "Eleven Rack", "External"])), Some(1));
        assert_eq!(rig_index(&names(&["Microsoft GS Wavetable Synth"])), None);
    }
}
