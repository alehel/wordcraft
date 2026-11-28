//! A drawing an ODT file anchors to page 2 (`text:anchor-page-number`, ODF 1.3 §19.872) opens on
//! page 2, wherever it sits in the file's text; one anchored to page 1 stays where it is. The ODT
//! is original and synthetic.

use wordcraft_doc::{Block, Document, Path, StoryRef};
use wordcraft_engine::io;

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;

/// Two pages of text, the second after a page break, and before them a 4 cm wide box anchored to
/// page 2 and a 5 cm wide one anchored to page 1.
fn odt() -> Vec<u8> {
    let frame = |page: u32, width: &str| {
        format!(
            r#"<draw:frame text:anchor-type="page" text:anchor-page-number="{page}" svg:x="2cm" svg:y="3cm" svg:width="{width}" svg:height="2cm"><draw:text-box><text:p>Box</text:p></draw:text-box></draw:frame>"#
        )
    };
    let content = format!(
        r#"<office:document-content {NS}><office:automatic-styles><style:style style:name="P1" style:family="paragraph"><style:paragraph-properties fo:break-before="page"/></style:style></office:automatic-styles><office:body><office:text>{}{}<text:p>First page</text:p><text:p text:style-name="P1">Second page</text:p></office:text></office:body></office:document-content>"#,
        frame(2, "4cm"),
        frame(1, "5cm"),
    );
    let mut z = craft_zip::Writer::new();
    for (name, data) in [("mimetype", "application/vnd.oasis.opendocument.text"), ("content.xml", content.as_str())] {
        z.add(name, data.as_bytes(), craft_zip::Compression::Stored).unwrap();
    }
    z.finish().unwrap()
}

/// The page that the top-level paragraph holding the drawing `width` points wide begins on.
fn page_of(doc: &Document, width: f32) -> usize {
    let layout = wordcraft_layout::layout(doc, &mut wordcraft_layout::LayoutCache::new(), &wordcraft_layout::LayoutOptions::default());
    let block = doc
        .body
        .iter()
        .position(|b| matches!(&**b, Block::Para(p) if p.objects.iter().any(|o| o.frame().is_some_and(|(w, ..)| (w - width).abs() < 0.5))))
        .expect("the drawing is in a top-level paragraph");
    layout.index[&(StoryRef::Body, Path::top(block))][0].0
}

#[test]
fn a_drawing_anchored_to_page_two_opens_on_page_two() {
    let doc = io::open_bytes("pages.odt", &odt()).unwrap();
    let cm = 72.0 / 2.54;
    assert_eq!(page_of(&doc, 4.0 * cm), 1, "the box anchored to page 2");
    assert_eq!(page_of(&doc, 5.0 * cm), 0, "the box anchored to page 1");
    // Still anchored to page 2 by number, for saving.
    let saved = String::from_utf8_lossy(&io::save_bytes("pages.fodt", &doc).unwrap()).into_owned();
    assert!(saved.contains(r#"text:anchor-page-number="2""#), "{saved}");
}
