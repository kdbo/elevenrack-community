# Eleven Rack User IR slots: integration guide for editors

For developers of Eleven Rack editors on macOS, Linux and Windows. The protocol described here was documented on **2.0.2 b153** and is used by **b190**. The compatibility notes cover b150–b152. Use the Rig MIDI port on all platforms.

## First connection

Send a read-only INFO request in hex.

```text
F0 13 0B 00 01 79 60 F7
```

Check the reply header and status before parsing the body. For protocol 1, bytes 0–6 of the body carry protocol, build, provisioning, readiness and slot mask. Unpack the optional tail into exactly 16 UUID bytes. A missing UUID should leave the session unkeyed. Never reuse another unit’s cache. Treat the UUID as an identifier, not an authentication secret.

Wait for readiness before listing slots. On timeout, keep ordinary rig editing available and leave IR writes disabled. On reconnect, repeat INFO and refresh the list before accepting a write.

## Hardware observations

- **Device identification.** The updater read the device UUID through the INFO command over Rig MIDI.
- **Slot management.** Tests exercised the SysEx commands and events, including storing and erasing the active slot. The standalone loader listed the stored slots.
- **Firmware updates.** The updater backed up and restored User IR slots. The front panel displayed the backup and restore messages.
- **CAB display.** In the first b190 retest, switching from a stock cabinet to User IR displayed the slot name without turning the mic selector. This test covered a cabinet change. Refresh after an editor upload is a separate case.

## What the firmware does

- **Eight User IR slots in NAND.** They survive power cycles. The updater
  backs them up before a firmware install and writes them back afterwards.
- **Selected on the device.** The user picks cabinet **User IR**. The Mic Type
  control then selects slot 1, 2, … up to the highest used slot. The display
  shows the slot's name. An unused slot in between shows `Empty`.
- **Two sample rates per slot.** Each slot holds the same IR twice, once for
  44.1 kHz and once for 48 kHz. The device picks the version for its clock by
  itself: 44.1 or 88.2 kHz uses the 44.1 kHz version, 48 or 96 kHz the 48 kHz
  version.
- **Rigs store the slot number, not the IR.** A saved rig remembers "User IR,
  slot 3". Replace the IR in slot 3 and every rig that uses slot 3 sounds
  different. Tell your users this.
- **Startup.** The slots open about 30 seconds after power-on. Until then a
  rig with a User IR plays a fallback IR, then switches to the slot's IR
  automatically.
- **Changes take effect at once (b151+).** Storing the slot that is playing
  reloads it: the new IR is heard and its name shown. Erasing the slot that
  is playing first moves Mic Type to the nearest filled slot below it, or
  above it when there is none below. When no other slot is filled, the old
  IR keeps playing until the user picks another cabinet.
- **Panel names stay current (b152+, not yet confirmed on hardware).** After
  every store or erase the panel learns the slot's new name, or `Empty`. On
  b151 the panel can briefly show the old name of a slot that was changed
  while another one played.
- **Popup during firmware updates (b153).** While the updater backs up and
  restores the slots, the panel shows "Backing up User IRs" or "Restoring
  User IRs". Leave the slots alone while an update runs.

## Device UUID

Every Eleven Rack running custom firmware has a **device UUID**: a random
UUIDv4 that identifies that one unit. The updater writes it into the
firmware while installing: it keeps the UUID the unit already has, or gives
a unit without one (stock 2.0.1) a new one. After the restart it checks that
the unit reports that UUID. It ties the User IR slots and their backups to
the unit.

For editors the UUID is a stable key:

- **Recognize the unit.** It is the same over USB ports, reboots and
  custom firmware updates that retain the UUID. Downgrading to stock 2.0.1 removes access to the UUID. A subsequent 2.0.2 install from stock assigns a new UUID. Ask the user before associating old backups with it.
- **Key your local data by it.** Use it for the IR library cache, the slot
  list and the backups that belong to this unit.

INFO (`60`) returns it: 16 bytes in RFC 4122 order (the usual text form,
`xxxxxxxx-xxxx-4xxx-…`), packed. A unit without a UUID sends INFO without it.

## Rig MIDI SysEx

### Find the Rig MIDI ports on your system

**Identify the MIDI input and output that communicate with the internal rig.** Port labels and ordering depend on the driver and local configuration. “Rig” describes the function. The word may be absent from both names.

1. List the available MIDI inputs and outputs separately. With the device idle, compare the lists before and after connecting one Eleven Rack. Its external DIN interface can appear alongside the internal control interface.
2. Let the user select a candidate pair belonging to the Rack. The input and output indices can differ. Open the input with SysEx reception enabled before sending anything.
3. On compatible firmware, send the [read-only INFO request](#first-connection) to the selected output. Check for a matching device byte, reply type `12`, command `60`, success status and a valid protocol-1 body on the selected input. Show the reported UUID when present.
4. If there is no valid reply, leave writes disabled. Check port availability, exclusive access by another application, SysEx filtering and the firmware version. Try another pair belonging to the Rack. Never test a connection by writing or erasing a slot.

Revalidate the pair after reconnecting. The [Python example](user-ir-examples/user_ir_sysex.py) asks for both port indices. Run it with `info` to check a connection. Any MIDI library that supports SysEx can implement this exchange.

```
F0 13 0B dd kk 79 cc <payload> F7
```

- `dd`: the device byte. Send `00`; the reply echoes it.
- `kk`: `01` request, `12` reply, `02` event from the device.
- `cc`: the command.
- Every reply starts with a status byte: 0 ok, 1 busy (ask again), 2 not
  ready, 3 bad request, 4 refused, 5 failed, 6 unsupported.

Numbers are 7-bit:

| Type | Encoding |
|---|---|
| u14 | 2 bytes, high 7 bits first |
| u28 | 4 bytes, high 7 bits first |
| Name | A length byte followed by ASCII |

**Request payloads are always packed** in groups of 7 bytes: a mask byte with
the high bits, then the 7 low-bit bytes. Reply and event payloads are not
packed, except the UUID and the record data.

| cc | Request (before packing) | Reply after the status byte |
|---|---|---|
| `60` INFO | – | protocol version 1, build u14, provisioning status, ready, present mask u14, UUID (16 bytes, packed) |
| `61` LIST | slot | slot, filled flag, generation u28, name |
| `62` BEGIN | – | cursor u14 = 0 (starts an upload) |
| `63` DATA | chunk u14, then 112 record bytes (32 in the last of 83 chunks) | cursor u14 |
| `64` STORE | slot | – (queued; the result arrives as event `6a`) |
| `65` STATUS | – | store status, detail, slot, cursor u14 |
| `66` READ | slot, chunk u14 | chunk u14, the chunk's record bytes (packed). Chunk 0 answers "busy" until the device has read the slot; then ask again. |
| `67` ERASE | slot | – (queued; the result arrives as event `6a`) |
| `6b` POPUP (b153) | 0 off, 1 "Restoring User IRs", 2 "Backing up User IRs" | – (used by the updater; editors do not need it) |

**Events** (`kk` = `02`):

| cc | When | Payload |
|---|---|---|
| `68` | The slots are open after power-on | present mask u14 |
| `69` | A User IR was loaded (Mic Type, rig load, startup; b151+ also after a store of the playing slot) | slot, name |
| `6a` | A store or erase finished, whoever started it | slot, result (0 ok, 4 refused, 5 failed), detail, present mask u14, generation u28 (0 for an empty slot from b151), name |

Mic Type changes, also the move after an erase, additionally arrive as the
stock parameter notification `F0 13 0B 0F 02 11 06 16 …`.

**Behaviour:**

- **One request at a time.** The device answers every request exactly once.
  Wait for the reply before sending the next request.
- **Before the slots open** INFO answers, and the slot commands answer 2 (not
  ready). Wait for event `68`, or ask INFO again about once a second.
- **While a store or erase is queued** the other slot commands answer 1
  (busy).
- **Upload and read share one buffer.** BEGIN ends a running read, and READ
  chunk 0 ends a running upload, so the last one started wins.
- **Selecting a slot** from the host uses the normal Avid parameter messages:
  Cab Type = User IR, then Mic Type position = slot − 1. The device answers
  with event `69`.
- **Speed on hardware.** Reading a slot takes about 0.5 s, upload plus store
  about 2 s, an erase about 1 s.
- **Long SysEx in pieces.** Some MIDI APIs deliver a message in parts. Join
  incoming bytes from `F0` to `F7` before parsing.

## Version check

Send INFO (`60`):

- **No reply:** check the Rig MIDI connection first. Stock firmware and
  custom builds before 150 do not implement this request.
- **Reply:** check protocol version 1 and a build of at least 150.
- **Ready flag 0:** the slots are not open yet. Ask again about once a
  second. The provisioning status tells how far the device is: 0–2 and 8
  mean still busy, 3 and 4 fine, 5 refused, 6 or 7 failed. On 5–7 the slots
  will not open: stop and report the problem.

Builds 150–153 differ only as listed under "What the firmware does".

Build 149 offered the slots only through USB control requests, on macOS and
Linux. This guide does not describe that route; ask users of b149 to update.

## The slot list

Send LIST (`61`) for slots 1–8, or take the filled slots from INFO's present
mask (bit 0 is slot 1, bit 7 is slot 8). Keep the list current from the `6a`
events: they come for every store and erase, also those started on another
computer or by the updater. Cache the list by UUID.

## Preparing an IR file

Do the conversion in the editor. The device only accepts finished records.

1. **Decode** a mono WAV to floating-point samples. PCM16, PCM24 and PCM32
   are divided by 2^(bits−1); float32 and float64 are used as-is. Reject
   silent files and non-finite samples. For stereo, ask the user which
   channel to use, or whether to downmix.
2. **Resample** separately to **44,100 Hz** and **48,000 Hz** with a
   band-limited resampler. Keep the filter gain: if your resampler keeps DC
   gain for audio, multiply the result by input rate ÷ output rate. If a file
   already has the target rate, use it unchanged.
3. **Cut to 1,024 taps.** Keep the start of the response. Zero-pad shorter
   IRs. Fade out the last 64 taps: multiply tap `960 + i` by
   `0.5 · (1 + cos(π · (i + 1) / 64))` for i = 0…63.
4. **Normalize (default on).** Compute each version's energy in dB:
   `10 · log10(Σ tap²)`. Apply one common gain to both versions so that the
   mean of the two energies becomes 0 dB. At 0 dB a User IR plays about as
   loud as the stock cabinets. Offer a **"No normalization"** checkbox that
   skips this step.
5. **Name** the IR with 1–31 printable ASCII characters (`0x20`–`0x7e`).
   Default to the file name. The display shows about 20 characters.

[`prepare_both.py`](user-ir-examples/prepare_both.py) does steps 1–4 with
FFmpeg. The reference converter is the User IR Loader's
[`src/record.rs`](../tools/user-ir-loader/src/record.rs): Kaiser-windowed
sinc, and it writes the complete record. Against FFmpeg it differs by −82 dB
at the same rate and −42 dB after resampling, almost all of that in the
first 16 taps.

## Record format

One slot record is **9,216 bytes**: 18 pages of 512 bytes.

| Page | Contents |
|---|---|
| 0 | Header, padded with `0xff` to 512 bytes |
| 1–8 | 44.1 kHz version: 1,024 float32 little-endian taps (4,096 bytes) |
| 9–16 | 48 kHz version: 1,024 float32 little-endian taps |
| 17 | Commit: `ERIRNC01` + SHA-256 of page 0 (all 512 bytes), padded with `0xff` |

The header has this layout:

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | `ERIRN001` |
| 8 | 1 | slot, 1–8 |
| 9 | 8 | generation, u64 little endian; send 1 |
| 17 | 32 | name, ASCII, zero-padded |
| 49 | 32 | SHA-256 of pages 1–8 |
| 81 | 32 | SHA-256 of pages 9–16 |

**Taps and generation:**

- Taps are in normal time order; the device reverses them itself.
- All taps must be finite, and at least one must be nonzero.
- The device replaces the generation with its own counter, so always send 1.

## Storing a slot

Storing writes NAND. Ask the user to confirm, and say that rigs using that
slot will change.

1. Send BEGIN (`62`). The cursor is now 0.
2. Send the 9,216 record bytes in 83 DATA (`63`) messages: chunk index 0–82
   and 112 bytes each, 32 in the last one. Each reply carries the cursor.
   - A repeated chunk with the same bytes is accepted, so after a lost reply
     you can send the chunk again.
   - A chunk past the cursor (a gap) is refused.
3. Send STORE (`64`) with the slot number. Status 0 means the store is
   queued.
4. Wait up to 60 s for event `6a` of that slot. Result 0 means done; the
   slot's bit is set in the present mask. Result 4 (refused) or 5 (failed)
   comes with a detail: 1 means the record was incomplete, 4 means its
   checks failed, 2 means the write failed, 3 means the slot did not verify
   afterwards. If you missed the event, ask STATUS (`65`): store status 1
   means queued, 2 done, 3 refused, 4 failed, followed by the same detail.

The new record goes into the slot's other copy, the older one, which the
device erases first. The current copy stays untouched, so a failed store
leaves the current IR in place.

From b151 a store of the playing slot reloads it. On b150, turn Mic Type
away from the slot and back, or reload the rig.

## Reading and erasing a slot

**Read** a slot to back it up or to show it: send READ (`66`) with the slot
and chunk 0 until it no longer answers busy, then chunks 1–82. Join the
unpacked bytes and keep the first 9,216. The result is the slot's newest
valid record, in the format above.

**Erase** with ERASE (`67`) and the slot number, then wait for event `6a`.
Ask the user to confirm first. When the erased slot was playing, the device
moves Mic Type to another slot (see "What the firmware does").

## Not available yet

- **Rename only.** Renaming means storing the whole record again.

## Example code

`docs/user-ir-examples/` contains a record builder in six languages. Each one
takes two prepared tap files and builds the 9,216-byte record:

```sh
python3 docs/user-ir-examples/prepare_both.py input.wav prepared-ir
python3 docs/user-ir-examples/user_ir_record.py prepared-ir/ir-44100.f32le prepared-ir/ir-48000.f32le 3 "Marshall 4x12" > slot3.bin
```

- [Python](user-ir-examples/user_ir_record.py)
- [Rust](user-ir-examples/user_ir_record.rs) (crate `sha2`)
- [JavaScript (Node.js)](user-ir-examples/user_ir_record.mjs)
- [Swift](user-ir-examples/user_ir_record.swift) (CryptoKit)
- [Java](user-ir-examples/UserIrRecord.java)
- [C](user-ir-examples/user_ir_record.c) (built-in SHA-256)

The SysEx protocol:

- [`user_ir_sysex.py`](user-ir-examples/user_ir_sysex.py): Python with
  python-rtmidi, all commands and events.
- [`tools/user-ir-loader`](../tools/user-ir-loader): the User IR Loader, a
  small Rust app for macOS, Windows and Linux. `src/sysex.rs` is the
  protocol, `src/record.rs` the IR conversion and record format, `src/midi.rs`
  the MIDI port (midir).

**Test vector.** For the 44.1 kHz version use tap 0 = 0.25, for the 48 kHz
version tap 0 = 0.5, and set the rest to zero. Use slot 1, name `Test` and
generation 1. The record is 9,216 bytes with this SHA-256:

`6e54fa83940dbd2d84b2ae4b1928f966a829cbe88c243bef447111833323cceb`
