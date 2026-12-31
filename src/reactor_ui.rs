//! Native WinUI 3; intentionally no XAML assets, browser runtime or AI.
use std::{fs, path::{Path, PathBuf}, rc::Rc, time::{SystemTime, UNIX_EPOCH}};
use rfd::{FileDialog, MessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
use windows_reactor::*;
use winova_notepad::{files, model::{same_path, Document, Kind, Tabs}, rich};

#[derive(Clone, Copy)]
enum Theme { System, Light, Dark }

#[derive(Clone)]
pub enum Message {
    New(Kind),
    Open,
    Recover,
    Save(bool),
    Close(u64),
    Selected(Option<usize>),
    Edit(u64, Rc<str>),
    Wrap,
    Theme(Option<usize>),
    Resize(f64),
}

pub struct NotepadWindow {
    tabs: Tabs,
    theme: Theme,
    width: f64,
    notice: String,
    drafts: Option<PathBuf>,
    session: String,
    editor_generation: u64,
}

impl Component for NotepadWindow {
    type Input = ();
    type Message = Message;

    fn create(_: &(), _: &ComponentContext<Self>) -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let drafts = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .map(|p| p.join("Winova").join("Notepad").join("Drafts"))
            .filter(|p| fs::create_dir_all(p).is_ok());
        let mut app = Self {
            tabs: Tabs::default(), theme: Theme::System, width: 920.0,
            notice: String::new(), drafts,
            session: format!("{}-{stamp}", std::process::id()), editor_generation: 0,
        };
        if app.drafts.is_none() {
            app.notice = "Draft recovery unavailable; save documents before closing the window.".into();
        }
        for argument in std::env::args_os().skip(1).take(24) {
            if let Err(e) = app.tabs.open(Path::new(&argument)) { app.notice = e; }
        }
        app
    }

    fn update(&mut self, message: Message, _: &ComponentContext<Self>) {
        match message {
            Message::New(kind) => {
                if let Err(e) = self.tabs.new_tab(kind) { self.notice = e; }
            }
            Message::Open => {
                if let Some(paths) = FileDialog::new()
                    .add_filter("Text and RTF", &["txt","rtf","log","md","ini","csv","json","xml"])
                    .add_filter("All files", &["*"]).pick_files() {
                    for path in paths {
                        match self.tabs.open(&path) {
                            Ok(()) => self.notice = format!("Opened {}", self.tabs.active().name()),
                            Err(e) => self.notice = format!("Could not open {}: {e}", path.display()),
                        }
                    }
                }
            }
            Message::Recover => {
                if let Some(directory) = &self.drafts {
                    if let Some(path) = FileDialog::new().set_directory(directory)
                        .add_filter("Winova draft copies", &["draft"]).pick_file() {
                        match self.tabs.open(&path) {
                            Ok(()) => self.notice = "Recovered a detached draft. Save As a new document.".into(),
                            Err(e) => self.notice = e,
                        }
                    }
                } else { self.notice = "Draft folder is unavailable.".into(); }
            }
            Message::Save(as_new) => { self.save_tab(self.tabs.active, as_new); }
            Message::Close(id) => {
                if let Some(doc) = self.tabs.docs.iter().find(|d| d.id == id) {
                    if doc.dirty() {
                        let answer = MessageDialog::new()
                            .set_title("Unsaved document")
                            .set_description(format!("Save changes to {} before closing this tab?", doc.name()))
                            .set_level(MessageLevel::Warning)
                            .set_buttons(MessageButtons::YesNoCancel)
                            .show();
                        match answer {
                            MessageDialogResult::Yes => {
                                if !self.save_tab(id, false) { return; }
                            }
                            MessageDialogResult::No => {}
                            _ => return,
                        }
                    }
                }
                if let Some(doc) = self.tabs.get_mut(id) { clear_draft(doc); }
                if let Err(e) = self.tabs.remove(id) { self.notice = e; }
            }
            Message::Selected(Some(index)) => self.tabs.select(index),
            Message::Selected(None) => {}
            Message::Edit(id, text) => {
                if let Some(doc) = self.tabs.get_mut(id) {
                    if files::normalize(&text) == doc.text { return; }
                    match doc.update_text(&text) {
                        Ok(()) => {
                            if doc.dirty() {
                                let result = write_draft(doc, self.drafts.as_deref(), &self.session);
                                if let Err(e) = result {
                                    self.notice = format!("Draft recovery failed: {e}. Save manually.");
                                } else {
                                    self.notice = "Unsaved changes • local recovery copy available".into();
                                }
                            } else {
                                clear_draft(doc);
                                self.notice.clear();
                            }
                        }
                        Err(e) => {
                            self.notice = e;
                            // Remount the editor after rejected input to restore the accepted buffer.
                            self.editor_generation = self.editor_generation.wrapping_add(1);
                        }
                    }
                }
            }
            Message::Wrap => {
                if let Some(doc) = self.tabs.get_mut(self.tabs.active) { doc.wrap = !doc.wrap; }
            }
            Message::Theme(index) => {
                self.theme = match index { Some(1) => Theme::Light, Some(2) => Theme::Dark, _ => Theme::System };
            }
            Message::Resize(width) => if width.is_finite() && width > 0.0 { self.width = width; },
        }
    }

    fn view(&self, _: &(), context: &mut ViewContext<Self>) -> View {
        context.window_visuals(WindowVisuals::new()
            .client_size(920.0, 620.0)
            .constraints(WindowConstraints { min_width: Some(670.0), min_height: Some(420.0), max_width: None, max_height: None })
            .backdrop(SystemBackdrop::Mica)
            .theme(match self.theme { Theme::System => WindowTheme::System, Theme::Light => WindowTheme::Light, Theme::Dark => WindowTheme::Dark }));
        context.on_window_size(context.callback(|size: WindowSize| Message::Resize(size.width)));
        let active = self.tabs.active();
        let tabs = TabView::new().selected_index(Some(self.tabs.index()))
            .is_add_tab_button_visible(true).can_reorder_tabs(false)
            .on_add_tab_button_click(context.message(Message::New(Kind::Plain)))
            .on_selection_changed(context.callback(Message::Selected))
            .on_close_requested(context.callback(|key: Key| {
                Message::Close(key.as_str().and_then(|s| s.parse().ok()).unwrap_or(0))
            }))
            .keyed_tab_items(self.tabs.docs.iter().map(|doc| {
                let title = format!("{}{}", doc.name(), if doc.dirty() { " •" } else { "" });
                KeyedView::new(doc.id.to_string(),
                    TabViewItem::new().header(title).tag(doc.id.to_string()).is_closable(true)
                        .content(self.editor(doc, context)))
            }))
            .grid_row(1);
        let toolbar = Grid::new().columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(8.0)
            .children((
                horizontal((
                    icon_button(context, "\u{e710}", "New", Message::New(Kind::Plain)),
                    icon_button(context, "\u{e8a5}", "Open", Message::Open),
                    icon_button(context, "\u{e74e}", "Save", Message::Save(false)),
                    button(context, "Save as", Message::Save(true)),
                    button(context, "New rich text", Message::New(Kind::Rich)),
                )).grid_column(0),
                ComboBox::new().automation_name("Appearance")
                    .items_source(["System", "Light", "Dark"])
                    .selected_index(Some(match self.theme { Theme::System => 0, Theme::Light => 1, Theme::Dark => 2 }))
                    .on_selection_changed(context.callback(Message::Theme))
                    .width(112.0).grid_column(1),
            )).grid_row(0);
        let kind = match active.kind {
            Kind::Plain => format!("Plain text  ·  {}  ·  {}", active.encoding.label(), active.ending.label()),
            Kind::Rich => "Rich text  ·  RTF".to_owned(),
        };
        let counts = if active.kind == Kind::Rich {
            rich::parse_source(&active.text).map(|r| counts(&rich::plain(&r))).unwrap_or_else(|_| "Incomplete formatting".into())
        } else { counts(&active.text) };
        let bottom = Grid::new().columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(6.0)
            .children((
                TextBlock::new().text(format!("{kind}    |    {counts}"))
                    .font_size(12.0).vertical_alignment(VerticalAlignment::Center)
                    .text_trimming(TextTrimming::CharacterEllipsis).grid_column(0),
                horizontal((
                    button(context, if active.wrap { "Wrap: on" } else { "Wrap: off" }, Message::Wrap),
                    button(context, "Recover draft", Message::Recover),
                )).grid_column(1),
            )).grid_row(2);
        let status = if self.notice.is_empty() {
            active.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "New document".into())
        } else { self.notice.clone() };
        let root = Grid::new().margin(Thickness::uniform(12.0))
            .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto, GridLength::Auto])
            .row_spacing(7.0)
            .key_accelerators(KeyAccelerators::new([
                KeyAccelerator::new(AcceleratorKey::N, AcceleratorModifiers::Control, context.message(Message::New(Kind::Plain))),
            ]))
            .children((toolbar, tabs, bottom,
                TextBlock::new().text(status).font_size(12.0)
                    .text_wrapping(TextWrapping::Wrap).grid_row(3),
            ));
        context.window_frame(format!("{} — Winova Notepad", active.name()), root)
    }
}

impl NotepadWindow {
    fn save_tab(&mut self, id: u64, as_new: bool) -> bool {
        let Some(doc) = self.tabs.docs.iter().find(|d| d.id == id) else { return false; };
        let path = if as_new || doc.path.is_none() {
            let (description, extension) = if doc.kind == Kind::Rich { ("Rich text", "rtf") } else { ("Text document", "txt") };
            let dialog = FileDialog::new().add_filter(description, &[extension])
                .set_file_name(doc.name());
            let Some(mut path) = dialog.save_file() else { return false; };
            if path.extension().is_none() { path.set_extension(extension); }
            path
        } else { doc.path.clone().expect("path checked") };
        if self.tabs.docs.iter().any(|d| d.id != id && d.path.as_deref().is_some_and(|p| same_path(p, &path))) {
            self.notice = "That file is open in another tab. Save elsewhere.".into();
            return false;
        }
        let same = doc.path.as_deref().is_some_and(|p| same_path(p, &path));
        let overwrite = if !same && path.exists() {
            if MessageDialog::new().set_title("Replace existing file?")
                .set_description(format!("Replace {} with this document?", path.display()))
                .set_level(MessageLevel::Warning).set_buttons(MessageButtons::YesNo).show() != MessageDialogResult::Yes { return false; }
            match files::read_file(&path) {
                Ok(bytes) => Some(bytes),
                Err(e) => { self.notice = format!("Cannot replace existing file: {e}"); return false; }
            }
        } else { None };
        let Some(doc) = self.tabs.get_mut(id) else { return false; };
        match doc.save(&path, overwrite.as_deref()) {
            Ok(()) => {
                clear_draft(doc);
                self.notice = format!("Saved {}", doc.name());
                true
            }
            Err(e) => {
                self.notice = format!("Save failed: {e}");
                false
            }
        }
    }

    fn editor(&self, doc: &Document, context: &ViewContext<Self>) -> View {
        let id = doc.id;
        let editor = TextBox::new()
            .automation_name(if doc.kind == Kind::Rich { "Rich text source editor" } else { "Document editor" })
            .text(Rc::<str>::from(doc.text.as_str()))
            .accepts_return(true)
            .text_wrapping(if doc.wrap { TextWrapping::Wrap } else { TextWrapping::NoWrap })
            .padding(Thickness::uniform(18.0))
            .vertical_alignment(VerticalAlignment::Stretch)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .on_text_changed(context.callback(move |value: Rc<str>| Message::Edit(id, value)));
        // A remount is needed only if an invalid/oversized edit was rejected.
        let editor = Grid::new().keyed_children([KeyedView::new(
            format!("editor-{id}-{}", self.editor_generation), editor,
        )]);
        if doc.kind == Kind::Plain { return editor.into(); }
        let preview: View = match rich::parse_source(&doc.text) {
            Ok(runs) => {
                let mut paragraphs = vec![Vec::<RichTextInline>::new()];
                for run in runs {
                    for (index, line) in run.text.split('\n').enumerate() {
                        if index > 0 { paragraphs.push(Vec::new()); }
                        if !line.is_empty() {
                            if let Some(last) = paragraphs.last_mut() {
                                last.push(RichTextInline::Run(RichTextRun {
                                    text: line.to_owned(), is_bold: run.style.bold, is_italic: run.style.italic,
                                }));
                            }
                        }
                    }
                }
                RichTextBlock::new().paragraphs(RichText::new(paragraphs.into_iter().map(RichTextParagraph::new)))
                    .font_size(16.0).is_text_selection_enabled(true)
                    .text_wrapping(TextWrapping::Wrap).margin(Thickness::uniform(18.0))
                    .automation_name("Formatted document preview").into()
            }
            Err(e) => TextBlock::new().text(format!("Preview unavailable: {e}"))
                .margin(Thickness::uniform(18.0)).text_wrapping(TextWrapping::Wrap).into(),
        };
        let source = Grid::new().rows([GridLength::Auto, GridLength::STAR]).row_spacing(6.0)
            .children((TextBlock::new().text("Edit   [b]bold[/b]   [i]italic[/i]").font_size(12.0).grid_row(0), editor.grid_row(1)));
        let rendered = Grid::new().rows([GridLength::Auto, GridLength::STAR]).row_spacing(6.0)
            .children((
                TextBlock::new().text("Formatted preview").font_size(12.0).grid_row(0),
                Border::new().background(Brush::Theme(ThemeBrush::CardBackground))
                    .border_brush(Brush::Theme(ThemeBrush::CardStroke)).border_thickness(Thickness::uniform(1.0))
                    .content(ScrollViewer::new().content(preview)).grid_row(1),
            ));
        if self.width >= 850.0 {
            Grid::new().columns([GridLength::STAR, GridLength::STAR]).column_spacing(12.0)
                .children((source.grid_column(0), rendered.grid_column(1))).into()
        } else {
            Grid::new().rows([GridLength::STAR, GridLength::STAR]).row_spacing(8.0)
                .children((source.grid_row(0), rendered.grid_row(1))).into()
        }
    }
}

fn counts(text: &str) -> String {
    format!("{} chars  ·  {} words  ·  {} lines",
        text.chars().count(), text.split_whitespace().count(), text.split('\n').count())
}

fn horizontal(children: impl IntoViews) -> StackPanel {
    StackPanel::new().orientation(Orientation::Horizontal).spacing(5.0).children(children)
}

fn button(context: &ViewContext<NotepadWindow>, label: &str, message: Message) -> Button {
    Button::new().content(label).automation_name(label).on_click(context.message(message)).min_height(32.0)
}

fn icon_button(context: &ViewContext<NotepadWindow>, icon: &str, label: &str, message: Message) -> Button {
    Button::new().automation_name(label).min_height(32.0)
        .content(horizontal((FontIcon::new().glyph(icon).font_size(14.0),
            TextBlock::new().text(label).vertical_alignment(VerticalAlignment::Center))))
        .on_click(context.message(message))
}

fn write_draft(doc: &mut Document, directory: Option<&Path>, session: &str) -> Result<(), String> {
    let directory = directory.ok_or("Draft folder unavailable.")?;
    let path = doc.recovery.clone().unwrap_or_else(|| directory.join(format!("{session}-{}.{}.draft", doc.id,
        if doc.kind == Kind::Rich { "rtf" } else { "txt" })));
    let previous = if doc.recovery.is_some() { Some(files::read_file(&path).map_err(|e| e.to_string())?) } else { None };
    files::save(&path, doc.text.as_bytes(), previous.as_deref()).map_err(|e| e.to_string())?;
    doc.recovery = Some(path);
    Ok(())
}

fn clear_draft(doc: &mut Document) {
    if let Some(path) = doc.recovery.take() {
        if fs::remove_file(&path).is_err() { doc.recovery = Some(path); }
    }
}
