package io.github.andresfelipe077.droidsweep.ui.screens

import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import io.github.andresfelipe077.droidsweep.core.SensorAccess
import io.github.andresfelipe077.droidsweep.core.Sensor
import io.github.andresfelipe077.droidsweep.core.AppLabels
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.BloatApp
import io.github.andresfelipe077.droidsweep.core.BloatCategory
import io.github.andresfelipe077.droidsweep.ui.UiState

private fun BloatCategory.label() = when (this) {
    BloatCategory.XIAOMI -> R.string.cat_xiaomi
    BloatCategory.THIRD_PARTY -> R.string.cat_third_party
    BloatCategory.OTHER_VENDOR -> R.string.cat_other_vendor
    BloatCategory.GOOGLE -> R.string.cat_google
}

@Composable
fun AppsScreen(
    state: UiState,
    onScan: () -> Unit,
    onToggle: (String) -> Unit,
    onSelectAll: (Boolean) -> Unit,
    onRemove: () -> Unit,
    onRestore: (String) -> Unit,
    labels: AppLabels,
    onLoadPrivacy: () -> Unit,
    onRevoke: (SensorAccess) -> Unit,
    modifier: Modifier = Modifier,
) {
    val idle = state.busy == null
    var confirming by remember { mutableStateOf(false) }

    // Scan once on first open; if another task is running, wait until it finishes.
    val idleAndUnscanned = state.bloat == null && idle
    LaunchedEffect(idleAndUnscanned) { if (idleAndUnscanned) onScan() }
    val privacyPending = state.privacy == null && state.bloat != null && idle
    LaunchedEffect(privacyPending) { if (privacyPending) onLoadPrivacy() }
    var confirmRevoke by remember { mutableStateOf<SensorAccess?>(null) }

    LazyColumn(
        modifier,
        contentPadding = androidx.compose.foundation.layout.PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        state.privacy?.let { privacy ->
            item {
                SectionCard("🔒 " + stringResource(R.string.privacy_title), description = stringResource(R.string.privacy_desc)) {
                    if (privacy.isEmpty()) Text(stringResource(R.string.privacy_none))
                }
            }
            items(privacy, key = { "privacy:${it.packageName}:${it.sensor}" }, contentType = { "privacy" }) { access ->
                PrivacyRow(access, labels, idle) { confirmRevoke = access }
            }
        }
        item {
            SectionCard(stringResource(R.string.bloat_title), description = stringResource(R.string.bloat_desc)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = onScan, enabled = idle) { Text(stringResource(R.string.bloat_scan)) }
                    val apps = state.bloat.orEmpty()
                    if (apps.isNotEmpty()) {
                        val all = state.selected.size == apps.size
                        TextButton(onClick = { onSelectAll(!all) }, enabled = idle) {
                            Text(stringResource(if (all) R.string.bloat_select_none else R.string.bloat_select_all))
                        }
                    }
                }
                if (state.selected.isNotEmpty()) {
                    Button(onClick = { confirming = true }, enabled = idle, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.bloat_remove, state.selected.size))
                    }
                }
            }
        }

        val bloat = state.bloat
        if (bloat != null && bloat.isEmpty()) {
            item { Text(stringResource(R.string.bloat_none), Modifier.padding(8.dp)) }
        }
        bloat.orEmpty().groupBy { it.category }.forEach { (category, apps) ->
            item(key = "header-$category") {
                Text(
                    stringResource(category.label()),
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
            items(apps, key = { it.packageName }) { app ->
                BloatRow(app, checked = app.packageName in state.selected, enabled = idle) { onToggle(app.packageName) }
            }
        }

        if (state.removed.isNotEmpty()) {
            item { HorizontalDivider(Modifier.padding(vertical = 8.dp)) }
            item { Text(stringResource(R.string.removed_title), style = MaterialTheme.typography.titleMedium) }
            items(state.removed, key = { "removed-$it" }) { pkg ->
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(pkg, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    TextButton(onClick = { onRestore(pkg) }, enabled = idle) { Text(stringResource(R.string.restore)) }
                }
            }
        }
    }

    confirmRevoke?.let { access ->
        AlertDialog(
            onDismissRequest = { confirmRevoke = null },
            title = { Text(stringResource(R.string.privacy_confirm_title, sensorName(access.sensor), labels.label(access.packageName))) },
            text = { Text(stringResource(R.string.privacy_confirm_text)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmRevoke = null
                    onRevoke(access)
                }) { Text(stringResource(R.string.privacy_revoke)) }
            },
            dismissButton = { TextButton(onClick = { confirmRevoke = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }

    if (confirming) {
        AlertDialog(
            onDismissRequest = { confirming = false },
            title = { Text(stringResource(R.string.bloat_confirm_title, state.selected.size)) },
            text = { Text(stringResource(R.string.bloat_confirm_text)) },
            confirmButton = {
                TextButton(onClick = {
                    confirming = false
                    onRemove()
                }) { Text(stringResource(R.string.confirm)) }
            },
            dismissButton = { TextButton(onClick = { confirming = false }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}

@Composable
private fun BloatRow(app: BloatApp, checked: Boolean, enabled: Boolean, onToggle: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(enabled = enabled, onClick = onToggle).padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = checked, onCheckedChange = { onToggle() }, enabled = enabled)
        Column(Modifier.weight(1f)) {
            Text(app.description, style = MaterialTheme.typography.bodyLarge)
            Text(
                app.packageName,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun sensorName(sensor: Sensor): String = stringResource(
    when (sensor) {
        Sensor.CAMERA -> R.string.privacy_camera
        Sensor.MICROPHONE -> R.string.privacy_microphone
        Sensor.LOCATION -> R.string.privacy_location
    },
)

@Composable
private fun PrivacyRow(access: SensorAccess, labels: AppLabels, enabled: Boolean, onRevoke: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        AppIcon(access.packageName, labels)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(labels.label(access.packageName), maxLines = 1, overflow = TextOverflow.Ellipsis)
            val m = access.minutesAgo.toInt()
            val whenText = when {
                m < 60 -> stringResource(R.string.privacy_minutes, m)
                m < 1440 -> stringResource(R.string.privacy_hours, m / 60)
                else -> stringResource(R.string.privacy_days, m / 1440)
            }
            val parts = listOfNotNull(
                sensorName(access.sensor),
                whenText,
                stringResource(R.string.privacy_background).takeIf { access.background },
                stringResource(R.string.privacy_revoked).takeIf { !access.allowed },
                stringResource(R.string.state_protected).takeIf { access.protected },
            )
            Text(
                parts.joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = if (access.background) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (access.allowed && !access.protected) {
            TextButton(onClick = onRevoke, enabled = enabled) { Text(stringResource(R.string.privacy_revoke)) }
        }
    }
}
