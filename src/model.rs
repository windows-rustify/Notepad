use crate::{files, rich};
use files::{Encoding, Ending};
use std::{fs, path::{Path, PathBuf}};

pub const MAX_TABS: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Rich,
}

#[derive(Debug)]
pub struct Document {
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    pub path: Option<PathBuf>,
    pub encoding: Encoding,
    pub ending: Ending,
    pub wrap: bool,
    pub recovery: Option<PathBuf>,
    saved: String,
    recovered: bool,
    original: Option<Vec<u8>>,
}

impl Document {
    fn new(id: u64, kind: Kind) -> Self {
        Self { id, kind, text: String::new(), path: None, encoding: Encoding::Utf8,
            ending: Ending::CrLf, wrap: true, recovery: None, saved: String::new(), recovered: false, original: None }
    }

    pub fn dirty(&self) -> bool {
        self.recovered || self.text != self.saved
    }

    pub fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("Untitled {}{}", self.id, if self.kind == Kind::Rich { ".rtf" } else { "" }))
    }

    pub fn update_text(&mut self, new_text: &str) -> Result<(), String> {
        let text = files::normalize(new_text);
        let maximum = if self.kind == Kind::Rich { files::MAX_RICH } else { files::MAX_TEXT };
        if text.len() > maximum || text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
            return Err("Edit exceeds the document limit or contains unsupported control characters.".into());
        }
        self.text = text;
        Ok(())
    }

    pub fn read(id: u64, path: &Path) -> Result<Self, String> {
        let bytes = files::read_file(path).map_err(|e| e.to_string())?;
        let name = path.file_name().and_then(|p| p.to_str()).unwrap_or("").to_ascii_lowercase();
        let rtf_draft = name.ends_with(".rtf.draft");
        let plain_draft = name.ends_with(".txt.draft");
        let kind = if name.ends_with(".rtf") || rtf_draft { Kind::Rich } else { Kind::Plain };
        let mut document = Self::new(id, kind);
        if kind == Kind::Rich && !rtf_draft {
            document.text = rich::decode(&bytes)?;
        } else {
            let (text, encoding, ending) = files::decode(&bytes).map_err(|e| e.to_string())?;
            document.update_text(&text)?;
            document.encoding = encoding;
            document.ending = ending;
        }
        if rtf_draft || plain_draft {
            // Recovery is always a detached copy; don't overwrite the draft or original.
            document.saved = String::new();
            document.recovered = true;
        } else {
            document.saved = document.text.clone();
            document.original = Some(bytes);
            document.path = Some(path.to_owned());
        }
        Ok(document)
    }

    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        match self.kind {
            Kind::Plain => files::encode(&self.text, self.encoding, self.ending).map_err(|e| e.to_string()),
            Kind::Rich => rich::encode(&self.text),
        }
    }

    pub fn save(&mut self, path: &Path, overwrite: Option<&[u8]>) -> Result<(), String> {
        let rtf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf"));
        if rtf != (self.kind == Kind::Rich) {
            return Err("Use .rtf for rich documents and another extension for plain text.".into());
        }
        let bytes = self.bytes()?;
        let original = if self.path.as_deref().is_some_and(|p| same_path(p, path)) {
            self.original.as_deref()
        } else { overwrite };
        files::save(path, &bytes, original).map_err(|e| e.to_string())?;
        self.original = Some(bytes);
        self.saved = self.text.clone();
        self.recovered = false;
        self.path = Some(path.to_owned());
        Ok(())
    }
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    if a == b { return true; }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

pub struct Tabs {
    pub docs: Vec<Document>,
    pub active: u64,
    next: u64,
}

impl Default for Tabs {
    fn default() -> Self {
        Self { docs: vec![Document::new(1, Kind::Plain)], active: 1, next: 2 }
    }
}

impl Tabs {
    pub fn active(&self) -> &Document {
        self.docs.iter().find(|d| d.id == self.active).expect("active tab invariant")
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Document> {
        self.docs.iter_mut().find(|d| d.id == id)
    }

    pub fn index(&self) -> usize {
        self.docs.iter().position(|d| d.id == self.active).unwrap_or(0)
    }

    pub fn select(&mut self, index: usize) {
        if let Some(doc) = self.docs.get(index) { self.active = doc.id; }
    }

    pub fn new_tab(&mut self, kind: Kind) -> Result<(), String> {
        if self.docs.len() >= MAX_TABS { return Err("Close a tab before opening another (24 tab limit).".into()); }
        let id = self.next;
        self.next += 1;
        self.docs.push(Document::new(id, kind));
        self.active = id;
        Ok(())
    }

    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        if let Some(doc) = self.docs.iter().find(|d| d.path.as_deref().is_some_and(|p| same_path(p, path))) {
            self.active = doc.id;
            return Ok(());
        }
        if self.docs.len() >= MAX_TABS { return Err("Close a tab before opening another (24 tab limit).".into()); }
        let doc = Document::read(self.next, path)?;
        if self.docs.len() == 1 && self.docs[0].path.is_none() && !self.docs[0].dirty() {
            self.docs.clear();
        }
        self.active = self.next;
        self.next += 1;
        self.docs.push(doc);
        Ok(())
    }

    /// Called only after the UI explicitly confirms discarding or saving dirty documents.
    pub fn remove(&mut self, id: u64) -> Result<(), String> {
        if let Some(index) = self.docs.iter().position(|d| d.id == id) {
            self.docs.remove(index);
            if self.docs.is_empty() {
                self.new_tab(Kind::Plain)?;
            } else if self.active == id {
                self.active = self.docs[index.min(self.docs.len()-1)].id;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_tabs_and_last_close() {
        let mut tabs = Tabs::default();
        tabs.get_mut(1).unwrap().update_text("first").unwrap();
        tabs.new_tab(Kind::Rich).unwrap();
        assert_eq!(tabs.active().text, "");
        tabs.get_mut(2).unwrap().update_text("[b]second[/b]").unwrap();
        tabs.select(0);
        assert_eq!(tabs.active().text, "first");
        tabs.remove(1).unwrap();
        assert_eq!(tabs.active().id, 2);
        tabs.remove(2).unwrap();
        assert_eq!(tabs.docs.len(), 1);
        assert_eq!(tabs.active().kind, Kind::Plain);
    }
    #[test]
    fn save_and_reopen_rtf() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("demo.rtf");
        let mut doc = Document::new(1, Kind::Rich);
        doc.update_text("[b]Hello[/b]").unwrap();
        assert!(doc.dirty());
        doc.save(&path, None).unwrap();
        assert!(!doc.dirty());
        assert_eq!(Document::read(2, &path).unwrap().text, "[b]Hello[/b]");
    }
    #[test]
    fn failed_open_and_failed_save_keep_text() {
        let temp = tempfile::tempdir().unwrap();
        let mut tabs = Tabs::default();
        tabs.get_mut(1).unwrap().update_text("draft").unwrap();
        assert!(tabs.open(&temp.path().join("missing.txt")).is_err());
        assert!(tabs.get_mut(1).unwrap().save(&temp.path().join("bad.rtf"), None).is_err());
        assert_eq!(tabs.active().text, "draft");
        assert!(tabs.active().dirty());
    }
}
