# AppEmulon for Android

Runs the emulator as a NativeActivity app. The guest IPA is bundled in the APK
assets and unpacked into the app's private directory on first launch.

## Layout

- \`crates/appemulon-android\` - the \`android_main\` entry point; sets up the
  activity handle, the data directories and boots the bundled game.
- \`android/\` - the Gradle project (no Java code, \`android.app.NativeActivity\`).

## Building the library

The NDK is located at build time from \`ANDROID_NDK_HOME\`, or from the newest
entry under \`$ANDROID_HOME/ndk\` (or \`ANDROID_SDK_ROOT\`). Nothing about the
toolchain is committed.

\`\`\`powershell
./android/build-rust.ps1                 # both ABIs
./android/build-rust.ps1 aarch64-linux-android
\`\`\`

The script builds \`appemulon-android\` and copies \`libappemulon.so\` plus the NDK's
\`libc++_shared.so\` into \`app/src/main/jniLibs/<abi>/\`.

Drop the game at \`android/app/src/main/assets/fish-patched.ipa\`, then:

\`\`\`powershell
gradle assembleRelease
\`\`\`

\`\`\`

## Android-specific behaviour

- \`WindowEvent::Touch\` drives the guest; mouse events are a desktop-only path.
- GLES has no client-side vertex arrays, so the emulator streams guest arrays
  into a VBO on GLES hosts.
- Shader sources are normalised before compilation: \`#extension\` directives move
  to the top and every stage gets the same default float precision. iOS tolerates
  both, the Android GLSL linker does not.
- The game is letterboxed and centred inside the activity window.
