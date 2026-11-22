---
name: jni-jvm-debugging
description: Diagnose Java/native interoperation, JVM crashes, class-loader mismatches and JNI thread/reference errors in a selected project.
---
# JNI and JVM debugging

Use when a selected Java/native project or game client actually involves JNI, a native library or a JVM crash. Record JVM version/vendor, architecture, library build, OS and a minimal failing call. Read the actual Java declarations, native signatures and loading code before changing them.

Separate linkage/ABI problems, class-loader lookup failures, JNI contract violations and native memory errors. Verify the library path, symbol or registration signature and the class loader used by the call. Obfuscated or remapped game symbols must match the selected build; a Java reference is not a stable raw native pointer to game data.

JNIEnv is thread-specific; acquire the correct environment for each participating native thread through the documented JVM mechanism. Manage attachment/detachment, pending Java exceptions and local/global reference lifetimes deliberately. Release strings, arrays and other acquired resources according to the API contract. Avoid holding invalid references across callbacks or world/client reloads.

Prefer a minimal Java/native test harness before involving a complex game client. Use available JVM diagnostics, native debugging and JNI checking appropriate to the chosen version. Capture the error or crash log and verify the suspected cause with a controlled reproducer. Do not silently suppress exceptions or treat a JVM crash as proof the problem is in Java code.

For Minecraft projects, use minecraft-client-modding for loader/version context; for a binary artifact use reverse-engineer-anything. JNI is an interoperability API, not proof that an arbitrary process can be attached to or modified. State actual tool access and test coverage.

Primary specification: https://docs.oracle.com/en/java/javase/25/docs/specs/jni/design.html . Consult the specification matching the project's JVM and its Invocation API when embedding or attaching application threads.
