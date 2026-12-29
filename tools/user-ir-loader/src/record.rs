//! IR files to 9,216-byte slot records: WAV decoding, resampling to both
//! device rates, the 1,024-tap window with its fade, normalization and the
//! record format (docs/user-ir-editor-integration.md).
use sha2::{Digest, Sha256};
use std::f64::consts::PI;
use std::path::Path;

pub const RECORD_BYTES: usize = 9216;
pub const TAPS: usize = 1024;
const FADE: usize = 64;
const PAGE: usize = 512;
pub const RATES: [u32; 2] = [44100, 48000];

/// One IR ready for a slot: taps for both rates and the record name.
pub struct Prepared {
    pub taps: [Vec<f32>; 2],
    pub name: String,
    pub note: String,
}

/// A name the device accepts: 1-31 printable ASCII characters.
pub fn clean_name(text: &str) -> String {
    let name: String = text.chars().filter(|c| (' '..='~').contains(c)).take(31).collect();
    let name = name.trim().to_string();
    if name.is_empty() { "User IR".into() } else { name }
}

pub fn valid_name(name: &str) -> bool {
    (1..=31).contains(&name.len()) && name.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

/// The first channel of a WAV file as floats, and its sample rate and channel count.
fn read_wav(path: &Path) -> Result<(Vec<f64>, u32, u16), String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("Cannot read the WAV file: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let samples: Vec<f64> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().map(|s| s.map(|v| v as f64))
            .collect::<Result<_, _>>(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f64;
            reader.samples::<i32>().map(|s| s.map(|v| v as f64 * scale)).collect::<Result<_, _>>()
        }
    }.map_err(|e| format!("Cannot read the WAV samples: {e}"))?;
    let first: Vec<f64> = samples.iter().step_by(channels).copied().collect();
    Ok((first, spec.sample_rate, spec.channels))
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > 1e-12 * sum {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

/// Band-limited resampling (Kaiser-windowed sinc, unity DC gain) of the first
/// `count` output samples. Equal rates copy the input.
pub fn resample(input: &[f64], from: u32, to: u32, count: usize) -> Vec<f64> {
    if from == to {
        return (0..count).map(|i| input.get(i).copied().unwrap_or(0.0)).collect();
    }
    const ZEROS: f64 = 32.0;
    const BETA: f64 = 9.0;
    let step = from as f64 / to as f64;
    let cutoff = (to as f64 / from as f64).min(1.0) * 0.95;
    let half = ZEROS / cutoff;
    let norm = bessel_i0(BETA);
    let length = ((input.len() as f64 / step).ceil() as usize).min(count);
    let mut out = vec![0.0; count];
    for (n, value) in out.iter_mut().enumerate().take(length) {
        let t = n as f64 * step;
        let first = (t - half).ceil().max(0.0) as usize;
        let last = ((t + half).floor() as usize).min(input.len().saturating_sub(1));
        let mut sum = 0.0;
        for (k, &x) in input.iter().enumerate().take(last + 1).skip(first) {
            let d = t - k as f64;
            let r = d / half;
            if r.abs() >= 1.0 {
                continue;
            }
            let arg = PI * cutoff * d;
            let sinc = if arg.abs() < 1e-12 { 1.0 } else { arg.sin() / arg };
            sum += x * cutoff * sinc * bessel_i0(BETA * (1.0 - r * r).sqrt()) / norm;
        }
        *value = sum;
    }
    out
}

/// Taps for both rates: resampled (an IR keeps its filter gain: x source/target
/// rate), cut to 1,024 taps with a 64-tap fade, and unless `keep_level` scaled so
/// the mean energy of both versions is 0 dB.
pub fn prepare_samples(samples: &[f64], rate: u32, keep_level: bool) -> Result<[Vec<f32>; 2], String> {
    if samples.is_empty() || !samples.iter().all(|v| v.is_finite()) {
        return Err("Expected an IR with finite samples".into());
    }
    if !(8000..=384000).contains(&rate) {
        return Err(format!("Unsupported sample rate {rate} Hz"));
    }
    let mut versions = Vec::new();
    for target in RATES {
        let gain = rate as f64 / target as f64;
        let mut taps: Vec<f64> = resample(samples, rate, target, TAPS).iter().map(|v| v * gain).collect();
        for i in 0..FADE {
            taps[TAPS - FADE + i] *= 0.5 * (1.0 + (PI * (i + 1) as f64 / FADE as f64).cos());
        }
        let energy: f64 = taps.iter().map(|v| v * v).sum();
        if energy <= 0.0 {
            return Err("The IR is silent in its first 1,024 taps".into());
        }
        versions.push((taps, 10.0 * energy.log10()));
    }
    let gain = if keep_level { 1.0 } else { 10f64.powf(-(versions[0].1 + versions[1].1) / 2.0 / 20.0) };
    let to_f32 = |taps: &[f64]| -> Vec<f32> { taps.iter().map(|v| (v * gain) as f32).collect() };
    let result = [to_f32(&versions[0].0), to_f32(&versions[1].0)];
    if result.iter().any(|t| !t.iter().all(|v| v.is_finite()) || t.iter().all(|&v| v == 0.0)) {
        return Err("The IR is out of range after conversion".into());
    }
    Ok(result)
}

/// A WAV file, or a 9,216-byte record saved earlier (by this tool or the updater).
pub fn prepare_file(path: &Path, keep_level: bool) -> Result<Prepared, String> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if bytes.len() == RECORD_BYTES && bytes.starts_with(b"ERIRN001") {
        let (taps, name) = parse_record(&bytes)?;
        return Ok(Prepared { taps, name, note: "Slot record file: stored as saved".into() });
    }
    let (samples, rate, channels) = read_wav(path)?;
    let taps = prepare_samples(&samples, rate, keep_level)?;
    let mut note = format!("{} Hz, {} samples", rate, samples.len());
    if channels > 1 {
        note.push_str(&format!(", {channels} channels: the first channel is used"));
    }
    if samples.len() as f64 * 48000.0 / rate as f64 > TAPS as f64 {
        note.push_str(", cut to 1,024 taps");
    }
    Ok(Prepared { taps, name: clean_name(&stem), note })
}

fn tap_bytes(taps: &[f32]) -> Vec<u8> {
    taps.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn pad(mut data: Vec<u8>) -> Vec<u8> {
    data.resize(PAGE, 0xff);
    data
}

/// The slot record (generation 1; the device stamps the real one).
pub fn build_record(taps: &[Vec<f32>; 2], slot: u8, name: &str) -> Result<Vec<u8>, String> {
    if !(1..=8).contains(&slot) {
        return Err("Expected slot 1-8".into());
    }
    if !valid_name(name) {
        return Err("Expected a name of 1-31 printable ASCII characters".into());
    }
    let ir: Vec<Vec<u8>> = taps.iter().map(|t| tap_bytes(t)).collect();
    for t in taps {
        if t.len() != TAPS || !t.iter().all(|v| v.is_finite()) || t.iter().all(|&v| v == 0.0) {
            return Err("Expected 1,024 finite taps, not all zero".into());
        }
    }
    let mut header = b"ERIRN001".to_vec();
    header.push(slot);
    header.extend_from_slice(&1u64.to_le_bytes());
    let mut field = [0u8; 32];
    field[..name.len()].copy_from_slice(name.as_bytes());
    header.extend_from_slice(&field);
    header.extend_from_slice(&Sha256::digest(&ir[0]));
    header.extend_from_slice(&Sha256::digest(&ir[1]));
    let header = pad(header);
    let mut commit = b"ERIRNC01".to_vec();
    commit.extend_from_slice(&Sha256::digest(&header));
    Ok([header, ir[0].clone(), ir[1].clone(), pad(commit)].concat())
}

/// Taps and name of a record, after checking its digests.
pub fn parse_record(record: &[u8]) -> Result<([Vec<f32>; 2], String), String> {
    if record.len() != RECORD_BYTES || !record.starts_with(b"ERIRN001") || &record[17 * PAGE..17 * PAGE + 8] != b"ERIRNC01" {
        return Err("Not a User IR slot record".into());
    }
    if record[17 * PAGE + 8..17 * PAGE + 40] != Sha256::digest(&record[..PAGE])[..]
        || record[49..81] != Sha256::digest(&record[PAGE..9 * PAGE])[..]
        || record[81..113] != Sha256::digest(&record[9 * PAGE..17 * PAGE])[..] {
        return Err("The record's checksums do not match".into());
    }
    let floats = |bytes: &[u8]| -> Vec<f32> {
        bytes.chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    };
    let name: String = record[17..49].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
    Ok(([floats(&record[PAGE..9 * PAGE]), floats(&record[9 * PAGE..17 * PAGE])], name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taps(first: f32) -> Vec<f32> {
        let mut t = vec![0.0; TAPS];
        t[0] = first;
        t
    }

    #[test]
    fn record_matches_the_documented_test_vector() {
        let record = build_record(&[taps(0.25), taps(0.5)], 1, "Test").unwrap();
        let digest: String = Sha256::digest(&record).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(digest, "6e54fa83940dbd2d84b2ae4b1928f966a829cbe88c243bef447111833323cceb");
        let (back, name) = parse_record(&record).unwrap();
        assert_eq!((back[0][0], back[1][0], name.as_str()), (0.25, 0.5, "Test"));
    }

    #[test]
    fn bad_records_and_names_are_refused() {
        assert!(build_record(&[taps(0.0), taps(0.5)], 1, "x").is_err());
        assert!(build_record(&[taps(0.25), taps(0.5)], 9, "x").is_err());
        assert!(build_record(&[taps(0.25), taps(0.5)], 1, "").is_err());
        assert!(build_record(&[taps(0.25), taps(0.5)], 1, &"x".repeat(32)).is_err());
        let mut record = build_record(&[taps(0.25), taps(0.5)], 1, "Test").unwrap();
        record[600] ^= 1;
        assert!(parse_record(&record).is_err());
        assert_eq!(clean_name("  My IR – Ünïcode.wav  "), "My IR  ncode.wav");
        assert_eq!(clean_name(&"a".repeat(40)).len(), 31);
    }

    #[test]
    fn resampling_keeps_dc_and_an_impulse_stays_an_impulse() {
        let ones = vec![1.0; 4000];
        let out = resample(&ones, 44100, 48000, TAPS);
        assert!(out[200..800].iter().all(|v| (v - 1.0).abs() < 1e-3), "{}", out[500]);
        let out = resample(&ones, 96000, 48000, TAPS);
        assert!(out[200..800].iter().all(|v| (v - 1.0).abs() < 1e-3));
        let mut impulse = vec![0.0; 100];
        impulse[10] = 1.0;
        assert_eq!(&resample(&impulse, 48000, 48000, 20)[9..12], &[0.0, 1.0, 0.0]);
    }

    #[test]
    fn prepared_taps_are_normalized_and_faded() {
        let decay: Vec<f64> = (0..3000).map(|i| 0.9f64.powi(i / 4) * if i % 2 == 0 { 1.0 } else { -0.5 }).collect();
        let [a, b] = prepare_samples(&decay, 44100, false).unwrap();
        let db = |t: &[f32]| 10.0 * t.iter().map(|&v| (v as f64).powi(2)).sum::<f64>().log10();
        assert!((db(&a) + db(&b)).abs() < 1e-3, "{} {}", db(&a), db(&b));
        assert_eq!(a[TAPS - 1], 0.0);
        let [c, _] = prepare_samples(&decay, 44100, true).unwrap();
        assert!((c[0] - 1.0).abs() < 1e-6);
        assert!(prepare_samples(&[0.0; 10], 48000, false).is_err());
        assert!(prepare_samples(&[f64::NAN], 48000, false).is_err());
    }
}
