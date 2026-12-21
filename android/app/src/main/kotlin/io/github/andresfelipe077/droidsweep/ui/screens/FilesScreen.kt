package io.github.andresfelipe077.droidsweep.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.core.humanKb
import io.github.andresfelipe077.droidsweep.ui.UiState

@Composable
fun FilesScreen(state: UiState, onScan: () -> Unit, modifier: Modifier = Modifier) {
    LazyColumn(
        modifier,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item {
            SectionCard(stringResource(R.string.files_title), description = stringResource(R.string.files_desc)) {
                OutlinedButton(onClick = onScan, enabled = state.busy == null) {
                    Text(stringResource(R.string.files_scan))
                }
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
        items(state.largeFiles.orEmpty(), key = { it.path }) { file ->
            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                Text(humanKb(file.sizeKb), Modifier.width(88.dp), fontWeight = FontWeight.Bold)
                Text(file.displayPath, maxLines = 2, overflow = TextOverflow.MiddleEllipsis)
            }
        }
    }
}
