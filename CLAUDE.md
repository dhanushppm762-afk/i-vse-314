# И ВСЕ 3,14здец — памятка

Приложение для Mac — чат над Venice AI API. **Полный контекст — в `CONTEXT.md`, прочитай его первым.**

- Пользователь общается по-русски и не программист: отвечай просто, сначала результат.
- Интерфейс — `venice-chat/static/` (общий для приложения и браузерной версии).
- Маршруты `/api/*` есть в двух местах: `venice-chat/macapp/Backend.swift` и `venice-chat/server.py` — меняй оба.
  Папка проекта (`/api/fs/*`) — `macapp/Workspace.swift` и `venice-chat/workspace.py`.
  Папка принадлежит проекту (`project.folder`), не чату; поиск в интернете — инструмент `web_search`.
  Правка архивов — `static/archive-work.js` + `/api/fs/work|put|files|get|drop` (в обоих бэкендах).
- Сборка и `.dmg`: `./venice-chat/macapp/build.sh` (сначала `osascript -e 'quit app "И ВСЕ 3,14здец"'`).
- Самотест: `VENICE_SELFTEST=1 "$HOME/Applications/И ВСЕ 3,14здец.app/Contents/MacOS/VeniceChat"`;
  агент: добавь `VENICE_AGENTTEST="задание"`.
- Обновления: **подними `macapp/VERSION` в PR** — после вливания в main GitHub Actions (`.github/workflows/release.yml`)
  сам соберёт приложение на Mac-сервере и выложит релиз `v<версия>` с zip; приложения у всех обновятся сами.
  Без новой версии релиза не будет. Вручную (запасной путь): `build.sh release`, zip → GitHub Release.
- Не переименовывать bundle id `local.venice.chat`, файл `VeniceChat`, папку данных `VeniceChat`.
- В `venice-chat/.env` — API-ключ владельца; он вшивается в сборку. Не публиковать.
- После тестов удаляй свои тестовые чаты и проекты; говори, сколько стоили запросы к Venice.
