# Rust System Programming

Репозиторий объединяет три экспериментальных проекта на **Rust для системного программирования под Windows** (WinAPI, без стандартной библиотеки где это возможно), а также каталог инструментов сборки (toolchain).

При разработке использовался OpenCode (в основном модель - Deepseek)

- Проекты выстроены по возрастанию сложности:
  **Proj3** (простой exe) → **Proj4** (no_std-DLL, логирование без API) →  **Proj5** (экспортируемый интерфейс + перехват WinAPI + host-DLL + демо).
- Все проекты самодостаточны: у каждого свои скрипты сборки (`build*.bat`, `clear.bat`, `env.bat`) и своё подробное описание.
- Перед сборкой любого проекта нужно настроить toolchain (см. раздел  «Инструменты сборки»).

---

## Инструменты сборки

Каталог **`Build_tools/`** содержит дистрибутивы toolchain (архивы):

| Файл | Содержимое |
|---|---|
| `Build_tools/rust.zip` | Rust toolchain (`x86_64-pc-windows-gnu`) |
| `Build_tools/MinGW.zip` | MinGW-w64 GCC (линкер для Cargo) |

> Внутри каждого проекта пути к toolchain по умолчанию взяты
> (`C:\tools\rust`, `C:\tools\MinGW`), но их можно переопределить переменными
> `RUST_HOME` / `MINGW_HOME` либо файлом `env.local.bat` рядом с `env.bat`.

---

## Сводка по проектам

### Proj3 — консольное приложение на WinAPI

Консольный `Hello World` на Rust, выводит текст **через WinAPI**
(`GetStdHandle` + `WriteConsoleW`), без внешних зависимостей. Собирается как обычный exe (`proj3.exe`) с `std`.

- **Результат:** `target\…\debug|release\proj3.exe`.
- **Команды:** `build.bat [release|run|test|fmt|clippy|clean|doctor|help]`,
  `clear.bat [/y]`.

Подробнее в **`/Proj3/README`**.

### Proj4 — DLL-модуль логирования

DLL на Rust (`no_std`) для логирования: при загрузке создает дополнительный поток и пишет в `C:\tmp\log.txt`. **Пока незкспортируемого API** — логирование запускается при загрузке DLL. Release-DLL импортирует только `KERNEL32.dll` (без UCRT/CRT) — важно для загрузки в ограниченные процессы.

- **Важно:** `no_std`-DLL с `#[no_mangle]` (точка входа `DllMain`), собственный `#[panic_handler]` и CRT-шиммы --nostartfiles` + `--entry DllMain`.
- **Результат:** `bin\proj4.dll` + хосты-примеры (`host_c.exe` / `host_rust.exe`), которые просто загружают DLL (интерфейс вызова функций появляется в Proj5).
- **Команды:** `build.bat [release|test|fmt|clippy|clean|dll|doctor]`,
  `build_host_c.bat`, `build_host_rust.bat`, `clear.bat [/y]`.

Подробнее в **`/Proj4/README`**.

### Proj5 — DLL-перехват WinAPI

Задача: перехват WinAPI-функции (на примере `WinExec`) по методике трамплина,объединённый с логированием Proj4:

- **`proj5.dll`** — движок логирования; развитие Proj4 с добавлением **экспортируемого** интерфейса `GetInterface()` → `ILogger { WriteToLog,
  WriteToLogBuf }`.
- **`proj5_hook.dll`** — механизм перехвата (`SetFunHuuk` / `RestoreFun` /
  `RestoreHuk`), x64-трамплин `mov rax, imm64; jmp rax`.
- **host-DLL** (`host_dll_rust.dll` / `host_dll_c.dll`) — грузит `proj5.dll` + `proj5_hook.dll`, ставит на `WinExec` хук и логирует параметры вызова.
- **демо** (`demo_rust.exe` / `demo_c.exe`) — грузят host-DLL и инициируют вызов `WinExec`.

**Цепочка:** `демо → host-DLL → proj5_hook → proj5.dll`. Ключевые правила:
поиск `proj5.dll`/`proj5_hook.dll` — от каталога **самой host-DLL**; в заменителе порядок `RestoreFun → лог → оригинал → RestoreHuk`; `DETACH` не ждёт фоновый поток (loader-lock). Все DLL — `no_std`, импортируют только `KERNEL32.dll`.

- **Результат:** единый каталог `bin\` (обе host-DLL, оба демо, plus `proj5.dll`,
  `proj5_hook.dll`).
- **Команды:** `build.bat`, `build_hook.bat`, `build_host_dll_c|rust.bat`,
  `build_demo_c|rust.bat` (+ `_out`-варианты с полным выводом), `clear.bat [/y]`.

Подробнее в
[**`/Proj5/README`**](Proj5/README.md) (в т.ч. раздел «Архитектура всего проекта»).

---

## Структура

```
Rust_sys_progr/
├── README.md            <- этот файл
├── Build_tools/         <- toolchain (rust.zip, MinGW.zip)
├── Proj3/               <- консольный Hello World на WinAPI
├── Proj4/               <- no_std-DLL логирования (без экспортируемого API)
└── Proj5/               <- экспорт GetInterface/ILogger + перехват WinAPI + host-DLL + демо
```

Каждый проект можно копировать и собирать независимо (все пути вычисляются от
`%~dp0` самих скриптов). Общая тема — Rust без CRT и работа с WinAPI.