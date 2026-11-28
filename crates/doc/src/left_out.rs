//! What a reader of another app's format left out of a document it opened, so opening it can
//! say so. Kept beside the document while it is open; never saved, and not part of the
//! document's content (`==` ignores it).

use serde::Serialize;

/// A kind of content a reader left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LeftOutKind {
    /// Objects in the text or on the page: tables, pictures, shapes, charts, fields, tables of
    /// contents.
    Objects,
    Footnotes,
    /// List paragraphs read without their markers and levels.
    ListMarkers,
    /// Comments and highlights; the text they are on is kept.
    Comments,
    /// Tracked changes, read as accepted: deleted text left out, inserted text kept.
    TrackedChanges,
    HeadersFooters,
    /// Page colours of sections that the document's one page colour can't stand for.
    PageColours,
    /// Parts of the file that were damaged; what came before the damage is kept.
    DamagedParts,
}

/// One kind of content left out, and how many of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct LeftOutItem {
    pub kind: LeftOutKind,
    pub count: usize,
}

/// What a reader left out, in the order it reported it. Empty for a document read in full.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LeftOut(pub Vec<LeftOutItem>);

impl LeftOut {
    /// Note `count` of `kind`; nothing for none.
    pub fn add(&mut self, kind: LeftOutKind, count: usize) {
        if count > 0 {
            self.0.push(LeftOutItem { kind, count });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn items(&self) -> &[LeftOutItem] {
        &self.0
    }
}
