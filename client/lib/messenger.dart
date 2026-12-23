import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'chat.dart';
import 'client_api.dart';
import 'l10n/generated/strings.dart';

/// Organize a saved account without replacing the archive owner during navigation.
class MessengerHome extends StatefulWidget {
  /// Use [session] to read lists, display [settings] on demand, and invoke
  /// [onSettings] to refresh counters on entry. Use [key] for account identity.
  const MessengerHome({
    required this.session,
    required this.settings,
    required this.onSettings,
    super.key,
  });

  /// Single attached session shared by chats and the address book.
  final MessagingSession session;

  /// Device and archive controls for this account.
  final Widget settings;

  /// Refresh the displayed settings without interrupting network activity.
  final VoidCallback onSettings;

  /// Return the current account's navigation state.
  @override
  State<MessengerHome> createState() => _MessengerHomeState();
}

/// Retain the selected destination across layout and keyboard changes.
class _MessengerHomeState extends State<MessengerHome> {
  int _index = 0;
  final _navigation = FocusNode();

  /// Release the desktop shortcut target on account exit.
  @override
  void dispose() {
    _navigation.dispose();
    super.dispose();
  }

  /// Keep text only for this account, with a separate value for each destination.
  final _queries = <int, String>{};

  /// Keep the chats filter while visiting contacts or settings in this account.
  ChatFilter _filter = ChatFilter.all;

  /// Select [index] and refresh counters when returning to the device.
  void _select(int index) {
    if (index == _index) return;
    _navigation.requestFocus();
    setState(() => _index = index);
    if (index == 2) widget.onSettings();
  }

  /// Return phone navigation or a side rail using the available space in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    final items = [
      (
        label: t.chats,
        icon: Icons.chat_bubble_outline,
        active: Icons.chat_bubble,
      ),
      (label: t.contacts, icon: Icons.people_outline, active: Icons.people),
      (
        label: t.settings,
        icon: Icons.settings_outlined,
        active: Icons.settings,
      ),
    ];
    final size = MediaQuery.sizeOf(context);
    final rail = size.width >= 760 && size.height >= 400;
    final page = _index == 2
        ? widget.settings
        : ConversationsPage(
            key: ValueKey(_index),
            previousQuery: _queries[_index],
            onQuery: (query) {
              if (query == null) {
                _queries.remove(_index);
              } else {
                _queries[_index] = query;
              }
            },
            session: widget.session,
            view: _index == 0 ? PeerView.chats : PeerView.contacts,
            onNewChat: () => _select(1),
            filter: _filter,
            onFilter: (value) => setState(() => _filter = value),
          );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.digit1, control: true): () =>
            _select(0),
        const SingleActivator(LogicalKeyboardKey.digit2, control: true): () =>
            _select(1),
        const SingleActivator(LogicalKeyboardKey.digit3, control: true): () =>
            _select(2),
      },
      child: Focus(
        focusNode: _navigation,
        autofocus: true,
        child: Scaffold(
          resizeToAvoidBottomInset: false,
          body: rail
              ? Row(
                  children: [
                    NavigationRail(
                      extended: size.width >= 1100,
                      selectedIndex: _index,
                      onDestinationSelected: _select,
                      labelType: size.width >= 1100
                          ? NavigationRailLabelType.none
                          : NavigationRailLabelType.all,
                      scrollable: true,
                      destinations: [
                        for (final item in items)
                          NavigationRailDestination(
                            icon: Icon(item.icon),
                            selectedIcon: Icon(item.active),
                            label: Text(item.label),
                          ),
                      ],
                    ),
                    const VerticalDivider(width: 1),
                    Expanded(child: page),
                  ],
                )
              : page,
          bottomNavigationBar:
              rail || MediaQuery.viewInsetsOf(context).bottom > 0
              ? null
              : NavigationBar(
                  selectedIndex: _index,
                  onDestinationSelected: _select,
                  destinations: [
                    for (final item in items)
                      NavigationDestination(
                        icon: Icon(item.icon),
                        selectedIcon: Icon(item.active),
                        label: item.label,
                      ),
                  ],
                ),
        ),
      ),
    );
  }
}
