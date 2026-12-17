//! JDK 17 `Double.toString` 忠实直译(legacy FloatingDecimal, 非最短往返)。
//!
//! 真源: OpenJDK 17 `jdk.internal.math.FloatingDecimal` 与
//! `jdk.internal.math.FDBigInteger`(Temurin 17.0.18 `lib/src.zip`,
//! 证据路径 /tmp/sg_bridge_oracle/jdk17-src/)。
//!
//! 为什么不是最短往返: 基线运行时是 JDK 17 旧算法, `dtoa` 在某些量级会
//! 打印比最短往返多一位的十进制数字(实测 833 值双源 sweep 中 27 个唯一
//! bits 分叉, 例如 5e-324 打印 `4.9E-324`, -4.466300774521211e16 打印
//! `-4.4663007745212112E16`)。1:1 契约下旧算法即真源, 最短往返属发明行为。
//! 分叉清单: /tmp/sg_bridge_oracle/dtoa_divergence_rows.txt。
//!
//! 直译纪律: 每条方法的 Rust 函数名与 Java 原名一一对应, 注释标 Java 行号
//! 区间; Java int/long 算术一律用 i32/i64 wrapping_*(Rust release 不回绕,
//! debug 会 panic, 必须显式 wrapping), 位模式经 u32/u64 中转。

// ===== DoubleConsts / FloatingDecimal 常量(FloatingDecimal.java:36-52) =====
const EXP_SHIFT: i32 = 52;
const FRACT_HOB: u64 = 1u64 << EXP_SHIFT;
const EXP_ONE: u64 = 1023u64 << EXP_SHIFT;
const SIGNIF_BIT_MASK: u64 = (1u64 << 52) - 1;
const EXP_BIT_MASK: u64 = 0x7FFu64 << 52;
const SIGN_BIT_MASK: u64 = 1u64 << 63;
const EXP_BIAS: i32 = 1023;
const MAX_SMALL_BIN_EXP: i32 = 62;
const MIN_SMALL_BIN_EXP: i32 = -(63 / 3);

// FDBigInteger.java:90-118 long5pow(27 项, 5^0..5^26)
const LONG_5_POW: [i64; 27] = [
    1,
    5,
    25,
    125,
    625,
    3125,
    15625,
    78125,
    390625,
    1953125,
    9765625,
    48828125,
    244140625,
    1220703125,
    6103515625,
    30517578125,
    152587890625,
    762939453125,
    3814697265625,
    19073486328125,
    95367431640625,
    476837158203125,
    2384185791015625,
    11920928955078125,
    59604644775390625,
    298023223876953125,
    1490116119384765625,
];

// FDBigInteger.java:119-134 small5pow(14 项, 5^0..5^13)
const SMALL_5_POW: [i32; 14] = [
    1, 5, 25, 125, 625, 3125, 15625, 78125, 390625, 1953125, 9765625, 48828125, 244140625,
    1220703125,
];

// FloatingDecimal.java:865-872 insignificantDigitsNumber
const INSIGNIFICANT_DIGITS_NUMBER: [i32; 64] = [
    0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9,
    9, 9, 10, 10, 10, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 15, 15, 16, 16,
    16, 17, 17, 17, 18, 18, 18, 19,
];

// FloatingDecimal.java:875-903 N_5_BITS(约 ceil(log2(5^i)))
const N_5_BITS: [i32; 27] = [
    0, 3, 5, 7, 10, 12, 14, 17, 19, 21, 24, 26, 28, 31, 33, 35, 38, 40, 42, 45, 47, 49, 52, 54, 56,
    59, 61,
];

// FDBigInteger.java:74 MAX_FIVE_POW = 340
const MAX_FIVE_POW: i32 = 340;

/// `Double.toString(d)` 的有限值分支(FloatingDecimal.toJavaFormatString)。
/// NaN 与 ±Infinity 由 org.json 面 checkDouble 在到达本函数前拒绝, 这里仍
/// 给出与 Java 一致的字面量, 便于独立单测。
pub fn to_java_format_string(d: f64) -> String {
    let d_bits = d.to_bits();
    let is_negative = (d_bits & SIGN_BIT_MASK) != 0;
    let mut fract_bits = d_bits & SIGNIF_BIT_MASK;
    let mut bin_exp = ((d_bits & EXP_BIT_MASK) >> EXP_SHIFT) as i32;

    // FloatingDecimal.getBinaryToASCIIConverter:1749-1787
    if bin_exp == 0x7FF {
        if fract_bits == 0 {
            return if is_negative {
                "-Infinity".into()
            } else {
                "Infinity".into()
            };
        }
        return "NaN".into();
    }
    let n_significant_bits: i32;
    if bin_exp == 0 {
        if fract_bits == 0 {
            return if is_negative {
                "-0.0".into()
            } else {
                "0.0".into()
            };
        }
        let leading_zeros = fract_bits.leading_zeros() as i32;
        let shift = leading_zeros - (63 - EXP_SHIFT);
        fract_bits = fract_bits.wrapping_shl(shift as u32);
        bin_exp = 1 - shift;
        n_significant_bits = 64 - leading_zeros;
    } else {
        fract_bits |= FRACT_HOB;
        n_significant_bits = EXP_SHIFT + 1;
    }
    bin_exp -= EXP_BIAS;

    let mut buf = BinaryToAsciiBuffer {
        is_negative,
        ..BinaryToAsciiBuffer::new()
    };
    buf.dtoa(bin_exp, fract_bits, n_significant_bits, true);
    buf.to_java_format_string()
}

/// FloatingDecimal.BinaryToASCIIBuffer(259-975); digits 容量 20 与 Java 一致。
struct BinaryToAsciiBuffer {
    is_negative: bool,
    dec_exponent: i32,
    first_digit_index: usize,
    n_digits: usize,
    digits: [char; 20],
    rounded_up: bool,
    exact: bool,
}

impl BinaryToAsciiBuffer {
    fn new() -> Self {
        Self {
            is_negative: false,
            dec_exponent: 0,
            first_digit_index: 0,
            n_digits: 0,
            digits: ['0'; 20],
            rounded_up: false,
            exact: false,
        }
    }

    /// FloatingDecimal.java:367-422 developLongDigits。
    /// insignificantDigits != 0 时先按 pow10 截断并四舍五入(残留位),
    /// 然后逐位除 10 得到 digits, Java 用 decExponent 计数进位。
    fn develop_long_digits(&mut self, mut dec_exponent: i32, mut lvalue: u64, insignificant: i32) {
        if insignificant != 0 {
            // pow10 = 5^i << i; Java long 运算可能溢出, 与基线一致用 wrapping。
            let pow10 =
                (LONG_5_POW[insignificant as usize] as u64).wrapping_shl(insignificant as u32);
            let residue = lvalue % pow10;
            lvalue /= pow10;
            dec_exponent += insignificant;
            if residue >= (pow10 >> 1) {
                lvalue = lvalue.wrapping_add(1);
            }
        }
        let mut digitno = self.digits.len() - 1;
        // Java 用有符号 long 比较 lvalue <= Integer.MAX_VALUE, lvalue 恒 > 0。
        if lvalue <= i32::MAX as u64 {
            let mut ivalue = lvalue as i32;
            let mut c = ivalue % 10;
            ivalue /= 10;
            while c == 0 {
                dec_exponent += 1;
                c = ivalue % 10;
                ivalue /= 10;
            }
            while ivalue != 0 {
                self.digits[digitno] = (b'0' + c as u8) as char;
                digitno -= 1;
                dec_exponent += 1;
                c = ivalue % 10;
                ivalue /= 10;
            }
            self.digits[digitno] = (b'0' + c as u8) as char;
        } else {
            let mut c = (lvalue % 10) as i32;
            lvalue /= 10;
            while c == 0 {
                dec_exponent += 1;
                c = (lvalue % 10) as i32;
                lvalue /= 10;
            }
            while lvalue != 0 {
                self.digits[digitno] = (b'0' + c as u8) as char;
                digitno -= 1;
                dec_exponent += 1;
                c = (lvalue % 10) as i32;
                lvalue /= 10;
            }
            self.digits[digitno] = (b'0' + c as u8) as char;
        }
        self.dec_exponent = dec_exponent + 1;
        self.first_digit_index = digitno;
        self.n_digits = self.digits.len() - digitno;
    }

    /// FloatingDecimal.java:788-806 roundup。
    fn roundup(&mut self) {
        let mut i = self.first_digit_index + self.n_digits - 1;
        let mut q = self.digits[i];
        if q == '9' {
            while q == '9' && i > self.first_digit_index {
                self.digits[i] = '0';
                i -= 1;
                q = self.digits[i];
            }
            if q == '9' {
                self.dec_exponent += 1;
                self.digits[self.first_digit_index] = '1';
                return;
            }
        }
        self.digits[i] = char::from_u32(q as u32 + 1).unwrap();
        self.rounded_up = true;
    }

    /// FloatingDecimal.java:819-835 estimateDecExp。
    /// 用 double 位运算估计 decExp, 是旧算法的精确起点, 必须逐位复刻。
    fn estimate_dec_exp(fract_bits: u64, bin_exp: i32) -> i32 {
        let d2 = f64::from_bits(EXP_ONE | (fract_bits & SIGNIF_BIT_MASK));
        // 0.301029995663981 是真源 FloatingDecimal.java:819-835 estimateDecExp 原样写的
        // 截断 log10(2)。它和 std::f64::consts::LOG10_2 不是同一个 f64: 前者位模式
        // 0x3fd34413509f79fb, 后者 0x3fd34413509f79ff, 差 4 个 ulp。换成常量会改掉 d 的
        // 位模式, 违反上面的逐位复刻要求, 所以保留原字面量。
        #[allow(clippy::approx_constant)]
        let d = (d2 - 1.5) * 0.289529654 + 0.176091259 + (bin_exp as f64) * 0.301029995663981;
        let d_bits = d.to_bits();
        let exponent = (((d_bits & EXP_BIT_MASK) >> EXP_SHIFT) as i32) - EXP_BIAS;
        let is_negative = (d_bits & SIGN_BIT_MASK) != 0;
        if (0..52).contains(&exponent) {
            let mask = SIGNIF_BIT_MASK >> exponent;
            let r = (((d_bits & SIGNIF_BIT_MASK) | FRACT_HOB)
                >> (EXP_SHIFT as u32 - exponent as u32)) as i32;
            if is_negative {
                if (mask & d_bits) == 0 {
                    -r
                } else {
                    -r - 1
                }
            } else {
                r
            }
        } else if exponent < 0 {
            if (d_bits & !SIGN_BIT_MASK) == 0 {
                0
            } else if is_negative {
                -1
            } else {
                0
            }
        } else {
            // exponent >= 52: (int) d 截断
            d as i32
        }
    }

    /// FloatingDecimal.java:851-856 insignificantDigitsForPow2。
    fn insignificant_digits_for_pow2(p2: i32) -> i32 {
        if p2 > 1 && (p2 as usize) < INSIGNIFICANT_DIGITS_NUMBER.len() {
            INSIGNIFICANT_DIGITS_NUMBER[p2 as usize]
        } else {
            0
        }
    }

    /// FloatingDecimal.java:424-781 dtoa(兼容格式)。
    /// fract_bits 已归一化(高位 1 置位), 全程 u64/i32/i64 wrapping 复刻
    /// Java 的溢出回绕语义。
    fn dtoa(
        &mut self,
        bin_exp: i32,
        mut fract_bits: u64,
        n_significant_bits: i32,
        is_compatible_format: bool,
    ) {
        let tail_zeros = fract_bits.trailing_zeros() as i32;
        let n_fract_bits = EXP_SHIFT + 1 - tail_zeros;
        self.rounded_up = false;
        self.exact = false;

        let n_tiny_bits = (n_fract_bits - bin_exp - 1).max(0);
        if (MIN_SMALL_BIN_EXP..=MAX_SMALL_BIN_EXP).contains(&bin_exp)
            && (n_tiny_bits as usize) < LONG_5_POW.len()
            && (n_fract_bits + N_5_BITS[n_tiny_bits as usize]) < 64
        {
            if n_tiny_bits == 0 {
                let insignificant = if bin_exp > n_significant_bits {
                    Self::insignificant_digits_for_pow2(bin_exp - n_significant_bits - 1)
                } else {
                    0
                };
                if bin_exp >= EXP_SHIFT {
                    fract_bits = fract_bits.wrapping_shl((bin_exp - EXP_SHIFT) as u32);
                } else {
                    fract_bits >>= (EXP_SHIFT - bin_exp) as u32;
                }
                self.develop_long_digits(0, fract_bits, insignificant);
                return;
            }
        }

        let mut dec_exp = Self::estimate_dec_exp(fract_bits, bin_exp);
        let b5 = (-dec_exp).max(0);
        let mut b2 = b5 + n_tiny_bits + bin_exp;
        let s5 = dec_exp.max(0);
        let mut s2 = s5 + n_tiny_bits;
        let m5 = b5;
        let mut m2 = b2 - n_significant_bits;

        fract_bits >>= tail_zeros as u32;
        b2 -= n_fract_bits - 1;
        let common2factor = b2.min(s2);
        b2 -= common2factor;
        s2 -= common2factor;
        m2 -= common2factor;
        if n_fract_bits == 1 {
            m2 -= 1;
        }
        if m2 < 0 {
            b2 -= m2;
            s2 -= m2;
            m2 = 0;
        }

        let bbits = n_fract_bits
            + b2
            + if (b5 as usize) < N_5_BITS.len() {
                N_5_BITS[b5 as usize]
            } else {
                b5 * 3
            };
        let ten_sbits = s2
            + 1
            + if ((s5 + 1) as usize) < N_5_BITS.len() {
                N_5_BITS[(s5 + 1) as usize]
            } else {
                (s5 + 1) * 3
            };

        let mut low;
        let mut high;
        let low_digit_difference: i64;
        let mut ndigit = 0usize;

        if bbits < 64 && ten_sbits < 64 {
            if bbits < 32 && ten_sbits < 32 {
                // Java int 算术(32 位回绕)。
                let mut b = ((fract_bits as i32).wrapping_mul(SMALL_5_POW[b5 as usize]))
                    .wrapping_shl(b2 as u32);
                let s = SMALL_5_POW[s5 as usize].wrapping_shl(s2 as u32);
                let mut m = SMALL_5_POW[m5 as usize].wrapping_shl(m2 as u32);
                let tens = s.wrapping_mul(10);
                let mut q = b / s;
                b = 10i32.wrapping_mul(b % s);
                m = m.wrapping_mul(10);
                low = b < m;
                high = b.wrapping_add(m) > tens;
                if q == 0 && !high {
                    dec_exp -= 1;
                } else {
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                if !is_compatible_format || !(-3..8).contains(&dec_exp) {
                    high = false;
                    low = false;
                }
                while !low && !high {
                    q = b / s;
                    b = 10i32.wrapping_mul(b % s);
                    m = m.wrapping_mul(10);
                    if m > 0 {
                        low = b < m;
                        high = b.wrapping_add(m) > tens;
                    } else {
                        low = true;
                        high = true;
                    }
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                low_digit_difference = (b.wrapping_shl(1).wrapping_sub(tens)) as i64;
                self.exact = b == 0;
            } else {
                let mut b = (fract_bits as i64)
                    .wrapping_mul(LONG_5_POW[b5 as usize])
                    .wrapping_shl(b2 as u32);
                let s = LONG_5_POW[s5 as usize].wrapping_shl(s2 as u32);
                let mut m = LONG_5_POW[m5 as usize].wrapping_shl(m2 as u32);
                let tens = s.wrapping_mul(10);
                let mut q = (b / s) as i32;
                b = 10i64.wrapping_mul(b % s);
                m = m.wrapping_mul(10);
                low = b < m;
                high = b.wrapping_add(m) > tens;
                if q == 0 && !high {
                    dec_exp -= 1;
                } else {
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                if !is_compatible_format || !(-3..8).contains(&dec_exp) {
                    high = false;
                    low = false;
                }
                while !low && !high {
                    q = (b / s) as i32;
                    b = 10i64.wrapping_mul(b % s);
                    m = m.wrapping_mul(10);
                    if m > 0 {
                        low = b < m;
                        high = b.wrapping_add(m) > tens;
                    } else {
                        low = true;
                        high = true;
                    }
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                low_digit_difference = b.wrapping_shl(1).wrapping_sub(tens);
                self.exact = b == 0;
            }
        } else {
            let mut sval = FdBigInteger::value_of_pow52(s5, s2);
            let shift_bias = sval.get_normalization_bias();
            sval = sval.left_shift(shift_bias);
            let mut bval = FdBigInteger::value_of_mul_pow52(fract_bits as i64, b5, b2 + shift_bias);
            let mut mval = FdBigInteger::value_of_pow52(m5 + 1, m2 + shift_bias + 1);
            let tens_val = FdBigInteger::value_of_pow52(s5 + 1, s2 + shift_bias + 1);

            let mut q = bval.quo_rem_iteration(&sval);
            low = bval.cmp(&mval) < 0;
            high = tens_val.add_and_cmp(&bval, &mval) <= 0;
            if q == 0 && !high {
                dec_exp -= 1;
            } else {
                self.digits[ndigit] = (b'0' + q as u8) as char;
                ndigit += 1;
            }
            if !is_compatible_format || !(-3..8).contains(&dec_exp) {
                high = false;
                low = false;
            }
            while !low && !high {
                q = bval.quo_rem_iteration(&sval);
                mval = mval.mult_by_10();
                low = bval.cmp(&mval) < 0;
                high = tens_val.add_and_cmp(&bval, &mval) <= 0;
                self.digits[ndigit] = (b'0' + q as u8) as char;
                ndigit += 1;
            }
            if high && low {
                bval = bval.left_shift(1);
                low_digit_difference = bval.cmp(&tens_val) as i64;
            } else {
                low_digit_difference = 0;
            }
            self.exact = bval.cmp(&FdBigInteger::ZERO) == 0;
        }

        self.dec_exponent = dec_exp + 1;
        self.first_digit_index = 0;
        self.n_digits = ndigit;
        if high {
            if low {
                if low_digit_difference == 0 {
                    if (self.digits[self.first_digit_index + self.n_digits - 1] as u32 & 1) != 0 {
                        self.roundup();
                    }
                } else if low_digit_difference > 0 {
                    self.roundup();
                }
            } else {
                self.roundup();
            }
        }
    }

    /// FloatingDecimal.java:905-973 getChars → toJavaFormatString。
    /// 1..7 用定点, -2..0 用 0.00x, 其余 d.dddEn(指数无 '+' 前缀)。
    fn to_java_format_string(&self) -> String {
        let mut out = String::with_capacity(26);
        if self.is_negative {
            out.push('-');
        }
        let digits = &self.digits[self.first_digit_index..self.first_digit_index + self.n_digits];
        let dec_exponent = self.dec_exponent;
        let n_digits = self.n_digits;
        if dec_exponent > 0 && dec_exponent < 8 {
            let char_length = n_digits.min(dec_exponent as usize);
            out.extend(&digits[..char_length]);
            if char_length < dec_exponent as usize {
                for _ in 0..(dec_exponent as usize - char_length) {
                    out.push('0');
                }
                out.push('.');
                out.push('0');
            } else {
                out.push('.');
                if char_length < n_digits {
                    out.extend(&digits[char_length..]);
                } else {
                    out.push('0');
                }
            }
        } else if dec_exponent <= 0 && dec_exponent > -3 {
            out.push('0');
            out.push('.');
            for _ in 0..(-dec_exponent) {
                out.push('0');
            }
            out.extend(digits);
        } else {
            out.push(digits[0]);
            out.push('.');
            if n_digits > 1 {
                out.extend(&digits[1..]);
            } else {
                out.push('0');
            }
            out.push('E');
            let e = if dec_exponent <= 0 {
                out.push('-');
                -dec_exponent + 1
            } else {
                dec_exponent - 1
            };
            out.push_str(&e.to_string());
        }
        out
    }
}

/// FDBigInteger(FDBigInteger.java): data 为 little-endian u32 字,
/// offset 表示低位省略的零字数。与 Java 一样保留 `n_words` 边界,
/// quoRemIteration 的修正循环依赖这些细节。
#[derive(Clone)]
struct FdBigInteger {
    data: Vec<u32>,
    offset: usize,
    n_words: usize,
}

impl FdBigInteger {
    const ZERO: Self = Self {
        data: Vec::new(),
        offset: 0,
        n_words: 0,
    };

    /// FDBigInteger(int[] data, int offset), :198-203。
    fn new(data: Vec<u32>, offset: usize) -> Self {
        let mut this = Self {
            n_words: data.len(),
            data,
            offset,
        };
        this.trim_leading_zeros();
        this
    }

    /// FDBigInteger.trimLeadingZeros, :382-394。
    fn trim_leading_zeros(&mut self) {
        while self.n_words > 0 && self.data[self.n_words - 1] == 0 {
            self.n_words -= 1;
        }
        if self.n_words == 0 {
            self.offset = 0;
        }
        self.data.truncate(self.n_words);
    }

    /// FDBigInteger.valueOfPow52, :263-285。
    fn value_of_pow52(p5: i32, p2: i32) -> Self {
        if p5 == 0 {
            return Self::value_of_pow2(p2);
        }
        if p2 == 0 {
            return Self::big5pow(p5);
        }
        if (p5 as usize) < SMALL_5_POW.len() {
            let pow5 = SMALL_5_POW[p5 as usize];
            let wordcount = (p2 >> 5) as usize;
            let bitcount = (p2 & 0x1f) as u32;
            if bitcount == 0 {
                Self::new(vec![pow5 as u32], wordcount)
            } else {
                Self::new(
                    vec![
                        (pow5 as u32).wrapping_shl(bitcount),
                        (pow5 as u32) >> (32 - bitcount),
                    ],
                    wordcount,
                )
            }
        } else {
            Self::big5pow(p5).left_shift(p2)
        }
    }

    /// FDBigInteger.valueOfMulPow52, :301-351。
    fn value_of_mul_pow52(value: i64, p5: i32, p2: i32) -> Self {
        let mut v0 = value as u32;
        let mut v1 = ((value as u64) >> 32) as u32;
        let wordcount = (p2 >> 5) as usize;
        let bitcount = (p2 & 0x1f) as u32;
        if p5 != 0 {
            if (p5 as usize) < SMALL_5_POW.len() {
                let pow5 = SMALL_5_POW[p5 as usize] as u32 as u64;
                let mut carry = (v0 as u64) * pow5;
                v0 = carry as u32;
                carry >>= 32;
                carry += (v1 as u64) * pow5;
                v1 = carry as u32;
                let v2 = (carry >> 32) as u32;
                if bitcount == 0 {
                    Self::new(vec![v0, v1, v2], wordcount)
                } else {
                    Self::new(
                        vec![
                            v0.wrapping_shl(bitcount),
                            v1.wrapping_shl(bitcount) | (v0 >> (32 - bitcount)),
                            v2.wrapping_shl(bitcount) | (v1 >> (32 - bitcount)),
                            v2 >> (32 - bitcount),
                        ],
                        wordcount,
                    )
                }
            } else {
                let pow5 = Self::big5pow(p5);
                let r = if v1 == 0 {
                    Self::mult_by_int(&pow5.data[..pow5.n_words], v0)
                } else {
                    Self::mult_by_two_ints(&pow5.data[..pow5.n_words], v0, v1)
                };
                Self::new(r, pow5.offset).left_shift(p2)
            }
        } else if p2 != 0 {
            if bitcount == 0 {
                Self::new(vec![v0, v1], wordcount)
            } else {
                Self::new(
                    vec![
                        v0.wrapping_shl(bitcount),
                        v1.wrapping_shl(bitcount) | (v0 >> (32 - bitcount)),
                        v1 >> (32 - bitcount),
                    ],
                    wordcount,
                )
            }
        } else {
            Self::new(vec![v0, v1], 0)
        }
    }

    /// FDBigInteger.valueOfPow2, :365-369。
    fn value_of_pow2(p2: i32) -> Self {
        Self::new(vec![1u32 << (p2 & 0x1f)], (p2 >> 5) as usize)
    }

    /// FDBigInteger.getNormalizationBias, :408-414。
    fn get_normalization_bias(&self) -> i32 {
        let zeros = self.data[self.n_words - 1].leading_zeros() as i32;
        if zeros < 4 {
            28 + zeros
        } else {
            zeros - 4
        }
    }

    fn size(&self) -> usize {
        self.n_words + self.offset
    }

    /// FDBigInteger.leftShift, :470-530。这里没有 Java 的 immutable 共享
    /// 语义(值对象按引用复制), 统一按数学结果返回新值; 数值语义与 Java
    /// 的两种分支完全相同。
    fn left_shift(&self, shift: i32) -> Self {
        if shift == 0 || self.n_words == 0 {
            return self.clone();
        }
        let wordcount = (shift >> 5) as usize;
        let bitcount = (shift & 0x1f) as u32;
        if bitcount == 0 {
            return Self::new(self.data[..self.n_words].to_vec(), self.offset + wordcount);
        }
        let anticount = 32 - bitcount;
        let idx = self.n_words - 1;
        let mut prev = self.data[idx];
        let hi = prev >> anticount;
        let mut result: Vec<u32> = Vec::with_capacity(self.n_words + 1);
        result.extend_from_slice(&self.data[..self.n_words]);
        // FDBigInteger.leftShift(int[],idx,result,bitcount,anticount,prev), :433-442
        let mut i = idx;
        while i > 0 {
            let v = prev.wrapping_shl(bitcount);
            prev = self.data[i - 1];
            result[i] = v | (prev >> anticount);
            i -= 1;
        }
        result[0] = prev.wrapping_shl(bitcount);
        if hi != 0 {
            result.push(hi);
        }
        Self::new(result, self.offset + wordcount)
    }

    /// FDBigInteger.cmp, :960-984。
    fn cmp(&self, other: &Self) -> i32 {
        let a_size = self.size();
        let b_size = other.size();
        if a_size > b_size {
            return 1;
        }
        if a_size < b_size {
            return -1;
        }
        let mut a_len = self.n_words;
        let mut b_len = other.n_words;
        while a_len > 0 && b_len > 0 {
            a_len -= 1;
            b_len -= 1;
            let a = self.data[a_len];
            let b = other.data[b_len];
            if a != b {
                return if a < b { -1 } else { 1 };
            }
        }
        if a_len > 0 {
            return Self::check_zero_tail(&self.data, a_len);
        }
        if b_len > 0 {
            return -Self::check_zero_tail(&other.data, b_len);
        }
        0
    }

    /// FDBigInteger.checkZeroTail, :935-942。
    fn check_zero_tail(a: &[u32], mut from: usize) -> i32 {
        while from > 0 {
            from -= 1;
            if a[from] != 0 {
                return 1;
            }
        }
        0
    }

    /// FDBigInteger.add, :1194-1226。加法结果不带 offset(从 0 起)。
    fn add(&self, other: &Self) -> Self {
        let (big, small, big_len, small_len) = if self.size() >= other.size() {
            (self, other, self.size(), other.size())
        } else {
            (other, self, other.size(), self.size())
        };
        let mut r = vec![0u32; big_len + 1];
        let mut carry: u64 = 0;
        for i in 0..small_len {
            let bv = if i < big.offset {
                0
            } else {
                big.data[i - big.offset] as u64
            };
            let sv = if i < small.offset {
                0
            } else {
                small.data[i - small.offset] as u64
            };
            carry += bv + sv;
            r[i] = carry as u32;
            carry >>= 32;
        }
        for i in small_len..big_len {
            let bv = if i < big.offset {
                0
            } else {
                big.data[i - big.offset] as u64
            };
            carry += bv;
            r[i] = carry as u32;
            carry >>= 32;
        }
        r[big_len] = carry as u32;
        Self::new(r, 0)
    }

    /// FDBigInteger.addAndCmp, :1039-1104。
    fn add_and_cmp(&self, x: &Self, y: &Self) -> i32 {
        let (big, small, b_size, s_size) = if x.size() >= y.size() {
            (x, y, x.size(), y.size())
        } else {
            (y, x, y.size(), x.size())
        };
        let th_size = self.size();
        if b_size == 0 {
            return if th_size == 0 { 0 } else { 1 };
        }
        if s_size == 0 {
            return self.cmp(big);
        }
        if b_size > th_size {
            return -1;
        }
        if b_size + 1 < th_size {
            return 1;
        }
        let mut top = big.data[big.n_words - 1] as u64;
        if s_size == b_size {
            top += small.data[small.n_words - 1] as u64;
        }
        if (top >> 32) == 0 {
            if ((top + 1) >> 32) == 0 {
                if b_size < th_size {
                    return 1;
                }
                let v = self.data[self.n_words - 1] as u64;
                if v < top {
                    return -1;
                }
                if v > top + 1 {
                    return 1;
                }
            }
        } else {
            if b_size + 1 > th_size {
                return -1;
            }
            top >>= 32;
            let v = self.data[self.n_words - 1] as u64;
            if v < top {
                return -1;
            }
            if v > top + 1 {
                return 1;
            }
        }
        self.cmp(&big.add(small))
    }

    /// FDBigInteger.quoRemIteration, :576-639。
    fn quo_rem_iteration(&mut self, s: &Self) -> i32 {
        let th_size = self.size();
        let s_size = s.size();
        if th_size < s_size {
            let p = Self::mult_and_carry_by_10(&mut self.data, self.n_words, None);
            if p != 0 {
                if self.n_words == self.data.len() {
                    self.data.push(p);
                } else {
                    self.data[self.n_words] = p;
                }
                self.n_words += 1;
            } else {
                self.trim_leading_zeros();
            }
            return 0;
        }
        debug_assert!(th_size == s_size, "disparate FDBigInteger values");
        let mut q = (self.data[self.n_words - 1] as u64) / (s.data[s.n_words - 1] as u64);
        let diff = self.mult_diff_me(q, s);
        if diff != 0 {
            let mut sum: u64 = 0;
            let t_start = s.offset - self.offset;
            while sum == 0 {
                for (s_index, t_index) in (0..s.n_words).zip(t_start..self.n_words) {
                    sum += (self.data[t_index] as u64) + (s.data[s_index] as u64);
                    self.data[t_index] = sum as u32;
                    sum >>= 32;
                }
                q -= 1;
            }
        }
        let p = Self::mult_and_carry_by_10(&mut self.data, self.n_words, None);
        debug_assert!(p == 0, "carry out of *10");
        self.trim_leading_zeros();
        q as i32
    }

    /// FDBigInteger.multDiffMe, :1302-1338。
    fn mult_diff_me(&mut self, q: u64, s: &Self) -> i64 {
        let mut diff: i64 = 0;
        if q != 0 {
            let delta_signed = s.offset as i64 - self.offset as i64;
            if delta_signed >= 0 {
                let delta = delta_signed as usize;
                let mut t_index = delta;
                for s_index in 0..s.n_words {
                    diff +=
                        (self.data[t_index] as u64) as i64 - (q * s.data[s_index] as u64) as i64;
                    self.data[t_index] = diff as u32;
                    diff >>= 32;
                    t_index += 1;
                }
            } else {
                let delta = (-delta_signed) as usize;
                let mut rd = vec![0u32; self.n_words + delta];
                let mut s_index = 0;
                let mut r_index = 0;
                while r_index < delta && s_index < s.n_words {
                    diff -= (q * s.data[s_index] as u64) as i64;
                    rd[r_index] = diff as u32;
                    diff >>= 32;
                    s_index += 1;
                    r_index += 1;
                }
                let mut t_index = 0;
                while s_index < s.n_words {
                    diff +=
                        (self.data[t_index] as u64) as i64 - (q * s.data[s_index] as u64) as i64;
                    rd[r_index] = diff as u32;
                    diff >>= 32;
                    s_index += 1;
                    t_index += 1;
                    r_index += 1;
                }
                self.n_words += delta;
                self.offset -= delta;
                self.data = rd;
            }
        }
        diff
    }

    /// FDBigInteger.multBy10, :666-691。
    fn mult_by_10(mut self) -> Self {
        if self.n_words == 0 {
            return self;
        }
        let p = Self::mult_and_carry_by_10(&mut self.data, self.n_words, None);
        if p != 0 {
            self.data.push(p);
            self.n_words += 1;
        } else {
            self.trim_leading_zeros();
        }
        self
    }

    /// FDBigInteger.multAndCarryBy10, :1356-1364。
    fn mult_and_carry_by_10(src: &mut [u32], src_len: usize, mut dst: Option<&mut [u32]>) -> u32 {
        let mut carry: u64 = 0;
        for i in 0..src_len {
            let product = (src[i] as u64) * 10 + carry;
            match dst {
                Some(ref mut d) => d[i] = product as u32,
                None => src[i] = product as u32,
            }
            carry = product >> 32;
        }
        carry as u32
    }

    /// FDBigInteger.mult(int[] src,int srcLen,int value,int[] dst), :1380-1389。
    fn mult_by_int(src: &[u32], value: u32) -> Vec<u32> {
        let mut dst = vec![0u32; src.len() + 1];
        let val = value as u64;
        let mut carry: u64 = 0;
        for i in 0..src.len() {
            let product = (src[i] as u64) * val + carry;
            dst[i] = product as u32;
            carry = product >> 32;
        }
        dst[src.len()] = carry as u32;
        dst
    }

    /// FDBigInteger.mult(int[] src,int srcLen,int v0,int v1,int[] dst), :1407-1424。
    fn mult_by_two_ints(src: &[u32], v0: u32, v1: u32) -> Vec<u32> {
        let mut dst = vec![0u32; src.len() + 2];
        let mut carry: u64 = 0;
        let v = v0 as u64;
        for j in 0..src.len() {
            let product = v * (src[j] as u64) + carry;
            dst[j] = product as u32;
            carry = product >> 32;
        }
        dst[src.len()] = carry as u32;
        carry = 0;
        let v = v1 as u64;
        for j in 0..src.len() {
            let product = (dst[j + 1] as u64) + v * (src[j] as u64) + carry;
            dst[j + 1] = product as u32;
            carry = product >> 32;
        }
        dst[src.len() + 1] = carry as u32;
        dst
    }

    /// FDBigInteger.mult(int i), :1134-1141。
    fn mult(&self, i: u32) -> Self {
        if self.n_words == 0 {
            return self.clone();
        }
        let r = Self::mult_by_int(&self.data[..self.n_words], i);
        Self::new(r, self.offset)
    }

    /// FDBigInteger.mult(FDBigInteger), :758-769(gradeschool 方法体)。
    fn mult_big(&self, other: &Self) -> Self {
        if self.n_words == 0 || other.n_words == 0 {
            return Self::ZERO.clone();
        }
        let mut dst = vec![0u32; self.n_words + other.n_words];
        for i in 0..self.n_words {
            let v = self.data[i] as u64;
            let mut p: u64 = 0;
            for j in 0..other.n_words {
                p += (dst[i + j] as u64) + v * (other.data[j] as u64);
                dst[i + j] = p as u32;
                p >>= 32;
            }
            dst[i + other.n_words] = p as u32;
        }
        Self::new(dst, self.offset + other.offset)
    }

    /// FDBigInteger.big5pow, :1433-1439。
    fn big5pow(p: i32) -> Self {
        debug_assert!(p >= 0, "negative power of 5");
        if p < MAX_FIVE_POW {
            return Self::pow5_cache()[p as usize].clone();
        }
        Self::big5pow_rec(p)
    }

    /// FDBigInteger.big5powRec, :1448-1467。
    fn big5pow_rec(p: i32) -> Self {
        if p < MAX_FIVE_POW {
            return Self::pow5_cache()[p as usize].clone();
        }
        let q = p >> 1;
        let r = p - q;
        let bigq = Self::big5pow_rec(q);
        if (r as usize) < SMALL_5_POW.len() {
            bigq.mult(SMALL_5_POW[r as usize] as u32)
        } else {
            bigq.mult_big(&Self::big5pow_rec(r))
        }
    }

    /// FDBigInteger 构造表: :119-148(big5powCache 由 small5pow 逐次 *5 生成)。
    fn pow5_cache() -> &'static Vec<Self> {
        static CACHE: std::sync::OnceLock<Vec<FdBigInteger>> = std::sync::OnceLock::new();
        CACHE.get_or_init(|| {
            let mut cache: Vec<Self> = (0..SMALL_5_POW.len())
                .map(|i| Self::new(vec![SMALL_5_POW[i] as u32], 0))
                .collect();
            while cache.len() < MAX_FIVE_POW as usize {
                let prev = cache.last().unwrap().mult(5);
                cache.push(prev);
            }
            cache
        })
    }
}
