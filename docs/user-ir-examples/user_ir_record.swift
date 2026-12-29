// Build a 9,216-byte User IR slot record from two 1,024-tap float32 files.
// Usage: swift user_ir_record.swift ir-44100.f32le ir-48000.f32le SLOT NAME > record.bin
import CryptoKit
import Foundation

let page = 512

func pad(_ data: [UInt8]) -> [UInt8] {
    data + [UInt8](repeating: 0xff, count: page - data.count)
}

func sha256(_ data: [UInt8]) -> [UInt8] {
    Array(SHA256.hash(data: data))
}

enum RecordError: Error { case taps, slot, name }

func buildRecord(_ ir44100: [UInt8], _ ir48000: [UInt8], slot: Int, name: String) throws -> [UInt8] {
    for taps in [ir44100, ir48000] {
        guard taps.count == 4096 else { throw RecordError.taps }
        let values = stride(from: 0, to: 4096, by: 4).map { i in
            Float(bitPattern: UInt32(taps[i]) | UInt32(taps[i + 1]) << 8 | UInt32(taps[i + 2]) << 16 | UInt32(taps[i + 3]) << 24)
        }
        guard values.allSatisfy({ $0.isFinite }), values.contains(where: { $0 != 0 }) else { throw RecordError.taps }
    }
    guard (1...8).contains(slot) else { throw RecordError.slot }
    let label = Array(name.utf8)
    guard (1...31).contains(label.count), label.allSatisfy({ (0x20...0x7e).contains($0) }) else { throw RecordError.name }
    var header = Array("ERIRN001".utf8) + [UInt8(slot)]
    header += withUnsafeBytes(of: UInt64(1).littleEndian) { Array($0) }
    header += label + [UInt8](repeating: 0, count: 32 - label.count)
    header += sha256(ir44100) + sha256(ir48000)
    header = pad(header)
    let commit = pad(Array("ERIRNC01".utf8) + sha256(header))
    return header + ir44100 + ir48000 + commit
}

let args = CommandLine.arguments
let read = { (path: String) in [UInt8](FileManager.default.contents(atPath: path) ?? Data()) }
let record = try buildRecord(read(args[1]), read(args[2]), slot: Int(args[3]) ?? 0, name: args[4])
FileHandle.standardOutput.write(Data(record))
