import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.regex.*;

// 显式码点转义复核: Kelvin/ı/İ 折叠与 ISO_8859_1 替换、组合路径。
public class FixProbe2 {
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
        String K = "K", LATIN_CAP_L = "Ł", LONG_S = "ſ", BOLD_A = "𝐀";
        String DOTLESS_I = "ı", DOTTED_I = "İ";
        b64("Lg==", LATIN_CAP_L + "g==");
        b64("Zlongs", "Z" + LONG_S);
        b64("boldA", BOLD_A);
        b64("AboldA", "A" + BOLD_A);
        b64("abKcd", "ab" + K + "cd");
        b64("longs", LONG_S);
        Pattern full = Pattern.compile("^#/?share=([A-Za-z0-9_-]+={0,2})(?:&.*)?$", Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE);
        String[] inputs = {"#share=" + LONG_S, "#share=ab" + K + "cd", "#share=" + DOTLESS_I,
            "#share=" + DOTTED_I, "#share=Å", "#" + LONG_S + "hare=ab" + K + "cd",
            "#share=" + LATIN_CAP_L, "#share=" + BOLD_A};
        for (String s : inputs) {
            Matcher m = full.matcher(s);
            boolean ok = m.matches();
            StringBuilder cps = new StringBuilder();
            for (int i = 0; i < s.length(); i++) cps.append(String.format("U+%04X ", (int) s.charAt(i)));
            System.out.println("EXTRACT[" + cps + "] matches=" + ok + (ok ? " g1=" + m.group(1) : ""));
        }
    }
}