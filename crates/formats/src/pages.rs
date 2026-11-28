//! Pages documents (`.pages`), read only, via `craft-iwork`: the body text with its character
//! and paragraph formatting, links, bookmarks and pictures, the page setup, columns and page
//! colour. What the reader leaves out is noted in [`Document::left_out`], so opening the file
//! can say so.

use craft_iwork::pages::Report;
use wordcraft_doc::{Document, LeftOut, LeftOutKind};

pub fn import(bytes: &[u8]) -> Result<Document, String> {
    let imported = craft_iwork::pages::import(bytes).map_err(|e| e.to_string())?;
    let mut doc = wordcraft_docx::from_shared_model(imported.document).map_err(|e| e.to_string())?;
    doc.left_out = left_out(&imported.report);
    Ok(doc)
}

fn left_out(r: &Report) -> LeftOut {
    let mut out = LeftOut::default();
    out.add(LeftOutKind::Objects, r.objects);
    out.add(LeftOutKind::Footnotes, r.footnotes);
    out.add(LeftOutKind::ListMarkers, r.list_paragraphs);
    out.add(LeftOutKind::Comments, r.comments);
    out.add(LeftOutKind::TrackedChanges, r.tracked_changes);
    out.add(LeftOutKind::HeadersFooters, r.headers_footers);
    out.add(LeftOutKind::PageColours, r.page_colours);
    out.add(LeftOutKind::DamagedParts, r.damaged_parts.len());
    out
}
