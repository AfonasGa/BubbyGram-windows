# BubbyGram

BubbyGram — клиент Telegram для Windows на Rust. В настольном окне можно войти в существующий аккаунт и загрузить его профиль. Консольная утилита хранит локальные черновики.

## Запуск

1. Скачайте архив **BubbyGram-Windows-x64** из успешного запуска GitHub Actions, распакуйте его и откройте `bubbygram.exe`.
2. Нажмите «Подключить TDLib». Введите API ID и API hash своего приложения из [my.telegram.org](https://my.telegram.org), затем пройдите шаги входа.

Для сборки из исходников нужны стабильный Rust и инструменты MSVC. Выполните `cargo build --locked` и положите DLL из [пакета TDLib](https://www.nuget.org/packages/tdlib.native.win-x64/1.8.67) рядом с `target/debug/bubbygram.exe`. Можно указать альтернативный путь к DLL через `BUBBYGRAM_TDLIB`.

Данные сессии TDLib хранятся в `%LOCALAPPDATA%\BubbyGram\tdlib`. API hash, коды и пароль входа не передаются в аргументах запуска или в журнал приложения.

## Черновики

```powershell
cargo run --locked --bin bubbygram-cli -- draft save 123 "Привет!"
cargo run --locked --bin bubbygram-cli -- draft show 123
cargo run --locked --bin bubbygram-cli -- draft clear 123
```

Черновики хранятся как текст в `%LOCALAPPDATA%\BubbyGram\drafts`. Команды работают локально и не требуют входа в Telegram.

## Проверки

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

GitHub Actions выполняет эти проверки на Windows при отправке изменений и открытии pull request.
