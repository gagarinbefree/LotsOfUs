import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'l10n/generated/strings.dart';
import 'messenger.dart';
import 'session.dart';

/// Reuse Chats and Contacts without opening a native archive or a network.
class PortableHome extends StatelessWidget {
  /// Display the temporary [session] owned by the onboarding route using [key].
  const PortableHome({required this.session, super.key});

  /// Live account, released only when its registration or recovery route exits.
  final PortableSession session;

  /// Return the account destinations and confirm leaving through [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return PopScope<void>(
      canPop: false,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) unawaited(requestSessionExit(context, temporary: true));
      },
      child: MessengerHome(
        session: session,
        onSettings: () {},
        settings: Scaffold(
          appBar: AppBar(
            automaticallyImplyLeading: false,
            title: Text(t.temporarySession),
          ),
          body: SafeArea(
            child: Align(
              alignment: Alignment.topCenter,
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(24),
                child: SizedBox(
                  width: 440,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(t.webSession),
                      const SizedBox(height: 16),
                      Text(t.webHistory),
                      const SizedBox(height: 24),
                      PublicIdentifiers(
                        accountId: session.accountId,
                        journalId: session.journalId,
                      ),
                      const SizedBox(height: 24),
                      OutlinedButton.icon(
                        onPressed: () =>
                            requestSessionExit(context, temporary: true),
                        icon: const Icon(Icons.logout),
                        label: Text(t.exit),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
