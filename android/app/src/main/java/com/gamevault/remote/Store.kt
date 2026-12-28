package com.gamevault.remote

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import com.gamevault.remote.net.Credentials
import com.gamevault.remote.net.Json
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Settings of the app. The pairing (device id + secret token) is encrypted with a
 * key that never leaves the Android Keystore; uninstalling the app removes it.
 */
class Store(context: Context) {
    private val prefs: SharedPreferences = context.getSharedPreferences("gamevault", Context.MODE_PRIVATE)

    // ----- Pairing ----------------------------------------------------------------

    /** Decrypted pairing, kept in memory (decrypting on every access is slow). */
    @Volatile private var cached: Credentials? = null

    /** Set when a stored pairing exists but could not be read (it is kept, never deleted). */
    @Volatile var unreadable = false
        private set

    val hasStoredPairing: Boolean get() = prefs.contains("pairing")

    var credentials: Credentials?
        get() {
            cached?.let { return it }
            val blob = prefs.getString("pairing", null) ?: return null
            // The Keystore can be briefly busy (e.g. right after boot) – try twice.
            for (attempt in 0 until 2) {
                try {
                    val m = Json.obj(decrypt(blob))
                    val c = Credentials(
                        deviceId = m.str("deviceId")!!,
                        token = m.str("token")!!,
                        fp = m.str("fp")!!,
                        hosts = m["hosts"].asList().mapNotNull { it as? String },
                        port = m.long("port")!!.toInt(),
                        pcName = m.str("pcName") ?: "PC",
                    )
                    cached = c
                    unreadable = false
                    return c
                } catch (e: Exception) {
                    android.util.Log.w("GameVaultStore", "pairing could not be read (attempt ${attempt + 1})", e)
                    if (attempt == 0) Thread.sleep(150)
                }
            }
            // Not silently "unpaired": the data stays, the app says what happened.
            unreadable = true
            return null
        }
        set(c) {
            cached = c
            unreadable = false
            if (c == null) {
                prefs.edit().remove("pairing").apply()
                return
            }
            val json = Json.write(
                mapOf(
                    "deviceId" to c.deviceId, "token" to c.token, "fp" to c.fp,
                    "hosts" to c.hosts, "port" to c.port, "pcName" to c.pcName,
                ),
            )
            // commit(): written before we go on – an app update right after pairing keeps it.
            prefs.edit().putString("pairing", encrypt(json)).commit()
        }

    /**
     * Fixed identity of this phone for the PC (SHA-256, the raw ID never leaves the phone).
     * Android keeps the ID for this app across updates and reinstalls (same signing key),
     * so after a reinstall the PC reuses the old entry instead of adding a duplicate.
     */
    fun phoneIdentity(context: Context): String {
        @android.annotation.SuppressLint("HardwareIds")
        val androidId = android.provider.Settings.Secure.getString(context.contentResolver, android.provider.Settings.Secure.ANDROID_ID)
        val base = androidId?.takeIf { it.isNotBlank() && it != "9774d56d682e549c" } ?: prefs.getString("installId", null) ?: run {
            val r = java.util.UUID.randomUUID().toString()
            prefs.edit().putString("installId", r).commit()
            r
        }
        return java.security.MessageDigest.getInstance("SHA-256")
            .digest("$base:gamevault-remote".toByteArray())
            .joinToString("") { "%02x".format(it) }
    }

    /** Remembers the address that worked last, so the next start is fast. */
    /** Adds addresses the PC reported (kept after the known ones, at most 8). */
    fun addHosts(hosts: List<String>) {
        val c = credentials ?: return
        val add = hosts.filter { it.isNotBlank() && it !in c.hosts }
        if (add.isEmpty()) return
        credentials = c.copy(hosts = (c.hosts + add).take(8))
    }

    fun rememberHost(host: String) {
        val c = credentials ?: return
        if (c.hosts.firstOrNull() == host) return
        credentials = c.copy(hosts = listOf(host) + c.hosts.filter { it != host }.take(5))
    }

    // ----- Preferences ------------------------------------------------------------

    /** Last chosen quality for viewing the PC screen (low · mid · high). */
    var screenPreset: String?
        get() = prefs.getString("screenPreset", null)
        set(v) = prefs.edit().putString("screenPreset", v).apply()

    /** The same, but for mobile data / on the go (saves data volume). */
    var screenPresetMobile: String?
        get() = prefs.getString("screenPreset.mobile", null)
        set(v) = prefs.edit().putString("screenPreset.mobile", v).apply()

    var background: Boolean
        get() = prefs.getBoolean("background", true)
        set(v) = prefs.edit().putBoolean("background", v).apply()

    /** Share the clipboard with the PC (only has an effect while it is on there, too). */
    var clipSync: Boolean
        get() = prefs.getBoolean("clipSync", true)
        set(v) = prefs.edit().putBoolean("clipSync", v).apply()
    /** Last clipboard change that was looked at (0 = never). */
    var clipStamp: Long
        get() = prefs.getLong("clipStamp", 0L)
        set(v) = prefs.edit().putLong("clipStamp", v).apply()

    /** The PC may show the newest photos. */
    var photos: Boolean
        get() = prefs.getBoolean("photos", false)
        set(v) = prefs.edit().putBoolean("photos", v).apply()

    fun notifyEnabled(group: String): Boolean = prefs.getBoolean("notify.$group", true)
    fun setNotify(group: String, on: Boolean) = prefs.edit().putBoolean("notify.$group", on).apply()

    var mirrorHeight: Int
        get() = prefs.getInt("mirror.height", 720)
        set(v) = prefs.edit().putInt("mirror.height", v).apply()
    var mirrorFps: Int
        get() = prefs.getInt("mirror.fps", 30)
        set(v) = prefs.edit().putInt("mirror.fps", v).apply()
    var mirrorAudio: Boolean
        get() = prefs.getBoolean("mirror.audio", true)
        set(v) = prefs.edit().putBoolean("mirror.audio", v).apply()
    var mirrorBitrate: Int
        get() = prefs.getInt("mirror.kbps", 6000)
        set(v) = prefs.edit().putInt("mirror.kbps", v).apply()

    // ----- Keystore ---------------------------------------------------------------

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return gen.generateKey()
    }

    private fun encrypt(text: String): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, key())
        val out = c.iv + c.doFinal(text.toByteArray(Charsets.UTF_8))
        return Base64.encodeToString(out, Base64.NO_WRAP)
    }

    private fun decrypt(blob: String): String {
        val raw = Base64.decode(blob, Base64.NO_WRAP)
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, raw, 0, 12))
        return String(c.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8)
    }

    companion object {
        private const val ALIAS = "gamevault-pairing"
    }
}
