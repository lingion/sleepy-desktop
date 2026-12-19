# JDK17 Unicode oracle 生成配方

`../jdk17_unicode_scans.json` 是 mask 词法器与标识符文法的真值表,
由本目录 `Scan.java` 在真实 JDK 上扫描生成, 不是手写数据。

## 精确环境

- JDK: Eclipse Temurin 17.0.18 (OpenJDK 17.0.18, x86_64)
- 本机路径: `/Library/Java/JavaVirtualMachines/temurin-17.jdk/Contents/Home`
- Unicode 表版本: JDK17 内置 Unicode 13.0(与 Android ART 基线同代)

## 完整生成命令

```sh
JDK=/Library/Java/JavaVirtualMachines/temurin-17.jdk/Contents/Home
WORK=$(mktemp -d)
"$JDK/bin/javac" crates/sleepy-jw/tests/fixtures/oracle/Scan.java -d "$WORK"
"$JDK/bin/java" -cp "$WORK" Scan "$WORK/jdk17_unicode_scans.json"
cmp "$WORK/jdk17_unicode_scans.json" crates/sleepy-jw/tests/fixtures/jdk17_unicode_scans.json
```

在仓库根 `/Users/lingion_k/sleepy-desktop` 运行。程序 stdout 打印
`java.version=17.0.18` 与 `java.vendor=Eclipse Adoptium` 供核对。

## 实测复现记录(2026-12-13, 修复轮 1)

- `javac` + `java Scan` 重跑输出与入库夹具 `cmp` 逐字节相同(CMP-IDENTICAL)。
- sha256(两侧一致):
  `8fbef8a78a81cd4a3e73291341c3e238d25e423d1c861ec0ee189cbf7028e9c1`
- 夹具 34569 字节; 审查员此前已独立重跑证实可复现。

## 扫描内容

- char 域(单 UTF-16 单元, mask 逐 Char 询问):
  isWhitespace/isSpaceChar 并集、isDigit、isLetter、isLetterOrDigit。
- codepoint 域(java.util.regex 实际判定):
  `[\p{L}\p{Nl}_$]` 起始类、`[\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$‌‍]` 部分类。
- `Character.digit(c, 10)` 全 BMP 映射(Integer.parseInt 语义锚)。

换 JDK 小版本可能改变 Unicode 表, 重生成前先核对 java.version 输出;
夹具变更后必须同步 grammar.rs 的引擎分歧对照测试。