# Proj3

Консольный Hello World на Rust, который выводит текст **через WinAPI**
(`GetStdHandle` + `WriteConsoleW`), без внешних зависимостей — только `std` из самого Rust.

## Окружение и переносимость

| Компонент | Путь по умолчанию |
|---|---|
| Rust 1.100.0 (`x86_64-pc-windows-gnu`) | `C:\tools\rust` |
| MinGW-w64 GCC 14.2.0 | `C:\tools\MinGW` |

Пути к toolchain можно переопределить (по приоритету):

1. переменные окружения `RUST_HOME` и `MINGW_HOME`;
2. необязательный файл `env.local.bat` рядом с `env.bat` (в `.gitignore`);
3. иначе используются значения по умолчанию из таблицы.

Все пути внутри проекта вычисляются от `%~dp0` — каталога самого bat-файла.
Поэтому проект можно копировать или перемещать целиком, а `build.bat` и
`clear.bat` можно запускать из любого текущего каталога: абсолютных путей
к файлам проекта в скриптах и конфигурации нет.

`env.bat` прописывает toolchain в `PATH` и задаёт линкер для Cargo,
`build.bat` вызывает `env.bat` и выполняет нужную команду.

## Команды

```bat
build.bat            :: debug-сборка (по умолчанию)
build.bat release    :: release-сборка
build.bat run        :: собрать и запустить
build.bat test       :: запустить тесты
build.bat fmt        :: отформатировать исходники
build.bat clippy     :: статические проверки
build.bat clean      :: удалить target
build.bat doctor     :: показать версии и пути инструментов
build.bat help       :: справка
clear.bat            :: удалить всё, кроме исходников и конфигурации
clear.bat /y         :: то же без подтверждения
```

## Результат сборки

```
target\x86_64-pc-windows-gnu\debug\proj3.exe
target\x86_64-pc-windows-gnu\release\proj3.exe
```

## Зависимости

В `Cargo.toml` секция `[dependencies]` пуста. WinAPI вызывается напрямую:

```rust
#[link(name = "kernel32")]
unsafe extern "system" {
    fn WriteConsoleW(/* ... */) -> i32;
}
```

## Как работает вывод

1. `GetStdHandle(STD_OUTPUT_HANDLE)` — получить дескриптор stdout.
2. `WriteConsoleW` — записать UTF-16 строку в консоль.
3. Если stdout перенаправлен (пайп/файл), `WriteConsoleW` не работает —
   используется `WriteFile` с UTF-8.
