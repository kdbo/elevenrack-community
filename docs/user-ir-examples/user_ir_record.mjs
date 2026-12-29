// Build a 9,216-byte User IR slot record from two 1,024-tap float32 files.
// Usage: node user_ir_record.mjs ir-44100.f32le ir-48000.f32le SLOT NAME > record.bin
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const PAGE = 512;
const sha256 = (data) => createHash("sha256").update(data).digest();

function pad(data) {
  const page = Buffer.alloc(PAGE, 0xff);
  data.copy(page);
  return page;
}

export function buildRecord(ir44100, ir48000, slot, name) {
  for (const taps of [ir44100, ir48000]) {
    if (taps.length !== 4096) throw new Error("Expected 1,024 float32 taps (4,096 bytes)");
    const values = Array.from({ length: 1024 }, (_, i) => taps.readFloatLE(4 * i));
    if (!values.every(Number.isFinite) || values.every((v) => v === 0))
      throw new Error("Expected finite taps, not all zero");
  }
  if (!Number.isInteger(slot) || slot < 1 || slot > 8) throw new Error("Expected slot 1-8");
  const label = Buffer.from(name, "latin1");
  if (label.length < 1 || label.length > 31 || !/^[\x20-\x7e]+$/.test(name))
    throw new Error("Expected a name of 1-31 printable ASCII characters");
  const generation = Buffer.alloc(8);
  generation.writeBigUInt64LE(1n);
  const field = Buffer.alloc(32);
  label.copy(field);
  const header = pad(Buffer.concat([Buffer.from("ERIRN001"), Buffer.from([slot]), generation, field,
                                    sha256(ir44100), sha256(ir48000)]));
  const commit = pad(Buffer.concat([Buffer.from("ERIRNC01"), sha256(header)]));
  return Buffer.concat([header, ir44100, ir48000, commit]);
}

const [, , a, b, slot, name] = process.argv;
process.stdout.write(buildRecord(readFileSync(a), readFileSync(b), Number(slot), name));
