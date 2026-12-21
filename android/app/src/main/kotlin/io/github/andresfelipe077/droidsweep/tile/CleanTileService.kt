package io.github.andresfelipe077.droidsweep.tile

import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.widget.Toast
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.boot.BootReceiver
import io.github.andresfelipe077.droidsweep.core.Agent
import io.github.andresfelipe077.droidsweep.core.humanKb
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import rikka.shizuku.Shizuku
import java.util.Locale

/** Quick settings tile: one tap clears app caches and junk files. */
class CleanTileService : TileService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var running = false

    override fun onStartListening() {
        render(if (running) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE, running)
    }

    override fun onClick() {
        if (running) return
        if (!Shizuku.pingBinder()) {
            BootReceiver.showShizukuStoppedNotification(this)
            toast(getString(R.string.tile_shizuku_stopped))
            return
        }
        running = true
        render(Tile.STATE_ACTIVE, cleaning = true)
        scope.launch {
            val message = withContext(Dispatchers.IO) {
                runCatching { Agent(applicationContext).maintenance() }.fold(
                    { getString(R.string.result_cleaned, humanKb(it, Locale.getDefault())) },
                    { getString(R.string.tile_failed) },
                )
            }
            running = false
            render(Tile.STATE_INACTIVE, cleaning = false)
            toast(message)
        }
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private fun render(state: Int, cleaning: Boolean) {
        val tile = qsTile ?: return
        tile.state = state
        tile.label = getString(R.string.tile_label)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = getString(if (cleaning) R.string.tile_cleaning else R.string.tile_subtitle)
        }
        tile.updateTile()
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_LONG).show()
}
