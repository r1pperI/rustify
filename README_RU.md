<p align="center">
  <img src="assets/rustify_logo.png" width="104" alt="Логотип Rustify">
</p>

<h1 align="center">Rustify</h1>

<p align="center">
  <a href="README.md">English</a>
  &nbsp;·&nbsp;
  <strong>Русский</strong>
</p>

<p align="center">
  <strong>Нативный клиент Spotify для Windows на Rust: свой интерфейс Liquid Glass, музыка через официальный Spotify Soloist.</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows-5A67D8?style=flat-square" alt="Платформа: Windows">
  <img src="https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust 2021">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/r1pperI/rustify?style=flat-square" alt="Лицензия MIT"></a>
  <a href="https://buymeacoffee.com/Davidonchik"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-FFDD00?style=flat-square&amp;logo=buymeacoffee&amp;logoColor=black" alt="Buy Me a Coffee"></a>
  <a href="https://t.me/rustify_official"><img src="https://img.shields.io/badge/Telegram-@rustify__official-26A5E4?style=flat-square&amp;logo=telegram&amp;logoColor=white" alt="Telegram: @rustify_official"></a>
</p>

<p align="center">
  <a href="#скачать"><strong>Скачать</strong></a>
  &nbsp;·&nbsp;
  <a href="https://buymeacoffee.com/Davidonchik"><strong>Угостить кофе</strong></a>
  &nbsp;·&nbsp;
  <a href="https://t.me/rustify_official">Telegram</a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="Главный экран Rustify" width="100%">
</p>

Это форк [Davidonchik/rustify](https://github.com/Davidonchik/rustify). Он не расшифровывает файлы Spotify: музыку загружает и играет [Spotify Soloist](https://developer.spotify.com/documentation/soloist), а Rustify им управляет. Rustify не связан со Spotify AB.

## Скачать

Каждый push собирает `Rustify.exe` для Windows x64. Откройте последний запуск в [Actions](https://github.com/r1pperI/rustify/actions/workflows/test.yml) и скачайте `Rustify-windows-x86_64` из раздела **Artifacts** (GitHub попросит войти). Внутри портативный `.exe` и **Setup**. Версии с тегом лежат в [Releases](https://github.com/r1pperI/rustify/releases).

## Настройка Soloist

Нужен Spotify Premium.

1. Запустите Rustify и войдите в Spotify.
2. На главной нажмите **Установить**. Rustify скачает Soloist с сервера Spotify, проверит подпись Spotify и положит его в `%LOCALAPPDATA%\rustify\soloist`. В состав Rustify Soloist не входит. Если он у вас уже есть, нажмите **Выбрать…** и укажите `soloist.exe`.
3. Нажмите **Получить**, создайте [ключ Soloist](https://developer.spotify.com/dashboard/soloist) в своём аккаунте с Premium и скопируйте его.
4. Нажмите **Вставить** в Rustify.
5. Один раз: откройте Spotify на телефоне в той же сети, включите песню, нажмите значок устройств и выберите **Rustify**.

Без Premium Rustify сообщит об этом на главной и будет играть только музыкальные файлы с компьютера.

Каждая сборка Soloist работает 90 дней. За 14 дней до конца срока Rustify сам скачает новую и запустит её, когда музыка не играет. Ключ и вход сохранятся. Свои данные Soloist хранит в папке `rustify-data` рядом с `soloist.exe`.

## Возможности

- вход через OAuth Device Flow;
- главная страница с фильтрами, поиск, медиатека, плейлисты, альбомы, исполнители и подкасты;
- очередь, перемешивание, повтор и автовоспроизведение, без пауз между треками;
- локальные файлы;
- две версии интерфейса, Spotify и Liquid Glass: выбор при первом запуске и в настройках;
- тексты песен из Spotify и LRCLIB с подсветкой по словам, по строкам или заливкой;
- Canvas и Discord Rich Presence со встроенным приложением;
- системные мультимедийные клавиши и управление с гарнитуры;
- Spotify DJ для подходящих аккаунтов Premium: откройте DJ рядом с ползунком громкости, затем введите запрос, выберите подсказку или позвольте DJ выбрать самому. Используйте **Skip speech**, чтобы пропустить одну вставку, или **Auto-skip voice**, чтобы пропускать их все автоматически;
- [Spotify Connect (бета)](#spotify-connect-бета) для двустороннего управления воспроизведением и переключения устройств;
- единственный запущенный экземпляр: повторный запуск Rustify выводит открытое окно на передний план, а переустановка автоматически закрывает его;
- портативный `.exe` и установщик для текущего пользователя.

## Discord Rich Presence

Откройте десктопное приложение Discord и включите **Settings → Discord Rich Presence → Share listening activity** в Rustify. Rustify использует собственное зарегистрированное приложение Discord (`1583970475883626640`) через [настольный RPC Discord](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence#rich-presence-without-authentication). Токен бота или отдельный лаунчер не нужны.

Активность показывает название трека, исполнителя и прогресс воспроизведения. Для публичных треков и эпизодов Spotify нажатие на название или обложку открывает их в Spotify. Кнопка **GitHub** открывает [репозиторий Rustify](https://github.com/Davidonchik/rustify). Discord показывает эту кнопку только другим пользователям. При паузе таймер скрывается, при остановке воспроизведения активность очищается. Кто её видит, зависит от настроек Activity Privacy в Discord.

О прослушиваниях в Spotify сообщает сам Soloist, как и другие приложения Spotify.

## Spotify Connect (бета)

Войдите в один и тот же аккаунт Spotify на обоих устройствах и включите **Settings → Playback → Spotify Connect (beta)** в Rustify.

- Чтобы управлять Rustify с телефона, выберите **Rustify** в списке устройств Spotify.
- Чтобы управлять другим устройством из Rustify, запустите воспроизведение на нём и используйте панель плеера Rustify.
- Чтобы перенести воспроизведение, нажмите **Connect** в панели плеера и выберите устройство.

Удалённое управление громкостью зависит от устройства. Если ползунок неактивен, изменяйте громкость на устройстве, которое воспроизводит музыку.

## Установка в Windows

Запустите портативный `.exe` напрямую или установите Rustify в свой аккаунт Windows через **Setup**.

Откройте **Setup** или выберите **Settings → Install Rustify** в портативной копии. Папка по умолчанию — `%LOCALAPPDATA%\Programs\Rustify`. Нажмите на индикатор свободного места, чтобы выбрать другой диск, или **Browse**, чтобы указать папку. Полоса показывает, сколько места занято. Setup добавляет ярлык в меню «Пуск» и по умолчанию ярлык на рабочем столе. После установки Rustify запускается автоматически. Скачанный установщик можно удалить.

Rustify не проверяет обновления. Переустановка закрывает все открытые окна Rustify перед заменой приложения, а повторный запуск уже открытого Rustify выводит его окно на передний план. Чтобы удалить приложение, откройте **Settings → Apps → Installed apps** в Windows. Удаление сохраняет локальные данные и вход в аккаунт. Если нужно удалить и сохранённую сессию Rustify, сначала выйдите из аккаунта.

## Сборка из исходников

Нужны Rust и инструменты MSVC с Windows SDK.

```sh
cargo build --locked --release --workspace
cargo test --locked --workspace
```

После этого `.\scripts\package-windows.ps1` создаёт портативную версию и Setup в `dist\windows`. Файлы сборки для Linux и macOS остались от исходного проекта и здесь не поддерживаются.

## Поддержка

Rustify — бесплатный независимый проект. Если он вам полезен, поддержите разработку на [Buy Me a Coffee](https://buymeacoffee.com/Davidonchik).

## Сообщество

Обновления и обсуждение: [Telegram — @rustify_official](https://t.me/rustify_official).

## Данные и конфиденциальность

- Настройки и сеанс Spotify лежат в `%LOCALAPPDATA%\rustify`. Там же в файле `soloist.key` хранится ключ Soloist, зашифрованный через Windows DPAPI для вашей учётной записи. В Soloist ключ передаётся через стандартный ввод, а не в командной строке, и в журналы не попадает.
- Soloist хранит свою копию ключа и сеанс в папке `rustify-data`. Открыть её могут только ваша учётная запись Windows и система. Кнопка **Удалить** в настройках стирает обе копии ключа.
- Rustify общается с Soloist через WebSocket, доступный только с этого компьютера.
- Spotify Connect показывает другие ваши устройства и управляет ими. Отключается в разделе «Воспроизведение» настроек.
- В `connect.log` записываются время, события подключения и коды ответов, без токенов, ID устройств и названий песен. При 64 КиБ файл начинается заново.

## Ограничения

- В Soloist нет эквалайзера, эффектов, спектра, переходов, громкости выше 100% и выбора качества, поэтому в Rustify они скрыты.
- В других приложениях Spotify виден играющий трек, но не очередь Rustify.
- Каталог, поиск и медиатека по-прежнему работают через внутренние интерфейсы Spotify, а не через публичный Web API.
- Видео не поддерживается.

## Лицензия и сторонние ресурсы

Код распространяется по лицензии [MIT](LICENSE). Spotify Soloist – программа Spotify со своими условиями, в этот репозиторий она не входит.
