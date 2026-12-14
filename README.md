# Palagram (Rust + WASM)

Palagram, переписанный на Rust/Leptos с сохранением оригинального вида.
Сайт собирается в `wasm32-unknown-unknown`, Android-приложение — WebView-обёртка,
APK собирается и подписывается в GitHub Actions.

- Сайт: https://brputktest013-design.github.io/palagram/
- APK: https://github.com/brputktest013-design/palagram/releases/tag/apk-latest
- Бот и админка: **[BOT-ADMIN.md](BOT-ADMIN.md)**

## Что внутри

- `src/` — Leptos-приложение (лента, чаты, профиль, настройки, вход по коду из бота).
- `styles/` — оригинальные стили Palagram.
- `server/tgbot.php` — Telegram-бот: номер, код входа, ник, API для сайта и админки.
- `server/admin.html` — отдельная админ-панель.
- `android/` — Android-приложение со встроенным сайтом (WASM внутри APK).
- `.github/workflows/pages.yml` — сборка и публикация сайта на GitHub Pages.
- `.github/workflows/android.yml` — подписанный APK, `ota.json` и релиз `apk-latest`.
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

## Безопасность

- Токен бота и пароль админки храните только в `server/config.php` (в git не попадает).
- Если токен попал в публичный репозиторий или чат — перевыпустите его в @BotFather.
- `server/tgdata/` закройте от внешнего доступа.
- Правила Realtime Database — стартовые, не для продакшена.
