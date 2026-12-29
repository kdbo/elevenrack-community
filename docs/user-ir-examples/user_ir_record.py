"""Build a 9,216-byte User IR slot record from two 1,024-tap float32 files.

Usage: user_ir_record.py ir-44100.f32le ir-48000.f32le SLOT NAME > record.bin
"""
import hashlib
import math
from pathlib import Path
import struct
import sys

PAGE = 512


def pad(data):
    return data + b'\xff' * (PAGE - len(data))


def build_record(ir_44100, ir_48000, slot, name):
    for taps in (ir_44100, ir_48000):
        values = struct.unpack('<1024f', taps)  # also checks the length: 4,096 bytes
        if not all(math.isfinite(v) for v in values) or not any(values):
            raise ValueError('Expected finite taps, not all zero')
    if not 1 <= slot <= 8:
        raise ValueError('Expected slot 1-8')
    label = name.encode('ascii')
    if not 1 <= len(label) <= 31 or any(not 0x20 <= b <= 0x7e for b in label):
        raise ValueError('Expected a name of 1-31 printable ASCII characters')
    header = pad(b'ERIRN001' + bytes([slot]) + struct.pack('<Q', 1) + label.ljust(32, b'\0')
                 + hashlib.sha256(ir_44100).digest() + hashlib.sha256(ir_48000).digest())
    commit = pad(b'ERIRNC01' + hashlib.sha256(header).digest())
    return header + ir_44100 + ir_48000 + commit


if __name__ == '__main__':
    record = build_record(Path(sys.argv[1]).read_bytes(), Path(sys.argv[2]).read_bytes(),
                          int(sys.argv[3]), sys.argv[4])
    sys.stdout.buffer.write(record)
