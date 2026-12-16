# Palagram (Rust + WASM)

Palagram, переписанный на Rust/Leptos с сохранением оригинального вида.
Сайт собирается в `wasm32-unknown-unknown`, Android-приложение — WebView-обёртка,
APK собирается и подписывается в GitHub Actions. Для iPhone/iPad есть отдельный
стиль iOS (`styles/ios.css`) и нативная WebView-обёртка без подписи (IPA).

- Сайт: https://brputktest013-design.github.io/palagram/
- APK (Android): https://github.com/brputktest013-design/palagram/releases/tag/apk-latest
- IPA (iPhone, без подписи): https://github.com/brputktest013-design/palagram/releases/tag/ipa-latest
- Бот и админка: **[BOT-ADMIN.md](BOT-ADMIN.md)**

## Что внутри

- `src/` — Leptos-приложение (лента, чаты, профиль, настройки, вход по коду из бота).
- `styles/` — стили Palagram: `base.css`, `app.css` и `ios.css` (стиль iPhone,
  включается классом `ios` на `<html>`: автоматически на iPhone/iPad и в
  iOS-приложении, либо вручную в настройках «Стиль интерфейса: Android / iPhone»
  или через `?style=ios` / `?style=android`).
- `server/tgbot.php` — Telegram-бот: номер, код входа, ник, API для сайта и админки.
- `server/admin.html` — отдельная админ-панель.
- `android/` — Android-приложение со встроенным сайтом (WASM внутри APK).
- `ios/` — iOS-приложение (WKWebView + локальный сервер + нативный мост),
  подробности в [ios/README.md](ios/README.md).
- `.github/workflows/pages.yml` — сборка и публикация сайта на GitHub Pages.
- `.github/workflows/android.yml` — подписанный APK, `ota.json` и релиз `apk-latest`.
- `.github/workflows/ios.yml` — неподписанный IPA и релиз `ipa-latest`.
- `firebase-config.json` — Firebase Realtime Database и адрес API бота.

## Локальный запуск

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.2
cargo install wasm-bindgen-cli --version 0.2.130
trunk serve --open
```

Для PHP-бота локально:

```bash
cd server
cp config.example.php config.php   # впишите токен бота и пароль админки
php -S 127.0.0.1:8779
```

Адрес API можно временно задать через `?api=http://127.0.0.1:8779/tgbot.php`
или сохранить в `localStorage` ключ `palagram_api`. Постоянный адрес
прописывается в `firebase-config.json` (поле `api`).

## Firebase (Realtime Database)

Приложение использует существующую RTDB проекта `cord-c67ca`, ветку `palagram`:

- `palagram/users.json` — профили;
- `palagram/posts.json` — посты;
- `palagram/messages.json` — сообщения;
- `palagram/gifts.json` — каталог подарков и остатки тиража;
- `palagram/gift_claims.json` — купленные и выданные подарки по никам;
- `palagram/meta.json` — служебные данные.

`firebase-config.json`:

```json
{
  "projectId": "cord-c67ca",
  "databaseURL": "https://cord-c67ca-default-rtdb.firebaseio.com",
  "api": "https://gramcord.online/palagram/tgbot.php"
}
```

Если Firebase недоступен, приложение продолжает работать локально в
`localStorage`. Вход по коду из бота при этом всё равно требует PHP-хостинг.

> Сейчас правила RTDB разрешают публичную запись. Перед публичным запуском
> ограничьте доступ правилами Firebase.

## APK и OTA

После пуша в `main` workflow `Palagram APK`:

1. собирает сайт (`trunk build --release --public-url ./`);
2. копирует `dist/` внутрь APK в `assets/www/`;
3. собирает подписанный release-APK;
4. считает SHA-256;
5. публикует `app-release.apk` и `ota.json` в релизе `apk-latest`.

APK теперь полноценный и автономный: HTML, JS, CSS и WASM лежат внутри,
а не подгружаются с GitHub Pages. Вес APK больше, зато приложение не зависит
от доступности сайта и кэша WebView.

Приложение при запуске читает `ota.json`, сравнивает `versionCode` и предлагает
обновление. APK скачивается браузером, после чего пользователь открывает файл
и подтверждает установку. Внутри приложения больше нет разрешения
`REQUEST_INSTALL_PACKAGES`, поэтому оно не устанавливает APK само.

> Play Protect может показывать предупреждение для любого APK вне Google Play.
> Полностью убрать его можно только публикацией в Play Store. В этой сборке
> убрано разрешение на установку приложений — основной технический триггер.

Подписной ключ лежит в GitHub Secrets (`ANDROID_KEYSTORE_*`), локальная копия —
вне репозитория. Первая установка новой подписанной сборки поверх старой
debug-сборки может потребовать одного удаления приложения: подписи отличаются.

Сборка вручную:

```bash
trunk build --release --public-url ./
cd android
gradle :app:assembleRelease -PpalagramVersionCode=1 -PpalagramVersionName=1.0.1
```

## IPA для iPhone/iPad (без подписи)

После пуша в `main` workflow `Palagram IPA (unsigned)` на macOS:

1. собирает сайт с относительными путями (`trunk build --release --public-url ./`);
2. копирует `dist/` в `ios/www/` (папка `www` внутри бандла приложения);
3. генерирует Xcode-проект через XcodeGen и собирает его с
   `CODE_SIGNING_ALLOWED=NO`;
4. упаковывает `Payload/Palagram.app` в `Palagram-unsigned.ipa` (+ SHA-256);
5. публикует файлы в релизе `ipa-latest`.

В iOS-приложении встроенный сайт открывается через локальный сервер на
`http://localhost:47820` (безопасный origin для IndexedDB, камеры и микрофона),
запросы к API идут через нативный мост, а стиль iPhone включается
автоматически по User-Agent `PalagramIOS/...`. Порт фиксирован, чтобы данные
аккаунта и медиакэш сохранялись между запусками.

iOS не устанавливает IPA без подписи напрямую. Перед установкой подпишите
`Palagram-unsigned.ipa` своим Apple ID через AltStore, Sideloadly, Scarlet,
Feather и т.п. (бесплатная подпись действует 7 дней) либо установите через
TrollStore на поддерживаемых версиях iOS. Инструкция по ручной сборке —
в [ios/README.md](ios/README.md).

Стиль интерфейса можно переключить и на сайте: в настройках есть пункт
**«Стиль интерфейса: Android / iPhone»** (выбор хранится в `localStorage`,
ключ `palagram_style`), а также параметры адреса `?style=ios` и `?style=android`.

## Безопасность

- Токен бота и пароль админки храните только в `server/config.php` (в git не попадает).
- Если токен попал в публичный репозиторий или чат — перевыпустите его в @BotFather.
- `server/tgdata/` закройте от внешнего доступа.
- Правила Realtime Database — стартовые, не для продакшена.
