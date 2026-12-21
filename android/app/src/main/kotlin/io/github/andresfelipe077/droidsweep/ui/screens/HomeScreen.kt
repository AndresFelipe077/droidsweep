package io.github.andresfelipe077.droidsweep.ui.screens

import androidx.compose.ui.Alignment
import androidx.compose.material3.Switch
import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.DeviceInfo
import io.github.andresfelipe077.droidsweep.core.DnsStatus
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
    onDns: (String) -> Unit,
    onRefreshRate: (Int) -> Unit,
    onMaintenance: (Boolean) -> Unit,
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

        state.dns?.let { DnsCard(it, state.previousDns, idle, onDns) }

        state.refreshRate?.takeIf { it.supported.size > 1 }?.let { rate ->
            SectionCard("🖥️ " + stringResource(R.string.refresh_title), description = stringResource(R.string.refresh_desc)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    rate.supported.forEach { hz ->
                        FilterChip(
                            selected = rate.current == hz,
                            onClick = { onRefreshRate(hz) },
                            enabled = idle,
                            label = { Text(stringResource(R.string.refresh_hz, hz)) },
                        )
                    }
                }
            }
        }

        SectionCard("🗓️ " + stringResource(R.string.maint_title), description = stringResource(R.string.maint_desc)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(R.string.maint_switch), Modifier.weight(1f))
                Switch(checked = state.maintenanceEnabled, onCheckedChange = onMaintenance)
            }
            val last = state.maintenanceLastRun
            Text(
                if (last == null) {
                    stringResource(R.string.maint_never)
                } else {
                    stringResource(
                        R.string.maint_last,
                        DateUtils.getRelativeTimeSpanString(last.first).toString(),
                        humanKb(last.second),
                    )
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                stringResource(R.string.maint_tile_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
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

/** Filtering resolvers offered in the app (same list as the Rust core). */
private enum class DnsProvider(val id: String, val hostname: String, val label: Int) {
    ADGUARD("adguard", "dns.adguard-dns.com", R.string.dns_adguard),
    ADGUARD_FAMILY("adguard-familia", "family.adguard-dns.com", R.string.dns_adguard_family),
    MULLVAD("mullvad", "adblock.dns.mullvad.net", R.string.dns_mullvad),
}

@Composable
private fun DnsCard(dns: DnsStatus, previous: String?, idle: Boolean, onDns: (String) -> Unit) {
    // Changing away from a resolver the user set up themselves (e.g. a family filter) needs confirmation.
    val isUserOwn = dns.providerId == null && dns.mode != "auto" && dns.mode != "off"
    var pending by remember { mutableStateOf<String?>(null) }
    val choose = { mode: String -> if (isUserOwn) pending = mode else onDns(mode) }

    SectionCard("🛡️ " + stringResource(R.string.dns_title), description = stringResource(R.string.dns_desc)) {
        Text(stringResource(R.string.dns_current, dns.description), style = MaterialTheme.typography.labelLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            DnsProvider.entries.forEach { p ->
                FilterChip(
                    selected = dns.providerId == p.id,
                    onClick = { choose(p.hostname) },
                    enabled = idle,
                    label = { Text(stringResource(p.label)) },
                )
            }
            FilterChip(
                selected = dns.mode == "auto",
                onClick = { choose("auto") },
                enabled = idle,
                label = { Text(stringResource(R.string.dns_auto)) },
            )
        }
        Text(
            stringResource(R.string.dns_help),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (previous != null) {
            OutlinedButton(onClick = { onDns(previous) }, enabled = idle) { Text(stringResource(R.string.dns_previous)) }
        }
    }

    pending?.let { mode ->
        AlertDialog(
            onDismissRequest = { pending = null },
            title = { Text(stringResource(R.string.dns_replace_title)) },
            text = { Text(stringResource(R.string.dns_replace_text, dns.description)) },
            confirmButton = {
                TextButton(onClick = {
                    pending = null
                    onDns(mode)
                }) { Text(stringResource(R.string.dns_replace_confirm)) }
            },
            dismissButton = { TextButton(onClick = { pending = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}
