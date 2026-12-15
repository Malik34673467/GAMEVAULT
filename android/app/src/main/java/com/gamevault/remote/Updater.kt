package com.gamevault.remote

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * In-app updates: asks GitHub for the newest release, downloads the APK and hands it to
 * Android's package installer. Before installing it checks what usually makes Android
 * answer only "App not installed" (other signing key, older version) and says so plainly.
 */
object Updater {
    const val REPO = "Malik34673467/GAMEVAULT"
    private const val ACTION_RESULT = "com.gamevault.remote.UPDATE_RESULT"
    private const val CHECK_EVERY_MS = 6 * 60 * 60 * 1000L

    data class Release(val version: String, val notes: String, val apkUrl: String?, val apkSize: Long, val page: String)

    enum class Phase { IDLE, CHECKING, DOWNLOADING, INSTALLING, FAILED }

    @Volatile var latest: Release? = null; private set
    @Volatile var phase = Phase.IDLE; private set
    @Volatile var progress = 0.0; private set
    @Volatile var message: String? = null; private set
    @Volatile var lastCheck = 0L; private set

    private val listeners = mutableListOf<() -> Unit>()
    fun listen(l: () -> Unit) = synchronized(listeners) { listeners.add(l) }
    fun unlisten(l: () -> Unit) = synchronized(listeners) { listeners.remove(l) }
    private fun changed() {
        val ls = synchronized(listeners) { listeners.toList() }
        App.instance.main.post { ls.forEach { it() } }
    }
    private fun set(p: Phase, msg: String? = message) { phase = p; message = msg; changed() }

    fun currentVersion(ctx: Context): String =
        try { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: "0" } catch (_: Exception) { "0" }

    /** True when [latest] is newer than the installed app. */
    fun updateAvailable(ctx: Context): Boolean = latest?.let { newer(it.version, currentVersion(ctx)) } ?: false

    /** 1.10.0 > 1.9.3; ignores a leading "v" and anything after "-". */
    fun newer(a: String, b: String): Boolean {
        fun parts(s: String) = s.trim().removePrefix("v").substringBefore('-').split('.').map { it.toIntOrNull() ?: 0 }
        val x = parts(a); val y = parts(b)
        for (i in 0 until maxOf(x.size, y.size)) {
            val d = x.getOrElse(i) { 0 } - y.getOrElse(i) { 0 }
            if (d != 0) return d > 0
        }
        return false
    }

    /** Checks GitHub (at most every 6 hours unless [force]). [done] runs on the UI thread. */
    fun check(ctx: Context, force: Boolean = false, done: (Release?) -> Unit = {}) {
        if (phase == Phase.CHECKING || phase == Phase.DOWNLOADING || phase == Phase.INSTALLING) { App.instance.main.post { done(latest) }; return }
        if (!force && System.currentTimeMillis() - lastCheck < CHECK_EVERY_MS && latest != null) { done(latest); return }
        set(Phase.CHECKING, null)
        Thread {
            val r = try {
                val c = URL("https://api.github.com/repos/$REPO/releases/latest").openConnection() as HttpURLConnection
                c.connectTimeout = 10_000; c.readTimeout = 15_000
                c.setRequestProperty("Accept", "application/vnd.github+json")
                c.setRequestProperty("User-Agent", "GAMEVAULT-Remote")
                if (c.responseCode != 200) throw RuntimeException("GitHub ${c.responseCode}")
                val j = JSONObject(c.inputStream.bufferedReader().use { it.readText() })
                val assets = j.optJSONArray("assets")
                var url: String? = null; var size = 0L
                for (i in 0 until (assets?.length() ?: 0)) {
                    val a = assets!!.getJSONObject(i)
                    val n = a.optString("name")
                    if (n.startsWith("GAMEVAULT-Remote") && n.endsWith(".apk")) { url = a.optString("browser_download_url"); size = a.optLong("size") }
                }
                Release(j.optString("tag_name").removePrefix("v"), j.optString("body"), url, size, j.optString("html_url"))
            } catch (e: Exception) {
                set(Phase.FAILED, S.t("Prüfen fehlgeschlagen: ", "Check failed: ") + (e.message ?: e.javaClass.simpleName))
                App.instance.main.post { done(null) }
                return@Thread
            }
            latest = r
            lastCheck = System.currentTimeMillis()
            set(Phase.IDLE, null)
            App.instance.main.post { done(r) }
        }.start()
    }

    /** Downloads the newest APK, checks it and starts the installer. */
    fun downloadAndInstall(ctx: Context) {
        val rel = latest ?: return
        val url = rel.apkUrl ?: run { set(Phase.FAILED, S.t("Dieses Release hat keine Handy-App (APK).", "This release has no phone app (APK).")); return }
        if (!canInstall(ctx)) { openInstallPermission(ctx); return }
        set(Phase.DOWNLOADING, null)
        progress = 0.0
        Thread {
            val dir = File(ctx.cacheDir, "update").apply { mkdirs(); listFiles()?.forEach { it.delete() } }
            val file = File(dir, "GAMEVAULT-Remote-${rel.version}.apk")
            try {
                var c = URL(url).openConnection() as HttpURLConnection
                c.connectTimeout = 15_000; c.readTimeout = 30_000
                c.setRequestProperty("User-Agent", "GAMEVAULT-Remote")
                // GitHub sends release files from another host; follow up to 5 redirects.
                var hops = 0
                while (c.responseCode in 301..308 && hops++ < 5) {
                    val next = c.getHeaderField("Location") ?: break
                    c.disconnect()
                    c = URL(URL(url), next).openConnection() as HttpURLConnection
                    c.connectTimeout = 15_000; c.readTimeout = 30_000
                }
                if (c.responseCode != 200) throw RuntimeException("HTTP ${c.responseCode}")
                val total = c.contentLengthLong.takeIf { it > 0 } ?: rel.apkSize
                var got = 0L; var lastUi = 0L
                c.inputStream.use { inp ->
                    file.outputStream().use { out ->
                        val buf = ByteArray(64 * 1024)
                        while (true) {
                            val n = inp.read(buf); if (n < 0) break
                            out.write(buf, 0, n); got += n
                            if (total > 0 && System.currentTimeMillis() - lastUi > 150) { progress = got.toDouble() / total; lastUi = System.currentTimeMillis(); changed() }
                        }
                    }
                }
                if (total > 0 && got != total) throw RuntimeException(S.t("Download unvollständig", "Download incomplete"))
            } catch (e: Exception) {
                set(Phase.FAILED, S.t("Download fehlgeschlagen: ", "Download failed: ") + (e.message ?: e.javaClass.simpleName))
                return@Thread
            }
            progress = 1.0
            precheck(ctx, file)?.let { set(Phase.FAILED, it); return@Thread }
            set(Phase.INSTALLING, null)
            try { install(ctx, file) } catch (e: Exception) {
                set(Phase.FAILED, S.t("Installation konnte nicht starten: ", "Could not start the install: ") + (e.message ?: e.javaClass.simpleName))
            }
        }.start()
    }

    // ----- Checks -------------------------------------------------------------------

    /** The reasons Android would only call "App not installed" – found before installing. */
    fun precheck(ctx: Context, apk: File): String? {
        val pm = ctx.packageManager
        val flags = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else @Suppress("DEPRECATION") PackageManager.GET_SIGNATURES
        val archive = pm.getPackageArchiveInfo(apk.path, flags)
            ?: return S.t("Die heruntergeladene Datei ist beschädigt. Bitte erneut versuchen.", "The downloaded file is damaged. Please try again.")
        if (archive.packageName != ctx.packageName) return S.t("Die Datei ist nicht GAMEVAULT Remote.", "The file is not GAMEVAULT Remote.")
        val installed = pm.getPackageInfo(ctx.packageName, flags)
        if (versionCode(archive) < versionCode(installed)) return S.t(
            "Die neue Datei (${archive.versionName}) ist älter als die installierte App (${installed.versionName}). Android installiert keine älteren Versionen.",
            "The new file (${archive.versionName}) is older than the installed app (${installed.versionName}). Android does not install older versions.",
        )
        val a = signers(archive); val b = signers(installed)
        if (a.isNotEmpty() && b.isNotEmpty() && a.intersect(b).isEmpty()) return S.t(
            "Die installierte App wurde mit einem anderen Schlüssel signiert (z. B. eine alte Version oder ein Test-Build). " +
                "Android lässt dieses Update deshalb nicht zu. Einmal die App deinstallieren und die neue Version installieren – danach klappen Updates hier direkt. Danach neu koppeln.",
            "The installed app was signed with a different key (e.g. an old version or a test build). " +
                "Android therefore refuses this update. Uninstall the app once and install the new version – after that updates work right here. Pair again afterwards.",
        )
        return null
    }

    @Suppress("DEPRECATION")
    private fun versionCode(p: PackageInfo): Long = if (Build.VERSION.SDK_INT >= 28) p.longVersionCode else p.versionCode.toLong()

    @Suppress("DEPRECATION")
    private fun signers(p: PackageInfo): Set<String> {
        val sigs = if (Build.VERSION.SDK_INT >= 28) {
            val si = p.signingInfo ?: return emptySet()
            if (si.hasMultipleSigners()) si.apkContentsSigners else si.signingCertificateHistory
        } else p.signatures
        return sigs?.map { MessageDigest.getInstance("SHA-256").digest(it.toByteArray()).joinToString("") { b -> "%02x".format(b) } }?.toSet() ?: emptySet()
    }

    /** Fingerprint of the installed app's key (first 16 hex chars) – shown on the update page. */
    fun installedKey(ctx: Context): String? = try {
        val flags = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else @Suppress("DEPRECATION") PackageManager.GET_SIGNATURES
        signers(ctx.packageManager.getPackageInfo(ctx.packageName, flags)).firstOrNull()?.take(16)
    } catch (_: Exception) { null }

    // ----- Install --------------------------------------------------------------------

    fun canInstall(ctx: Context) = ctx.packageManager.canRequestPackageInstalls()

    /** Android asks once: "Allow GAMEVAULT Remote to install apps". */
    fun openInstallPermission(ctx: Context) {
        set(Phase.IDLE, S.t(
            "Erlaube einmal „Apps aus dieser Quelle installieren“ für GAMEVAULT Remote und tippe dann nochmal auf Aktualisieren.",
            "Allow \"Install from this source\" once for GAMEVAULT Remote, then tap Update again.",
        ))
        ctx.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${ctx.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    private fun install(ctx: Context, apk: File) {
        val installer = ctx.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(ctx.packageName)
            setSize(apk.length())
            if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        installer.openSession(id).use { s ->
            apk.inputStream().use { inp -> s.openWrite("base.apk", 0, apk.length()).use { out -> inp.copyTo(out); s.fsync(out) } }
            val intent = Intent(ctx, UpdateReceiver::class.java).setAction(ACTION_RESULT)
            val pi = PendingIntent.getBroadcast(ctx, id, intent, PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0))
            s.commit(pi.intentSender)
        }
    }

    /** Result from the package installer (also "please confirm"). */
    internal fun onResult(ctx: Context, i: Intent) {
        val status = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        val detail = i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
        when (status) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirm = if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) else i.getParcelableExtra(Intent.EXTRA_INTENT)
                confirm?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)?.let { ctx.startActivity(it) }
            }
            PackageInstaller.STATUS_SUCCESS -> set(Phase.IDLE, S.t("Aktualisiert.", "Updated."))
            else -> set(Phase.FAILED, reason(status) + (detail?.let { "\n($it)" } ?: ""))
        }
    }

    fun reason(status: Int): String = when (status) {
        PackageInstaller.STATUS_FAILURE_ABORTED -> S.t("Installation abgebrochen.", "Install cancelled.")
        PackageInstaller.STATUS_FAILURE_BLOCKED -> S.t(
            "Android hat die Installation blockiert – meist Play Protect oder der Samsung „Auto Blocker“. In Play Protect „Trotzdem installieren“ wählen bzw. Auto Blocker kurz ausschalten.",
            "Android blocked the install – usually Play Protect or Samsung \"Auto Blocker\". Choose \"Install anyway\" in Play Protect or turn Auto Blocker off briefly.",
        )
        PackageInstaller.STATUS_FAILURE_CONFLICT, PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> S.t(
            "Die neue Version passt nicht zur installierten (anderer Schlüssel oder ältere Version). Einmal deinstallieren, dann installieren – danach klappen Updates direkt.",
            "The new version does not match the installed one (different key or older version). Uninstall once, then install – after that updates work directly.",
        )
        PackageInstaller.STATUS_FAILURE_INVALID -> S.t("Die Datei ist beschädigt. Bitte erneut herunterladen.", "The file is damaged. Please download it again.")
        PackageInstaller.STATUS_FAILURE_STORAGE -> S.t("Nicht genug Speicherplatz auf dem Handy.", "Not enough storage on the phone.")
        else -> S.t("Installation fehlgeschlagen.", "Install failed.")
    }
}

/**
 * Looks for a new app version in the background about twice a day – also when the app is
 * closed and no PC is connected (it asks GitHub directly) – and shows a notification.
 */
class UpdateJob : android.app.job.JobService() {
    override fun onStartJob(params: android.app.job.JobParameters): Boolean {
        Updater.check(this, force = true) { rel ->
            if (rel?.apkUrl != null && Updater.updateAvailable(this)) {
                val prefs = getSharedPreferences("gamevault", MODE_PRIVATE)
                if (prefs.getString("update.notified", null) != rel.version) {
                    prefs.edit().putString("update.notified", rel.version).apply()
                    App.instance.notifier.update(rel.version)
                }
            }
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: android.app.job.JobParameters) = true

    companion object {
        private const val JOB_ID = 4711

        /** Registers the twice-daily check once (survives restarts of the phone). */
        fun schedule(ctx: Context) {
            val js = ctx.getSystemService(android.app.job.JobScheduler::class.java) ?: return
            if (js.getPendingJob(JOB_ID) != null) return
            val job = android.app.job.JobInfo.Builder(JOB_ID, android.content.ComponentName(ctx, UpdateJob::class.java))
                .setRequiredNetworkType(android.app.job.JobInfo.NETWORK_TYPE_ANY)
                .setPeriodic(12 * 60 * 60 * 1000L)
                .setPersisted(true)
                .build()
            try { js.schedule(job) } catch (_: Exception) {}
        }
    }
}

/** Receives the package installer's answer (declared in the manifest, not exported). */
class UpdateReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = Updater.onResult(context, intent)
}
