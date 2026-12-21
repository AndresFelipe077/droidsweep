package io.github.andresfelipe077.droidsweep.maintenance

import android.content.Context
import androidx.core.content.edit
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import io.github.andresfelipe077.droidsweep.boot.BootReceiver
import io.github.andresfelipe077.droidsweep.core.Agent
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import rikka.shizuku.Shizuku
import java.util.concurrent.TimeUnit

/**
 * Weekly cleanup of app caches and junk files, while charging.
 * Needs Shizuku running; otherwise it reminds the user to start it.
 */
class MaintenanceWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        if (!Shizuku.pingBinder()) {
            BootReceiver.showShizukuStoppedNotification(applicationContext)
            return Result.success() // try again next week instead of retrying in a loop
        }
        return withContext(Dispatchers.IO) {
            runCatching { Agent(applicationContext).maintenance() }.fold(
                { freedKb ->
                    WeeklyMaintenance.recordRun(applicationContext, freedKb)
                    Result.success()
                },
                { Result.retry() },
            )
        }
    }
}

object WeeklyMaintenance {
    private const val WORK_NAME = "weekly-maintenance"
    private const val PREFS = "maintenance"
    private const val KEY_ENABLED = "enabled"
    private const val KEY_LAST_RUN = "lastRun"
    private const val KEY_LAST_FREED = "lastFreedKb"

    fun isEnabled(context: Context): Boolean = prefs(context).getBoolean(KEY_ENABLED, false)

    /** Last run: (epoch millis, KiB freed), or null if it never ran. */
    fun lastRun(context: Context): Pair<Long, Long>? = prefs(context).run {
        val time = getLong(KEY_LAST_RUN, 0)
        if (time == 0L) null else time to getLong(KEY_LAST_FREED, 0)
    }

    fun setEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit { putBoolean(KEY_ENABLED, enabled) }
        val work = WorkManager.getInstance(context)
        if (enabled) {
            // Charging only: "idle + charging" may never be met on some devices.
            val constraints = Constraints.Builder().setRequiresCharging(true).build()
            val request = PeriodicWorkRequestBuilder<MaintenanceWorker>(7, TimeUnit.DAYS)
                .setConstraints(constraints)
                .build()
            work.enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.UPDATE, request)
        } else {
            work.cancelUniqueWork(WORK_NAME)
        }
    }

    internal fun recordRun(context: Context, freedKb: Long) {
        prefs(context).edit {
            putLong(KEY_LAST_RUN, System.currentTimeMillis())
            putLong(KEY_LAST_FREED, freedKb)
        }
    }

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}
