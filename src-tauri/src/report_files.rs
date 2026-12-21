use std::{fs, io::Write, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use good_luck_footwear_erp::{Error, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const MAX_ENCODED_BYTES: usize = 96 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Pdf,
    Png,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportFiles {
    format: ReportFormat,
    pages: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReport {
    directory: String,
    files: Vec<String>,
}

pub fn save(root: &Path, input: ReportFiles) -> Result<SavedReport> {
    let count = input.pages.len();
    if count == 0
        || count > 512
        || matches!(input.format, ReportFormat::Pdf) && count != 1
        || input
            .pages
            .iter()
            .try_fold(0usize, |total, page| total.checked_add(page.len()))
            .is_none_or(|bytes| bytes > MAX_ENCODED_BYTES)
    {
        return Err(Error::InvalidInput(
            "The report exceeds the export size limit. Choose a shorter period.",
        ));
    }
    fs::create_dir_all(root)?;
    if !root.symlink_metadata()?.file_type().is_dir() {
        return Err(Error::Storage);
    }
    let pending = tempfile::tempdir_in(root)?;
    let mut files = Vec::with_capacity(count);
    for (index, encoded) in input.pages.into_iter().enumerate() {
        let bytes = STANDARD
            .decode(encoded)
            .map_err(|_| Error::InvalidInput("The generated report could not be decoded."))?;
        let name = match input.format {
            ReportFormat::Pdf if bytes.starts_with(b"%PDF-") => "report.pdf".to_owned(),
            ReportFormat::Png if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => {
                format!("page-{:03}.png", index + 1)
            }
            _ => {
                return Err(Error::InvalidInput(
                    "The generated report format is invalid.",
                ));
            }
        };
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(pending.path().join(&name))?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        files.push(name);
    }
    let destination = root.join(format!("report-{}", Uuid::new_v4()));
    fs::rename(pending.path(), &destination)?;
    Ok(SavedReport {
        directory: destination.to_string_lossy().into_owned(),
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_page_leaves_no_partial_report_directory() {
        let temp = tempfile::tempdir().unwrap();
        let result = save(
            temp.path(),
            ReportFiles {
                format: ReportFormat::Png,
                pages: vec![
                    STANDARD.encode(b"\x89PNG\r\n\x1a\n"),
                    STANDARD.encode(b"invalid"),
                ],
            },
        );
        assert!(result.is_err());
        assert_eq!(temp.path().read_dir().unwrap().count(), 0);
    }
}
