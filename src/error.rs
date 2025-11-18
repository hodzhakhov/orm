use crate::{data::DataType, object::Schema, ObjectId};

use thiserror::Error;

////////////////////////////////////////////////////////////////////////////////

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    NotFound(Box<NotFoundError>),
    #[error(transparent)]
    UnexpectedType(Box<UnexpectedTypeError>),
    #[error(transparent)]
    MissingColumn(Box<MissingColumnError>),
    #[error("database is locked")]
    LockConflict,
    #[error("storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error>),
}

impl From<rusqlite::Error> for Error {
    fn from(err: rusqlite::Error) -> Self {
        match err {
            rusqlite::Error::SqliteFailure(inner, _)
                if inner.code == rusqlite::ErrorCode::DatabaseBusy =>
            {
                Self::LockConflict
            }
            err => Self::Storage(Box::new(err)),
        }
    }
}

////////////////////////////////////////////////////////////////////////////////

#[derive(Error, Debug)]
#[error("object is not found: type '{type_name}', id {object_id:?}")]
pub struct NotFoundError {
    pub object_id: ObjectId,
    pub type_name: &'static str,
}

impl NotFoundError {
    pub fn new(object_id: ObjectId, type_name: &'static str) -> Self {
        Self {
            object_id,
            type_name,
        }
    }
}

////////////////////////////////////////////////////////////////////////////////

#[derive(Error, Debug)]
#[error(
    "invalid type for {type_name}::{attr_name}: expected equivalent of {expected_type:?}, \
    got {got_type} (table: {table_name}, column: {column_name})"
)]
pub struct UnexpectedTypeError {
    pub type_name: &'static str,
    pub attr_name: &'static str,
    pub table_name: &'static str,
    pub column_name: &'static str,
    pub expected_type: DataType,
    pub got_type: String,
}

////////////////////////////////////////////////////////////////////////////////

#[derive(Error, Debug)]
#[error(
    "missing a column for {type_name}::{attr_name} \
    (table: {table_name}, column: {column_name})"
)]
pub struct MissingColumnError {
    pub type_name: &'static str,
    pub attr_name: &'static str,
    pub table_name: &'static str,
    pub column_name: &'static str,
}

////////////////////////////////////////////////////////////////////////////////

fn match_pattern_missing_error(
    pattern: &str,
    text: &str,
    schema: &Schema,
) -> Option<MissingColumnError> {
    if let Some(start) = text.find(pattern) {
        let column_name = text[(pattern.len() + start)..].trim();
        for data in schema.attrs {
            if data.column_name == column_name {
                return Some(MissingColumnError {
                    type_name: schema.type_name,
                    attr_name: data.name,
                    table_name: schema.table_name,
                    column_name: data.column_name,
                });
            }
        }
    }
    None
}

pub fn get_missing_column_error(text: &str, schema: &Schema) -> Option<MissingColumnError> {
    let err_1 = match_pattern_missing_error("no such column:", text, schema);
    if err_1.is_some() {
        return err_1;
    }
    let err_2 = match_pattern_missing_error("has no column named", text, schema);
    if err_2.is_some() {
        return err_2;
    }
    None
}

pub type Result<T> = std::result::Result<T, Error>;
