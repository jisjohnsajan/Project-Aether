//
//  Aether-Bridging-Header.h
//  Aether — Project Aether iOS front end
//
//  Sole bridge between the shared Rust core's C ABI and Swift.
//  The contract itself lives in the platform-shared header:
//      ProjectAether/platform/include/aether.h
//  and is found via HEADER_SEARCH_PATHS configured in project.yml
//  ($(SRCROOT)/../../platform/include). Every aether_* symbol referenced
//  by Aether/Core/AetherCore.swift is declared there.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here. See apps/ios/README.md for build instructions on macOS.
//

#ifndef AETHER_IOS_BRIDGING_HEADER_H
#define AETHER_IOS_BRIDGING_HEADER_H

#include "aether.h"

#endif /* AETHER_IOS_BRIDGING_HEADER_H */
