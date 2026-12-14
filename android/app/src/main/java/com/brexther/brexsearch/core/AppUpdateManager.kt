package com.brexther.brexsearch.core

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

data class ReleaseUpdateInfo(
    val versionName: String,
    val tagName: String,
    val releaseNotes: String,
    val apkDownloadUrl: String,
    val apkAssetName: String,
    val apkSizeBytes: Long,
    val expectedSha256: String? = null,
    val htmlUrl: String = AppUpdateManager.RELEASES_PAGE_URL,
)

sealed interface UpdateState {
    data object Idle : UpdateState
    data object Checking : UpdateState
    data class UpToDate(val currentVersion: String, val checkedAt: Long = System.currentTimeMillis()) : UpdateState
    data class Available(val info: ReleaseUpdateInfo) : UpdateState
    data class Downloading(
        val info: ReleaseUpdateInfo,
        val progress: Float,
        val bytesDownloaded: Long,
        val totalBytes: Long,
    ) : UpdateState

    data class ReadyToInstall(val info: ReleaseUpdateInfo, val apkFilePath: String) : UpdateState
    data class Error(val message: String, val fallbackUrl: String = AppUpdateManager.RELEASES_PAGE_URL) : UpdateState
}

data class ApkAssetChoice(
    val name: String,
    val downloadUrl: String,
    val sizeBytes: Long,
)

object AppUpdateManager {
    const val GITHUB_LATEST_RELEASE_API = "https://api.github.com/repos/BrextherFx/brexzen-search/releases/latest"
    const val RELEASES_PAGE_URL = "https://github.com/BrextherFx/brexzen-search/releases/latest"

    fun isTrustedDownloadUrl(rawUrl: String): Boolean {
        val parsed = runCatching { URL(rawUrl.trim()) }.getOrNull() ?: return false
        if (!parsed.protocol.equals("https", ignoreCase = true)) return false
        val host = parsed.host.orEmpty().lowercase()
        return host == "github.com" || host.endsWith(".github.com") || host == "githubusercontent.com" || host.endsWith(".githubusercontent.com")
    }

    fun parseVersionParts(raw: String): List<Int> {
        val cleaned = raw.trim()
            .removePrefix("v")
            .removePrefix("V")
            .substringBefore("-")
            .substringBefore("+")
        if (cleaned.isBlank()) return listOf(0)
        return cleaned.split('.').map { it.filter(Char::isDigit).toIntOrNull() ?: 0 }
    }

    fun isNewerVersion(remote: String, current: String): Boolean {
        val r = parseVersionParts(remote)
        val c = parseVersionParts(current)
        val len = maxOf(r.size, c.size)
        for (i in 0 until len) {
            val rv = r.getOrElse(i) { 0 }
            val cv = c.getOrElse(i) { 0 }
            if (rv != cv) return rv > cv
        }
        return false
    }

    fun parseApkAssets(assets: JSONArray): List<ApkAssetChoice> = buildList {
        for (i in 0 until assets.length()) {
            val obj = assets.optJSONObject(i) ?: continue
            val name = obj.optString("name")
            val url = obj.optString("browser_download_url")
            val size = obj.optLong("size", 0L)
            if (name.endsWith(".apk", ignoreCase = true) && url.startsWith("https://")) {
                add(ApkAssetChoice(name = name, downloadUrl = url, sizeBytes = size))
            }
        }
    }

    fun selectAndroidApkAsset(candidates: List<ApkAssetChoice>, preferDebug: Boolean): ApkAssetChoice? {
        if (candidates.isEmpty()) return null

        val preferred = candidates.firstOrNull { asset ->
            val low = asset.name.lowercase()
            val isDebugAsset = low.contains("debug")
            low.contains("android") && (isDebugAsset == preferDebug)
        }
        if (preferred != null) return preferred

        val releaseFallback = candidates.firstOrNull { asset ->
            val low = asset.name.lowercase()
            low.contains("android") && !low.contains("debug")
        }
        return releaseFallback ?: candidates.first()
    }

    fun selectAndroidApkAsset(assets: JSONArray, preferDebug: Boolean): ApkAssetChoice? =
        selectAndroidApkAsset(parseApkAssets(assets), preferDebug)

    fun parseChecksumForFile(checksumsText: String, fileName: String): String? {
        checksumsText.lineSequence().forEach { line ->
            val trimmed = line.trim()
            if (trimmed.isEmpty()) return@forEach
            val parts = trimmed.split(Regex("\\s+"), limit = 2)
            if (parts.size == 2) {
                val hash = parts[0].lowercase()
                val targetName = parts[1].trim().removePrefix("*").substringAfterLast('/')
                if (targetName.equals(fileName, ignoreCase = true) && hash.length == 64 && hash.all { it in '0'..'9' || it in 'a'..'f' }) {
                    return hash
                }
            }
        }
        return null
    }

    suspend fun checkLatestRelease(
        currentVersion: String,
        preferDebug: Boolean = false,
    ): Result<ReleaseUpdateInfo?> = withContext(Dispatchers.IO) {
        runCatching {
            val conn = (URL(GITHUB_LATEST_RELEASE_API).openConnection() as HttpURLConnection).apply {
                connectTimeout = 8000
                readTimeout = 8000
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "BrexzenSearch/$currentVersion Android")
            }
            try {
                val code = conn.responseCode
                if (code !in 200..299) {
                    throw IllegalStateException("GitHub API returned HTTP $code")
                }
                val body = conn.inputStream.bufferedReader().use { it.readText() }
                val root = JSONObject(body)
                if (root.optBoolean("draft", false)) return@runCatching null

                val tagName = root.optString("tag_name").ifBlank { root.optString("name") }
                val remoteVersion = tagName.removePrefix("v").removePrefix("V")
                if (!isNewerVersion(remoteVersion, currentVersion)) {
                    return@runCatching null
                }

                val assets = root.optJSONArray("assets") ?: JSONArray()
                val apkAsset = selectAndroidApkAsset(assets, preferDebug = preferDebug)
                    ?: throw IllegalStateException("No Android APK asset attached to $tagName")

                var checksumUrl: String? = null
                for (i in 0 until assets.length()) {
                    val obj = assets.optJSONObject(i) ?: continue
                    if (obj.optString("name").equals("CHECKSUMS.txt", ignoreCase = true)) {
                        checksumUrl = obj.optString("browser_download_url")
                        break
                    }
                }
                val expectedSha = checksumUrl?.let { fetchChecksumForAsset(it, apkAsset.name, currentVersion) }

                ReleaseUpdateInfo(
                    versionName = remoteVersion,
                    tagName = tagName,
                    releaseNotes = root.optString("body").trim().ifBlank { "Brexzen Search $tagName includes stability fixes and improvements." },
                    apkDownloadUrl = apkAsset.downloadUrl.takeIf { isTrustedDownloadUrl(it) }
                        ?: throw SecurityException("Blocked untrusted release APK URL"),
                    apkAssetName = apkAsset.name,
                    apkSizeBytes = apkAsset.sizeBytes,
                    expectedSha256 = expectedSha,
                    htmlUrl = root.optString("html_url").ifBlank { RELEASES_PAGE_URL },
                )
            } finally {
                conn.disconnect()
            }
        }
    }

    private fun fetchChecksumForAsset(checksumUrl: String, assetName: String, currentVersion: String): String? {
        if (!isTrustedDownloadUrl(checksumUrl)) return null
        return runCatching {
            val conn = (URL(checksumUrl).openConnection() as HttpURLConnection).apply {
                connectTimeout = 5000
                readTimeout = 5000
                instanceFollowRedirects = true
                setRequestProperty("User-Agent", "BrexzenSearch/$currentVersion Android")
            }
            try {
                if (conn.responseCode in 200..299) {
                    val text = conn.inputStream.bufferedReader().use { it.readText() }
                    parseChecksumForFile(text, assetName)
                } else null
            } finally {
                conn.disconnect()
            }
        }.getOrNull()
    }

    suspend fun downloadUpdateApk(
        context: Context,
        info: ReleaseUpdateInfo,
        currentVersion: String,
        onProgress: (progress: Float, bytesDownloaded: Long, totalBytes: Long) -> Unit,
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatching {
            if (!isTrustedDownloadUrl(info.apkDownloadUrl)) {
                throw SecurityException("Blocked untrusted APK download host")
            }
            val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
            updatesDir.listFiles()?.forEach { old ->
                if (old.name != info.apkAssetName) old.delete()
            }
            val finalFile = File(updatesDir, info.apkAssetName)
            val partFile = File(updatesDir, "${info.apkAssetName}.part")
            partFile.delete()

            val conn = (URL(info.apkDownloadUrl).openConnection() as HttpURLConnection).apply {
                connectTimeout = 10000
                readTimeout = 20000
                instanceFollowRedirects = true
                setRequestProperty("User-Agent", "BrexzenSearch/$currentVersion Android")
            }
            try {
                val code = conn.responseCode
                if (code !in 200..299) {
                    throw IllegalStateException("Download failed with HTTP $code")
                }
                val totalBytes = conn.contentLengthLong.takeIf { it > 0 } ?: info.apkSizeBytes
                val digest = MessageDigest.getInstance("SHA-256")
                var downloaded = 0L
                var lastEmit = 0L

                conn.inputStream.use { input ->
                    FileOutputStream(partFile).use { output ->
                        val buffer = ByteArray(16 * 1024)
                        while (true) {
                            val read = input.read(buffer)
                            if (read <= 0) break
                            output.write(buffer, 0, read)
                            digest.update(buffer, 0, read)
                            downloaded += read
                            val now = System.currentTimeMillis()
                            if (now - lastEmit >= 120L || downloaded == totalBytes) {
                                lastEmit = now
                                val progress = if (totalBytes > 0L) (downloaded.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f) else 0f
                                onProgress(progress, downloaded, totalBytes)
                            }
                        }
                        output.fd.sync()
                    }
                }

                val expected = info.expectedSha256?.lowercase()
                if (!expected.isNullOrBlank()) {
                    val actual = digest.digest().joinToString("") { "%02x".format(it) }
                    if (actual != expected) {
                        partFile.delete()
                        throw SecurityException("APK SHA-256 verification failed")
                    }
                }

                if (finalFile.exists()) finalFile.delete()
                if (!partFile.renameTo(finalFile)) {
                    partFile.copyTo(finalFile, overwrite = true)
                    partFile.delete()
                }
                onProgress(1f, downloaded, maxOf(totalBytes, downloaded))
                finalFile
            } finally {
                conn.disconnect()
            }
        }
    }

    fun canInstallPackages(context: Context): Boolean {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.O || context.packageManager.canRequestPackageInstalls()
    }

    fun openUnknownSourcesSettings(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}"),
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(intent)
        }
    }

    fun launchApkInstaller(context: Context, apkFile: File): Boolean {
        if (!apkFile.exists()) return false
        if (!canInstallPackages(context)) {
            openUnknownSourcesSettings(context)
            return false
        }
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", apkFile)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
        return true
    }
}
