import java.nio.charset.StandardCharsets;
public class SurProbe2 {
    static void hex(String label, String t) {
        byte[] raw = t.getBytes(StandardCharsets.ISO_8859_1);
        StringBuilder h = new StringBuilder();
        for (byte b : raw) h.append(String.format("%02x", b));
        StringBuilder u = new StringBuilder();
        for (int i = 0; i < t.length(); i++) u.append(String.format("U+%04X ", (int) t.charAt(i)));
        System.out.println(label + " units=[" + u + "] iso=" + h + " len=" + raw.length);
    }
    public static void main(String[] a) {
        hex("A+pair", "A𝐀");
        hex("pair", "𝐀");
        hex("pair+Zg", "𝐀Zg");
        hex("highOnly", "A\uD835Zg");
        hex("lowOnly", "A\udc00Zg");
    }
}
