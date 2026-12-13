import java.util.regex.*;

// 枚举 Kotlin RegexOption.IGNORE_CASE(= CASE_INSENSITIVE|UNICODE_CASE)下各字母的等价闭包。
public class CaseFoldProbe {
    public static void main(String[] a) {
        String letters = "share";
        for (char c : letters.toCharArray()) {
            Pattern p = Pattern.compile(String.valueOf(c), Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE);
            StringBuilder sb = new StringBuilder();
            for (int cp = 0; cp <= 0xFFFF; cp++) {
                String s = new String(Character.toChars(cp));
                if (p.matcher(s).matches()) sb.append(String.format("U+%04X ", cp));
            }
            System.out.println(c + " -> " + sb);
        }
    }
}