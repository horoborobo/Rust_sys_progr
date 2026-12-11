# Proj5

DLL-модуль логирования на Rust, реализованный **на WinAPI**, с
**экспортируемым интерфейсом** `GetInterface`.

От Proj4 отличается тем, что модуль теперь **экспортирует** функцию
`PVOID GetInterface()`, возвращающую указатель на структуру `ILogger` с двумя
указателями на функции логирования. Хост-приложения (C и Rust) получают эти
функции по указателям и вызывают их напрямую.

## Экспортируемый интерфейс

```c
PVOID GetInterface(void);

typedef struct ILogger {
    void (*WriteToLog)(const WCHAR *text, LONGLONG param);
    void (*WriteToLogBuf)(const void *buffer, DWORD size);
} ILogger;
```

- `WriteToLog(text, param)` — дописывает в лог строку вида
  `<exe> <время> <text>0x<PARAM>`;
- `WriteToLogBuf(buffer, size)` — дописывает буфер как `0xXX 0xXX ...`;
- `GetInterface()` возвращает адрес статической структуры `ILogger`,
  действующий всё время жизни DLL (аллокация/очистка не требуются).

Интерфейс-структура имеет `#[repr(C)]` и ту же компоновку в C и Rust: на x64 это
два 8-байтных указателя (16 байт).

> `WriteToLog` / `WriteToLogBuf` **не импортируются** напрямую; вызывать их
> можно только через указатели из `GetInterface`.

## Что делает DLL

- При `DLL_PROCESS_ATTACH` запускает фоновый поток (`CreateThread`).
- Поток пишет в `C:\tmp\log.txt` пару строк нормы:
  - `WriteToLog` → `tick 0x<счётчик>`;
  - `WriteToLogBuf` → `0xDE 0xAD 0xBE 0xEF`.
- Повторяет каждые **5 секунд**.
- При `DLL_PROCESS_DETACH` выставляет флаг остановки потока.
- Запись защищена `SRWLOCK`; файл открывается/закрывается на каждую строку;
  ошибки игнорируются (логирование не должно ронять хост-процесс).

Требования к зависимостям такие же, как в Proj4:

- `#![no_std]`;
- нет внешних крейтов;
- нет Rust `std` и аллокатора Rust;
- нет зависимости от UCRT;
- release-DLL импортирует только `KERNEL32.dll`.

## Хосты

Оба хоста делают одно и то же:

1. строят путь `<каталог exe>\proj5.dll`;
2. грузят DLL через `LoadLibraryW`;
3. получают `GetInterface` через `GetProcAddress`;
4. вызывают `WriteToLog` / `WriteToLogBuf` через указатели интерфейса;
5. ждут **Ctrl+C** (петля), пока DllMain держит фоновый поток.

| Хост | Путь исходника | Результат |
|---|---|---|
| C | `src_host_c\main.c` | `bin\host_c.exe` |
| Rust (`no_std`) | `src_host_rust\` | `bin\host_rust.exe` |

## Окружение

| Компонент | Путь по умолчанию |
|---|---|
| Rust 1.100.0 (`x86_64-pc-windows-gnu`) | `C:\tools\rust` |
| MinGW-w64 GCC 14.2.0 | `C:\tools\MinGW` |

Пути можно переопределить переменными `RUST_HOME` / `MINGW_HOME` или файлом
`env.local.bat`. Все пути внутри проекта вычисляются от `%~dp0`.

## Команды

```bat
build.bat            :: debug-сборка DLL
build.bat release    :: release-сборка DLL (артефакт для поставки)
build.bat test       :: unit-тесты (форматирование и layout интерфейса)
build.bat fmt        :: форматирование
build.bat clippy     :: статические проверки
build.bat clean      :: удалить target
build.bat dll        :: путь и размер собранной proj5.dll
build.bat doctor     :: версии инструментов

build_host_c.bat         :: собрать bin\host_c.exe + скопировать proj5.dll
build_host_c.bat release :: то же с оптимизацией
build_host_rust.bat      :: собрать bin\host_rust.exe + скопировать proj5.dll

clear.bat /y        :: очистка проекта
```

Порядок типовой сборки:

```bat
build.bat release          :: release-proj5.dll
build_host_c.bat release   :: bin\host_c.exe + bin\proj5.dll
:: либо:
build_host_rust.bat        :: bin\host_rust.exe + bin\proj5.dll
```

## Результат сборки

```
target\x86_64-pc-windows-gnu\release\proj5.dll
bin\host_c.exe
bin\host_rust.exe
bin\proj5.dll   (копия для хостов)
```

Release-DLL импортирует только `KERNEL32.dll`.

## Проверка

Собрать DLL и хост, затем запустить хост из `bin\` и подождать пару секунд:

```powershell
cd bin
.\host_c.exe          # Ctrl+C для выхода
Get-Content C:\tmp\log.txt -Tail 4
```

Оба хоста ждут Ctrl+C. Записи «hello from C/Rust» и байтовые строки появляются
сразу после загрузки, «tick» — каждые 5 секунд.

Импорты release-DLL:

```powershell
& 'C:\tools\MinGW\bin\objdump.exe' -p bin\proj5.dll |
  Select-String 'DLL Name:'
# DLL Name: KERNEL32.dll
```

Экспорты release-DLL:

```powershell
& 'C:\tools\MinGW\bin\objdump.exe' -p bin\proj5.dll |
  Select-String 'GetInterface|DllMain'
```

## Как убрана зависимость от CRT

| Приём | Где |
|---|---|
| `#![cfg_attr(not(test), no_std)]` | `src/lib.rs` |
| собственный `#[panic_handler]` → `ExitProcess(1)` | `src/lib.rs` |
| собственные `memcpy` / `memmove` / `memset` / `memcmp` / `wcslen` / `strlen` | `src/lib.rs` (`crt_shims`) |
| `-nostartfiles` + `-Wl,--entry,DllMain` для release | `build.rs` |
| `panic = "abort"` в `profile.dev` и `profile.release` | `Cargo.toml` |

`--entry` управляет только точкой входа PE и не удаляет обычные
`#[no_mangle]`-экспорты, поэтому `GetInterface` остаётся в таблице экспорта.

# Модуль перехвата WinAPI: `proj5_hook.dll`

Отдельная DLL в `src_hook\`, реализующая перехват функций по методике трамплин. 

## Экспортируемый ABI

```c
DWORD SetFunHuuk(PVOID OriginalFun, PVOID MyFun); // handle, 0 = error
void  RestoreFun (DWORD handle);                  // восстановить оригинальные байты
void  RestoreHuk (DWORD handle);                  // снова поставить хук
```

## Поток использования

Хост:
1. загружает `proj5_hook.dll` (`LoadLibraryW`). В host-DLL модулях он
   ищется по каталогу **самой host-DLL**; демо ищет host-DLL по каталогу exe;
2. `OriginalFun = GetProcAddress(mod, "WinExec")`;
3. `handle = SetFunHuuk(OriginalFun, MyWinExec)`;
4. в `MyWinExec` (заменитель) при срабатывании:
   ```c
   RestoreFun(handle);      // вернуть оригинальный код
   OriginalFun(args);       // вызвать настоящую функцию
   RestoreHuk(handle);      // снова поставить хук
   ```

## Требования к зависимостям

Строгие, как у основного модуля: `#![no_std]`, без внешних крейтов, без
аллокатора, без UCRT. Release-DLL импортирует только `KERNEL32.dll`.

Что импортирует (проверено `objdump -p`):

```
DLL Name: KERNEL32.dll
```

Экспорты: `DllMain`, `SetFunHuuk`, `RestoreFun`, `RestoreHuk`.

## Хосты

| Хост | Путь | Результат |
|---|---|---|
| C | `src_hook_host_c\main.c` | `bin\src_hook_host_c.exe` |
| Rust | `src_hook_host_rust\` | `bin\src_hook_host_rust.exe` |

Оба перехватывают `WinExec` и демонстрируют: хук → restore → вызов оригинала
→ re-hook.

## Команды

```bat
build_hook.bat           :: собрать proj5_hook.dll
build_hook.bat release   :: release-сборка DLL
build_hook.bat test      :: unit-тесты
build_hook_host_c.bat    :: собрать bin\src_hook_host_c.exe + про прoj5_hook.dll
build_hook_host_rust.bat :: собрать bin\src_hook_host_rust.exe + DLL
```

---

# Host-DLL модули: `host_dll_rust.dll` и `host_dll_c.dll`

Две DLL (Rust и C), которые при загрузке (`DLL_PROCESS_ATTACH`) создают
фоновый поток. Поток:

1. грузит `proj5.dll` и получает `GetInterface` → `ILogger`;
2. грузит `proj5_hook.dll` и получает `SetFunHuuk` / `RestoreFun` / `RestoreHuk`;
3. ставит хук на `WinExec`;
4. в заменителе `my_win_exec` логирует **параметры вызова** через `ILogger`
   (`cmd` байтами через `WriteToLogBuf`, `show` числом через `WriteToLog`),
   вызывает оригинал и заново ставит хук (`RestoreFun` → лог → оригинал →
   `RestoreHuk`);
5. живёт в `Sleep`-цикле до `DLL_PROCESS_DETACH`, где снимает хук (`RestoreFun`)
   и выходит из цикла.

При выгрузке хук снимается **до** `return`: трамплин указывает на `my_win_exec`,
который живёт в выгружаемой DLL, поэтому оставлять его нельзя.

> Важно: `DllMain(DETACH)` **не** ждёт поток через `WaitForSingleObject`.
> DllMain выполняется под loader lock, а завершение потока требует того же
> lock — ожидание привело бы к взаимной блокировке до таймаута. Поток лишь
> `Sleep`-ит в цикле и выходит по флагу сам.

## Зависимости

- Rust: `#![no_std]`, без крейтов, без UCRT; release импортирует только
  `KERNEL32.dll`, экспорт — `DllMain`.
- C: `-nostdlib --entry DllMain -shared`, только `KERNEL32.dll`, экспорт —
  `DllMain`.
- `proj5.dll` и `proj5_hook.dll` загружаются **динамически** (`LoadLibraryW` +
  `GetProcAddress`), не линкуются статически.

## Демо-загрузчики

Отдельные минимальные exe, которые загружают host-DLL, держат её загруженной
несколько секунд (пока фоновый поток ставит хук и логирует), вызывают
`WinExec` для демонстрации и выгружают DLL.

| Демо | Путь | Что грузит | Результат |
|---|---|---|---|
| C | `src_demo_c\main.c` | `host_dll_c.dll` | `bin\demo_c.exe` |
| Rust | `src_demo_rust\` | `host_dll_rust.dll` | `bin\demo_rust.exe` |

Каждое демо грузит только «свою» host-DLL: `proj5_hook` считает адрес уже
занятым после первого хука, поэтому в одном процессе два хоста на один и тот
же `WinExec` не встают.

## Команды

```bat
build_host_dll_rust.bat release :: собрать bin\host_dll_rust.dll
build_host_dll_c.bat    release :: собрать bin\host_dll_c.dll
build_demo_c.bat        release :: собрать bin\demo_c.exe
build_demo_rust.bat             :: собрать bin\demo_rust.exe
```

У каждого скрипта есть `_out`-вариант (`build_host_dll_rust_out.bat` и т.п.),
показывающий полный вывод компилятора/копирования.

## Проверка работы

```
build.bat release                :: proj5.dll
build_hook.bat release           :: proj5_hook.dll
build_host_dll_rust.bat release  :: host_dll_rust.dll
build_host_dll_c.bat release     :: host_dll_c.dll
build_demo_rust.bat              :: demo_rust.exe
build_demo_c.bat release         :: demo_c.exe
build_demo_c.exe                 :: запуск C-демо (~2 c)
build_demo_rust.exe              :: запуск Rust-демо (~2 c)
```

Результат в `C:\tmp\log.txt` — строки с параметрами перехваченного `WinExec`:

```
0x6E 0x6F 0x74 0x65 0x70 0x61 0x64          <- "notepad" (WriteToLogBuf)
demo_c.exe <time> wShow 0xA                 <- флаг show (WriteToLog)
0x6D 0x73 0x70 0x61 0x69 0x6E 0x74          <- "mspaint"
demo_c.exe <time> wShow 0xA
```

---

# Архитектура всего проекта: как модули связаны

Ниже — единая картина Proj5: из каких модулей состоит проект, как данные
проходят по цепочке «демо → host-DLL → proj5_hook → proj5.dll», как это
собирается и какие параметры сборки нужны каждому звену.

## Карта модулей

| Модуль | Исходники | Артефакт | Тип | Роль |
|---|---|---|---|---|
| **`proj5`** | `src\` | `bin\proj5.dll` | Rust `cdylib` | Логирование (`ILogger` + tick) |
| **`proj5_hook`** | `src_hook\` | `src_hook\target\…\proj5_hook.dll` | Rust `cdylib` | Перехват WinAPI (`SetFunHuuk` / `RestoreFun` / `RestoreHuk`) |
| **host-DLL** | `src_host_dll_c\`, `src_host_dll_rust\` | `bin\host_dll_c.dll`, `bin\host_dll_rust.dll` | DLL (C/Rust) | «Оркестратор»: грузит `proj5.dll` и `proj5_hook.dll`, ставит хук, логирует |
| **демо** | `src_demo_c\`, `src_demo_rust\` | `bin\demo_c.exe`, `bin\demo_rust.exe` | exe (C/Rust) | Грузит «свою» host-DLL, держит её и «дёргает» `WinExec` |

Все итоговые артефакты для поставки собираются в одном каталоге `bin\` — это
«точка сборки» проекта.

## Цепочка взаимодействия при одном запуске демо

```
  demo_c.exe (или demo_rust.exe)
      │ 1. LoadLibraryW("host_dll_c.dll")   [по каталогу exe]
      ▼
  host_dll_c.dll ── DLL_PROCESS_ATTACH ── CreateThread(фоновый поток)
      │
      │   поток:
      │     LoadLibraryW("proj5.dll")        [по каталогу САМОЙ host-DLL]
      │         └─ GetInterface() ─► ILogger {WriteToLog, WriteToLogBuf}
      │     LoadLibraryW("proj5_hook.dll")   [по каталогу САМОЙ host-DLL]
      │         └─ GetProcAddress(SetFunHuuk/RestoreFun/RestoreHuk)
      │     GetProcAddress(kernel32,"WinExec")
      │         └─ SetFunHuuk(WinExec, my_win_exec)  (ставит трамплин)
      │
      │  2. демо вызывает WinExec("notepad",0xA) ── попадает в my_win_exec
      ▼
  my_win_exec (заменитель в host-DLL):
      RestoreFun(handle)                     ; снять трамплин (вернуть оригинал)
      логирует параметры через proj5.dll:
          WriteToLogBuf("notepad")  → `0x6E 0x6F …`   (байты cmd)
          WriteToLog("wShow ",0xA)  → строка «wShow 0xA»
      orig_WinExec("notepad",0xA)             ; вызвать настоящую WinExec
      RestoreHuk(handle)                     ; снова надеть трамплин
      return
      │
      │  3. демо Sleep → FreeLibrary(host_dll_c.dll)
      ▼
  host_dll_c.dll ── DLL_PROCESS_DETACH ── ставит STOP, снимает хук (RestoreFun),
                                           не ждёт поток (loader-lock), выход потока
```

## Ключевые правила взаимодействия (проверены в коде)

1. **Поиск зависимостей host-DLL — от каталога самой host-DLL**, не от exe.
   `proj5.dll` и `proj5_hook.dll` резолвятся через
   `GetModuleFileNameW(свой HMODULE, …)`. Демо, наоборот, ищет host-DLL по
   каталогу **exe** (`GetModuleFileNameW(NULL, …)`) — это две разные независимые
   логики.
2. **host-DLL не вызывает перехватываемую функцию сама.** Хук ставится в
   фоновом потоке, но первичный вызов `WinExec` приходит снаружи (от демо).
   host-DLL лишь ставит трамплин и обрабатывает проходящие через него вызовы.
3. **Порядок в заменителе фиксирован:** `RestoreFun` → логировать → вызвать
   оригинал → `RestoreHuk`. `RestoreFun` строго до обращения к оригиналу, чтобы
   не попасть в собственный трамплин (иначе — бесконечная рекурсия).
4. **DETACH не ждёт фон-поток** через `WaitForSingleObject` — это
   loader-lock-дедлок. Поток живёт в `Sleep(100)` и выходит по флагу STOP; хук
   снимается в DETACH до выгрузки (иначе трамплин указывал бы в память уже
   выгруженной DLL).
5. **Один процесс → одна host-DLL на один `WinExec`.** `proj5_hook` считает
   адрес занятым после первого хука, поэтому демо загружает только «свою»
   host-DLL.
6. **`#![no_std]`, без внешних крейтов, без UCRT; release импортирует только
   `KERNEL32.dll`** — у каждого звена.

## Порядок сборки (по уровням зависимостей)

Нижние DLL собираются раньше, потому что верхние звенья грузят их в рантайме
(`LoadLibraryW`), а не статически. Скрипты сами вызывают `env.bat`, который
настраивает `PATH`, `CC` и `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER`.

```bat
:: 1) нижний уровень — DLL, от которых зависят все остальные
build.bat release            :: proj5.dll
build_hook.bat release       :: proj5_hook.dll

:: 2) host-DLL (грузит пункт 1)
build_host_dll_c.bat    release :: host_dll_c.dll
build_host_dll_rust.bat release :: host_dll_rust.dll

:: 3) демо-загрузчики (грузит пункт 2)
build_demo_c.bat    release :: demo_c.exe
build_demo_rust.bat release :: demo_rust.exe
```

Результат — всё в `bin\`: `proj5.dll`, `proj5_hook.dll`,
`host_dll_*.dll`, `demo_*.exe`. Запуск демо (`bin\demo_c.exe`) пишет лог в
`C:\tmp\log.txt` через проходимый `WinExec`.

> `build_hook.bat release` собирает `proj5_hook.dll` в `src_hook\target\…`;
> в `bin\` его кладёт `build_hook_host_c.bat` / `build_hook_host_rust.bat`
> (они копируют `proj5_hook.dll` в `bin\`), а `proj5.dll` попадает в `bin\` из
> `build.bat`. Для конвейера демо достаточно, чтобы в `bin\` лежали и
> `proj5.dll`, и `proj5_hook.dll` рядом с host-DLL и демо.

## Параметры сборки каждого звена

| Модуль | Команда (release) | Ключевые параметры |
|---|---|---|
| `proj5.dll` | `build.bat release` | `cargo build --release --manifest-path src\Cargo.toml`; `--entry DllMain`, `-nostartfiles` (build.rs) |
| `proj5_hook.dll` | `build_hook.bat release` | `cargo build --release --manifest-path src_hook\Cargo.toml`; `crate-type=["cdylib"]` |
| `host_dll_c.dll` | `build_host_dll_c.bat release` | `gcc -O2 -s -nostdlib -Wl,--entry,DllMain -shared … -lkernel32` |
| `host_dll_rust.dll` | `build_host_dll_rust.bat release` | `cargo build --release --manifest-path src_host_dll_rust\Cargo.toml` + копия в `bin\` |
| `demo_c.exe` | `build_demo_c.bat release` | `gcc -O2 -s -nostdlib -Wl,--entry,mainCRTStartup … -lkernel32` |
| `demo_rust.exe` | `build_demo_rust.bat release` | `cargo build --release --manifest-path src_demo_rust\Cargo.toml` + копия в `bin\` |

Профили Rust (одинаковые во всех `Cargo.toml`):

```toml
[profile.release]
opt-level = "s"      ; ориентир на размер
lto       = true     ; межмодульная оптимизация
strip     = true     ; выкинуть символы
panic     = "abort"  ; без unwinding, совместимость с no_std/DLL
```

Все Rust-модули — `#![no_std]`, `crate-type = ["cdylib"]` (у демо — `[[bin]]`),
без внешних крейтов; C-модули — `-nostdlib` с `--entry`.

## `_out`-варианты (полный вывод инструментов)

У каждого скрипта сборки есть парный `_out`-вариант, который **не подавляет**
вывод компилятора/карго (`--verbose` и сырые сообщения компилятора):

| Базовый | `_out` (полный вывод) |
|---|---|
| `build.bat` | `build_out.bat` |
| `build_hook.bat` | `build_hook_out.bat` |
| `build_host_dll_c.bat` | `build_host_dll_c_out.bat` |
| `build_host_dll_rust.bat` | `build_host_dll_rust_out.bat` |
| `build_demo_c.bat` | `build_demo_c_out.bat` |
| `build_demo_rust.bat` | `build_demo_rust_out.bat` |

`build_hook_out.bat` и прочие карго-`_out`-скрипты используют `--verbose`, поэтому
в выводе `release` видна полная команда rustc с параметрами инструментов сборки
(линкер gcc, `--target x86_64-pc-windows-gnu`, `-C link-arg=-nostartfiles`,
`-C link-arg=-Wl,--entry,DllMain`, `-C panic=abort`, `-C lto`).

> Примечание: для `build_hook_host_c.bat` / `build_hook_host_rust.bat` `_out`
> вариантов пока нет; таблица выше покрывает основной конвейер
> (dll → host-dll → demo).

## Очистка

`clear.bat /y` удаляет **только** каталоги `target\` (все вложенные) и временные
файлы (`out_*.txt`, `*.pdb`, `*.stackdump`). Каталог `bin\`, исходники и
конфигурация (`src*`, `Cargo.*`, `*.bat`, `README.md`, `env.*`) **не трогаются**.
Каждый `build_*.bat clean` — точечная очистка одного модуля (свой `target\` и свой
файл в `bin\`, если он его копирует).