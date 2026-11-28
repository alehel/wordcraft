//! Drawings anchored to a numbered page (ODF's `text:anchor-page-number`, §19.872, kept in
//! [`wordcraft_doc::para::Float::page`]) go on that page when the file opens.
//!
//! The model anchors every drawing in a paragraph, and the layout puts a drawing on the page its
//! anchor paragraph is on. A file that anchors a drawing to page 3 keeps it wherever it is in the
//! file's text, usually before the first paragraph, so it would land on page 1. When the file
//! opens, each such drawing moves to the start of the first top-level paragraph that begins on its
//! page, as a page anchor becomes a paragraph anchor when Word opens the file. Its position stays
//! relative to the page, and its page number stays for saving.

use std::collections::HashMap;

use wordcraft_doc::para::{Anchor, OBJ, Wrap};
use wordcraft_doc::{Block, Document, InlineObject, Path, StoryRef};

/// The page a drawing is anchored to by number, from 1, when it is a page after the first.
fn later_page(object: &InlineObject) -> Option<u32> {
    let (_, _, float) = object.frame()?;
    (float.wrap != Wrap::Inline && float.v_rel == Anchor::Page && float.page > 1).then_some(float.page)
}

/// Move each drawing anchored to a numbered page after the first into the first top-level
/// paragraph that begins on that page, or on the last page when the document has fewer. The
/// drawings come out first and the document is laid out without them, so where a page begins
/// doesn't depend on a drawing that is about to move. A drawing whose page has no paragraph
/// beginning on it goes back where it was. Nothing is laid out when no drawing has a page number.
pub(crate) fn place_on_their_pages(doc: &mut Document) {
    let found: Vec<(usize, Vec<usize>)> = doc
        .body
        .iter()
        .enumerate()
        .filter_map(|(i, b)| {
            let Block::Para(p) = &**b else { return None };
            let offsets: Vec<usize> = p.objects_with_offsets().filter(|(_, o)| later_page(o).is_some()).map(|(off, _)| off).collect();
            (!offsets.is_empty()).then_some((i, offsets))
        })
        .collect();
    if found.is_empty() {
        return;
    }
    // Take them out, each paragraph's from its end so the offsets before stay good. Each keeps
    // where it came from: its paragraph, its offset in the text without the drawings taken out
    // before it, and its offset in the file, to keep their order.
    let mut moving: Vec<(usize, usize, usize, u32, InlineObject)> = Vec::new();
    for (i, offsets) in &found {
        let Ok(p) = doc.para_mut(StoryRef::Body, &Path::top(*i)) else { continue };
        for (k, &off) in offsets.iter().enumerate().rev() {
            let Some(object) = p.object_at(off).cloned() else { continue };
            let Some(page) = later_page(&object) else { continue };
            if p.delete(off, off + OBJ.len_utf8()).is_ok() {
                moving.push((*i, off, off - k * OBJ.len_utf8(), page, object));
            }
        }
    }
    moving.sort_by_key(|(i, off, ..)| (*i, *off));
    let layout = wordcraft_layout::layout(doc, &mut wordcraft_layout::LayoutCache::new(), &wordcraft_layout::LayoutOptions::default());
    let last_page = layout.pages.len().saturating_sub(1);
    // The page each top-level paragraph begins on.
    let begins: Vec<Option<usize>> = (0..doc.body.len())
        .map(|i| match doc.body.get(i).map(|b| &**b) {
            Some(Block::Para(_)) => layout.index.get(&(StoryRef::Body, Path::top(i))).and_then(|pieces| pieces.first()).map(|(page, _)| *page),
            _ => None,
        })
        .collect();
    // Where each goes: the first paragraph that begins on its page, or else back where it was.
    let (back, away): (Vec<_>, Vec<_>) = moving
        .into_iter()
        .map(|(from, _, off, page, object)| {
            let page = (page as usize).saturating_sub(1).min(last_page);
            let to = begins.iter().position(|b| *b == Some(page)).unwrap_or(from);
            (from, off, to, object)
        })
        .partition(|(from, _, to, _)| from == to);
    // Those going back first, in order, each after those before it; then the others, at the
    // start of their paragraph in order.
    let mut put: HashMap<usize, usize> = HashMap::new();
    for (from, off, _, object) in back {
        let n = put.entry(from).or_insert(0);
        insert(doc, from, off + *n * OBJ.len_utf8(), object);
        *n += 1;
    }
    let mut put: HashMap<usize, usize> = HashMap::new();
    for (_, _, to, object) in away {
        let n = put.entry(to).or_insert(0);
        let at = start_of(doc, to) + *n * OBJ.len_utf8();
        insert(doc, to, at, object);
        *n += 1;
    }
}

fn insert(doc: &mut Document, i: usize, at: usize, object: InlineObject) {
    let Ok(p) = doc.para_mut(StoryRef::Body, &Path::top(i)) else { return };
    let at = if p.text.is_char_boundary(at.min(p.text.len())) { at.min(p.text.len()) } else { p.text.len() };
    let props = p.props_at(at).clone();
    let _ = p.insert_object(at, object, &props);
}

/// Where drawings go in top-level paragraph `i`: its start, or after its first character when it
/// has a drop cap, which takes that character.
fn start_of(doc: &Document, i: usize) -> usize {
    match doc.body.get(i).map(|b| &**b) {
        Some(Block::Para(p)) if p.props.drop_cap.is_some_and(|n| n > 0) => p.text.chars().next().map_or(0, char::len_utf8),
        _ => 0,
    }
}
