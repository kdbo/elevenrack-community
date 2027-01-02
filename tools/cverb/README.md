# C-Verb for embedded stereo effects

This directory contains the portable audio engine from [Twelve Rack T14 Shoreline](https://github.com/GUMMIBRI/TwelveRack/releases/tag/t14-shoreline). You can run it on a host without an Eleven Rack. This contribution leaves the community firmware, USB stack and User IR Loader unchanged.

## Listen or integrate

Compile `cverb.c` with a C99 compiler and include `cverb.h` in your audio callback. Start with one state object per independent reverb instance. Keep its storage outside the stack on embedded targets.

```c
static CVerb room;
static CVerbParams params = {
    .voice = CV_STUDIO_111, .character = CV_WARM,
    .pre_delay = 0, .decay = 64, .tone = 64, .mix = 30
};

/* One call per 16 stereo frames. Each channel is a separate float array. */
int render(const float *const in[2], float *const out[2]) {
    return cverb_process(&room, 48000, &params, in, out);
}
```

- Send finite normalized samples at 48 or 44.1 kHz. A return value of zero means the output was written. A return of one leaves the audio buffers untouched. In that case run the original effect or copy the input.
- Call `cverb_reset` on bypass, release or change of rig owner. Pass dry audio while bypassed. Each new room or rate clears at most 512 bytes per call over 32 dry blocks. The mix then ramps toward the target. Tone, Character, Decay and Pre-Delay changes leave the tail running.
- Keep parameter changes on block boundaries. Input planes may coincide and corresponding channels can be processed in place. Use distinct output planes.
- This implementation uses 16,384 bytes of persistent state per instance on a host with 32-bit floats and unsigned integers. Budget code, constants, stack, callback overhead and overlapping voices separately. Measure the worst block on the target, including room changes and rig recall.

## Controls and recall

Knob 6 on the Eleven SR page selects one of 11 positions. Position zero retains the stock path. Positions 1 through 10 select Room, Plate, Hall, Cave, Studio 111, Bright, Dark, Silo, Surf and Cloud.

Mix, Pre-Delay, Decay and Tone take values from 0 to 127. Mix 127 is fully wet and can be quieter than the input. Each Pre-Delay step adds two samples at quarter rate. Decay and Tone are centered at 64. The second knob on page two selects Off (uncolored), Warm, Vintage, Lush or Air.

`shoreline.h` is optional. It translates the T14 selector and the Eleven SR Pre-Delay word. Only use it on an identified compatible SR instance. Decode the big-endian rig bytes into a host integer first. Read Decay, Tone and Mix separately with `shoreline_dial`. An unrecognized marker falls back to the stock path. Encode only when the user explicitly changes a setting. Retain the stock Type field. Check any host-specific storage, parameter quantization and save format before enabling recall.

## How it works

The dry path stays stereo at the host rate. The wet send sums the channels and passes through two allpass decimation stages. Surf adds dispersive delay lines. Studio 111 and Cloud diffuse the attack through three unequal allpasses. Twelve sparse taps generate early reflections, then a damped four-line feedback network generates the stereo decay. The return is interpolated to the host rate and mixed with dry audio. The final insert clamps to ±1.

All ten responses are synthetic. The engine requires no room WAVs and consumes no cabinet IR slots. The source includes both tuning tables. Shoreline used the 48 kHz table. The 44.1 kHz table adjusts feedback while retaining the tap spacing in samples.

## Host test

Run from this directory with a C99 compiler.

```sh
cc -std=c99 -O2 -UNDEBUG -ffp-contract=off cverb.c test.c -lm -o test-cverb
./test-cverb
```

The test exercises every voice and character at both rates, stereo tails, reset behavior, dry in-place processing, mix ramps, invalid selections and 81,920 selector and Pre-Delay combinations. It performs no USB or MIDI operations. The host test does not establish device timing or compatibility with another firmware.

Contributed by the Twelve Rack project. Thanks to Koen de Boevé and the Eleven Rack Users community.
