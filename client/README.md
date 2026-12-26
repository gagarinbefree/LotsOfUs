# LotsOfUs client 0.80.0

## Large archives

Android and Windows use the [streaming LOT reader](../docs/adr/0025-streaming-replay.md) through the existing public API. The client still waits for signature verification before displaying results. Browser sessions keep their own temporary in-memory history and the same 8 MiB import limit.

## Native storage recovery

If a write is uncertain, make space outside the archive and reopen the saved device. Check the conversation before repeating a send. Preserve the archive when a scan reports damage. See [recovery steps](../README.md#after-a-crash-or-a-full-disk). Browser sessions remain temporary.

## Public API

Native conversations show local persistence on outgoing bubbles and sample listener activity separately while visible. A comparison can involve any peer. It never proves recipient delivery.

This Flutter app is the reference client of [LotsOfUs Client API 1.24.0](../README.md#client-api-1240). The engine, API and app share one repository. The native bridge depends only on the public API crate and flutter_rust_bridge. The optional JSON process is for other clients and is never needed by Flutter.

```text
Widgets -> AccountCore / ClientApi -> native_core.dart -> client/rust -> lotsofus-api -> lotsofus-core
```

The application loads the packaged library, checks the generated bridge and requires API major 1. If initialization fails, registration and recovery stay disabled. Inject the account interface into screens. Use the [Dart API](lib/client_api.dart) for version and verified-name streams. Do not import generated bindings outside [the adapter](lib/native_core.dart).

## What works

The app first checks its protected credential. A saved device opens **Chats** automatically without another password. Use the bottom bar or the side rail to open **Contacts** and **Settings**. Search in either list filters public nicknames and account IDs locally. **Forget this device** requires confirmation and removes only the local credential. Keep your written backup. If access fails, retry or continue temporarily without overwriting the record. See [ADR 0013](../docs/adr/0013-device-storage.md).

A saved device opens **Local archive** under the application support directory. The [archive panel](lib/archive_panel.dart) resolves the `archive` subdirectory with `path_provider` and calls `ArchiveSession`. Core checks the LOT files. **Rescan** releases and reacquires the lock. Temporary sessions leave the directory closed. When connected, use **Refresh** to update counters without reopening the archive. See [the archive API](../docs/API.md#local-archives) for importing and reading signed records from other clients.

With an empty store, the Windows and Android apps show an English nickname editor and preview. Enter a name in any script your keyboard supports. Rust trims surrounding whitespace and accepts 1 to 255 UTF-8 bytes. The app preserves case, combining characters, right-to-left text and emoji. Font support depends on the device.

**Preview** makes no keys. **Create account** starts a local test session. Choose **Show words** in private, record all 24 words in order and acknowledge the backup. **Finish setup** discards the native recovery phrase and shows the account and journal IDs. Leaving the app's foreground hides the words and resets the checkbox. No clipboard or export action is provided for the phrase.

**Restore account** opens a separate form on the first screen. No nickname or password is required. Enter the 24 English words from a disposable LotsOfUs backup. The editor masks the input, counts words and clears on focus loss or submission. Rust accepts extra whitespace, rejects inputs beyond 1024 UTF-8 bytes and validates the phrase. A rejected request creates no account.

Compare the displayed public account ID with the original. Every restoration gets a different journal ID. A different valid phrase opens a different identity. Restoring an identity alone does not fetch a nickname or messages. Use **Remember this device** to keep both IDs across restarts or **End session** for temporary use. Anyone who obtains the words can restore the account and read surviving history. Never use real credentials or sensitive data in this prototype. Open **Settings** and choose **Recover history** on a saved device. Check the retention window before entering a peer address and selecting **Start recovery**. Open **Conversations** to read available threads. The total includes encrypted records for other accounts. Use **Stop network** to disconnect.

## Local messaging

Choose **Contacts** or **New chat** after saving a device. Use **My card** to copy only the public binding. Use **Add contact**, **Verify**, compare the full account ID, then select **Save contact**. A confirmed public card is stored separately from LOT. Select a contact and send a local message. After reopening, select the same conversation in **Chats** and use **Load older** for earlier messages. Restored accounts choose a public nickname on first send. Warnings can block writes while readable messages stay available.

In the native Chats view open **Groups**. Review the roster and independently compare every account ID before sending. Save all cards in Contacts to reply. Use Refresh to load new arrivals. Group drafts are temporary and group activity has no notification or read marker yet. See [the group contract](../docs/API.md#native-group-conversations).

The [chat screens](lib/chat.dart) use `MessagingSession` for every operation. They have no direct archive or credential access. Tap or hold a bubble to copy its text or insert a reply. Reply requires a saved card and a writable composer. The app preserves any current draft and rejects quotes that would exceed 1024 UTF-8 bytes. API pages contain up to 20 items by default, newest first. The view reverses their visual order. A successful send confirms local storage only. A failed write keeps the draft on screen and an uncertain result requires a history check. See [the public API](../docs/API.md#local-messaging).

## Direct connections

Open **Peer network** after saving a device. Leave **Allow connections on all interfaces** off for local tests. Enable it on the receiving device only when you intend to expose signed history on every IPv4 interface. Start both listeners. Select and copy the first device's reachable address including its peer ID. Paste it on the second device, select **Connect** and use **Refresh** to check the count. Exchange public contact cards separately.

Enter full addresses in **Startup peers** before starting to retry them until stop. On trusted networks **Discover nearby peers** is available only after allowing all interfaces. Enabling mDNS makes your presence visible. Stop and start again to change these settings. The optional API interface is `BootstrapSession`.

Approve several direct addresses for one identity to enable automatic search among those endpoints on disconnect. An address inside a conversation is never eligible until explicitly approved.

For a relayed session enter the same pinned TCP **Relay address** on both devices instead of discovery or startup peers. After starting, refresh and share the complete circuit address. Review [the privacy implications](../SECURITY.md) first.

Inside a saved conversation, select Share peer addresses to prepare an encrypted invitation. Leave the composer empty before inserting it. Review addresses on the receiving side checks the sender and offers individual pins. Stop the network before saving.

Open Peer network while stopped to edit Startup peers. Choose Save startup list to replace the saved addresses after confirmation. Use Load saved peers before a later start. The optional `TrustedPeerSession` never starts a listener. Connect on launch asks for a separate device-local approval. Stop the network to change it.

Before selecting **Connect**, check **Reconnect until stopped** to keep trying that address when disconnected. Each retry still requires the original peer ID. If an active history request to a retry target times out, the worker closes the affected connection and checks for missing records after reconnecting. The archive stays available during the interruption. The visible conversation list and thread check every two seconds. Reading older messages defers updates until you return to the bottom. **Refresh** remains available. Open **Network active** and select **Stop network** to disconnect. Restarting requires fresh addresses and consent. The [network screen](lib/network.dart) uses `NetworkSession` with optional `ReconnectSession` support. See [the contract](../docs/API.md#peer-network) for QUIC support and limitations.

## History settings

Choose **History settings** in the local archive panel. Keep all by default. To limit history, disable **Keep all history**, enter a number of days and select **Apply**. Read the warning before **Confirm**. The choice applies to every journal, including messages for other accounts. Messenger enforces the saved choice on attachment and checks every minute. A previously saved limit may delete old verified local files on upgrade. Back up important records first. Reconnecting to a complete peer can recover available history after expansion. See [the API](../docs/API.md#history-settings).

## Flutter Web

Open the [installable web app](https://gagarinbefree.github.io/LotsOfUs/). This temporary preview uses the same Material widgets and public API as native Messenger. Only the app shell is cached. Use the import control in Chats and the download control on each message. Closing the tab ends the session.

With Flutter 3.50.1, Rust 1.99, Node 24, Chrome and wasm-bindgen-cli 0.2.130, run from the repository root on Linux.

```sh
rustup target add wasm32-unknown-unknown
npm --prefix interop ci --ignore-scripts
(cd client && flutter pub get --enforce-lockfile && flutter gen-l10n)
node --test interop/web-assets.test.mjs
(cd client && flutter test --platform chrome test/portable_test.dart)
bash tools/web/build.sh 0.80.0 1.24.0
```

The [build script](../tools/web/build.sh) runs `flutter build web --release` for `/LotsOfUs/` with local web resources, adds the public WebAssembly bindings and checks the output in Chrome. Use a fresh build directory for each release. Serve `client/build/pages` at that path on HTTPS or localhost. See [ADR 0023](../docs/adr/0023-browser.md). Android release builds remain unsigned until the isolated signing job runs.

## Build and test

Use Flutter 3.50.1, Dart 3.14 and Rust 1.99.0. Commands below start in `client/`. The standalone Cargo manifest in `rust/` depends on the shared Rust core. The generated bridge is checked in, so ordinary builds do not need the generator.

```sh
flutter pub get --enforce-lockfile
flutter gen-l10n
cargo build --manifest-path ../Cargo.toml -p lotsofus-api --locked
cargo fmt --manifest-path rust/Cargo.toml -- --check
cargo clippy --manifest-path rust/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --locked
cargo build --manifest-path rust/Cargo.toml --locked
dart format --output=none --set-exit-if-changed lib test integration_test test_driver
flutter analyze --no-pub --fatal-infos --fatal-warnings
flutter test --no-pub --coverage
```

The Flutter tests load the Windows or Linux host library from `rust/target/debug`. Rebuild it after changing Rust. The tests cover the UTF-8 boundary, multiple writing systems, startup failure, a public signed record from [the interoperability corpus](../interop/vectors.json), a modified record and stream cancellation. The test corpus is synthetic.

### Windows x64

Install Visual Studio 2022 with the C++ desktop workload, CMake and the Windows SDK. Make Cargo available on PATH. With PowerShell 7 run

```powershell
../tools/build-windows.ps1
$env:LOTSOFUS_TEST_LIBRARY = (Resolve-Path 'build/windows/x64/runner/Debug/lotsofus_bridge.dll').Path
flutter test --no-pub
Remove-Item Env:LOTSOFUS_TEST_LIBRARY
```

CMake builds the native library and installs it beside `lotsofus.exe` in `build/windows/x64/runner/Debug`. Keep that entire directory together. The helper uses Visual Studio CMake directly when Flutter cannot detect an otherwise usable toolchain. The version constraint on `path_provider_foundation` keeps an Apple build hook from forcing Flutter toolchain discovery during that fallback. Recheck both Windows build paths before updating it. A missing DLL or an incompatible bridge prevents preview instead of silently bypassing validation.

### Android

Use JDK 17, the Android SDK and NDK 28.2.13676358. Install cargo-ndk and the three Rust targets used by the universal APK. Add the Cargo binary directory to PATH.

```sh
rustup target add armv7-linux-androideabi aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
flutter build apk --debug --no-pub
```

On Windows, `../tools/build-android.ps1` runs the universal debug build and packaging checks. The optional Git setting `lotsofus.windowsTools` points to a local tools directory with Cargo utilities under `bin` and an isolated Rust 1.99.0 toolchain under `rustup`. Omit this setting to use your normal PATH and Rust installation.

Gradle generates JNI libraries for the requested Flutter targets and uses the Android variant API to package them. Run `../tools/check-apk.ps1` in PowerShell 7 to verify the universal APK at `build/app/outputs/flutter-apk/app-debug.apk`. This checks for matching Flutter engines, ELF architectures and bridge symbols. The application ID is `org.lotsofus.lotsofus`. Debug signing is for development only.

### Background service test

Start the network and enable **Background sync** from the visible app. Permission denial leaves the service off. System notifications are generic. Android manages runtime and battery limits. Turn off the switch to end the service. Use **Stop network** to also stop the Rust listener.

On a disposable Android 15 emulator only, after the device smoke test below, use the optional third argument of the host harness. Run from the repository root with the stdio API already built. Replace DEVICE with the emulator serial and ADB_PATH with the local adb executable.

```sh
python -B examples/python/check_peer.py target/debug/lotsofus-api DEVICE ADB_PATH
```

Append .exe on Windows. The harness grants notification permission to the fresh test installation, sends the emulator to Home, exchanges signed messages, checks for a generic notification and brings the app back. It never prints Android notification contents. Keep test credentials isolated. Rebuild the ordinary APK after the test.

### Nearby discovery

On two clients connected to an isolated test network, confirm Use nearby Wi-Fi individually and exchange synthetic messages. Test declining consent and stopping. Confirm that no saved peer or relay is used. On Android check reception with and without multicast support. Emulators on separate virtual networks may require explicit addresses.

### Network handover smoke test

Start with a pinned disposable peer, turn Wi-Fi off, compose offline and reconnect. Verify catch-up without starting a second listener. Stop networking and repeat the transition. The listener must stay stopped.

### QR invitation smoke test

For a private exchange use My card, Create invitation and Private invitation. Supply the intended account's contact card. Check the recipient ID before continuing. Verify that cancelling leaves the clipboard unchanged. Scan or paste in Add contact. A private invitation has no suggested routes. Compare the sender ID, cancel and repeat before saving. On an unrelated account expect a fixed invalid invitation notice. See the [private profile](../docs/INVITATIONS.md#private-invitation-v2).

For a public exchange, leave Private invitation off.

Show a disposable card as a QR code. On Android first deny camera permission, choose Paste instead and confirm that the original field is intact. Allow the camera only for the next scan. Compare the preview with the pasted invitation and confirm that no saved route or connection appears. On a second scan explicitly select Connect once, then Save and connect. Verify one request, unchanged saved peers and a retained contact on failure. Test an unrelated code and dismiss without saving. Use public synthetic cards only.

### Device smoke test

Use a Windows desktop, an Android Emulator or a dedicated Android test device. For the emulator, select an existing Android Virtual Device (AVD) with a supported ABI and no personal data. With the Android SDK emulator and platform tools on PATH, run the following in a separate terminal. Replace AVD_NAME with a name from the list.

```sh
emulator -list-avds
emulator -avd AVD_NAME -read-only -no-snapshot -no-window -no-audio
```

Wait for Android to finish booting. Run `flutter devices` from `client/` and replace DEVICE_ID below with the target identifier. Use a disposable target because Flutter installs a test build under the regular application ID.

```sh
flutter test integration_test/bridge_test.dart -d DEVICE_ID
```

After the Android test, stop only the emulator you started with `adb -s DEVICE_ID emu kill`. Rebuild the universal APK before distributing it. The integration build uses a different entry point and can target just the emulator ABI.

If Flutter cannot detect an installed Visual Studio toolchain on Windows, run the prebuilt test app through Flutter Driver from PowerShell. Restore the ordinary application after the test.

```powershell
../tools/build-windows.ps1 -IntegrationTest
$binary = (Resolve-Path 'build/windows/x64/runner/Debug/lotsofus.exe').Path
flutter drive --no-pub -d windows --driver=test_driver/integration_test.dart --target=integration_test/bridge_test.dart --use-application-binary=$binary
../tools/build-windows.ps1
```

This test uses the application's own library loader. It rejects a long draft, registers a multilingual name, exercises inactive and resumed states, acknowledges the backup, remembers the test device in an isolated slot, connects to a second synthetic session using a separate archive, adds the recipient, sends through the UI, checks decrypted reception, an automatic reply display, draft preservation and the local window, recreates the application widget, checks the checkpoint and message in the reopened archive, compares both IDs and forgets the device. It then rejects an invalid checksum, restores the temporary account and compares both public IDs. Use a private test display. Do not record the screen or dump the widget tree. An APK inspection alone cannot establish that the Android runtime loaded the library.

### Two-device exchange

Run the [two Android emulator exercise](../docs/ANDROID-JOURNEY.md) with fresh profiles, the signed APK and a separate local API process. It covers an interruption during a session and a reply while the sender is offline. Both emulators can run in turn on a memory-constrained host.

### Android to host round trip

Use an isolated Android Emulator with its normal host loopback alias. Build the [stdio API](../docs/API.md#choose-an-adapter) and install Flutter dependencies first. From the repository root run the following command, replacing the device ID and appending `.exe` to the executable on Windows.

```sh
python examples/python/check_peer.py target/debug/lotsofus-api emulator-5554
```

The [harness](../examples/python/check_peer.py) listens on host loopback. Only a disposable public card and endpoint go into the Flutter test build. The [device test](integration_test/peer_test.dart) sends its public reply card in an encrypted message before dialing. The host checks the sender and returns an encrypted acknowledgement. This checks both directions across distinct processes. Rebuild the regular app before distributing any APK.

## Change the native API

Add client operations and contract tests in [the shared API](../api/src/v1.rs) first. Keep protocol rules in the engine. Adapt calls in [rust/src/api.rs](rust/src/api.rs) and run `../tools/check-client-api.ps1`. Keep generated types inside the adapter. The editor uses [AccountCore](lib/nickname.dart) and keeps only the public draft in Riverpod. Registration, recovery and credential operations run asynchronously. [DeviceHome](lib/device.dart) receives the `DeviceStorage` port and offers saving through `DeviceSession`. The Rust API uses Windows Credential Manager or Android Keystore-backed preferences. Android initializes its application context before the first Flutter worker. Disable system backup of the app data. Tests must use disposable slots. An opaque Rust handle owns the native device and pending phrase. Each route releases its handle on disposal. A recovered device has no pending backup. Dart strings cannot be guaranteed to disappear from memory immediately. A synchronous check is appropriate for the small nickname field. Block verification runs through an asynchronous stream.

Install flutter_rust_bridge_codegen 2.13.0, cargo-expand and libclang. Keep the Rust dependency, Dart dependency and generator versions aligned. Set LIBCLANG_PATH to the libclang directory if automatic discovery fails.

```sh
cargo install cargo-expand --version 1.0.130 --locked
cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked
flutter_rust_bridge_codegen generate
cargo fmt --manifest-path rust/Cargo.toml
dart format lib/src/rust
```

Use [the configuration](flutter_rust_bridge.yaml) to regenerate both sides in one operation. Include the generated changes in the same commit and rerun the build and test commands above. Keep handwritten Rust free of unsafe code. The generator owns the FFI glue in `rust/src/frb_generated.rs` and `lib/src/rust/`.

Write all UI copy in English in [app_en.arb](lib/l10n/app_en.arb), then run `flutter gen-l10n`. The app registers the Material UI delegates directly. The generated localization header accounts for two deprecated delegates in this Flutter SDK. Recheck that exception when upgrading.

See [offline recovery](../docs/adr/0011-recovery-ui.md), [registration](../docs/adr/0010-registration.md), the [bridge decision](../docs/adr/0009-bridge.md) and [external client profile](../docs/CLIENTS.md). Other implementations can use the protocol without this Flutter adapter.
