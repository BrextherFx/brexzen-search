package com.brexther.brexsearch.data

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import com.brexther.brexsearch.model.AiProviderKind
import com.brexther.brexsearch.model.PasswordCredential
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.security.KeyStore

/**
 * Hardware-backed Android Keystore (AES-256-GCM) vault for AI provider keys and saved passwords.
 */
class VaultStorage(context: Context) {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    var isHardwareEncrypted: Boolean = true
        private set

    private val prefs: SharedPreferences = createVaultPrefs(context.applicationContext)

    private fun createVaultPrefs(appContext: Context): SharedPreferences {
        fun openEncrypted(): SharedPreferences {
            val masterKey = MasterKey.Builder(appContext)
                .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                .build()
            return EncryptedSharedPreferences.create(
                appContext,
                "brex_secure_vault",
                masterKey,
                EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
            )
        }
        return runCatching { openEncrypted() }.recoverCatching {
            // Reset corrupted Keystore entry and recreate hardware-backed AES-256-GCM vault
            runCatching {
                val ks = KeyStore.getInstance("AndroidKeyStore")
                ks.load(null)
                ks.deleteEntry(MasterKey.DEFAULT_MASTER_KEY_ALIAS)
            }
            appContext.deleteSharedPreferences("brex_secure_vault")
            openEncrypted()
        }.getOrElse { err ->
            isHardwareEncrypted = false
            throw IllegalStateException("Hardware-backed Android Keystore initialization failed", err)
        }
    }

    fun getAiKey(provider: AiProviderKind): String =
        prefs.getString("ai_key_${provider.name}", "")?.trim().orEmpty()

    fun hasAiKey(provider: AiProviderKind): Boolean = getAiKey(provider).isNotEmpty()

    fun setAiKey(provider: AiProviderKind, rawKey: String) {
        val clean = rawKey.trim()
        if (clean.isEmpty()) {
            prefs.edit().remove("ai_key_${provider.name}").apply()
        } else {
            prefs.edit().putString("ai_key_${provider.name}", clean).apply()
        }
    }

    fun clearAiKey(provider: AiProviderKind) {
        prefs.edit().remove("ai_key_${provider.name}").apply()
    }

    fun maskedKey(provider: AiProviderKind): String {
        val k = getAiKey(provider)
        if (k.isEmpty()) return ""
        if (k.length <= 8) return "••••••••"
        return "${k.take(4)}••••${k.takeLast(4)}"
    }

    fun loadPasswords(): List<PasswordCredential> {
        val raw = prefs.getString("vault_passwords_json", null) ?: return emptyList()
        return runCatching { json.decodeFromString<List<PasswordCredential>>(raw) }.getOrDefault(emptyList())
    }

    fun savePasswords(items: List<PasswordCredential>) {
        prefs.edit().putString("vault_passwords_json", json.encodeToString(items)).apply()
    }

    fun getCloudSessionJson(): String? = prefs.getString("cloud_sync_session_json", null)

    fun saveCloudSessionJson(raw: String?) {
        if (raw.isNullOrBlank()) {
            prefs.edit().remove("cloud_sync_session_json").apply()
        } else {
            prefs.edit().putString("cloud_sync_session_json", raw).apply()
        }
    }
}
