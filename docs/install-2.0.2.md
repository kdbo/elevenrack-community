# Eleven Rack 2.0.2 b203 RC1 · Installation guide

Download the [b203 RC1 updater](https://github.com/kdbo/elevenrack-community/releases/tag/firmware-v2.0.2-b203-rc1) for Windows, macOS or Linux. This release candidate installs only b203. If you already installed the macOS b203 preview, you can skip this update.

The firmware locates the User IR directory when its usual flash block is unavailable. This fixes an initialization failure reported as **IR status 5, detail 11, ready 0**. It cannot repair damaged IR data. The eight slots, device UUID support, 33 original amps, selectable USB audio, MIDI CC Reference fix and CAB display fix are retained.

## Choose a USB mode

**Dedicated** is the default when there is no saved selection. Keep it to continue using your existing Eleven Rack driver. **Class Compliant** provides USB Audio Class 2 playback and recording through a compatible operating system driver.

1. Open **User Options → USB Driver Mode** on the front panel.
2. Check **Now**, then turn Scroll until **Next** shows the desired mode.
3. Press **SW1** to save. Wait for **Restart to apply**, then restart the Rack after the update has fully completed. Reopen your audio application and select the device again.

The choice survives a restart. To switch back, repeat these steps and choose Dedicated. Changing mode does not uninstall a driver. A previously installed driver can affect which device Windows exposes.

## Install

Start with one running Eleven Rack on 2.0.1 or a compatible 2.0.2 build, including b190. Save your rigs and export each User IR first. Close the editor, IR Loader, DAW and other MIDI applications. Connect directly over USB with stable mains power. Extract the archive, open the updater, verify the detected device and confirm the 2.0.2 installation. Keep power and USB connected through restart, slot restoration and final verification.

A normal installation from stock assigns a new UUID. On supported custom builds the updater reads the existing UUID and backs up User IR slots before installation. Ensure the Rig MIDI port is available. Verify the UUID and slots afterwards.

If a backup fails, stop and save the error message. Never force DFU mode to skip a backup.

**DFU recovery** is detected automatically. In DFU the updater cannot read the device UUID or back up its IRs. Use the same computer and USB port if possible. Check the proposed UUID and available local backup before confirming. Without a verified backup, existing IRs may be lost.

To downgrade, use the separate [2.0.1 Restore](https://github.com/kdbo/elevenrack-community/releases/tag/restore-v2.0.1-r3). It accepts a running 2.0.2. Export your rigs and IRs first. Stock firmware does not support User IR or the custom UUID.

## Compatibility notes

- On our Windows test system, Dedicated mode worked with Avid 1.1.11. With 1.1.12 the ASIO channel list was empty even though system audio worked. ASIO4ALL can take exclusive access and interrupt system audio.
- On Linux, check whether a custom DKMS module is loaded when testing the distribution's USB audio driver. Both drivers can appear as snd-usb-audio.
- After restarting, verify the firmware build, USB mode and existing IRs. Test a new IR in a spare slot and confirm it survives a restart.

## Packages

- **macOS Universal** includes Intel and Apple Silicon. The app is signed with Developer ID and notarized by Apple.
- **Windows 10/11 x64** uses the Avid Eleven Rack driver for this firmware updater. Class Compliant audio does not provide the firmware update transport. Use a physical computer. USB mode changes have caused crashes in VirtualBox. The executable is unsigned. If IR status 5, detail 11 persists after startup, use the macOS updater. The Windows Avid driver cannot verify this recovery condition.
- **Linux x86-64** requires glibc 2.36 or later and ALSA MIDI for the loader. For firmware updates, install the included 50-elevenrack.rules in /etc/udev/rules.d/, reload the udev rules and reconnect the device before starting.

Check SHA256SUMS before use. If the operating system blocks an executable, verify its source and your local security policy.
