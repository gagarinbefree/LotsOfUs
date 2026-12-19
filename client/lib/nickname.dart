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

  /// Recover a device from [words] and complete with its session or null on rejection.
  Future<AccountSession?> restore(String words);
}

/// Keep a native device alive and expose only its public identifiers.
abstract interface class AccountSession {
  /// Return the public identifier common to all devices on this account.
  String get accountId;

  /// Return the signing key identifying this device's own journal.
  String get journalId;

  /// Release the device and any pending recovery phrase.
  void dispose();
}

/// Control the initial backup of a newly registered device.
abstract interface class Registration implements AccountSession {
  /// Return words for immediate display or null after confirmation.
  String? reveal();

  /// Discard the pending phrase and return the public ID once, then null.
  String? confirm();
}
