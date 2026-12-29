"""Create the 44.1 kHz and 48 kHz tap files for one User IR slot with FFmpeg.

Writes ir-44100.f32le and ir-48000.f32le (1,024 float32 taps each) into a new
directory: resampled, cut to 1,024 taps with a 64-tap fade, and by default
normalized so the mean energy of both versions is 0 dB.
"""
import argparse
import json
import math
from pathlib import Path
import struct
import subprocess

TAPS = 1024
FADE = 64
RATES = (44100, 48000)


def decode(source, rate):
    """Mono samples of `source` at `rate`, resampled by FFmpeg."""
    raw = subprocess.check_output([
        'ffmpeg', '-v', 'error', '-i', str(source), '-map', '0:a:0',
        '-ar', str(rate), '-c:a', 'pcm_f32le', '-f', 'f32le', '-',
    ])
    return [value for (value,) in struct.iter_unpack('<f', raw)]


def prepare(source, output, normalize=True):
    info = json.loads(subprocess.check_output([
        'ffprobe', '-v', 'error', '-select_streams', 'a:0', '-of', 'json',
        '-show_entries', 'stream=sample_rate,channels', str(source),
    ]))
    stream, = info['streams']
    if stream['channels'] != 1:
        raise ValueError('Expected a mono IR; choose a channel or downmix first')
    source_rate = int(stream['sample_rate'])
    versions = {}
    for rate in RATES:
        samples = decode(source, rate)
        if not samples or not all(math.isfinite(value) for value in samples):
            raise ValueError('Expected a nonempty IR with finite samples')
        # FFmpeg keeps DC gain for audio; an IR must keep its filter gain.
        gain = source_rate / rate
        taps = [value * gain for value in samples[:TAPS]]
        taps.extend([0.0] * (TAPS - len(taps)))
        for i in range(FADE):
            taps[TAPS - FADE + i] *= 0.5 * (1 + math.cos(math.pi * (i + 1) / FADE))
        energy = sum(value * value for value in taps)
        if energy <= 0:
            raise ValueError('The IR is silent in the 1,024-tap window')
        versions[rate] = (taps, 10 * math.log10(energy))
    gain = 1.0
    if normalize:
        mean_db = sum(db for _, db in versions.values()) / len(versions)
        gain = 10 ** (-mean_db / 20)
    output.mkdir()
    for rate, (taps, _) in versions.items():
        (output / f'ir-{rate}.f32le').write_bytes(struct.pack('<1024f', *(v * gain for v in taps)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='mono WAV')
    parser.add_argument('output', type=Path, help='new directory for both tap files')
    parser.add_argument('--no-normalize', action='store_true', help='keep the source level')
    args = parser.parse_args()
    prepare(args.source, args.output, normalize=not args.no_normalize)
