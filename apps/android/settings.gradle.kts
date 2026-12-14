/*
 * Project Aether — Android app (source-only deliverable).
 *
 * NOTE: this repository ships Gradle build scripts but NOT the gradle wrapper
 * binary (gradle-wrapper.jar). Run `gradle wrapper --gradle-version 8.14`
 * once locally (see README.md) to materialize the wrapper before building.
 */
pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "aether-android"
include(":app")
