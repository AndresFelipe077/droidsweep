package io.github.andresfelipe077.droidsweep.ui.screens

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.text.format.Formatter
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.AppLabels
import io.github.andresfelipe077.droidsweep.core.DuplicateGroup
import io.github.andresfelipe077.droidsweep.core.LargeFile
import io.github.andresfelipe077.droidsweep.core.MediaFolder
import io.github.andresfelipe077.droidsweep.core.StoredFile
import io.github.andresfelipe077.droidsweep.core.humanKb
import io.github.andresfelipe077.droidsweep.ui.UiState

/** Callbacks of the storage screen. */
class StorageActions(
    val onAnalyze: (days: Int) -> Unit,
    val onCleanMedia: (MediaFolder) -> Unit,
    val onDeleteApk: (StoredFile) -> Unit,
    val onScanDuplicates: () -> Unit,
    val onDeleteCopies: (DuplicateGroup) -> Unit,
    val onScanLarge: () -> Unit,
    val onDeleteLarge: (LargeFile) -> Unit,
)

private val AGES = listOf(30 to R.string.storage_age_30, 90 to R.string.storage_age_90, 365 to R.string.storage_age_365, 0 to R.string.storage_age_all)

/** A destructive action waiting for confirmation. */
private class PendingDelete(val message: String, val action: () -> Unit)

@Composable
fun FilesScreen(state: UiState, labels: AppLabels, actions: StorageActions, modifier: Modifier = Modifier) {
    val idle = state.busy == null
    val context = LocalContext.current
    val size = { bytes: Long -> Formatter.formatShortFileSize(context, bytes) }
    var pending by remember { mutableStateOf<PendingDelete?>(null) }

    val needsLoad = state.media == null && idle
    LaunchedEffect(needsLoad) { if (needsLoad) actions.onAnalyze(state.mediaDays) }

    LazyColumn(
        modifier,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // ── WhatsApp / Telegram ──
        state.media?.let { media ->
            item {
                SectionCard("💬 " + stringResource(R.string.storage_media_title), description = stringResource(R.string.storage_media_desc)) {
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        AGES.forEach { (days, label) ->
                            FilterChip(
                                selected = state.mediaDays == days,
                                onClick = { actions.onAnalyze(days) },
                                enabled = idle,
                                label = { Text(stringResource(label)) },
                            )
                        }
                    }
                    if (media.isEmpty()) Text(stringResource(R.string.storage_media_none))
                }
            }
            items(media, key = { "media:" + it.path }) { folder ->
                val confirmText = stringResource(
                    R.string.storage_media_confirm,
                    folder.oldFiles,
                    size(folder.oldBytes),
                    "${folder.app} · ${folder.kind}",
                )
                Row(Modifier.fillMaxWidth().padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("${folder.app} · ${folder.kind}", fontWeight = FontWeight.Medium)
                        Text(
                            stringResource(R.string.storage_media_row, size(folder.sizeBytes), folder.files, size(folder.oldBytes)),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    if (folder.oldFiles > 0) {
                        TextButton(
                            onClick = { pending = PendingDelete(confirmText) { actions.onCleanMedia(folder) } },
                            enabled = idle,
                        ) {
                            Text(stringResource(if (state.mediaDays == 0) R.string.storage_delete_all else R.string.storage_delete_old))
                        }
                    }
                }
            }
        }

        // ── APKs ──
        state.apks?.let { apks ->
            item {
                SectionCard("📦 " + stringResource(R.string.storage_apks_title), description = stringResource(R.string.storage_apks_desc)) {
                    if (apks.isEmpty()) Text(stringResource(R.string.storage_apks_none))
                }
            }
            items(apks, key = { "apk:" + it.path }) { file ->
                val confirmText = stringResource(R.string.storage_files_confirm, 1, size(file.sizeBytes))
                FileRow(size(file.sizeBytes), file.displayPath) {
                    TextButton(onClick = { pending = PendingDelete(confirmText) { actions.onDeleteApk(file) } }, enabled = idle) {
                        Text(stringResource(R.string.storage_delete))
                    }
                }
            }
        }

        // ── Duplicates ──
        item {
            SectionCard("👯 " + stringResource(R.string.storage_dups_title), description = stringResource(R.string.storage_dups_desc)) {
                val dups = state.duplicates
                if (dups == null) {
                    OutlinedButton(onClick = actions.onScanDuplicates, enabled = idle) { Text(stringResource(R.string.storage_dups_scan)) }
                } else if (dups.isEmpty()) {
                    Text(stringResource(R.string.storage_dups_none))
                } else {
                    Text(
                        stringResource(R.string.storage_dups_total, dups.size, size(dups.sumOf { it.wastedBytes })),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        }
        items(state.duplicates.orEmpty(), key = { "dup:" + it.files.first().path }) { group ->
            val confirmText = stringResource(R.string.storage_files_confirm, group.files.size - 1, size(group.wastedBytes))
            Column(Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
                Text(stringResource(R.string.storage_dups_group, size(group.sizeBytes), group.files.size), fontWeight = FontWeight.Medium)
                Text(
                    stringResource(R.string.storage_keep, group.files.first().displayPath),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.primary,
                    maxLines = 2,
                    overflow = TextOverflow.MiddleEllipsis,
                )
                group.files.drop(1).forEach {
                    Text(
                        "✕ " + it.displayPath,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.MiddleEllipsis,
                    )
                }
                TextButton(onClick = { pending = PendingDelete(confirmText) { actions.onDeleteCopies(group) } }, enabled = idle) {
                    Text(stringResource(R.string.storage_delete_copies))
                }
            }
        }

        // ── App sizes ──
        state.appSizes?.let { sizes ->
            item {
                SectionCard("📊 " + stringResource(R.string.storage_apps_title), description = stringResource(R.string.storage_apps_desc)) {}
            }
            items(sizes.take(15), key = { "size:" + it.packageName }, contentType = { "app" }) { app ->
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable {
                            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", app.packageName, null))
                            runCatching { context.startActivity(intent) }.onFailure { /* no settings screen */ }
                        }
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    AppIcon(app.packageName, labels)
                    Spacer(Modifier.width(12.dp))
                    Column(Modifier.weight(1f)) {
                        Text(labels.label(app.packageName), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            stringResource(R.string.storage_app_row, size(app.totalBytes), size(app.cacheBytes)),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        // ── Large files ──
        item {
            SectionCard("📂 " + stringResource(R.string.files_title), description = stringResource(R.string.files_desc)) {
                OutlinedButton(onClick = actions.onScanLarge, enabled = idle) { Text(stringResource(R.string.files_scan)) }
                state.largeFiles?.let { files ->
                    val text = if (files.isEmpty()) {
                        stringResource(R.string.files_none)
                    } else {
                        stringResource(R.string.files_total, files.size, humanKb(files.sumOf { it.sizeKb }))
                    }
                    Text(text, style = MaterialTheme.typography.labelLarge)
                }
            }
        }
        items(state.largeFiles.orEmpty(), key = { "large:" + it.path }) { file ->
            val confirmText = stringResource(R.string.storage_files_confirm, 1, humanKb(file.sizeKb)) +
                "\n\n" + file.displayPath
            FileRow(humanKb(file.sizeKb), file.displayPath) {
                TextButton(onClick = { pending = PendingDelete(confirmText) { actions.onDeleteLarge(file) } }, enabled = idle) {
                    Text(stringResource(R.string.storage_delete))
                }
            }
        }
    }

    pending?.let { p ->
        AlertDialog(
            onDismissRequest = { pending = null },
            title = { Text(stringResource(R.string.storage_confirm_title)) },
            text = { Text(p.message) },
            confirmButton = {
                TextButton(onClick = {
                    pending = null
                    p.action()
                }) { Text(stringResource(R.string.storage_delete)) }
            },
            dismissButton = { TextButton(onClick = { pending = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}

@Composable
private fun FileRow(size: String, path: String, trailing: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(size, Modifier.width(80.dp), fontWeight = FontWeight.Bold)
        Text(path, Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.MiddleEllipsis, style = MaterialTheme.typography.bodySmall)
        trailing()
    }
}
