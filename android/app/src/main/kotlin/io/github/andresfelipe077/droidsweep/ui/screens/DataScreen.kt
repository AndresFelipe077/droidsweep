package io.github.andresfelipe077.droidsweep.ui.screens

import android.text.format.Formatter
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
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.AppData
import io.github.andresfelipe077.droidsweep.core.AppLabels
import io.github.andresfelipe077.droidsweep.ui.DATA_DAYS
import io.github.andresfelipe077.droidsweep.ui.UiState

/** Apps with at least this much background mobile data are worth a look (1 MB). */
private const val BACKGROUND_THRESHOLD = 1L shl 20

private enum class DataFilter(val label: Int, val matches: (AppData) -> Boolean) {
    MOBILE(R.string.data_filter_mobile, { it.mobileBytes > 0 }),
    BACKGROUND(R.string.data_filter_background, { it.mobileBackgroundBytes >= BACKGROUND_THRESHOLD }),
    BLOCKED(R.string.data_filter_blocked, { it.blocked }),
    ALL(R.string.filter_all, { true }),
}

@Composable
fun DataScreen(
    state: UiState,
    labels: AppLabels,
    onLoad: () -> Unit,
    onBlock: (String, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val idle = state.busy == null
    var filter by rememberSaveable { mutableStateOf(DataFilter.MOBILE) }
    val needsLoad = state.data == null && idle
    LaunchedEffect(needsLoad) { if (needsLoad) onLoad() }

    val data = state.data.orEmpty()
    val visible = data.filter(filter.matches)
    val context = LocalContext.current
    val size = { bytes: Long -> Formatter.formatShortFileSize(context, bytes) }

    LazyColumn(
        modifier,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (state.data != null) {
            item {
                SectionCard(
                    "📶 " + stringResource(R.string.data_title, DATA_DAYS),
                    description = stringResource(R.string.data_desc),
                ) {
                    Text(
                        stringResource(
                            R.string.data_totals,
                            size(data.sumOf { it.mobileBytes }),
                            size(data.sumOf { it.mobileBackgroundBytes }),
                            size(data.sumOf { it.wifiBytes }),
                        ),
                        style = MaterialTheme.typography.labelLarge,
                    )
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        DataFilter.entries.forEach { f ->
                            FilterChip(
                                selected = filter == f,
                                onClick = { filter = f },
                                label = { Text("${stringResource(f.label)} (${data.count(f.matches)})") },
                            )
                        }
                    }
                    OutlinedButton(onClick = onLoad, enabled = idle) { Text(stringResource(R.string.refresh)) }
                }
            }
            if (visible.isEmpty()) {
                item { Text(stringResource(R.string.filter_empty), Modifier.padding(8.dp)) }
            }
            items(visible, key = { it.packageName }) { app ->
                Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    AppIcon(app.packageName, labels)
                    Spacer(Modifier.width(12.dp))
                    Column(Modifier.weight(1f)) {
                        Text(labels.label(app.packageName), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            stringResource(
                                R.string.data_row,
                                size(app.mobileBytes),
                                size(app.mobileBackgroundBytes),
                                size(app.wifiBytes),
                            ) + when {
                                app.blocked -> " · " + stringResource(R.string.data_state_blocked)
                                app.protected -> " · " + stringResource(R.string.state_protected)
                                else -> ""
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    if (!app.protected) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Switch(
                                checked = !app.blocked,
                                onCheckedChange = { allowed -> onBlock(app.packageName, !allowed) },
                                enabled = idle,
                            )
                            Text(stringResource(R.string.data_switch_label), style = MaterialTheme.typography.labelSmall)
                        }
                    }
                }
            }
        }
    }
}
