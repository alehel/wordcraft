//! A Pages document (`.pages`) opens with its text, formatting and page, and `file.open` says
//! what it left out. The document is written here, as the iwork-format specification lays one
//! out: a ZIP archive whose `Index/Document.iwa` holds records in chunks of raw Snappy blocks.

use serde_json::json;
use wordcraft_doc::{Document, LeftOutKind};
use wordcraft_engine::{Session, io};

/// A Protocol Buffers message, built field by field.
#[derive(Default)]
struct Msg(Vec<u8>);

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

impl Msg {
    fn int(mut self, field: u32, v: u64) -> Self {
        varint(&mut self.0, u64::from(field) << 3);
        varint(&mut self.0, v);
        self
    }
    fn float(mut self, field: u32, v: f32) -> Self {
        varint(&mut self.0, u64::from(field) << 3 | 5);
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn bytes(mut self, field: u32, b: &[u8]) -> Self {
        varint(&mut self.0, u64::from(field) << 3 | 2);
        varint(&mut self.0, b.len() as u64);
        self.0.extend_from_slice(b);
        self
    }
    fn msg(self, field: u32, m: Msg) -> Self {
        self.bytes(field, &m.0)
    }
    fn reference(self, field: u32, id: u64) -> Self {
        self.msg(field, Msg::default().int(1, id))
    }
}

/// A `.pages` file: an A5 page, and a body of two paragraphs in a bold 14-point style, the
/// second holding a table (U+FFFC) the reader leaves out.
fn pages_file() -> Vec<u8> {
    let runs = Msg::default().msg(1, Msg::default().int(1, 0).reference(2, 200)).msg(1, Msg::default().int(1, 6).reference(2, 200));
    let body = Msg::default().int(1, 0).bytes(3, "Hello\nTable \u{FFFC}".as_bytes()).msg(5, runs);
    let root = Msg::default().reference(4, 100).float(30, 419.53).float(31, 595.28);
    let style = Msg::default().msg(11, Msg::default().int(1, 1).float(3, 14.0).bytes(5, b"Georgia"));
    let mut data = Vec::new();
    for (id, kind, payload) in [(1, 10000, root), (100, 2001, body), (200, 2022, style)] {
        let header = Msg::default().int(1, id).msg(2, Msg::default().int(1, kind).int(3, payload.0.len() as u64));
        varint(&mut data, header.0.len() as u64);
        data.extend_from_slice(&header.0);
        data.extend_from_slice(&payload.0);
    }
    // One chunk: a Snappy block of a single literal run.
    let mut block = Vec::new();
    varint(&mut block, data.len() as u64);
    block.push(61 << 2);
    block.extend_from_slice(&((data.len() - 1) as u16).to_le_bytes());
    block.extend_from_slice(&data);
    let mut part = vec![0];
    part.extend_from_slice(&(block.len() as u32).to_le_bytes()[..3]);
    part.extend_from_slice(&block);
    let mut zip = craft_zip::Writer::new();
    zip.add("Index/Document.iwa", &part, craft_zip::Compression::Stored).unwrap();
    zip.finish().unwrap()
}

fn texts(doc: &Document) -> Vec<&str> {
    doc.body.iter().filter_map(|b| b.as_para()).map(|p| p.text.as_str()).collect()
}

#[test]
fn a_pages_document_opens_with_its_text_formatting_and_page() {
    let doc = io::open_bytes("letter.pages", &pages_file()).unwrap();
    assert_eq!(texts(&doc), ["Hello", "Table "]);
    let first = doc.body[0].as_para().unwrap();
    assert_eq!((first.runs[0].props.bold, first.runs[0].props.size, first.runs[0].props.font.as_deref()), (Some(true), Some(14.0), Some("Georgia")));
    // A5, not the default page.
    assert!((doc.last_section.page_w - 419.53).abs() < 0.01 && (doc.last_section.page_h - 595.28).abs() < 0.01);
    assert_eq!(doc.left_out.items().iter().map(|i| (i.kind, i.count)).collect::<Vec<_>>(), [(LeftOutKind::Objects, 1)]);
    assert!(io::OPEN_EXTS.contains(&"pages") && !io::SAVE_EXTS.contains(&"pages"));
}

#[test]
fn file_open_says_what_a_pages_document_left_out() {
    let mut s = Session::new(Document::new());
    let r = s.run("file.open", &json!({"path": "letter.pages", "data": base64(&pages_file())})).unwrap();
    assert_eq!(r["leftOut"], json!([{"kind": "objects", "count": 1}]));
    let r = s.run("file.open", &json!({"path": "notes.txt", "data": base64(b"plain")})).unwrap();
    assert_eq!(r["leftOut"], json!([]), "a file read in full leaves nothing out");
}

#[test]
fn a_password_protected_pages_document_says_it_can_t_be_opened_yet() {
    let mut zip = craft_zip::Writer::new();
    zip.add(".iwpv2", &[0; 104], craft_zip::Compression::Stored).unwrap();
    zip.add("Index/Document.iwa", &[0, 0, 0, 0], craft_zip::Compression::Stored).unwrap();
    let err = io::open_bytes("locked.pages", &zip.finish().unwrap()).unwrap_err();
    assert!(err.contains("password"), "{err}");
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
