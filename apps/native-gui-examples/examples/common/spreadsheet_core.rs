//! Shared sheet model and edit rules for the spreadsheet example pair (GRID-001).
//!
//! `Sheet` is a [`DataGridModel`]: headers and totals carry [`GridCellAttr`]
//! formatting, item/quantity/price/taxable cells expose the matching
//! [`GridCellEditor`], and every committed edit funnels through
//! [`Sheet::apply_edit`] so the row totals, the grand total, and the status
//! line are recomputed in one place.
//!
//! Commit contract (B-061 inline editors): a backend that owns the editor
//! (Win32, GTK) writes the new text through `DataGridModel::set_value_at` and
//! then emits [`native_gui::UiEvent::GridCellEditingFinished`]; pressing
//! Escape tears the editor down without either, so a cancelled edit leaves
//! the model and the status line untouched. The native twin applies
//! `apply_edit` when the finished event arrives so its app-side copy stays in
//! lockstep with the backend's copy, and the Mock walkthrough calls
//! `apply_edit` directly because `MockBackend` validates
//! `set_data_grid_model` without retaining the model.

#![allow(dead_code)]

use native_gui::widgets::{DataGridModel, GridCellAttr, GridCellEditor, TextAlignment};
use native_gui::Color;

/// Column indices of the sheet.
pub const COL_ITEM: usize = 0;
/// Quantity column.
pub const COL_QTY: usize = 1;
/// Unit-price column.
pub const COL_PRICE: usize = 2;
/// Taxable-flag column.
pub const COL_TAXABLE: usize = 3;
/// Computed line-total column.
pub const COL_TOTAL: usize = 4;
/// Number of columns.
pub const COL_COUNT: usize = 5;

const TAX_RATE: f64 = 1.08;
const MAX_QTY: i32 = 999;
const MAX_PRICE: f64 = 100_000.0;

/// One editable line of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct LineItem {
    /// Line description (column A).
    pub item: String,
    /// Quantity (column B).
    pub qty: i32,
    /// Unit price in dollars (column C).
    pub price: f64,
    /// Whether the line is taxed (column D).
    pub taxable: bool,
}

impl LineItem {
    /// Creates a line item.
    pub fn new(item: &str, qty: i32, price: f64, taxable: bool) -> Self {
        Self {
            item: item.to_owned(),
            qty,
            price,
            taxable,
        }
    }

    /// Line total, rounded to cents, with the tax rate applied when taxable.
    pub fn total(&self) -> f64 {
        let gross = self.qty as f64 * self.price * if self.taxable { TAX_RATE } else { 1.0 };
        (gross * 100.0).round() / 100.0
    }
}

/// Result of one committed (or rejected) edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOutcome {
    /// The value was stored.
    Committed {
        /// Edited row (sheet row, header = 0).
        row: usize,
        /// Edited column.
        col: usize,
        /// Stored value (normalized).
        value: String,
    },
    /// The editor input was invalid; the stored value is untouched.
    Rejected {
        /// Edited row.
        row: usize,
        /// Edited column.
        col: usize,
        /// Human-readable reason.
        reason: &'static str,
    },
    /// The cell cannot be edited (header row, totals row, totals column).
    ReadOnly {
        /// Edited row.
        row: usize,
        /// Edited column.
        col: usize,
    },
    /// The edit matched the stored value.
    Unchanged {
        /// Edited row.
        row: usize,
        /// Edited column.
        col: usize,
    },
}

impl EditOutcome {
    /// Status-line text describing the outcome.
    pub fn status(&self) -> String {
        match self {
            EditOutcome::Committed { row, col, value } => {
                format!("Committed {value} to {}", cell_name(*row, *col))
            }
            EditOutcome::Rejected { row, col, reason } => {
                format!("Rejected {}: {reason}", cell_name(*row, *col))
            }
            EditOutcome::ReadOnly { row, col } => {
                format!("{} is read-only", cell_name(*row, *col))
            }
            EditOutcome::Unchanged { row, col } => {
                format!("No change at {}", cell_name(*row, *col))
            }
        }
    }

    /// Whether the edit stored a new value.
    pub fn committed(&self) -> bool {
        matches!(self, EditOutcome::Committed { .. })
    }
}

/// Spreadsheet-style sheet with a header row, editable data rows, and a
/// computed totals row.
#[derive(Debug, Clone)]
pub struct Sheet {
    items: Vec<LineItem>,
    message: String,
    selection: Vec<(usize, usize)>,
}

impl Sheet {
    /// A small deterministic sheet used by both twins.
    pub fn sample() -> Self {
        Self {
            items: vec![
                LineItem::new("Standing desk", 2, 449.00, true),
                LineItem::new("Monitor arm", 4, 89.50, false),
                LineItem::new("USB-C dock", 3, 179.99, true),
                LineItem::new("Keyboard", 5, 59.00, false),
            ],
            message: "Double-click a cell to edit — Enter commits, Escape cancels".to_owned(),
            selection: Vec::new(),
        }
    }

    /// CSV stores editable columns only; totals are always recomputed.
    pub fn to_csv(&self) -> Result<Vec<u8>, String> {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer
            .write_record(["item", "qty", "price", "taxable"])
            .map_err(|e| e.to_string())?;
        for item in &self.items {
            writer
                .write_record([
                    item.item.clone(),
                    item.qty.to_string(),
                    item.price.to_string(),
                    item.taxable.to_string(),
                ])
                .map_err(|e| e.to_string())?;
        }
        writer.into_inner().map_err(|e| e.to_string())
    }

    pub fn from_csv(bytes: &[u8]) -> Result<Self, String> {
        let mut reader = csv::Reader::from_reader(bytes);
        if reader.headers().map_err(|e| e.to_string())?
            != &csv::StringRecord::from(vec!["item", "qty", "price", "taxable"])
        {
            return Err("Expected CSV columns: item,qty,price,taxable".into());
        }
        let mut items = Vec::new();
        for record in reader.records() {
            let r = record.map_err(|e| e.to_string())?;
            let qty = r[1].parse::<i32>().map_err(|e| e.to_string())?;
            let price = r[2].parse::<f64>().map_err(|e| e.to_string())?;
            let taxable = parse_boolean(&r[3]).ok_or("Invalid taxable boolean")?;
            if r[0].trim().is_empty()
                || !(0..=MAX_QTY).contains(&qty)
                || !price.is_finite()
                || !(0.0..=MAX_PRICE).contains(&price)
            {
                return Err("Invalid item, quantity or price".into());
            }
            items.push(LineItem::new(&r[0], qty, price, taxable));
        }
        Ok(Self {
            items,
            message: "Opened CSV".into(),
            selection: Vec::new(),
        })
    }

    /// Current status-line text.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Editable data rows (without the header and totals rows).
    pub fn items(&self) -> &[LineItem] {
        &self.items
    }

    /// Number of editable data rows.
    pub fn data_rows(&self) -> usize {
        self.items.len()
    }

    /// Sum of the line totals, rounded to cents.
    pub fn grand_total(&self) -> f64 {
        let sum: f64 = self.items.iter().map(LineItem::total).sum();
        (sum * 100.0).round() / 100.0
    }

    /// Whether `row` is the header row.
    pub fn is_header_row(&self, row: usize) -> bool {
        row == 0
    }

    /// Whether `row` is the computed totals row.
    pub fn is_total_row(&self, row: usize) -> bool {
        row == self.data_rows() + 1
    }

    /// Marks `(row, col)` as the clicked cell.
    pub fn select_cell(&mut self, row: usize, col: usize) {
        self.select_range(&[(row, col)]);
    }

    /// Stores unique, in-bounds cells in row-major order.
    pub fn select_range(&mut self, cells: &[(usize, usize)]) {
        let invalid_count = cells
            .iter()
            .filter(|&&(row, col)| row >= self.row_count() || col >= self.col_count())
            .count();
        self.selection = cells
            .iter()
            .copied()
            .filter(|&(row, col)| row < self.row_count() && col < self.col_count())
            .collect();
        self.selection.sort_unstable();
        self.selection.dedup();
        self.message = self.selection_status();
        if invalid_count > 0 {
            self.message
                .push_str(&format!(" (ignored {invalid_count} out-of-bounds cells)"));
        }
    }

    pub fn selection(&self) -> &[(usize, usize)] {
        &self.selection
    }

    pub fn selection_status(&self) -> String {
        let Some(&(first_row, first_col)) = self.selection.first() else {
            return "No cells selected (0 cells)".to_owned();
        };
        let min_col = self.selection.iter().map(|cell| cell.1).min().unwrap();
        let max_col = self.selection.iter().map(|cell| cell.1).max().unwrap();
        let last_row = self.selection.last().unwrap().0;
        let rectangular =
            self.selection.len() == (last_row - first_row + 1) * (max_col - min_col + 1);
        let addresses = if self.selection.len() == 1 {
            cell_name(first_row, first_col)
        } else if rectangular {
            format!(
                "{}:{}",
                cell_name(first_row, min_col),
                cell_name(last_row, max_col)
            )
        } else {
            self.selection
                .iter()
                .map(|&(row, col)| cell_name(row, col))
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            "{addresses} selected — {} {} selected",
            self.selection.len(),
            if self.selection.len() == 1 {
                "cell"
            } else {
                "cells"
            }
        )
    }

    /// Quoted TSV of the bounding rectangle, with blanks for unselected cells.
    pub fn selected_tsv(&self) -> Option<String> {
        let first_row = self.selection.first()?.0;
        let last_row = self.selection.last()?.0;
        let min_col = self.selection.iter().map(|cell| cell.1).min()?;
        let max_col = self.selection.iter().map(|cell| cell.1).max()?;
        Some(
            (first_row..=last_row)
                .map(|row| {
                    (min_col..=max_col)
                        .map(|col| {
                            if self.selection.binary_search(&(row, col)).is_ok() {
                                quote_tsv(&self.cell_text(row, col))
                            } else {
                                String::new()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\r\n"),
        )
    }

    pub fn copy_result(&mut self, result: Result<(), String>) {
        self.message = match result {
            Ok(()) => format!(
                "Copied {} {} as TSV",
                self.selection.len(),
                if self.selection.len() == 1 {
                    "cell"
                } else {
                    "cells"
                }
            ),
            Err(error) => format!("Copy failed: {error}"),
        };
    }

    /// Hint shown when an inline editor opens.
    pub fn editing_hint(&mut self, row: usize, col: usize) {
        self.message = format!(
            "Editing {} — Enter commits, Escape cancels",
            cell_name(row, col)
        );
    }

    /// Handles a row activation (double-click).
    pub fn activate_row(&mut self, row: usize) {
        self.message = if self.is_header_row(row) {
            "Headers are labels".to_owned()
        } else if self.is_total_row(row) {
            format!(
                "Totals are computed — grand total ${:.2}",
                self.grand_total()
            )
        } else if let Some(line) = row.checked_sub(1).and_then(|index| self.items.get(index)) {
            format!(
                "{}: {} x ${:.2}{}",
                line.item,
                line.qty,
                line.price,
                if line.taxable { " (taxed)" } else { "" }
            )
        } else {
            "No row selected".to_owned()
        };
    }

    /// Applies a committed edit, recomputes the derived cells, and updates the
    /// status line with the outcome.
    pub fn apply_edit(&mut self, row: usize, col: usize, value: &str) -> EditOutcome {
        let outcome = self.commit(row, col, value);
        self.message = outcome.status();
        outcome
    }

    /// Cell text with header and totals rows included (row 0 = header).
    pub fn cell_text(&self, row: usize, col: usize) -> String {
        if self.is_header_row(row) {
            return header_label(col).to_owned();
        }
        if self.is_total_row(row) {
            return match col {
                COL_ITEM => "Grand total".to_owned(),
                COL_TOTAL => format!("{:.2}", self.grand_total()),
                _ => String::new(),
            };
        }
        let Some(line) = row.checked_sub(1).and_then(|index| self.items.get(index)) else {
            return String::new();
        };
        match col {
            COL_ITEM => line.item.clone(),
            COL_QTY => line.qty.to_string(),
            COL_PRICE => format!("{:.2}", line.price),
            COL_TAXABLE => if line.taxable { "yes" } else { "no" }.to_owned(),
            COL_TOTAL => format!("{:.2}", line.total()),
            _ => String::new(),
        }
    }

    fn commit(&mut self, row: usize, col: usize, value: &str) -> EditOutcome {
        if col >= COL_COUNT || self.is_header_row(row) || self.is_total_row(row) || col == COL_TOTAL
        {
            return EditOutcome::ReadOnly { row, col };
        }
        let Some(line) = row
            .checked_sub(1)
            .and_then(|index| self.items.get_mut(index))
        else {
            return EditOutcome::ReadOnly { row, col };
        };
        match col {
            COL_ITEM => {
                let name = value.trim();
                if name.is_empty() {
                    return EditOutcome::Rejected {
                        row,
                        col,
                        reason: "item name cannot be empty",
                    };
                }
                if name == line.item {
                    return EditOutcome::Unchanged { row, col };
                }
                line.item = name.to_owned();
                EditOutcome::Committed {
                    row,
                    col,
                    value: name.to_owned(),
                }
            }
            COL_QTY => match value.trim().parse::<i32>() {
                Ok(qty) if (1..=MAX_QTY).contains(&qty) => {
                    if qty == line.qty {
                        return EditOutcome::Unchanged { row, col };
                    }
                    line.qty = qty;
                    EditOutcome::Committed {
                        row,
                        col,
                        value: qty.to_string(),
                    }
                }
                _ => EditOutcome::Rejected {
                    row,
                    col,
                    reason: "quantity must be a whole number between 1 and 999",
                },
            },
            COL_PRICE => match parse_price(value) {
                Some(price) => {
                    if (price - line.price).abs() < f64::EPSILON {
                        return EditOutcome::Unchanged { row, col };
                    }
                    line.price = price;
                    EditOutcome::Committed {
                        row,
                        col,
                        value: format!("{price:.2}"),
                    }
                }
                None => EditOutcome::Rejected {
                    row,
                    col,
                    reason: "price must be a number between 0 and 100000",
                },
            },
            COL_TAXABLE => match parse_boolean(value) {
                Some(taxable) => {
                    if taxable == line.taxable {
                        return EditOutcome::Unchanged { row, col };
                    }
                    line.taxable = taxable;
                    EditOutcome::Committed {
                        row,
                        col,
                        value: if taxable { "yes" } else { "no" }.to_owned(),
                    }
                }
                None => EditOutcome::Rejected {
                    row,
                    col,
                    reason: "taxable accepts yes/no",
                },
            },
            _ => EditOutcome::ReadOnly { row, col },
        }
    }
}

fn quote_tsv(value: &str) -> String {
    if value.contains(['\t', '\r', '\n', '"']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

impl DataGridModel for Sheet {
    fn row_count(&self) -> usize {
        self.data_rows() + 2
    }

    fn col_count(&self) -> usize {
        COL_COUNT
    }

    fn value_at(&self, row: usize, col: usize) -> String {
        self.cell_text(row, col)
    }

    fn get_attr(&self, row: usize, col: usize) -> Option<GridCellAttr> {
        let header = self.is_header_row(row);
        let totals = self.is_total_row(row);
        if header || totals {
            return Some(GridCellAttr {
                bg_color: Some(Color::rgb(0xEE, 0xEF, 0xF2)),
                font_bold: true,
                alignment: Some(if header {
                    TextAlignment::Center
                } else {
                    TextAlignment::Right
                }),
                ..GridCellAttr::default()
            });
        }
        match col {
            COL_QTY | COL_PRICE | COL_TOTAL => Some(GridCellAttr {
                alignment: Some(TextAlignment::Right),
                ..GridCellAttr::default()
            }),
            COL_TAXABLE => Some(GridCellAttr {
                alignment: Some(TextAlignment::Center),
                ..GridCellAttr::default()
            }),
            _ => None,
        }
    }

    fn get_editor(&self, row: usize, col: usize) -> Option<GridCellEditor> {
        if self.is_header_row(row) || self.is_total_row(row) {
            return None;
        }
        match col {
            COL_ITEM => Some(GridCellEditor::Text),
            COL_QTY => Some(GridCellEditor::Number {
                min: 1,
                max: MAX_QTY,
                step: 1,
            }),
            COL_PRICE => Some(GridCellEditor::Number {
                min: 0,
                max: MAX_PRICE as i32,
                step: 1,
            }),
            COL_TAXABLE => Some(GridCellEditor::Boolean),
            _ => None,
        }
    }

    fn set_value_at(&mut self, row: usize, col: usize, value: String) {
        // Backends that own the inline editor write the commit here; the
        // finished event then re-applies the same value through
        // `apply_edit`, which is idempotent and refreshes the status line.
        let _ = self.commit(row, col, &value);
    }
}

/// Spreadsheet-style cell name (`A1`, `B2`, …) for a sheet row and column.
pub fn cell_name(row: usize, col: usize) -> String {
    let column = (b'A' + (col % 26) as u8) as char;
    format!("{column}{}", row + 1)
}

/// Header label for a column index.
pub fn header_label(col: usize) -> &'static str {
    match col {
        COL_ITEM => "Item",
        COL_QTY => "Qty",
        COL_PRICE => "Price",
        COL_TAXABLE => "Taxable",
        COL_TOTAL => "Total",
        _ => "",
    }
}

fn parse_price(value: &str) -> Option<f64> {
    let cleaned: String = value
        .trim()
        .chars()
        .filter(|ch| *ch != '$' && *ch != ',')
        .collect();
    let price = cleaned.parse::<f64>().ok()?;
    if price.is_finite() && (0.0..=MAX_PRICE).contains(&price) {
        Some((price * 100.0).round() / 100.0)
    } else {
        None
    }
}

fn parse_boolean(value: &str) -> Option<bool> {
    match value.trim().to_lowercase().as_str() {
        "yes" | "true" | "y" | "1" => Some(true),
        "no" | "false" | "n" | "0" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_counts_unique_cells_and_formats_rectangles_and_gaps() {
        let mut sheet = Sheet::sample();
        sheet.select_range(&[(2, 1), (1, 0), (2, 0), (1, 1), (1, 1), (999, 0), (0, 5)]);
        assert_eq!(
            sheet.selection_status(),
            "A2:B3 selected — 4 cells selected"
        );
        assert_eq!(
            sheet.selected_tsv().as_deref(),
            Some("Standing desk\t2\r\nMonitor arm\t4")
        );
        sheet.select_range(&[(1, 0), (2, 1)]);
        assert_eq!(
            sheet.selection_status(),
            "A2, B3 selected — 2 cells selected"
        );
        assert_eq!(
            sheet.selected_tsv().as_deref(),
            Some("Standing desk\t\r\n\t4")
        );
        sheet.select_range(&[]);
        assert_eq!(sheet.selection_status(), "No cells selected (0 cells)");
        assert_eq!(sheet.selected_tsv(), None);
    }

    #[test]
    fn clipboard_quotes_embedded_table_delimiters_and_includes_computed_cells() {
        let mut sheet = Sheet::sample();
        sheet.apply_edit(1, COL_ITEM, "Desk\t\"wide\"\nblue");
        sheet.select_range(&[(1, COL_ITEM), (1, COL_QTY)]);
        assert_eq!(
            sheet.selected_tsv().as_deref(),
            Some("\"Desk\t\"\"wide\"\"\nblue\"\t2")
        );
        sheet.select_cell(5, COL_TOTAL);
        assert_eq!(
            sheet.selected_tsv(),
            Some(format!("{:.2}", sheet.grand_total()))
        );
        sheet.select_cell(0, COL_ITEM);
        assert_eq!(sheet.selected_tsv().as_deref(), Some("Item"));
    }

    #[test]
    fn sample_sheet_has_headers_data_and_totals() {
        let sheet = Sheet::sample();
        assert_eq!(sheet.row_count(), 6);
        assert_eq!(sheet.col_count(), COL_COUNT);
        assert_eq!(sheet.cell_text(0, COL_ITEM), "Item");
        assert_eq!(sheet.cell_text(0, COL_TOTAL), "Total");
        assert_eq!(sheet.cell_text(5, COL_ITEM), "Grand total");
        assert_eq!(
            sheet.cell_text(5, COL_TOTAL),
            format!("{:.2}", sheet.grand_total())
        );
        assert!(sheet.grand_total() > 0.0);
    }

    #[test]
    fn quantity_edit_recomputes_derived_cells() {
        let mut sheet = Sheet::sample();
        let before = sheet.grand_total();
        let outcome = sheet.apply_edit(1, COL_QTY, "5");
        assert!(outcome.committed(), "{outcome:?}");
        assert_eq!(sheet.items()[0].qty, 5);
        assert!(sheet.grand_total() > before);
        assert_eq!(
            sheet.cell_text(1, COL_TOTAL),
            format!("{:.2}", sheet.items()[0].total())
        );
        assert!(sheet.message().contains("Committed 5 to B2"));
    }

    #[test]
    fn invalid_quantity_is_rejected_and_keeps_the_value() {
        let mut sheet = Sheet::sample();
        let original = sheet.items()[0].qty;
        for rejected in ["0", "1000", "abc", ""] {
            let outcome = sheet.apply_edit(1, COL_QTY, rejected);
            assert!(
                matches!(outcome, EditOutcome::Rejected { .. }),
                "{rejected:?} -> {outcome:?}"
            );
            assert_eq!(sheet.items()[0].qty, original);
        }
        assert!(sheet.message().contains("quantity must be"));
    }

    #[test]
    fn empty_item_name_is_rejected() {
        let mut sheet = Sheet::sample();
        let outcome = sheet.apply_edit(1, COL_ITEM, "   ");
        assert!(matches!(outcome, EditOutcome::Rejected { .. }));
        assert_eq!(sheet.items()[0].item, "Standing desk");
    }

    #[test]
    fn price_accepts_currency_formatting() {
        let mut sheet = Sheet::sample();
        let outcome = sheet.apply_edit(2, COL_PRICE, "$1,234.50");
        assert!(outcome.committed(), "{outcome:?}");
        assert_eq!(sheet.items()[1].price, 1234.50);
        assert_eq!(
            sheet.cell_text(2, COL_TOTAL),
            format!("{:.2}", sheet.items()[1].total())
        );
    }

    #[test]
    fn taxable_toggle_changes_the_taxed_total() {
        let mut sheet = Sheet::sample();
        let taxed = sheet.items()[0].total();
        let outcome = sheet.apply_edit(1, COL_TAXABLE, "no");
        assert!(outcome.committed(), "{outcome:?}");
        assert!(!sheet.items()[0].taxable);
        assert!(sheet.items()[0].total() < taxed);
        assert_eq!(sheet.cell_text(1, COL_TAXABLE), "no");
    }

    #[test]
    fn totals_and_headers_are_read_only() {
        let mut sheet = Sheet::sample();
        for (row, col) in [
            (1, COL_TOTAL),
            (0, COL_ITEM),
            (5, COL_TOTAL),
            (1, COL_COUNT),
        ] {
            let outcome = sheet.apply_edit(row, col, "123");
            assert!(
                matches!(outcome, EditOutcome::ReadOnly { .. }),
                "({row},{col}) -> {outcome:?}"
            );
        }
    }

    #[test]
    fn unchanged_edit_reports_no_change() {
        let mut sheet = Sheet::sample();
        let outcome = sheet.apply_edit(1, COL_ITEM, "Standing desk");
        assert!(matches!(outcome, EditOutcome::Unchanged { .. }));
        assert!(sheet.message().contains("No change at A2"));
    }

    #[test]
    fn set_value_at_mirrors_apply_edit_for_backend_editors() {
        let mut sheet = Sheet::sample();
        sheet.set_value_at(3, COL_QTY, "7".to_owned());
        assert_eq!(sheet.items()[2].qty, 7);
        sheet.set_value_at(3, COL_QTY, "not-a-number".to_owned());
        assert_eq!(sheet.items()[2].qty, 7, "invalid commits keep the value");
    }

    #[test]
    fn attrs_and_editors_match_the_column_roles() {
        let sheet = Sheet::sample();
        let header = sheet.get_attr(0, COL_ITEM).expect("header attr");
        assert!(header.font_bold);
        assert_eq!(header.alignment, Some(TextAlignment::Center));
        let totals = sheet.get_attr(5, COL_TOTAL).expect("totals attr");
        assert!(totals.font_bold);
        assert_eq!(totals.alignment, Some(TextAlignment::Right));

        assert_eq!(sheet.get_editor(1, COL_ITEM), Some(GridCellEditor::Text));
        assert_eq!(
            sheet.get_editor(1, COL_QTY),
            Some(GridCellEditor::Number {
                min: 1,
                max: 999,
                step: 1
            })
        );
        assert_eq!(
            sheet.get_editor(1, COL_TAXABLE),
            Some(GridCellEditor::Boolean)
        );
        assert_eq!(sheet.get_editor(1, COL_TOTAL), None);
        assert_eq!(sheet.get_editor(0, COL_ITEM), None);
        assert_eq!(sheet.get_editor(5, COL_ITEM), None);
    }
}

#[cfg(test)]
mod csv_tests {
    use super::*;
    #[test]
    fn csv_roundtrip_and_validation() {
        let mut sheet = Sheet::sample();
        sheet.items[0].item = "Desk, \"large\"\nwhite".into();
        let bytes = sheet.to_csv().unwrap();
        let copy = Sheet::from_csv(&bytes).unwrap();
        assert_eq!(copy.items(), sheet.items());
        assert_eq!(copy.grand_total(), sheet.grand_total());
        assert!(Sheet::from_csv(b"item,qty,price,taxable\na,1,NaN,true\n").is_err());
        assert!(Sheet::from_csv(b"item,qty,price,taxable\na,-1,4,true\n").is_err());
        assert!(Sheet::from_csv(b"wrong,headers\na,b\n").is_err());
    }
}
