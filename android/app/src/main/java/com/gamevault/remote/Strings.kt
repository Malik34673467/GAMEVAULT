package com.gamevault.remote

import java.util.Locale

/** German when the phone is set to German, English otherwise. */
object S {
    val de: Boolean get() = Locale.getDefault().language == "de"
    fun t(de: String, en: String) = if (this.de) de else en

    // Error codes from the PC → readable text
    fun error(code: String?): String = when {
        code == null -> t("Unbekannter Fehler", "Unknown error")
        code == "offline" -> t("Nicht mit dem PC verbunden", "Not connected to the PC")
        code == "timeout" -> t("Der PC antwortet nicht", "The PC does not respond")
        code.startsWith("forbidden:") -> t(
            "Dafür fehlt diesem Handy das Recht – am PC unter Remote freigeben.",
            "This phone lacks the right for that – allow it on the PC under Remote.",
        )
        code == "wrong_code" -> t("Falscher oder abgelaufener Code", "Wrong or expired code")
        code == "pairing_closed" -> t("Am PC ist gerade kein Kopplungscode offen", "No pairing code is open on the PC")
        code == "not_allowed" -> t("Am PC abgelehnt oder nicht rechtzeitig bestätigt", "Denied on the PC or not confirmed in time")
        code == "busy" -> t("Ein anderes Gerät teilt gerade seinen Bildschirm", "Another device is sharing its screen")
        code == "program_missing" -> t("Das Programm wurde auf dem PC nicht gefunden", "The program was not found on the PC")
        code == "no_cover" -> t("Kein Bild", "No image")
        code == "windows_only" -> t("Nur unter Windows möglich", "Only possible on Windows")
        code == "too_long" -> t("Text zu lang", "Text too long")
        code.contains("http_only") -> t("Nur http- und https-Links", "Only http and https links")
        code.contains("not_writable") -> t("Der PC kann nicht in den Download-Ordner schreiben", "The PC cannot write to the download folder")
        code.contains("too_many") -> t("Zu viele Einträge", "Too many entries")
        code.contains("already_running") -> t("Das Spiel läuft bereits", "The game is already running")
        else -> t("Fehler: $code", "Error: $code")
    }
}
