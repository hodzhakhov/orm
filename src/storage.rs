use crate::{
    data::{DataType, Value},
    error::{get_missing_column_error, NotFoundError, Result, UnexpectedTypeError},
    object::Schema,
    Error::{MissingColumn, NotFound, UnexpectedType},
    ObjectId,
};

use rusqlite::OptionalExtension;

use std::{borrow::Cow, fmt::Write};

////////////////////////////////////////////////////////////////////////////////

pub type Row<'a> = Vec<Value<'a>>;
pub type RowSlice<'a> = [Value<'a>];

////////////////////////////////////////////////////////////////////////////////

pub(crate) trait StorageTransaction {
    fn table_exists(&self, table: &str) -> Result<bool>;
    fn create_table(&self, schema: &Schema) -> Result<()>;

    fn insert_row(&self, schema: &Schema, row: &RowSlice) -> Result<ObjectId>;
    fn update_row(&self, id: ObjectId, schema: &Schema, row: &RowSlice) -> Result<()>;
    fn select_row(&self, id: ObjectId, schema: &Schema) -> Result<Row<'static>>;
    fn delete_row(&self, id: ObjectId, schema: &Schema) -> Result<()>;

    fn commit(&self) -> Result<()>;
    fn rollback(&self) -> Result<()>;
}

impl<'a> StorageTransaction for rusqlite::Transaction<'a> {
    fn table_exists(&self, table: &str) -> Result<bool> {
        let exists = self
            .prepare("SELECT 1 FROM sqlite_master WHERE name = ?")?
            .query_row([table], |_| Ok(()))
            .optional()?
            .is_some();
        Ok(exists)
    }

    fn create_table(&self, schema: &Schema) -> Result<()> {
        let mut query = format!(
            "CREATE TABLE IF NOT EXISTS {} (id INTEGER PRIMARY KEY AUTOINCREMENT",
            schema.table_name
        );
        let mut end = "".to_string();
        for data in schema.attrs {
            end.push_str(", ");
            end.push_str(data.column_name);
            end.push(' ');
            end.push_str(data.name);
        }
        query.push_str(end.as_str());
        query.push(')');
        self.execute(&query, [])?;
        Ok(())
    }

    fn insert_row(&self, schema: &Schema, row: &RowSlice) -> Result<ObjectId> {
        if row.is_empty() {
            self.execute(
                &format!("INSERT INTO {} DEFAULT VALUES", schema.table_name),
                [],
            )?;
        } else {
            let columns = schema
                .attrs
                .iter()
                .map(|attr| attr.column_name)
                .collect::<Vec<_>>()
                .join(",");
            let values = std::iter::repeat("?")
                .take(row.len())
                .collect::<Vec<_>>()
                .join(",");
            let params = row.iter().map(|val| val.as_sql()).collect::<Vec<_>>();

            let query = format!(
                "INSERT INTO {}({}) VALUES ({})",
                schema.table_name, columns, values
            );

            let res = self.execute(&query, &params as &[_]);
            if res.is_err() {
                if let Some(error) =
                    get_missing_column_error(res.err().unwrap().to_string().as_str(), schema)
                {
                    return Err(MissingColumn(Box::new(error)));
                }
            }
        }

        let id = self.last_insert_rowid();
        Ok(id.into())
    }

    fn update_row(&self, id: ObjectId, schema: &Schema, row: &RowSlice) -> Result<()> {
        if schema.attrs.is_empty() {
            return Ok(());
        }

        let mut query = format!(
            "UPDATE {} SET {} = ?",
            schema.table_name, schema.attrs[0].column_name
        );
        for attr in schema.attrs.iter().skip(1) {
            write!(query, ", {} = ?", attr.column_name).unwrap();
        }
        query.push_str("WHERE id = ?");
        let mut params = row.iter().map(|val| val.as_sql()).collect::<Vec<_>>();
        let bind = id.into_i64();
        params.push(&bind);
        self.execute(&query, &params as &[_])?;
        Ok(())
    }

    fn select_row(&self, id: ObjectId, schema: &Schema) -> Result<Row<'static>> {
        let mut query = "SELECT ".to_string();

        if let Some(attr) = schema.attrs.first() {
            write!(query, "{}", attr.column_name).unwrap();
        } else {
            query.push('1');
        }

        for attr in schema.attrs.iter().skip(1) {
            write!(query, ", {}", attr.column_name).unwrap();
        }

        write!(query, " FROM {} WHERE id = ?", schema.table_name).unwrap();

        let select = move || {
            self.prepare(&query)?.query_row([id.into_i64()], |sqlrow| {
                let mut row = Row::with_capacity(schema.attrs.len());
                for (i, attr) in schema.attrs.iter().enumerate() {
                    row.push(match attr.data_type {
                        DataType::String => Value::String(Cow::Owned(sqlrow.get(i)?)),
                        DataType::Bytes => Value::Bytes(Cow::Owned(sqlrow.get(i)?)),
                        DataType::Int64 => Value::Int64(sqlrow.get(i)?),
                        DataType::Float64 => Value::Float64(sqlrow.get(i)?),
                        DataType::Bool => Value::Bool(sqlrow.get::<_, i64>(i)? > 0),
                    });
                }
                Ok(row)
            })
        };

        let res = select();
        if let Ok(x) = res {
            return Ok(x);
        }

        match res.err().unwrap() {
            rusqlite::Error::InvalidColumnType(i, _, got_type) => {
                return Err(UnexpectedType(Box::new(UnexpectedTypeError {
                    type_name: schema.type_name,
                    attr_name: schema.attrs[i].name,
                    table_name: schema.table_name,
                    column_name: schema.attrs[i].column_name,
                    expected_type: schema.attrs[i].data_type,
                    got_type: got_type.to_string(),
                })));
            }
            rusqlite::Error::SqliteFailure(_, text) => {
                return Err(MissingColumn(Box::new(
                    get_missing_column_error(text.unwrap().as_str(), schema).unwrap(),
                )));
            }
            _ => {}
        }
        Err(NotFound(Box::new(NotFoundError::new(id, schema.type_name))))
    }

    fn delete_row(&self, id: ObjectId, schema: &Schema) -> Result<()> {
        self.execute(
            &format!("DELETE FROM {} WHERE id = ?", schema.table_name),
            [id.into_i64()],
        )?;
        Ok(())
    }

    fn commit(&self) -> Result<()> {
        self.execute("COMMIT", [])?;
        Ok(())
    }

    fn rollback(&self) -> Result<()> {
        self.execute("ROLLBACK", [])?;
        Ok(())
    }
}
