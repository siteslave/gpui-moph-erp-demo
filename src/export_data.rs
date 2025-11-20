use chrono::{NaiveDate, Utc};

use gpui::prelude::FluentBuilder;
use gpui::*;

use gpui_component::ActiveTheme as _;
use gpui_component::TitleBar;
use gpui_component::button::*;
use gpui_component::calendar::Date;
use gpui_component::date_picker::{DatePicker, DatePickerEvent, DatePickerState};
use gpui_component::dialog::DialogButtonProps;
use gpui_component::scroll::{Scrollbar, ScrollbarState};
use gpui_component::{Disableable, Icon, IconName, StyledExt, WindowExt};
use serde::{Deserialize, Serialize};
use sqlx::{Column, Row};

use crate::export_results_dialog::ExportResultsDialog;
use crate::settings::SettingsPage;

const EXPORT_IPT_BY_CLINIC_SQL: &str = r#"select :hospcode as hospcode,
:hisprovider as his,
:date as date,
ipt.spclty as cliniccode, clinic.name as clinicname,
CAST(SUM(CASE WHEN ipt.regdate = :date THEN 1 ELSE 0 END) AS SIGNED) AS new_case,
CAST(SUM(CASE WHEN ipt.dchdate = :date THEN 1 ELSE 0 END) AS SIGNED) AS discharge,
CAST(SUM(CASE WHEN ipt.dchstts IN ("08","09") THEN 1 ELSE 0 END) AS SIGNED) AS death,
COUNT(ipt.regdate) AS cases
from ipt
left join ward on ipt.ward=ward.ward
left join spclty as clinic on ipt.spclty=clinic.spclty
where ipt.regdate  <= :date
and (ipt.dchdate is null or ipt.dchdate >= :date)
and ward.ward_active ='Y'
group by ipt.spclty, clinic.name
order by ipt.spclty;"#;

const EXPORT_IPD_BY_WARD_SQL: &str = r#"select :hospcode as hospcode,
:hisprovider as his,
:date as date,
ipt.ward as wardcode,ward.name as wardname,
CAST(SUM(CASE WHEN ipt.regdate = :date THEN 1 ELSE 0 END) AS SIGNED) AS new_case,
CAST(SUM(CASE WHEN ipt.dchdate = :date THEN 1 ELSE 0 END) AS SIGNED) AS discharge,
CAST(SUM(CASE WHEN ipt.dchstts IN ('8', '9') THEN 1 ELSE 0 END) AS SIGNED) AS death,
COUNT(ipt.regdate) AS cases
from ipt
left join ward on ipt.ward=ward.ward
where ipt.regdate  <= :date
and (ipt.dchdate is null or ipt.dchdate >= :date)
and ward.ward_active ='Y'
group by ipt.ward, ward.name
order by ipt.ward;"#;

const EXPORT_OPD_SQL: &str = r#"select :hospcode as hospcode,
:hisprovider as his,
ovst.vstdate as date,
spclty.nhso_code as cliniccode,
spclty.name as clinicname,
CAST(SUM(CASE WHEN an IS NULL or an='' THEN 0 ELSE 1 END) AS SIGNED) AS admit,
count(ovst.vstdate) as cases
from ovst
left join spclty on ovst.spclty =spclty.spclty
where ovst.vstdate=:date
group by ovst.vstdate, spclty.nhso_code
order by spclty.nhso_code;"#;

const EXPORT_WARD_SQL: &str = r#"select :hospcode as hospcode, ward as wardcode,name as wardname,
ward_export_code as std_code,
bedcount as bed_normal,
CASE WHEN ward_active ='Y' THEN 1 ELSE 0 END as isactive
from ward;"#;

/// Structures for MOPH API
#[derive(Debug, Serialize)]
struct MophLoginRequest {
    ip: String,
    #[serde(rename = "apiKey")]
    api_key: String,
    #[serde(rename = "secretKey")]
    secret_key: String,
    hospcode: String,
    #[serde(rename = "sourceApiName")]
    source_api_name: String,
    #[serde(rename = "apiVersion")]
    api_version: String,
    #[serde(rename = "hisProvider")]
    his_provider: String,
}

#[derive(Debug, Deserialize)]
struct MophLoginResponse {
    #[serde(rename = "statusCode")]
    status_code: u16,
    token: String,
    #[allow(dead_code)]
    create: String,
    #[allow(dead_code)]
    expire: String,
}

#[derive(Debug, Serialize)]
struct MophDataRequest {
    ip: String,
    hospcode: String,
    #[serde(rename = "hisProvider")]
    his_provider: String,
    data: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct MophUpdateStatusRequest {
    data: MophUpdateStatusData,
}

#[derive(Debug, Serialize)]
struct MophUpdateStatusData {
    api_date: String,
    server_date: String,
    hospcode: String,
    his: String,
    version: String,
    #[serde(rename = "apiKey")]
    api_key: String,
}

/// Login to MOPH API and get token
fn moph_login(
    endpoint: String,
    api_key: String,
    secret_key: String,
    hospcode: String,
    his_provider: String,
) -> Result<String, String> {
    // Create a Tokio runtime for the blocking call
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Failed to create runtime: {}", e))?;

    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

        let login_url = format!("{}/login/api-key", endpoint.trim_end_matches('/'));

        let request_body = MophLoginRequest {
            ip: "127.0.0.1".to_string(),
            api_key: api_key.clone(),
            secret_key: secret_key.clone(),
            hospcode: hospcode.clone(),
            source_api_name: "HIS-connect".to_string(),
            api_version: "".to_string(),
            his_provider: his_provider.clone(),
        };

        let response = client
            .post(&login_url)
            .json(&request_body)
            .send()
            .await
            .map_err(|e| format!("Login request failed: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Login failed with status {}: {}", status, body));
        }

        let login_response: MophLoginResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse login response: {}", e))?;

        if login_response.status_code != 200 {
            return Err(format!(
                "Login failed with status code: {}",
                login_response.status_code
            ));
        }

        Ok(login_response.token)
    })
}

/// Send data to MOPH API endpoint
fn moph_send_data(
    endpoint: String,
    api_path: String,
    token: String,
    hospcode: String,
    his_provider: String,
    data: Vec<serde_json::Value>,
) -> Result<String, String> {
    // Create a Tokio runtime for the blocking call
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Failed to create runtime: {}", e))?;

    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

        let url = format!(
            "{}/{}",
            endpoint.trim_end_matches('/'),
            api_path.trim_start_matches('/')
        );

        let request_body = MophDataRequest {
            ip: "127.0.0.1".to_string(),
            hospcode: hospcode.clone(),
            his_provider: his_provider.clone(),
            data,
        };

        let response = client
            .post(&url)
            .header("Authorization", format!("Bearer {}", token))
            .json(&request_body)
            .send()
            .await
            .map_err(|e| format!("Send data request failed: {}", e))?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() {
            return Err(format!("Send data failed with status {}: {}", status, body));
        }

        Ok(body)
    })
}

/// Update status to MOPH API after all data has been sent
fn moph_update_status(
    endpoint: String,
    token: String,
    hospcode: String,
    his_provider: String,
    api_key: String,
) -> Result<String, String> {
    // Create a Tokio runtime for the blocking call
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Failed to create runtime: {}", e))?;

    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

        let url = format!(
            "{}/moph-erp/his-connect/update",
            endpoint.trim_end_matches('/')
        );

        // Get current datetime in format "2025-11-20 12:21:00"
        let now =
            chrono::Utc::now().with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).unwrap());
        let datetime_str = now.format("%Y-%m-%d %H:%M:%S").to_string();

        // Get version from Cargo.toml or use a default
        let version = env!("CARGO_PKG_VERSION");

        let request_body = MophUpdateStatusRequest {
            data: MophUpdateStatusData {
                api_date: datetime_str.clone(),
                server_date: datetime_str,
                hospcode: hospcode.clone(),
                his: his_provider.clone(),
                version: "3.8.10".to_string(),
                api_key: api_key.clone(),
            },
        };

        // header source-agent
        let source_agent = format!(
            "HISConnect-{}-{}-{}",
            version,
            hospcode,
            now.timestamp_millis()
        );

        let response = client
            .post(&url)
            .header("Authorization", format!("Bearer {}", token))
            .header(
                "source-agent",
                format!(
                    "HISConnect-{}-{}-{}",
                    version,
                    hospcode,
                    now.timestamp_millis()
                ),
            )
            .header("user-agent", "axios/1.12.2")
            .json(&request_body)
            .send()
            .await
            .map_err(|e| format!("Update status request failed: {}", e))?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() {
            return Err(format!(
                "Update status failed with status {}: {}",
                status, body
            ));
        }

        Ok(body)
    })
}

/// Modified bed export to include :hospcode9 placeholder so we can inject the 9-digit hospcode value.
/// Previously hcode9 was an empty literal; now we substitute :hospcode9 with the value from config.
const EXPORT_BED_SQL: &str = r#"select :hospcode as hospcode, :hospcode as hcode5, :hospcode9 as hcode9,
bedno.bedno,bedno.bedtype,bedtype.name as bedtype_name,
bedno.roomno,
roomno.ward as wardcode,
ward.name as wardname,
bedno.export_code as std_code,
bedno.bed_status_type_id,
status.bed_status_type_name,
CASE WHEN ward.ward_active !='Y' OR status.is_available !='Y' THEN 0 ELSE 1 END as isactive,
CASE
    WHEN LOWER(bedtype.name) LIKE '%พิเศษ%' THEN 'S'
    WHEN LOWER(bedtype.name) LIKE '%icu%' THEN 'ICU'
    WHEN LOWER(bedtype.name) LIKE '%ห้องคลอด%' OR LOWER(bedtype.name) LIKE '%รอคลอด%' THEN 'LR'
    WHEN LOWER(bedtype.name) LIKE '%Home Ward%' THEN 'HW'
    ELSE 'N'
END as bed_type
from bedno
left join roomno on bedno.roomno=roomno.roomno
left join ward on roomno.ward=ward.ward
left join bedtype on bedno.bedtype=bedtype.bedtype
left join bed_status_type as status on bedno.bed_status_type_id=status.bed_status_type_id
order by bedno.bedno;"#;

/// ExportView: provides Dashboard / Export Data UI.
///
/// Layout behavior:
/// - Left sidebar is fixed (non-scrolling) with a fixed width
/// - Right column is flexible and becomes the only scrollable area when content overflows
pub struct ExportView {
    pub state: crate::AppState,
    settings_page: Option<Entity<SettingsPage>>,

    // Export data options
    export_ipd_by_dept: bool, // ข้อมูลผู้ป่วยในแยกตามแผนก
    export_ipd_by_ward: bool, // ข้อมูลผู้ป่วยในแยกตามตึก
    export_opd: bool,         // ข้อมูลผู้ป่วยนอก
    export_ward: bool,        // ข้อมูลตึก
    export_bed: bool,         // ข้อมูลเตียง
    // Scrollbar state for content area
    scrollbar_state: ScrollbarState,
    scroll_handle: ScrollHandle,
    // DatePicker states
    start_date_picker: Option<Entity<DatePickerState>>,
    end_date_picker: Option<Entity<DatePickerState>>,
    // Selected dates for Thai formatting display
    start_date_selected: Option<NaiveDate>,
    end_date_selected: Option<NaiveDate>,
}

impl ExportView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            state: crate::AppState::default(),
            settings_page: None,

            // Default: select all export options
            export_ipd_by_dept: true,
            export_ipd_by_ward: true,
            export_opd: true,
            export_ward: true,
            export_bed: true,
            scrollbar_state: ScrollbarState::default(),
            scroll_handle: ScrollHandle::new(),
            start_date_picker: None,
            end_date_picker: None,
            start_date_selected: None,
            end_date_selected: None,
        }
    }

    fn _mysql_conn_str(&self) -> String {
        let ssl_mode = if self.state.db_config.ssl {
            "REQUIRED"
        } else {
            "DISABLED"
        };
        format!(
            "mysql://{}:{}@{}:{}/{}?ssl-mode={}",
            self.state.db_config.user,
            self.state.db_config.password,
            self.state.db_config.host,
            self.state.db_config.port,
            self.state.db_config.database,
            ssl_mode
        )
    }

    fn initialize_settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_page.is_none() {
            let settings =
                SettingsPage::new(self.state.db_config.clone(), self.state.api_config.clone());
            self.settings_page = Some(cx.new(|_cx| settings));
        }

        if let Some(settings) = &self.settings_page {
            settings.update(cx, |settings, cx| {
                settings.initialize_inputs(window, cx);
            });
        }
    }

    fn initialize_date_pickers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.start_date_picker.is_none() {
            let start_picker = cx.new(|cx| {
                // Create a custom date picker with Thai formatting
                let mut state = DatePickerState::new(window, cx);
                // Use a custom format that will be displayed
                // Note: The underlying format is still Gregorian, but we'll handle display
                state = state.date_format("%d/%m/%Y");
                state
            });

            // Subscribe to date change events for start date
            cx.subscribe(&start_picker, |view, _picker, event, cx| {
                let DatePickerEvent::Change(date) = event;
                match date {
                    Date::Single(Some(selected_date)) => {
                        view.start_date_selected = Some(*selected_date);
                        cx.notify();
                    }
                    _ => {
                        view.start_date_selected = None;
                        cx.notify();
                    }
                }
            })
            .detach();

            self.start_date_picker = Some(start_picker);
        }

        if self.end_date_picker.is_none() {
            let end_picker = cx.new(|cx| {
                let mut state = DatePickerState::new(window, cx);
                state = state.date_format("%d/%m/%Y");
                state
            });

            // Subscribe to date change events for end date
            cx.subscribe(&end_picker, |view, _picker, event, cx| {
                let DatePickerEvent::Change(date) = event;
                match date {
                    Date::Single(Some(selected_date)) => {
                        view.end_date_selected = Some(*selected_date);
                        cx.notify();
                    }
                    _ => {
                        view.end_date_selected = None;
                        cx.notify();
                    }
                }
            })
            .detach();

            self.end_date_picker = Some(end_picker);
        }
    }

    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use urlencoding::encode;

        // set connecting state
        self.state.connection_status = crate::ConnectionStatus::Connecting;
        cx.notify();

        // Prepare defaults from current state
        let mut host = self.state.db_config.host.clone();
        let mut port = self.state.db_config.port;
        let mut database = self.state.db_config.database.clone();
        let mut user = self.state.db_config.user.clone();
        let mut password = self.state.db_config.password.clone();

        // 1) First, attempt to load configuration from config.yaml and use it as the base.
        match crate::config::AppConfig::load_from_file(crate::config::AppConfig::default_path()) {
            Ok(cfg) => {
                host = cfg.database.host;
                port = cfg.database.port;
                database = cfg.database.database;
                user = cfg.database.user;
                password = cfg.database.password;
            }
            Err(_e) => {}
        }

        // 2) Then, if the Settings page is present and input fields have values, allow them to override
        // the values loaded from the config file. This respects the requirement to load config.yaml
        // before using UI/state values.
        if let Some(settings_ent) = &self.settings_page {
            let read_vals = settings_ent.update(cx, |settings, cx| {
                let host_in = if let Some(input) = &settings.input_host {
                    input.read(cx).text().to_string()
                } else {
                    String::new()
                };
                let port_in = if let Some(input) = &settings.input_port {
                    input
                        .read(cx)
                        .text()
                        .to_string()
                        .parse::<u16>()
                        .unwrap_or(0)
                } else {
                    0
                };
                let database_in = if let Some(input) = &settings.input_database {
                    input.read(cx).text().to_string()
                } else {
                    String::new()
                };
                let user_in = if let Some(input) = &settings.input_user {
                    input.read(cx).text().to_string()
                } else {
                    String::new()
                };
                let password_in = if let Some(input) = &settings.input_password {
                    input.read(cx).text().to_string()
                } else {
                    String::new()
                };

                (host_in, port_in, database_in, user_in, password_in)
            });

            // Apply overrides only when inputs are non-empty / valid
            if !read_vals.0.is_empty() {
                host = read_vals.0;
            }
            if read_vals.1 != 0 {
                port = read_vals.1;
            }
            if !read_vals.2.is_empty() {
                database = read_vals.2;
            }
            if !read_vals.3.is_empty() {
                user = read_vals.3;
            }
            if !read_vals.4.is_empty() {
                password = read_vals.4;
            }
        }

        // Validate required fields
        if host.is_empty() {
            self.state.connection_status =
                crate::ConnectionStatus::Error("Host cannot be empty".to_string());
            let msg = "Host ไม่สามารถเว้นว่างได้".to_string();
            window.open_dialog(cx, move |dialog, _, cx| {
                dialog
                    .title("✗ เชื่อมต่อล้มเหลว")
                    .child(div().text_color(cx.theme().danger).child(msg.clone()))
                    .alert()
            });
            cx.notify();
            return;
        }
        if database.is_empty() {
            self.state.connection_status =
                crate::ConnectionStatus::Error("Database cannot be empty".to_string());
            let msg = "Database ไม่สามารถเว้นว่างได้".to_string();
            window.open_dialog(cx, move |dialog, _, cx| {
                dialog
                    .title("✗ เชื่อมต่อล้มเหลว")
                    .child(div().text_color(cx.theme().danger).child(msg.clone()))
                    .alert()
            });
            cx.notify();
            return;
        }
        if user.is_empty() {
            self.state.connection_status =
                crate::ConnectionStatus::Error("Username cannot be empty".to_string());
            let msg = "Username ไม่สามารถเว้นว่างได้".to_string();
            window.open_dialog(cx, move |dialog, _, cx| {
                dialog
                    .title("✗ เชื่อมต่อล้มเหลว")
                    .child(div().text_color(cx.theme().danger).child(msg.clone()))
                    .alert()
            });
            cx.notify();
            return;
        }

        // Build the connection string (url-encode user/password)
        let conn_str = format!(
            "mysql://{}:{}@{}:{}/{}",
            encode(&user),
            encode(&password),
            host,
            port,
            database
        );

        // Load API endpoint to test — prefer config.yaml then UI/state
        let mut api_endpoint = self.state.api_config.endpoint.clone();
        if let Ok(cfg) =
            crate::config::AppConfig::load_from_file(crate::config::AppConfig::default_path())
        {
            if !cfg.api.endpoint.is_empty() {
                api_endpoint = cfg.api.endpoint;
            }
        } else if let Some(settings_ent) = &self.settings_page {
            let ep = settings_ent.update(cx, |settings, _cx| settings.api_config.endpoint.clone());
            if !ep.is_empty() {
                api_endpoint = ep;
            }
        }

        // Run both MySQL and HTTP tests in a blocking runtime
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (mysql_result, api_result) = {
            let conn = conn_str.clone();
            let endpoint = api_endpoint.clone();
            rt.block_on(async move {
                use sqlx::Row;
                use sqlx::mysql::MySqlPoolOptions;

                // MySQL version check
                let mysql_version_res: Result<String, String> = match MySqlPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(5))
                    .connect(&conn)
                    .await
                {
                    Ok(pool) => {
                        // Fetch one row first, then attempt to read the version column by name or index.
                        let v_res = sqlx::query("SELECT VERSION() as v").fetch_one(&pool).await;
                        let v = match v_res {
                            Ok(row) => {
                                match row
                                    .try_get::<String, &str>("v")
                                    .or_else(|_| row.try_get::<String, usize>(0))
                                {
                                    Ok(s) => Ok(s),
                                    Err(e) => Err(format!("Failed to read version column: {}", e)),
                                }
                            }
                            Err(e) => Err(format!("Query failed: {}", e)),
                        };
                        pool.close().await;
                        match v {
                            Ok(s) => Ok(s),
                            Err(e) => Err(e),
                        }
                    }
                    Err(e) => Err(format!("Failed to connect: {}", e)),
                };

                // API endpoint check (HTTP GET)
                let api_res: Result<u16, String> =
                    match reqwest::Client::new().get(&endpoint).send().await {
                        Ok(resp) => {
                            let status = resp.status().as_u16();
                            Ok(status)
                        }
                        Err(e) => Err(format!("HTTP request failed: {}", e)),
                    };

                (mysql_version_res, api_res)
            })
        };

        // Build dialog message combining both results
        let mut dialog_lines: Vec<String> = Vec::new();

        match &mysql_result {
            Ok(v) => {
                dialog_lines.push(format!("MySQL version: {}", v));
            }
            Err(e) => {
                dialog_lines.push(format!("MySQL check failed: {}", e));
            }
        }

        match &api_result {
            Ok(status_ref) => {
                let status = *status_ref;
                if status == 200 {
                    dialog_lines
                        .push(format!("API endpoint ({}) reachable: Online", api_endpoint,));
                } else {
                    dialog_lines.push(format!(
                        "API endpoint ({}) returned HTTP {}",
                        api_endpoint, status
                    ));
                }
            }
            Err(e) => {
                dialog_lines.push(format!("API check failed: {}", e));
            }
        }

        // Decide overall connection status
        if mysql_result.is_ok() && api_result.as_ref().map(|s| *s == 200).unwrap_or(false) {
            self.state.connection_status = crate::ConnectionStatus::Ok;
        } else {
            self.state.connection_status =
                crate::ConnectionStatus::Error("One or more checks failed".to_string());
        }

        let message = dialog_lines.join("\n");

        // Show combined dialog
        let dlg_msg = message.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            dialog
                .title("ผลการทดสอบการเชื่อมต่อ")
                .child(
                    div()
                        .text_color(cx.theme().foreground)
                        .child(dlg_msg.clone()),
                )
                .alert()
        });

        cx.notify();
    }

    /// Check if at least one export option is selected
    fn has_selected_options(&self) -> bool {
        self.export_ipd_by_dept
            || self.export_ipd_by_ward
            || self.export_opd
            || self.export_ward
            || self.export_bed
    }

    /// Count how many export options are selected
    fn selected_options_count(&self) -> usize {
        let mut count = 0;
        if self.export_ipd_by_dept {
            count += 1;
        }
        if self.export_ipd_by_ward {
            count += 1;
        }
        if self.export_opd {
            count += 1;
        }
        if self.export_ward {
            count += 1;
        }
        if self.export_bed {
            count += 1;
        }
        count
    }

    fn start_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Check if at least one option is selected
        if !self.has_selected_options() {
            // In a real app, you'd show a toast/notification
            // For now, just return without starting
            return;
        }

        // Determine whether any selected exports require dates (IPD/IPT/OPD).
        // Ward and Bed exports do not require a date and should run even if no date is selected.
        let needs_dates = self.export_ipd_by_dept || self.export_ipd_by_ward || self.export_opd;

        // Build single date list only if needed. If no date-dependent export is selected,
        // produce an empty vector and continue (ward/bed will be processed once).
        let dates: Vec<NaiveDate> = if needs_dates {
            // Require date when date-dependent exports are selected
            let date = match self.start_date_selected {
                Some(d) => d,
                None => {
                    return;
                }
            };

            // Use single date
            vec![date]
        } else {
            // No date-dependent exports selected; no dates required
            Vec::new()
        };

        // Get hospcode, hisprovider and hospcode_9_digits (prefer config.yaml values first,
        // then Settings UI inputs, then in-memory state).
        let mut hospcode = self.state.api_config.hospcode.clone();
        let mut hisprovider = self.state.api_config.his_provider.clone();
        let mut hospcode9 = String::new(); // default empty string

        // Try to load decrypted config from config.yaml and use its API values when available.
        match crate::config::AppConfig::load_from_file(crate::config::AppConfig::default_path()) {
            Ok(cfg) => {
                if !cfg.api.hospcode.is_empty() {
                    hospcode = cfg.api.hospcode;
                }
                if !cfg.api.his_provider.is_empty() {
                    hisprovider = cfg.api.his_provider;
                }
                if !cfg.api.hospcode_9_digits.is_empty() {
                    hospcode9 = cfg.api.hospcode_9_digits;
                }
            }
            Err(_e) => {
                // If config file not available, allow Settings page inputs to override state values
                if let Some(settings_ent) = &self.settings_page {
                    let vals = settings_ent.update(cx, |settings, _cx| {
                        (
                            settings.api_config.hospcode.clone(),
                            settings.api_config.his_provider.clone(),
                            // settings may store hospcode_9_digits either in api_config or top-level field
                            // prefer top-level 'hospcode_9_digits' (textbox) when available
                            settings.hospcode_9_digits.clone(),
                        )
                    });
                    if !vals.0.is_empty() {
                        hospcode = vals.0;
                    }
                    if !vals.1.is_empty() {
                        hisprovider = vals.1;
                    }
                    if !vals.2.is_empty() {
                        hospcode9 = vals.2;
                    }
                }
            }
        }

        // Build DB connection values (prefer config.yaml -> Settings UI -> in-memory state)
        let mut db_host = self.state.db_config.host.clone();
        let mut db_port = self.state.db_config.port;
        let mut db_database = self.state.db_config.database.clone();
        let mut db_user = self.state.db_config.user.clone();
        let mut db_password = self.state.db_config.password.clone();

        // override from config.yaml if present
        if let Ok(cfg) =
            crate::config::AppConfig::load_from_file(crate::config::AppConfig::default_path())
        {
            db_host = cfg.database.host;
            db_port = cfg.database.port;
            db_database = cfg.database.database;
            db_user = cfg.database.user;
            db_password = cfg.database.password;
        }

        // allow settings page to override
        if let Some(settings_ent) = &self.settings_page {
            let db_vals = settings_ent.update(cx, |settings, cx| {
                let host_in = if let Some(i) = &settings.input_host {
                    i.read(cx).text().to_string()
                } else {
                    String::new()
                };
                let port_in = if let Some(i) = &settings.input_port {
                    i.read(cx).text().to_string().parse::<u16>().unwrap_or(0)
                } else {
                    0
                };
                let database_in = if let Some(i) = &settings.input_database {
                    i.read(cx).text().to_string()
                } else {
                    String::new()
                };
                let user_in = if let Some(i) = &settings.input_user {
                    i.read(cx).text().to_string()
                } else {
                    String::new()
                };
                let password_in = if let Some(i) = &settings.input_password {
                    i.read(cx).text().to_string()
                } else {
                    String::new()
                };
                (host_in, port_in, database_in, user_in, password_in)
            });

            if !db_vals.0.is_empty() {
                db_host = db_vals.0;
            }
            if db_vals.1 != 0 {
                db_port = db_vals.1;
            }
            if !db_vals.2.is_empty() {
                db_database = db_vals.2;
            }
            if !db_vals.3.is_empty() {
                db_user = db_vals.3;
            }
            if !db_vals.4.is_empty() {
                db_password = db_vals.4;
            }
        }

        // Validate DB required fields
        if db_host.is_empty() || db_database.is_empty() || db_user.is_empty() {
            return;
        }

        // Build connection string (url-encode user/password)
        let conn_str = format!(
            "mysql://{}:{}@{}:{}/{}",
            urlencoding::encode(&db_user),
            urlencoding::encode(&db_password),
            db_host,
            db_port,
            db_database
        );

        // --------------------------------------------------------------------
        // Preflight connectivity check: verify database and API reachability
        // BEFORE performing any export queries. Abort early with a Thai dialog
        // if either check fails so the user understands the problem.
        // --------------------------------------------------------------------
        // Resolve API endpoint (prefer config.yaml, then settings, then in-memory state).
        let mut api_endpoint = self.state.api_config.endpoint.clone();
        if let Ok(cfg) =
            crate::config::AppConfig::load_from_file(crate::config::AppConfig::default_path())
        {
            if !cfg.api.endpoint.is_empty() {
                api_endpoint = cfg.api.endpoint;
            }
        }
        if let Some(settings_ent) = &self.settings_page {
            let ep = settings_ent.update(cx, |settings, cx| {
                if let Some(input) = &settings.input_endpoint {
                    input.read(cx).text().to_string()
                } else {
                    settings.api_config.endpoint.clone()
                }
            });
            if !ep.is_empty() {
                api_endpoint = ep;
            }
        }

        let rt = tokio::runtime::Runtime::new().unwrap();
        // Clone connection string and api_endpoint for async move without consuming original.
        let conn_str_clone = conn_str.clone();
        let api_endpoint_clone = api_endpoint.clone();
        let (db_ok, db_err, api_ok, api_err) = rt.block_on(async move {
            use sqlx::mysql::MySqlPoolOptions;
            // Database check
            let (db_ok, db_err) = match MySqlPoolOptions::new()
                .max_connections(1)
                .acquire_timeout(std::time::Duration::from_secs(5))
                .connect(&conn_str_clone)
                .await
            {
                Ok(pool) => {
                    let q_res = sqlx::query("SELECT 1").fetch_one(&pool).await;
                    pool.close().await;
                    match q_res {
                        Ok(_) => (true, None),
                        Err(e) => (false, Some(format!("Query failed: {}", e))),
                    }
                }
                Err(e) => (false, Some(format!("Failed to connect: {}", e))),
            };

            // API check
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build();
            let (api_ok, api_err) = match client {
                Ok(c) => match c.get(&api_endpoint_clone).send().await {
                    Ok(resp) => {
                        if resp.status().as_u16() == 200 {
                            (true, None)
                        } else {
                            (false, Some(format!("HTTP {}", resp.status().as_u16())))
                        }
                    }
                    Err(e) => (false, Some(format!("Request failed: {}", e))),
                },
                Err(e) => (false, Some(format!("Client build failed: {}", e))),
            };

            (db_ok, db_err, api_ok, api_err)
        });

        if !db_ok || !api_ok {
            let mut lines: Vec<String> = Vec::new();
            if db_ok {
                lines.push("ฐานข้อมูล: เชื่อมต่อสำเร็จ".to_string());
            } else {
                lines.push(format!("ฐานข้อมูล: ล้มเหลว - {}", db_err.unwrap_or_default()));
            }
            if api_ok {
                lines.push("API: เชื่อมต่อสำเร็จ (HTTP 200)".to_string());
            } else {
                lines.push(format!("API: ล้มเหลว - {}", api_err.unwrap_or_default()));
            }
            let msg = lines.join("\n");
            let dlg_msg = msg.clone();
            self.state.export_status =
                crate::ExportStatus::Error("การตรวจสอบการเชื่อมต่อก่อนส่งออกล้มเหลว".to_string());
            self.state.progress = 0.0;
            window.open_dialog(cx, move |dialog, _, cx| {
                dialog
                    .title("✗ การตรวจสอบก่อนส่งออกล้มเหลว")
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
                                            .child("การเชื่อมต่อล้มเหลว"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().danger_foreground)
                                    .child(dlg_msg.clone()),
                            ),
                    )
                    .alert()
            });
            return;
        }
        // Use embedded SQL template constants.
        // Each entry is (key, template, date_dependent)
        let mut templates: Vec<(&str, &str, bool)> = Vec::new(); // (key, template, date_dependent)
        if self.export_ipd_by_dept {
            templates.push(("ipt_by_clinic", EXPORT_IPT_BY_CLINIC_SQL, true));
        }
        if self.export_ipd_by_ward {
            templates.push(("ipd_by_ward", EXPORT_IPD_BY_WARD_SQL, true));
        }
        if self.export_opd {
            templates.push(("opd", EXPORT_OPD_SQL, true));
        }
        if self.export_ward {
            templates.push(("ward", EXPORT_WARD_SQL, false));
        }
        if self.export_bed {
            templates.push(("bed", EXPORT_BED_SQL, false));
        }

        // Initialize progress state
        self.state.export_status = crate::ExportStatus::Running;
        self.state.progress = 0.0;
        self.state.started_at = Some(Utc::now());
        cx.notify();

        // Spawn a background task to perform export (so UI doesn't block)
        let templates_owned: Vec<(String, String, bool)> = templates
            .iter()
            .map(|(k, t, d)| (k.to_string(), t.to_string(), *d))
            .collect();
        let dates_owned = dates.clone();
        let conn_str_clone = conn_str.clone();
        let api_endpoint_clone = api_endpoint.clone();
        let hospcode_owned = hospcode.clone();
        let hisprovider_owned = hisprovider.clone();
        let hospcode9_owned = hospcode9.clone();

        let _ = cx
            .spawn_in(window, async move |view, window| {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use sqlx::mysql::MySqlPoolOptions;

                    // Additional preflight check inside background worker
                    let (db_ok, db_err, api_ok, api_err) = {
                        let db_res = match MySqlPoolOptions::new()
                            .max_connections(1)
                            .acquire_timeout(std::time::Duration::from_secs(5))
                            .connect(&conn_str_clone)
                            .await
                        {
                            Ok(pool) => {
                                let q_res = sqlx::query("SELECT 1").fetch_one(&pool).await;
                                pool.close().await;
                                match q_res {
                                    Ok(_) => (true, None::<String>),
                                    Err(e) => (false, Some(format!("Query failed: {}", e))),
                                }
                            }
                            Err(e) => (false, Some(format!("Failed to connect: {}", e))),
                        };
                        let client = reqwest::Client::builder()
                            .timeout(std::time::Duration::from_secs(5))
                            .build();
                        let api_res = match client {
                            Ok(c) => match c.get(&api_endpoint_clone).send().await {
                                Ok(resp) => {
                                    if resp.status().as_u16() == 200 {
                                        (true, None::<String>)
                                    } else {
                                        (false, Some(format!("HTTP {}", resp.status().as_u16())))
                                    }
                                }
                                Err(e) => (false, Some(format!("Request failed: {}", e))),
                            },
                            Err(e) => (false, Some(format!("Client build failed: {}", e))),
                        };
                        (db_res.0, db_res.1, api_res.0, api_res.1)
                    };
                    if !db_ok || !api_ok {
                        let mut lines: Vec<String> = Vec::new();
                        if db_ok {
                            lines.push("ฐานข้อมูล: เชื่อมต่อสำเร็จ".to_string());
                        } else {
                            lines.push(format!("ฐานข้อมูล: ล้มเหลว - {}", db_err.unwrap_or_default()));
                        }
                        if api_ok {
                            lines.push("API: เชื่อมต่อสำเร็จ (HTTP 200)".to_string());
                        } else {
                            lines.push(format!("API: ล้มเหลว - {}", api_err.unwrap_or_default()));
                        }
                        let msg = lines.join("\n");
                        let dlg_msg = msg.clone();
                        let _ = view.update_in(window, |view, window, cx| {
                            view.state.export_status = crate::ExportStatus::Error(
                                "การตรวจสอบการเชื่อมต่อก่อนส่งออกล้มเหลว".to_string(),
                            );
                            view.state.progress = 0.0;

                            // Capture theme colors before the dialog closure
                            let danger_bg = cx.theme().danger;
                            let danger_fg = cx.theme().danger_foreground;

                            window.open_dialog(cx, move |dialog, _, _| {
                                dialog
                                    .title("✗ การตรวจสอบก่อนส่งออกล้มเหลว")
                                    .child(
                                        div()
                                            .p_4()
                                            .rounded_md()
                                            .bg(danger_bg)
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
                                                            .text_color(danger_fg),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_semibold()
                                                            .text_sm()
                                                            .text_color(danger_fg)
                                                            .child("การเชื่อมต่อล้มเหลว"),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(danger_fg)
                                                    .child(dlg_msg.clone()),
                                            ),
                                    )
                                    .alert()
                            });
                        });
                        return;
                    }

                    // Gather results
                    let mut completed_steps: usize = 0;
                    let mut all_results_for_dialog: Vec<(String, Vec<serde_json::Value>)> =
                        Vec::new();
                    let mut total_steps_count: usize = 0;
                    for (_, _, d) in templates_owned.iter() {
                        total_steps_count += if *d { dates_owned.len() } else { 1 };
                    }

                    for (key, template, date_dependent) in templates_owned.iter() {
                        let hosp_quoted = format!("'{}'", hospcode_owned.replace('\'', "''"));
                        let his_quoted = format!("'{}'", hisprovider_owned.replace('\'', "''"));
                        let hosp9_quoted = if hospcode9_owned.is_empty() {
                            "''".to_string()
                        } else {
                            format!("'{}'", hospcode9_owned.replace('\'', "''"))
                        };

                        let mut template_rows: Vec<serde_json::Value> = Vec::new();
                        if !*date_dependent {
                            let sql = template
                                .replace(":hospcode9", &hosp9_quoted)
                                .replace(":hospcode", &hosp_quoted)
                                .replace(":hisprovider", &his_quoted);
                            match MySqlPoolOptions::new()
                                .max_connections(5)
                                .acquire_timeout(std::time::Duration::from_secs(10))
                                .connect(&conn_str_clone)
                                .await
                            {
                                Ok(pool) => match sqlx::query(&sql).fetch_all(&pool).await {
                                    Ok(rows) => {
                                        for row in rows.iter() {
                                            let cols = row.columns();
                                            let mut obj = serde_json::Map::new();
                                            for col in cols.iter() {
                                                let name = col.name().to_string();
                                                let value: serde_json::Value = if let Ok(i) =
                                                    row.try_get::<i64, &str>(name.as_str())
                                                {
                                                    serde_json::Value::Number(i.into())
                                                } else if let Ok(u) =
                                                    row.try_get::<u64, &str>(name.as_str())
                                                {
                                                    serde_json::Value::Number((u as i64).into())
                                                } else if let Ok(f) =
                                                    row.try_get::<f64, &str>(name.as_str())
                                                {
                                                    match serde_json::Number::from_f64(f) {
                                                        Some(n) => serde_json::Value::Number(n),
                                                        None => {
                                                            serde_json::Value::String(f.to_string())
                                                        }
                                                    }
                                                } else if let Ok(s) =
                                                    row.try_get::<String, &str>(name.as_str())
                                                {
                                                    serde_json::Value::String(s)
                                                } else if let Ok(b) =
                                                    row.try_get::<bool, &str>(name.as_str())
                                                {
                                                    serde_json::Value::Bool(b)
                                                } else if let Ok(d) = row
                                                    .try_get::<chrono::NaiveDate, &str>(
                                                        name.as_str(),
                                                    )
                                                {
                                                    serde_json::Value::String(d.to_string())
                                                } else if let Ok(dt) = row
                                                    .try_get::<chrono::NaiveDateTime, &str>(
                                                        name.as_str(),
                                                    )
                                                {
                                                    serde_json::Value::String(dt.to_string())
                                                } else {
                                                    serde_json::Value::Null
                                                };
                                                obj.insert(name, value);
                                            }
                                            template_rows.push(serde_json::Value::Object(obj));
                                        }
                                    }
                                    Err(e) => {
                                        println!("Query failed: {}", e);
                                    }
                                },
                                Err(e) => {
                                    println!("Failed to connect for export: {}", e);
                                }
                            }
                            completed_steps += 1;
                            let _ = view.update_in(window, |view, _, _| {
                                if total_steps_count > 0 {
                                    view.state.progress =
                                        (completed_steps as f32) / (total_steps_count as f32);
                                } else {
                                    view.state.progress = 1.0;
                                }
                                view.state.export_status = crate::ExportStatus::Running;
                            });
                        } else {
                            for date in dates_owned.iter() {
                                let date_str = date.format("%Y-%m-%d").to_string();
                                let date_quoted = format!("'{}'", date_str.replace('\'', "''"));
                                let sql = template
                                    .replace(":hospcode9", &hosp9_quoted)
                                    .replace(":hospcode", &hosp_quoted)
                                    .replace(":date", &date_quoted)
                                    .replace(":hisprovider", &his_quoted);
                                match MySqlPoolOptions::new()
                                    .max_connections(5)
                                    .acquire_timeout(std::time::Duration::from_secs(10))
                                    .connect(&conn_str_clone)
                                    .await
                                {
                                    Ok(pool) => match sqlx::query(&sql).fetch_all(&pool).await {
                                        Ok(rows) => {
                                            for row in rows.iter() {
                                                let cols = row.columns();
                                                let mut obj = serde_json::Map::new();
                                                for col in cols.iter() {
                                                    let name = col.name().to_string();
                                                    let value: serde_json::Value = if let Ok(i) =
                                                        row.try_get::<i64, &str>(name.as_str())
                                                    {
                                                        serde_json::Value::Number(i.into())
                                                    } else if let Ok(u) =
                                                        row.try_get::<u64, &str>(name.as_str())
                                                    {
                                                        serde_json::Value::Number((u as i64).into())
                                                    } else if let Ok(f) =
                                                        row.try_get::<f64, &str>(name.as_str())
                                                    {
                                                        match serde_json::Number::from_f64(f) {
                                                            Some(n) => serde_json::Value::Number(n),
                                                            None => serde_json::Value::String(
                                                                f.to_string(),
                                                            ),
                                                        }
                                                    } else if let Ok(s) =
                                                        row.try_get::<String, &str>(name.as_str())
                                                    {
                                                        serde_json::Value::String(s)
                                                    } else if let Ok(b) =
                                                        row.try_get::<bool, &str>(name.as_str())
                                                    {
                                                        serde_json::Value::Bool(b)
                                                    } else if let Ok(d) = row
                                                        .try_get::<chrono::NaiveDate, &str>(
                                                            name.as_str(),
                                                        )
                                                    {
                                                        serde_json::Value::String(d.to_string())
                                                    } else if let Ok(dt) = row
                                                        .try_get::<chrono::NaiveDateTime, &str>(
                                                            name.as_str(),
                                                        )
                                                    {
                                                        serde_json::Value::String(dt.to_string())
                                                    } else {
                                                        serde_json::Value::Null
                                                    };
                                                    obj.insert(name, value);
                                                }
                                                template_rows.push(serde_json::Value::Object(obj));
                                            }
                                        }
                                        Err(e) => {
                                            println!("Query failed: {}", e);
                                        }
                                    },
                                    Err(e) => {
                                        println!("Failed to connect for export: {}", e);
                                    }
                                }
                                completed_steps += 1;
                                let _ = view.update_in(window, |view, _, _| {
                                    if total_steps_count > 0 {
                                        view.state.progress =
                                            (completed_steps as f32) / (total_steps_count as f32);
                                    } else {
                                        view.state.progress = 1.0;
                                    }
                                    view.state.export_status = crate::ExportStatus::Running;
                                });
                            }
                        }
                        if !template_rows.is_empty() {
                            all_results_for_dialog.push((key.clone(), template_rows));
                        }
                    }

                    let final_completed = completed_steps;
                    let _ = view.update_in(window, |view, _, _| {
                        view.state.export_status = crate::ExportStatus::Done {
                            total: final_completed,
                        };
                        view.state.progress = 1.0;
                    });
                    if !all_results_for_dialog.is_empty() {
                        let results_copy = all_results_for_dialog.clone();
                        let _ = view.update_in(window, |_view, window, cx| {
                            let dialog_view =
                                cx.new(|cx| ExportResultsDialog::new(results_copy, window, cx));
                            window.open_dialog(cx, move |dialog, _, _| {
                                dialog
                                    .title("Export Results")
                                    .child(dialog_view.clone())
                                    .width(px(900.0))
                                    .button_props(DialogButtonProps::default().ok_text("ปิด"))
                                    .footer({
                                        let results_for_send = all_results_for_dialog.clone();
                                        move |ok, _cancel, window_ref, cx| {
                                            vec![
                                                Button::new("send_to_moph")
                                                    .primary()
                                                    .label("ส่งเข้า MOPH ERP")
                                                    .on_click({
                                                        let results_clone = results_for_send.clone();
                                                        move |_, window, cx| {
                                                            let results_to_send = results_clone.clone();

                                                            // Load config
                                                            let config_result = crate::config::AppConfig::load_from_file(
                                                                crate::config::AppConfig::default_path()
                                                            );

                                                            if let Err(e) = config_result {
                                                                window.push_notification(
                                                                    format!("ไม่สามารถโหลดการตั้งค่าได้: {}", e),
                                                                    cx,
                                                                );
                                                                return;
                                                            }

                                                            let config = config_result.unwrap();
                                                            let endpoint = config.api.endpoint.clone();
                                                            let api_key = config.api.api_key.clone();
                                                            let secret_key = config.api.secret_key.clone();
                                                            let hospcode = config.api.hospcode.clone();
                                                            let his_provider = config.api.his_provider.clone();

                                                            // Validate config
                                                            if endpoint.is_empty() || api_key.is_empty() || secret_key.is_empty()
                                                                || hospcode.is_empty() || his_provider.is_empty() {
                                                                window.push_notification(
                                                                    "กรุณาตั้งค่า API endpoint, API key, Secret key, Hospcode และ HIS Provider ในหน้า Settings",
                                                                    cx,
                                                                );
                                                                return;
                                                            }

                                                            println!("=== เริ่มส่งข้อมูลเข้า MOPH ERP ===");

                                                            // Step 1: Login to get token
                                                            let token = match moph_login(
                                                                endpoint.clone(),
                                                                api_key.clone(),
                                                                secret_key.clone(),
                                                                hospcode.clone(),
                                                                his_provider.clone(),
                                                            ) {
                                                                Ok(t) => {
                                                                    println!("✓ Login สำเร็จ");
                                                                    t
                                                                },
                                                                Err(e) => {
                                                                    eprintln!("✗ การเข้าสู่ระบบล้มเหลว: {}", e);
                                                                    window.push_notification(
                                                                        format!("✗ การเข้าสู่ระบบล้มเหลว: {}", e),
                                                                        cx,
                                                                    );
                                                                    return;
                                                                }
                                                            };

                                                            // Step 2: Send each dataset
                                                            let mut success_count = 0;
                                                            let mut error_messages = Vec::new();

                                                            for (dataset_key, dataset_rows) in results_to_send.iter() {
                                                                if dataset_rows.is_empty() {
                                                                    continue;
                                                                }

                                                                let api_path = match dataset_key.as_str() {
                                                                    "ipt_by_clinic" => "nrefer/save-occupancy-rate-by-clinic",
                                                                    "ipd_by_ward" => "nrefer/save-occupancy-rate-by-ward",
                                                                    "opd" => "nrefer/save-sum-opd-visit-by-clinic",
                                                                    "ward" => "nrefer/save-ward",
                                                                    "bed" => "nrefer/save-bed-no",
                                                                    _ => {
                                                                        error_messages.push(format!("ไม่รู้จักประเภทข้อมูล: {}", dataset_key));
                                                                        continue;
                                                                    }
                                                                };

                                                                print!("กำลังส่ง {}: {} แถว... ", dataset_key, dataset_rows.len());
                                                                match moph_send_data(
                                                                    endpoint.clone(),
                                                                    api_path.to_string(),
                                                                    token.clone(),
                                                                    hospcode.clone(),
                                                                    his_provider.clone(),
                                                                    dataset_rows.clone(),
                                                                ) {
                                                                    Ok(_) => {
                                                                        println!("✓ สำเร็จ");
                                                                        success_count += 1;
                                                                    }
                                                                    Err(e) => {
                                                                        println!("✗ ล้มเหลว");
                                                                        error_messages.push(format!("{}: {}", dataset_key, e));
                                                                    }
                                                                }
                                                            }

                                                            // Step 3: Update status to MOPH
                                                            println!("=== อัปเดทสถานะการส่งข้อมูล ===");
                                                            print!("กำลังอัปเดทสถานะ... ");
                                                            match moph_update_status(
                                                                endpoint.clone(),
                                                                token.clone(),
                                                                hospcode.clone(),
                                                                his_provider.clone(),
                                                                api_key.clone(),
                                                            ) {
                                                                Ok(_) => {
                                                                    println!("✓ สำเร็จ");
                                                                }
                                                                Err(e) => {
                                                                    println!("✗ ล้มเหลว");
                                                                    eprintln!("  - การอัปเดทสถานะล้มเหลว: {}", e);
                                                                }
                                                            }

                                                            // Show result
                                                            println!("=== สรุปผลการส่งข้อมูล ===");
                                                            let result_message = if error_messages.is_empty() {
                                                                println!("✓ ส่งข้อมูลสำเร็จทั้งหมด {} ชุดข้อมูล", success_count);
                                                                format!("ส่งข้อมูลเข้า MOPH ERP สำเร็จทั้งหมด {} ชุดข้อมูล", success_count)
                                                            } else if success_count > 0 {
                                                                println!("⚠ ส่งสำเร็จ {} ชุด, ล้มเหลว {} ชุด", success_count, error_messages.len());
                                                                for err in &error_messages {
                                                                    eprintln!("  - {}", err);
                                                                }
                                                                format!("ส่งสำเร็จ {} ชุด, ล้มเหลว {} ชุด\n\nรายการที่ล้มเหลว:\n- {}",
                                                                    success_count,
                                                                    error_messages.len(),
                                                                    error_messages.join("\n- "))
                                                            } else {
                                                                println!("✗ ส่งข้อมูลล้มเหลวทั้งหมด");
                                                                for err in &error_messages {
                                                                    eprintln!("  - {}", err);
                                                                }
                                                                format!("ส่งข้อมูลล้มเหลวทั้งหมด\n\n- {}", error_messages.join("\n- "))
                                                            };

                                                            // Show result dialog
                                                            let msg = result_message.clone();
                                                            window.open_dialog(cx, move |dialog, _, _| {
                                                                dialog
                                                                    .title("ผลการส่งข้อมูล")
                                                                    .child(
                                                                        div()
                                                                            .p_4()
                                                                            .max_w(px(500.0))
                                                                            .child(msg.clone())
                                                                    )
                                                                    .button_props(DialogButtonProps::default().ok_text("ตกลง"))
                                                            });
                                                        }
                                                    })
                                                    .into_any_element(),
                                                ok(window_ref, cx),
                                            ]
                                        }
                                    })
                                    .overlay_closable(false)
                                    .close_button(false)
                            });
                        });
                    }
                });
            })
            .detach();
        return;
    }

    /// Render the dashboard content card(s).
    fn render_dashboard_content(&mut self, cx: &mut Context<Self>) -> Div {
        let conn_text: String = match &self.state.connection_status {
            crate::ConnectionStatus::Idle => "สถานะเชื่อมต่อ: Idle".to_string(),
            crate::ConnectionStatus::Connecting => "สถานะเชื่อมต่อ: กำลังเชื่อมต่อ...".to_string(),
            crate::ConnectionStatus::Ok => "สถานะเชื่อมต่อ: OK".to_string(),
            crate::ConnectionStatus::Error(e) => format!("สถานะเชื่อมต่อ: Error - {e}"),
        };

        let export_text = match &self.state.export_status {
            crate::ExportStatus::Idle => "สถานะส่งออก: Idle".to_string(),
            crate::ExportStatus::Running => "สถานะส่งออก: กำลังทำงาน".to_string(),
            crate::ExportStatus::Done { total } => format!("สถานะส่งออก: เสร็จสิ้น ({total} รายการ)"),
            crate::ExportStatus::Error(e) => format!("สถานะส่งออก: ผิดพลาด - {e}"),
        };

        let theme = cx.theme();

        // Compose two simple status cards in a row
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_6()
                    .bg(theme.primary)
                    .rounded_lg()
                    .shadow_sm()
                    .child(
                        div()
                            .text_2xl()
                            .font_bold()
                            .text_color(theme.primary_foreground)
                            .child("ยินดีต้อนรับสู่ MOPH ERP Connect"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.primary_foreground)
                            .child("ระบบส่งออกข้อมูลจาก MySQL ไปยัง API Service"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .flex_1()
                            .bg(theme.background)
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border)
                            .shadow_sm()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w_2().h_2().rounded_full().bg(
                                        match &self.state.connection_status {
                                            crate::ConnectionStatus::Ok => theme.primary,
                                            crate::ConnectionStatus::Error(_) => theme.accent,
                                            crate::ConnectionStatus::Connecting => theme.primary,
                                            _ => theme.muted_foreground,
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(theme.muted_foreground)
                                            .child("สถานะการเชื่อมต่อ"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child(conn_text),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .flex_1()
                            .bg(theme.background)
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border)
                            .shadow_sm()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w_2().h_2().rounded_full().bg(
                                        match &self.state.export_status {
                                            crate::ExportStatus::Done { .. } => theme.primary,
                                            crate::ExportStatus::Error(_) => theme.accent,
                                            crate::ExportStatus::Running => theme.primary,
                                            _ => theme.muted_foreground,
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(theme.muted_foreground)
                                            .child("สถานะการส่งออก"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child(export_text),
                            ),
                    ),
            )
    }

    /// Render the Export page content. This implementation is stepwise and balanced.
    /// Build a checkbox item for export options
    fn export_option_checkbox(
        &self,
        label: String,
        checked: bool,
        on_click: Box<dyn Fn(&mut ExportView, &mut Context<ExportView>)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();

        div()
            .flex()
            .items_center()
            .gap_2()
            .py_0p5()
            .px_3()
            .rounded_md()
            .hover(|style| style.bg(theme.accent))
            .cursor_pointer()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |view, _event, _window, cx| {
                    on_click(view, cx);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_4()
                    .border_1()
                    .border_color(if checked { theme.primary } else { theme.border })
                    .rounded_sm()
                    .bg(if checked {
                        theme.primary
                    } else {
                        theme.background
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(checked, |this| {
                                this.child(
                                    Icon::new(IconName::Check)
                                        .size_3()
                                        .text_color(theme.primary_foreground),
                                )
                            }),
                    ),
            )
            .child(div().text_sm().text_color(theme.foreground).child(label))
    }

    /// Build export options card with all checkboxes
    fn export_option_card(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let selected_count = self.selected_options_count();

        let title_row = div()
            .flex()
            .items_center()
            .justify_between()
            .mb_3()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(theme.foreground)
                    .child("เลือกข้อมูลที่ต้องการส่งออก"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("เลือกแล้ว {}/5", selected_count)),
            );

        let action_buttons = div()
            .flex()
            .gap_2()
            .mb_3()
            .child(
                div()
                    .text_xs()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.primary)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.accent))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|view, _event, _window, cx| {
                            view.export_ipd_by_dept = true;
                            view.export_ipd_by_ward = true;
                            view.export_opd = true;
                            view.export_ward = true;
                            view.export_bed = true;
                            cx.notify();
                        }),
                    )
                    .child("เลือกทั้งหมด"),
            )
            .child(
                div()
                    .text_xs()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.muted_foreground)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.accent))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|view, _event, _window, cx| {
                            view.export_ipd_by_dept = false;
                            view.export_ipd_by_ward = false;
                            view.export_opd = false;
                            view.export_ward = false;
                            view.export_bed = false;
                            cx.notify();
                        }),
                    )
                    .child("ยกเลิกทั้งหมด"),
            );

        div()
            .flex()
            .flex_col()
            .p_4()
            .bg(theme.background)
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .shadow_sm()
            .child(title_row)
            .child(action_buttons)
            .child(self.export_option_checkbox(
                "ข้อมูลผู้ป่วยในแยกตามแผนก".to_string(),
                self.export_ipd_by_dept,
                Box::new(|view, _cx| {
                    view.export_ipd_by_dept = !view.export_ipd_by_dept;
                }),
                cx,
            ))
            .child(self.export_option_checkbox(
                "ข้อมูลผู้ป่วยในแยกตามตึก (ward)".to_string(),
                self.export_ipd_by_ward,
                Box::new(|view, _cx| {
                    view.export_ipd_by_ward = !view.export_ipd_by_ward;
                }),
                cx,
            ))
            .child(self.export_option_checkbox(
                "ข้อมูลผู้ป่วยนอก".to_string(),
                self.export_opd,
                Box::new(|view, _cx| {
                    view.export_opd = !view.export_opd;
                }),
                cx,
            ))
            .child(self.export_option_checkbox(
                "ข้อมูลตึก (ward)".to_string(),
                self.export_ward,
                Box::new(|view, _cx| {
                    view.export_ward = !view.export_ward;
                }),
                cx,
            ))
            .child(self.export_option_checkbox(
                "ข้อมูลเตียง".to_string(),
                self.export_bed,
                Box::new(|view, _cx| {
                    view.export_bed = !view.export_bed;
                }),
                cx,
            ))
    }

    fn render_export_data_content(&mut self, cx: &mut Context<Self>) -> Div {
        // 1) Build export options card with checkboxes
        let export_options_card = self.export_option_card(cx);

        let theme = cx.theme();

        // Check running status
        let is_running = matches!(self.state.export_status, crate::ExportStatus::Running);

        // 2) Compute display strings used both for header and other compact indicators
        // started_text was previously used for the header progress indicator; remove to silence unused var warning

        // Remove header percent display — we will show a small progress bar adjacent to the Start button

        let header = div()
            .flex()
            .items_center()
            .pb_4()
            .mb_6()
            .border_b_1()
            .border_color(theme.border)
            .child(
                Icon::new(IconName::LayoutDashboard)
                    .size_6()
                    .text_color(theme.foreground),
            )
            .child(
                div()
                    .text_2xl()
                    .font_semibold()
                    .text_color(theme.foreground)
                    .child("ส่งออกข้อมูล"),
            );

        // 3) Progress indicator - show when running
        let progress_indicator = if is_running {
            let progress_percent = (self.state.progress * 100.0) as u32;
            let progress_text = format!("กำลังส่งออกข้อมูล... {}%", progress_percent);

            div()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .mb_4()
                .bg(theme.accent)
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            Icon::new(IconName::Loader)
                                .size_5()
                                .text_color(theme.accent_foreground),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(theme.accent_foreground)
                                .child(progress_text),
                        ),
                )
                .child(
                    // Progress bar
                    div()
                        .w_full()
                        .h(px(8.0))
                        .bg(theme.muted)
                        .rounded_full()
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .bg(theme.primary)
                                .rounded_full()
                                .w(relative(self.state.progress)),
                        ),
                )
                .when_some(self.state.started_at, |this, started_at| {
                    let elapsed = Utc::now().signed_duration_since(started_at).num_seconds();
                    let time_text = if elapsed < 60 {
                        format!("เวลาที่ใช้: {} วินาที", elapsed)
                    } else {
                        format!("เวลาที่ใช้: {} นาที {} วินาที", elapsed / 60, elapsed % 60)
                    };
                    this.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(time_text),
                    )
                })
        } else {
            div() // Empty div when not running
        };

        // 4) Footer note
        let has_selection = self.has_selected_options();
        let footer_text = if !has_selection {
            "กรุณาเลือกข้อมูลที่ต้องการส่งออกอย่างน้อย 1 รายการ"
        } else {
            "ทดสอบการเชื่อมต่อก่อนเริ่มส่งออกข้อมูล"
        };

        let footer = div()
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .p_3()
            .bg(if !has_selection {
                theme.danger
            } else {
                theme.accent
            })
            .rounded_lg()
            .border_1()
            .border_color(if !has_selection {
                theme.danger
            } else {
                theme.accent
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(if !has_selection {
                            IconName::TriangleAlert
                        } else {
                            IconName::Info
                        })
                        .size_4()
                        .text_color(if !has_selection {
                            theme.danger_foreground
                        } else {
                            theme.muted_foreground
                        }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if !has_selection {
                                theme.danger_foreground
                            } else {
                                theme.muted_foreground
                            })
                            .child(footer_text),
                    ),
            );

        // 6) Date selection card with action buttons in same row
        let has_selection = self.has_selected_options();
        let date_card = div()
            .flex()
            .flex_col()
            .p_4()
            .bg(theme.background)
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .shadow_sm()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(theme.foreground)
                    .mb_3()
                    .child("เลือกวันที่ส่งออกข้อมูล"),
            )
            .child(
                // Horizontal layout: DatePicker on left, buttons on right
                div()
                    .flex()
                    .items_end()
                    .gap_4()
                    .child(
                        // DatePicker column
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .flex_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("วันที่"),
                            )
                            .child(div().child(
                                if let Some(start_picker) = &self.start_date_picker {
                                    DatePicker::new(start_picker)
                                        .number_of_months(1)
                                        .placeholder("เลือกวันที่")
                                        .cleanable(true)
                                        .into_any_element()
                                } else {
                                    div().child("Loading...").into_any_element()
                                },
                            )),
                    )
                    .child(
                        // Action buttons column
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                // Test connection button
                                Button::new("test_connection")
                                    .icon(Icon::new(IconName::Search).size_4())
                                    .label("ทดสอบการเชื่อมต่อ")
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.test_connection(window, cx);
                                    })),
                            )
                            .child(
                                // Start export button (stateful)
                                if is_running {
                                    Button::new("start_export_running")
                                        .loading(true)
                                        .loading_icon(Icon::new(IconName::Loader).size_4())
                                        .label("กำลังส่งออก...")
                                        .disabled(true)
                                } else if !has_selection {
                                    Button::new("start_export_disabled")
                                        .disabled(true)
                                        .icon(Icon::new(IconName::Check).size_4())
                                        .label("กรุณาเลือกข้อมูล")
                                } else {
                                    Button::new("start_export")
                                        .primary()
                                        .icon(Icon::new(IconName::Check).size_4())
                                        .label("เริ่มส่งออกข้อมูล")
                                        .on_click(cx.listener(|view, _, window, cx| {
                                            view.start_export(window, cx);
                                        }))
                                },
                            ),
                    ),
            );

        // 7) Compose the content column (stack)
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(header)
            .child(progress_indicator)
            .child(date_card)
            .child(export_options_card)
            .child(footer)
    }
}

// Removed unused helper function `test_mysql_connection` to reduce dead code.
// This helper duplicated the implementation in settings.rs and was not referenced anywhere within
// this module.

impl crate::sidebar::SidebarHost for ExportView {
    fn set_active_page(&mut self, page: crate::ActivePage) {
        self.state.active_page = page;
    }

    fn initialize_settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>)
    where
        Self: Sized,
    {
        ExportView::initialize_settings_page(self, window, cx);
    }
}

impl Render for ExportView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Initialize date pickers if not already done (do mutable operations first)
        self.initialize_date_pickers(window, cx);

        // Get the active page (before we borrow cx immutably)
        let active_page = self.state.active_page;

        // Build sidebar (this internally gets its own theme reference)
        let sidebar = crate::sidebar::build_sidebar(active_page, cx);

        // Build the main content area
        let content = match active_page {
            crate::ActivePage::Dashboard => self.render_dashboard_content(cx),
            crate::ActivePage::ExportData => self.render_export_data_content(cx),
            crate::ActivePage::Settings => {
                if let Some(settings) = &self.settings_page {
                    settings.update(cx, |settings, cx| settings.render(window, cx))
                } else {
                    div()
                }
            }
        };

        // Now get theme for final assembly (immutable borrow for UI construction only)
        let theme = cx.theme();

        // Topbar
        let topbar = TitleBar::new().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Icon::new(IconName::Globe)
                        .size_4()
                        .text_color(theme.primary),
                )
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child("MOPH ERP Connect"),
                ),
        );

        // Layout:
        // - Root column: topbar
        // - Row: left fixed sidebar, right scrollable content
        div()
            .flex()
            .flex_col()
            .bg(theme.background)
            .w_full()
            .h_full()
            .overflow_hidden()
            .child(topbar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .overflow_hidden()
                    // Left: fixed sidebar (non-scrolling)
                    .child(
                        div()
                            .flex_none()
                            .w(px(240.0))
                            .h_full()
                            .bg(theme.background)
                            .border_r_1()
                            .border_color(theme.border)
                            .overflow_hidden()
                            .child(sidebar),
                    )
                    // Right: flexible, scrollable content area with scrollbar
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .flex_1()
                            .h_full()
                            .overflow_hidden()
                            .child(
                                div()
                                    .id("content-scroll")
                                    .track_scroll(&self.scroll_handle)
                                    .overflow_scroll()
                                    .relative()
                                    .size_full()
                                    .child(div().w_full().px_6().py_6().child(
                                        div().w_full().max_w(px(720.0)).mx_auto().child(content),
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .right_0()
                                    .bottom_0()
                                    .child(Scrollbar::vertical(
                                        &self.scrollbar_state,
                                        &self.scroll_handle,
                                    )),
                            ),
                    ),
            )
            .children(gpui_component::Root::render_dialog_layer(window, cx))
            .children(gpui_component::Root::render_sheet_layer(window, cx))
            .children(gpui_component::Root::render_notification_layer(window, cx))
    }
}
