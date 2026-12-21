package io.github.andresfelipe077.droidsweep.ui.screens

import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.andresfelipe077.droidsweep.R
import io.github.andresfelipe077.droidsweep.shizuku.ShizukuConnection
import io.github.andresfelipe077.droidsweep.shizuku.ShizukuState

/** Guides the user until Shizuku is running and droidsweep has permission. */
@Composable
fun SetupScreen(
    state: ShizukuState,
    onRequestPermission: () -> Unit,
    onRetry: () -> Unit,
    shizukuIntent: () -> Intent?,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("🧹 " + stringResource(R.string.setup_title), style = MaterialTheme.typography.headlineMedium)
        Text(stringResource(R.string.setup_intro), style = MaterialTheme.typography.bodyLarge)

        when (state) {
            ShizukuState.NotInstalled -> {
                Text(stringResource(R.string.setup_not_installed), style = MaterialTheme.typography.titleMedium)
                Button(onClick = { uriHandler.openUri(ShizukuConnection.SHIZUKU_DOWNLOAD_URL) }) {
                    Text(stringResource(R.string.setup_install))
                }
            }
            ShizukuState.NotRunning -> {
                Text("⏸️ " + stringResource(R.string.setup_not_running), style = MaterialTheme.typography.titleLarge)
                Text(stringResource(R.string.setup_why_stopped), style = MaterialTheme.typography.bodyMedium)
                SectionCard(stringResource(R.string.setup_wireless_title)) {
                    Text(stringResource(R.string.setup_wireless_steps), style = MaterialTheme.typography.bodyMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { openDeveloperOptions(context) }) {
                            Text(stringResource(R.string.setup_open_dev_options))
                        }
                        Button(onClick = { shizukuIntent()?.let(context::startActivity) }) {
                            Text(stringResource(R.string.setup_open_shizuku))
                        }
                    }
                }
                SectionCard(stringResource(R.string.setup_pc_title)) {
                    Text(stringResource(R.string.setup_pc_steps), style = MaterialTheme.typography.bodyMedium)
                }
                Text(
                    stringResource(R.string.setup_xiaomi_note),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            ShizukuState.Unsupported -> {
                Text(stringResource(R.string.setup_unsupported), style = MaterialTheme.typography.titleMedium)
                Button(onClick = { uriHandler.openUri(ShizukuConnection.SHIZUKU_DOWNLOAD_URL) }) {
                    Text(stringResource(R.string.setup_install))
                }
            }
            is ShizukuState.PermissionRequired -> {
                val text = if (state.denied) R.string.setup_permission_denied else R.string.setup_permission
                Text(stringResource(text), style = MaterialTheme.typography.titleMedium)
                Button(onClick = onRequestPermission) { Text(stringResource(R.string.setup_grant)) }
            }
            ShizukuState.Checking, ShizukuState.Ready -> {
                CircularProgressIndicator()
                Text(stringResource(R.string.setup_connecting))
            }
        }
        OutlinedButton(onClick = onRetry) { Text(stringResource(R.string.retry)) }
    }
}

private fun openDeveloperOptions(context: Context) {
    val intent = Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { context.startActivity(intent) }
        .onFailure { context.startActivity(Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}
