import java.nio.charset.StandardCharsets;
import java.util.Base64;
public class EscProbe {
    static void b64(String label, String t) {
        byte[] raw = t.getBytes(StandardCharsets.ISO_8859_1);
        StringBuilder hex = new StringBuilder();
        for (byte b : raw) hex.append(String.format("%02x", b));
        try {
            byte[] out = Base64.getUrlDecoder().decode(t);
            StringBuilder oh = new StringBuilder();
            for (byte b : out) oh.append(String.format("%02x", b));
            System.out.println("B64[" + label + "] iso=" + hex + " -> " + oh);
        } catch (Exception e) {
            System.out.println("B64[" + label + "] iso=" + hex + " -> EX:" + e.getMessage());
        }
    }
    public static void main(String[] a) {
        b64("Lg==", "Łg==");
        b64("Zlongs", "Zſ");
        b64("kelvin5", "abKcd");
        b64("longs1", "ſ");
        b64("boldA1", "𝐀");
        b64("AboldA", "A𝐀");
        b64("dottedI", "İg==");
        b64("dotlessI", "ıg==");
        b64("latin1_ff", "ÿg==");
    }
}
