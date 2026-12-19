import java.util.regex.*;
public class RegexProbe {
    public static void main(String[] a) {
        Pattern p = Pattern.compile("^#/?share=([A-Za-z0-9_-]+={0,2})(?:&.*)?$", Pattern.CASE_INSENSITIVE);
        String[] inputs = {
            "#share=abc==", "#SHARE=abc=&next=1", "#/ShArE=abc&x=#ignored",
            "#share=abc===", "#xshare=abc", "#ſhare=abc",
            "#share=abc&x\r=y", "#share=abc&xy", "#share=abc&x y", "#share=abc&x y",
            "#share=abc\n", "#share=abc\nx", "#share=abc&x=y\nz", "#share=abc\n&x=y",
            "#share=abc&x\r", "#share=abc&x", "#share=abc\r"
        };
        for (String s : inputs) {
            Matcher m = p.matcher(s);
            boolean full = m.matches();
            String shown = s.replace("\n","\\n").replace("\r","\\r").replace("","<85>").replace(" ","<2028>").replace(" ","<2029>");
            System.out.println("IN=" + shown + " matches=" + full + (full ? " g1=" + m.group(1) : ""));
        }
    }
}