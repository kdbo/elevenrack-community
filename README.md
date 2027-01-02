# Eleven Rack Community

Independent tools and documentation for the Avid Eleven Rack running custom firmware 2.0.2. This project is unaffiliated with Avid.

[Download releases](https://github.com/kdbo/elevenrack-community/releases) · [Standalone User IR Loader](tools/user-ir-loader/README.md) · [MIDI CC Reference fix](docs/midi-cc-reference.md) · [Editor integration](docs/user-ir-editor-integration.md)

## Choose the application

| Goal | Application | Instructions |
| --- | --- | --- |
| Install the User IR initialization fix with selectable USB audio | [2.0.2 b203 RC1 Updater](https://github.com/kdbo/elevenrack-community/releases/tag/firmware-v2.0.2-b203-rc1) | [Install custom firmware](docs/install-2.0.2.md) |
| Return from 2.0.2 to original firmware | [2.0.1 Restore](https://github.com/kdbo/elevenrack-community/releases/tag/restore-v2.0.1-r2) | [Downgrade and backup guide](docs/restore-2.0.1.md) |
| Manage eight slots without flashing firmware | [User IR Loader v0.1.1](https://github.com/kdbo/elevenrack-community/releases/tag/user-ir-loader-v0.1.1) | [Use the loader](tools/user-ir-loader/README.md) |

**Firmware 2.0.2 b203 RC1** is the current release candidate for Windows, macOS and Linux. It fixes a User IR initialization failure when the usual flash block is unavailable. If you already installed the macOS b203 preview, you have the same firmware.

**USB Driver Mode** defaults to Dedicated when no choice is saved. To use USB Audio Class 2, open **User Options → USB Driver Mode**, select **Class Compliant**, save with **SW1** and restart when prompted.

**You can install 2.0.1 directly over a running 2.0.2.** Save your rigs and export each IR slot before starting. Stock firmware has no custom UUID or User IR support. Installing 2.0.2 again from stock assigns a new UUID.

Each firmware updater contains only its target version. Choose the correct archive for your operating system under [Releases](https://github.com/kdbo/elevenrack-community/releases).

## User IR Loader v0.1.1

[Windows 10/11 x64](https://github.com/kdbo/elevenrack-community/releases/download/user-ir-loader-v0.1.1/ElevenRack-user-ir-loader-v0.1.1-Windows-x86_64.zip) · [macOS Universal](https://github.com/kdbo/elevenrack-community/releases/download/user-ir-loader-v0.1.1/ElevenRack-user-ir-loader-v0.1.1-macOS-Universal.zip) · [Linux x86_64](https://github.com/kdbo/elevenrack-community/releases/download/user-ir-loader-v0.1.1/ElevenRack-user-ir-loader-v0.1.1-Linux-x86_64.zip) · [SHA256SUMS](https://github.com/kdbo/elevenrack-community/releases/download/user-ir-loader-v0.1.1/SHA256SUMS)

**Windows startup fix.** If v0.1.0 closed before a window appeared, extract v0.1.1 to a new folder and run the new executable. Your rigs and IR slots stay on the Rack. No firmware update is needed to replace the loader.

### Load your first cabinet IR

The standalone loader needs custom firmware **2.0.2 b150 or later**. Stock 2.0.1 has no User IR slots. Installing the loader alone leaves the firmware unchanged.

1. Download the ZIP for your platform above and extract it. The macOS app supports both Intel and Apple Silicon.
2. Connect one Eleven Rack, close other MIDI applications and launch the loader. If no slots appear, [identify the correct MIDI ports](docs/user-ir-editor-integration.md#find-the-rig-midi-ports-on-your-system) for your setup.
3. Choose an empty slot. Before replacing a slot, use **Save** to keep a local backup. Every rig referencing that slot will use the replacement.
4. Choose **Upload** and select a WAV file. Wait for the slot name to appear.
5. On the rack, select **User IR** in CAB. Use the mic selector to pick the slot. Save the rig to remember that choice.

## For editor developers

Start with the [device UUID](docs/user-ir-editor-integration.md#device-uuid) and [Rig MIDI messages](docs/user-ir-editor-integration.md#rig-midi-sysex). The guide includes slot discovery, WAV conversion, transfer and readback, plus a test vector. The [Python client](docs/user-ir-examples/user_ir_sysex.py) and [Rust loader](tools/user-ir-loader/src) demonstrate the protocol.

## Release files

The macOS downloads linked above are signed with Developer ID and notarized by Apple. For stock recovery, choose **2.0.1 Restore r2**.

Check the archive against the SHA256SUMS file for that release. GitHub's automatic source archives contain the loader and documentation. Choose a platform archive to run the application.
