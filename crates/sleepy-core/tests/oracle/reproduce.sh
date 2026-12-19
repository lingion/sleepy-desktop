#!/bin/sh
# core-7 Kotlin/JDK 对拍装置复现脚本(留档; 默认只打印命令, 加 --run 才执行)。
# 审查方已用同一实物路径原样重编译, 输出与 fullcodec_output.txt 逐字节一致。
#
# 编译器实物路径(本机既有 Gradle 发行附带, 无需另行下载):
#   ~/Applications/gradle/lib/kotlin-compiler-embeddable-2.0.21.jar
#   ~/Applications/gradle/lib/kotlin-stdlib-2.0.21.jar
#   ~/Applications/gradle/lib/kotlinx-coroutines-core-jvm-1.6.4.jar  (编译器自身运行必需, 缺则 NoClassDefFoundError: kotlinx/coroutines/CoroutineScope)
#   ~/Applications/gradle/lib/annotations-24.0.1.jar
#   ~/Applications/gradle/lib/trove4j-1.0.20200330.jar
# 获取方式: Gradle 8.x 官方发行包(lib/ 目录)即含上述 jar; 本机无 kotlinc 独立二进制,
# 用 java -cp 直启 org.jetbrains.kotlin.cli.jvm.K2JVMCompiler。
#
# JDK: 本机 java/javac 17+(探针语义按 JDK17 锁定)。
#
# 产物对拍: FullCodecProbe 输出 FULL_BODY_0..3 TOKEN 与
# tests/share_link_tests.rs 内联黄金向量逐字节一致(kotlin_full_codec_fixed_iv_tokens_match_byte_for_byte)。

set -eu
G="$HOME/Applications/gradle/lib"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${TMPDIR:-/tmp}/core7_oracle_repro"

CP_COMPILER="$G/kotlin-compiler-embeddable-2.0.21.jar:$G/kotlin-stdlib-2.0.21.jar:$G/kotlinx-coroutines-core-jvm-1.6.4.jar:$G/annotations-24.0.1.jar:$G/trove4j-1.0.20200330.jar"

compile_kotlin="java -cp $CP_COMPILER org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -classpath $G/kotlin-stdlib-2.0.21.jar -d $OUT/fullcodec.jar $HERE/FullCodecProbe.kt"
run_kotlin="java -cp $OUT/fullcodec.jar:$G/kotlin-stdlib-2.0.21.jar FullCodecProbeKt"

run_java_probes() {
  for p in RegexProbe CaseFoldProbe FixProbe2 EscProbe SurProbe2 KProbe IntProbe; do
    echo "== $p =="
    echo "javac -encoding UTF-8 -d $OUT $HERE/$p.java && java -cp $OUT $p"
  done
}

if [ "${1:-}" = "--run" ]; then
  mkdir -p "$OUT"
  eval "$compile_kotlin"
  eval "$run_kotlin" > "$OUT/fullcodec_output.txt"
  echo "fullcodec 输出: $OUT/fullcodec_output.txt (对拍 $HERE/fullcodec_output.txt)"
  diff "$HERE/fullcodec_output.txt" "$OUT/fullcodec_output.txt" && echo "逐字节一致"
  for p in RegexProbe CaseFoldProbe FixProbe2 EscProbe SurProbe2 KProbe IntProbe; do
    javac -encoding UTF-8 -d "$OUT" "$HERE/$p.java"
    java -cp "$OUT" "$p"
  done
else
  echo "留档模式(不执行)。加 --run 复现。命令如下:"
  echo "$compile_kotlin"
  echo "$run_kotlin"
  run_java_probes
fi