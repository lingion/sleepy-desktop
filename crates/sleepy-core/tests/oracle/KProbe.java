import java.util.regex.*;
public class KProbe {
    public static void main(String[] a) {
        Pattern p = Pattern.compile("^#/?share=([A-Za-z0-9_-]+={0,2})(?:&.*)?$", Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE);
        String[] inputs = {"#share=abKcd", "#share=K", "#share=ſg==", "#share=İg==", "#share=ıg=="};
        for (String s : inputs) {
            Matcher m = p.matcher(s);
            boolean ok = m.matches();
            StringBuilder cps = new StringBuilder();
            for (int i = 0; i < s.length(); i++) cps.append(String.format("U+%04X ", (int) s.charAt(i)));
            System.out.println("EXTRACT[" + cps + "] matches=" + ok + (ok ? " g1.cp=" + Integer.toHexString(m.group(1).codePointAt(0)) + " g1=" + m.group(1) : ""));
        }
    }
}
