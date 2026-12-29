# Eleven Rack User IR Loader

A small app for macOS, Windows and Linux that fills and manages the eight
User IR slots of an Eleven Rack running custom firmware 2.0.2 build 150 or
later. It talks to the device over the Rig MIDI port with the SysEx protocol
in [`docs/user-ir-editor-integration.md`](../../docs/user-ir-editor-integration.md),
and works independently of a rig editor.

- A table of slots 1–8 with the stored names; ▶ marks the slot that plays.
- **Upload…** a WAV file (converted to 1,024 taps at 44.1 and 48 kHz, faded,
  and set to 0 dB energy unless "No normalization" is checked) or a saved
  `.bin` slot record, including the updater's backups.
- **Save…** reads a slot back into a `.bin` record.
- **Remove** erases a slot. When it plays, the device moves to another slot.

Close the Eleven Rack Editor and Pro Tools first: the Windows driver can require exclusive MIDI access. The app picks the port with "Eleven" and "Rig"
in its name (macOS), else the one with "Eleven" (Windows: "Eleven Rack").

On Windows 11, Smart App Control can block the app because it is not
code-signed; there is no "Run anyway" for that, unlike SmartScreen.

Without a device, `user-ir-loader --prepare IR.wav SLOT NAME out.bin
[--no-normalize]` writes the record that an upload would send.

## Build from source

Run `cargo test --locked` and `cargo build --release --locked` inside `tools/user-ir-loader` with a current Rust toolchain. On Debian or Ubuntu install `libasound2-dev` and `pkg-config` first.

For release packages on macOS, install the Xcode command line tools and Rust via rustup. Run from the repository root with Docker running for cross builds.

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
mkdir -p extracted
python3 scripts/build_ir_loader.py --cross
```

Omit `--cross` for macOS alone. Move previous packages out of `extracted` before rebuilding.

See [hardware observations](../../docs/user-ir-editor-integration.md#hardware-observations) for the functions tested on a physical Eleven Rack.
