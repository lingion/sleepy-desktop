import java.io.ByteArrayOutputStream
import java.nio.charset.StandardCharsets
import java.security.SecureRandom
import java.util.Base64
import java.util.zip.Deflater
import java.util.zip.Inflater
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

// Verbatim Kotlin semantics of SleepyShareLinkCodec.kt for core-7 parity evidence.
object FullCodecProbe {
    const val SHARE_LINK_BASE_URL = "https://sleepy.is-my.app/preview/"
    const val SHARE_HASH_PREFIX = "#share="
    const val SHARE_FORMAT_VERSION: Byte = 0x01
    private const val IV_LENGTH = 12
    private const val GCM_TAG_BITS = 128
    private const val GCM_TAG_BYTES = GCM_TAG_BITS / 8
    private const val MIN_ENVELOPE_BYTES = 1 + IV_LENGTH + GCM_TAG_BYTES
    private const val MAX_COMPRESSED_BYTES = 65_536
    private const val MAX_DECOMPRESSED_BYTES = 524_288
    private val SHARE_KEY_BYTES = byteArrayOf(
        0x63.toByte(), 0xb5.toByte(), 0xd1.toByte(), 0x60.toByte(),
        0x6a.toByte(), 0x83.toByte(), 0xe3.toByte(), 0x01.toByte(),
        0x0a.toByte(), 0xff.toByte(), 0x2c.toByte(), 0x99.toByte(),
        0xcf.toByte(), 0x70.toByte(), 0x9b.toByte(), 0xc4.toByte(),
    )
    private val SHARE_AAD_BYTES = "sleepy-share-v1".toByteArray(Charsets.UTF_8)
    private val SHARE_KEY_SPEC = SecretKeySpec(SHARE_KEY_BYTES, "AES")
    private val SECURE_RANDOM = SecureRandom()
    private val HASH_TOKEN_REGEX = Regex("""^#/?share=([A-Za-z0-9_-]+={0,2})(?:&.*)?$""", RegexOption.IGNORE_CASE)

    fun encodeToken(sleepyV1Body: String, iv: ByteArray? = null): String {
        val trimmed = sleepyV1Body.trim()
        require(trimmed.startsWith("#sleepy-v1"))
        val compressed = deflateRaw(trimmed.toByteArray(Charsets.UTF_8))
        require(compressed.size <= MAX_COMPRESSED_BYTES)
        val nonce = if (iv != null) {
            require(iv.size == IV_LENGTH)
            iv.copyOf()
        } else {
            ByteArray(IV_LENGTH).also { SECURE_RANDOM.nextBytes(it) }
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SHARE_KEY_SPEC, GCMParameterSpec(GCM_TAG_BITS, nonce))
        cipher.updateAAD(SHARE_AAD_BYTES)
        val encrypted = cipher.doFinal(compressed)
        val envelope = ByteArray(1 + IV_LENGTH + encrypted.size)
        envelope[0] = SHARE_FORMAT_VERSION
        System.arraycopy(nonce, 0, envelope, 1, IV_LENGTH)
        System.arraycopy(encrypted, 0, envelope, 1 + IV_LENGTH, encrypted.size)
        return Base64.getUrlEncoder().withoutPadding().encodeToString(envelope)
    }

    fun decodeToken(token: String): String {
        val cleaned = token.trim()
        require(cleaned.isNotEmpty())
        val envelope = Base64.getUrlDecoder().decode(cleaned)
        require(envelope.size >= MIN_ENVELOPE_BYTES)
        require(envelope[0] == SHARE_FORMAT_VERSION)
        val nonce = envelope.copyOfRange(1, 1 + IV_LENGTH)
        val ciphertext = envelope.copyOfRange(1 + IV_LENGTH, envelope.size)
        require(ciphertext.size - GCM_TAG_BYTES <= MAX_COMPRESSED_BYTES)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SHARE_KEY_SPEC, GCMParameterSpec(GCM_TAG_BITS, nonce))
        cipher.updateAAD(SHARE_AAD_BYTES)
        val compressed = cipher.doFinal(ciphertext)
        val decompressed = inflateRaw(compressed)
        val body = String(decompressed, Charsets.UTF_8)
        require(body.trimStart().startsWith("#sleepy-v1"))
        return body
    }

    fun extractToken(input: String): String? {
        val trimmed = input.trim()
        val hashIdx = trimmed.indexOf('#')
        if (hashIdx < 0) return null
        val hash = trimmed.substring(hashIdx)
        return HASH_TOKEN_REGEX.matchEntire(hash)?.groupValues?.get(1)
    }

    private fun deflateRaw(input: ByteArray): ByteArray {
        val deflater = Deflater(Deflater.BEST_COMPRESSION, true)
        try {
            deflater.setInput(input)
            deflater.finish()
            val out = ByteArrayOutputStream(input.size)
            val buf = ByteArray(4096)
            while (!deflater.finished()) {
                val count = deflater.deflate(buf)
                if (count > 0) out.write(buf, 0, count)
            }
            return out.toByteArray()
        } finally { deflater.end() }
    }

    private fun inflateRaw(input: ByteArray): ByteArray {
        val inflater = Inflater(true)
        try {
            inflater.setInput(input)
            val out = ByteArrayOutputStream(input.size * 2)
            val buf = ByteArray(4096)
            while (!inflater.finished()) {
                val count = inflater.inflate(buf)
                if (count == 0) {
                    if (inflater.needsInput() || inflater.needsDictionary()) break
                } else {
                    if (out.size() + count > MAX_DECOMPRESSED_BYTES) {
                        throw IllegalArgumentException("Decompressed payload exceeds safety limit.")
                    }
                    out.write(buf, 0, count)
                }
            }
            return out.toByteArray()
        } finally { inflater.end() }
    }
}

fun main() {
    val iv = ByteArray(12) { it.toByte() }
    val bodies = listOf(
        "#sleepy-v1\nC高数|2|1-2",
        " \u3000#sleepy-v1\nC高数|2|1-2\u00a0",
        "#sleepy-v1\nT中文|2026-02-23|18|12|n=1\nC长课程名测试|1|1-2|1-16|0|师|室|#FF6750A4",
        "#sleepy-v1\n" + "随机_" + (0 until 10000).joinToString("") { "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-"[it % 64].toString() }
    )
    bodies.forEachIndexed { i, body ->
        val token = FullCodecProbe.encodeToken(body, iv)
        val decoded = FullCodecProbe.decodeToken(token)
        println("FULL_BODY_$i TOKEN=$token")
        println("FULL_BODY_$i DECODE_EQUAL=${decoded == body.trim()}")
    }
    val tokens = listOf(
        "Zg", "Zg=", "Zg==", "Zh", "Z", "Z===", "Zm9v=", "Zg==x", "Z=g", "Zm9vYQ==",
        "AA", "AAA", "AAAA", "Zm9v\nZg", "Zm 9v", "Zm9v\n"
    )
    for (t in tokens) {
        try { println("FULL_B64[" + t.replace("\n", "\\n") + "]=" + Base64.getUrlDecoder().decode(t).toHexString()) }
        catch (e: Exception) { println("FULL_B64[" + t.replace("\n", "\\n") + "]=EX:" + e.message) }
    }
    val extracts = listOf(
        "  #share=abc==  ", "#SHARE=abc=&next=1", "#/ShArE=abc&x=#ignored",
        "#share=abc===", "#xshare=abc", "#ſhare=abc", "#share=abc&x\r=y",
        "#share=abc&x\u0085y", "#share=abc&x\u2028y", "#share=abc&x\u2029y",
        "prefix#share=abc\n", "prefix#share=abc\nx", "no hash", "#share="
    )
    for (e in extracts) println("FULL_EXTRACT[" + e.replace("\n", "\\n").replace("\r", "\\r") + "]=" + FullCodecProbe.extractToken(e))
}

private fun ByteArray.toHexString() = joinToString("") { "%02x".format(it) }
