# BubbyGram

BubbyGram — основа клиента Telegram для Windows на Rust. Текущая версия запускается из терминала и выводит версию проекта.

## Запуск

Установите стабильный Rust и выполните `cargo run --locked` из каталога проекта.

## Проверки

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

GitHub Actions выполняет эти проверки на Windows при отправке изменений и открытии pull request.
