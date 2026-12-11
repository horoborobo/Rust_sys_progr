# Proj4

DLL-модуль логирования на Rust, реализованный **только на WinAPI**.
Первая версия **без экспортируемых функций API**: при загрузке DLL запускает
фоновый поток, который пишет лог в `C:\tmp\log.txt`.

Модуль собирается как `#![no_std]`:

- нет внешних крейтов;
- нет Rust `std` и аллокатора Rust;
- нет зависимости от UCRT (`api-ms-win-crt-*`);
- release-DLL импортирует только `KERNEL32.dll`.


## Что делает DLL

| Функция | Назначение | Формат строки |
|---|---|---|
| `WriteToLog(str: *const u16, param: i64)` | дописать сообщение | `<exe> <время> <str>0x<PARAM>` |
| `WriteToLogBuf(ptr: *const c_void, size: u32)` | дописать буфер | `0xXX 0xXX ...` |

Пример содержимого `C:\tmp\log.txt`:

```
powershell.EXE 2026-12-10 15:02:21.762 tick 0x0
0xDE 0xAD 0xBE 0xEF
powershell.EXE 2026-12-10 15:02:24.820 tick 0x1
0xDE 0xAD 0xBE 0xEF
```

Для `WriteToLog` префикс формируется так:

- **имя процесса** — `GetModuleFileNameW(NULL, ...)` возвращает полный путь
  exe-файла, в который загружена DLL; берётся только имя файла
  (`LogonUI.exe`, `powershell.EXE` и т.п.);
- **системное время** — `GetLocalTime` в формате
  `YYYY-MM-DD HH:MM:SS.mmm` (локальное время, миллисекунды).

`WriteToLogBuf` префикс не добавляет — по-прежнему только байты.

- Кодировка файла: **UTF-8**, перевод строки **CRLF**.
- `str` — NUL-терминированная строка UTF-16, конвертируется через
  `WideCharToMultiByte(CP_UTF8, ...)`.
- Каталог `C:\tmp` создаётся автоматически.
- Запись защищена `SRWLOCK`; файл открывается и закрывается на каждую строку,
  чтобы не держать дескриптор при выгрузке процесса.
- Ошибки файла игнорируются: логирование не должно ронять хост-процесс.

## Поток при загрузке

`DllMain(DLL_PROCESS_ATTACH)` создаёт поток через `CreateThread`:

1. сразу пишет пару строк (`WriteToLog` + `WriteToLogBuf`);
2. затем повторяет каждые **3 секунды**;
3. при `DLL_PROCESS_DETACH` выставляется `AtomicBool`-флаг остановки.

Поток не использует загрузчик DLL: только WinAPI и `Sleep`.

## Как убрана зависимость от CRT

| Приём | Где |
|---|---|
| `#![cfg_attr(not(test), no_std)]` | `src/lib.rs` |
| собственный `#[panic_handler]` → `ExitProcess(1)` | `src/lib.rs` |
| собственные `memcpy` / `memmove` / `memset` / `memcmp` / `wcslen` / `strlen` | `src/lib.rs` (`crt_shims`) |
| `-nostartfiles` + `-Wl,--entry,DllMain` для release | `build.rs` |
| `panic = "abort"` в `profile.dev` и `profile.release` | `Cargo.toml` |

Без `-nostartfiles` линкер подключает `DllMainCRTStartup`, который тянет
UCRT. Точка входа PE выставлена прямо на `DllMain`:

```
AddressOfEntryPoint  0000000000001000
DllMain              Export RVA 00001000
```

### Debug и release

Link-аргументы из `build.rs` применяются только к **release**, потому что
`cargo test` линкует std-тестовый harness обычным способом. Поэтому:

- `build.bat release` — чистый WinAPI-артефакт (только `KERNEL32.dll`);
- `build.bat build` — debug-артефакт для отладки, может импортировать UCRT;
- `build.bat test` — тесты форматирования под debug.

Для поставки/интеграции используйте только release-DLL.

## Окружение

| Компонент | Путь по умолчанию |
|---|---|
| Rust 1.100.0 (`x86_64-pc-windows-gnu`) | `C:\tools\rust` |
| MinGW-w64 GCC 14.2.0 | `C:\tools\MinGW` |

Пути можно переопределить переменными `RUST_HOME` / `MINGW_HOME` или файлом
`env.local.bat`. Все пути внутри проекта вычисляются от `%~dp0`.

## Команды

```bat
build.bat            :: debug-сборка
build.bat release    :: release-сборка (артефакт для поставки)
build.bat test       :: unit-тесты форматирования
build.bat fmt        :: форматирование
build.bat clippy     :: статические проверки
build.bat clean      :: удалить target
build.bat dll        :: путь и размер собранной proj4.dll
build.bat doctor     :: версии инструментов
clear.bat /y         :: очистка проекта
```

## Результат сборки

```
target\x86_64-pc-windows-gnu\debug\proj4.dll
target\x86_64-pc-windows-gnu\release\proj4.dll
```

Release-DLL занимает около **6 КБ** и импортирует только `KERNEL32.dll`.

## Проверка

```powershell
$dll = (Resolve-Path "target\x86_64-pc-windows-gnu\release\proj4.dll").Path
Add-Type -Namespace Win32 -Name K -MemberDefinition '[DllImport("kernel32", CharSet=CharSet.Unicode)] public static extern IntPtr LoadLibraryW(string p);'
[Win32.K]::LoadLibraryW($dll) | Out-Null
Start-Sleep -Seconds 4
Get-Content C:\tmp\log.txt -Tail 4
```

Импорты:

```powershell
& 'C:\tools\MinGW\bin\objdump.exe' -p $dll |
  Select-String 'DLL Name:'
# DLL Name: KERNEL32.dll
```

> `WriteToLog` / `WriteToLogBuf` пока не экспортируются — вызывать их извне
> нельзя. Это первая версия; экспорт будет добавлен отдельно.

## Таблица экспорта

Экспортируется только системная точка входа `DllMain` — без неё загрузчик не
вызовет инициализацию DLL. Функции логирования намеренно отсутствуют в таблице
экспорта.

```
Export Address Table -- Ordinal Base 1
[Ordinal/Name Pointer] Table -- Ordinal Base 1
[   0] +base[   1]  0000 DllMain
```
