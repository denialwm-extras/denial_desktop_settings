import 'package:licorice_desktop_settings/licorice_desktop_settings.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('the rule targets the new app and floats it at the center', () {
    expect(DesktopSettingsWindowRules.rule.toJson(), {
      'appId': 'io.github.licorice_plugins.DesktopSettings',
      'title': null,
      'output': null,
      'workspace': null,
      'follow': true,
      'floating': true,
      'size': [1000, 698],
      'position': [0.0, 0.0],
    });
  });
}
