// Build a 9,216-byte User IR slot record from two 1,024-tap float32 files.
// Usage: java UserIrRecord.java ir-44100.f32le ir-48000.f32le SLOT NAME > record.bin
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.Arrays;

public final class UserIrRecord {
    static final int PAGE = 512;

    static byte[] sha256(byte[] data) throws Exception {
        return MessageDigest.getInstance("SHA-256").digest(data);
    }

    static byte[] pad(byte[] data) {
        byte[] page = new byte[PAGE];
        Arrays.fill(page, (byte) 0xff);
        System.arraycopy(data, 0, page, 0, data.length);
        return page;
    }

    static byte[] buildRecord(byte[] ir44100, byte[] ir48000, int slot, String name) throws Exception {
        for (byte[] taps : new byte[][] {ir44100, ir48000}) {
            if (taps.length != 4096) throw new IllegalArgumentException("Expected 1,024 float32 taps (4,096 bytes)");
            ByteBuffer values = ByteBuffer.wrap(taps).order(ByteOrder.LITTLE_ENDIAN);
            boolean finite = true, nonzero = false;
            for (int i = 0; i < 1024; i++) {
                float v = values.getFloat(4 * i);
                finite &= Float.isFinite(v);
                nonzero |= v != 0;
            }
            if (!finite || !nonzero) throw new IllegalArgumentException("Expected finite taps, not all zero");
        }
        if (slot < 1 || slot > 8) throw new IllegalArgumentException("Expected slot 1-8");
        if (!name.matches("[\\x20-\\x7e]{1,31}"))
            throw new IllegalArgumentException("Expected a name of 1-31 printable ASCII characters");
        ByteBuffer header = ByteBuffer.allocate(113).order(ByteOrder.LITTLE_ENDIAN);
        header.put("ERIRN001".getBytes(StandardCharsets.US_ASCII)).put((byte) slot).putLong(1);
        header.put(Arrays.copyOf(name.getBytes(StandardCharsets.US_ASCII), 32));
        header.put(sha256(ir44100)).put(sha256(ir48000));
        byte[] headerPage = pad(header.array());
        ByteArrayOutputStream commit = new ByteArrayOutputStream();
        commit.write("ERIRNC01".getBytes(StandardCharsets.US_ASCII));
        commit.write(sha256(headerPage));
        ByteArrayOutputStream record = new ByteArrayOutputStream();
        record.write(headerPage);
        record.write(ir44100);
        record.write(ir48000);
        record.write(pad(commit.toByteArray()));
        return record.toByteArray();
    }

    public static void main(String[] args) throws Exception {
        byte[] record = buildRecord(Files.readAllBytes(Path.of(args[0])), Files.readAllBytes(Path.of(args[1])),
                                    Integer.parseInt(args[2]), args[3]);
        System.out.write(record);
        System.out.flush();
    }
}
