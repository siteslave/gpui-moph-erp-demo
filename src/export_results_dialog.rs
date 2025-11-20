use gpui::*;
use gpui_component::{
    ActiveTheme as _, Sizable as _, Size, StyledExt,
    button::{Button, ButtonVariants as _},
    h_flex,
    table::{Column, Table, TableDelegate, TableState},
    v_flex,
};
use std::collections::HashSet;
use std::{cell::RefCell, rc::Rc};

struct ExportTableDelegate {
    rows: Vec<serde_json::Value>,
    columns: Vec<Column>,
}

impl TableDelegate for ExportTableDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> &Column {
        &self.columns[col_ix]
    }

    fn render_th(&self, col_ix: usize, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let col = &self.columns[col_ix];
        div()
            .child(col.name.clone())
            .font_bold()
            .text_color(cx.theme().foreground)
    }

    fn render_tr(&self, row_ix: usize, _: &mut Window, _: &mut App) -> Stateful<Div> {
        // simple row container; could add stripe logic later
        div().id(row_ix)
    }

    fn render_td(
        &self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let row = &self.rows[row_ix];
        let col = &self.columns[col_ix];
        let key = &col.key;

        let val = if let serde_json::Value::Object(map) = row {
            map.get(key.as_ref())
                .map(|v| match v {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    serde_json::Value::Null => "".to_string(),
                    other => serde_json::to_string(other).unwrap_or_default(),
                })
                .unwrap_or_default()
        } else {
            "".to_string()
        };

        // Ensure we return something visible even if empty, and set text color
        let display_val = if val.is_empty() { " ".to_string() } else { val };

        div()
            .w_full()
            .h_full()
            .px_2()
            .flex()
            .items_center()
            .text_sm()
            .text_color(cx.theme().foreground)
            .child(display_val)
    }
}

/// Dialog view to display export results with clickable tabs
pub struct ExportResultsDialog {
    results: Vec<(String, Vec<serde_json::Value>)>,
    active_tab: Rc<RefCell<usize>>,
    table: Entity<TableState<ExportTableDelegate>>,
}

impl ExportResultsDialog {
    pub fn new(
        results: Vec<(String, Vec<serde_json::Value>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows = if !results.is_empty() {
            results[0].1.clone()
        } else {
            Vec::new()
        };

        let dataset_key = results.get(0).map(|(k, _)| k.as_str());
        let columns = Self::generate_columns(dataset_key, &rows);
        let delegate = ExportTableDelegate { rows, columns };

        let table = cx.new(|cx| {
            let mut table = TableState::new(delegate, window, cx);
            table.refresh(cx);
            table
        });

        Self {
            results,
            active_tab: Rc::new(RefCell::new(0)),
            table,
        }
    }

    fn generate_columns(dataset_key: Option<&str>, rows: &[serde_json::Value]) -> Vec<Column> {
        // Collect keys present in data
        let mut seen: HashSet<String> = HashSet::new();
        let mut discovered: Vec<String> = Vec::new();
        for r in rows.iter() {
            if let serde_json::Value::Object(map) = r {
                for k in map.keys() {
                    if seen.insert(k.clone()) {
                        discovered.push(k.clone());
                    }
                }
            }
        }

        // Preferred orders for known datasets
        let preferred: Option<Vec<&'static str>> = match dataset_key {
            // Reorder to surface metrics earlier so they appear in initial viewport.
            Some("ipt_by_clinic") => Some(vec![
                "hospcode",
                "his",
                "date",
                "new_case",
                "discharge",
                "death",
                "cases",
                "cliniccode",
                "clinicname",
            ]),
            Some("ipd_by_ward") => Some(vec![
                "hospcode",
                "his",
                "date",
                "new_case",
                "discharge",
                "death",
                "cases",
                "wardcode",
                "wardname",
            ]),
            _ => None,
        };

        // Build ordered key list
        let mut ordered: Vec<String> = Vec::new();
        if let Some(pref) = preferred {
            for key in pref {
                if seen.contains(key) {
                    ordered.push(key.to_string());
                }
            }
            // Append remaining discovered keys not in preferred list
            for k in discovered.iter() {
                if !ordered.iter().any(|ok| ok == k) {
                    ordered.push(k.clone());
                }
            }
        } else {
            ordered = discovered;
        }

        // Helper to style columns
        fn build_col(key: &str) -> Column {
            let mut col = Column::new(key.to_string(), key.to_string());
            // Width heuristics
            let width = match key {
                "hospcode" | "wardcode" | "cliniccode" => px(120.0),
                "date" => px(140.0),
                "wardname" | "clinicname" => px(220.0),
                "new_case" | "discharge" | "death" | "cases" => px(120.0),
                _ => px(150.0),
            };
            col = col.width(width);
            // Numeric right align
            match key {
                "new_case" | "discharge" | "death" | "cases" => col.text_right(),
                _ => col,
            }
        }

        let cols: Vec<Column> = ordered.into_iter().map(|k| build_col(&k)).collect();
        // Removed unused debug collection of column names to silence warnings.
        cols
    }

    fn update_table(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.results.len() {
            return;
        }
        let (key, rows) = &self.results[ix];
        let new_columns = Self::generate_columns(Some(key.as_str()), rows);

        // Removed unused row_count and col_count variables to silence warnings.

        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows.clone();
            table.delegate_mut().columns = new_columns;
            table.refresh(cx);
            cx.notify();
        });
    }

    fn display_name(key: &str) -> String {
        match key {
            "ipt_by_clinic" => "ข้อมูลผู้ป่วยในแยกตามแผนก".to_string(),
            "ipd_by_ward" => "ข้อมูลผู้ป่วยในแยกตามตึก".to_string(),
            "opd" => "ข้อมูลผู้ป่วยนอก".to_string(),
            "ward" => "ข้อมูลตึก".to_string(),
            "bed" => "ข้อมูลเตียง".to_string(),
            _ => key.to_string(),
        }
    }
}

impl Render for ExportResultsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active_tab_index = *self.active_tab.borrow();

        // Ensure active tab is within range
        let active_ix = if active_tab_index >= self.results.len() {
            0
        } else {
            active_tab_index
        };

        // Create tabs row with working click handlers
        let tabs_row = h_flex().gap_2().items_center().children(
            self.results
                .iter()
                .enumerate()
                .map(|(ix, (label, _))| {
                    let is_active = ix == active_tab_index;
                    let display = Self::display_name(label);
                    if is_active {
                        Button::new(("export-tab", ix))
                            .label(display.clone())
                            .primary()
                            .on_click(cx.listener(move |view, _event, _window, cx| {
                                *view.active_tab.borrow_mut() = ix;
                                view.update_table(ix, cx);
                                cx.notify();
                            }))
                    } else {
                        Button::new(("export-tab", ix))
                            .label(display.clone())
                            .ghost()
                            .on_click(cx.listener(move |view, _event, _window, cx| {
                                *view.active_tab.borrow_mut() = ix;
                                view.update_table(ix, cx);
                                cx.notify();
                            }))
                    }
                })
                .collect::<Vec<_>>(),
        );

        let (label, rows) = if !self.results.is_empty() {
            (&self.results[active_ix].0, &self.results[active_ix].1)
        } else {
            static EMPTY_STRING: String = String::new();
            static EMPTY_VEC: Vec<serde_json::Value> = Vec::new();
            (&EMPTY_STRING, &EMPTY_VEC)
        };

        // Build table header
        let header_debug = h_flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(Self::display_name(label)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("Rows: {}", rows.len())),
            );

        // Final layout
        v_flex()
            .w_full()
            .h_full()
            .child(
                div()
                    .p_4()
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .child(tabs_row),
            )
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .child(header_debug),
            )
            .child(if rows.is_empty() {
                div()
                    .flex_1()
                    .p_4()
                    .h(px(200.0))
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("ไม่มีข้อมูลสำหรับตารางนี้")
            } else {
                div().flex_1().p_4().h(px(400.0)).overflow_hidden().child(
                    Table::new(&self.table)
                        .with_size(Size::Small)
                        .stripe(true)
                        .scrollbar_visible(true, true),
                )
            })
            .into_any_element()
    }
}
