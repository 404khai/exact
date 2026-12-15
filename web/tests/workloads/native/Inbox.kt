package exact.android

import org.json.JSONObject

/** Call from the control thread. Each read observes the applied UI scene.
 * The fling returns the list's settled vertical offset in density-independent pixels.
 */
internal class Inbox(
    private val read: (String) -> String,
    private val tap: (String) -> Unit,
    private val edit: (String, String) -> Unit,
    private val fling: () -> Float,
) {
    fun run(): JSONObject {
        val results = JSONObject()
        fun expect(key: String, value: String) {
            val deadline = System.nanoTime() + 2_000_000_000L
            while (read(key) != value) {
                check(System.nanoTime() < deadline) { "$key expected $value, got ${read(key)}" }
                Thread.sleep(2)
            }
        }
        fun timed(button: String, key: String, value: String) {
            val start = System.nanoTime()
            tap(button)
            expect(key, value)
            results.put(button + "_ms", (System.nanoTime() - start) / 1e6)
        }
        expect("count", "200")
        expect("cursor", "0")
        timed("switch", "cursor", "50000")
        timed("archive", "cursor", "50001")
        expect("count", "199")
        timed("undo", "cursor", "50000")
        expect("count", "200")
        timed("search", "mode", "Search")
        edit("query", "invoice")
        expect("count", "40")
        edit("query", "")
        expect("count", "200")
        timed("dismiss", "mode", "Updates")
        timed("palette", "mode", "Commands")
        edit("query", "Undo")
        timed("winner", "runs", "1")
        expect("mode", "Updates")
        val offset = fling()
        check(offset >= 36 && offset < 7200) { "No valid scroll displacement: $offset" }
        val id = 50000 + (offset / 36).toInt() + 2
        timed("thread-$id", "cursor", id.toString())
        return results.put("offset_dp", offset)
    }
}
