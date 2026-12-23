import 'package:local_auth/local_auth.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'app_lock.dart';

/// Delegate verification to the operating system. Store only an installation preference.
final class SystemLock implements LockPort {
  static const _key = 'lotsofus.appLock.v1';
  // Initialize inside the guarded read so unavailable plugins leave the cover closed.
  late final _settings = SharedPreferencesAsync();
  late final _auth = LocalAuthentication();

  /// Return the local choice or false on first launch. Propagate storage errors.
  @override
  Future<bool> read() async => await _settings.getBool(_key) ?? false;

  /// Save [enabled] and verify it was read back before returning.
  @override
  Future<void> write(bool enabled) async {
    await _settings.setBool(_key, enabled);
    if (await _settings.getBool(_key) != enabled) {
      throw StateError('Lock preference unavailable');
    }
  }

  /// Ask the host for authentication. Return only whether verification succeeded.
  @override
  Future<bool> authenticate() => _auth.authenticate(
    localizedReason: 'Verify your identity to access LotsOfUs',
    biometricOnly: false,
    persistAcrossBackgrounding: false,
  );
}
