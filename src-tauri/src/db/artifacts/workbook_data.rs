use calamine::{Reader, Xlsx};
use rusqlite::{Connection, types::ValueRef};
use rust_xlsxwriter::{Format, Workbook};
use serde::Serialize;
use std::io::{Read, Seek};

use super::workbook::sheet;
use crate::{
    Error, Result,
    db::reporting::{GlobalLedger, LedgerView, ReportSummary, project_ledger, project_supplier},
};

const LEGACY_RAW_TABLES: &[&str] = &[
    "master_entities",
    "fiscal_policies",
    "articles",
    "article_colours",
    "locations",
    "customers",
    "customer_branches",
    "customer_phones",
    "customer_article_prices",
    "suppliers",
    "materials",
    "material_units",
    "posted_events",
    "opening_inventory_writes",
    "opening_accounts",
    "inventory_movements",
    "dispatches",
    "dispatch_lines",
    "dispatch_stock_movements",
    "dispatch_obligations",
    "dispatch_cancellations",
    "customer_receipts",
    "customer_allocations",
    "customer_receipt_metadata_corrections",
    "customer_receipt_financial_corrections",
    "customer_allocation_replay",
    "customer_returns",
    "customer_return_lines",
    "customer_return_voids",
    "customer_return_obligation_effects",
    "customer_return_cash_effects",
    "customer_return_advances",
    "customer_refunds",
    "customer_refund_sources",
    "production_writes",
    "production_lines",
    "production_stock_movements",
    "wage_payments",
    "wage_settlements",
    "wage_settlement_coverage",
    "supplier_material_writes",
    "material_transaction_lines",
    "supplier_allocations",
];

const CORRECTION_RAW_TABLES: &[&str] = &[
    "dispatch_edits",
    "dispatch_allocation_replay",
    "dispatch_advance_amendments",
    "customer_return_replay",
    "customer_refund_corrections",
    "customer_refund_correction_sources",
    "customer_opening_reconciliations",
    "supplier_opening_reconciliations",
    "supplier_allocation_versions",
    "supplier_allocation_replay",
    "dispatch_stock_reconciliations",
    "customer_receipt_date_corrections",
    "historical_dispatch_posts",
    "historical_supplier_writes",
];

fn raw_tables() -> impl Iterator<Item = &'static str> {
    LEGACY_RAW_TABLES
        .iter()
        .chain(CORRECTION_RAW_TABLES)
        .copied()
}

const REPORT_TABS: &[&str] = &[
    "Sales History",
    "Customer Ledger",
    "Supplier Ledger",
    "Shoe Production",
    "Upper Production",
    "Department Payments",
    "Audit",
    "Long Text",
];

pub(super) fn verify_sheets<R: Read + Seek>(book: &mut Xlsx<R>) -> Result<()> {
    let mut names = book.sheet_names().to_vec();
    names.retain(|name| {
        !matches!(
            name.as_str(),
            "Metadata"
                | "Overview"
                | "Customer Balances"
                | "Regional Balances"
                | "Supplier Balances"
                | "Finished Stock"
                | "Material Stock"
        )
    });
    if names.len() != REPORT_TABS.len() + raw_tables().count() {
        return Err(Error::InvalidWorkbook);
    }
    for name in REPORT_TABS.iter().copied().map(str::to_owned).chain(
        raw_tables()
            .enumerate()
            .map(|(index, name)| raw_tab(index, name)),
    ) {
        let range = book
            .worksheet_range(&name)
            .map_err(|_| Error::InvalidWorkbook)?;
        if range.is_empty() {
            return Err(Error::InvalidWorkbook);
        }
    }
    Ok(())
}

fn raw_tab(index: usize, table: &str) -> String {
    format!("D{:02} {}", index + 1, &table[..table.len().min(27)])
}

pub(super) fn append(
    book: &mut Workbook,
    db: &Connection,
    at: i64,
    report: &ReportSummary,
) -> Result<()> {
    let all = Default::default();
    let GlobalLedger::Sales(sales) = project_ledger(db, &all, LedgerView::Sales)? else {
        return Err(Error::Storage);
    };
    sheet(
        book,
        "Sales History",
        [
            "Event ID",
            "Reference",
            "Date AD",
            "Date BS",
            "Customer ID",
            "Customer",
            "Branch",
            "Articles",
            "Effective",
            "Pairs",
            "Sales (NPR)",
            "Estimated cost (NPR)",
            "Estimated margin (NPR)",
        ],
        sales.into_iter().map(|row| {
            let sale = row.sale;
            [
                sale.event_id.to_string(),
                sale.reference,
                sale.dates.ad,
                sale.dates.bs,
                sale.customer_id.to_string(),
                sale.customer_name,
                sale.branch_name.unwrap_or_default(),
                sale.article_numbers,
                sale.effective.to_string(),
                sale.pairs.to_string(),
                sale.revenue.to_string(),
                row.estimated_cost.to_string(),
                row.estimated_gross_margin.to_string(),
            ]
        }),
    )?;

    let GlobalLedger::CustomerActivity(customers) =
        project_ledger(db, &all, LedgerView::CustomerActivity)?
    else {
        return Err(Error::Storage);
    };
    sheet(
        book,
        "Customer Ledger",
        [
            "Customer ID",
            "Customer",
            "Event ID",
            "Reference",
            "Date AD",
            "Date BS",
            "Activity",
            "Charged (NPR)",
            "Cash received (NPR)",
            "Refunded (NPR)",
            "Return credit (NPR)",
            "Waived (NPR)",
            "Advance applied (NPR)",
            "Outstanding (NPR)",
            "Advance (NPR)",
            "Realised estimate change (NPR)",
            "Unknown cash (NPR)",
            "Unknown waiver (NPR)",
        ],
        customers.into_iter().flat_map(|customer| {
            customer.entries.into_iter().map(move |row| {
                [
                    customer.customer_id.to_string(),
                    customer.customer_name.clone(),
                    row.event_id.to_string(),
                    row.reference,
                    row.dates.ad,
                    row.dates.bs,
                    label(row.kind),
                    row.charged.to_string(),
                    row.cash_received.to_string(),
                    row.cash_refunded.to_string(),
                    row.return_credit.to_string(),
                    row.waived.to_string(),
                    row.advance_applied.to_string(),
                    row.balance.outstanding.to_string(),
                    row.balance.advance.to_string(),
                    row.realised_margin_change.to_string(),
                    row.unknown_cash.to_string(),
                    row.unknown_waiver.to_string(),
                ]
            })
        }),
    )?;

    let mut supplier_rows = Vec::new();
    for entry in &report.suppliers {
        let supplier = project_supplier(db, entry.supplier.id, at, &all)?;
        supplier_rows.extend(supplier.rows.into_iter().map(|row| {
            [
                supplier.supplier.id.to_string(),
                supplier.supplier.name.clone(),
                row.source.posting.reference,
                row.dates.ad,
                row.dates.bs,
                label(row.kind),
                row.amount.to_string(),
                row.allocated.to_string(),
                row.balance.outstanding.to_string(),
                row.balance.advance.to_string(),
            ]
        }));
    }
    sheet(
        book,
        "Supplier Ledger",
        [
            "Supplier ID",
            "Supplier",
            "Reference",
            "Date AD",
            "Date BS",
            "Activity",
            "Amount (NPR)",
            "Allocated (NPR)",
            "Payable (NPR)",
            "Advance (NPR)",
        ],
        supplier_rows,
    )?;

    for (name, view) in [
        ("Shoe Production", LedgerView::Shoes),
        ("Upper Production", LedgerView::Uppers),
    ] {
        let GlobalLedger::Production(history) = project_ledger(db, &all, view)? else {
            return Err(Error::Storage);
        };
        sheet(
            book,
            name,
            [
                "Event ID",
                "Reference",
                "Date AD",
                "Date BS",
                "Pairs",
                "Settlement reference",
            ],
            history.records.into_iter().map(|row| {
                [
                    row.source.posting.event_id.to_string(),
                    row.source.posting.reference,
                    row.source.business_date,
                    row.business_date_bs,
                    row.total_pairs.to_string(),
                    row.settlement
                        .map(|item| item.source.posting.reference)
                        .unwrap_or_default(),
                ]
            }),
        )?;
    }

    let GlobalLedger::WagePayments(payments) = project_ledger(db, &all, LedgerView::WagePayments)?
    else {
        return Err(Error::Storage);
    };
    sheet(
        book,
        "Department Payments",
        [
            "Event ID",
            "Reference",
            "Date AD",
            "Date BS",
            "Department",
            "Cash (NPR)",
            "Type",
            "Notes",
            "Reversed",
        ],
        payments.into_iter().map(|row| {
            let payment = row.version;
            [
                payment.source.posting.event_id.to_string(),
                payment.source.posting.reference,
                payment.dates.ad,
                payment.dates.bs,
                label(payment.department),
                payment.payment.amount.to_string(),
                label(payment.payment.payment_type),
                payment.payment.notes.unwrap_or_default(),
                payment.reversed.to_string(),
            ]
        }),
    )?;

    let mut overflow = Vec::new();
    raw(
        book,
        db,
        "Audit",
        "SELECT a.*, w.posted_at_utc FROM audit_log a JOIN write_requests w USING (revision) ORDER BY a.revision",
        &mut overflow,
    )?;
    for (index, table) in raw_tables().enumerate() {
        raw(
            book,
            db,
            &raw_tab(index, table),
            &format!("SELECT * FROM {table} ORDER BY rowid"),
            &mut overflow,
        )?;
    }
    sheet(
        book,
        "Long Text",
        ["Sheet", "Excel row", "Column", "Part", "Text"],
        overflow,
    )?;
    Ok(())
}

fn label(value: impl Serialize) -> String {
    // These report fields are serialized unit enums.
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn raw(
    book: &mut Workbook,
    db: &Connection,
    name: &str,
    sql: &str,
    overflow: &mut Vec<[String; 5]>,
) -> Result<()> {
    let mut query = db.prepare(sql)?;
    let sheet = book
        .add_worksheet()
        .set_name(name)?
        .set_freeze_panes(1, 0)?;
    let bold = Format::new().set_bold();
    let headers: Vec<_> = query.column_names().map(str::to_owned).collect();
    let columns = headers.len();
    for (index, column) in headers.iter().enumerate() {
        sheet.set_column_width(index as u16, (column.len() + 4).clamp(18, 40) as u32)?;
        sheet.write_string_with_format(0, index as u16, column, &bold)?;
    }
    let mut rows = query.query([])?;
    let mut index = 0u32;
    while let Some(row) = rows.next()? {
        index += 1;
        for (col, header) in headers.iter().enumerate() {
            match row.get_ref(col)? {
                ValueRef::Null => continue,
                ValueRef::Integer(integer) => {
                    sheet.write_string(index, col as u16, integer.to_string())?
                }
                ValueRef::Text(text) => {
                    let text = std::str::from_utf8(text).map_err(|_| Error::InvalidWorkbook)?;
                    if text.encode_utf16().count() <= 32_767 {
                        sheet.write_string(index, col as u16, text)?
                    } else {
                        let mut start = 0;
                        let mut part = 1;
                        for (end, _) in text.char_indices().skip(16_000).step_by(16_000) {
                            overflow.push([
                                name.into(),
                                (index + 1).to_string(),
                                header.clone(),
                                part.to_string(),
                                text[start..end].into(),
                            ]);
                            start = end;
                            part += 1;
                        }
                        overflow.push([
                            name.into(),
                            (index + 1).to_string(),
                            header.clone(),
                            part.to_string(),
                            text[start..].into(),
                        ]);
                        sheet.write_string(index, col as u16, "[See Long Text sheet]")?
                    }
                }
                _ => return Err(Error::InvalidWorkbook),
            };
        }
    }
    sheet.autofilter(0, 0, index, (columns - 1) as u16)?;
    Ok(())
}
