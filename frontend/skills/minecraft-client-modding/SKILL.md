---
name: minecraft-client-modding
description: Develop Minecraft client mods, debug commands, HUDs and game features against the selected edition, loader and version.
---
# Minecraft client and mod development

Identify Java versus Bedrock edition, the exact game version, loader/runtime, mappings, Java version and selected project. Fabric, NeoForge, server plugins and Bedrock add-ons are different targets; do not combine their APIs or assume every client is a native JNI project.

Inspect the project's build files, entry points and dependency versions before writing code. Use the target loader's documented extension points for client initialization, key bindings, screens, HUD rendering, commands and game events. Verify symbol names against the selected mappings rather than copying an identifier from a different release. Consult the chosen version of https://docs.fabricmc.net/develop/ or https://docs.neoforged.net/docs/gettingstarted/ .

Keep client-only rendering and input code separate from server logic. Determine where the requested value is authoritative. Local rendering, a local-world game rule and a server-validated gameplay change have different effects; test the actual requested behavior in a local development world or selected test server.

For a configurable client feature, use a clear toggle, bounded event handlers, a persisted setting only when needed and cleanup on disable/disconnect. Build with the existing Gradle wrapper and loader configuration. Verify startup, enable/disable, world changes and resource cleanup. Preserve existing saves before tests that change world state.

Use jni-jvm-debugging when the actual project includes native Java integration; JNI does not replace the loader lifecycle or remove the need for correct Java objects and mappings. A build result is not a launch test, and a working feature on one version is not universal compatibility. Record the exact tested combination and any unknowns.
