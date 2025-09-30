use qpdf::{QPdf, QPdfArray, QPdfDictionary, QPdfObject, QPdfObjectLike};
use std::path::Path;
use tracing::{error, warn};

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

trait GetInMap: Sized {
    fn get_map(&self, key: &str) -> Option<QPdfDictionary>;
    fn get_array(&self, key: &str) -> Option<QPdfArray>;
}

impl GetInMap for QPdfDictionary {
    fn get_map(&self, key: &str) -> Option<QPdfDictionary> {
        self.get(key).map(Into::into)
    }

    fn get_array(&self, key: &str) -> Option<QPdfArray> {
        self.get(key).map(Into::into)
    }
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

fn get_index_of_page(
    pdf: &QPdf,
    page_id: ObjectId,
    cache: &mut Option<Vec<QPdfDictionary>>,
) -> Option<usize> {
    if cache.is_none() {
        let Ok(pages) = pdf.get_pages() else {
            return None;
        };
        *cache = Some(pages);
    }

    cache
        .as_ref()
        .map(|pages| {
            pages
                .iter()
                .enumerate()
                .find(|(_, x)| x.get_id() == page_id.id && x.get_generation() == page_id.generation)
                .map(|(i, _)| i)
        })
        .flatten()
}

fn find_names_array(name_node: &QPdfDictionary, name_dest: &str) -> Option<ObjectId> {
    let Some(names) = name_node.get_array("/Names") else {
        return None;
    };
    let Some((_, val)) = names
        .iter()
        .step_by(2)
        .zip(names.iter().skip(1).step_by(2))
        .find(|(key, _)| key.as_string() == name_dest)
    else {
        return None;
    };
    // 这里对应的是 action dictionary 的引用 id, 也有可能获取的 val 不是 action dictionary 的引用, 而是直接的数组形式命名目的地, 我这里省略了这一情况.
    Some(val.into())
}

fn get_page_id_by_name_dist_in_name_node(
    name_node: QPdfDictionary,
    name_dest: &str,
) -> Option<ObjectId> {
    if let Some(val) = find_names_array(&name_node, name_dest) {
        return Some(val);
    }
    if let Some(limits) = name_node.get_array("/Limits") {
        let lower_bound = limits.get(0).unwrap().as_string();
        let upper_bound = limits.get(1).unwrap().as_string();
        if name_dest < lower_bound.as_str() || upper_bound.as_str() < name_dest {
            return None;
        }
    }
    for kid in name_node.get_array("/Kids").unwrap().iter() {
        if let Some(val) = get_page_id_by_name_dist_in_name_node(kid.into(), name_dest) {
            return Some(val);
        }
    }
    None
}

fn get_page_id_by_name_dest(pdf: &QPdf, name_dest: &str) -> Option<ObjectId> {
    let names: QPdfDictionary = pdf.get_root().unwrap().get("/Names").unwrap().into();
    let dests = names.get_map("/Dests").unwrap();
    if let Some(limits) = names.get_array("/Limits") {
        let lower_bound = limits.get(0).unwrap().as_string();
        let upper_bound = limits.get(1).unwrap().as_string();
        if name_dest < lower_bound.as_str() || upper_bound.as_str() < name_dest {
            return None;
        }
    }
    for kid in dests.get_array("/Kids").unwrap().iter() {
        if let Some(val) = get_page_id_by_name_dist_in_name_node(kid.into(), name_dest) {
            return Some(val);
        }
    }
    None
}

pub fn print_bookmark_node(
    node: &QPdfDictionary,
    indent: usize,
    page_cache: &mut Option<Vec<QPdfDictionary>>,
) {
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
    // 获取书签对应的页码
    if let Some(dest) = obj.get("/Dest") {
        if let Some(dest_id) = get_page_id_by_name_dest(&pdf, dest.as_string().as_str()) {
            if let Some(dest_obj) = pdf.get_object_by_id(dest_id.id, dest_id.generation) {
                let dest_obj: QPdfDictionary = dest_obj.into();
                let dest_arr = dest_obj.get_array("/D").unwrap();
                if let Some(page_idx) =
                    get_index_of_page(&pdf, dest_arr.get(0).unwrap().into(), page_cache)
                {
                    println!("{}page: {}", " ".repeat(indent), page_idx + 1);
                } else {
                    println!("{}page: {:?}", " ".repeat(indent), dest_id);
                }
            }
        }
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
        print_bookmark_node(&obj, indent + 4, page_cache);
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
    let mut page_cache = None;
    print_bookmark_node(&outline, 0, &mut page_cache);
    Ok(())
}
