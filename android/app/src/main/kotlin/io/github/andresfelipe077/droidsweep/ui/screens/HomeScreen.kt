package io.github.andresfelipe077.droidsweep.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.DeviceInfo
import io.github.andresfelipe077.droidsweep.core.humanKb
import io.github.andresfelipe077.droidsweep.ui.UiState

private val ANIMATION_OPTIONS = listOf("0" to R.string.anim_off, "0.5" to R.string.anim_fast, "1" to R.string.anim_normal)

@Composable
fun HomeScreen(
    state: UiState,
    onQuickClean: () -> Unit,
    onOptimize: () -> Unit,
    onAnimationScale: (String) -> Unit,
    onReapply: () -> Unit,
    onForget: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val idle = state.busy == null
    Column(
        modifier.verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        state.lostChanges?.let { lost ->
            SectionCard("⚠️ " + stringResource(R.string.lost_title, lost.count), description = stringResource(R.string.lost_text)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = onReapply, enabled = idle) { Text(stringResource(R.string.lost_reapply)) }
                    OutlinedButton(onClick = onForget, enabled = idle) { Text(stringResource(R.string.lost_forget)) }
                }
            }
        }

        state.device?.let { DeviceCard(it) }

        SectionCard(stringResource(R.string.quick_clean), description = stringResource(R.string.quick_clean_desc)) {
            Button(onClick = onQuickClean, enabled = idle, modifier = Modifier.fillMaxWidth()) {
                Text("🧹 " + stringResource(R.string.quick_clean))
            }
        }

        SectionCard(stringResource(R.string.optimize), description = stringResource(R.string.optimize_desc)) {
            OutlinedButton(onClick = onOptimize, enabled = idle, modifier = Modifier.fillMaxWidth()) {
                Text("⚡ " + stringResource(R.string.optimize))
            }
        }

        SectionCard(stringResource(R.string.animations), description = stringResource(R.string.animations_desc)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ANIMATION_OPTIONS.forEach { (scale, label) ->
                    FilterChip(
                        selected = state.animationScale.toFloatOrNull() == scale.toFloat(),
                        onClick = { onAnimationScale(scale) },
                        enabled = idle,
                        label = { Text(stringResource(label)) },
                    )
                }
            }
        }
    }
}

@Composable
private fun DeviceCard(device: DeviceInfo) {
    val subtitle = listOf("Android ${device.android}", device.vendorOs).filter { it.isNotBlank() }.joinToString(" · ")
    SectionCard(title = "📱 ${device.manufacturer} ${device.model}", description = subtitle) {
        Text(stringResource(R.string.storage), style = MaterialTheme.typography.labelLarge)
        LinearProgressIndicator(progress = { device.storageUsedFraction }, modifier = Modifier.fillMaxWidth())
        Text(stringResource(R.string.storage_free, humanKb(device.storageFreeKb), humanKb(device.storageTotalKb)))

        Text(stringResource(R.string.ram), style = MaterialTheme.typography.labelLarge)
        Text(stringResource(R.string.ram_value, humanKb(device.memAvailableKb), humanKb(device.memTotalKb)))

        device.batteryPercent?.let {
            Text("${stringResource(R.string.battery)}: $it%", style = MaterialTheme.typography.labelLarge)
        }
        Text(
            stringResource(R.string.apps_count, device.packages, device.userPackages),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
