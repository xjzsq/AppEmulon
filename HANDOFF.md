# AppEmulon 交接文档

> 交接基线：`xjzsq/AppEmulon` 的 `main` 分支，commit `c6956a7`（2026-12-23 00:14 +0800）。
> 上游项目：[SwitchCompagnie/AppEmulon](https://github.com/SwitchCompagnie/AppEmulon) v1.3.5，MIT 许可。
> 本文只覆盖 GitHub 上已经提交的内容。本地还有一份未提交的“切后台冻结/恢复”实验，不在本文范围内。

## 1. 项目是什么

AppEmulon 是一个用 Rust 写的 32 位 iPhone OS 应用/游戏模拟器（iPhone OS 2 到 iOS 10），在桌面窗口里运行原始 `.ipa`。

这个 fork 在上游 v1.3.5 基础上做了两件事：

1. 让《捕鱼达人》Fish Hunter 4.2（`com.blingstorm.fishhunteriphone`，armv7，已解密 IPA）能启动、进主菜单、进关卡并响应触摸。
2. 把模拟器本身移植到 Android：NativeActivity + winit/glutin，APK 内置 IPA。

## 2. 仓库

- 交接仓库（fork）：`git@github.com:xjzsq/AppEmulon.git`（SSH）或 `https://github.com/xjzsq/AppEmulon.git`（HTTPS）
- 上游：`https://github.com/SwitchCompagnie/AppEmulon.git`
- 分支：`main`，HEAD `c6956a7`
- 工作区版本：1.3.5

```bash
git clone git@github.com:xjzsq/AppEmulon.git
cd AppEmulon
git log --oneline -6
```

最近 6 个提交：

```
c6956a7 Keep the Android targets in the cargo config
2d5d96f Fix Android rendering, fonts and lifecycle
1122188 Fill the Android screen with the game
1850e28 Port the emulator to Android
6638842 Run apps that swizzle NSMutableDictionary and use UITableView background views
4b2640c (上游) Keep generated guest code on pages of its own ...
```

注意：仓库不包含游戏 IPA。`android/app/src/main/assets/*.ipa` 被 `.gitignore` 忽略，需要自己放进去。

## 3. 目录结构

| 路径 | 作用 |
| --- | --- |
| `crates/appemulon` | 桌面 CLI 与启动器；产物 `appemulon.exe`、`appemulon-launcher.exe` |
| `crates/appemulon-macho` | Mach-O 加载、绑定、Fat/ARMv7 解析 |
| `crates/appemulon-cpu` | ARMv7 解释器与 JIT（含 aarch64 后端） |
| `crates/appemulon-runtime` | ObjC 运行时、Foundation/UIKit/CoreAnimation/CoreGraphics/OpenGLES/OpenAL 等模拟 |
| `crates/appemulon-host` | winit + glutin 宿主层：窗口、输入、GL 上下文、缩放、生命周期 |
| `crates/appemulon-android` | Android 入口 `android_main`，解包 APK 内置 IPA 并启动 |
| `android/` | Gradle 工程（NativeActivity，无 Java 代码） |
| `.cargo/config.toml` | Android 目标的 linker/ar（只写程序名，不写本机路径） |
| `compat/` | 兼容性列表/扫描数据 |
| `tools/`、`packaging/`、`installer/` | 上游的打包、安装器、辅助工具 |

## 4. 已提交的工作

### 4.1 游戏兼容性修复（`6638842`）

针对 Fish Hunter 4.2 的启动链路：

- 给 `NSMutableDictionary` 补具体类 `__NSDictionaryM`，实例 isa 不再是抽象类；广告 SDK 挂在 `NSMutableDictionary` 上的 category 不会覆盖原生 primitive。补 `objectForKey:`，避免 category 自调用递归。
- `sysctl(KERN_PROC_ALL)` 返回空进程列表，避免游戏重试循环把缓冲区滚到 1.1GB。
- 补 CoreTelephony 的 `CTCallStateDialing` / `CTCallStateDisconnected` 常量，避免 `dlsym` 空指针解引用。
- `UITableView` 补 `backgroundView` / `setBackgroundView:`。
- 对广告 SDK 的 block 捕获野指针、已释放对象 `release` 做容错（跳过而不是崩）。

结果：`appemulon check` 输出 `ok: the app loads`；桌面端能进主菜单、点 Classic Mode 进关卡、捕鱼玩法和触摸正常。

### 4.2 Android 移植（`1850e28`、`1122188`、`2d5d96f`、`c6956a7`）

- 新增 `crates/appemulon-android`：`android_main` 设置 `HOME`/`XDG_DATA_HOME`/`TMPDIR`，从 APK assets 解出 `fish-patched.ipa`，解压到应用私有目录，用 `Machine` 启动；`network=false`、`skip_unimplemented=true`、`language=en`。
- 新增 `android/` Gradle 工程：`android.app.NativeActivity`，无 Java；`screenOrientation="sensorLandscape"`；`minSdk=26`、`targetSdk=33`；按 ABI 拆包（arm64-v8a / x86_64）。
- `android/build-rust.ps1`：从 `ANDROID_NDK_HOME` 或 `ANDROID_HOME`/`ANDROID_SDK_ROOT` 找 NDK，把 NDK bin 放进 PATH，编 `appemulon-android`，把 `libappemulon.so` 和 `libc++_shared.so` 拷到 `jniLibs/<abi>/`。
- 渲染：
  - GLES 不支持客户端顶点数组，`gles/draw.rs` 在 GLES 主机上把 guest 数组流式上传到 VBO。
  - shader 归一化：`#extension` 提到最前；统一默认 float 精度为 highp（iOS 宽容，Android 链接器严格）。
  - 画面按窗口等比放大到贴边，左右留黑边；触摸坐标按居中后的游戏区换算。
- 字体：`system_font()` 增加 `/system/fonts` 及 NotoSansCJK/DroidSansFallback/MiSans 等候选。
- 广告/键盘：Android 上停掉广告 WebView 和软键盘，避免黑屏和关不掉的键盘。
- 生命周期：当前已提交的行为是 Activity 挂起时直接结束进程，回前台冷启动（约 10 秒），避免 winit 二次建 EventLoop 和旧 EGL surface 导致黑屏/崩溃。
- 构建配置：`.cargo/config.toml` 只保留 `aarch64-linux-android26-clang.cmd` / `x86_64-linux-android26-clang.cmd` 程序名，不包含任何本机路径；历史已重写清理。

### 4.3 其他

- `appemulon-runtime` 的 `boa_engine` 开启 `jsvalue-enum`，修掉 Android 上 NaN-boxing 不兼容导致的 panic（广告页 JS 触发）。

## 5. 环境

### 5.1 桌面

- Windows 10/11（主线在 Windows 上开发验证）；Linux/macOS 上游支持，但 Android 改动主要在 Windows 验证。
- Rust stable（本机 1.100.1）。
- Visual Studio 2022 + “使用 C++ 的桌面开发”。
- OpenGL ES 3.0 支持（显卡/驱动）。

### 5.2 Android

- Android Studio（含 SDK Manager、NDK、Platform Tools）。
- SDK Platform 33、Build-Tools 33.0.0。
- NDK 25.2.9519653（`build-rust.ps1` 会自动选 `$ANDROID_HOME/ndk` 下版本最新的一个；如果装了多个 NDK，建议显式设 `ANDROID_NDK_HOME`）。
- JDK 17（Android Studio 自带 JBR 即可）。
- Gradle 8.9（仓库没有 Gradle Wrapper；用 Android Studio 或单独装 Gradle）。
- `adb`（platform-tools）。

## 6. 构建

### 6.1 桌面

```powershell
cargo build --release -p appemulon
```

产物：

- `target/release/appemulon.exe`：引擎/CLI
- `target/release/appemulon-launcher.exe`：图形启动器

**先修一个编译问题**：当前 `main` 在桌面目标上会失败，因为 `crates/appemulon-host/src/lib.rs` 的 `WindowEvent::Resized(size)` 分支里 `size` 只在 `#[cfg(target_os = "android")]` 下使用，而 workspace 开了 `warnings = "deny"`。改成：

```rust
WindowEvent::Resized(size) => {
    #[cfg(target_os = "android")]
    if size.width > 0 && size.height > 0 {
        self.monitor = Some(size);
    }
    #[cfg(not(target_os = "android"))]
    let _ = size;
    self.redraw = true;
}
```

或直接把 `size` 改成 `_size`。修完再跑 `cargo build --release -p appemulon`。

> 不要用根目录的 `cargo build --release`：workspace 里包含 `appemulon-android`，它是 Android 目标专用的 cdylib，桌面目标不需要编。用 `-p appemulon` 只编桌面部分。

### 6.2 Android

1. 设置 SDK/NDK：

```powershell
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
# 可选：$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\25.2.9519653"
```

2. 编 Rust 并拷贝 jniLibs：

```powershell
./android/build-rust.ps1                      # arm64-v8a + x86_64
# 或只编真机：
./android/build-rust.ps1 aarch64-linux-android
```

3. 放 IPA：

```
android/app/src/main/assets/fish-patched.ipa
```

4. 打 APK（任选一种）：

- 用 Android Studio 打开 `android/` 目录，选 `app` -> `Build > Build APK(s)` / `assembleRelease`。
- 或命令行（Gradle 8.9 + JDK 17）：

```powershell
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
gradle -p android assembleRelease --no-daemon
```

产物：

```
android/app/build/outputs/apk/release/app-arm64-v8a-release.apk   # 真机，约 98 MB
android/app/build/outputs/apk/release/app-x86_64-release.apk      # 模拟器
```

安装：

```powershell
adb install -r android/app/build/outputs/apk/release/app-arm64-v8a-release.apk
```

## 7. 运行

### 7.1 桌面

```powershell
.\target\release\appemulon.exe run <path>\fish-patched.ipa --skip-unimplemented --work .appemulon-work
```

- `--skip-unimplemented` 目前必须带：剩下的未实现 API 主要是相机、EventKit 等游戏用不到的部分；不带会在 `+[NSDateFormatter setDefaultFormatterBehavior:]` 处停住。
- 只做加载检查：

```powershell
.\target\release\appemulon.exe check <path>\fish-patched.ipa
```

- 启动器：运行 `appemulon-launcher.exe`，把 `.ipa` 拖进去。

### 7.2 Android

- 应用名 `AppEmulon`，横屏，NativeActivity。
- 首次启动会把 APK 里的 IPA 解到应用私有目录（约 10 秒），之后直接进游戏。
- 数据目录：`/data/data/app.appemulon/files/`（`work/`、`states/`、`photos/` 等）。

## 8. 已验证

- 桌面 Windows：Fish Hunter 4.2 启动 -> 主菜单 -> Classic Mode -> 关卡选择 -> 实际捕鱼，触摸/金币/动画正常，不崩。
- Android 模拟器 x86_64（API 33，host GPU）：启动 -> 主菜单 -> Classic Mode -> 关卡选择，触摸正常。
- Android 真机 arm64：启动到主菜单，触摸可进 Classic Mode。
- `appemulon check`：`ok: the app loads`。

## 9. 已知问题 / 待办

1. **桌面构建警告**：见 6.1，`Resized(size)` 在非 Android 下未使用，`warnings=deny` 会直接失败。先修。
2. **切后台**：已提交版本是“挂起即退出、回来冷启动”（约 10 秒）。冻结/恢复（保留 GL context、暂停主循环）的实现还在本地未提交，不在本文范围。
3. **`--skip-unimplemented`**：必须带；剩余未实现 API 见 `appemulon diagnose` 输出。
4. **广告 SDK**：无网络时会持续报网络失败；Android 上已停掉广告 WebView。桌面端仍会尝试加载。
5. **APK 签名**：release buildType 用 debug keystore 签名，方便 `adb install -r` 覆盖安装；不能直接上应用商店。
6. **没有 Gradle Wrapper**：需要 Android Studio 或 Gradle 8.9 + JDK 17。建议后续补 `gradlew`。
7. **Android 构建脚本是 PowerShell**：Linux/macOS 需要自己设 `CARGO_TARGET_*_LINKER`/`CC_*`/`CXX_*`/`AR_*`，或移植脚本。
8. **IPA 不在仓库**：`android/app/src/main/assets/fish-patched.ipa` 被忽略，需要单独提供。
9. **音频/长时间/存档**：Android 上 cpal/AAudio 理论可用，但未实测；长时间游玩、存档、其它 IPA 未回归。
10. **上游同步**：`main` 在上游 `4b2640c` 之上多了 5 个 fork 提交（`6638842`、`1850e28`、`1122188`、`2d5d96f`、`c6956a7`）。向上游提 PR 前建议先跑 `cargo test` 和 `cargo check -p appemulon-host`。
11. **Linux/macOS 桌面**：Android 改动用了 `#[cfg(target_os = "android")]` 隔离，理论上不影响桌面，但未在 Linux/macOS 上重新验证。

## 10. 关键文件

- `crates/appemulon-android/src/lib.rs` — Android 入口、IPA 解包、Machine 启动参数
- `android/build-rust.ps1` — NDK 查找、交叉编译、jniLibs 拷贝
- `android/app/build.gradle.kts` — ABI 拆包、签名、SDK 版本
- `android/app/src/main/AndroidManifest.xml` — NativeActivity、横屏
- `crates/appemulon-host/src/lib.rs` — 窗口、触摸、缩放、`suspended()`/`resumed()`
- `crates/appemulon-host/src/context_glutin.rs` — EGL/GL 上下文创建
- `crates/appemulon-runtime/src/gles/draw.rs` — 客户端顶点数组 -> VBO
- `crates/appemulon-runtime/src/gles/mod.rs` — shader 归一化（`hoist_extensions`、精度）
- `crates/appemulon-runtime/src/uikit/text.rs` — Android 字体路径
- `crates/appemulon-runtime/src/uikit/textinput.rs`、`webview.rs` — 键盘/广告 WebView
- `crates/appemulon-runtime/src/foundation/dictionary.rs` — `__NSDictionaryM`
- `crates/appemulon-runtime/src/libc/system.rs` — `sysctl`
- `crates/appemulon-runtime/src/frameworks/telephony.rs` — `CTCallState`
- `crates/appemulon-runtime/src/uikit/table.rs` — `UITableView backgroundView`

## 11. 建议的下一步

1. 修 6.1 的桌面编译警告，跑 `cargo test`（workspace 的 `fast-test` 别名：`cargo fast-test`）。
2. 把本地未提交的“切后台冻结/恢复”整理成提交，替换现在的“挂起即退出”。
3. 补 Gradle Wrapper，固定 Gradle/JDK 版本。
4. 实测音频、存档、长时间运行和更多 IPA。
5. 给 Android 构建加 CI（GitHub Actions 的 ubuntu-latest + NDK），每次 push 出 APK。
6. 把游戏兼容性修复整理成独立 PR 提给上游。

## 12. 背景：这个游戏

- 《捕鱼达人》Fish Hunter 4.2，bundle id `com.blingstorm.fishhunteriphone`，armv7，cocos2d-iphone + Objective-C，1930 个类。
- 原始 IPA 是 App Store FairPlay 加密包（`cryptid=1`），AppEmulon 不解密；使用的是已解密 dump（`fish-patched.ipa`）。
- 相关逆向材料在原工作区 `work/re/`（`class_list.txt`、`method_list.txt`、`game_classes.txt`、`REPORT.md`），不在仓库里。