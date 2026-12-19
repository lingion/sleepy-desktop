public class IntProbe {
    public static void main(String[] a) {
        byte[] vals = {(byte)0xff, (byte)0x80, (byte)0xa5, 0x20, 0x0a};
        for (byte b : vals) System.out.printf("%02x -> %s%n", b, Integer.toString(b, 16));
    }
}
