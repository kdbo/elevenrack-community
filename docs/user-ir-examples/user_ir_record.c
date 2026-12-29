/* Build a 9,216-byte User IR slot record from two 1,024-tap float32 files.
 * Usage: user_ir_record ir-44100.f32le ir-48000.f32le SLOT NAME > record.bin
 * C99, no dependencies (includes a small SHA-256). Assumes a little-endian
 * host with IEEE 754 floats for the tap check; the record bytes are copied. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define PAGE 512
#define TAP_BYTES 4096
#define RECORD_BYTES (18 * PAGE)

static const uint32_t K[64] = {
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
};

#define ROR(x, n) ((x) >> (n) | (x) << (32 - (n)))

static void block(uint32_t h[8], const uint8_t *p)
{
    uint32_t w[64], s[8], i;
    for (i = 0; i < 16; ++i)
        w[i] = (uint32_t)p[4 * i] << 24 | (uint32_t)p[4 * i + 1] << 16 | (uint32_t)p[4 * i + 2] << 8 | p[4 * i + 3];
    for (; i < 64; ++i)
        w[i] = w[i - 16] + (ROR(w[i - 15], 7) ^ ROR(w[i - 15], 18) ^ w[i - 15] >> 3) + w[i - 7] +
               (ROR(w[i - 2], 17) ^ ROR(w[i - 2], 19) ^ w[i - 2] >> 10);
    memcpy(s, h, sizeof s);
    for (i = 0; i < 64; ++i) {
        uint32_t t1 = s[7] + (ROR(s[4], 6) ^ ROR(s[4], 11) ^ ROR(s[4], 25)) + ((s[4] & s[5]) ^ (~s[4] & s[6])) + K[i] + w[i];
        uint32_t t2 = (ROR(s[0], 2) ^ ROR(s[0], 13) ^ ROR(s[0], 22)) + ((s[0] & s[1]) ^ (s[0] & s[2]) ^ (s[1] & s[2]));
        memmove(s + 1, s, 7 * sizeof *s);
        s[4] += t1;
        s[0] = t1 + t2;
    }
    for (i = 0; i < 8; ++i)
        h[i] += s[i];
}

static void sha256(const uint8_t *data, size_t length, uint8_t out[32])
{
    uint32_t h[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
    uint8_t last[128] = {0};
    size_t full = length / 64 * 64, rest = length - full, i, tail;
    for (i = 0; i < full; i += 64)
        block(h, data + i);
    memcpy(last, data + full, rest);
    last[rest] = 0x80;
    tail = rest < 56 ? 64 : 128;
    for (i = 0; i < 8; ++i)
        last[tail - 1 - i] = (uint8_t)((uint64_t)length * 8 >> 8 * i);
    for (i = 0; i < tail; i += 64)
        block(h, last + i);
    for (i = 0; i < 32; ++i)
        out[i] = (uint8_t)(h[i / 4] >> (24 - 8 * (i % 4)));
}

static int taps_ok(const uint8_t *taps)
{
    int i, nonzero = 0;
    for (i = 0; i < 1024; ++i) {
        float v;
        memcpy(&v, taps + 4 * i, 4);
        if (!isfinite(v))
            return 0;
        nonzero |= v != 0;
    }
    return nonzero;
}

/* Returns 0 and fills record, or -1 for invalid input. */
int build_record(const uint8_t ir_44100[TAP_BYTES], const uint8_t ir_48000[TAP_BYTES], int slot,
                 const char *name, uint8_t record[RECORD_BYTES])
{
    size_t length = strlen(name), i;
    uint8_t *header = record, *commit = record + 17 * PAGE;
    if (!taps_ok(ir_44100) || !taps_ok(ir_48000) || slot < 1 || slot > 8 || length < 1 || length > 31)
        return -1;
    for (i = 0; i < length; ++i)
        if (name[i] < 0x20 || name[i] > 0x7e)
            return -1;
    memset(record, 0xff, RECORD_BYTES);
    memcpy(header, "ERIRN001", 8);
    header[8] = (uint8_t)slot;
    memset(header + 9, 0, 8 + 32);
    header[9] = 1; /* generation 1, little endian */
    memcpy(header + 17, name, length);
    sha256(ir_44100, TAP_BYTES, header + 49);
    sha256(ir_48000, TAP_BYTES, header + 81);
    memcpy(record + PAGE, ir_44100, TAP_BYTES);
    memcpy(record + 9 * PAGE, ir_48000, TAP_BYTES);
    memcpy(commit, "ERIRNC01", 8);
    sha256(header, PAGE, commit + 8);
    return 0;
}

static int load(const char *path, uint8_t data[TAP_BYTES])
{
    FILE *file = fopen(path, "rb");
    int ok = file && fread(data, 1, TAP_BYTES, file) == TAP_BYTES && fgetc(file) == EOF;
    if (file)
        fclose(file);
    return ok;
}

int main(int argc, char **argv)
{
    static uint8_t a[TAP_BYTES], b[TAP_BYTES], record[RECORD_BYTES];
    if (argc != 5 || !load(argv[1], a) || !load(argv[2], b) ||
        build_record(a, b, atoi(argv[3]), argv[4], record) != 0) {
        fprintf(stderr, "usage: user_ir_record ir-44100.f32le ir-48000.f32le SLOT NAME\n");
        return 1;
    }
    fwrite(record, 1, sizeof record, stdout);
    return 0;
}
