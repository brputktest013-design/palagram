# Palagram (Rust + WASM)

Palagram, переписанный на Rust/Leptos с сохранением оригинального вида.
Сайт собирается в `wasm32-unknown-unknown`, Android-приложение — WebView-обёртка,
APK собирается в GitHub Actions.

## Что внутри

- `src/` — Leptos-приложение (лента, чаты, профиль, настройки, вход через бота).
- `styles/` — оригинальные стили Palagram.
- `server/tgbot.php` — Telegram-бот: номер, код входа, ник, API для сайта и админки.
- `server/admin.html` — админ-панель (аккаунты, коды, блокировки, ранги, рассылка).
- `android/` — Android WebView-приложение.
- `.github/workflows/pages.yml` — сборка и публикация сайта на GitHub Pages.
- `.github/workflows/android.yml` — сборка APK и публикация в релизе `apk-latest`.
- `firebase-config.json` — конфиг Firebase (пустой = приложение работает локально).

## Локальный запуск

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.2
cargo install wasm-bindgen-cli --version 0.2.130
trunk serve --open
```

Для PHP-бота:

```bash
cd server
cp config.example.php config.php   # впишите токен бота и пароль админки
php -S 127.0.0.1:8779
```

В приложении адрес API можно задать через `?api=http://127.0.0.1:8779/tgbot.php`
или сохранить в `localStorage` ключ `palagram_api`.

## Firebase (база и синхронизация)

1. Создайте проект на https://console.firebase.google.com.
2. Включите **Firestore Database** (Native mode) и **Authentication → Anonymous**,
   а также **Email/Password** (используется ключ, который выдаёт бот).
3. Project settings → Your apps → Web app → скопируйте `firebaseConfig`.
4. Заполните `firebase-config.json`:

```json
{
  "apiKey": "AIza...",
  "authDomain": "project.firebaseapp.com",
  "projectId": "project",
  "storageBucket": "project.appspot.com",
  "messagingSenderId": "123",
  "appId": "1:123:web:abc",
  "api": "https://ваш-сайт/tgbot.php"
}
```

5. Опубликуйте правила из `firestore.rules` (для прототипа — доступ любому
   вошедшему пользователю). Перед публичным запуском ограничьте запись по `uid`.
6. Запушьте `firebase-config.json` в `main` — GitHub Pages пересоберёт сайт.

После входа по коду бот возвращает ключ Firebase, и приложение синхронизирует
профиль, посты, лайки, закладки и сообщения между устройствами. Без конфига
всё работает локально в `localStorage`.

## Бот и админка

```bash
cd server
cp config.example.php config.php
# token — токен от @BotFather, admin_pass — пароль админки
```

- Откройте `https://ваш-сайт/admin.html`, войдите паролем.
- Нажмите «Включить вебхук» (или «Polling» + cron на `tgbot.php?a=loop`).
- Пользователь открывает бота, получает номер и код, вводит их в Palagram.

`config.php` и `server/tgdata/` не попадают в git.

## APK

После пуша в `main`:

- APK: вкладка **Actions → Palagram APK** или релиз
  `https://github.com/brputktest013-design/palagram/releases/tag/apk-latest`.
- Сайт: `https://brputktest013-design.github.io/palagram/`.

Чтобы APK открывал другой адрес, задайте Gradle-свойство:

```bash
cd android
gradle :app:assembleDebug -PpalagramWebUrl=https://example.com/
```

## Безопасность

- Токен бота и пароль админки храните только в `server/config.php` (в git не попадает).
- Если токен попал в публичный репозиторий или чат — перевыпустите его в @BotFather.
- Правила Firestore из `firestore.rules` — стартовые, не для продакшена.
