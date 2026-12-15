package exact.android

import android.widget.EditText
import org.json.JSONArray
import org.json.JSONObject

/** Run on a control thread. Each callback into the activity is synchronous.
 * The barrier waits for previously posted owner tasks and then the UI queue.
 */
internal class Dashboard(
    private val ui: (() -> Unit) -> Unit,
    private val field: () -> EditText,
    private val read: (String) -> String,
    private val tapMark: () -> Unit,
    private val barrier: () -> Unit,
) {
    fun run(mode: String): JSONObject {
        require(mode in listOf("uncapped", "interaction", "paced"))
        ui {
            check(read("receipt") == "0,0" && read("clicks") == "0")
            field().apply {
                showSoftInputOnFocus = false
                check(hasFocus() || requestFocus())
            }
        }
        val latencies = ArrayList<Double>(100)
        var marks = 0
        var dispatch = 0L
        val start = System.nanoTime()
        for (end in 100..10000 step 100) {
            val interact = mode == "interaction"
            val tap = interact || end == 100 || end == 3000 || end == 6000
            var sent = 0L
            ui {
                val feed = field()
                val before = System.nanoTime()
                for (n in end - 99..end) feed.setText(n.toString())
                sent = System.nanoTime()
                dispatch += sent - before
                if (tap) {
                    marks++
                    tapMark()
                }
            }
            barrier()
            ui {
                check(read("receipt") == "$end,$end" && read("quote-7") == (end + 7).toString())
                check(read("clicks") == marks.toString()) { "Missing tap at $end" }
                if (interact) latencies.add((System.nanoTime() - sent) / 1e6)
            }
            if (mode == "paced" && end < 10000) {
                val remaining = start + end * 100000L - System.nanoTime()
                if (remaining > 0) Thread.sleep(remaining / 1000000, (remaining % 1000000).toInt())
            }
        }
        val elapsed = (System.nanoTime() - start) / 1e6
        return JSONObject().apply {
            put("mode", mode)
            put("elapsedMs", elapsed)
            put("dispatchMs", dispatch / 1e6)
            put("eventsPerSec", 10000000 / elapsed)
            put("samples", 10000)
            put("batches", 100)
            put("marks", marks)
            if (mode == "interaction") {
                put("interactionMs", JSONArray(latencies))
                put("p95Ms", latencies.sorted()[94])
            }
        }
    }
}
