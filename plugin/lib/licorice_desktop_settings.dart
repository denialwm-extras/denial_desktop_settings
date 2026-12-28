/// Opens Desktop Settings for Denial floating and centered on desktop workspaces.
@Plugin()
library;

import 'package:denial_flutter_sdk/window_rules.dart';
import 'package:denial_sdk/composition.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart' show WidgetRef;

@Provides(ShellWindowRules)
final class DesktopSettingsWindowRules implements ShellWindowRules {
  const DesktopSettingsWindowRules();

  static const rule = WindowRule(
    appId: 'io.github.licorice_plugins.DesktopSettings',
    floating: true,
    size: Size(1000, 698),
    position: Alignment.center,
  );

  @override
  List<WindowRule> watch(WidgetRef ref) => const [rule];
}
