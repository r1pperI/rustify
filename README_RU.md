<p align="center">
  <img src="assets/rustify_logo.png" width="104" alt="Логотип Rustify">
</p>

<h1 align="center">Rustify</h1>

<p align="center">
  <a href="README_UK.md">Українська</a>
  &nbsp;·&nbsp;
  <a href="README.md">English</a>
  &nbsp;·&nbsp;
  <strong>Русский</strong>
</p>

<p align="center">
  <strong>Лёгкий плеер для Spotify на Windows, написанный на Rust. Музыку играет официальный Spotify Soloist.</strong>
</p>

<p align="center">
  <a href="https://github.com/r1pperI/rustify/actions/workflows/test.yml"><img src="https://github.com/r1pperI/rustify/actions/workflows/test.yml/badge.svg?branch=main" alt="Сборка для Windows"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-5A67D8?style=flat-square" alt="Платформа: Windows x64">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/r1pperI/rustify?style=flat-square" alt="Лицензия MIT"></a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="Главная страница и текст песни. Названия на снимке выдуманы" width="100%">
</p>

У Rustify свой интерфейс, и приложение Spotify на ПК ему не нужно. Музыку в фоне загружает и играет [Spotify Soloist](https://developer.spotify.com/documentation/soloist), небольшой плеер Spotify без окна, а Rustify им управляет. Файлы Spotify Rustify не расшифровывает.

Это независимый проект. Spotify его не создавал и не одобрял.

## Что понадобится

- Windows 10 или 11, 64-разрядная.
- **Spotify Premium** для музыки Spotify: ключ Soloist Spotify даёт только аккаунтам с Premium. Без Premium Rustify играет музыкальные файлы с компьютера.
- Телефон или другое устройство с приложением Spotify в той же сети. Он нужен один раз, чтобы подключить Soloist.

## Скачать

Готовые версии лежат в [Releases](https://github.com/r1pperI/rustify/releases).

Если там пока пусто, возьмите свежую сборку: откройте последний успешный запуск в [Actions](https://github.com/r1pperI/rustify/actions/workflows/test.yml) и скачайте **Rustify-windows-x86_64** из раздела **Artifacts**. GitHub попросит войти.

Внутри две программы. **Setup** устанавливает Rustify для вашей учётной записи Windows, второй `.exe` работает без установки. Они не подписаны, поэтому SmartScreen в Windows может показать предупреждение.

## Первый запуск

<p align="center">
  <img src="docs/screenshots/setup-ru.png" alt="Три шага на главной" width="80%">
</p>

Запустите Rustify и войдите в Spotify. На главной появятся три шага:

1. **«Установить».** Rustify скачает Soloist с сервера Spotify и проверит подпись Spotify. Если Soloist у вас уже есть, нажмите **«Выбрать…»** и укажите `soloist.exe`.
2. **«Получить».** Создайте на сайте Spotify [ключ Soloist](https://developer.spotify.com/dashboard/soloist) в своём аккаунте с Premium, скопируйте его и нажмите в Rustify **«Вставить»**. Ключ личный, никому его не передавайте.
3. **Выбор Rustify в приложении Spotify.** Включите песню на телефоне, нажмите значок устройств и выберите **Rustify**. Если Windows спросит про доступ Soloist к сети, разрешите.

Дальше достаточно открывать только Rustify: Soloist он запускает и закрывает сам.

Каждая сборка Soloist работает 90 дней. За 14 дней до конца Rustify сам скачает новую и запустит её, когда музыка не играет.

## Возможности

- Главная, поиск, медиатека, плейлисты, альбомы, исполнители и подкасты
- Очередь, перемешивание, повтор и автовоспроизведение
- Тексты песен из Spotify и LRCLIB с подсветкой по ходу песни
- Музыкальные файлы с компьютера
- Три вида, Windows 11, Spotify и Liquid Glass: выбор при первом запуске и в настройках
- Ползунок громкости с мелким шагом на тихих уровнях
- Мини-плеер, мультимедийные клавиши и управление с гарнитуры
- Видео Canvas и Discord Rich Presence
- Spotify DJ для аккаунтов, где он доступен: реплики можно пропускать по одной или все сразу
- [Spotify Connect](#spotify-connect-бета) для управления другими устройствами
- Украинский, английский, русский, польский, немецкий и испанский языки

<p align="center">
  <img src="docs/screenshots/playlist.png" alt="Плейлист. Названия на снимке выдуманы" width="100%">
</p>

В фоне Rustify рисует 30 кадров в секунду, чтобы меньше нагружать компьютер. В настройках частоту можно снизить ещё.

## Spotify Connect (бета)

Включите **Настройки → Воспроизведение → Spotify Connect (бета)** и войдите на обоих устройствах в один аккаунт Spotify.

- Чтобы управлять Rustify с телефона, выберите **Rustify** в списке устройств Spotify.
- Чтобы управлять другим устройством, включите музыку на нём и пользуйтесь панелью плеера Rustify.
- Чтобы перенести музыку, откройте **«Устройства»** в меню **«…»** на панели плеера и выберите нужное.

Некоторые устройства не дают менять свою громкость. Тогда ползунок неактивен.

## Discord Rich Presence

Откройте приложение Discord на компьютере и включите **Настройки → Discord Rich Presence → Делиться активностью прослушивания**.

Discord покажет название, исполнителя и ход песни. Нажатие на название или обложку общедоступной песни открывает её в Spotify, а кнопка **GitHub** ведёт в этот репозиторий. На паузе таймер скрывается. Кто видит активность, зависит от настроек конфиденциальности Discord.

## Установка, обновление и удаление

- **Setup** ставит программу в `%LOCALAPPDATA%\Programs\Rustify`, если не выбрать другой диск или папку. Портативную копию можно установить через **Настройки → Установить Rustify**.
- **Сам Rustify не обновляется.** Скачайте новую версию и установите поверх старой. Настройки, ключ и вход сохранятся.
- **Чтобы удалить программу,** откройте список установленных приложений Windows. Ваши данные останутся в `%LOCALAPPDATA%\rustify`. Чтобы стереть и вход с ключом, сначала нажмите в настройках Rustify **«Выйти»** и **«Удалить»**.

## Данные и конфиденциальность

- Настройки и сеанс Spotify лежат в `%LOCALAPPDATA%\rustify`.
- Ключ Soloist хранится там же в файле `soloist.key`. Windows шифрует его для вашей учётной записи. В Soloist ключ передаётся через стандартный ввод, а не в командной строке, и в журналы не попадает.
- Soloist хранит свою копию ключа и вход в папке `rustify-data` рядом с `soloist.exe`. Открыть её могут только ваша учётная запись Windows и система.
- Rustify общается с Soloist через соединение, доступное только с этого компьютера.
- О прослушиваниях в Spotify сообщает Soloist, как и приложения самого Spotify.
- В `connect.log` записываются время, события подключения и коды ответов, но не токены, ID устройств и названия песен.

## Ограничения

- В Soloist нет эквалайзера, эффектов, спектра, переходов, выбора качества и громкости выше 100%, поэтому в Rustify они скрыты.
- Скачать музыку Spotify для прослушивания без интернета нельзя.
- В других приложениях Spotify виден играющий трек, но не очередь Rustify.
- **Каталог, поиск и медиатека работают через внутренние интерфейсы Spotify,** а не через публичный Web API. Spotify может изменить или закрыть их в любой момент.
- Видео не поддерживается.

## Сборка из исходников

Нужны Rust и инструменты MSVC с Windows SDK.

```powershell
cargo test --locked --workspace
cargo build --locked --release --workspace
.\scripts\package-windows.ps1
```

Последняя команда создаёт портативную версию и Setup в `dist\windows`. GitHub делает то же самое при каждом push, а тег вида `v0.2.0` публикует версию в Releases.

Файлы сборки для Linux и macOS остались от исходного проекта и здесь не поддерживаются.

## Авторы и лицензия

Rustify – форк [Davidonchik/rustify](https://github.com/Davidonchik/rustify), интерфейс создал автор исходного проекта. Поддержать его можно на [Buy Me a Coffee](https://buymeacoffee.com/Davidonchik). С вопросами об этой версии обращайтесь в [этот репозиторий](https://github.com/r1pperI/rustify), а не к нему.

Код распространяется по лицензии [MIT](LICENSE). Spotify Soloist – программа Spotify со своими условиями. В этот репозиторий и в сборки Rustify она не входит.
