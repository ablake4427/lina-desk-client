import 'package:flutter_hbb/lina_desk/brand.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('a Shell request never uses the screen sentence', () {
    expect(LinaDesk.wants(shell: true), LinaDesk.wantsShell);
    expect(LinaDesk.allows(shell: true), LinaDesk.allowShell);
    expect(LinaDesk.wants(shell: true), isNot(contains('screen')));
    expect(LinaDesk.allows(shell: true, control: true), isNot(contains('screen')));
  });

  test('a lost session says the screen is still shared and for how long', () {
    expect(LinaDesk.lostSessionNote, contains('still shared'));
    expect(LinaDesk.lostSessionNote, contains('2 minutes'));
    expect(LinaDesk.lostSessionNote, contains('End'));
  });

  test('screen and Files requests keep their words', () {
    expect(LinaDesk.wants(), LinaDesk.wantsScreen);
    expect(LinaDesk.wants(files: true), LinaDesk.wantsFiles);
    expect(LinaDesk.allows(), LinaDesk.allowScreenOnly);
    expect(LinaDesk.allows(control: true), LinaDesk.allowScreenAndControl);
    expect(LinaDesk.allows(files: true), LinaDesk.allowFiles);
  });
}
