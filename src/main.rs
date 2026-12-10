#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod telegram;

use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};
use std::{env, path::PathBuf, time::Duration};
use telegram::Telegram;

const INK: Color32 = Color32::from_rgb(35, 38, 72);
const ACCENT: Color32 = Color32::from_rgb(80, 68, 153);
const PAPER: Color32 = Color32::from_rgb(246, 245, 255);
const WAIT_PARAMETERS: &str = "authorizationStateWaitTdlibParameters";

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([835.0, 545.0])
            .with_min_inner_size([655.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native(
        "BubbyGram",
        options,
        Box::new(|cc| {
            let mut visuals = egui::Visuals::light();
            visuals.override_text_color = Some(INK);
            visuals.selection.bg_fill = Color32::from_rgb(218, 210, 253);
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(App::new()))
        }),
    )
}

#[derive(Default)]
struct App {
    telegram: Option<Telegram>,
    api_id: String,
    api_hash: String,
    input: String,
    state: String,
    pending: bool,
    status: String,
    profile: Option<(String, i64)>,
}

impl App {
    fn new() -> Self {
        let mut app = Self::default();
        let credentials = env::var("BUBBYGRAM_API_ID")
            .ok()
            .zip(env::var("BUBBYGRAM_API_HASH").ok())
            .or_else(|| {
                Some((
                    option_env!("BUBBYGRAM_API_ID")?.into(),
                    option_env!("BUBBYGRAM_API_HASH")?.into(),
                ))
            });
        if let Some((id, hash)) = credentials {
            app.api_id = id;
            app.api_hash = hash;
        }
        app.try_connect();
        app
    }

    fn try_connect(&mut self) {
        self.status.clear();
        if let Err(error) = self.connect() {
            self.status = error.to_string();
        }
    }

    fn connect(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let exe = env::current_exe()?;
        let library = env::var_os("BUBBYGRAM_TDLIB")
            .map(PathBuf::from)
            .unwrap_or_else(|| exe.with_file_name("tdjson.dll"));
        let telegram = Telegram::open(&library)
            .map_err(|error| format!("Не удалось загрузить {} ({error})", library.display()))?;
        telegram.send(&json!({"@type": "getAuthorizationState"}));
        self.telegram = Some(telegram);
        self.pending = true;
        Ok(())
    }

    fn configure(&self) -> Result<Value, Box<dyn std::error::Error>> {
        let id = self.api_id.trim().parse::<i32>().ok().filter(|id| *id > 0);
        let id = id.ok_or("Введите положительный API ID")?;
        let hash = self.api_hash.trim();
        if hash.len() != 32 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Введите API hash из 32 шестнадцатеричных символов".into());
        }
        let root = env::var_os("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .ok_or("Не найдена папка LOCALAPPDATA")?;
        let database = PathBuf::from(root).join("BubbyGram").join("tdlib");
        std::fs::create_dir_all(&database)?;
        Ok(json!({
            "@type": "setTdlibParameters",
            "@extra": "login",
            "database_directory": database.to_str().ok_or("Некорректный путь к базе TDLib")?,
            "use_message_database": false,
            "api_id": id,
            "api_hash": hash,
            "system_language_code": "ru",
            "device_model": "Windows PC",
            "application_version": env!("CARGO_PKG_VERSION")
        }))
    }

    fn poll(&mut self) {
        for _ in 0..128 {
            let Some(telegram) = &self.telegram else {
                return;
            };
            match telegram.receive() {
                Ok(Some(event)) => self.handle(&event),
                Ok(None) => return,
                Err(error) => {
                    self.pending = false;
                    self.status = format!("Ошибка чтения ответа TDLib: {error}");
                    return;
                }
            }
        }
    }

    fn handle(&mut self, event: &Value) {
        let kind = event["@type"].as_str().unwrap_or_default();
        let state = match kind {
            "updateAuthorizationState" => event["authorization_state"]["@type"].as_str(),
            "error" if matches!(event["@extra"].as_str(), Some("login" | "profile")) => {
                self.pending = false;
                self.status = event["message"]
                    .as_str()
                    .unwrap_or("Ошибка Telegram")
                    .into();
                None
            }
            "user" if event["@extra"] == "profile" => {
                let first = event["first_name"].as_str().unwrap_or_default();
                let last = event["last_name"].as_str().unwrap_or_default();
                if let Some(id) = event["id"].as_i64() {
                    self.profile = Some((format!("{first} {last}").trim().into(), id));
                }
                self.pending = false;
                None
            }
            kind if kind.starts_with("authorizationState") && self.state.is_empty() => Some(kind),
            _ => None,
        };
        let Some(state) = state.filter(|state| *state != self.state) else {
            return;
        };
        self.state = state.into();
        self.input.clear();
        self.status.clear();
        self.pending = false;
        if state == WAIT_PARAMETERS && !self.api_id.is_empty() && !self.api_hash.is_empty() {
            self.try_submit();
        }
        if state == "authorizationStateReady" {
            self.api_hash.clear();
            self.request_profile();
        }
        if state == "authorizationStateClosed" {
            self.telegram = None;
            self.profile = None;
            self.state.clear();
        }
    }

    fn request_profile(&mut self) {
        if let Some(telegram) = &self.telegram {
            telegram.send(&json!({"@type": "getMe", "@extra": "profile"}));
            self.pending = true;
        }
    }

    fn submit(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let value = self.input.trim();
        let request = match self.state.as_str() {
            WAIT_PARAMETERS => self.configure()?,
            "authorizationStateWaitPhoneNumber" => {
                let number = international_number(value)?;
                json!({"@type": "setAuthenticationPhoneNumber", "phone_number": number, "@extra": "login"})
            }
            "authorizationStateWaitCode" if !value.is_empty() => {
                json!({"@type": "checkAuthenticationCode", "code": value, "@extra": "login"})
            }
            "authorizationStateWaitPassword" if !self.input.is_empty() => {
                json!({"@type": "checkAuthenticationPassword", "password": self.input, "@extra": "login"})
            }
            "authorizationStateWaitEmailAddress" if !value.is_empty() => {
                json!({"@type": "setAuthenticationEmailAddress", "email_address": value, "@extra": "login"})
            }
            "authorizationStateWaitEmailCode" if !value.is_empty() => {
                json!({"@type":"checkAuthenticationEmailCode","code":{"@type":"emailAddressAuthenticationCode","code":value},"@extra":"login"})
            }
            _ => return Err("Заполните поле для продолжения".into()),
        };
        if let Some(telegram) = &self.telegram {
            telegram.send(&request);
            self.pending = true;
        }
        Ok(())
    }

    fn try_submit(&mut self) {
        self.status.clear();
        if let Err(error) = self.submit() {
            self.status = error.to_string();
        }
    }

    fn form(&mut self, ui: &mut egui::Ui) {
        if self.telegram.is_none() {
            if action(ui, "Повторить подключение", true) {
                self.try_connect();
            }
            return;
        }
        if self.state == "authorizationStateReady" {
            if let Some((name, id)) = &self.profile {
                ui.label(RichText::new(name).size(27.0).strong());
                ui.label(format!("Telegram ID {id}"));
            } else if action(ui, "Запросить профиль", !self.pending) {
                self.status.clear();
                self.request_profile();
            }
            return;
        }
        let (label, button, secret) = match self.state.as_str() {
            "" => return,
            WAIT_PARAMETERS if self.pending => return,
            WAIT_PARAMETERS => ("", "Подключить", false),
            "authorizationStateWaitPhoneNumber" => {
                ("Номер в международном формате", "Получить код", false)
            }
            "authorizationStateWaitCode" => ("Код входа", "Войти", false),
            "authorizationStateWaitPassword" => ("Пароль двухэтапной проверки", "Войти", true),
            "authorizationStateWaitEmailAddress" => ("Электронная почта", "Получить код", false),
            "authorizationStateWaitEmailCode" => ("Код из письма", "Подтвердить", false),
            _ => {
                ui.label("Завершите этот шаг в официальном приложении Telegram, затем перезапустите BubbyGram.");
                return;
            }
        };
        let enter = ui
            .add_enabled_ui(!self.pending, |ui| {
                if label.is_empty() {
                    ui.label("Для входа нужен настроенный API приложения BubbyGram.");
                    ui.hyperlink_to("Получить API ID и API hash", "https://my.telegram.org");
                    ui.add_space(12.0);
                    ui.label("API ID");
                    ui.add(egui::TextEdit::singleline(&mut self.api_id).desired_width(315.0));
                    ui.add_space(8.0);
                    ui.label("API hash");
                    input(ui, &mut self.api_hash, true)
                } else {
                    ui.label(label);
                    input(ui, &mut self.input, secret)
                }
            })
            .inner;
        ui.add_space(16.0);
        if action(ui, button, !self.pending) || enter {
            self.try_submit();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.telegram.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        egui::SidePanel::left("brand")
            .exact_width(232.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(ACCENT).inner_margin(28))
            .show(ctx, |ui| {
                ui.add_space(36.0);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(105.0, 80.0), egui::Sense::hover());
                let paint = ui.painter();
                paint.circle_filled(
                    rect.left_top() + egui::vec2(66.0, 43.0),
                    30.0,
                    Color32::from_rgb(179, 167, 234),
                );
                paint.circle_filled(
                    rect.left_top() + egui::vec2(35.0, 32.0),
                    29.0,
                    Color32::from_rgb(232, 224, 255),
                );
                ui.add_space(12.0);
                ui.label(
                    RichText::new("BubbyGram")
                        .color(Color32::WHITE)
                        .size(28.0)
                        .strong(),
                );
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAPER).inner_margin(35))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(380.0);
                    ui.add_space(43.0);
                    let heading = if self.state == "authorizationStateReady" {
                        "Ваш аккаунт"
                    } else if self.state == WAIT_PARAMETERS && !self.pending {
                        "Настройка подключения"
                    } else {
                        "Вход в Telegram"
                    };
                    ui.label(RichText::new(heading).size(34.0).strong());
                    ui.add_space(24.0);
                    self.form(ui);
                    if self.pending {
                        ui.add_space(12.0);
                        ui.spinner();
                    }
                    if !self.status.is_empty() {
                        ui.add_space(12.0);
                        ui.colored_label(Color32::from_rgb(154, 43, 74), &self.status);
                    }
                });
            });
    }
}

fn international_number(value: &str) -> Result<String, &'static str> {
    const ERROR: &str = "Введите номер в международном формате, начиная с +";
    let number: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace() && !matches!(ch, '-' | '(' | ')'))
        .collect();
    let digits = number.strip_prefix('+').ok_or(ERROR)?;
    if digits.is_empty()
        || digits.len() > 15
        || digits.starts_with('0')
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(ERROR);
    }
    Ok(number)
}

fn input(ui: &mut egui::Ui, value: &mut String, secret: bool) -> bool {
    let response = ui.add(
        egui::TextEdit::singleline(value)
            .password(secret)
            .desired_width(315.0),
    );
    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
}

fn action(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(ACCENT)
            .min_size(egui::vec2(156.0, 35.0)),
    )
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::international_number;

    #[test]
    fn accepts_formatted_international_numbers() {
        assert_eq!(
            international_number("+1 (202) 555-0123"),
            Ok("+12025550123".into())
        );
    }

    #[test]
    fn rejects_invalid_numbers() {
        for value in ["2025550123", "+", "+01234", "+12x34", "+1234567890123456"] {
            assert!(international_number(value).is_err());
        }
    }
}
