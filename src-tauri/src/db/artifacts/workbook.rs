use std::path::Path;

use calamine::{Data, Reader, Xlsx, open_workbook};
use rust_xlsxwriter::{Format, Workbook, Worksheet, XlsxError};

use super::{ArtifactMetadata, export::EXPORT_FORMAT_VERSION};
use crate::{
    Error, Result,
    db::{master::Region, reporting::ReportSummary},
};

const META: &str = "Metadata";
const OVERVIEW: &str = "Overview";
const CUSTOMERS: &str = "Customer Balances";
const REGIONS: &str = "Regional Balances";
const SUPPLIERS: &str = "Supplier Balances";
const FINISHED: &str = "Finished Stock";
const MATERIAL: &str = "Material Stock";

impl From<XlsxError> for Error {
    fn from(_: XlsxError) -> Self {
        Self::InvalidWorkbook
    }
}

pub(super) fn build(
    metadata: &ArtifactMetadata,
    report: ReportSummary,
    db: &rusqlite::Connection,
    at: i64,
) -> Result<Workbook> {
    let mut book = Workbook::new();
    sheet(&mut book, META, ["Key", "Value"], metadata_rows(metadata))?;
    super::workbook_data::append(&mut book, db, at, &report)?;
    let activity = report.customer_activity;
    let financial = report.financial;
    sheet(
        &mut book,
        OVERVIEW,
        ["All-time metric", "Exact value"],
        [
            ["Net sales (NPR)", &activity.net_sales.to_string()],
            [
                "Actual customer receipts (NPR)",
                &activity.actual_cash.to_string(),
            ],
            ["Cash refunds (NPR)", &activity.cash_refunds.to_string()],
            [
                "Customer outstanding (NPR)",
                &report.customer_balances.current.outstanding.to_string(),
            ],
            [
                "Customer advances (NPR)",
                &report.customer_balances.current.advance.to_string(),
            ],
            [
                "Supplier payable (NPR)",
                &report.supplier_balances.current.outstanding.to_string(),
            ],
            [
                "Supplier advances (NPR)",
                &report.supplier_balances.current.advance.to_string(),
            ],
            [
                "Sales-based estimated gross margin (NPR)",
                &financial.sales_based_estimated_gross_margin.to_string(),
            ],
            [
                "Known realised estimated gross margin (NPR)",
                &financial.realised_estimated_gross_margin.known.to_string(),
            ],
            [
                "Known realised estimate after packing (NPR)",
                &financial
                    .realised_estimated_gross_margin_less_packing
                    .known
                    .to_string(),
            ],
            [
                "Cash with unknown estimate (NPR)",
                &financial
                    .realised_estimated_gross_margin
                    .unknown_cash
                    .to_string(),
            ],
            [
                "Waiver with unknown estimate (NPR)",
                &financial
                    .realised_estimated_gross_margin
                    .unknown_waiver
                    .to_string(),
            ],
            [
                "Returns with unknown cost (pairs)",
                &financial.unknown_return_cost_pairs,
            ],
            [
                "Shoe production (pairs)",
                &report.shoes.total_pairs.to_string(),
            ],
            [
                "Unpaid shoe production (pairs)",
                &report.shoes.unpaid_pairs.to_string(),
            ],
            [
                "Upper production (pairs)",
                &report.uppers.total_pairs.to_string(),
            ],
            [
                "Unpaid upper production (pairs)",
                &report.uppers.unpaid_pairs.to_string(),
            ],
            [
                "Shoe department cash (NPR)",
                &financial.payments.shoe.to_string(),
            ],
            [
                "Upper department cash (NPR)",
                &financial.payments.upper.to_string(),
            ],
            [
                "Packing department cash (NPR)",
                &financial.payments.packing.to_string(),
            ],
        ],
    )?;
    sheet(
        &mut book,
        CUSTOMERS,
        [
            "Customer ID",
            "Customer",
            "Collection location",
            "Region",
            "Outstanding (NPR)",
            "Advance (NPR)",
        ],
        report.customers.into_iter().map(|row| {
            [
                row.customer.id.to_string(),
                row.customer.name,
                row.customer.collection_location.name,
                region(row.customer.collection_location.region).to_owned(),
                row.balances.current.outstanding.to_string(),
                row.balances.current.advance.to_string(),
            ]
        }),
    )?;
    sheet(
        &mut book,
        REGIONS,
        ["Region", "Outstanding (NPR)", "Advance (NPR)"],
        report.regions.into_iter().map(|row| {
            [
                region(row.region).to_owned(),
                row.balances.current.outstanding.to_string(),
                row.balances.current.advance.to_string(),
            ]
        }),
    )?;
    sheet(
        &mut book,
        SUPPLIERS,
        [
            "Supplier ID",
            "Supplier",
            "Location",
            "Payable (NPR)",
            "Advance (NPR)",
        ],
        report.suppliers.into_iter().map(|row| {
            [
                row.supplier.id.to_string(),
                row.supplier.name,
                row.supplier.location_name.unwrap_or_default(),
                row.balances.current.outstanding.to_string(),
                row.balances.current.advance.to_string(),
            ]
        }),
    )?;
    sheet(
        &mut book,
        FINISHED,
        [
            "Article ID",
            "Article",
            "Colour ID",
            "Colour",
            "Cartons",
            "Unpacked pairs",
            "Sellable pairs",
            "Damaged pairs",
        ],
        report.finished_stock.into_iter().map(|row| {
            [
                row.variant.article_id.to_string(),
                row.variant.article_number,
                row.variant.colour_id.to_string(),
                row.variant.colour_name,
                row.balance.packed_cartons.to_string(),
                row.balance.unpacked_pairs.to_string(),
                row.balance.sellable_pairs.to_string(),
                row.balance.damaged_pairs.to_string(),
            ]
        }),
    )?;
    sheet(
        &mut book,
        MATERIAL,
        [
            "Material ID",
            "Material",
            "Unit",
            "On hand",
            "Minimum",
            "Below minimum",
            "Negative",
        ],
        report.material_stock.into_iter().map(|row| {
            [
                row.level.material_id.to_string(),
                row.material.name,
                row.material.unit_name,
                row.level.quantity.to_string(),
                row.level.minimum_stock.to_string(),
                row.level.below_minimum.to_string(),
                row.level.negative.to_string(),
            ]
        }),
    )?;
    Ok(book)
}

fn region(region: Region) -> &'static str {
    match region {
        Region::East => "East",
        Region::West => "West",
        Region::Others => "Others",
        Region::NotGiven => "NG",
    }
}

fn metadata_rows(metadata: &ArtifactMetadata) -> [[String; 2]; 6] {
    [
        [
            "exportFormatVersion".into(),
            EXPORT_FORMAT_VERSION.to_string(),
        ],
        ["schemaVersion".into(), metadata.schema_version.to_string()],
        ["dataRevision".into(), metadata.data_revision.clone()],
        ["databaseId".into(), metadata.origin.database_id.to_string()],
        [
            "restoreGeneration".into(),
            metadata.origin.restore_generation.to_string(),
        ],
        ["generatedAtUtc".into(), metadata.generated_at_utc.clone()],
    ]
}

pub(super) fn sheet<const C: usize>(
    book: &mut Workbook,
    name: &str,
    headers: [&str; C],
    rows: impl IntoIterator<Item = [impl AsRef<str>; C]>,
) -> Result<()> {
    let sheet = book
        .add_worksheet()
        .set_name(name)?
        .set_freeze_panes(1, 0)?;
    let bold = Format::new().set_bold();
    for (column, header) in headers.into_iter().enumerate() {
        sheet.write_string_with_format(0, column as u16, header, &bold)?;
        let width = if matches!(name, META | OVERVIEW) {
            50
        } else {
            (header.len() + 3).max(24)
        };
        let width = if header.ends_with(" ID") { 39 } else { width };
        sheet.set_column_width(column as u16, width as u32)?;
    }
    let mut last_row = 0u32;
    for row in rows {
        last_row += 1;
        write_row(sheet, last_row, row)?;
    }
    sheet.autofilter(0, 0, last_row, (C - 1) as u16)?;
    Ok(())
}

fn write_row<const C: usize>(
    sheet: &mut Worksheet,
    row: u32,
    cells: [impl AsRef<str>; C],
) -> Result<()> {
    for (column, cell) in cells.iter().enumerate() {
        // Explicit OOXML strings preserve identifiers and never interpret input as formulas.
        sheet.write_string(row, column as u16, cell.as_ref())?;
    }
    Ok(())
}

pub(super) fn verify(path: &Path, metadata: &ArtifactMetadata) -> Result<()> {
    let mut book: Xlsx<_> = open_workbook(path).map_err(|_| Error::InvalidWorkbook)?;
    super::workbook_data::verify_sheets(&mut book)?;
    let keys = book
        .worksheet_range(META)
        .map_err(|_| Error::InvalidWorkbook)?;
    if keys.get_size() != (7, 2) {
        return Err(Error::InvalidWorkbook);
    }
    for (index, [key, value]) in metadata_rows(metadata).into_iter().enumerate() {
        let row = (index + 1) as u32;
        if keys.get_value((row, 0)) != Some(&Data::String(key))
            || keys.get_value((row, 1)) != Some(&Data::String(value))
        {
            return Err(Error::InvalidWorkbook);
        }
    }
    for (name, header) in [
        (OVERVIEW, "All-time metric"),
        (CUSTOMERS, "Customer ID"),
        (REGIONS, "Region"),
        (SUPPLIERS, "Supplier ID"),
        (FINISHED, "Article ID"),
        (MATERIAL, "Material ID"),
    ] {
        let report = book
            .worksheet_range(name)
            .map_err(|_| Error::InvalidWorkbook)?;
        if report.get_value((0, 0)) != Some(&Data::String(header.into())) {
            return Err(Error::InvalidWorkbook);
        }
    }
    Ok(())
}
