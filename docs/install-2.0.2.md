# Eleven Rack 2.0.2 b190 · User IR

This updater contains only custom firmware 2.0.2 b190. It includes eight User IR slots, a device UUID, the MIDI CC Reference scroll fix and the CAB display refresh fix. It uses the original USB audio implementation.

Start with a running 2.0.1 or a compatible 2.0.2 build. Back up your rigs and any existing IR slots first. Close the editor, IR Loader, DAW and other MIDI applications. Connect one unit directly over USB, use mains power and open the extracted updater. Check the detected version, choose the 2.0.2 install button and confirm. Do not disconnect or power off during the update, restart or slot restore.

On stock 2.0.1 the updater assigns a new UUID. On supported custom builds it reads the existing UUID and backs up the User IR slots before installation. Windows needs Rig MIDI access for custom builds with slots (b150 or later). After restart, wait for the final verification and check your slots with the standalone loader.

To return to stock, use the separate **2.0.1 Restore** download. It accepts a running 2.0.2. Save your rigs and export each IR slot before downgrading. Stock has no custom UUID or User IR support.

The b190 firmware has been used on hardware. Physical installation testing of the separate single-image updater is pending.

## Packages

- **macOS Universal** includes Intel and Apple Silicon. The current release is signed with Developer ID and notarized by Apple.
- **Windows 10/11 x64** requires the Avid Eleven Rack driver 1.1.12 for firmware updates. Use a physical computer. USB mode changes have caused crashes in VirtualBox. The executables are unsigned.
- **Linux x86-64** requires glibc 2.36 or later and ALSA MIDI for the loader. For firmware updates, install the included 50-elevenrack.rules in /etc/udev/rules.d/, reload the udev rules and reconnect the device before starting.

Check SHA256SUMS before use. If the operating system blocks an executable, verify its source and your local security policy.
