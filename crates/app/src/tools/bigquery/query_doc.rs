//! A query tab: the SQL, its parameters and the location it runs in.

use super::actions::Run;
use super::assist::Assist;
use super::params::{BigQueryKinds, ParamForm};
use super::run::Runs;
use super::{Common, DocEvent};
use crate::ui::actions::{FormatSql, Save};
use crate::ui::controls::Fitted as _;
use crate::ui::params::ParamsChanged;
use crate::ui::queries::Shelf;
use crate::ui::query::{self, Script, Writes};
use crate::ui::tokens::space;
use cloud_core::bigquery::sql::{format, used};
use cloud_core::spanner::request::Param;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};

const AUTOMATIC: &str = "Automatic";

pub fn shelf(project: &str) -> Shelf {
    Shelf {
        tool: super::ID,
        project: project.to_string().into(),
        place: "location",
    }
}

pub struct QueryDoc {
    pub(super) common: Common,
    /// Empty while it follows from the SQL.
    pub(super) location: String,
    pub(super) script: Script,
    pub(super) params: Entity<ParamForm>,
    pub(super) runs: Runs,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for QueryDoc {}

impl Focusable for QueryDoc {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.script.focus_handle(cx)
    }
}

impl QueryDoc {
    pub fn new(
        common: Common,
        location: String,
        sql: String,
        known: Vec<Param>,
        saved_as: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let install = |state: &mut _| Assist::install(common.catalog.clone(), state);
        let script = Script::new(sql, saved_as, install, window, cx);
        let params = cx.new(|_| ParamForm::new(BigQueryKinds, known));
        let subscriptions = vec![
            cx.subscribe_in(script.editor(), window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.script.clear_mistake(cx);
                    this.follow(window, cx);
                    cx.emit(DocEvent::Changed);
                }
            }),
            cx.subscribe(&params, |this, _, _: &ParamsChanged, cx| {
                this.look(cx);
                cx.emit(DocEvent::Changed);
            }),
            // Moving the cursor can choose another statement.
            cx.observe(script.editor(), |this, _, cx| this.look(cx)),
            cx.observe(&common.catalog, |this, _, cx| {
                this.read_names(cx);
                cx.notify();
            }),
        ];
        let (runs, watched) = Runs::new(window, cx);
        let mut this = Self {
            runs,
            common,
            location,
            script,
            params,
            _subscriptions: subscriptions.into_iter().chain([watched]).collect(),
        };
        this.follow(window, cx);
        this
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sql = self.script.text(cx);
        self.params.update(cx, |p, cx| p.follow(&sql, window, cx));
        self.read_names(cx);
        self.look(cx);
        cx.notify();
    }

    /// Reads the tables and schemas that the SQL names, so that they can be offered.
    fn read_names(&mut self, cx: &mut Context<Self>) {
        let sql = self.script.text(cx);
        let catalog = self.common.catalog.read(cx);
        let datasets: Vec<String> = catalog
            .datasets
            .get()
            .into_iter()
            .flatten()
            .map(|d| d.id.clone())
            .filter(|id| sql.contains(&format!("{id}.")))
            .collect();
        let tables: Vec<_> = used(&sql)
            .iter()
            .filter_map(|u| u.table())
            .filter_map(|(dataset, table)| {
                let listing = catalog.listings.get(dataset)?;
                listing.tables.iter().find(|t| t.id == table).cloned()
            })
            .collect();
        let missing = datasets.iter().any(|d| !catalog.listings.contains_key(d))
            || tables.iter().any(|t| catalog.table(&t.dataset, &t.id).is_none());
        if !missing {
            return;
        }
        self.common.catalog.update(cx, |c, cx| {
            datasets.iter().for_each(|d| c.need_tables(d, cx));
            tables.iter().for_each(|t| c.need_table(t, cx));
        });
    }

    /// The dataset of the first table that the SQL names, and where it is.
    fn found_location(&self, cx: &App) -> Option<(String, String)> {
        let sql = self.script.text(cx);
        let catalog = self.common.catalog.read(cx);
        used(&sql).iter().filter_map(|u| u.table()).find_map(|(dataset, _)| {
            let location = catalog.location_of(dataset)?;
            Some((dataset.to_string(), location.to_string()))
        })
    }

    fn choose_location(&mut self, location: String, cx: &mut Context<Self>) {
        self.location = location;
        self.look(cx);
        cx.emit(DocEvent::Changed);
        cx.notify();
    }

    fn render_location(&self, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shown = match (self.location.as_str(), self.found_location(cx)) {
            ("", Some((dataset, location))) => format!("{location}, where {dataset} is"),
            ("", None) => AUTOMATIC.into(),
            (chosen, _) => chosen.to_string(),
        };
        let chosen = self.location.clone();
        let locations = self.common.catalog.read(cx).locations();
        let view = cx.weak_entity();
        DropdownButton::new("location")
            .button(
                Button::new("location-shown")
                    .fitted()
                    .ghost()
                    .icon(IconName::Globe)
                    .label(match (narrow, self.location.as_str(), self.found_location(cx)) {
                        (false, ..) => format!("Location: {shown}"),
                        (true, "", Some((_, location))) => location,
                        (true, ..) => shown.clone(),
                    })
                    .accessibility_label(format!("Location: {shown}")),
            )
            .menu_accessibility_label("Choose a location")
            .dropdown_menu(move |menu, _, _| {
                let all = std::iter::once(String::new()).chain(locations.clone());
                all.fold(menu, |menu, location| {
                    let label = match location.is_empty() {
                        true => AUTOMATIC.to_string(),
                        false => location.clone(),
                    };
                    let view = view.clone();
                    menu.item(
                        PopupMenuItem::new(label)
                            .checked(location == chosen)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| this.choose_location(location.clone(), cx))
                                    .ok();
                            }),
                    )
                })
            })
    }

    /// What the tab remembers: where it runs, the SQL and the parameters.
    pub fn kept(&self, cx: &App) -> (String, String, Vec<Param>) {
        let params = self.params.read(cx).filled();
        (self.location.clone(), self.script.text(cx), params)
    }

    pub fn saved_as(&self) -> Option<&str> {
        self.script.saved_as.as_deref()
    }

    /// Its saved query has another name now, or is gone.
    pub fn renamed(&mut self, to: Option<String>) {
        self.script.saved_as = to;
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.script.focus(window, cx);
    }
}

impl Writes for QueryDoc {
    fn script(&self) -> &Script {
        &self.script
    }

    fn script_mut(&mut self) -> &mut Script {
        &mut self.script
    }

    fn shelf(&self) -> Shelf {
        shelf(&self.common.project)
    }

    fn place(&self) -> String {
        self.location.clone()
    }

    fn formatted(sql: &str) -> String {
        format(sql)
    }

    fn saved(&mut self, _: String, cx: &mut Context<Self>) {
        cx.emit(DocEvent::Changed);
    }
}

impl Render for QueryDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let location = self.render_location(query::narrow(window), cx).into_any_element();
        let params = (!self.params.read(cx).is_empty()).then(|| self.params.clone());
        let place = h_flex()
            .gap(space::SM)
            .child(location)
            .child(self.render_limit(cx))
            .into_any_element();
        let run = self.render_run(cx).into_any_element();
        let toolbar = query::toolbar::<Self>(run, place, window, cx);
        let results = self.render_results(window, cx);
        v_flex()
            .id("query")
            .key_context("Query")
            .size_full()
            .on_action(cx.listener(|this, _: &FormatSql, window, cx| query::format(this, window, cx)))
            .on_action(cx.listener(|this, _: &Run, window, cx| this.run(window, cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| query::save(this, window, cx)))
            .child(toolbar)
            .children(params)
            .child(self.script.area(results, window, cx))
    }
}
