package io.github.andresfelipe077.droidsweep.ui.screens

import androidx.compose.foundation.Image
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.AppLabels
import io.github.andresfelipe077.droidsweep.core.AppUsage
import io.github.andresfelipe077.droidsweep.core.BatteryReport
import io.github.andresfelipe077.droidsweep.core.Wakeups
import io.github.andresfelipe077.droidsweep.ui.UiState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Apps using at least this much in the background are worth a look. */
private const val WASTE_THRESHOLD_MAH = 5.0
private const val UNUSED_DAYS = 30

private enum class AppFilter(val label: Int, val matches: (AppUsage) -> Boolean) {
    WASTE(R.string.filter_waste, { it.backgroundMah >= WASTE_THRESHOLD_MAH }),
    UNUSED(R.string.filter_unused, { (it.daysSinceUse ?: Int.MAX_VALUE) >= UNUSED_DAYS }),
    CHANGED(R.string.filter_changed, { it.restricted || it.frozen }),
    ALL(R.string.filter_all, { true }),
}

@Composable
fun BatteryScreen(
    state: UiState,
    labels: AppLabels,
    onLoad: () -> Unit,
    onRestrict: (String, Boolean) -> Unit,
    onFreeze: (String, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val idle = state.busy == null
    var filter by rememberSaveable { mutableStateOf(AppFilter.WASTE) }
    var confirmFreeze by remember { mutableStateOf<String?>(null) }

    val needsLoad = state.battery == null && idle
    LaunchedEffect(needsLoad) { if (needsLoad) onLoad() }

    val visibleApps = remember(state.apps, filter) { state.apps.orEmpty().filter(filter.matches) }
    val filterCounts = remember(state.apps) { AppFilter.entries.associateWith { f -> state.apps.orEmpty().count(f.matches) } }

    LazyColumn(
        modifier,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        state.battery?.let { report ->
            item { HealthCard(report, idle, onLoad) }
            item { TopConsumersCard(report, labels) }
            state.wakeups?.takeIf { it.isNotEmpty() }?.let { wakeups -> item { WakeupsCard(wakeups, labels) } }
        }

        if (state.apps != null) {
            item {
                SectionCard(stringResource(R.string.your_apps), description = stringResource(R.string.your_apps_desc)) {
                    Row(
                        Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AppFilter.entries.forEach { f ->
                            val count = filterCounts[f] ?: 0
                            FilterChip(
                                selected = filter == f,
                                onClick = { filter = f },
                                label = { Text("${stringResource(f.label)} ($count)") },
                            )
                        }
                    }
                }
            }
            if (visibleApps.isEmpty()) {
                item { Text(stringResource(R.string.filter_empty), Modifier.padding(8.dp)) }
            }
            items(visibleApps, key = { it.packageName }, contentType = { "app" }) { app ->
                AppRow(
                    app = app,
                    labels = labels,
                    enabled = idle,
                    onRestrict = { onRestrict(app.packageName, it) },
                    onFreeze = { freeze -> if (freeze) confirmFreeze = app.packageName else onFreeze(app.packageName, false) },
                )
            }
        }
    }

    confirmFreeze?.let { pkg ->
        AlertDialog(
            onDismissRequest = { confirmFreeze = null },
            title = { Text(stringResource(R.string.freeze_confirm_title, labels.label(pkg))) },
            text = { Text(stringResource(R.string.freeze_confirm_text)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmFreeze = null
                    onFreeze(pkg, true)
                }) { Text(stringResource(R.string.freeze)) }
            },
            dismissButton = { TextButton(onClick = { confirmFreeze = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}

@Composable
private fun HealthCard(report: BatteryReport, idle: Boolean, onRefresh: () -> Unit) {
    val title = buildString {
        append("🔋 ")
        append(stringResource(R.string.battery_title, report.level ?: 0))
        if (report.charging) append(" · ").append(stringResource(R.string.battery_charging))
    }
    SectionCard(title) {
        report.level?.let { LinearProgressIndicator(progress = { it / 100f }, modifier = Modifier.fillMaxWidth()) }
        Text(stringResource(R.string.battery_health, report.health))
        report.temperatureC?.let {
            val color = when {
                it >= 42 -> MaterialTheme.colorScheme.error
                it >= 37 -> MaterialTheme.colorScheme.tertiary
                else -> MaterialTheme.colorScheme.onSurface
            }
            Text(stringResource(R.string.battery_temperature, it), color = color)
        }
        if (report.drainMah != null && report.capacityMah != null) {
            Text(
                stringResource(R.string.battery_since_charge, report.drainMah, report.capacityMah, report.timeOnBattery),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        OutlinedButton(onClick = onRefresh, enabled = idle) { Text(stringResource(R.string.refresh)) }
    }
}

@Composable
private fun TopConsumersCard(report: BatteryReport, labels: AppLabels) {
    SectionCard(stringResource(R.string.battery_top_title), description = stringResource(R.string.battery_top_desc)) {
        val top = report.apps.filter { it.totalMah >= 1.0 }.take(8)
        if (top.isEmpty()) {
            Text(stringResource(R.string.battery_no_data))
            return@SectionCard
        }
        val max = top.maxOf { it.totalMah }
        top.forEach { app ->
            Column(Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    AppIcon(app.packageName, labels)
                    Spacer(Modifier.width(8.dp))
                    Text(
                        labels.label(app.packageName),
                        Modifier.weight(1f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                LinearProgressIndicator(
                    progress = { (app.totalMah / max).toFloat() },
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                )
                Text(
                    stringResource(R.string.mah_total_bg, app.totalMah, app.backgroundMah),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun AppRow(
    app: AppUsage,
    labels: AppLabels,
    enabled: Boolean,
    onRestrict: (Boolean) -> Unit,
    onFreeze: (Boolean) -> Unit,
) {
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        AppIcon(app.packageName, labels)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(labels.label(app.packageName), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                describe(app),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (!app.protected) {
                TextButton(onClick = { onFreeze(!app.frozen) }, enabled = enabled, contentPadding = PaddingValues(0.dp)) {
                    Text(stringResource(if (app.frozen) R.string.unfreeze else R.string.freeze))
                }
            }
        }
        if (!app.protected && !app.frozen) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Switch(checked = !app.restricted, onCheckedChange = { allowed -> onRestrict(!allowed) }, enabled = enabled)
                Text(stringResource(R.string.background_label), style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

@Composable
private fun describe(app: AppUsage): String {
    val parts = mutableListOf(
        when (val d = app.daysSinceUse) {
            null -> stringResource(R.string.used_never)
            0 -> stringResource(R.string.used_today)
            1 -> stringResource(R.string.used_yesterday)
            else -> stringResource(R.string.used_days_ago, d)
        },
    )
    if (app.backgroundMah >= 0.1) parts += "%.1f mAh %s".format(app.backgroundMah, stringResource(R.string.background_label))
    when {
        app.frozen -> parts += stringResource(R.string.state_frozen)
        app.restricted -> parts += stringResource(R.string.state_restricted)
        app.protected -> parts += stringResource(R.string.state_protected)
    }
    return parts.joinToString(" · ")
}

@Composable
internal fun AppIcon(packageName: String, labels: AppLabels) {
    val icon by produceState(initialValue = labels.cachedIcon(packageName), packageName) {
        if (value == null) value = withContext(Dispatchers.IO) { labels.loadIcon(packageName) }
    }
    Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
        val bitmap = icon
        if (bitmap != null) {
            Image(bitmap = bitmap, contentDescription = null, modifier = Modifier.size(40.dp))
        } else {
            Text("📦")
        }
    }
}

@Composable
private fun WakeupsCard(wakeups: List<Wakeups>, labels: AppLabels) {
    SectionCard("⏰ " + stringResource(R.string.wakeups_title), description = stringResource(R.string.wakeups_desc)) {
        wakeups.take(8).forEach { w ->
            Row(Modifier.fillMaxWidth().padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                AppIcon(w.packageName, labels)
                Spacer(Modifier.width(8.dp))
                Text(labels.label(w.packageName), Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    stringResource(R.string.wakeups_row, w.wakeups.toInt()),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
