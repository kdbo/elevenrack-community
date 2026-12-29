# Eleven Rack Community

Independent tools and documentation for the Avid Eleven Rack running custom firmware 2.0.2. This project is unaffiliated with Avid.

[Download releases](https://github.com/kdbo/elevenrack-community/releases) · [Standalone User IR Loader](tools/user-ir-loader/README.md) · [MIDI CC Reference fix](docs/midi-cc-reference.md) · [Editor integration](docs/user-ir-editor-integration.md)

## Load your first cabinet IR

The standalone loader needs custom firmware **2.0.2 b150 or later**. Stock 2.0.1 has no User IR slots. Installing the loader alone leaves the firmware unchanged.

1. Download the **User IR Loader** for Windows 10/11 x64, Linux x86-64 or macOS Universal (Intel and Apple Silicon). Extract the archive first.
2. Connect one Eleven Rack, close other MIDI applications and launch the loader. If no slots appear, check that the Rig MIDI port is available.
3. Choose an empty slot. Before replacing a slot, use **Save** to keep a local backup. Every rig referencing that slot will use the replacement.
4. Choose **Upload** and select a WAV file. Wait for the slot name to appear.
5. On the rack, select **User IR** in CAB. Use the mic selector to pick the slot. Save the rig to remember that choice.

## For editor developers

Start with the [device UUID](docs/user-ir-editor-integration.md#device-uuid) and [Rig MIDI messages](docs/user-ir-editor-integration.md#rig-midi-sysex). The guide includes slot discovery, WAV conversion, transfer and readback, plus a test vector. The [Python client](docs/user-ir-examples/user_ir_sysex.py) and [Rust loader](tools/user-ir-loader/src) demonstrate the protocol.

## Release files

Check the archive against the SHA256SUMS file for that release. GitHub's automatic source archives contain the loader and documentation. Choose a platform archive to run the application.
