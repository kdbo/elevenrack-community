"""User IR slots over the Eleven Rack's Rig MIDI port (SysEx, firmware b150+).

Works on Windows, macOS and Linux with any MIDI library. Pass `send(frame)`
and `receive(timeout) -> frame or None` for complete SysEx messages. With
python-rtmidi:

    python3 user_ir_sysex.py info
    python3 user_ir_sysex.py list
    python3 user_ir_sysex.py store 3 slot3.bin     # writes NAND: asks first
    python3 user_ir_sysex.py read 3 backup3.bin
    python3 user_ir_sysex.py erase 3               # erases NAND: asks first
    python3 user_ir_sysex.py events                # print device events
"""
import hashlib
import sys
import time
import uuid

CHUNK = 112
RECORD_BYTES = 9216
CHUNKS = (RECORD_BYTES + CHUNK - 1) // CHUNK
STATUS = {0: 'ok', 1: 'busy', 2: 'not ready', 3: 'bad request', 4: 'refused', 5: 'failed', 6: 'unsupported'}


class SysexError(Exception):
    pass


def check_record(data, slot):
    """Verify a READ result, preserving the generation stamped by the rack."""
    if (len(data) != RECORD_BYTES or data[:8] != b'ERIRN001'
            or data[8] != slot or data[8704:8712] != b'ERIRNC01'):
        raise SysexError(f'Invalid User IR record for slot {slot}')
    for label, start, end, digest in (('header', 0, 512, 8712),
                                      ('44.1 kHz', 512, 4608, 49),
                                      ('48 kHz', 4608, 8704, 81)):
        if hashlib.sha256(data[start:end]).digest() != data[digest:digest + 32]:
            raise SysexError(f'Slot {slot}: {label} checksum mismatch')


def pack(data):
    """8-bit data as 7-bit SysEx: per group of up to 7 bytes, a mask of their high bits first."""
    out = bytearray()
    for i in range(0, len(data), 7):
        group = data[i:i + 7]
        out.append(sum((b >> 7) << j for j, b in enumerate(group)))
        out.extend(b & 0x7f for b in group)
    return bytes(out)


def unpack(data):
    out, i = bytearray(), 0
    while i < len(data):
        group = data[i + 1:i + 8]
        out.extend(b | (data[i] >> j & 1) << 7 for j, b in enumerate(group))
        i += 1 + len(group)
    return bytes(out)


def u14(data, at=0):
    return data[at] << 7 | data[at + 1]


def u28(data, at=0):
    return data[at] << 21 | data[at + 1] << 14 | data[at + 2] << 7 | data[at + 3]


def name_at(data, at):
    length = data[at]
    return data[at + 1:at + 1 + length].decode('ascii'), at + 1 + length


def parse_event(frame):
    """(name, fields) for a device event F0 13 0B dd 02 79 cc .. F7, else None."""
    if len(frame) < 8 or frame[:3] != b'\xf0\x13\x0b' or frame[4:6] != b'\x02\x79':
        return None
    cc, body = frame[6], frame[7:-1]
    if cc == 0x68:
        return 'ready', {'present': u14(body)}
    if cc == 0x69:
        return 'active', {'slot': body[0], 'name': name_at(body, 1)[0]}
    if cc == 0x6a:
        return 'slot', {'slot': body[0], 'result': STATUS.get(body[1], body[1]), 'detail': body[2],
                        'present': u14(body, 3), 'generation': u28(body, 5), 'name': name_at(body, 9)[0]}
    return None


class Slots:
    def __init__(self, send, receive, device=0x00, on_event=None, timeout=2.0):
        self.send, self.receive, self.device = send, receive, device
        self.on_event, self.timeout = on_event or (lambda name, fields: None), timeout

    def request(self, command, payload=b''):
        """One request, one reply: returns (status, body). Events arriving meanwhile go to on_event."""
        self.send(bytes((0xf0, 0x13, 0x0b, self.device, 0x01, 0x79, command)) + payload + b'\xf7')
        deadline = time.monotonic() + self.timeout
        while time.monotonic() < deadline:
            frame = self.receive(deadline - time.monotonic())
            if frame is None:
                break
            event = parse_event(frame)
            if event:
                self.on_event(*event)
            elif frame[:7] == bytes((0xf0, 0x13, 0x0b, self.device, 0x12, 0x79, command)):
                return frame[7], frame[8:-1]
        raise SysexError(f'No reply to command {command:02x}')

    def expect(self, command, payload=b''):
        status, body = self.request(command, payload)
        if status != 0:
            raise SysexError(f'Command {command:02x}: {STATUS.get(status, status)}')
        return body

    def info(self):
        body = self.expect(0x60)
        result = {'protocol': body[0], 'build': u14(body, 1), 'provisioning': body[3],
                  'ready': bool(body[4]), 'present': u14(body, 5), 'uuid': None}
        if len(body) > 7:
            result['uuid'] = uuid.UUID(bytes=unpack(body[7:]))
        return result

    def wait_ready(self, seconds=120):
        for _ in range(seconds):
            if self.info()['ready']:
                return
            time.sleep(1)
        raise SysexError('The User IR slots did not open in time')

    def list(self):
        """{slot: (name, generation)} for the filled slots."""
        slots = {}
        for slot in range(1, 9):
            body = self.expect(0x61, pack(bytes([slot])))
            if body[1] & 1:
                slots[slot] = (name_at(body, 6)[0], u28(body, 2))
        return slots

    def store(self, slot, record, wait=60):
        """Upload a 9,216-byte record and store it; returns the 'slot' event fields."""
        if len(record) != RECORD_BYTES or not 1 <= slot <= 8:
            raise ValueError('Expected slot 1-8 and a 9,216-byte record')
        results = []
        previous = self.on_event

        def collect(name, fields):
            previous(name, fields)
            if name == 'slot' and fields['slot'] == slot:
                results.append(fields)
        self.on_event = collect
        try:
            self.expect(0x62)
            for chunk in range(CHUNKS):
                data = record[CHUNK * chunk:CHUNK * chunk + CHUNK]
                self.expect(0x63, pack(bytes((chunk >> 7, chunk & 0x7f)) + data))
            self.expect(0x64, pack(bytes([slot])))
            deadline = time.monotonic() + wait
            while not results and time.monotonic() < deadline:
                frame = self.receive(1.0)
                event = frame and parse_event(frame)
                if event:
                    self.on_event(*event)
        finally:
            self.on_event = previous
        if not results:
            raise SysexError('No result for the store')
        if results[0]['result'] != 'ok':
            raise SysexError(f"Store {results[0]['result']}, detail {results[0]['detail']}")
        return results[0]

    def read(self, slot, wait=30):
        """The slot's newest valid 9,216-byte record."""
        if not 1 <= slot <= 8:
            raise ValueError('Expected slot 1-8')
        deadline = time.monotonic() + wait
        while True:
            status, body = self.request(0x66, pack(bytes((slot, 0, 0))))
            if status == 0:
                break
            if status != 1 or time.monotonic() > deadline:
                raise SysexError(f'Read: {STATUS.get(status, status)}')
            time.sleep(0.2)
        data = bytearray()
        for chunk in range(CHUNKS):
            if chunk:
                body = self.expect(0x66, pack(bytes((slot, chunk >> 7, chunk & 0x7f))))
            if len(body) < 2 or u14(body) != chunk:
                raise SysexError(f'Read: expected chunk {chunk}')
            part = unpack(body[2:])
            needed = min(CHUNK, RECORD_BYTES - len(data))
            if not needed <= len(part) <= CHUNK:
                raise SysexError(f'Read: unexpected length for chunk {chunk}')
            data += part[:needed]  # Ignore padding on the last reply.
        check_record(data, slot)
        return bytes(data)

    def backup(self, slot, path):
        """A failed MIDI read must not leave an empty backup on disk."""
        record = self.read(slot)
        with open(path, 'xb') as output:
            output.write(record)

    def erase(self, slot, wait=30):
        results = []
        previous = self.on_event
        self.on_event = lambda name, fields: (previous(name, fields), name == 'slot' and results.append(fields))
        try:
            self.expect(0x67, pack(bytes([slot])))
            deadline = time.monotonic() + wait
            while not results and time.monotonic() < deadline:
                frame = self.receive(1.0)
                event = frame and parse_event(frame)
                if event:
                    self.on_event(*event)
        finally:
            self.on_event = previous
        if not results or results[0]['result'] != 'ok':
            raise SysexError('Erase failed')
        return results[0]


def choose_port(names, direction):
    if not names:
        raise SysexError(f'No MIDI {direction} ports found')
    for i, name in enumerate(names):
        print(f'{direction} [{i}] {name}')
    answer = input(f'Choose the Rack control {direction} index (blank cancels): ').strip()
    if not answer.isdecimal() or int(answer) >= len(names):
        raise SysexError('No valid MIDI port selected')
    return int(answer)


def rtmidi_ports():
    """Choose input and output independently. Names vary by MIDI setup."""
    import rtmidi
    out, inp = rtmidi.MidiOut(), rtmidi.MidiIn()
    inp.ignore_types(sysex=False)
    inp.open_port(choose_port(inp.get_ports(), 'input'))
    out.open_port(choose_port(out.get_ports(), 'output'))

    def receive(timeout):
        deadline = time.monotonic() + max(0.0, timeout)
        while time.monotonic() < deadline:
            message = inp.get_message()
            if message and message[0][0] == 0xf0:
                return bytes(message[0])
            time.sleep(0.002)
        return None
    return lambda frame: out.send_message(list(frame)), receive


if __name__ == '__main__':
    send, receive = rtmidi_ports()
    slots = Slots(send, receive, on_event=lambda name, fields: print('event', name, fields))
    command = sys.argv[1]
    info = slots.info()
    print(info)
    if info['protocol'] != 1 or info['build'] < 150:
        raise SysexError('Unsupported protocol or firmware')
    if command in ('store', 'erase') and not info['ready']:
        raise SysexError('Slots are not ready')
    if command == 'info':
        sys.exit(0)
    elif command == 'list':
        for slot, (name, generation) in slots.list().items():
            print(f'Slot {slot}: {name} (generation {generation})')
    elif command == 'store':
        slot, record = int(sys.argv[2]), open(sys.argv[3], 'rb').read()
        if input(f'Write slot {slot}? Rigs using it will change. [y/N] ') == 'y':
            print(slots.store(slot, record))
    elif command == 'read':
        slots.backup(int(sys.argv[2]), sys.argv[3])
    elif command == 'erase':
        if input(f'Erase slot {sys.argv[2]}? [y/N] ') == 'y':
            print(slots.erase(int(sys.argv[2])))
    elif command == 'events':
        while True:
            frame = receive(1.0)
            if frame and parse_event(frame):
                print(*parse_event(frame))
