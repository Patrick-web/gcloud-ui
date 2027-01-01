//! Choosing a database: in a dialog, or in the work area when none is open.

use super::catalog::Catalog;
use crate::ui::controls::Fitted as _;
use crate::ui::search_list::SearchList;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, dialog, states};
use cloud_core::console;
use cloud_core::format::{plural, short_name};
use cloud_core::spanner::schema::fits;
use cloud_gcp::spanner::Instance;
use gpui_kit::assets::IconName;
use gpui_kit::component::command::CommandItem;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, SharedString, Subscription, Window, div};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum Picked {
    Database(String),
    Instance(String),
}

/// What the list is for. From a dialog, the keyboard may go back to the button that opened it.
#[derive(Clone)]
pub enum Offers {
    /// Databases with their instances, in the work area.
    Page,
    /// The same, in a dialog.
    Databases(Option<FocusHandle>),
    /// Only instances, in a dialog.
    Instances(FocusHandle),
}

impl Offers {
    pub fn back(&self) -> Option<&FocusHandle> {
        match self {
            Offers::Page => None,
            Offers::Databases(back) => back.as_ref(),
            Offers::Instances(back) => Some(back),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Line {
    Instance(Instance),
    Database {
        name: String,
        state: String,
    },
    /// Spanner databases that speak PostgreSQL open in the web console.
    Postgres(String),
    /// The databases of this instance.
    Loading(String),
    /// The user stopped it.
    Stopped {
        instance: String,
        title: String,
    },
    None(String),
    Failed {
        instance: String,
        title: String,
        reason: String,
    },
}

impl Line {
    fn key(&self) -> SharedString {
        let (kind, name) = match self {
            Line::Instance(i) => ("instance", &i.name),
            Line::Database { name, .. } | Line::Postgres(name) => ("database", name),
            Line::Loading(instance) => ("loading", instance),
            Line::Stopped { instance, .. } | Line::Failed { instance, .. } => ("again", instance),
            Line::None(title) => ("none", title),
        };
        format!("{kind} {name}").into()
    }
}

pub struct Picker {
    project: String,
    catalog: Entity<Catalog>,
    list: SearchList<Line>,
    /// Holds the keyboard while there is no list yet.
    focus: FocusHandle,
    listed: bool,
    current: Option<String>,
    in_dialog: bool,
    only_instances: bool,
    /// Not an event: the picker is gone with its dialog before anybody could hear one.
    done: Done,
    query: String,
    _catalog: Subscription,
}

type Done = Rc<dyn Fn(Picked, &mut Window, &mut App)>;

impl Picker {
    pub fn new(
        project: String,
        catalog: Entity<Catalog>,
        current: Option<String>,
        offers: &Offers,
        done: impl Fn(Picked, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let only_instances = matches!(offers, Offers::Instances(_));
        let mut list = SearchList::new(window, cx);
        if let Some(name) = &current {
            let kind = if only_instances { "instance" } else { "database" };
            list = list.start_at(format!("{kind} {name}"));
        }
        let focus = cx.focus_handle();
        // The databases are asked for as soon as the instances are known.
        let _catalog = cx.observe(&catalog, |_, catalog, cx| {
            catalog.update(cx, |c, cx| c.need_databases(cx));
            cx.notify();
        });
        catalog.update(cx, |c, cx| c.need_databases(cx));
        Self {
            project,
            catalog,
            list,
            focus,
            listed: false,
            current,
            in_dialog: !matches!(offers, Offers::Page),
            only_instances,
            done: Rc::new(done),
            query: String::new(),
            _catalog,
        }
    }

    /// Moves the keyboard to the search field, or keeps it here until there is one.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match self.listed {
            true => self.list.focus(window, cx),
            false => self.focus.focus(window, cx),
        }
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut App) {
        let picker = this.clone();
        dialog::layer(
            this,
            move |window, cx| picker.update(cx, |p, cx| p.focus(window, cx)),
            window,
            cx,
        );
    }

    fn choose(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = self.list.at(index) else {
            return;
        };
        let picked = match line {
            Line::Instance(i) => Picked::Instance(i.name),
            Line::Database { name, .. } => Picked::Database(name),
            Line::Postgres(name) => {
                let instance = short_name(super::catalog::instance_of(&name)).to_string();
                let url = console::spanner(&self.project, Some(&instance), Some(short_name(&name)), None);
                cx.open_url(&url);
                return;
            }
            Line::Failed { instance, .. } | Line::Stopped { instance, .. } => {
                self.catalog.update(cx, |c, cx| c.load_databases(&instance, cx));
                return;
            }
            Line::Loading(_) | Line::None(_) => return,
        };
        if self.in_dialog {
            window.close_dialog(cx);
        }
        // After the dialog gave the keyboard back.
        let done = self.done.clone();
        window.defer(cx, move |window, cx| done(picked, window, cx));
    }

    /// Every instance with its databases under it, as far as they fit the search.
    fn arrange(&self, cx: &App) -> Vec<Line> {
        let catalog = self.catalog.read(cx);
        let mut out = vec![];
        for i in catalog.instances.get().into_iter().flatten() {
            let title = catalog.instance_title(&i.name);
            let fit = |line: &Line| self.query.trim().is_empty() || fits(&words(line, &title), &self.query);
            if self.only_instances {
                out.extend(Some(Line::Instance(i.clone())).filter(fit));
                continue;
            }
            let mut inside = vec![];
            match catalog.databases(&i.name) {
                Some(d) => {
                    // With older ones on screen, the bar above says it once for all.
                    if let (Some(e), None) = (d.value.error(), d.get()) {
                        inside.push(Line::Failed {
                            instance: i.name.clone(),
                            title: title.clone(),
                            reason: e.title(),
                        });
                    }
                    let found = d.get().map(Vec::as_slice).unwrap_or_default();
                    inside.extend(found.iter().map(|d| match d.is_postgres() {
                        true => Line::Postgres(d.name.clone()),
                        false => Line::Database {
                            name: d.name.clone(),
                            state: d.state.clone(),
                        },
                    }));
                    if d.get().is_some_and(Vec::is_empty) {
                        inside.push(Line::None(title.clone()));
                    }
                    match &d.value {
                        cloud_core::Remote::Loading => inside.push(Line::Loading(i.name.clone())),
                        cloud_core::Remote::Idle => inside.push(Line::Stopped {
                            instance: i.name.clone(),
                            title: title.clone(),
                        }),
                        _ => {}
                    }
                }
                None => inside.push(Line::Loading(i.name.clone())),
            }
            inside.retain(fit);
            let instance = Line::Instance(i.clone());
            // Found by a database: the instance above it says where it is.
            match self.query.trim().is_empty() {
                true => {
                    out.push(instance);
                    out.extend(inside);
                }
                false => {
                    out.extend(inside);
                    if fit(&instance) {
                        out.push(instance);
                    }
                }
            }
        }
        out
    }
}

fn size_of(i: &Instance) -> String {
    match i.processing_units {
        0 => String::new(),
        n if n % 1000 == 0 => plural(n / 1000, "node", "nodes"),
        n => format!("{} processing units", cloud_core::format::count(n)),
    }
}

/// What a line is found by, and what a screen reader says.
fn words(line: &Line, instance: &str) -> String {
    match line {
        Line::Instance(i) => format!("{instance}, instance, {}, {}", short_name(&i.config), size_of(i)),
        Line::Database { name, .. } => format!("{} in {instance}", short_name(name)),
        Line::Postgres(name) => format!(
            "{} in {instance}, PostgreSQL, opens in the web console",
            short_name(name)
        ),
        Line::Loading(_) => format!("Loading the databases of {instance}"),
        Line::Stopped { title, .. } => format!("The databases of {title} were not loaded. Load them"),
        Line::None(title) => format!("No databases in {title}"),
        Line::Failed { title, reason, .. } => {
            format!("The databases of {title} did not load. {reason}. Try again")
        }
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.listed = self.catalog.read(cx).instances.get().is_some_and(|i| !i.is_empty());
        if self.listed && self.focus.is_focused(window) {
            self.list.focus(window, cx);
        }
        // While the instances load, the wait stands in the middle of all the room there is.
        let waits = matches!(self.catalog.read(cx).instances.value, cloud_core::Remote::Loading);
        let content = self.render_content(window, cx);
        div()
            .w_full()
            .when(waits, |d| d.h_full())
            .track_focus(&self.focus)
            .child(content)
    }
}

impl Picker {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let instances = &self.catalog.read(cx).instances;
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| {
                c.load_instances(cx);
                c.reload_databases(cx);
            });
        });
        match &instances.value {
            cloud_core::Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            cloud_core::Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                return states::loading("Loading instances", stop, window, cx).into_any_element();
            }
            cloud_core::Remote::Failed(e, None) => {
                return states::error("instances-error", e, retry, cx).into_any_element();
            }
            other if other.value().is_some_and(Vec::is_empty) => {
                let url = console::spanner(&self.project, None, None, None);
                return states::empty(
                    IconName::Database,
                    "No Spanner instances",
                    "This project has none yet.",
                    cx,
                )
                .child(
                    gpui_kit::component::button::Button::new("create-instance")
                        .fitted()
                        .label("Create one in the web console")
                        .icon(IconName::ExternalLink)
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                )
                .into_any_element();
            }
            _ => {}
        }
        let stale = instances.value.error().cloned().zip(Some(instances.at));
        let stale = stale.or_else(|| self.catalog.read(cx).stale_databases());
        let stale = stale.and_then(|(e, at)| states::stale_bar("instances-stale", &e, at, retry, cx));
        let lines = self.arrange(cx);
        let catalog = self.catalog.read(cx);
        let mut title = String::new();
        let mut items = vec![];
        for line in &lines {
            if let Line::Instance(i) = line {
                title = catalog.instance_title(&i.name);
            }
            let name = match line {
                Line::Database { name, .. } | Line::Postgres(name) => Some(name),
                _ => None,
            };
            let own = match line {
                Line::Instance(i) if self.only_instances => Some(&i.name),
                _ => name,
            };
            if let Some(name) = name {
                title = catalog.instance_title(super::catalog::instance_of(name));
            }
            let current = own.is_some() && own == self.current.as_ref();
            items.push(item(
                line.clone(),
                title.clone(),
                current,
                !self.query.trim().is_empty(),
            ));
        }
        let view = cx.entity().downgrade();
        let on_query = {
            let view = view.clone();
            move |query: &str, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.query = query.to_string();
                    cx.notify();
                })
                .ok();
            }
        };
        let lines = lines.into_iter().map(|line| (line.key(), line)).collect();
        self.list.set(&self.query, vec![lines], window, cx);
        let (words, title, nothing) = match self.only_instances {
            true => ("Search instances", "Search instances", "No instance matches"),
            false => (
                "Search databases and instances",
                "Search databases",
                "No database matches",
            ),
        };
        let mut command = self
            .list
            .command(words, title, !self.in_dialog, cx)
            .max_h(crate::ui::list_height(26., false, window))
            .empty(|_, _, cx| states::empty(IconName::SearchX, nothing, "Try fewer letters.", cx))
            .on_query(on_query)
            .on_confirm(move |index, window, cx| {
                view.update(cx, |this, cx| this.choose(index, window, cx)).ok();
            });
        for i in items {
            command = command.item(i);
        }
        // On the page the list is a card, and the note stands above it. In a layer they touch.
        let stale = stale.map(|note| if self.in_dialog { note } else { note.apart() });
        v_flex()
            .w_full()
            .when(!self.in_dialog, |col| col.gap(space::SM))
            .children(stale)
            .child(self.list.frame(command))
            .into_any_element()
    }
}

fn item(line: Line, title: String, current: bool, searching: bool) -> CommandItem {
    let mut label = words(&line, &title);
    if current {
        label.push_str(", open now");
    }
    CommandItem::new().label(label).child(move |_, cx| {
        let muted = cx.theme().muted_foreground;
        let quiet = |text: String| div().flex_none().text_body().text_color(muted).child(text);
        let row = h_flex()
            .w_full()
            .gap(space::MD)
            .when(!matches!(line, Line::Instance(_)) && !searching, |r| r.pl(space::XXL));
        let icon = |name| Icon::new(name).small().text_color(muted);
        match &line {
            Line::Instance(i) => row
                .child(icon(IconName::Server))
                .child(div().flex_1().min_w_0().truncate().text_heading().child(title.clone()))
                .when(i.state == "CREATING", |r| r.child(quiet("Being created".into())))
                .child(quiet(short_name(&i.config).to_string()))
                .child(quiet(size_of(i)))
                .when(current, |r| r.child(quiet("Open now".into()))),
            Line::Database { name, state } => row
                .child(icon(IconName::Database))
                .child(div().flex_1().min_w_0().truncate().child(short_name(name).to_string()))
                .when(state == "READY_OPTIMIZING", |r| {
                    r.child(quiet("Ready, optimizing after a restore".into()))
                })
                .when(state == "CREATING", |r| r.child(quiet("Being created".into())))
                .when(current, |r| r.child(quiet("Open now".into())))
                .when(searching, |r| r.child(quiet(title.clone()))),
            Line::Postgres(name) => row
                .child(icon(IconName::Database))
                .child(div().flex_1().min_w_0().truncate().child(short_name(name).to_string()))
                .child(quiet("PostgreSQL, opens in the web console".into()))
                .child(icon(IconName::ExternalLink)),
            Line::Loading(_) => row
                .child(Spinner::new().xsmall())
                .child(quiet("Loading databases".into())),
            Line::Stopped { .. } => row
                .child(icon(IconName::RotateCw))
                .child(quiet("Loading was cancelled. Load the databases".into())),
            Line::None(_) => row.child(quiet("No databases yet".into())),
            Line::Failed { reason, .. } => row
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .text_color(cx.theme().warning),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("The databases did not load: {reason}")),
                )
                .child(quiet("Try again".into())),
        }
    })
}
