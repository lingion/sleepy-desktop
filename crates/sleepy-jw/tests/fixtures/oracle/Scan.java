import java.util.*;
import java.util.regex.Pattern;

public class Scan {
    static List<int[]> ranges(java.util.function.IntPredicate pred, int max) {
        List<int[]> out = new ArrayList<>();
        int lo = -1;
        for (int c = 0; c <= max; c++) {
            if (pred.test(c)) {
                if (lo < 0) lo = c;
            } else if (lo >= 0) {
                out.add(new int[]{lo, c - 1});
                lo = -1;
            }
        }
        if (lo >= 0) out.add(new int[]{lo, max});
        return out;
    }

    static void emit(StringBuilder sb, String key, List<int[]> rs) {
        sb.append("  \"").append(key).append("\": [");
        for (int i = 0; i < rs.size(); i++) {
            sb.append(i == 0 ? "" : ", ").append("[").append(rs.get(i)[0]).append(",").append(rs.get(i)[1]).append("]");
        }
        sb.append("]");
    }

    static String cp(int c) {
        return new String(Character.toChars(c));
    }

    public static void main(String[] args) throws Exception {
        System.out.println("java.version=" + System.getProperty("java.version"));
        System.out.println("java.vendor=" + System.getProperty("java.vendor"));
        Pattern start = Pattern.compile("[\\p{L}\\p{Nl}_$]");
        Pattern part = Pattern.compile("[\\p{L}\\p{Nl}\\p{Mn}\\p{Mc}\\p{Nd}\\p{Pc}$\\u200C\\u200D]");
        StringBuilder sb = new StringBuilder("{\n");
        // char-domain (single UTF-16 unit): the mask lexer asks these per Char.
        emit(sb, "char_isWhitespace_or_isSpaceChar", ranges(c -> Character.isWhitespace((char) c) || Character.isSpaceChar((char) c), 0xFFFF));
        sb.append(",\n");
        emit(sb, "char_isDigit", ranges(c -> Character.isDigit((char) c), 0xFFFF));
        sb.append(",\n");
        emit(sb, "char_isLetter", ranges(c -> Character.isLetter((char) c), 0xFFFF));
        sb.append(",\n");
        emit(sb, "char_isLetterOrDigit", ranges(c -> Character.isLetterOrDigit((char) c), 0xFFFF));
        sb.append(",\n");
        // codepoint-domain: the regex classes as java.util.regex resolves them.
        emit(sb, "jsIdentifierStart", ranges(c -> start.matcher(cp(c)).matches(), 0x10FFFF));
        sb.append(",\n");
        emit(sb, "jsIdentifierPart", ranges(c -> part.matcher(cp(c)).matches(), 0x10FFFF));
        sb.append(",\n");
        // Character.digit(cp, 10) mapping for Integer.parseInt parity (Unicode Nd).
        sb.append("  \"char_digit10\": [");
        boolean first = true;
        for (int c = 0; c <= 0xFFFF; c++) {
            int d = Character.digit((char) c, 10);
            if (d >= 0) {
                sb.append(first ? "" : ", ").append("[").append(c).append(",").append(d).append("]");
                first = false;
            }
        }
        sb.append("]\n}");
        java.nio.file.Files.writeString(java.nio.file.Path.of(args[0]), sb.toString());
    }
}