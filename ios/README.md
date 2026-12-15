# Palagram для iPhone / iPad (iOS)

Нативная WebView-обёртка со встроенным сайтом (WASM, JS, CSS, подарки) и
отдельным стилем интерфейса iPhone. Сборка выходит **без подписи** — это
обычный `Palagram-unsigned.ipa`, который нужно подписать своим Apple ID перед
установкой.

- Готовый IPA: https://github.com/brputktest013-design/palagram/releases/tag/ipa-latest
- Сайт: https://brputktest013-design.github.io/palagram/

## Что внутри

- `Palagram/AppDelegate.swift`, `SceneDelegate.swift` — запуск приложения.
- `Palagram/WebViewController.swift` — `WKWebView`, выбор файлов, камера и
  микрофон, скачивание вложений, JS-диалоги, внешние ссылки.
- `Palagram/LocalServer.swift` — локальный HTTP-сервер на loopback, отдающий
  встроенные файлы из `www` через `http://localhost`. Благодаря безопасному
  origin работают IndexedDB (медиакэш), `fetch` для WASM, камера и микрофон.
  Порт фиксированный (`47820`), чтобы сессия и медиакэш сохранялись между
  запусками; если порт занят, берётся свободный.
- `Palagram/NativeBridge.swift` — запросы к API бота (`tgbot.php`, `api.php`)
  через `URLSession` с запасным адресом `server180.hosting.reg.ru`, а также
  перехват скачивания `data:`/`blob:` файлов (передаются частями).
- `Palagram/WebViewController.swift` — `WKWebView` без переопределения выбора
  файлов: работают штатные «Фото», «Снять фото/видео» и «Файлы»; камера и
  микрофон разрешаются для `localhost` (`requestMediaCapturePermissionFor`).
  Скачанные файлы открываются системным меню «Поделиться».
- `Palagram/Info.plist` — разрешения камеры/микрофона, тёмный интерфейс,
  `localhost` в ATS, ландшафт и портрет.
- `Palagram/Assets.xcassets` — иконка приложения и цвет запуска.
- `project.yml` — проект для [XcodeGen](https://github.com/yonaskolb/XcodeGen).

Стиль iOS включается автоматически на iPhone/iPad и в этом приложении
(по User-Agent `PalagramIOS/...`), а в настройках сайта/приложения есть ручной
переключатель **«Стиль интерфейса: Android / iPhone»** (хранится в
`localStorage` под ключом `palagram_style`, также можно задать `?style=ios`
или `?style=android`).

## Сборка вручную (macOS)

```bash
trunk build --release --public-url ./
rm -rf ios/www
mkdir -p ios/www
cp -R dist/. ios/www/
brew install xcodegen
cd ios
xcodegen generate
xcodebuild \
  -project Palagram.xcodeproj \
  -scheme Palagram \
  -configuration Release \
  -sdk iphoneos \
  -derivedDataPath build \
  CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY="" DEVELOPMENT_TEAM="" \
  -destination 'generic/platform=iOS' \
  build
mkdir -p Payload && cp -R build/Build/Products/Release-iphoneos/Palagram.app Payload/
zip -qry Palagram-unsigned.ipa Payload
```

В GitHub Actions это делает workflow `Palagram IPA (unsigned)` и публикует
`Palagram-unsigned.ipa` в релизе `ipa-latest`.

## Установка без подписи

iOS не устанавливает неподписанные IPA напрямую. Варианты:

1. **AltStore / Sideloadly / Scarlet / Feather** — подписывают IPA вашим
   бесплатным Apple ID (срок 7 дней, затем переподписать).
2. **TrollStore** — установка без подписи на поддерживаемых версиях iOS.
3. **Свой сертификат разработчика** — подписать `Palagram.app` и установить
   через Xcode / Apple Configurator / AltStore.

Данные аккаунта и медиакэш хранятся локально на устройстве (IndexedDB /
`localStorage` внутри WKWebView) и привязаны к bundle id `app.palagram.ios`.

## Разрешения

- Камера и микрофон — фото/видео, кружки и голосовые сообщения.
- Фото/видео/файлы — штатный выбор WKWebView: медиатека, камера или «Файлы».
- Скачанные файлы открываются системным меню «Поделиться» (Сохранить в
  Файлы / Фото / Видео).
