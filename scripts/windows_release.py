"""Block MinGW HIGHLOW relocations on x64 TLS offsets (GUI3 and b201)."""
import struct


def verify_relocations(data):
    def read(fmt, offset):
        if offset < 0 or offset + struct.calcsize('<'+fmt) > len(data):
            raise ValueError('Truncated PE')
        return struct.unpack_from('<'+fmt, data, offset)

    pe, = read('I',60)
    opt = pe+24
    count, = read('H',pe+6)
    size, = read('H',pe+20)
    if (data[pe:pe+6] != b'PE\0\0d\x86' or size < 160 or read('H',opt)[0] != 0x20b
            or not read('H',opt+70)[0] & 64 or read('I',opt+108)[0] < 6):
        raise ValueError('Expected ASLR-enabled x64 PE')
    rva, length = read('II',opt+152)
    for i in range(count):
        base, raw_size, file_offset = read('III',opt+size+40*i+12)
        if base <= rva and rva+length <= base+raw_size:
            cursor = file_offset+rva-base
            break
    else:
        raise ValueError('Missing relocation section')
    end = cursor+length
    valid = 0
    while cursor < end:
        page, block = read('II',cursor)
        if block < 8 or block % 4 or cursor+block > end:
            raise ValueError('Malformed relocation block')
        for pos in range(cursor+8,cursor+block,2):
            entry, = read('H',pos)
            kind = entry >> 12
            if kind not in (0,10):
                raise ValueError(f'Unexpected x64 relocation type {kind} at RVA {page+(entry&4095):#x}')
            valid += kind == 10
        cursor += block
    if not valid:
        raise ValueError('No DIR64 relocations')
    return valid


def windows_command(features):
    command = 'export LD_BIN="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" && cargo rustc --locked --release @FEATURES@ --target x86_64-pc-windows-gnu -- -C linker="$LD_BIN" -C linker-flavor=ld.lld -L /usr/x86_64-w64-mingw32/lib -L /usr/lib/gcc/x86_64-w64-mingw32/12-win32 -C link-arg=-mi386pep -C link-arg=/usr/x86_64-w64-mingw32/lib/crt2.o -C link-arg=/usr/lib/gcc/x86_64-w64-mingw32/12-win32/crtbegin.o -C link-arg=/usr/lib/gcc/x86_64-w64-mingw32/12-win32/crtend.o -C link-arg=-lmingwex -C link-arg=-lkernel32 -C link-arg=-lmsvcrt -C link-arg=--stack=16777216'
    return command.replace("@FEATURES@", " ".join(features))
