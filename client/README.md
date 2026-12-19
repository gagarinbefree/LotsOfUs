# LotsOfUs для Windows и Android

В версии 0.6.0 Flutter-клиент показывает локальный предпросмотр никнейма. Аккаунты, криптография и [архив LOT](../docs/LOT.md) реализованы в отдельном ядре Rust. [Сеть libp2p](../docs/P2P.md) доступна только в консольной программе. Настройка [срока хранения](../docs/adr/0007-history.md) тоже доступна через консоль. [Симулятор](../simulator/README.md) запускается отдельно в Docker на Linux. Мост ещё не подключён. Не вводите реальную фразу. Интерфейс использует Material 3, Riverpod и русскую и английскую локализацию из ARB.

Из каталога `client` выполните

```powershell
flutter pub get --enforce-lockfile
flutter gen-l10n
dart format --output=none --set-exit-if-changed lib test
flutter analyze --no-pub --fatal-infos --fatal-warnings
flutter test --no-pub --coverage
../tools/check-coverage.ps1 -Report coverage/lcov.info -Source 'lib/' -Minimum 80
flutter build apk --debug --no-pub
```

Отладочный APK появится в `build/app/outputs/flutter-apk/app-debug.apk`. Сборка Windows описана в [корневом README](../README.md). Идентификатор Android `org.lotsofus.lotsofus` временный. Сборка предназначена для локальной разработки.

Исходники строк находятся в `lib/l10n/*.arb`. При изменении переводов обновите генерацию. В Flutter 3.50.1 генератор ссылается на два устаревших делегата. Для сгенерированных файлов в `l10n.yaml` задан локальный комментарий об исключении этой диагностики. Приложение регистрирует актуальные делегаты пакета material_ui. При обновлении SDK повторно проверьте необходимость исключения.
