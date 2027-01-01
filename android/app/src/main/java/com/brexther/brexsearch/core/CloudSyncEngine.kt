package com.brexther.brexsearch.core

import android.os.Build
import com.brexther.brexsearch.BuildConfig
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.BrowserTab
import com.brexther.brexsearch.model.ConnectedDeviceRecord
import com.brexther.brexsearch.model.HistoryEntry
import com.brexther.brexsearch.model.MemberIdentity
import com.brexther.brexsearch.model.PasswordCredential
import com.brexther.brexsearch.model.PersistedWorkspace
import com.brexther.brexsearch.model.SyncTombstone
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import org.bouncycastle.crypto.generators.Argon2BytesGenerator
import org.bouncycastle.crypto.params.Argon2Parameters
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.security.SecureRandom
import java.time.Instant
import java.util.Base64
import java.util.UUID
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

@Serializable
data class KdfParams(
    val alg: String = "argon2id",
    val memoryKib: Int = 65536,
    val iterations: Int = 3,
    val parallelism: Int = 1,
)

@Serializable
data class CloudKeyEnvelope(
    val version: Int = 1,
    val keyId: String,
    val kdf: KdfParams = KdfParams(),
    val passphraseSaltB64: String,
    val passphraseWrappedDekB64: String,
    val recoverySaltB64: String,
    val recoveryWrappedDekB64: String,
    val createdUtc: String,
    val rotatedUtc: String,
)

@Serializable
data class CloudVaultCipherBlob(
    val format: String = "brex-e2ee-v1",
    val revision: Long,
    val keyId: String,
    val compressed: Boolean = true,
    val aad: String,
    val nonceB64: String,
    val ciphertextB64: String,
    val payloadSha256B64: String,
    val deviceId: String,
    val deviceName: String,
    val updatedUtc: String,
)

@Serializable
data class SecurityQuestionsBundle(
    val version: Int = 1,
    val keyId: String,
    val questions: List<String>,
    val kdf: KdfParams = KdfParams(),
    val qaSaltB64: String,
    val qaVerifyHashB64: String,
    val qaWrappedDekB64: String,
)

@Serializable
data class CloudSyncSession(
    val endpoint: String = "",
    val email: String = "",
    val userSub: String = "",
    val idToken: String = "",
    val accessToken: String = "",
    val refreshToken: String = "",
    val envelope: CloudKeyEnvelope? = null,
    val revision: Long = 0L,
    val deviceId: String = "",
    val deviceName: String = "",
    val lastSyncedUtc: String? = null,
    val pendingConfirmation: Boolean = false,
    val cachedDekB64: String? = null,
    val securityQuestions: List<String> = emptyList(),
    val connectedDevices: List<ConnectedDeviceRecord> = emptyList(),
)

@Serializable
data class MobileCloudPayload(
    val schemaVersion: Int = 1,
    val deviceId: String = "",
    val deviceName: String = "",
    val writtenUtc: String = "",
    val identity: MemberIdentity? = null,
    val settings: AppSettings? = null,
    val spaces: List<BrowserSpace>? = null,
    val tabs: List<BrowserTab>? = null,
    val bookmarks: List<BookmarkItem>? = null,
    val history: List<HistoryEntry>? = null,
    val credentials: List<PasswordCredential>? = null,
    val aiKeys: Map<String, String>? = null,
    val tombstones: List<SyncTombstone> = emptyList(),
)

data class CloudSyncStatus(
    val configured: Boolean = true,
    val signedIn: Boolean = false,
    val pendingConfirmation: Boolean = false,
    val envelopeInitialized: Boolean = false,
    val unlocked: Boolean = false,
    val syncing: Boolean = false,
    val email: String = "",
    val endpoint: String = "",
    val revision: Long = 0L,
    val lastSynced: String? = null,
    val lastError: String? = null,
    val hasSecurityQuestions: Boolean = false,
    val securityQuestions: List<String> = emptyList(),
    val connectedDevices: List<ConnectedDeviceRecord> = emptyList(),
    val effectiveEndpoint: String = "",
    val hasCustomEndpoint: Boolean = false,
    val deviceId: String = "",
    val deviceName: String = "",
)

object CloudSyncEngine {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val csprng = SecureRandom()
    private val crockford = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    private val passWrapAad = "brex-dek-pass-v1".toByteArray(Charsets.UTF_8)
    private val recWrapAad = "brex-dek-recovery-v1".toByteArray(Charsets.UTF_8)

    fun generateUserSaveCode(): String {
        val entropy = ByteArray(18)
        csprng.nextBytes(entropy)
        val raw = CharArray(32)
        var acc = 0
        var bits = 0
        var idx = 0
        for (i in 0 until 28) {
            while (bits < 5) {
                acc = (acc shl 8) or (entropy[idx].toInt() and 0xFF)
                bits += 8
                idx++
            }
            bits -= 5
            raw[i] = crockford[(acc ushr bits) and 0x1F]
        }
        val csum = computeChecksumChars(String(raw, 0, 28))
        for (j in 0 until 4) raw[28 + j] = csum[j]
        val sb = StringBuilder("BREX")
        for (chunkStart in 0 until 32 step 4) {
            sb.append('-').append(raw, chunkStart, 4)
        }
        return sb.toString()
    }

    fun normalizeAndValidateSaveCode(input: String): String {
        var stripped = input.trim()
        if (stripped.startsWith("BREX", ignoreCase = true)) {
            stripped = stripped.substring(4)
        }
        val clean = StringBuilder(32)
        for (ch in stripped) {
            if (ch == '-' || ch == ' ' || ch == '_') continue
            val mapped = when (ch.uppercaseChar()) {
                'O' -> '0'
                'I', 'L' -> '1'
                else -> ch.uppercaseChar()
            }
            require(crockford.indexOf(mapped) >= 0) { "Invalid character '$ch' in User Save Code" }
            clean.append(mapped)
        }
        require(clean.length == 32) { "User Save Code must have 32 characters after BREX-" }
        val codeStr = clean.toString()
        val expected = computeChecksumChars(codeStr.substring(0, 28))
        require(codeStr.substring(28, 32) == expected) { "User Save Code checksum mismatch" }
        return codeStr
    }

    private fun computeChecksumChars(body28: String): String {
        val md = MessageDigest.getInstance("SHA-256")
        md.update("brex-save-code-csum-v1:".toByteArray(Charsets.UTF_8))
        md.update(body28.toByteArray(Charsets.UTF_8))
        val dig = md.digest()
        val v = ((dig[0].toInt() and 0xFF) shl 24) or
            ((dig[1].toInt() and 0xFF) shl 16) or
            ((dig[2].toInt() and 0xFF) shl 8) or
            (dig[3].toInt() and 0xFF)
        return charArrayOf(
            crockford[(v ushr 15) and 0x1F],
            crockford[(v ushr 10) and 0x1F],
            crockford[(v ushr 5) and 0x1F],
            crockford[v and 0x1F],
        ).concatToString()
    }

    fun deriveKekFromPassphrase(passphrase: String, salt: ByteArray, params: KdfParams): ByteArray {
        require(passphrase.length >= 8) { "Master Passphrase must be at least 8 characters" }
        require(salt.size >= 16) { "Salt must be >= 16 bytes" }
        require(params.alg.equals("argon2id", ignoreCase = true)) { "Unsupported KDF" }
        require(params.memoryKib in 4096..262_144 && params.iterations in 1..16 && params.parallelism in 1..8) {
            "Unsafe KDF bounds"
        }
        val argParams = Argon2Parameters.Builder(Argon2Parameters.ARGON2_id)
            .withVersion(Argon2Parameters.ARGON2_VERSION_13)
            .withMemoryAsKB(params.memoryKib)
            .withIterations(params.iterations)
            .withParallelism(params.parallelism)
            .withSalt(salt)
            .build()
        val gen = Argon2BytesGenerator()
        gen.init(argParams)
        val out = ByteArray(32)
        gen.generateBytes(passphrase.toByteArray(Charsets.UTF_8), out)
        return out
    }

    fun deriveKekFromSaveCode(saveCode: String, salt: ByteArray): ByteArray {
        require(salt.size >= 16) { "Recovery salt must be >= 16 bytes" }
        val norm = normalizeAndValidateSaveCode(saveCode)
        val macExtract = Mac.getInstance("HmacSHA256")
        macExtract.init(SecretKeySpec(salt, "HmacSHA256"))
        val prk = macExtract.doFinal(norm.toByteArray(Charsets.UTF_8))

        val macExpand = Mac.getInstance("HmacSHA256")
        macExpand.init(SecretKeySpec(prk, "HmacSHA256"))
        macExpand.update("brexzen-e2ee-recovery-kek-v1".toByteArray(Charsets.UTF_8))
        macExpand.update(byteArrayOf(0x01))
        return macExpand.doFinal()
    }

    private fun aesGcmSeal(key: ByteArray, plain: ByteArray, aad: ByteArray): ByteArray {
        val nonce = ByteArray(12).also { csprng.nextBytes(it) }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(aad)
        val ct = cipher.doFinal(plain)
        return nonce + ct
    }

    private fun aesGcmOpen(key: ByteArray, nonceAndCt: ByteArray, aad: ByteArray): ByteArray {
        require(nonceAndCt.size >= 28) { "Ciphertext truncated" }
        val nonce = nonceAndCt.copyOfRange(0, 12)
        val ct = nonceAndCt.copyOfRange(12, nonceAndCt.size)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(aad)
        return cipher.doFinal(ct)
    }

    fun initializeEnvelope(
        masterPassphrase: String,
        kdf: KdfParams = KdfParams(),
    ): Triple<CloudKeyEnvelope, ByteArray, String> {
        val saveCode = generateUserSaveCode()
        val dek = ByteArray(32).also { csprng.nextBytes(it) }
        val passSalt = ByteArray(16).also { csprng.nextBytes(it) }
        val recSalt = ByteArray(16).also { csprng.nextBytes(it) }

        val kekPass = deriveKekFromPassphrase(masterPassphrase, passSalt, kdf)
        val kekRec = deriveKekFromSaveCode(saveCode, recSalt)
        val b64 = Base64.getEncoder()
        val now = Instant.now().toString()
        val env = CloudKeyEnvelope(
            version = 1,
            keyId = UUID.randomUUID().toString(),
            kdf = kdf,
            passphraseSaltB64 = b64.encodeToString(passSalt),
            passphraseWrappedDekB64 = b64.encodeToString(aesGcmSeal(kekPass, dek, passWrapAad)),
            recoverySaltB64 = b64.encodeToString(recSalt),
            recoveryWrappedDekB64 = b64.encodeToString(aesGcmSeal(kekRec, dek, recWrapAad)),
            createdUtc = now,
            rotatedUtc = now,
        )
        kekPass.fill(0)
        kekRec.fill(0)
        return Triple(env, dek, saveCode)
    }

    fun unlockWithPassphrase(envelope: CloudKeyEnvelope, passphrase: String): ByteArray {
        val b64d = Base64.getDecoder()
        val salt = b64d.decode(envelope.passphraseSaltB64)
        val wrapped = b64d.decode(envelope.passphraseWrappedDekB64)
        val kek = deriveKekFromPassphrase(passphrase, salt, envelope.kdf)
        return try {
            aesGcmOpen(kek, wrapped, passWrapAad)
        } finally {
            kek.fill(0)
        }
    }

    fun unlockWithSaveCode(envelope: CloudKeyEnvelope, saveCode: String): ByteArray {
        val b64d = Base64.getDecoder()
        val salt = b64d.decode(envelope.recoverySaltB64)
        val wrapped = b64d.decode(envelope.recoveryWrappedDekB64)
        val kek = deriveKekFromSaveCode(saveCode, salt)
        return try {
            aesGcmOpen(kek, wrapped, recWrapAad)
        } finally {
            kek.fill(0)
        }
    }

    fun sealPayload(
        dek: ByteArray,
        sub: String,
        revision: Long,
        keyId: String,
        deviceId: String,
        deviceName: String,
        payload: MobileCloudPayload,
    ): CloudVaultCipherBlob {
        val jsonBytes = json.encodeToString(payload).toByteArray(Charsets.UTF_8)
        val gzOut = ByteArrayOutputStream()
        GZIPOutputStream(gzOut).use { it.write(jsonBytes) }
        val compressed = gzOut.toByteArray()
        val aad = "$sub:v$revision:brex-e2ee-v1"
        val sealed = aesGcmSeal(dek, compressed, aad.toByteArray(Charsets.UTF_8))
        val nonce = sealed.copyOfRange(0, 12)
        val ct = sealed.copyOfRange(12, sealed.size)
        val sha = MessageDigest.getInstance("SHA-256").digest(ct)
        val b64 = Base64.getEncoder()
        return CloudVaultCipherBlob(
            format = "brex-e2ee-v1",
            revision = revision,
            keyId = keyId,
            compressed = true,
            aad = aad,
            nonceB64 = b64.encodeToString(nonce),
            ciphertextB64 = b64.encodeToString(ct),
            payloadSha256B64 = b64.encodeToString(sha),
            deviceId = deviceId,
            deviceName = deviceName,
            updatedUtc = Instant.now().toString(),
        )
    }

    fun openPayload(dek: ByteArray, blob: CloudVaultCipherBlob): MobileCloudPayload {
        require(blob.format == "brex-e2ee-v1") { "Unsupported cloud format ${blob.format}" }
        val b64d = Base64.getDecoder()
        val nonce = b64d.decode(blob.nonceB64)
        val ct = b64d.decode(blob.ciphertextB64)
        if (blob.payloadSha256B64.isNotBlank()) {
            val actual = Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-256").digest(ct))
            require(actual == blob.payloadSha256B64) { "Cloud ciphertext SHA-256 mismatch" }
        }
        val plain = aesGcmOpen(dek, nonce + ct, blob.aad.toByteArray(Charsets.UTF_8))
        val jsonBytes = if (blob.compressed) {
            GZIPInputStream(ByteArrayInputStream(plain)).use { it.readBytes() }
        } else {
            plain
        }
        return json.decodeFromString(String(jsonBytes, Charsets.UTF_8))
    }

    fun resolveEndpoint(raw: String): String {
        val candidate = raw.trim().ifBlank {
            BuildConfig.CLOUD_SYNC_URL.ifBlank { "https://sync.brexzen.site" }
        }
        return normalizeHttpsEndpoint(candidate)
    }

    fun normalizeHttpsEndpoint(raw: String): String {
        val clean = raw.trim().trimEnd('/')
        val u = URL(clean)
        val host = u.host.orEmpty()
        val isLocal = host == "127.0.0.1" || host == "localhost"
        require(u.protocol == "https" || (u.protocol == "http" && isLocal)) {
            "Cloud Sync URL must use HTTPS"
        }
        return clean
    }

    private fun httpJson(
        method: String,
        urlStr: String,
        bodyJson: String? = null,
        bearer: String? = null,
    ): Pair<Int, String> {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = 12000
            readTimeout = 25000
            setRequestProperty("Accept", "application/json")
            if (!bearer.isNullOrBlank()) {
                setRequestProperty("Authorization", "Bearer $bearer")
            }
            if (bodyJson != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
                outputStream.use { it.write(bodyJson.toByteArray(Charsets.UTF_8)) }
            }
        }
        val code = conn.responseCode
        val stream = if (code in 200..299) conn.inputStream else conn.errorStream
        val text = stream?.bufferedReader()?.use { it.readText() }.orEmpty()
        conn.disconnect()
        return code to text
    }

    fun normalizeSecurityAnswers(answers: List<String>): String =
        answers.joinToString("\n") { it.trim().replace(Regex("\\s+"), " ").lowercase() }

    fun deriveQaKeys(
        answers: List<String>,
        salt: ByteArray,
        kdf: KdfParams = KdfParams(),
    ): Pair<ByteArray, String> {
        require(answers.size in 2..3) { "Please answer 2 or 3 security questions" }
        val trimmed = answers.map { it.trim().replace(Regex("\\s+"), " ") }
        require(trimmed.all { it.length >= 2 }) { "Each security answer must be at least 2 characters" }
        require(salt.size >= 8) { "Invalid security question salt" }
        val norm = normalizeSecurityAnswers(answers)
        val qaKek = deriveKekFromPassphrase(norm, salt, kdf)
        val mac = Mac.getInstance("HmacSHA256").apply {
            init(SecretKeySpec(qaKek, "HmacSHA256"))
        }
        val hashBytes = mac.doFinal("brex-secqa-verify-v1".toByteArray(Charsets.UTF_8))
        val verifyB64 = Base64.getEncoder().encodeToString(hashBytes)
        return qaKek to verifyB64
    }

    fun buildSecurityQuestionsBundle(
        dek: ByteArray,
        keyId: String,
        questions: List<String>,
        answers: List<String>,
        kdf: KdfParams = KdfParams(),
    ): SecurityQuestionsBundle {
        require(questions.size in 2..3 && questions.size == answers.size) {
            "Provide matching 2-3 security questions and answers"
        }
        val cleanQuestions = questions.map { it.trim() }
        require(cleanQuestions.all { it.length in 5..200 }) {
            "Each security question must be 5-200 characters"
        }
        val salt = ByteArray(16).also { csprng.nextBytes(it) }
        val (qaKek, verifyB64) = deriveQaKeys(answers, salt, kdf)
        val wrapped = try {
            aesGcmSeal(qaKek, dek, "brex-secqa-dek-v1".toByteArray(Charsets.UTF_8))
        } finally {
            qaKek.fill(0)
        }
        val b64 = Base64.getEncoder()
        return SecurityQuestionsBundle(
            version = 1,
            keyId = keyId,
            questions = cleanQuestions,
            kdf = kdf,
            qaSaltB64 = b64.encodeToString(salt),
            qaVerifyHashB64 = verifyB64,
            qaWrappedDekB64 = b64.encodeToString(wrapped),
        )
    }

    fun unwrapDekWithSecQa(
        qaWrappedDekB64: String,
        qaSaltB64: String,
        kdf: KdfParams,
        answers: List<String>,
    ): ByteArray {
        val b64d = Base64.getDecoder()
        val salt = b64d.decode(qaSaltB64.trim())
        val wrapped = b64d.decode(qaWrappedDekB64.trim())
        val (qaKek, _) = deriveQaKeys(answers, salt, kdf)
        return try {
            aesGcmOpen(qaKek, wrapped, "brex-secqa-dek-v1".toByteArray(Charsets.UTF_8))
        } finally {
            qaKek.fill(0)
        }
    }

    fun rotateEnvelopePassphrase(
        oldEnvelope: CloudKeyEnvelope,
        dek: ByteArray,
        newPassphrase: String,
        kdf: KdfParams = oldEnvelope.kdf,
    ): CloudKeyEnvelope {
        require(newPassphrase.length >= 8) { "Passphrase must be at least 8 characters" }
        val newSalt = ByteArray(16).also { csprng.nextBytes(it) }
        val kek = deriveKekFromPassphrase(newPassphrase, newSalt, kdf)
        val wrapped = try {
            aesGcmSeal(kek, dek, passWrapAad)
        } finally {
            kek.fill(0)
        }
        val b64 = Base64.getEncoder()
        return oldEnvelope.copy(
            kdf = kdf,
            passphraseSaltB64 = b64.encodeToString(newSalt),
            passphraseWrappedDekB64 = b64.encodeToString(wrapped),
            rotatedUtc = Instant.now().toString(),
        )
    }

    fun registerAccount(rawEndpoint: String, email: String, password: String): CloudSyncSession {
        val ep = resolveEndpoint(rawEndpoint)
        val cleanEmail = email.trim().lowercase()
        val reqBody = """{"email":${json.encodeToString(cleanEmail)},"password":${json.encodeToString(password)}}"""
        val (code, txt) = httpJson("POST", "$ep/auth/register", reqBody)
        val obj = json.parseToJsonElement(txt).jsonObject
        require(code in 200..299) { obj["error"]?.jsonPrimitive?.content ?: "Register failed ($code)" }
        val confirmed = obj["confirmed"]?.jsonPrimitive?.booleanOrNull == true
        val sub = obj["userSub"]?.jsonPrimitive?.content.orEmpty()
        return CloudSyncSession(
            endpoint = ep,
            email = cleanEmail,
            userSub = sub,
            deviceId = "android_${Build.MODEL}".lowercase().replace(Regex("[^a-z0-9_-]"), "_"),
            deviceName = "${Build.MANUFACTURER} ${Build.MODEL}",
            pendingConfirmation = !confirmed,
        )
    }

    fun confirmEmail(endpoint: String, email: String, code: String) {
        val ep = resolveEndpoint(endpoint)
        val body = """{"email":${json.encodeToString(email.trim().lowercase())},"code":${json.encodeToString(code.trim())}}"""
        val (status, txt) = httpJson("POST", "$ep/auth/confirm", body)
        if (status !in 200..299) {
            val msg = runCatching { json.parseToJsonElement(txt).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
            throw IllegalStateException(msg ?: "Email confirmation failed ($status)")
        }
    }

    fun resendCode(rawEndpoint: String, email: String) {
        val ep = resolveEndpoint(rawEndpoint)
        val body = """{"email":${json.encodeToString(email.trim().lowercase())}}"""
        val (status, txt) = httpJson("POST", "$ep/auth/resend", body)
        if (status !in 200..299) {
            val msg = runCatching { json.parseToJsonElement(txt).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
            throw IllegalStateException(msg ?: "Resend failed ($status)")
        }
    }

    fun sendForgotPasswordOtp(rawEndpoint: String, email: String): String {
        val ep = resolveEndpoint(rawEndpoint)
        val cleanEmail = email.trim().lowercase()
        val body = """{"email":${json.encodeToString(cleanEmail)}}"""
        val (status, txt) = httpJson("POST", "$ep/auth/forgot-password", body)
        val obj = runCatching { json.parseToJsonElement(txt).jsonObject }.getOrNull()
        require(status in 200..299) { obj?.get("error")?.jsonPrimitive?.content ?: "Reset OTP failed ($status)" }
        return obj?.get("destination")?.jsonPrimitive?.content ?: cleanEmail
    }

    fun signIn(rawEndpoint: String, email: String, password: String): Pair<CloudSyncSession, ByteArray?> {
        val ep = resolveEndpoint(rawEndpoint)
        val cleanEmail = email.trim().lowercase()
        val reqBody = """{"email":${json.encodeToString(cleanEmail)},"password":${json.encodeToString(password)}}"""
        val (code, txt) = httpJson("POST", "$ep/auth/login", reqBody)
        val obj = json.parseToJsonElement(txt).jsonObject
        require(code in 200..299) { obj["error"]?.jsonPrimitive?.content ?: "Sign-in failed ($code)" }

        val idTok = obj["idToken"]?.jsonPrimitive?.content.orEmpty()
        val accTok = obj["accessToken"]?.jsonPrimitive?.content.orEmpty()
        val refTok = obj["refreshToken"]?.jsonPrimitive?.content.orEmpty()

        val (envCode, envTxt) = httpJson("GET", "$ep/v1/sync/envelope", bearer = idTok)
        val env = if (envCode == 200) {
            val envObj = json.parseToJsonElement(envTxt).jsonObject["envelope"]?.jsonObject
            envObj?.let { json.decodeFromString<CloudKeyEnvelope>(it.toString()) }
        } else {
            null
        }
        val autoDek = env?.let { runCatching { unlockWithPassphrase(it, password) }.getOrNull() }
        val (qaCode, qaTxt) = httpJson("GET", "$ep/v1/sync/secqa", bearer = idTok)
        val questions = if (qaCode == 200) {
            runCatching {
                val arr = json.parseToJsonElement(qaTxt).jsonObject["questions"]
                json.decodeFromString<List<String>>(arr.toString())
            }.getOrDefault(emptyList())
        } else {
            emptyList()
        }
        val b64 = Base64.getEncoder()
        val sess = CloudSyncSession(
            endpoint = ep,
            email = cleanEmail,
            userSub = extractJwtSub(idTok) ?: cleanEmail,
            idToken = idTok,
            accessToken = accTok,
            refreshToken = refTok,
            envelope = env,
            deviceId = "android_${Build.MODEL}".lowercase().replace(Regex("[^a-z0-9_-]"), "_"),
            deviceName = "${Build.MANUFACTURER} ${Build.MODEL}",
            cachedDekB64 = autoDek?.let { b64.encodeToString(it) },
            securityQuestions = questions,
        )
        return sess to autoDek
    }

    private fun extractJwtSub(token: String): String? {
        val part = token.split('.').getOrNull(1) ?: return null
        return runCatching {
            val raw = String(Base64.getUrlDecoder().decode(part), Charsets.UTF_8)
            json.parseToJsonElement(raw).jsonObject["sub"]?.jsonPrimitive?.content
        }.getOrNull()
    }

    fun refreshSessionIfNeeded(session: CloudSyncSession): CloudSyncSession {
        if (session.refreshToken.isBlank() || session.idToken.isBlank()) return session
        val exp = runCatching {
            val part = session.idToken.split('.').getOrNull(1) ?: return session
            val raw = String(Base64.getUrlDecoder().decode(part), Charsets.UTF_8)
            json.parseToJsonElement(raw).jsonObject["exp"]?.jsonPrimitive?.longOrNull ?: Long.MAX_VALUE
        }.getOrDefault(Long.MAX_VALUE)
        if (Instant.now().epochSecond + 60 < exp) return session
        val body = """{"refreshToken":${json.encodeToString(session.refreshToken)}}"""
        val (code, txt) = httpJson("POST", "${session.endpoint}/auth/refresh", body)
        if (code !in 200..299) return session
        val obj = runCatching { json.parseToJsonElement(txt).jsonObject }.getOrNull() ?: return session
        val newId = obj["idToken"]?.jsonPrimitive?.content ?: return session
        val newAcc = obj["accessToken"]?.jsonPrimitive?.content ?: session.accessToken
        return session.copy(idToken = newId, accessToken = newAcc)
    }

    fun saveSecurityQuestions(
        session: CloudSyncSession,
        dek: ByteArray,
        questions: List<String>,
        answers: List<String>,
        kdf: KdfParams = KdfParams(),
    ): CloudSyncSession {
        val fresh = refreshSessionIfNeeded(session)
        val keyId = fresh.envelope?.keyId ?: "v1"
        val bundle = buildSecurityQuestionsBundle(dek, keyId, questions, answers, kdf)
        val body = """{"secqa":${json.encodeToString(bundle)}}"""
        val (code, txt) = httpJson("PUT", "${fresh.endpoint}/v1/sync/secqa", body, fresh.idToken)
        require(code in 200..299) { "Failed to save security questions ($code): $txt" }
        return fresh.copy(securityQuestions = bundle.questions)
    }

    fun recoverWithOtpAndSecQa(
        rawEndpoint: String,
        email: String,
        otpCode: String,
        newPassword: String,
        answers: List<String>,
    ): Triple<CloudSyncSession, ByteArray?, Boolean> {
        val ep = resolveEndpoint(rawEndpoint)
        val cleanEmail = email.trim().lowercase()
        val resetReq = """{"email":${json.encodeToString(cleanEmail)},"code":${json.encodeToString(otpCode.trim())},"newPassword":${json.encodeToString(newPassword)}}"""
        val (rCode, rTxt) = httpJson("POST", "$ep/auth/confirm-forgot-password", resetReq)
        require(rCode in 200..299) {
            runCatching { json.parseToJsonElement(rTxt).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
                ?: "OTP verification failed ($rCode)"
        }
        var (sess, autoDek) = signIn(ep, cleanEmail, newPassword)
        if (sess.envelope == null) return Triple(sess, autoDek, false)
        if (autoDek != null) return Triple(sess, autoDek, true)

        val (qaCode, qaTxt) = httpJson("GET", "$ep/v1/sync/secqa", bearer = sess.idToken)
        require(qaCode in 200..299) { "Security questions not set for this account ($qaCode)" }
        val qaMeta = json.parseToJsonElement(qaTxt).jsonObject
        val qaSaltB64 = qaMeta["qaSaltB64"]?.jsonPrimitive?.content.orEmpty()
        val kdf = json.decodeFromString<KdfParams>(qaMeta["kdf"].toString())
        val (_, verifyHashB64) = deriveQaKeys(answers, Base64.getDecoder().decode(qaSaltB64), kdf)

        val vReq = """{"qaVerifyHashB64":${json.encodeToString(verifyHashB64)}}"""
        val (vCode, vTxt) = httpJson("POST", "$ep/v1/sync/secqa/verify", vReq, sess.idToken)
        require(vCode in 200..299) { "Security question answers do not match" }
        val vObj = json.parseToJsonElement(vTxt).jsonObject
        val wrappedDekB64 = vObj["qaWrappedDekB64"]?.jsonPrimitive?.content.orEmpty()
        val dek = unwrapDekWithSecQa(wrappedDekB64, qaSaltB64, kdf, answers)

        val oldEnv = sess.envelope!!
        val rotated = rotateEnvelopePassphrase(oldEnv, dek, newPassword, oldEnv.kdf)
        val rotBody = """{"expectedKeyId":${json.encodeToString(oldEnv.keyId)},"envelope":${json.encodeToString(rotated)}}"""
        val (uCode, _) = httpJson("PUT", "$ep/v1/sync/envelope", rotBody, sess.idToken)
        require(uCode in 200..299) { "Failed to rotate password envelope" }

        sess = sess.copy(
            envelope = rotated,
            cachedDekB64 = Base64.getEncoder().encodeToString(dek),
        )
        return Triple(sess, dek, true)
    }

    fun checkHeadRevision(session: CloudSyncSession): Long? {
        val fresh = refreshSessionIfNeeded(session)
        val (code, txt) = httpJson("GET", "${fresh.endpoint}/v1/sync/head", bearer = fresh.idToken)
        if (code !in 200..299) return null
        val obj = runCatching { json.parseToJsonElement(txt).jsonObject }.getOrNull() ?: return null
        val remoteRev = obj["revision"]?.jsonPrimitive?.longOrNull ?: 0L
        return if (remoteRev > fresh.revision) remoteRev else null
    }

    fun heartbeatAndListDevices(session: CloudSyncSession): Pair<CloudSyncSession, List<ConnectedDeviceRecord>> {
        val fresh = refreshSessionIfNeeded(session)
        val hbReq = """{"deviceId":${json.encodeToString(fresh.deviceId)},"deviceName":${json.encodeToString(fresh.deviceName)},"platform":"android","engine":"android-webview"}"""
        httpJson("POST", "${fresh.endpoint}/v1/sync/devices", hbReq, fresh.idToken)
        val (code, txt) = httpJson("GET", "${fresh.endpoint}/v1/sync/devices", bearer = fresh.idToken)
        if (code !in 200..299) return fresh to fresh.connectedDevices
        val obj = runCatching { json.parseToJsonElement(txt).jsonObject }.getOrNull() ?: return fresh to fresh.connectedDevices
        val list = runCatching {
            json.decodeFromString<List<ConnectedDeviceRecord>>(obj["devices"].toString())
        }.getOrDefault(emptyList())
        return fresh.copy(connectedDevices = list) to list
    }

    fun revokeDevice(session: CloudSyncSession, deviceId: String): CloudSyncSession {
        val fresh = refreshSessionIfNeeded(session)
        val (code, _) = httpJson("DELETE", "${fresh.endpoint}/v1/sync/devices/$deviceId", bearer = fresh.idToken)
        require(code in 200..299) { "Failed to revoke device ($code)" }
        return fresh.copy(connectedDevices = fresh.connectedDevices.filterNot { it.deviceId == deviceId })
    }

    fun uploadEnvelope(session: CloudSyncSession, env: CloudKeyEnvelope) {
        val body = """{"envelope":${json.encodeToString(env)}}"""
        val (code, txt) = httpJson("PUT", "${session.endpoint}/v1/sync/envelope", body, session.idToken)
        if (code !in 200..299) {
            throw IllegalStateException("Envelope upload failed ($code): $txt")
        }
    }

    fun syncWorkspace(
        session: CloudSyncSession,
        dek: ByteArray,
        workspace: PersistedWorkspace,
        passwords: List<PasswordCredential>,
        aiKeys: Map<String, String>,
    ): Pair<CloudSyncSession, MobileCloudPayload?> {
        val (metaCode, metaTxt) = httpJson("GET", "${session.endpoint}/v1/sync/vault", bearer = session.idToken)
        require(metaCode in 200..299) { "Vault check failed ($metaCode): $metaTxt" }
        val metaObj = json.parseToJsonElement(metaTxt).jsonObject
        val hasVault = metaObj["hasVault"]?.jsonPrimitive?.booleanOrNull == true
        val remoteRev = metaObj["revision"]?.jsonPrimitive?.longOrNull ?: 0L

        var remoteMerged: MobileCloudPayload? = null
        if (hasVault && remoteRev > session.revision) {
            val dlUrl = metaObj["downloadUrl"]?.jsonPrimitive?.content.orEmpty()
            if (dlUrl.isNotBlank()) {
                val safeDl = normalizeHttpsEndpoint(dlUrl)
                val (bCode, bTxt) = httpJson("GET", safeDl)
                if (bCode in 200..299 && bTxt.isNotBlank()) {
                    val blob = json.decodeFromString<CloudVaultCipherBlob>(bTxt)
                    remoteMerged = openPayload(dek, blob)
                }
            }
        }

        val payload = MobileCloudPayload(
            schemaVersion = 1,
            deviceId = session.deviceId,
            deviceName = session.deviceName,
            writtenUtc = Instant.now().toString(),
            identity = if (workspace.settings.cloudSyncProfile) workspace.settings.identity else null,
            settings = if (workspace.settings.cloudSyncProfile) workspace.settings.copy(mcpAuthToken = "") else null,
            spaces = if (workspace.settings.cloudSyncSpacesBookmarks) workspace.spaces else null,
            tabs = if (workspace.settings.cloudSyncSpacesBookmarks) workspace.tabs.filterNot { it.isPrivate } else null,
            bookmarks = if (workspace.settings.cloudSyncSpacesBookmarks) workspace.bookmarks else null,
            history = if (workspace.settings.cloudSyncHistoryRules) workspace.history.take(500) else null,
            credentials = if (workspace.settings.cloudSyncPasswords) passwords else null,
            aiKeys = if (workspace.settings.cloudSyncPasswords) aiKeys else null,
            tombstones = workspace.tombstones,
        )

        val keyId = session.envelope?.keyId ?: throw IllegalStateException("Key envelope missing")
        val blob = sealPayload(dek, session.userSub.ifBlank { session.email }, remoteRev + 1, keyId, session.deviceId, session.deviceName, payload)
        val blobBytes = json.encodeToString(blob).toByteArray(Charsets.UTF_8)

        val upUrlReq = """{"expectedRevision":$remoteRev,"ciphertextBytes":${blobBytes.size},"payloadSha256B64":${json.encodeToString(blob.payloadSha256B64)},"keyId":${json.encodeToString(keyId)}}"""
        val (uCode, uTxt) = httpJson("POST", "${session.endpoint}/v1/sync/vault/upload-url", upUrlReq, session.idToken)
        require(uCode in 200..299) { "Upload URL failed ($uCode): $uTxt" }
        val uObj = json.parseToJsonElement(uTxt).jsonObject
        val objKey = uObj["objectKey"]?.jsonPrimitive?.content.orEmpty()
        val s3Url = normalizeHttpsEndpoint(uObj["uploadUrl"]?.jsonPrimitive?.content.orEmpty())

        val s3Conn = (URL(s3Url).openConnection() as HttpURLConnection).apply {
            requestMethod = "PUT"
            doOutput = true
            setRequestProperty("Content-Type", "application/json")
            outputStream.use { it.write(blobBytes) }
        }
        val s3Status = s3Conn.responseCode
        s3Conn.disconnect()
        require(s3Status in 200..299) { "S3 upload rejected ($s3Status)" }

        val commitReq = """{"expectedRevision":$remoteRev,"objectKey":${json.encodeToString(objKey)},"keyId":${json.encodeToString(keyId)},"payloadSha256B64":${json.encodeToString(blob.payloadSha256B64)},"deviceId":${json.encodeToString(session.deviceId)},"deviceName":${json.encodeToString(session.deviceName)}}"""
        val (cCode, cTxt) = httpJson("POST", "${session.endpoint}/v1/sync/vault/commit", commitReq, session.idToken)
        require(cCode in 200..299) { "Sync commit failed ($cCode): $cTxt" }
        val finalRev = runCatching { json.parseToJsonElement(cTxt).jsonObject["revision"]?.jsonPrimitive?.longOrNull }.getOrNull() ?: (remoteRev + 1)

        val nextSession = session.copy(revision = finalRev, lastSyncedUtc = Instant.now().toString())
        return nextSession to remoteMerged
    }
}
