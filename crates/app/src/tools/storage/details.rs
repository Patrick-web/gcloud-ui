//! Beside the files: what is in the selected one, and what is known about it.

use super::actions::{NextFile, PreviousFile};
use super::catalog::{Catalog, api};
use super::deeds::{Deed, Picked};
use super::facts::Facts;
use super::files::icon;
use super::preview::{Preview, PreviewEvent};
use super::size::{Size, What};
use super::state::picked;
use super::versions::{Versions, VersionsEvent, written};
use crate::load::{self, Load};
use crate::ui::text::{measure, middle};
use crate::ui::{self, states};
use cloud_core::storage::kind::kind;
use cloud_core::storage::place::{Place, leaf};
use cloud_core::storage::{Object, Policy};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Role, Subscription, TestSupportExt as _,
    Window, canvas, div,
};
use std::cell::Cell;
use std::rc::Rc;

pub enum DetailsEvent {
    Close,
    /// To the next file, or the one before.
    Step(isize),
    Whole,
    /// With one version, or with the selected rows.
    Do(Deed, Option<Box<Object>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Preview,
    Facts,
    Versions,
}

const PAGES: [(Page, &str); 3] = [
    (Page::Preview, "Preview"),
    (Page::Facts, "Details"),
    (Page::Versions, "Versions"),
];

pub struct Details {
    catalog: Entity<Catalog>,
    picked: Picked,
    /// Looked at instead of the selected file.
    version: Option<Object>,
    /// Whether the file has a public address of its own.
    open: Load<bool>,
    page: Page,
    pub whole: bool,
    preview: Entity<Preview>,
    facts: Entity<Facts>,
    versions: Entity<Versions>,
    pub(super) size: Entity<Size>,
    /// The folder on screen.
    here: Place,
    focus: FocusHandle,
    width: Rc<Cell<Pixels>>,
    _subscriptions: [Subscription; 5],
}

impl EventEmitter<DetailsEvent> for Details {}

impl Details {
    pub fn new(catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&catalog, |_, _, cx| cx.notify());
        // Also when the answer about the access arrives.
        let filled = cx.observe_self(|this, cx| this.fill_facts(cx));
        let preview = {
            let catalog = catalog.clone();
            cx.new(|cx| Preview::new(catalog, window, cx))
        };
        let subscription = cx.subscribe(&preview, |this, _, e: &PreviewEvent, cx| {
            let deed = match e {
                PreviewEvent::Download => Deed::Download,
                PreviewEvent::OpenElsewhere => Deed::OpenElsewhere,
            };
            cx.emit(DetailsEvent::Do(deed, this.version.clone().map(Box::new)))
        });
        let versions = {
            let catalog = catalog.clone();
            cx.new(|cx| Versions::new(catalog, cx))
        };
        let size = {
            let catalog = catalog.clone();
            cx.new(|_| Size::new(catalog))
        };
        let counted = cx.observe(&size, |_, _, cx| cx.notify());
        let looked = cx.subscribe_in(&versions, window, |this, _, e: &VersionsEvent, window, cx| match e {
            VersionsEvent::Look(o) => {
                this.version = Some(o.clone()).filter(|o| !o.is_live());
                this.set_page(Page::Preview, window, cx);
                this.enter(window, cx);
            }
            VersionsEvent::Do(deed, o) => cx.emit(DetailsEvent::Do(*deed, Some(Box::new(o.clone())))),
        });
        Self {
            catalog,
            open: Load::default(),
            picked: Picked::default(),
            version: None,
            page: Page::Preview,
            whole: false,
            preview,
            facts: cx.new(Facts::new),
            versions,
            size,
            here: Place::default(),
            focus: cx.focus_handle(),
            width: Rc::default(),
            _subscriptions: [subscription, observed, filled, looked, counted],
        }
    }

    fn object(&self) -> Option<&Object> {
        self.version.as_ref().or_else(|| self.picked.one_file())
    }

    pub fn reload_versions(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Versions {
            self.versions.update(cx, |v, cx| v.reload(cx));
        } else {
            // Read again when they are looked at.
            self.versions.update(cx, |v, cx| v.show(None, cx));
        }
    }

    pub fn show(&mut self, picked: Picked, here: Place, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.object().map(|o| (o.name.clone(), o.generation, o.metageneration));
        (self.picked, self.here) = (picked, here);
        self.version = None;
        let what = What {
            bucket: self.here.bucket.clone(),
            folders: match self.picked.is_empty() {
                true => vec![self.here.folder.clone()],
                false => self.picked.folders.clone(),
            },
            files: self.picked.files.clone(),
        };
        self.size.update(cx, |s, cx| s.show(what, cx));
        if before != self.object().map(|o| (o.name.clone(), o.generation, o.metageneration)) {
            self.load_open(cx);
        }
        self.fill(window, cx);
    }

    /// Asks for the access of the file itself, where a file can have its own.
    fn load_open(&mut self, cx: &mut Context<Self>) {
        self.open = Load::default();
        let Some(o) = self.object().filter(|o| o.is_live()).cloned() else {
            return;
        };
        let catalog = self.catalog.read(cx);
        let each = catalog.bucket(&o.bucket).is_some_and(|b| {
            let rules = &b.iam_configuration;
            !rules.uniform_bucket_level_access.enabled && rules.public_access_prevention != "enforced"
        });
        if each {
            let (api, at) = (api(cx), catalog.at(&o.bucket));
            load::start(self, cx, |v| &mut v.open, async move { api.is_public(&at, &o).await });
        }
    }

    fn is_public(&self, cx: &App) -> bool {
        self.object().is_some_and(|o| {
            o.is_live() && (self.open.get() == Some(&true) || self.catalog.read(cx).is_public(&o.bucket))
        })
    }

    /// Who can open the file, in words. Not knowing it is said as well.
    fn access(&self, cx: &App) -> String {
        let Some(o) = self.object().filter(|o| o.is_live()) else {
            return String::new();
        };
        if self.is_public(cx) {
            return "Yes, everybody on the internet can open it".into();
        }
        let bucket = self.catalog.read(cx).access(&o.bucket);
        let failed = bucket.and_then(|b| b.value.error()).or(self.open.value.error());
        if let Some(e) = failed {
            return format!("Not known. {}", e.explanation());
        }
        match bucket.and_then(Load::get).map(Policy::is_public) {
            Some(false) if !self.open.value.is_busy() => "No".into(),
            _ => "Checking…".into(),
        }
    }

    fn fill_facts(&mut self, cx: &mut Context<Self>) {
        let (object, access) = (self.object().cloned(), self.access(cx));
        self.facts.update(cx, |f, cx| f.set(object.as_ref(), &access, cx));
    }

    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let object = self.object().cloned();
        self.fill_facts(cx);
        // What nobody looks at is not loaded.
        if self.page == Page::Versions {
            let file = self.picked.one_file().cloned();
            self.versions.update(cx, |v, cx| v.show(file, cx));
        }
        let shown = object.filter(|_| self.page == Page::Preview);
        self.preview.update(cx, |p, cx| match shown {
            Some(o) => p.show(Some(o), window, cx),
            None => p.stop(cx),
        });
        cx.notify();
    }

    pub fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.fill(window, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.whole = false;
        self.preview.update(cx, |p, cx| p.stop(cx));
    }

    pub fn is_busy(&self, cx: &App) -> bool {
        self.preview.read(cx).is_busy() || self.versions.read(cx).is_busy() || self.size.read(cx).is_busy()
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview.update(cx, |p, cx| p.start(window, cx));
        self.reload_versions(cx);
    }

    /// Moves the keyboard to what is shown.
    pub fn enter(&self, window: &mut Window, cx: &mut App) {
        if self.object().is_none() {
            self.focus.focus(window, cx);
            return;
        }
        match self.page {
            Page::Preview => self.preview.focus_handle(cx),
            Page::Facts => self.facts.focus_handle(cx),
            Page::Versions => self.versions.focus_handle(cx),
        }
        .focus(window, cx);
    }

    fn render_head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            Button::new(id)
                .ghost()
                .small()
                .icon(icon)
                .accessibility_label(label)
                .tooltip(format!("{label} ({keys})"))
        };
        let name = self.object().map_or_else(String::new, |o| leaf(&o.name).to_string());
        let title = match self.object() {
            Some(_) => name.clone(),
            None if self.picked.is_empty() => match self.here.folder.as_str() {
                "" => self.here.bucket.clone(),
                folder => leaf(folder).to_string(),
            },
            None if self.picked.len() == 1 => leaf(&self.picked.folders[0]).to_string(),
            None => picked(self.picked.folders.len(), &self.picked.files.iter().collect::<Vec<_>>()),
        };
        let rem = theme.font_size;
        let room = self.width.get() / rem - 12.5;
        let mut one = measure(&theme.font_family, 1.05, cx);
        let mut buffer = [0; 4];
        let shown = match room > 4. {
            true => middle(&title, room, |c| one(c.encode_utf8(&mut buffer))),
            false => title.clone(),
        };
        let k = self.object().map(|o| icon(kind(&o.content_type, &o.name)));
        let (whole, whole_label) = match self.whole {
            true => (IconName::Minimize2, "Back to the files"),
            false => (IconName::Maximize2, "Fill the window"),
        };
        h_flex()
            .h_12()
            .flex_none()
            .pl_3()
            .pr_2()
            .gap_1()
            .children(k.map(|k| Icon::new(k).small().flex_none().text_color(muted)))
            .child(
                div()
                    .id("details-title")
                    .test_support()
                    .role(Role::Heading)
                    .aria_label(title)
                    .flex_1()
                    .min_w_0()
                    .pl_1()
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(shown),
            )
            .child(
                button("file-before", IconName::ChevronUp, "The file before", "⌥↑")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailsEvent::Step(-1)))),
            )
            .child(
                button("file-after", IconName::ChevronDown, "The next file", "⌥↓")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailsEvent::Step(1)))),
            )
            .child(
                button("whole", whole, whole_label, "⌘Y")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailsEvent::Whole))),
            )
            .child(
                button("close-details", IconName::X, "Close the details", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailsEvent::Close))),
            )
    }

    /// Says that it is not the live file, and leads back.
    fn render_version(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let o = self.version.as_ref().filter(|_| self.page != Page::Versions)?;
        let text = format!("The version from {}", written(o, ui::local_offset()));
        let theme = cx.theme();
        Some(
            h_flex()
                .id("older-version")
                .test_support()
                .role(Role::Note)
                .aria_label(text.clone())
                .flex_none()
                .mx_3()
                .mb_1()
                .pl_2p5()
                .pr_1()
                .py_1()
                .gap_2()
                .rounded(theme.radius)
                .bg(theme.muted)
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().child(text))
                .child(
                    Button::new("back-to-live")
                        .xsmall()
                        .outline()
                        .label("Back")
                        .accessibility_label("Back to the selected file")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.version = None;
                            this.fill(window, cx);
                        })),
                ),
        )
    }

    fn render_pages(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let at = PAGES.iter().position(|(p, _)| *p == self.page).unwrap_or(0);
        let can_edit = self.page == Page::Facts && self.object().is_some_and(Object::is_live);
        // The words go where there is no room for them, so that the button stays whole.
        let room = self.width.get() / cx.theme().font_size;
        let said = room > if can_edit { 30. } else { 25. };
        h_flex()
            .flex_none()
            .px_3()
            .pb_1()
            .gap_2()
            .child(
                div().id("details-pages").test_support().child(
                    TabBar::new("details-tabs")
                        .segmented()
                        .small()
                        .selected_index(at)
                        .children(PAGES.map(|(_, name)| Tab::new().label(name).aria_label(name).px_3()))
                        .on_click(cx.listener(|this, i: &usize, window, cx| {
                            this.set_page(PAGES[*i].0, window, cx);
                            // By key one goes on to the next tab, by mouse to what is on it.
                            if !window.last_input_was_keyboard() {
                                this.enter(window, cx);
                            }
                        })),
                ),
            )
            .child(div().flex_1())
            .when(self.is_public(cx), |row| {
                row.child(
                    h_flex()
                        .id("file-public")
                        .test_support()
                        .role(Role::Note)
                        .aria_label("Everybody on the internet can open this file")
                        .gap_1()
                        .text_sm()
                        .text_color(cx.theme().warning)
                        .flex_none()
                        .child(Icon::new(IconName::Globe).small())
                        .when(said, |m| m.child("Public"))
                        .tooltip(|window, cx| {
                            Tooltip::new("Everybody on the internet can open this file").build(window, cx)
                        }),
                )
            })
            .when(can_edit, |row| {
                row.child(
                    Button::new("edit-details")
                        .small()
                        .outline()
                        .icon(IconName::Pencil)
                        .flex_none()
                        .when(said, |b| b.label("Edit"))
                        .accessibility_label("Edit metadata")
                        .tooltip("Edit metadata (⌘I)")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailsEvent::Do(Deed::EditDetails, None)))),
                )
            })
    }
}

impl Focusable for Details {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Details {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (width, view) = (self.width.clone(), cx.entity_id());
        let one = self.object().is_some();
        v_flex()
            .id("details")
            .test_support()
            .key_context("Details")
            .track_focus(&self.focus)
            .size_full()
            .min_w_0()
            .border_l_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .on_action(cx.listener(|_, _: &NextFile, _, cx| cx.emit(DetailsEvent::Step(1))))
            .on_action(cx.listener(|_, _: &PreviousFile, _, cx| cx.emit(DetailsEvent::Step(-1))))
            .child(
                canvas(
                    move |b, _, cx| {
                        if width.replace(b.size.width) != b.size.width {
                            cx.defer(move |cx| cx.notify(view));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(self.render_head(cx))
            .map(|col| {
                if !one {
                    if self.picked.deleted {
                        let text = "Select one file to see what is known about it.";
                        return col.child(states::empty("Nothing to show", text, cx));
                    }
                    return col.child(self.size.clone());
                }
                col.child(self.render_pages(cx))
                    .children(self.render_version(cx))
                    .child(div().flex_1().min_h_0().map(|area| match self.page {
                        Page::Preview => area.child(self.preview.clone()),
                        Page::Facts => area.child(self.facts.clone()),
                        Page::Versions => area.child(self.versions.clone()),
                    }))
            })
    }
}
