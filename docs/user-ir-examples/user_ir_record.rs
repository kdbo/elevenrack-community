// Build a 9,216-byte User IR slot record from two 1,024-tap float32 files.
// Usage: user_ir_record ir-44100.f32le ir-48000.f32le SLOT NAME > record.bin
// Cargo.toml: sha2 = "0.10"
use sha2::{Digest, Sha256};
use std::{env, fs, io::{self, Write}};

const PAGE: usize = 512;

fn pad(mut data: Vec<u8>) -> Vec<u8> {
    data.resize(PAGE, 0xff);
    data
}

fn build_record(ir_44100: &[u8], ir_48000: &[u8], slot: u8, name: &str) -> Result<Vec<u8>, String> {
    for taps in [ir_44100, ir_48000] {
        if taps.len() != 4096 {
            return Err("Expected 1,024 float32 taps (4,096 bytes)".into());
        }
        let values: Vec<f32> = taps.chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        if !values.iter().all(|v| v.is_finite()) || values.iter().all(|&v| v == 0.0) {
            return Err("Expected finite taps, not all zero".into());
        }
    }
    if !(1..=8).contains(&slot) {
        return Err("Expected slot 1-8".into());
    }
    let label = name.as_bytes();
    if !(1..=31).contains(&label.len()) || !label.iter().all(|b| (0x20..=0x7e).contains(b)) {
        return Err("Expected a name of 1-31 printable ASCII characters".into());
    }
    let mut header = b"ERIRN001".to_vec();
    header.push(slot);
    header.extend_from_slice(&1u64.to_le_bytes());
    let mut field = [0u8; 32];
    field[..label.len()].copy_from_slice(label);
    header.extend_from_slice(&field);
    header.extend_from_slice(&Sha256::digest(ir_44100));
    header.extend_from_slice(&Sha256::digest(ir_48000));
    let header = pad(header);
    let mut commit = b"ERIRNC01".to_vec();
    commit.extend_from_slice(&Sha256::digest(&header));
    let commit = pad(commit);
    Ok([header.as_slice(), ir_44100, ir_48000, commit.as_slice()].concat())
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let slot = args[3].parse().expect("invalid slot");
    let record = build_record(&fs::read(&args[1])?, &fs::read(&args[2])?, slot, &args[4])
        .unwrap_or_else(|error| panic!("{error}"));
    io::stdout().lock().write_all(&record)
}
