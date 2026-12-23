use std::{error, fmt, io};

#[derive(Debug)]
pub enum Error {
    InvalidInput(&'static str),
    Overflow,
    DateOutOfRange,
    FiscalBoundaryUnavailable { year: i32, month: u32, day: u32 },
    FutureDate,
    BackdateConfirmation,
    AlreadyOpen,
    RequestConflict,
    StaleRevision,
    EventUnavailable,
    MasterUnavailable,
    MasterDuplicate(&'static str),
    OpeningDuplicate,
    ProductionDuplicate,
    CartonShortage,
    MaterialShortage,
    SupplierDependency(&'static str),
    DispatchShortage,
    ArchivedDispatchStock,
    StockReconciliation(&'static str),
    ReferenceConflict,
    UnsupportedDatabase,
    InvalidSnapshot,
    InvalidWorkbook,
    BackupInProgress,
    ExportUnavailable,
    MigrationFailed(Box<Error>),
    Storage,
    Io(io::Error),
    Sql(rusqlite::Error),
    Serialization(serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalidInput",
            Self::Overflow => "overflow",
            Self::DateOutOfRange => "dateOutOfRange",
            Self::FiscalBoundaryUnavailable { .. } => "fiscalBoundaryUnavailable",
            Self::FutureDate => "futureDate",
            Self::BackdateConfirmation => "backdateConfirmation",
            Self::AlreadyOpen => "alreadyOpen",
            Self::RequestConflict => "requestConflict",
            Self::StaleRevision => "staleRevision",
            Self::EventUnavailable => "eventUnavailable",
            Self::MasterUnavailable => "masterUnavailable",
            Self::MasterDuplicate(_) => "masterDuplicate",
            Self::OpeningDuplicate => "openingDuplicate",
            Self::ProductionDuplicate => "productionDuplicate",
            Self::CartonShortage => "cartonShortage",
            Self::MaterialShortage => "materialShortage",
            Self::SupplierDependency(_) => "supplierDependency",
            Self::DispatchShortage => "dispatchShortage",
            Self::ArchivedDispatchStock => "archivedDispatchStock",
            Self::StockReconciliation(_) => "stockReconciliation",
            Self::ReferenceConflict => "referenceConflict",
            Self::UnsupportedDatabase => "unsupportedDatabase",
            Self::InvalidSnapshot => "invalidSnapshot",
            Self::InvalidWorkbook => "invalidWorkbook",
            Self::BackupInProgress => "backupInProgress",
            Self::ExportUnavailable => "exportUnavailable",
            Self::MigrationFailed(_) => "migrationFailed",
            Self::Storage | Self::Io(_) | Self::Sql(_) | Self::Serialization(_) => "storage",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidInput(message) => message,
            Self::Overflow => "The value exceeds the supported range.",
            Self::DateOutOfRange => {
                let (first, last) = crate::calendar::supported_dates();
                return write!(
                    f,
                    "This release supports {} through {} BS ({} through {} AD). Check the date and calendar. For a later date, use an ERP release that includes its published calendar.",
                    first.bs, last.bs, first.ad, last.ad,
                );
            }
            Self::FiscalBoundaryUnavailable { year, month, day } => {
                return write!(
                    f,
                    "The saved fiscal start date {year:04}-{month:02}-{day:02} BS does not exist. Choose a fiscal start day that exists in every supported year before issuing a reference for this period.",
                );
            }
            Self::FutureDate => "The business date is in the future in Nepal.",
            Self::BackdateConfirmation => "Review and confirm the backdated business date.",
            Self::AlreadyOpen => "This database is in use. Close the other ERP instance and reopen the app.",
            Self::RequestConflict => "This request ID was already used with different input.",
            Self::StaleRevision => "The record changed. Reload it and review the change again.",
            Self::EventUnavailable => "The event is missing, voided or already reversed.",
            Self::MasterUnavailable => "The master record is missing or archived.",
            Self::MasterDuplicate(message) => message,
            Self::OpeningDuplicate => "An opening entry already exists. Review its history and correct the existing entry.",
            Self::ProductionDuplicate => "Production already exists for this department and date. Edit the existing record or select another date.",
            Self::MaterialShortage => "Review and confirm the shortage in the material consumption preview.",
            Self::SupplierDependency(message) => message,
            Self::CartonShortage => "Review the carton shortage in the production preview and confirm before posting.",
            Self::DispatchShortage => "Review and confirm the finished-stock shortage in the dispatch preview.",
            Self::ArchivedDispatchStock => "Review and confirm the archived stock in the dispatch preview.",
            Self::StockReconciliation(message) => message,
            Self::ReferenceConflict => "A posted reference already exists.",
            Self::UnsupportedDatabase => "This database version or schema is incompatible with this app.",
            Self::InvalidSnapshot => "The backup could not be verified.",
            Self::InvalidWorkbook => "The workbook could not be generated or verified.",
            Self::BackupInProgress => "A recovery backup is already being created.",
            Self::ExportUnavailable => "The background export worker is unavailable. Reopen the app to retry.",
            Self::MigrationFailed(_) => "The database upgrade failed. The prior database and recovery copy are preserved.",
            Self::Storage | Self::Io(_) | Self::Sql(_) | Self::Serialization(_) => "The database operation could not be completed. Check available space and access to the app data directory.",
        })
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Sql(error) => Some(error),
            Self::Serialization(error) => Some(error),
            Self::MigrationFailed(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}
