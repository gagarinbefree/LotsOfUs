/// A validated name or an empty name with a flag for excessive encoded length.
typedef NicknameResult = ({String name, bool tooLong});

/// The only operation the editor needs from the native account implementation.
abstract interface class NicknameValidator {
  /// Validate the complete untrusted [input] and return a safe preview or rejection.
  NicknameResult check(String input);
}
