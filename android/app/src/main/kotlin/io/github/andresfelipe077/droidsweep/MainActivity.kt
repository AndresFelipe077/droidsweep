package io.github.andresfelipe077.droidsweep

import android.Manifest
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.andresfelipe077.droidsweep.shizuku.ShizukuState
import io.github.andresfelipe077.droidsweep.ui.MainViewModel
import io.github.andresfelipe077.droidsweep.ui.screens.AppsScreen
import io.github.andresfelipe077.droidsweep.ui.screens.BatteryScreen
import io.github.andresfelipe077.droidsweep.ui.screens.DataScreen
import io.github.andresfelipe077.droidsweep.ui.screens.FilesScreen
import io.github.andresfelipe077.droidsweep.ui.screens.HomeScreen
import io.github.andresfelipe077.droidsweep.ui.screens.NetActions
import io.github.andresfelipe077.droidsweep.ui.screens.SetupScreen
import io.github.andresfelipe077.droidsweep.ui.screens.StorageActions
import io.github.andresfelipe077.droidsweep.ui.theme.DroidsweepTheme

class MainActivity : ComponentActivity() {

    private val viewModel: MainViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            DroidsweepTheme { DroidsweepApp(viewModel) }
        }
    }

    override fun onResume() {
        super.onResume()
        // The user may come back from the Shizuku app after starting it.
        viewModel.connection.refresh()
    }
}

private enum class Tab(val label: Int, val emoji: String) {
    HOME(R.string.tab_home, "🏠"),
    BATTERY(R.string.tab_battery, "🔋"),
    DATA(R.string.tab_data, "📶"),
    APPS(R.string.tab_apps, "📦"),
    FILES(R.string.tab_files, "📂"),
}

@Composable
private fun DroidsweepApp(viewModel: MainViewModel) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val snackbar = remember { SnackbarHostState() }
    var tab by rememberSaveable { mutableIntStateOf(Tab.HOME.ordinal) }
    val ready = state.shizuku is ShizukuState.Ready

    // Ask once for notifications, used to remind the user to start Shizuku after a reboot.
    val notificationPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    LaunchedEffect(ready) {
        if (ready && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    LaunchedEffect(state.message) {
        state.message?.let {
            snackbar.showSnackbar(it)
            viewModel.consumeMessage()
        }
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            if (ready) {
                NavigationBar {
                    Tab.entries.forEach { t ->
                        NavigationBarItem(
                            selected = tab == t.ordinal,
                            onClick = { tab = t.ordinal },
                            icon = { Text(t.emoji) },
                            label = { Text(stringResource(t.label)) },
                        )
                    }
                }
            }
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            state.busy?.let { busy ->
                LinearProgressIndicator(Modifier.fillMaxWidth())
                Text(
                    busy,
                    style = MaterialTheme.typography.labelLarge,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                )
            }
            if (!ready) {
                SetupScreen(
                    state = state.shizuku,
                    onRequestPermission = viewModel.connection::requestPermission,
                    onRetry = viewModel.connection::refresh,
                    shizukuIntent = viewModel.connection::shizukuLaunchIntent,
                )
            } else {
                when (Tab.entries[tab]) {
                    Tab.HOME -> HomeScreen(
                        state = state,
                        onQuickClean = viewModel::quickClean,
                        onOptimize = viewModel::optimize,
                        onAnimationScale = viewModel::setAnimationScale,
                        onReapply = viewModel::reapplyLostChanges,
                        onForget = viewModel::forgetLostChanges,
                        onDns = viewModel::setDns,
                        onRefreshRate = viewModel::setRefreshRate,
                        onMaintenance = viewModel::setMaintenance,
                    )
                    Tab.BATTERY -> BatteryScreen(
                        state = state,
                        labels = viewModel.labels,
                        onLoad = viewModel::loadEnergy,
                        onRestrict = viewModel::setBackgroundRestricted,
                        onFreeze = viewModel::setFrozen,
                    )
                    Tab.DATA -> DataScreen(
                        state = state,
                        labels = viewModel.labels,
                        onLoad = viewModel::loadData,
                        onBlock = viewModel::setBackgroundDataBlocked,
                        net = remember(viewModel) {
                            NetActions(
                                onRefresh = viewModel::refreshConnectivity,
                                onResetRadio = viewModel::resetRadio,
                                onLteOnly = viewModel::setLteOnly,
                                onMobileData = viewModel::setMobileData,
                                onTest = viewModel::testMobileInternet,
                            )
                        },
                    )
                    Tab.APPS -> AppsScreen(
                        state = state,
                        onScan = viewModel::scanBloat,
                        onToggle = viewModel::toggle,
                        onSelectAll = viewModel::selectAll,
                        onRemove = viewModel::removeSelected,
                        onRestore = viewModel::restore,
                        labels = viewModel.labels,
                        onLoadPrivacy = viewModel::loadPrivacy,
                        onRevoke = viewModel::revoke,
                    )
                    Tab.FILES -> FilesScreen(
                        state = state,
                        labels = viewModel.labels,
                        actions = remember(viewModel) {
                            StorageActions(
                                onAnalyze = viewModel::analyzeStorage,
                                onCleanMedia = viewModel::cleanMedia,
                                onDeleteApk = viewModel::deleteApk,
                                onScanDuplicates = viewModel::scanDuplicates,
                                onDeleteCopies = viewModel::deleteDuplicateCopies,
                                onScanLarge = viewModel::scanLargeFiles,
                                onDeleteLarge = viewModel::deleteLargeFile,
                            )
                        },
                    )
                }
            }
        }
    }
}
