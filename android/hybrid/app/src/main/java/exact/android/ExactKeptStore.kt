package exact.android

import android.os.Process
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * Single-threaded daemon I/O helper for persisted kept-answers snapshots (`exact-kept.bin`)
 * and early background launch work.
 */
internal class ExactKeptStore(private val cacheDir: File) {
    private val writeSeq = AtomicInteger(0)
    private val lock = Any()
    private var destroyed: Boolean = false
    private val executor = Executors.newSingleThreadExecutor { r ->
        Thread(r, "exact-kept-io").apply { isDaemon = true }
    }

    fun execute(block: () -> Unit): Boolean {
        synchronized(lock) {
            if (destroyed || executor.isShutdown) return false
            return try {
                executor.execute(block)
                true
            } catch (_: RejectedExecutionException) {
                false
            }
        }
    }

    fun read(): ByteArray? {
        val file = File(cacheDir, KEPT_FILE_NAME)
        if (!file.isFile || file.length() <= 0L || file.length() > MAX_KEPT_BYTES) return null
        return try {
            file.readBytes()
        } catch (_: Throwable) {
            null
        }
    }

    fun writeAsync(windowSessionId: Long, bytes: ByteArray) {
        val seq = writeSeq.incrementAndGet()
        val pid = Process.myPid()
        val tmpName = "exact-kept.$pid.$windowSessionId.$seq.tmp"
        execute {
            writeAtomically(cacheDir, bytes, tmpName)
        }
    }

    /** Wait for all previously queued kept-answers writes to flush and sync to storage. */
    fun flush(timeoutMs: Long = FLUSH_TIMEOUT_MS): Boolean {
        val barrier = synchronized(lock) {
            if (executor.isShutdown) return false
            try {
                executor.submit {}
            } catch (_: RejectedExecutionException) {
                return false
            }
        }
        return try {
            barrier.get(timeoutMs, TimeUnit.MILLISECONDS)
            true
        } catch (_: Throwable) {
            false
        }
    }

    fun markDestroyed() {
        synchronized(lock) {
            destroyed = true
        }
    }

    fun shutdown() {
        synchronized(lock) {
            destroyed = true
            executor.shutdown()
        }
    }

    internal companion object {
        const val KEPT_FILE_NAME = "exact-kept.bin"
        const val MAX_KEPT_BYTES = 512L * 1024L
        const val FLUSH_TIMEOUT_MS = 1000L

        /**
         * Persist [bytes] to a unique sibling temp file, flush and `fsync` its descriptor, and
         * atomically replace `exact-kept.bin` without ever deleting the prior durable snapshot
         * on failure or crash cut.
         */
        fun writeAtomically(
            dir: File,
            bytes: ByteArray,
            tmpName: String,
            syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
            renameFile: (File, File) -> Boolean = { src, dst -> src.renameTo(dst) },
        ): Boolean {
            if (bytes.isEmpty() || bytes.size.toLong() > MAX_KEPT_BYTES) return false
            val target = File(dir, KEPT_FILE_NAME)
            val tmp = File(dir, tmpName)
            return try {
                FileOutputStream(tmp).use { fos ->
                    fos.write(bytes)
                    fos.flush()
                    syncFile(fos)
                }
                if (renameFile(tmp, target)) {
                    true
                } else {
                    tmp.delete()
                    false
                }
            } catch (_: Throwable) {
                tmp.delete()
                false
            }
        }
    }
}
