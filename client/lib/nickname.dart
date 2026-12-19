/// A validated name or an empty name with a flag for excessive encoded length.
typedef NicknameResult = ({String name, bool tooLong});

/// The only operation the editor needs from the native account implementation.
abstract interface class NicknameValidator {
  /// Validate the complete untrusted [input] and return a safe preview or rejection.
  NicknameResult check(String input);
}

/// Provide the local operations needed before a device has an account.
abstract interface class AccountCore implements NicknameValidator {
  /// Register [name] asynchronously and return a pending session or null on rejection.
  Future<Registration?> register(String name);
}

/// Manage one native device without exposing its private keys.
abstract interface class Registration {
  /// Return words for immediate display or null after confirmation.
  String? reveal();

  /// Discard the pending phrase and return the public ID once, then null.
  String? confirm();

  /// Release the device and any pending recovery phrase.
  void dispose();
}
