package dev.aether.android.navigation

import android.net.Uri
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import dev.aether.android.AetherPreferences
import dev.aether.android.R
import dev.aether.android.bridge.AetherBridge
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.screens.AboutScreen
import dev.aether.android.screens.AccountsScreen
import dev.aether.android.screens.ControlsEditorScreen
import dev.aether.android.screens.CreateWorldScreen
import dev.aether.android.screens.GameSettingsScreen
import dev.aether.android.screens.GraphicsSettingsScreen
import dev.aether.android.screens.HomeScreen
import dev.aether.android.screens.InstallScreen
import dev.aether.android.screens.PerformanceScreen
import dev.aether.android.screens.WelcomeScreen
import dev.aether.android.screens.WorldsScreen
import dev.aether.android.session.GameSessionScreen

/**
 * All navigation routes (single-activity Compose app).
 */
object Routes {
    const val WELCOME = "welcome"
    const val HOME = "home"
    const val INSTALL = "install"
    const val ACCOUNTS = "accounts"
    const val WORLDS = "worlds"
    const val CREATE_WORLD = "create_world"
    const val GAME_SETTINGS = "settings"
    const val GRAPHICS_SETTINGS = "settings/graphics"
    const val CONTROLS = "controls"
    const val PERFORMANCE = "performance"
    const val ABOUT = "about"
    const val SESSION = "session/{worldId}/{engineId}"

    /** worldId is Uri-encoded because core ids are free-form slugs. */
    fun session(worldId: String, engineId: Int): String =
        "session/${Uri.encode(worldId)}/$engineId"
}

private data class TopDestination(
    val route: String,
    @StringRes val labelRes: Int,
    val icon: androidx.compose.ui.graphics.vector.ImageVector,
)

/**
 * Root composable: adaptive navigation chrome (bottom NavigationBar on
 * compact widths, NavigationRail on expanded widths such as foldables and
 * tablets) + the NavHost with every screen.
 *
 * The session screen renders full-screen without nav chrome, as a game shell
 * should.
 */
@Composable
fun AetherApp() {
    val navController = rememberNavController()
    val context = LocalContext.current

    val backStackEntry by navController.currentBackStackEntryAsState()
    val currentRoute = backStackEntry?.destination?.route
    val inSession = currentRoute?.startsWith("session/") == true

    val onboarded = remember { AetherPreferences.isOnboarded(context) }
    val startDestination = if (onboarded) Routes.HOME else Routes.WELCOME

    val destinations = remember {
        listOf(
            TopDestination(Routes.HOME, R.string.nav_home, Icons.Outlined.Home),
            TopDestination(Routes.INSTALL, R.string.nav_install, Icons.Outlined.Build),
            TopDestination(Routes.WORLDS, R.string.nav_worlds, Icons.AutoMirrored.Outlined.List),
            TopDestination(Routes.GAME_SETTINGS, R.string.nav_settings, Icons.Outlined.Settings),
            TopDestination(Routes.ABOUT, R.string.nav_about, Icons.Outlined.Info),
        )
    }

    // Picks the engine id for "Play" taps. v0.1.1 fix (v0.1.0 root cause):
    // firstOrNull() picked the FIRST REGISTERED engine — Horizon (native,
    // id 0) — which honestly answers Unavailable (upstream not vendored),
    // and the session screen then wrongly rendered "APK does not include
    // libaether_ffi.so". Prefer the engine this build can actually run:
    // ENGINE_JAVA (id 1, the in-process JVM chain) when registered, else
    // the first listed engine, else the native id.
    fun playWorld(worldId: String) {
        val engines = AetherRepository.state.value.engines
        val engineId = engines.firstOrNull { it.id == AetherBridge.AETHER_ENGINE_JAVA }?.id
            ?: engines.firstOrNull()?.id
            ?: AetherBridge.AETHER_ENGINE_NATIVE
        navController.navigate(Routes.session(worldId, engineId)) { launchSingleTop = true }
    }

    BoxWithConstraints {
        // Compact breakpoint (600dp) mirrors Material3 window-size guidance
        // without the experimental window-size-class API.
        val compact = maxWidth < 600.dp

        Scaffold(
            bottomBar = {
                if (compact && !inSession) {
                    NavigationBar {
                        destinations.forEach { dest ->
                            NavigationBarItem(
                                icon = {
                                    Icon(dest.icon, contentDescription = stringResource(dest.labelRes))
                                },
                                label = { Text(stringResource(dest.labelRes)) },
                                selected = currentRoute == dest.route,
                                onClick = { navController.navigateToTop(dest.route) },
                            )
                        }
                    }
                }
            },
        ) { padding ->
            Row(
                Modifier
                    .fillMaxSize()
                    .padding(padding),
            ) {
                if (!compact && !inSession) {
                    NavigationRail {
                        destinations.forEach { dest ->
                            NavigationRailItem(
                                icon = {
                                    Icon(dest.icon, contentDescription = stringResource(dest.labelRes))
                                },
                                label = { Text(stringResource(dest.labelRes)) },
                                selected = currentRoute == dest.route,
                                onClick = { navController.navigateToTop(dest.route) },
                            )
                        }
                    }
                }

                NavHost(
                    navController = navController,
                    startDestination = startDestination,
                    modifier = Modifier.weight(1f),
                ) {
                    composable(Routes.WELCOME) {
                        WelcomeScreen(
                            onFinished = {
                                AetherPreferences.setOnboarded(context)
                                navController.navigate(Routes.HOME) {
                                    popUpTo(Routes.WELCOME) { inclusive = true }
                                }
                            },
                        )
                    }

                    composable(Routes.HOME) {
                        HomeScreen(
                            onChooseWorld = { navController.navigate(Routes.WORLDS) { launchSingleTop = true } },
                            onOpenAccounts = { navController.navigate(Routes.ACCOUNTS) { launchSingleTop = true } },
                            onOpenControls = { navController.navigate(Routes.CONTROLS) { launchSingleTop = true } },
                            onOpenPerformance = { navController.navigate(Routes.PERFORMANCE) { launchSingleTop = true } },
                            onPlayWorld = ::playWorld,
                        )
                    }

                    composable(Routes.INSTALL) {
                        InstallScreen()
                    }

                    composable(Routes.ACCOUNTS) {
                        AccountsScreen(
                            onBack = { navController.popBackStack() },
                        )
                    }

                    composable(Routes.WORLDS) {
                        WorldsScreen(
                            onCreateWorld = { navController.navigate(Routes.CREATE_WORLD) { launchSingleTop = true } },
                            onPlayWorld = ::playWorld,
                        )
                    }

                    composable(Routes.CREATE_WORLD) {
                        CreateWorldScreen(
                            onBack = { navController.popBackStack() },
                            onCreated = { navController.popBackStack() },
                        )
                    }

                    composable(Routes.GAME_SETTINGS) {
                        GameSettingsScreen(
                            onBack = { navController.popBackStack() },
                            onOpenGraphics = { navController.navigate(Routes.GRAPHICS_SETTINGS) { launchSingleTop = true } },
                            onOpenControls = { navController.navigate(Routes.CONTROLS) { launchSingleTop = true } },
                            onOpenPerformance = { navController.navigate(Routes.PERFORMANCE) { launchSingleTop = true } },
                        )
                    }

                    composable(Routes.GRAPHICS_SETTINGS) {
                        GraphicsSettingsScreen(
                            onBack = { navController.popBackStack() },
                        )
                    }

                    composable(Routes.CONTROLS) {
                        ControlsEditorScreen(
                            onBack = { navController.popBackStack() },
                        )
                    }

                    composable(Routes.PERFORMANCE) {
                        PerformanceScreen(
                            onBack = { navController.popBackStack() },
                        )
                    }

                    composable(Routes.ABOUT) {
                        AboutScreen()
                    }

                    composable(
                        route = Routes.SESSION,
                        arguments = listOf(
                            navArgument("worldId") { type = NavType.StringType },
                            navArgument("engineId") { type = NavType.IntType },
                        ),
                    ) { entry ->
                        val worldId = entry.arguments?.getString("worldId").orEmpty()
                        val engineId = entry.arguments?.getInt("engineId")
                            ?: AetherBridge.AETHER_ENGINE_NATIVE
                        GameSessionScreen(
                            worldId = worldId,
                            engineId = engineId,
                            onExitSession = {
                                navController.navigate(Routes.HOME) {
                                    popUpTo(Routes.HOME) { inclusive = true }
                                    launchSingleTop = true
                                }
                            },
                        )
                    }
                }
            }
        }
    }
}

/** Standard top-level navigation: single instance, state saved/restored. */
private fun NavHostController.navigateToTop(route: String) {
    navigate(route) {
        popUpTo(graph.findStartDestination().id) { saveState = true }
        launchSingleTop = true
        restoreState = true
    }
}
