//! Protocol of game 2.85: messages, packet framing and signature.
//!
//! No field names are left in the game, so a message is a `Msg`: field number -> value. Types and nesting are taken from
//! `content/protocol.json`. Messages are built with a macro: `msg! { 1 => gold, 2 => orbs }`.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read, Write};
use std::sync::OnceLock;

use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;

pub const SIGNATURE: usize = 32; // HMAC-SHA256 at the end of every request
const PACKET_MOST: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Real(f64),
    Bool(bool),
    Text(String),
    Msg(Msg),
    List(Vec<Value>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Msg(pub BTreeMap<u32, Value>);

/// A message from `field => value` pairs. A `None` value doesn't add the field.
#[macro_export]
macro_rules! msg {
    ($($field:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut out = $crate::proto::Msg::default();
        $(out.set($field, $value);)*
        out
    }};
}

macro_rules! from {
    ($($kind:ty => |$v:ident| $make:expr),* $(,)?) => {$(impl From<$kind> for Value { fn from($v: $kind) -> Value { $make } })*};
}
from! {
    i64 => |v| Value::Int(v), i32 => |v| Value::Int(v.into()), u32 => |v| Value::Int(v.into()), usize => |v| Value::Int(v as i64),
    f64 => |v| Value::Real(v), bool => |v| Value::Bool(v), &str => |v| Value::Text(v.into()), String => |v| Value::Text(v),
    &String => |v| Value::Text(v.clone()), Msg => |v| Value::Msg(v),
}
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(list: Vec<T>) -> Value {
        Value::List(list.into_iter().map(Into::into).collect())
    }
}

/// What can be put into a field: the value itself or an `Option`.
pub trait Put {
    fn put(self) -> Option<Value>;
}
impl<T: Into<Value>> Put for T {
    fn put(self) -> Option<Value> {
        Some(self.into())
    }
}
pub struct Maybe<T>(pub Option<T>);
impl<T: Into<Value>> Put for Maybe<T> {
    fn put(self) -> Option<Value> {
        self.0.map(Into::into)
    }
}

impl Msg {
    pub fn set(&mut self, field: u32, value: impl Put) {
        if let Some(value) = value.put() {
            self.0.insert(field, value);
        }
    }
    pub fn with(mut self, field: u32, value: impl Put) -> Msg {
        self.set(field, value);
        self
    }
    pub fn remove(&mut self, field: u32) {
        self.0.remove(&field);
    }
    pub fn has(&self, field: u32) -> bool {
        self.0.contains_key(&field)
    }
    pub fn get(&self, field: u32) -> Option<&Value> {
        self.0.get(&field)
    }
    /// The nested message; an empty one if there is none.
    pub fn sub(&self, field: u32) -> &Msg {
        static EMPTY: Msg = Msg(BTreeMap::new());
        match self.get(field) {
            Some(Value::Msg(inner)) => inner,
            _ => &EMPTY,
        }
    }
    pub fn int(&self, field: u32) -> Option<i64> {
        match self.get(field)? {
            Value::Int(v) => Some(*v),
            Value::Bool(v) => Some(i64::from(*v)),
            Value::Real(v) => Some(*v as i64),
            _ => None,
        }
    }
    pub fn real(&self, field: u32) -> Option<f64> {
        match self.get(field)? {
            Value::Real(v) => Some(*v),
            _ => self.int(field).map(|v| v as f64),
        }
    }
    pub fn text(&self, field: u32) -> &str {
        match self.get(field) {
            Some(Value::Text(v)) => v,
            _ => "",
        }
    }
    pub fn flag(&self, field: u32) -> bool {
        self.int(field).unwrap_or(0) != 0
    }
    pub fn list(&self, field: u32) -> &[Value] {
        match self.get(field) {
            Some(Value::List(items)) => items,
            _ => &[],
        }
    }
    pub fn msgs(&self, field: u32) -> impl Iterator<Item = &Msg> {
        self.list(field).iter().filter_map(|item| if let Value::Msg(inner) = item { Some(inner) } else { None })
    }
    pub fn ints(&self, field: u32) -> Vec<i64> {
        self.list(field).iter().filter_map(|item| if let Value::Int(v) = item { Some(*v) } else { None }).collect()
    }
    pub fn texts(&self, field: u32) -> Vec<&str> {
        self.list(field).iter().filter_map(|item| if let Value::Text(v) = item { Some(v.as_str()) } else { None }).collect()
    }
}

// --- protocol description ------------------------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Int,
    Bool,
    Float,
    Double,
    Text,
    Msg(usize),
}

struct Field {
    kind: Kind,
    many: bool,
}

struct Shape {
    name: String,
    fields: HashMap<u32, Field>,
    /// Required fields and their default values: without any of them the game drops the whole reply.
    required: Vec<(u32, i64)>,
}

pub struct Asked {
    pub name: String,
    /// Reply fields the game expects.
    pub answers: Vec<u32>,
}

pub struct Protocol {
    shapes: Vec<Shape>,
    index: HashMap<String, usize>,
    pub requests: HashMap<i64, Asked>,
}

#[derive(Deserialize)]
struct RequestRow {
    message: Option<String>,
    responses: Vec<u32>,
}

#[derive(Deserialize)]
struct File {
    messages: BTreeMap<String, Vec<(u32, String, Option<String>, bool)>>,
    requests: HashMap<i64, RequestRow>,
    required: HashMap<String, Vec<u32>>,
    defaults: HashMap<String, HashMap<u32, i64>>,
}

static PROTOCOL: OnceLock<Protocol> = OnceLock::new();

pub fn load(text: &str) -> Result<(), String> {
    let file: File = serde_json::from_str(text).map_err(|error| format!("protocol.json: {error}"))?;
    let index: HashMap<String, usize> = file.messages.keys().enumerate().map(|(n, name)| (name.clone(), n)).collect();
    let mut shapes = Vec::new();
    for (name, rows) in &file.messages {
        let mut fields = HashMap::new();
        for (number, kind, sub, many) in rows {
            let kind = match kind.as_str() {
                "Message" => Kind::Msg(index[sub.as_deref().unwrap_or("")]),
                "Bool" => Kind::Bool,
                "Float" => Kind::Float,
                "Double" => Kind::Double,
                "String" | "Bytes" => Kind::Text,
                _ => Kind::Int,
            };
            fields.insert(*number, Field { kind, many: *many });
        }
        let start = |number: &u32| file.defaults.get(name).and_then(|row| row.get(number)).copied().unwrap_or(0);
        let required = file.required.get(name).into_iter().flatten().map(|number| (*number, start(number))).collect();
        shapes.push(Shape { name: name.clone(), fields, required });
    }
    let requests = file.requests.into_iter()
        .map(|(kind, row)| (kind, Asked { name: row.message.unwrap_or_default(), answers: row.responses })).collect();
    let _ = PROTOCOL.set(Protocol { shapes, index, requests });
    Ok(())
}

pub fn protocol() -> &'static Protocol {
    PROTOCOL.get().expect("the protocol is not loaded yet")
}

impl Protocol {
    /// Whether this field of the common reply is a nested message.
    pub fn answers_with_message(&self, field: u32) -> bool {
        self.shapes[self.index["Response"]].fields.get(&field).is_some_and(|f| matches!(f.kind, Kind::Msg(_)))
    }
}

// --- encoding ------------------------------------------------------------------------------------------------------
fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    while value > 127 {
        out.push(value as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

/// A message as bytes; missing required fields are filled with default values.
pub fn encode(name: &str, message: &Msg) -> Result<Vec<u8>, String> {
    let protocol = protocol();
    let mut out = Vec::new();
    write(protocol, *protocol.index.get(name).ok_or("there is no such message")?, message, &mut out)?;
    Ok(out)
}

fn write(protocol: &Protocol, shape: usize, message: &Msg, out: &mut Vec<u8>) -> Result<(), String> {
    let shape = &protocol.shapes[shape];
    let mut missing: Vec<_> = shape.required.iter().filter(|(number, _)| !message.has(*number)).copied().collect();
    missing.sort_unstable();
    let mut missing = missing.into_iter().peekable();
    for (&number, value) in &message.0 {
        while let Some((other, start)) = missing.next_if(|(other, _)| *other < number) {
            write_missing(protocol, shape, other, start, out)?;
        }
        let field = shape.fields.get(&number).ok_or_else(|| format!("{} has no field {number}", shape.name))?;
        match value {
            Value::List(items) if field.many => {
                for item in items {
                    write_value(protocol, shape, number, field.kind, item, out)?;
                }
            }
            Value::List(_) => return Err(format!("{}.{number} is not repeated, a list is not allowed", shape.name)),
            value => write_value(protocol, shape, number, field.kind, value, out)?,
        }
    }
    for (other, start) in missing {
        write_missing(protocol, shape, other, start, out)?;
    }
    Ok(())
}

fn write_missing(protocol: &Protocol, shape: &Shape, number: u32, start: i64, out: &mut Vec<u8>) -> Result<(), String> {
    let kind = shape.fields[&number].kind;
    let value = match kind {
        Kind::Msg(_) => Value::Msg(Msg::default()),
        Kind::Text => Value::Text(String::new()),
        _ => Value::Int(start),
    };
    write_value(protocol, shape, number, kind, &value, out)
}

fn write_value(protocol: &Protocol, shape: &Shape, number: u32, kind: Kind, value: &Value, out: &mut Vec<u8>) -> Result<(), String> {
    let tag = |wire: u32| u64::from(number << 3 | wire);
    let real = match value {
        Value::Int(v) => Some(*v as f64),
        Value::Real(v) => Some(*v),
        Value::Bool(v) => Some(f64::from(u8::from(*v))),
        _ => None,
    };
    match (kind, value, real) {
        (Kind::Msg(sub), Value::Msg(inner), _) => {
            let mut body = Vec::new();
            write(protocol, sub, inner, &mut body)?;
            put_varint(out, tag(2));
            put_varint(out, body.len() as u64);
            out.extend(body);
        }
        (Kind::Text, Value::Text(text), _) => {
            put_varint(out, tag(2));
            put_varint(out, text.len() as u64);
            out.extend(text.as_bytes());
        }
        (Kind::Float, _, Some(v)) => {
            put_varint(out, tag(5));
            out.extend((v as f32).to_le_bytes());
        }
        (Kind::Double, _, Some(v)) => {
            put_varint(out, tag(1));
            out.extend(v.to_le_bytes());
        }
        (Kind::Int | Kind::Bool, Value::Int(v), _) => {
            put_varint(out, tag(0));
            put_varint(out, *v as u64);
        }
        (Kind::Int | Kind::Bool, Value::Bool(v), _) => {
            put_varint(out, tag(0));
            put_varint(out, u64::from(*v));
        }
        (Kind::Int, Value::Real(v), _) => {
            put_varint(out, tag(0));
            put_varint(out, *v as i64 as u64);
        }
        _ => return Err(format!("{}.{number}: {value:?} doesn't fit the field {kind:?}", shape.name)),
    }
    Ok(())
}

// --- decoding ------------------------------------------------------------------------------------------------------
fn varint(data: &[u8], at: &mut usize) -> Result<u64, String> {
    let (mut result, mut shift) = (0u64, 0);
    loop {
        let byte = *data.get(*at).ok_or("the message is cut off")?;
        *at += 1;
        result |= u64::from(byte & 127).checked_shl(shift).unwrap_or(0);
        if byte < 128 {
            return Ok(result);
        }
        shift += 7;
        if shift > 63 {
            return Err("the number is too long".into());
        }
    }
}

fn take<'a>(data: &'a [u8], at: &mut usize, size: usize) -> Result<&'a [u8], String> {
    let end = at.checked_add(size).filter(|end| *end <= data.len()).ok_or("the message is cut off")?;
    let part = &data[*at..end];
    *at = end;
    Ok(part)
}

pub fn decode(name: &str, data: &[u8]) -> Result<Msg, String> {
    let protocol = protocol();
    read(protocol, *protocol.index.get(name).ok_or("there is no such message")?, data, 0)
}

fn read(protocol: &Protocol, shape: usize, data: &[u8], depth: usize) -> Result<Msg, String> {
    if depth > 40 {
        return Err("the message is nested too deep".into());
    }
    let (shape, mut out, mut at) = (&protocol.shapes[shape], Msg::default(), 0);
    while at < data.len() {
        let tag = varint(data, &mut at)?;
        let (number, wire) = ((tag >> 3) as u32, tag & 7);
        if number == 0 {
            return Err("field number zero".into());
        }
        let field = shape.fields.get(&number);
        let number_of = |raw: u64| if field.is_some_and(|f| f.kind == Kind::Bool) { Value::Bool(raw != 0) } else { Value::Int(raw as i64) };
        let values = match wire {
            0 => vec![number_of(varint(data, &mut at)?)],
            1 => vec![Value::Real(f64::from_le_bytes(take(data, &mut at, 8)?.try_into().unwrap()))],
            5 => vec![Value::Real(f32::from_le_bytes(take(data, &mut at, 4)?.try_into().unwrap()).into())],
            2 => {
                let size = varint(data, &mut at)? as usize;
                let part = take(data, &mut at, size)?;
                match field.map(|f| f.kind) {
                    Some(Kind::Msg(sub)) => vec![Value::Msg(read(protocol, sub, part, depth + 1)?)],
                    Some(Kind::Int | Kind::Bool) => {
                        let (mut list, mut inner) = (Vec::new(), 0); // packed list of numbers
                        while inner < part.len() {
                            list.push(number_of(varint(part, &mut inner)?));
                        }
                        list
                    }
                    _ => vec![Value::Text(String::from_utf8_lossy(part).into_owned())],
                }
            }
            _ => return Err(format!("unknown type {wire} of {}.{number}", shape.name)),
        };
        let Some(field) = field else { continue }; // obsolete field, the game skips such ones too
        if field.many {
            match out.0.entry(number).or_insert_with(|| Value::List(Vec::new())) {
                Value::List(list) => list.extend(values),
                _ => unreachable!(),
            }
        } else if let Some(value) = values.into_iter().next_back() {
            out.0.insert(number, value);
        }
    }
    Ok(out)
}

// --- packets -------------------------------------------------------------------------------------------------------
/// Reads a packet: length, then contents. `None` means the connection was closed between packets.
pub fn read_packet(stream: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let bad = |text: &str| io::Error::new(io::ErrorKind::InvalidData, text.to_owned());
    let (mut size, mut shift, mut byte) = (0usize, 0, [0u8]);
    loop {
        if stream.read(&mut byte)? == 0 {
            return if shift == 0 { Ok(None) } else { Err(bad("the connection broke inside the packet length")) };
        }
        size |= usize::from(byte[0] & 127) << shift;
        if byte[0] < 128 {
            break;
        }
        shift += 7;
        if shift > 28 {
            return Err(bad("wrong packet length"));
        }
    }
    if size > PACKET_MOST {
        return Err(bad("the packet is too big"));
    }
    let mut data = Vec::new();
    stream.take(size as u64).read_to_end(&mut data)?;
    if data.len() < size { Err(bad("the connection broke inside the packet")) } else { Ok(Some(data)) }
}

pub fn write_packet(stream: &mut impl Write, body: &[u8]) -> io::Result<()> {
    let mut packet = Vec::with_capacity(body.len() + 5);
    put_varint(&mut packet, body.len() as u64);
    packet.extend(body);
    stream.write_all(&packet)?;
    stream.flush()
}

pub fn signature_is_good(secret: &str, body: &[u8], signature: &[u8]) -> bool {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("a key of any length will do");
    mac.update(body);
    mac.verify_slice(signature).is_ok()
}

// --- for the request log -------------------------------------------------------------------------------------------
impl From<&Value> for serde_json::Value {
    fn from(value: &Value) -> serde_json::Value {
        match value {
            Value::Int(v) => (*v).into(),
            Value::Real(v) => (*v).into(),
            Value::Bool(v) => (*v).into(),
            Value::Text(v) => v.as_str().into(),
            Value::Msg(v) => v.into(),
            Value::List(v) => v.iter().map(serde_json::Value::from).collect(),
        }
    }
}
impl From<&Msg> for serde_json::Value {
    fn from(message: &Msg) -> serde_json::Value {
        message.0.iter().map(|(number, value)| (number.to_string(), value.into())).collect::<serde_json::Map<_, _>>().into()
    }
}
