import com.gamevault.remote.control.Gestures

fun check(cond: Boolean, msg: String) {
    if (!cond) { System.err.println("FAIL: $msg"); kotlin.system.exitProcess(1) }
    println("ok  - $msg")
}

fun main() {
    val w = 1080; val h = 2400
    val tap = Gestures.plan(mapOf("type" to "tap", "x" to 0.5, "y" to 0.25), w, h) as Gestures.Action.Touch
    val s = tap.strokes.single()
    check(s.points.single().x in 538f..541f && s.points.single().y in 598f..601f, "tap lands where clicked")
    val out = Gestures.plan(mapOf("type" to "tap", "x" to 7.0, "y" to -2.0), w, h) as Gestures.Action.Touch
    check(out.strokes[0].points[0].x == (w - 1).toFloat() && out.strokes[0].points[0].y == 0f, "coordinates stay on the screen")
    val long = Gestures.plan(mapOf("type" to "long", "x" to 0.1, "y" to 0.1, "ms" to 50), w, h) as Gestures.Action.Touch
    check(long.strokes[0].durationMs >= 500, "long press lasts long enough")
    val pts = (0..200).map { listOf(0.5, 0.8 - it * 0.003, it * 5) }
    val sw = Gestures.plan(mapOf("type" to "swipe", "points" to pts), w, h) as Gestures.Action.Touch
    check(sw.strokes[0].points.size <= 62 && sw.strokes[0].durationMs == 1000L, "swipe keeps shape and timing")
    val sc = Gestures.plan(mapOf("type" to "scroll", "x" to 0.5, "y" to 0.5, "dy" to 1.0), w, h) as Gestures.Action.Touch
    check(sc.strokes[0].points[1].y < sc.strokes[0].points[0].y, "wheel down moves the finger up")
    val pinch = Gestures.plan(mapOf("type" to "pinch", "x" to 0.5, "y" to 0.5, "scale" to 2.0), w, h) as Gestures.Action.Touch
    check(pinch.strokes.size == 2, "pinch uses two fingers")
    check(Gestures.plan(mapOf("type" to "key", "key" to "back"), w, h) == Gestures.Action.Key("back"), "back key")
    check(Gestures.plan(mapOf("type" to "key", "key" to "rm -rf"), w, h) == null, "unknown keys ignored")
    check(Gestures.plan(mapOf("type" to "evil"), w, h) == null, "unknown events ignored")
    check(Gestures.backspace("Hallo😀") == "Hallo" && Gestures.backspace("") == "", "backspace keeps emoji whole")
    println("ALL PASSED")
}
