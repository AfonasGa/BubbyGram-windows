# BubbyGram

BubbyGram — основа клиента Telegram для Windows на Rust. Консольная версия хранит локальные черновики по числовому идентификатору чата.

## Запуск

Установите стабильный Rust и выполните `cargo run --locked` из каталога проекта.

## Черновики

```powershell
cargo run --locked -- draft save 123 "Привет!"
cargo run --locked -- draft show 123
cargo run --locked -- draft clear 123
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
