# Eleven Rack 2.0.1 Restore

**You can install 2.0.1 directly over a running 2.0.2.** Start with the Eleven Rack powered on normally. There is no need to enter bootloader mode first. This application contains only the original 2.0.1 firmware. It also supports older firmware and recovery when the unit is already in update mode. It leaves a running 2.0.1 untouched.

## Before you downgrade

1. Back up your rigs in your editor. For rigs that must work on stock firmware, also save a copy with a stock cabinet.
2. Close the editor. Open the standalone User IR Loader and note the device UUID. For each occupied slot, choose **Save** and keep the resulting .bin file with its slot number. Check that the files are present before continuing. This restore tool does not back up slots.
3. Close the loader, DAW and other MIDI or USB audio applications. Connect one Eleven Rack directly by USB and use steady mains power.

## Install

Extract the archive, open **Eleven Rack v2.0.1 Restore** and check the detected firmware. Select **Install firmware 2.0.1**, review the confirmation and start. Keep power and USB connected through the restart. Wait for the updater to confirm 2.0.1. If it reports an error, keep the log and check the device state before trying again.

## What changes

Stock 2.0.1 has no User IR selector, custom UUID or MIDI CC Reference scroll fix. Avoid scrolling past RIG INPUT SELECT. Stored rigs refer to slot numbers and do not contain the IR audio. Do not rely on the internal slots surviving a downgrade.

If you return to 2.0.2 from stock, the custom updater assigns a **new UUID**. Treat it as a new device in your editor. Open the loader, check all slots and upload missing .bin backups to their original numbers before recalling the corresponding rigs.

The direct 2.0.2 to 2.0.1 path has been tested in simulation. Physical downgrade testing of this release is pending.

## Packages

- **macOS Universal** includes Intel and Apple Silicon. The current release is signed with Developer ID and notarized by Apple.
- **Windows 10/11 x64** requires the Avid Eleven Rack driver 1.1.12 for firmware updates. Use a physical computer. USB mode changes have caused crashes in VirtualBox. The executables are unsigned.
- **Linux x86-64** requires glibc 2.36 or later and ALSA MIDI for the loader. For firmware updates, install the included 50-elevenrack.rules in /etc/udev/rules.d/, reload the udev rules and reconnect the device before starting.

Check SHA256SUMS before use. If the operating system blocks an executable, verify its source and your local security policy.
