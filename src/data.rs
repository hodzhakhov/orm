use std::borrow::Cow;
use std::fmt;

////////////////////////////////////////////////////////////////////////////////

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct ObjectId(i64);

impl ObjectId {
    pub fn into_i64(&self) -> i64 {
        self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl From<i64> for ObjectId {
    fn from(i: i64) -> Self {
        Self(i)
    }
}

impl From<ObjectId> for i64 {
    fn from(id: ObjectId) -> Self {
        id.0
    }
}

////////////////////////////////////////////////////////////////////////////////

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataType {
    String,
    Bytes,
    Int64,
    Float64,
    Bool,
}

////////////////////////////////////////////////////////////////////////////////

pub enum Value<'a> {
    String(Cow<'a, str>),
    Bytes(Cow<'a, [u8]>),
    Int64(i64),
    Float64(f64),
    Bool(bool),
}

impl<'a> Value<'a> {
    pub fn data_type(&self) -> DataType {
        match self {
            Value::String(_) => DataType::String,
            Value::Bytes(_) => DataType::Bytes,
            Value::Int64(_) => DataType::Int64,
            Value::Float64(_) => DataType::Float64,
            Value::Bool(_) => DataType::Bool,
        }
    }

    pub fn as_sql(&self) -> &dyn rusqlite::ToSql {
        match self {
            Value::String(string) => string,
            Value::Bytes(bytes) => bytes,
            Value::Int64(int) => int,
            Value::Float64(float) => float,
            Value::Bool(bool) => bool,
        }
    }
}

impl<'a> From<&'a String> for Value<'a> {
    fn from(string: &'a String) -> Self {
        Value::String(Cow::Borrowed(string))
    }
}

impl<'a> From<&'a Vec<u8>> for Value<'a> {
    fn from(bytes: &'a Vec<u8>) -> Self {
        Value::Bytes(Cow::Borrowed(bytes))
    }
}

impl<'a> From<&'a i64> for Value<'a> {
    fn from(i: &'a i64) -> Self {
        Value::Int64(*i)
    }
}

impl<'a> From<&'a f64> for Value<'a> {
    fn from(f: &'a f64) -> Self {
        Value::Float64(*f)
    }
}

impl<'a> From<&'a bool> for Value<'a> {
    fn from(b: &'a bool) -> Self {
        Value::Bool(*b)
    }
}

impl From<Value<'_>> for String {
    fn from(x: Value<'_>) -> Self {
        match x {
            Value::String(s) => s.to_string(),
            _ => "".to_string(),
        }
    }
}

impl From<Value<'_>> for Vec<u8> {
    fn from(x: Value<'_>) -> Self {
        match x {
            Value::Bytes(b) => b.to_vec(),
            _ => {
                vec![]
            }
        }
    }
}

impl From<Value<'_>> for i64 {
    fn from(x: Value<'_>) -> Self {
        match x {
            Value::Int64(i) => i,
            _ => 0,
        }
    }
}

impl From<Value<'_>> for f64 {
    fn from(x: Value<'_>) -> Self {
        match x {
            Value::Float64(f) => f,
            _ => 0.0,
        }
    }
}

impl From<Value<'_>> for bool {
    fn from(x: Value<'_>) -> Self {
        match x {
            Value::Bool(b) => b,
            _ => false,
        }
    }
}

////////////////////////////////////////////////////////////////////////////////

pub trait AsDataType {
    const DATA_TYPE: DataType;
}

impl AsDataType for String {
    const DATA_TYPE: DataType = DataType::String;
}

impl AsDataType for Vec<u8> {
    const DATA_TYPE: DataType = DataType::Bytes;
}

impl AsDataType for i64 {
    const DATA_TYPE: DataType = DataType::Int64;
}

impl AsDataType for f64 {
    const DATA_TYPE: DataType = DataType::Float64;
}

impl AsDataType for bool {
    const DATA_TYPE: DataType = DataType::Bool;
}
