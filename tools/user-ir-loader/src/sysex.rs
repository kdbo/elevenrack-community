//! The User IR slot protocol over Rig MIDI SysEx (firmware b150+), as in
//! docs/user-ir-editor-integration.md and docs/user-ir-examples/user_ir_sysex.py.
use crate::record::RECORD_BYTES;
use std::time::{Duration, Instant};

const CHUNK: usize = 112;
pub const CHUNKS: usize = (RECORD_BYTES + CHUNK - 1) / CHUNK;

/// One complete SysEx message out, one in (None after `timeout`).
pub trait Link {
    fn send(&mut self, frame: &[u8]) -> Result<(), String>;
    fn receive(&mut self, timeout: Duration) -> Option<Vec<u8>>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The slots opened after power-on.
    Ready { present: u16 },
    /// A User IR was loaded into the amp (Mic Type, rig load, startup).
    Active { slot: u8, name: String },
    /// A store or erase finished.
    Slot { slot: u8, ok: bool, detail: u8, present: u16, generation: u32, name: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub protocol: u8,
    pub build: u16,
    pub ready: bool,
    pub present: u16,
    pub uuid: Option<[u8; 16]>,
}

fn status_text(status: u8) -> &'static str {
    match status {
        0 => "ok",
        1 => "busy",
        2 => "not ready",
        3 => "bad request",
        4 => "refused",
        5 => "failed",
        6 => "unsupported",
        _ => "unknown status",
    }
}

/// 8-bit data as 7-bit SysEx: per group of up to 7 bytes, a mask of their high bits first.
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in data.chunks(7) {
        out.push(group.iter().enumerate().map(|(j, b)| (b >> 7) << j).sum());
        out.extend(group.iter().map(|b| b & 0x7f));
    }
    out
}

pub fn unpack(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let mask = data[i];
        let group = &data[i + 1..(i + 8).min(data.len())];
        out.extend(group.iter().enumerate().map(|(j, b)| b | ((mask >> j) & 1) << 7));
        i += 1 + group.len();
    }
    out
}

fn u14(data: &[u8], at: usize) -> u16 {
    (*data.get(at).unwrap_or(&0) as u16) << 7 | *data.get(at + 1).unwrap_or(&0) as u16
}

fn u28(data: &[u8], at: usize) -> u32 {
    (0..4).fold(0, |v, i| v << 7 | *data.get(at + i).unwrap_or(&0) as u32)
}

fn name_at(data: &[u8], at: usize) -> String {
    let length = *data.get(at).unwrap_or(&0) as usize;
    data.get(at + 1..at + 1 + length).map(|b| b.iter().map(|&c| c as char).collect()).unwrap_or_default()
}

/// A device event F0 13 0B dd 02 79 cc .. F7.
pub fn parse_event(frame: &[u8]) -> Option<Event> {
    if frame.len() < 8 || frame[..3] != [0xf0, 0x13, 0x0b] || frame[4..6] != [0x02, 0x79] {
        return None;
    }
    let body = &frame[7..frame.len() - 1];
    match frame[6] {
        0x68 => Some(Event::Ready { present: u14(body, 0) }),
        0x69 => Some(Event::Active { slot: *body.first()?, name: name_at(body, 1) }),
        0x6a if body.len() >= 10 => Some(Event::Slot {
            slot: body[0], ok: body[1] == 0, detail: body[2], present: u14(body, 3),
            generation: u28(body, 5), name: name_at(body, 9),
        }),
        _ => None,
    }
}

pub struct Slots<L: Link> {
    pub link: L,
    pub device: u8,
    pub timeout: Duration,
    /// Events that arrived while waiting for replies.
    pub events: Vec<Event>,
}

impl<L: Link> Slots<L> {
    pub fn new(link: L) -> Self {
        Slots { link, device: 0, timeout: Duration::from_secs(3), events: Vec::new() }
    }

    /// One request, one reply: (status, body).
    pub fn request(&mut self, command: u8, payload: &[u8]) -> Result<(u8, Vec<u8>), String> {
        let mut frame = vec![0xf0, 0x13, 0x0b, self.device, 0x01, 0x79, command];
        frame.extend_from_slice(payload);
        frame.push(0xf7);
        self.link.send(&frame)?;
        let head = [0xf0, 0x13, 0x0b, self.device, 0x12, 0x79, command];
        let deadline = Instant::now() + self.timeout;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            let Some(reply) = self.link.receive(left) else { break };
            if let Some(event) = parse_event(&reply) {
                self.events.push(event);
            } else if reply.len() >= 9 && reply[..7] == head {
                return Ok((reply[7], reply[8..reply.len() - 1].to_vec()));
            }
        }
        Err(format!("The Eleven Rack did not answer command {command:02x}. Is firmware b150 or later installed?"))
    }

    fn expect(&mut self, command: u8, payload: &[u8]) -> Result<Vec<u8>, String> {
        let (status, body) = self.request(command, payload)?;
        if status != 0 {
            return Err(format!("Command {command:02x}: {}", status_text(status)));
        }
        Ok(body)
    }

    pub fn info(&mut self) -> Result<Info, String> {
        let body = self.expect(0x60, &[])?;
        if body.len() < 7 {
            return Err("Short INFO reply".into());
        }
        let uuid = if body.len() > 7 { unpack(&body[7..]).try_into().ok() } else { None };
        Ok(Info { protocol: body[0], build: u14(&body, 1), ready: body[4] != 0, present: u14(&body, 5), uuid })
    }

    /// Slot 1-8: Some((name, generation)) when filled.
    pub fn entry(&mut self, slot: u8) -> Result<Option<(String, u32)>, String> {
        let body = self.expect(0x61, &pack(&[slot]))?;
        Ok((body.get(1).copied().unwrap_or(0) & 1 != 0).then(|| (name_at(&body, 6), u28(&body, 2))))
    }

    /// Wait for the "slot" event of `slot` (store or erase result).
    fn wait_slot_event(&mut self, slot: u8, seconds: u64) -> Result<Event, String> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(at) = self.events.iter().position(|e| matches!(e, Event::Slot { slot: s, .. } if *s == slot)) {
                return Ok(self.events.remove(at));
            }
            if Instant::now() >= deadline {
                return Err(format!("No result for slot {slot}"));
            }
            if let Some(frame) = self.link.receive(Duration::from_millis(500)) {
                if let Some(event) = parse_event(&frame) {
                    self.events.push(event);
                }
            }
        }
    }

    /// Upload a record and store it; `progress(chunk, chunks)`.
    pub fn store(&mut self, slot: u8, record: &[u8], mut progress: impl FnMut(usize, usize)) -> Result<Event, String> {
        if record.len() != RECORD_BYTES || !(1..=8).contains(&slot) {
            return Err("Expected slot 1-8 and a 9,216-byte record".into());
        }
        self.expect(0x62, &[])?;
        for chunk in 0..CHUNKS {
            let data = &record[CHUNK * chunk..(CHUNK * chunk + CHUNK).min(RECORD_BYTES)];
            let mut payload = vec![(chunk >> 7) as u8, (chunk & 0x7f) as u8];
            payload.extend_from_slice(data);
            self.expect(0x63, &pack(&payload))?;
            progress(chunk + 1, CHUNKS);
        }
        self.expect(0x64, &pack(&[slot]))?;
        match self.wait_slot_event(slot, 60)? {
            event @ Event::Slot { ok: true, .. } => Ok(event),
            Event::Slot { detail, .. } => Err(format!("The store of slot {slot} failed (detail {detail})")),
            _ => unreachable!(),
        }
    }

    /// The slot's newest valid record.
    pub fn read(&mut self, slot: u8, mut progress: impl FnMut(usize, usize)) -> Result<Vec<u8>, String> {
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut data = loop {
            let (status, body) = self.request(0x66, &pack(&[slot, 0, 0]))?;
            match status {
                0 => break unpack(&body[2..]),
                1 if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
                other => return Err(format!("Read slot {slot}: {}", status_text(other))),
            }
        };
        for chunk in 1..CHUNKS {
            let body = self.expect(0x66, &pack(&[slot, (chunk >> 7) as u8, (chunk & 0x7f) as u8]))?;
            data.extend(unpack(&body[2..]));
            progress(chunk + 1, CHUNKS);
        }
        data.truncate(RECORD_BYTES);
        Ok(data)
    }

    pub fn erase(&mut self, slot: u8) -> Result<Event, String> {
        self.expect(0x67, &pack(&[slot]))?;
        match self.wait_slot_event(slot, 30)? {
            event @ Event::Slot { ok: true, .. } => Ok(event),
            _ => Err(format!("The erase of slot {slot} failed")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn packing_round_trips() {
        let data: Vec<u8> = (0..=255).collect();
        assert_eq!(unpack(&pack(&data)), data);
        assert!(pack(&data).iter().all(|&b| b < 0x80));
        assert_eq!(pack(&[0x80, 1]), vec![1, 0, 1]);
    }

    #[test]
    fn events_parse() {
        let active = [0xf0, 0x13, 0x0b, 0, 2, 0x79, 0x69, 7, 3, b'A', b'B', b'C', 0xf7];
        assert_eq!(parse_event(&active), Some(Event::Active { slot: 7, name: "ABC".into() }));
        let slot = [0xf0, 0x13, 0x0b, 0, 2, 0x79, 0x6a, 3, 0, 0, 1, 0x7f, 0, 0, 0, 2, 1, b'X', 0xf7];
        assert_eq!(parse_event(&slot), Some(Event::Slot { slot: 3, ok: true, detail: 0, present: 0xff,
                                                         generation: 2, name: "X".into() }));
        assert_eq!(parse_event(&[0xf0, 0x13, 0x0b, 0, 0x12, 0x79, 0x60, 0, 0xf7]), None);
    }

    /// A device answering like the b151 firmware: one slot store in memory.
    struct Fake {
        out: VecDeque<Vec<u8>>,
        staging: Vec<u8>,
        slots: [Option<Vec<u8>>; 8],
        generation: [u32; 8],
    }

    impl Fake {
        fn reply(&mut self, command: u8, status: u8, body: &[u8]) {
            let mut f = vec![0xf0, 0x13, 0x0b, 0, 0x12, 0x79, command, status];
            f.extend_from_slice(body);
            f.push(0xf7);
            self.out.push_back(f);
        }

        fn event(&mut self, slot: u8, name: &str) {
            let present: u16 = (0..8).filter(|&i| self.slots[i].is_some()).map(|i| 1 << i).sum();
            let g = self.generation[slot as usize - 1];
            let mut f = vec![0xf0, 0x13, 0x0b, 0, 2, 0x79, 0x6a, slot, 0, 0, (present >> 7) as u8,
                             (present & 0x7f) as u8, (g >> 21) as u8, (g >> 14 & 0x7f) as u8,
                             (g >> 7 & 0x7f) as u8, (g & 0x7f) as u8, name.len() as u8];
            f.extend_from_slice(name.as_bytes());
            f.push(0xf7);
            self.out.push_back(f);
        }
    }

    impl Link for Fake {
        fn send(&mut self, frame: &[u8]) -> Result<(), String> {
            let body = unpack(&frame[7..frame.len() - 1]);
            match frame[6] {
                0x60 => {
                    let mut b = vec![1, 1, 23, 3, 1, 1, 0x7f];
                    b.extend(pack(&[9; 16]));
                    self.reply(0x60, 0, &b)
                }
                0x61 => {
                    let i = body[0] as usize - 1;
                    match self.slots[i].clone() {
                        Some(r) => {
                            let name: Vec<u8> = r[17..49].iter().copied().take_while(|&b| b != 0).collect();
                            let mut b = vec![body[0], 1, 0, 0, 0, self.generation[i] as u8, name.len() as u8];
                            b.extend(name);
                            self.reply(0x61, 0, &b)
                        }
                        None => self.reply(0x61, 0, &[body[0], 0, 0, 0, 0, 0, 0]),
                    }
                }
                0x62 => { self.staging.clear(); self.reply(0x62, 0, &[0, 0]) }
                0x63 => {
                    self.staging.extend_from_slice(&body[2..]);
                    let c = self.staging.len();
                    self.reply(0x63, 0, &[(c >> 7) as u8, (c & 0x7f) as u8])
                }
                0x64 => {
                    let slot = body[0];
                    self.generation[slot as usize - 1] += 1;
                    self.slots[slot as usize - 1] = Some(self.staging.clone());
                    self.reply(0x64, 0, &[]);
                    let name: String = self.staging[17..49].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
                    self.event(slot, &name)
                }
                0x66 => match self.slots[body[0] as usize - 1].clone() {
                    Some(r) => {
                        let chunk = (body[1] as usize) << 7 | body[2] as usize;
                        let data = &r[112 * chunk..(112 * chunk + 112).min(RECORD_BYTES)];
                        let mut b = vec![body[1], body[2]];
                        b.extend(pack(data));
                        self.reply(0x66, 0, &b)
                    }
                    None => self.reply(0x66, 4, &[]),
                },
                0x67 => {
                    self.slots[body[0] as usize - 1] = None;
                    self.generation[body[0] as usize - 1] = 0;
                    self.reply(0x67, 0, &[]);
                    self.event(body[0], "")
                }
                _ => self.reply(frame[6], 6, &[]),
            }
            Ok(())
        }

        fn receive(&mut self, _timeout: Duration) -> Option<Vec<u8>> {
            self.out.pop_front()
        }
    }

    #[test]
    fn info_store_list_read_and_erase() {
        let fake = Fake { out: VecDeque::new(), staging: Vec::new(), slots: Default::default(), generation: [0; 8] };
        let mut slots = Slots::new(fake);
        let info = slots.info().unwrap();
        assert_eq!((info.build, info.ready, info.present, info.uuid), (151, true, 0xff, Some([9; 16])));
        let mut taps = vec![0.0f32; 1024];
        taps[0] = 0.5;
        let record = crate::record::build_record(&[taps.clone(), taps], 4, "Four").unwrap();
        let mut chunks = 0;
        let event = slots.store(4, &record, |done, _| chunks = done).unwrap();
        assert_eq!(chunks, CHUNKS);
        assert!(matches!(event, Event::Slot { slot: 4, ok: true, generation: 1, .. }));
        assert_eq!(slots.entry(4).unwrap(), Some(("Four".into(), 1)));
        assert_eq!(slots.entry(3).unwrap(), None);
        assert_eq!(slots.read(4, |_, _| {}).unwrap(), record);
        slots.erase(4).unwrap();
        assert_eq!(slots.entry(4).unwrap(), None);
        assert!(slots.read(4, |_, _| {}).is_err());
    }
}
