use qpdf::{QPdf, QPdfDictionary, QPdfObject, QPdfObjectLike};
use std::path::Path;
use tracing::warn;

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("{0}")]
    QPdfError(#[from] qpdf::QPdfError),
}

pub enum OutputMode<'a> {
    Inplace,
    OutputFile(&'a str),
    /// 在返回值中提供返回的 buffer.
    OutputBuf,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct ObjectId {
    id: u32,
    generation: u32,
}

impl ObjectId {
    fn new(id: u32, generation: u32) -> Self {
        Self { id, generation }
    }
}

impl From<QPdfObject> for ObjectId {
    fn from(value: QPdfObject) -> Self {
        let id = value.get_id();
        let generation = value.get_generation();
        ObjectId { id, generation }
    }
}

impl From<&QPdfObject> for ObjectId {
    fn from(value: &QPdfObject) -> Self {
        let id = value.get_id();
        let generation = value.get_generation();
        ObjectId { id, generation }
    }
}

fn get_index_of_page(pdf: &QPdf, page_id: ObjectId) -> Option<usize> {
    let pages = pdf.get_pages().unwrap();
    pages
        .iter()
        .enumerate()
        .find(|(i, x)| x.get_id() == page_id.id && x.get_generation() == page_id.generation)
        .map(|(i, _)| i)
}

fn get_page_id_from

pub fn print_bookmark_node(node: &QPdfDictionary, indent: usize) {
    let obj = node;
    let pdf = node.owner();
    println!(
        "{}id: ({}, {})",
        " ".repeat(indent),
        obj.get_id(),
        obj.get_generation()
    );
    for key in obj.keys() {
        let value = obj.get(&key).unwrap();
        let val_type: String = match value.get_type() {
            qpdf::QPdfObjectType::Uninitialized => "Uninitialized".to_string(),
            qpdf::QPdfObjectType::Reserved => "Reserved".to_string(),
            qpdf::QPdfObjectType::Null => "Null".to_string(),
            qpdf::QPdfObjectType::Boolean => "Boolean".to_string(),
            qpdf::QPdfObjectType::Integer => "Integer".to_string(),
            qpdf::QPdfObjectType::Real => "Real".to_string(),
            qpdf::QPdfObjectType::String => "String".to_string(),
            qpdf::QPdfObjectType::Name => "Name".to_string(),
            qpdf::QPdfObjectType::Array => "Array".to_string(),
            qpdf::QPdfObjectType::Dictionary => "Dictionary".to_string(),
            qpdf::QPdfObjectType::Stream => "Stream".to_string(),
            qpdf::QPdfObjectType::Operator => "Operator".to_string(),
            qpdf::QPdfObjectType::InlineImage => "InlineImage".to_string(),
        };
        let value = match value.get_type() {
            qpdf::QPdfObjectType::String => value.as_string(),
            qpdf::QPdfObjectType::Boolean => value.as_bool().to_string(),
            _ => format!("{:?}", value),
        };
        println!("{}{key}({val_type}): {}", " ".repeat(indent), value);
    }
    println!("{}---", " ".repeat(indent));
    let Some(first_id) = obj.get("/First") else {
        return;
    };
    let first_id: ObjectId = first_id.into();
    let Some(last_id) = obj.get("/Last") else {
        warn!("no last id");
        return;
    };
    let last_id: ObjectId = last_id.into();
    let mut cur_id = first_id;
    loop {
        let Some(obj) = pdf.get_object_by_id(cur_id.id, cur_id.generation) else {
            warn!("no found object id: {cur_id:?}");
            continue;
        };
        let obj = obj.into();
        print_bookmark_node(&obj, indent + 4);
        if cur_id == last_id {
            break;
        }
        let Some(next) = obj.get("/Next") else {
            warn!("no next on object: {cur_id:?}");
            return;
        };
        cur_id = next.into();
    }
}

pub fn print_bookmark(file: impl AsRef<Path>) -> Result<(), Error> {
    let pdf = QPdf::read(file)?;
    let root = pdf.get_root().unwrap();
    let outline = root.get("/Outlines").unwrap();
    let outline: QPdfDictionary = outline.into();
    print_bookmark_node(&outline, 0);
    Ok(())
}
