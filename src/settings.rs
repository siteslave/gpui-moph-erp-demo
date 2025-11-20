use gpui::prelude::FluentBuilder;
use gpui::*;

use gpui_component::input::{Input, InputState};
use gpui_component::{Icon, IconName, StyledExt, WindowExt};

use crate::config::AppConfig;
use crate::{ApiConfig, DbConfig};
use gpui_component::ActiveTheme as _;
use sqlx::mysql::MySqlPoolOptions;
use std::time::Duration;

pub struct SettingsPage {
    pub active_tab: usize,
    pub db_config: DbConfig,
    pub api_config: ApiConfig,
    pub temp_ssl: bool,
    // Hospcode 9-digits stored as a string (textbox input in UI)
    pub hospcode_9_digits: String,
    // Input states
    pub input_host: Option<Entity<InputState>>,
    pub input_port: Option<Entity<InputState>>,
    pub input_database: Option<Entity<InputState>>,
    pub input_user: Option<Entity<InputState>>,
    pub input_password: Option<Entity<InputState>>,
    pub input_endpoint: Option<Entity<InputState>>,
    pub input_api_key: Option<Entity<InputState>>,
    pub input_secret_key: Option<Entity<InputState>>,
    pub input_hospcode: Option<Entity<InputState>>,
    pub input_his_provider: Option<Entity<InputState>>,
    // Input for hospcode_9_digits (now a textbox)
    pub input_hospcode_9_digits: Option<Entity<InputState>>,
    // Save state
    pub is_saving: bool,
    pub save_result: Option<Result<(), String>>,
    // Test connection state
    pub is_testing: bool,
    pub test_result: Option<Result<String, String>>,
}

impl SettingsPage {
    pub fn new(db_config: DbConfig, api_config: ApiConfig) -> Self {
        // When creating the settings page, prefer values saved in config.yaml (if present).
        // Load saved configuration from file; if it exists, override provided values.
        let (loaded_db, loaded_api) = match Self::load_from_file() {
            Some((db, api)) => (db, api),
            None => (db_config, api_config),
        };

        // Try to read hospcode_9_digits (now a string) from config.yaml (decrypted) — fall back to empty string when missing.
        let hospcode_9_digits = match crate::config::AppConfig::load_from_file(
            crate::config::AppConfig::default_path(),
        ) {
            Ok(cfg) => cfg.api.hospcode_9_digits,
            Err(_) => String::new(),
        };

        // Use loaded config (or the provided defaults if no saved config)
        Self {
            active_tab: 0,
            db_config: loaded_db.clone(),
            api_config: loaded_api.clone(),
            // initialize temp_ssl from db config so the UI reflects saved SSL setting
            temp_ssl: loaded_db.ssl,
            // initialize hospcode 9-digits flag so UI reflects saved config
            hospcode_9_digits: hospcode_9_digits,
            input_host: None,
            input_port: None,
            input_database: None,
            input_user: None,
            input_password: None,
            input_endpoint: None,
            input_api_key: None,
            input_secret_key: None,
            input_hospcode: None,
            input_his_provider: None,
            input_hospcode_9_digits: None,
            is_saving: false,
            save_result: None,
            is_testing: false,
            test_result: None,
        }
    }

    pub fn initialize_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input_host.is_none() {
            self.input_host =
                Some(cx.new(|cx| InputState::new(window, cx).default_value(&self.db_config.host)));
            self.input_port = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(&self.db_config.port.to_string())
            }));
            self.input_database = Some(
                cx.new(|cx| InputState::new(window, cx).default_value(&self.db_config.database)),
            );
            self.input_user =
                Some(cx.new(|cx| InputState::new(window, cx).default_value(&self.db_config.user)));
            self.input_password = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .default_value(&self.db_config.password)
            }));
            self.input_endpoint =
                Some(cx.new(|cx| {
                    InputState::new(window, cx).default_value(&self.api_config.endpoint)
                }));
            self.input_api_key = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .default_value(&self.api_config.api_key)
            }));
            self.input_secret_key = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .default_value(&self.api_config.secret_key)
            }));
            self.input_hospcode =
                Some(cx.new(|cx| {
                    InputState::new(window, cx).default_value(&self.api_config.hospcode)
                }));
            self.input_his_provider = Some(cx.new(|cx| {
                InputState::new(window, cx).default_value(&self.api_config.his_provider)
            }));
            // Input for hospcode_9_digits (string textbox)
            self.input_hospcode_9_digits = Some(
                cx.new(|cx| InputState::new(window, cx).default_value(&self.hospcode_9_digits)),
            );
        }

        self.temp_ssl = self.db_config.ssl;
    }

    pub fn save_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (DbConfig, ApiConfig) {
        // Set saving state
        // logging removed: "🔄 เริ่มบันทึกการตั้งค่า..."
        self.is_saving = true;
        self.save_result = None;
        cx.notify();
        // Read values from inputs
        if let Some(input) = &self.input_host {
            self.db_config.host = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_port {
            let port_str = input.read(cx).text().to_string();
            if let Ok(port) = port_str.parse::<u16>() {
                self.db_config.port = port;
            }
        }
        if let Some(input) = &self.input_database {
            self.db_config.database = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_user {
            self.db_config.user = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_password {
            self.db_config.password = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_endpoint {
            self.api_config.endpoint = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_api_key {
            self.api_config.api_key = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_secret_key {
            self.api_config.secret_key = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_hospcode {
            self.api_config.hospcode = input.read(cx).text().to_string();
        }
        if let Some(input) = &self.input_his_provider {
            self.api_config.his_provider = input.read(cx).text().to_string();
        }

        // Read hospcode_9_digits (now a textbox) from inputs if present
        if let Some(input) = &self.input_hospcode_9_digits {
            self.hospcode_9_digits = input.read(cx).text().to_string();
        }

        self.db_config.ssl = self.temp_ssl;

        // Save to encrypted config file
        // logging removed: "💾 กำลังบันทึกไฟล์..."
        let save_result = self.save_to_file();

        // Update save state
        self.is_saving = false;
        self.save_result = Some(save_result.clone());

        // logging removed: "📊 ผลการบันทึก: {:?}", save_result

        // Notify UI to refresh
        cx.notify();

        // Show dialog
        // logging removed: "🔔 กำลังแสดง dialog..."
        self.show_save_result_dialog(window, cx);

        (self.db_config.clone(), self.api_config.clone())
    }

    /// Test database connection
    pub fn test_connection_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // logging removed: "🔌 เริ่มทดสอบการเชื่อมต่อฐานข้อมูล..."

        // Set testing state
        self.is_testing = true;
        self.test_result = None;
        cx.notify();

        // Read current values from inputs
        let host = if let Some(input) = &self.input_host {
            input.read(cx).text().to_string()
        } else {
            self.db_config.host.clone()
        };

        let port = if let Some(input) = &self.input_port {
            let port_str = input.read(cx).text().to_string();
            port_str.parse::<u16>().unwrap_or(self.db_config.port)
        } else {
            self.db_config.port
        };

        let database = if let Some(input) = &self.input_database {
            input.read(cx).text().to_string()
        } else {
            self.db_config.database.clone()
        };

        let user = if let Some(input) = &self.input_user {
            input.read(cx).text().to_string()
        } else {
            self.db_config.user.clone()
        };

        let password = if let Some(input) = &self.input_password {
            input.read(cx).text().to_string()
        } else {
            self.db_config.password.clone()
        };

        // Validate required fields
        if host.is_empty() {
            self.is_testing = false;
            self.test_result = Some(Err("Host ไม่สามารถเว้นว่างได้".to_string()));
            self.show_test_result_dialog(window, cx);
            cx.notify();
            return;
        }
        if database.is_empty() {
            self.is_testing = false;
            self.test_result = Some(Err("Database ไม่สามารถเว้นว่างได้".to_string()));
            self.show_test_result_dialog(window, cx);
            cx.notify();
            return;
        }
        if user.is_empty() {
            self.is_testing = false;
            self.test_result = Some(Err("Username ไม่สามารถเว้นว่างได้".to_string()));
            self.show_test_result_dialog(window, cx);
            cx.notify();
            return;
        }

        // Build connection string
        let conn_str = format!(
            "mysql://{}:{}@{}:{}/{}",
            urlencoding::encode(&user),
            urlencoding::encode(&password),
            host,
            port,
            database
        );

        // logging removed: "📡 กำลังเชื่อมต่อไปยัง {}:{}...", host, port

        // Test connection in blocking thread
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(test_mysql_connection(&conn_str));

        // logging removed: "📊 ผลการทดสอบ: {:?}", result

        // Update state
        self.is_testing = false;
        self.test_result = Some(result);

        // Show dialog
        self.show_test_result_dialog(window, cx);

        cx.notify();
    }

    /// Show test result dialog
    fn show_test_result_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // logging removed: "🔍 show_test_result_dialog called"
        if let Some(result) = &self.test_result {
            match result {
                Ok(msg) => {
                    let success_msg = msg.clone();
                    window.open_dialog(cx, move |dialog, _window, cx| {
                        dialog
                            .title("✓ เชื่อมต่อสำเร็จ")
                            .child(
                                div()
                                    .p_4()
                                    .rounded_md()
                                    .bg(cx.theme().success)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                Icon::new(IconName::CircleCheck)
                                                    .size_5()
                                                    .text_color(cx.theme().success_foreground),
                                            )
                                            .child(
                                                div()
                                                    .font_semibold()
                                                    .text_sm()
                                                    .text_color(cx.theme().success_foreground)
                                                    .child("การเชื่อมต่อพร้อมใช้งาน"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            // Removed unsupported .leading_relaxed() for compatibility
                                            // Removed unsupported .whitespace_pre_wrap()
                                            .text_color(cx.theme().success_foreground)
                                            .child(success_msg.clone()),
                                    ),
                            )
                            .alert()
                    });
                }
                Err(msg) => {
                    let error_msg = msg.clone();
                    window.open_dialog(cx, move |dialog, _window, cx| {
                        dialog
                            .title("✗ เชื่อมต่อล้มเหลว")
                            .child(
                                div()
                                    .p_4()
                                    .rounded_md()
                                    .bg(cx.theme().danger)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                Icon::new(IconName::CircleX)
                                                    .size_5()
                                                    .text_color(cx.theme().danger_foreground),
                                            )
                                            .child(
                                                div()
                                                    .font_semibold()
                                                    .text_sm()
                                                    .text_color(cx.theme().danger_foreground)
                                                    .child("เกิดข้อผิดพลาดในการเชื่อมต่อ"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            // Removed unsupported .leading_relaxed() for compatibility
                                            // Removed unsupported .whitespace_pre_wrap()
                                            .text_color(cx.theme().danger_foreground)
                                            .child(error_msg.clone()),
                                    ),
                            )
                            .alert()
                    });
                }
            }
        } else {
            // logging removed: "⚠️ ไม่มี test_result ให้แสดง"
        }
    }

    /// Save configuration to encrypted YAML file
    pub fn save_to_file(&self) -> Result<(), String> {
        let config = AppConfig {
            database: crate::config::DbConfig {
                host: self.db_config.host.clone(),
                port: self.db_config.port,
                database: self.db_config.database.clone(),
                user: self.db_config.user.clone(),
                password: self.db_config.password.clone(),
                ssl: self.db_config.ssl,
            },
            api: crate::config::ApiConfig {
                endpoint: self.api_config.endpoint.clone(),
                api_key: self.api_config.api_key.clone(),
                secret_key: self.api_config.secret_key.clone(),
                hospcode: self.api_config.hospcode.clone(),
                his_provider: self.api_config.his_provider.clone(),
                // persist the 9-digit hospcode setting from the Settings UI
                hospcode_9_digits: self.hospcode_9_digits.clone(),
            },
            version: 1,
        };

        match config.save_to_file(AppConfig::default_path()) {
            Ok(_) => {
                // logging removed: "✓ การตั้งค่าถูกบันทึกลงไฟล์ config.yaml (ข้อมูลสำคัญถูกเข้ารหัสแล้ว)"
                Ok(())
            }
            Err(e) => {
                // logging removed: "✗ เกิดข้อผิดพลาดในการบันทึกการตั้งค่า: {}", e
                Err(format!("ไม่สามารถบันทึกการตั้งค่า: {}", e))
            }
        }
    }

    /// Show save result dialog
    /// Ensure a dialog is always shown (even if `save_result` is None) and notify UI after showing it.
    fn show_save_result_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // logging removed: "🔍 show_save_result_dialog called, save_result: {:?}", self.save_result

        match &self.save_result {
            Some(result) => match result {
                Ok(_) => {
                    // logging removed: "✅ แสดง dialog สำเร็จ"
                    // logging removed: "🔔 Opening save success dialog"
                    window.open_dialog(cx, move |dialog, _window, cx| {
                        dialog
                            .title("✓ บันทึกสำเร็จ")
                            .child(
                                div()
                                    .text_color(cx.theme().foreground)
                                    .child("การตั้งค่าถูกบันทึกเรียบร้อยแล้ว")
                                    .child(
                                        div()
                                            .mt_2()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("ข้อมูลสำคัญได้รับการเข้ารหัสอย่างปลอดภัย"),
                                    ),
                            )
                            .alert()
                    });
                }
                Err(msg) => {
                    // logging removed: "❌ แสดง dialog ข้อผิดพลาด: {}", msg
                    let error_msg = msg.clone();
                    window.open_dialog(cx, move |dialog, _window, cx| {
                        dialog
                            .title("✗ เกิดข้อผิดพลาด")
                            .child(div().text_color(cx.theme().danger).child(error_msg.clone()))
                            .alert()
                    });
                }
            },
            None => {
                // No explicit result available — still show a neutral informational dialog so the user gets feedback.
                // logging removed: "⚠️ ไม่มี save_result ให้แสดง — แสดง dialog แบบทั่วไป"
                // logging removed: "🔔 Opening neutral save dialog (no result)"
                window.open_dialog(cx, move |dialog, _window, cx| {
                    dialog
                        .title("การดำเนินการเสร็จสิ้น")
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child("ไม่มีข้อมูลผลการบันทึก แต่การดำเนินการเสร็จสิ้นแล้ว"),
                        )
                        .alert()
                });
            }
        }

        // Notify UI after showing the dialog so any UI state depending on save_result can refresh.
        cx.notify();
    }

    /// Load settings from config.yaml
    pub fn load_from_file() -> Option<(DbConfig, ApiConfig)> {
        match AppConfig::load_from_file(AppConfig::default_path()) {
            Ok(config) => {
                // logging removed: "✓ โหลดการตั้งค่าจากไฟล์ config.yaml"
                Some((
                    DbConfig {
                        host: config.database.host,
                        port: config.database.port,
                        database: config.database.database,
                        user: config.database.user,
                        password: config.database.password,
                        ssl: config.database.ssl,
                    },
                    ApiConfig {
                        endpoint: config.api.endpoint,
                        api_key: config.api.api_key,
                        secret_key: config.api.secret_key,
                        hospcode: config.api.hospcode,
                        his_provider: config.api.his_provider,
                    },
                ))
            }
            Err(_) => {
                // logging removed: "⚠ ไม่สามารถโหลดการตั้งค่าจากไฟล์ (ใช้ค่าเริ่มต้น)"
                None
            }
        }
    }

    pub fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        // Use theme directly via ActiveTheme
        let theme = cx.theme();

        div()
            .flex()
            .flex_col()
            .gap_6()
            .p_6()
            .flex_1()
            .child(
                // Header
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb_4()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                Icon::new(IconName::Settings)
                                    .size_6()
                                    .text_color(theme.foreground),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child("การตั้งค่า"),
                            ),
                    )
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(theme.primary)
                            .cursor_pointer()
                            .when(!self.is_saving, |this| {
                                this.on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|view, _e, w, cx| {
                                        view.save_settings(w, cx);
                                        cx.notify();
                                    }),
                                )
                            })
                            .when(self.is_saving, |this| this.bg(theme.muted).cursor_default())
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(if self.is_saving {
                                Icon::new(IconName::Loader)
                                    .size_4()
                                    .text_color(theme.primary_foreground)
                            } else {
                                Icon::new(IconName::Check)
                                    .size_4()
                                    .text_color(theme.primary_foreground)
                            })
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(theme.primary_foreground)
                                    .child(if self.is_saving {
                                        "กำลังบันทึก..."
                                    } else {
                                        "บันทึกการตั้งค่า"
                                    }),
                            ),
                    ),
            )
            .child(
                // Tabs
                div()
                    .flex()
                    .gap_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        // Database Tab
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_3()
                            .cursor_pointer()
                            .border_b_2()
                            .border_color(if self.active_tab == 0 {
                                theme.primary
                            } else {
                                gpui::transparent_black()
                            })
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|view, _event, _window, cx| {
                                    view.active_tab = 0;
                                    cx.notify();
                                }),
                            )
                            .child(Icon::new(IconName::Inbox).size_4().text_color(
                                if self.active_tab == 0 {
                                    theme.primary
                                } else {
                                    theme.muted_foreground
                                },
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(if self.active_tab == 0 {
                                        theme.primary
                                    } else {
                                        theme.muted_foreground
                                    })
                                    .child("ฐานข้อมูล"),
                            ),
                    )
                    .child(
                        // API Tab
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_3()
                            .cursor_pointer()
                            .border_b_2()
                            .border_color(if self.active_tab == 1 {
                                theme.primary
                            } else {
                                gpui::transparent_black()
                            })
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|view, _event, _window, cx| {
                                    view.active_tab = 1;
                                    cx.notify();
                                }),
                            )
                            .child(Icon::new(IconName::Globe).size_4().text_color(
                                if self.active_tab == 1 {
                                    theme.primary
                                } else {
                                    theme.muted_foreground
                                },
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(if self.active_tab == 1 {
                                        theme.primary
                                    } else {
                                        theme.muted_foreground
                                    })
                                    .child("API"),
                            ),
                    ),
            )
            .child(
                // Tab Content
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .flex_1()
                    .h_full()
                    .when(self.active_tab == 0, |this| {
                        // Database Tab — wrapped in a card
                        this.child(
                            div()
                                .bg(theme.background)
                                .h_full()
                                .p_4()
                                .rounded_md()
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_4()
                                        .child(
                                            // Row: Host + Port
                                            div()
                                                .flex()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(theme.foreground)
                                                                .child("Host"),
                                                        )
                                                        .child(Input::new(
                                                            &self.input_host.clone().unwrap(),
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
                                                        .w(px(120.0))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(theme.foreground)
                                                                .child("Port"),
                                                        )
                                                        .child(Input::new(
                                                            &self.input_port.clone().unwrap(),
                                                        )),
                                                ),
                                        )
                                        .child(
                                            // Row: Username + Password
                                            div()
                                                .flex()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(theme.foreground)
                                                                .child("Username"),
                                                        )
                                                        .child(Input::new(
                                                            &self.input_user.clone().unwrap(),
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(theme.foreground)
                                                                .child("Password"),
                                                        )
                                                        .child(Input::new(
                                                            &self.input_password.clone().unwrap(),
                                                        )),
                                                ),
                                        )
                                        .child(
                                            // Row: Database
                                            div().flex().gap_3().child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .flex_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(theme.foreground)
                                                            .child("Database"),
                                                    )
                                                    .child(Input::new(
                                                        &self.input_database.clone().unwrap(),
                                                    )),
                                            ),
                                        )
                                        .child(
                                            // Test Connection Button
                                            div()
                                                .mt_4()
                                                .flex()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .px_4()
                                                        .py_2()
                                                        .rounded_md()
                                                        .bg(theme.secondary)
                                                        .cursor_pointer()
                                                        .when(!self.is_testing, |this| {
                                                            this.on_mouse_down(
                                                                gpui::MouseButton::Left,
                                                                cx.listener(|view, _e, w, cx| {
                                                                    view.test_connection_sync(
                                                                        w, cx,
                                                                    );
                                                                }),
                                                            )
                                                        })
                                                        .when(self.is_testing, |this| {
                                                            this.bg(theme.muted).cursor_default()
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(if self.is_testing {
                                                            Icon::new(IconName::Loader)
                                                                .size_4()
                                                                .text_color(
                                                                    theme.secondary_foreground,
                                                                )
                                                        } else {
                                                            Icon::new(IconName::Settings)
                                                                .size_4()
                                                                .text_color(
                                                                    theme.secondary_foreground,
                                                                )
                                                        })
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_medium()
                                                                .text_color(
                                                                    theme.secondary_foreground,
                                                                )
                                                                .child(if self.is_testing {
                                                                    "กำลังทดสอบ..."
                                                                } else {
                                                                    "ทดสอบการเชื่อมต่อ"
                                                                }),
                                                        ),
                                                )
                                                .when_some(
                                                    self.test_result.as_ref(),
                                                    |this, result| {
                                                        this.child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(match result {
                                                                    Ok(_) => Icon::new(
                                                                        IconName::CircleCheck,
                                                                    )
                                                                    .size_4()
                                                                    .text_color(theme.success),
                                                                    Err(_) => {
                                                                        Icon::new(IconName::CircleX)
                                                                            .size_4()
                                                                            .text_color(
                                                                                theme.danger,
                                                                            )
                                                                    }
                                                                })
                                                                .child(
                                                                    div()
                                                                        .text_sm()
                                                                        .text_color(match result {
                                                                            Ok(_) => theme.success,
                                                                            Err(_) => theme.danger,
                                                                        })
                                                                        .child(match result {
                                                                            Ok(_) => "เชื่อมต่อสำเร็จ",
                                                                            Err(_) => {
                                                                                "เชื่อมต่อล้มเหลว"
                                                                            }
                                                                        }),
                                                                ),
                                                        )
                                                    },
                                                ),
                                        ),
                                ),
                        )
                    })
                    .when(self.active_tab == 1, |this| {
                        // API Tab — wrapped in a card
                        this.child(
                            div()
                                .bg(theme.background)
                                .h_full()
                                .p_4()
                                .rounded_md()
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_4()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_medium()
                                                        .text_color(theme.foreground)
                                                        .child("Endpoint"),
                                                )
                                                .child(Input::new(
                                                    &self.input_endpoint.clone().unwrap(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_medium()
                                                        .text_color(theme.foreground)
                                                        .child("API Key"),
                                                )
                                                .child(Input::new(
                                                    &self.input_api_key.clone().unwrap(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_medium()
                                                        .text_color(theme.foreground)
                                                        .child("Secret Key"),
                                                )
                                                .child(Input::new(
                                                    &self.input_secret_key.clone().unwrap(),
                                                )),
                                        )
                                        .child(
                                            // Row: Hospcode + HIS Provider
                                            div()
                                                .flex()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(theme.foreground)
                                                                .child("Hospcode"),
                                                        )
                                                        .child(Input::new(
                                                            &self.input_hospcode.clone().unwrap(),
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(theme.foreground)
                                                                .child("HIS Provider"),
                                                        )
                                                        .child(Input::new(
                                                            &self
                                                                .input_his_provider
                                                                .clone()
                                                                .unwrap(),
                                                        )),
                                                ),
                                        )
                                        // Hospcode 9-digit toggle (API tab)
                                        .child(
                                            div().flex().items_center().gap_2().mt_3().child(
                                                // Replace boolean checkbox with a textbox input for the hospcode_9_digits value.
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .flex_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(theme.foreground)
                                                            .child("Hospcode 9 หลัก (ข้อความ)"),
                                                    )
                                                    .child(Input::new(
                                                        &self
                                                            .input_hospcode_9_digits
                                                            .clone()
                                                            .unwrap(),
                                                    )),
                                            ),
                                        ),
                                ),
                        )
                    }),
            )
    }
}

/// Test MySQL connection
async fn test_mysql_connection(conn_str: &str) -> Result<String, String> {
    match MySqlPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(5))
        .connect(conn_str)
        .await
    {
        Ok(pool) => {
            // Test with a simple query
            match sqlx::query("SELECT 1").fetch_one(&pool).await {
                Ok(_) => {
                    pool.close().await;
                    Ok("เชื่อมต่อฐานข้อมูลสำเร็จ\nสามารถใช้งานได้ปกติ".to_string())
                }
                Err(e) => {
                    pool.close().await;
                    Err(format!("เชื่อมต่อสำเร็จ แต่ไม่สามารถ query ได้: {}", e))
                }
            }
        }
        Err(e) => {
            let error_msg = format!("{}", e);

            // Provide more user-friendly error messages
            if error_msg.contains("Connection refused") || error_msg.contains("connection refused")
            {
                Err("ไม่สามารถเชื่อมต่อได้\nกรุณาตรวจสอบว่า MySQL Server กำลังทำงานอยู่".to_string())
            } else if error_msg.contains("Access denied") || error_msg.contains("access denied") {
                Err("ชื่อผู้ใช้หรือรหัสผ่านไม่ถูกต้อง".to_string())
            } else if error_msg.contains("Unknown database")
                || error_msg.contains("unknown database")
            {
                Err("ไม่พบฐานข้อมูลที่ระบุ".to_string())
            } else if error_msg.contains("timeout") || error_msg.contains("timed out") {
                Err("หมดเวลาในการเชื่อมต่อ\nกรุณาตรวจสอบ Host และ Port".to_string())
            } else {
                Err(format!("เกิดข้อผิดพลาด:\n{}", error_msg))
            }
        }
    }
}
