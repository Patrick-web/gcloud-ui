//! One line of the log in full, beside the list: its fields, its JSON, the other lines of its
//! request and what was written around it.

use super::entry::{self, ACTS, AROUND, Act, Leaf};
use super::state::{self, GONE};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::cards;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, icon_button, segments, tight_views};
use crate::ui::desk::{Side, strip};
use crate::ui::details::Head;
use crate::ui::fact_list::{FactList, Followed, Picked};
use crate::ui::roles::roles;
use crate::ui::row::Row;
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::ui::{self, states};
use cloud_core::format::{plural, shorten_middle};
use cloud_core::logging::entry::Line;
use cloud_core::logging::read::{PAGE, Step};
use cloud_core::logging::share::View;
use cloud_core::{CloudError, Remote};
use cloud_gcp::logging::LoggingApi;
use gpui_kit::ListHorizontalSizingBehavior;
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, ScrollStrategy, SharedString,
    Subscription, TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use time::UtcOffset;

pub enum PanelEvent {
    /// To the line above or below.
    Step(isize),
    Close,
    /// Something is to be done with one value of the line.
    Act(Act, Leaf),
}

/// What of the line is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Fields,
    Json,
    Request,
    Around,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Fields => "Fields",
            Tab::Json => "JSON",
            Tab::Request => "This request",
            Tab::Around => "Same time",
        }
    }
}

/// An answer is followed over so many pages. Google can answer with nothing and "go on" for long.
const PAGES: usize = 20;
/// So many letters of a value stand in a line of the JSON. All of it is among the fields.
const LONGEST: usize = 96;

pub struct Panel {
    project: String,
    line: Option<Line>,
    zone: UtcOffset,
    title: String,
    icon: IconName,
    /// The list has it no more.
    gone: bool,
    tab: Tab,
    facts: Entity<FactList>,
    /// What the menu of each field acts on.
    leaves: Vec<Option<Leaf>>,
    /// The parts of the JSON that the user folded or opened.
    turned: BTreeSet<String>,
    json: Vec<entry::JsonLine>,
    json_scroll: UniformListScrollHandle,
    /// The lines with the same request id, the oldest first.
    request: Load<Vec<Line>>,
    /// The lines before and after, the oldest first.
    around: Load<Vec<Line>>,
    /// Around it: of every source, not only of the one of the line.
    all_sources: bool,
    near_scroll: UniformListScrollHandle,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PanelEvent> for Panel {}

/// Every page of an answer until there are `most` lines. A page can be empty and have a next one.
async fn all(
    api: Arc<dyn LoggingApi>,
    project: String,
    (filter, oldest_first): (String, bool),
    most: usize,
) -> Result<Vec<Line>, CloudError> {
    let (mut lines, mut token) = (vec![], None);
    for _ in 0..PAGES {
        let step = Step {
            filter: filter.clone(),
            token,
            oldest_first,
        };
        let page = api.lines(&project, step).await?;
        lines.extend(page.lines);
        match page.next {
            Some(next) if lines.len() < most => token = Some(next),
            _ => break,
        }
    }
    Ok(lines)
}

impl Panel {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let facts = cx.new(FactList::new);
        let picked = cx.subscribe(&facts, |this: &mut Self, _, Picked { fact, entry }, cx| {
            let leaf = this.leaves.get(*fact).cloned().flatten();
            let act = ACTS.iter().find(|(_, name)| name == entry);
            if let (Some(leaf), Some((act, _))) = (leaf, act) {
                cx.emit(PanelEvent::Act(*act, leaf));
            }
        });
        let followed = cx.subscribe_in(&facts, window, |this: &mut Self, _, Followed(path), window, cx| {
            this.show_in_json(path, window, cx)
        });
        Self {
            project,
            line: None,
            zone: UtcOffset::UTC,
            title: String::new(),
            icon: IconName::Info,
            gone: false,
            tab: Tab::Fields,
            facts,
            leaves: vec![],
            turned: BTreeSet::new(),
            json: vec![],
            json_scroll: UniformListScrollHandle::new(),
            request: Load::default(),
            around: Load::default(),
            all_sources: false,
            near_scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: vec![picked, followed],
        }
    }

    /// `gone`: the list has the line no more.
    pub fn show(&mut self, line: &Line, zone: UtcOffset, gone: bool, cx: &mut Context<Self>) {
        let other = self.line.as_ref().is_none_or(|l| l.key != line.key);
        (self.zone, self.gone) = (zone, gone);
        (self.title, self.icon) = (state::title(line, zone), state::sign(line.severity).0);
        let shown = entry::facts(line, zone);
        self.leaves = shown.leaves;
        self.facts
            .update(cx, |f, cx| f.show(shown.groups, "Fields of the line", cx));
        if other {
            self.line = Some(line.clone());
            self.turned.clear();
            self.json = entry::json(&line.raw, &self.turned);
            self.json_scroll = UniformListScrollHandle::new();
            (self.request, self.around) = (Load::default(), Load::default());
            if self.tab == Tab::Request && entry::request_id(line).is_none() {
                self.tab = Tab::Fields;
            }
            // The tab says how many lines the request has, so they are asked for at once.
            self.ask_request(cx);
            if self.tab == Tab::Around {
                self.ask_around(cx);
            }
        }
        cx.notify();
    }

    fn ask_request(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.line.clone() else { return };
        let Some(filter) = entry::request_search(&open, &self.project) else {
            return;
        };
        let (api, project) = (AppState::cloud(cx).logging.clone(), self.project.clone());
        let work = async move {
            let lines = all(api, project, (filter, false), PAGE).await?;
            Ok(entry::in_order(lines, &open))
        };
        load::start(self, cx, load::place(|p: &mut Self| &mut p.request), work);
    }

    fn ask_around(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.line.clone() else { return };
        let Some((before, after)) = entry::around_searches(&open, self.all_sources) else {
            return;
        };
        let (api, project) = (AppState::cloud(cx).logging.clone(), self.project.clone());
        let work = async move {
            let before = all(api.clone(), project.clone(), (before, false), AROUND + 1).await?;
            // Asked for with the oldest first, so that the nearest come without reading all of them.
            let mut after = all(api, project, (after, true), AROUND + 1).await?;
            after.truncate(AROUND + 1);
            after.reverse();
            Ok(entry::middle(before, after, &open))
        };
        load::start_with(
            self,
            cx,
            load::place(|p: &mut Self| &mut p.around),
            work,
            |this, lines: Vec<Line>, _| {
                // The line itself in sight, with what came before it above.
                let own = this.line.as_ref().map(|l| l.key.clone());
                let at = lines.iter().position(|l| Some(&l.key) == own.as_ref()).unwrap_or(0);
                this.near_scroll = UniformListScrollHandle::new();
                this.near_scroll.scroll_to_item_strict(at, ScrollStrategy::Center);
                lines
            },
        );
    }

    /// What its source wrote before and after the line.
    pub fn around(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(Tab::Around, window, cx);
    }

    /// The words of the search, marked in the fields.
    pub fn mark(&mut self, words: Vec<SharedString>, cx: &mut Context<Self>) {
        self.facts.update(cx, |f, cx| f.mark(words, cx));
    }

    fn choose(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        if tab == Tab::Around && matches!(self.around.value, Remote::Idle) {
            self.ask_around(cx);
        }
        if tab == Tab::Request && matches!(self.request.value, Remote::Idle | Remote::Failed(..)) {
            self.ask_request(cx);
        }
        // The keyboard stays in the panel when what had it is not drawn any more.
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn set_sources(&mut self, all: bool, cx: &mut Context<Self>) {
        if self.all_sources != all {
            self.all_sources = all;
            self.ask_around(cx);
            cx.notify();
        }
    }

    /// Folds a part of the JSON, or opens it.
    fn turn(&mut self, at: &str, cx: &mut Context<Self>) {
        entry::turn(&mut self.turned, at);
        if let Some(line) = &self.line {
            self.json = entry::json(&line.raw, &self.turned);
        }
        cx.notify();
    }

    /// A field that is too large for the list of fields leads to its place in the JSON.
    fn show_in_json(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = &self.line else { return };
        let at = entry::json_place(&line.raw, &mut self.turned, path);
        self.json = entry::json(&line.raw, &self.turned);
        self.choose(Tab::Json, window, cx);
        if let Some(at) = at {
            self.json_scroll.scroll_to_item_strict(at, ScrollStrategy::Top);
        }
    }

    fn copy(&self, json: bool, window: &mut Window, cx: &mut App) {
        let Some(line) = &self.line else { return };
        let (text, said) = match json {
            true => (
                serde_json::to_string_pretty(&line.raw).unwrap_or_default(),
                "Copied the line as JSON",
            ),
            false => (line.whole(), "Copied the message"),
        };
        ui::copy(crate::ui::copied_part(said), text, cx);
        ui::notice::done(said, window, cx);
    }

    /// How many lines the request has, once that is known.
    fn found(&self) -> Option<usize> {
        self.request.value.value().map(Vec::len)
    }

    fn render_json_line(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(line) = self.json.get(i) else {
            return div().into_any_element();
        };
        let quiet = roles(cx).quiet;
        let fold = line.open.map(|open| {
            let at = line.at.clone();
            let name = line.key.clone().unwrap_or_else(|| "this part".into());
            let (icon, word) = match open {
                true => (IconName::ChevronDown, "Fold"),
                false => (IconName::ChevronRight, "Open"),
            };
            icon_button(ui::id(format!("json-fold-{i}")), icon, format!("{word} {name}"))
                .xsmall()
                .tab_stop(false)
                .on_click(cx.listener(move |this, _, _, cx| this.turn(&at, cx)))
        });
        let cut = line.text.chars().count() > LONGEST;
        let value = match &line.leaf {
            // What was read out of a text has no way that a search could ask for.
            Some(_) if line.inside && !cut => div()
                .flex_none()
                .text_code(cx)
                .child(line.text.clone())
                .into_any_element(),
            Some(leaf) if cut => {
                let (name, whole) = (
                    line.key.clone().unwrap_or_else(|| leaf.path.clone()),
                    leaf.value.clone(),
                );
                // What was read out of a text has no way that a search could ask for.
                let acts = ACTS.iter().filter(|(act, _)| !line.inside && *act != Act::Copy);
                let acts: Vec<(&str, ui::Handler)> = acts
                    .map(|&(act, name)| {
                        let (panel, leaf) = (cx.weak_entity(), leaf.clone());
                        let run: ui::Handler = Rc::new(move |window: &mut Window, cx: &mut App| {
                            // Copying leaves the value in view; the others change what is behind it.
                            if act != Act::Path {
                                window.close_dialog(cx);
                            }
                            panel
                                .update(cx, |_, cx| cx.emit(PanelEvent::Act(act, leaf.clone())))
                                .ok();
                        });
                        (name, run)
                    })
                    .collect();
                Button::new(ui::id(format!("json-value-{i}")))
                    .ghost()
                    .xsmall()
                    .tab_stop(false)
                    .child(div().text_code(cx).child(shorten_middle(&line.text, LONGEST)))
                    .accessibility_label(format!("All of: {}", line.said()))
                    .on_click(move |_, window, cx| {
                        ui::whole::show(name.clone(), whole.clone(), acts.clone(), window, cx)
                    })
                    .into_any_element()
            }
            Some(leaf) => {
                let (panel, leaf) = (cx.weak_entity(), leaf.clone());
                Button::new(ui::id(format!("json-value-{i}")))
                    .ghost()
                    .xsmall()
                    .tab_stop(false)
                    // The font of code is on the text alone: the menu has the font of the interface.
                    .child(div().text_code(cx).child(shorten_middle(&line.text, LONGEST)))
                    .accessibility_label(format!("More for: {}", line.said()))
                    .dropdown_menu(move |menu, _, _| {
                        ACTS.iter().fold(menu, |menu, (act, name)| {
                            let (panel, leaf, act) = (panel.clone(), leaf.clone(), *act);
                            menu.item(PopupMenuItem::new(*name).on_click(move |_, _, cx| {
                                panel
                                    .update(cx, |_, cx| cx.emit(PanelEvent::Act(act, leaf.clone())))
                                    .ok();
                            }))
                        })
                    })
                    .into_any_element()
            }
            None => div()
                .flex_none()
                .text_code(cx)
                .child(line.text.clone())
                .into_any_element(),
        };
        let original = line.original.map(|shown| {
            let at = format!("{}#original", line.at);
            let name = line.key.clone().unwrap_or_else(|| "this value".into());
            let word = if shown { "Opened out" } else { "Original text" };
            let said = match shown {
                true => format!("Opened out {name}"),
                false => format!("Original text of {name}"),
            };
            Button::new(ui::id(format!("json-original-{i}")))
                .outline()
                .xsmall()
                .tab_stop(false)
                .label(word)
                .accessibility_label(said)
                .on_click(cx.listener(move |this, _, _, cx| this.turn(&at, cx)))
        });
        h_flex()
            .id(ui::id(format!("json-{i}")))
            .test_support()
            .role(Role::ListItem)
            .aria_label(line.said())
            .when_some(line.open, |row, open| row.aria_expanded(open))
            .h(height::LINE)
            .w_full()
            .px(space::SM)
            .gap(space::XS)
            .child(div().flex_none().w(space::LG * line.depth as f32))
            .child(h_flex().flex_none().w(space::XL).children(fold))
            .children(line.key.as_ref().map(|key| {
                div()
                    .flex_none()
                    .text_code(cx)
                    .text_color(quiet)
                    .child(format!("{key}:"))
            }))
            .children(original)
            .child(value)
            .into_any_element()
    }

    fn render_json(&self, cx: &mut Context<Self>) -> AnyElement {
        let longest = (0..self.json.len()).max_by_key(|&i| {
            let line = &self.json[i];
            let key = line.key.as_ref().map_or(0, |k| k.len());
            line.depth * 2 + key + line.text.len().min(LONGEST)
        });
        let list = uniform_list(
            "entry-json",
            self.json.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| this.render_json_line(i, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.json_scroll)
        // Long values are read by scrolling sideways, as far as the longest one needs.
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .with_width_from_item(longest)
        .size_full();
        div()
            .id("json-lines")
            .test_support()
            .role(Role::List)
            .aria_label("The line as JSON")
            .relative()
            .size_full()
            .py(space::SM)
            .child(list)
            .child(Scrollbar::vertical(&self.json_scroll))
            // Always shown: it tells that a long value goes on.
            .child(Scrollbar::horizontal(&self.json_scroll).mode(ScrollbarMode::Always))
            .into_any_element()
    }

    fn render_near_row(i: usize, near: &entry::Near, cx: &App) -> AnyElement {
        let (icon, tone) = state::sign(near.severity);
        let icon = Icon::new(icon).small();
        let icon = match tone {
            Some(tone) => icon.text_color(tone.text(cx)),
            None => icon,
        };
        let name = div().text_code(cx).child(near.message.clone());
        Row::new(ui::id(format!("near-{i}")), name, near.said.clone())
            .icon(icon)
            .below(format!("{} · {}", near.time, near.source))
            .end(near.gap.clone())
            .chosen(near.open)
            .draw(cx)
            .into_any_element()
    }

    /// The lines that belong to the open one, with it among them. Only those in sight are drawn.
    fn render_near(&self, label: &'static str, lines: &[Line], _: &mut Context<Self>) -> AnyElement {
        let Some(open) = &self.line else {
            return div().into_any_element();
        };
        let rows = std::rc::Rc::new(entry::near(lines, open, self.zone));
        let list = uniform_list("near-lines", rows.len(), move |range: std::ops::Range<usize>, _, cx| {
            range
                .map(|i| Self::render_near_row(i, &rows[i], cx))
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.near_scroll)
        .size_full();
        div()
            .id("near")
            .test_support()
            .role(Role::List)
            .aria_label(label)
            .relative()
            .size_full()
            .p(space::XS)
            // Room for the scrollbar beside the times.
            .pr(space::XL)
            .child(list)
            .child(Scrollbar::vertical(&self.near_scroll))
            .into_any_element()
    }

    fn render_request(&self, cx: &mut Context<Self>) -> AnyElement {
        let again = ui::handler(cx, |this: &mut Self, _, cx| this.ask_request(cx));
        match &self.request.value {
            Remote::Failed(error, _) => states::error("request-failed", error, again, cx).into_any_element(),
            Remote::Ready(lines) | Remote::Refreshing(lines) if lines.len() > 1 => {
                self.render_near("The lines of this request", lines, cx)
            }
            // Alone: that is said, with the way to what else can explain the line.
            Remote::Ready(_) | Remote::Refreshing(_) => v_flex()
                .id("request-alone")
                .test_support()
                .role(Role::Status)
                .aria_label(entry::LONE)
                .p(space::MD)
                .gap(space::MD)
                .items_start()
                .child(entry::LONE)
                .child(
                    Button::new("to-around")
                        .fitted()
                        .outline()
                        .label("Show what is around it")
                        .on_click(cx.listener(|this, _, window, cx| this.choose(Tab::Around, window, cx))),
                )
                .into_any_element(),
            _ => states::loading_rows("Reading the lines of this request", 4).into_any_element(),
        }
    }

    fn render_around(&self, cx: &mut Context<Self>) -> AnyElement {
        let again = ui::handler(cx, |this: &mut Self, _, cx| this.ask_around(cx));
        let panel = cx.weak_entity();
        let has_source = self.line.as_ref().is_some_and(|l| l.origin().is_some());
        // A line without a source has only the lines of all of them around it.
        let which = has_source.then(|| {
            let ways = [(false, "The same source"), (true, "All sources")];
            let chosen = segments("around-sources", ways, self.all_sources, move |all, _, cx| {
                panel.update(cx, |p, cx| p.set_sources(*all, cx)).ok();
            });
            div().flex_none().px(space::MD).py(space::SM).child(chosen)
        });
        let body = match &self.around.value {
            Remote::Failed(error, _) => states::error("around-failed", error, again, cx).into_any_element(),
            Remote::Ready(lines) | Remote::Refreshing(lines) if lines.len() > 1 => {
                self.render_near("The lines around this one", lines, cx)
            }
            Remote::Ready(_) | Remote::Refreshing(_) => div()
                .id("around-alone")
                .test_support()
                .role(Role::Status)
                .aria_label(entry::NONE_AROUND)
                .p(space::MD)
                .child(entry::NONE_AROUND)
                .into_any_element(),
            _ => states::loading_rows("Reading the lines around this one", 6).into_any_element(),
        };
        v_flex()
            .size_full()
            .children(which)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let both = |name: &str| (name.to_string(), name.to_string());
        let mut tabs = vec![(Tab::Fields, both("Fields")), (Tab::Json, both("JSON"))];
        if self.line.as_ref().is_some_and(|l| entry::request_id(l).is_some()) {
            tabs.push((Tab::Request, entry::request_tab(self.found())));
        }
        tabs.push((Tab::Around, both("Same time")));
        let panel = cx.weak_entity();
        let bar = tight_views("entry-tabs", tabs, self.tab, move |tab, window, cx| {
            panel.update(cx, |p, cx| p.choose(*tab, window, cx)).ok();
        });
        h_flex()
            .flex_none()
            .px(space::SM)
            .gap(space::SM)
            .child(div().flex_1().min_w_0().child(bar))
            .child(self.render_menu(cx))
    }

    /// What can be done with the whole line, and the way to its request.
    fn render_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let panel = cx.weak_entity();
        let has_id = self.line.as_ref().is_some_and(|l| entry::request_id(l).is_some());
        let request = has_id.then(|| match self.found() {
            Some(n) => format!("This request: {}", plural(n as i128, "line", "lines")),
            None => "This request".to_string(),
        });
        let link = self.line.as_ref().and_then(|l| View::of_line(&self.project, l));
        let link = link.map(|view| view.link());
        icon_button("entry-menu", IconName::Ellipsis, "Copy this line, and more").dropdown_menu(move |menu, _, _| {
            let copy = |name: &'static str, json: bool| {
                let panel = panel.clone();
                PopupMenuItem::new(name).on_click(move |_, window, cx| {
                    panel.update(cx, |p, cx| p.copy(json, window, cx)).ok();
                })
            };
            let menu = menu.item(copy("Copy message", false)).item(copy("Copy JSON", true));
            let menu = menu.when_some(link.clone(), |menu, link| {
                menu.item(PopupMenuItem::new("Copy link").on_click(move |_, window, cx| {
                    ui::copy("Link", link.clone(), cx);
                    ui::notice::done("Copied a link to this line", window, cx);
                }))
            });
            menu.when_some(request.clone(), |menu, request| {
                let panel = panel.clone();
                menu.item(PopupMenuItem::new(request).on_click(move |_, window, cx| {
                    panel.update(cx, |p, cx| p.choose(Tab::Request, window, cx)).ok();
                }))
            })
        })
    }
}

impl Side for Panel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.facts.update(cx, |f, _| f.restart());
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for Panel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.tab {
            Tab::Fields => self.facts.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let head = Head::new("panel-title", self.title.clone())
            .icon(self.icon)
            .button(
                button(
                    "row-before",
                    IconName::ChevronUp,
                    "The line above",
                    cloud_core::platform::on_mac("⌥↑", "Alt+↑"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(-1)))),
            )
            .button(
                button(
                    "row-after",
                    IconName::ChevronDown,
                    "The line below",
                    cloud_core::platform::on_mac("⌥↓", "Alt+↓"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close))),
            );
        let body = match self.tab {
            Tab::Fields => self.facts.clone().into_any_element(),
            Tab::Json => self.render_json(cx),
            Tab::Request => self.render_request(cx),
            Tab::Around => self.render_around(cx),
        };
        v_flex()
            .id("logs-panel")
            .test_support()
            .role(Role::Region)
            .aria_label(self.title.clone())
            .track_focus(&self.focus)
            .size_full()
            .text_body()
            .child(head)
            .children(self.gone.then(|| strip("line-gone", Tone::Quiet, GONE)))
            .child(self.render_tabs(cx))
            .children(cards::strip("entry-tabs", self.tab.name(), cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}
