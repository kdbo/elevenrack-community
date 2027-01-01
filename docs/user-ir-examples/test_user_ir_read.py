"""Offline READ tests. No Rack, MIDI library or audio files required."""
import hashlib
from pathlib import Path
import struct
import tempfile
import unittest

from user_ir_record import build_record
from user_ir_sysex import CHUNK, Slots, SysexError, pack, unpack


def example():
    def taps(value):
        return struct.pack('<f', value) + bytes(4092)
    return build_record(taps(0.25), taps(0.5), 1, 'Test')


def reader(record, change=lambda index, part: part):
    """Reply to READ requests with chunks of a synthetic slot."""
    def send(frame):
        nonlocal reply
        assert frame[:7] == bytes.fromhex('f0 13 0b 00 01 79 66')
        _, hi, lo = unpack(frame[7:-1])
        index = hi << 7 | lo
        data = record[index * CHUNK:(index + 1) * CHUNK]
        part = change(index, bytes([hi, lo]) + pack(data))
        reply = bytes.fromhex('f0 13 0b 00 12 79 66 00') + part + b'\xf7'

    reply = None
    return Slots(send, lambda timeout: reply)


class ReadTests(unittest.TestCase):
    def test_documented_vector(self):
        data = reader(example()).read(1)
        self.assertEqual(hashlib.sha256(data).hexdigest(),
                         '6e54fa83940dbd2d84b2ae4b1928f966a829cbe88c243bef447111833323cceb')

    def test_stamped_generation_and_padded_last_reply(self):
        record = bytearray(example())
        struct.pack_into('<Q', record, 9, 42)
        record[8712:8744] = hashlib.sha256(record[:512]).digest()

        def pad(i, part):
            return part[:2] + pack(unpack(part[2:]).ljust(CHUNK, b'\xff'))

        self.assertEqual(reader(record, pad).read(1), record)

    def test_bad_chunks(self):
        for index in (0, 1, 82):
            for change in (lambda part: b'', lambda part: part[:-1],
                           lambda part: bytes([0, index + 1]) + part[2:]):
                with self.subTest(index=index), self.assertRaises(SysexError):
                    reader(example(), lambda i, part: change(part) if i == index else part).read(1)

    def test_wrong_slot_or_corrupt_record(self):
        with self.assertRaises(SysexError):
            reader(example()).read(2)
        for offset in (0, 17, 512, 4608, 8704, 8712):
            record = bytearray(example())
            record[offset] ^= 1
            with self.subTest(offset=offset), self.assertRaises(SysexError):
                reader(record).read(1)

    def test_backup_only_after_verified_read(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'slot.bin'
            with self.assertRaises(SysexError):
                reader(example()[:-1]).backup(1, path)
            self.assertFalse(path.exists())
            reader(example()).backup(1, path)
            self.assertEqual(path.read_bytes(), example())
            with self.assertRaises(FileExistsError):
                reader(example()).backup(1, path)


if __name__ == '__main__':
    unittest.main()
