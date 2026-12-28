package com.gamevault.remote.net

/** Short list from the release notes (Markdown) for the update screen. */
object Notes {
    private val bullet = Regex("^\\s{0,1}[-*•] +(.+)$")
    private val head = Regex("^(.{6,60}?)(?::|\\.| – )\\s")

    fun points(markdown: String?, max: Int = 4): List<String> {
        if (markdown.isNullOrBlank()) return emptyList()
        val out = ArrayList<String>()
        var sections = 0
        for (line in markdown.replace("\r", "").split("\n")) {
            // Only the newest version.
            if (line.startsWith("## ") && ++sections > 1) break
            val raw = bullet.find(line)?.groupValues?.get(1) ?: continue
            val text = raw.replace(Regex("\\*\\*(.+?)\\*\\*"), "$1").replace(Regex("`(.+?)`"), "$1").replace(Regex("\\[(.+?)\\]\\(.+?\\)"), "$1").trim()
            val short = head.find("$text ")?.groupValues?.get(1) ?: text
            if (short.isNotEmpty()) out.add(if (short.length > 70) short.take(67).trimEnd() + " …" else short)
            if (out.size >= max) break
        }
        return out
    }
}
