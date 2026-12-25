# Moddeck Setup

Окно установки Moddeck для Windows на чистом Rust, без крейтов. Сейчас это **пустышка**: на диск и в реестр ничего не пишется, прогресс идёт по таймеру.

Экраны: логотип и Install → выбор папки → прогресс (~1:45) со скринкастами с сайта → окно ошибки «Installation failed» на 70%.

Прогресс идёт неравномерно, как настоящий: пауза в начале, затем рывок, и на 70% установка «срывается» с ошибкой (это демо экрана ошибки). «Try again» возвращает к выбору папки.

## Сборка

В Windows (нужен Rust):

    cargo build --release

Из Linux или macOS (нужен mingw-w64):

    rustup target add x86_64-pc-windows-gnu
    cargo build --release --target x86_64-pc-windows-gnu

Готовый файл — `ModdeckSetup.exe` в папке `release` внутри `target`. Нужна 64-битная Windows 10 (1607) или новее.

## Где что менять

| Файл | Что там |
| --- | --- |
| `src/install.rs` | Заглушка: сценарий прогресса, точка срыва `FAIL_AT` и тексты тайминга. Настоящую установку подключать здесь |
| `src/ui.rs` | Экраны, тексты, цвета из `site.css` |
| `src/film.rs`, `src/jpeg.rs` | Плеер скринкастов |
| `src/gfx.rs`, `src/font.rs` | Рисование фигур и шрифта Hanken Grotesk |
| `src/win.rs` | Окно и вызовы Windows |
| `res/` | Иконка, манифест, сведения о версии |

Для установки в Program Files настоящему установщику понадобятся права администратора: в `res/moddeck.manifest` замените `asInvoker` на `requireAdministrator` и пересоберите `moddeck.res.o` (команда в `build.rs`).

## Обновить ассеты с сайта

Нужны Node.js с Playwright и Python с pillow, numpy, fonttools, brotli, uharfbuzz. Для клипа с котом положите рядом с `cat.mp4` копию `cat.webm` (VP9): в Chromium из Playwright нет H.264.

    for c in app 0 1 2 3 4 5 6; do node tools/record.js <сайт> <кадры> $c; done
    python3 tools/pack.py <сайт> <кадры> assets film
    python3 tools/pack.py <сайт> <кадры> assets look
    python3 tools/shapes.py <сайт> src/shapes.rs

Источники графики и лицензии — в `CREDITS.md`, шрифт — SIL OFL (`assets/OFL.txt`).
