//! How one service has been doing: requests, errors, response time and instances. Read when
//! looked at, and never again by itself.

use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::segments;
use crate::ui::desk::missing;
use crate::ui::graph::{Graph, Hue};
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::run::stretches;
use cloud_gcp::run::Measure;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div};
use time::OffsetDateTime;

const GRAPHS: [(Measure, &str, &str); 4] = [
    (Measure::Requests, "run-graph-requests", "Requests"),
    (Measure::Errors, "run-graph-errors", "Server errors"),
    (Measure::Latency, "run-graph-latency", "Response time, 95 of 100"),
    (Measure::Instances, "run-graph-instances", "Instances"),
];

type Read = Vec<Result<Vec<Option<f64>>, CloudError>>;

fn said(measure: Measure, value: f64) -> String {
    match measure {
        Measure::Requests | Measure::Errors if value < 10. => format!("{value:.2} a second"),
        Measure::Requests | Measure::Errors => format!("{value:.0} a second"),
        Measure::Latency if value < 1000. => format!("{value:.0} ms"),
        Measure::Latency => format!("{:.1} s", value / 1000.),
        Measure::Instances => format!("{value:.0}"),
    }
}

pub struct Vitals {
    project: String,
    location: String,
    service: String,
    minutes: u32,
    read: Load<Read>,
}

impl Vitals {
    pub fn new(project: String, location: String, service: String) -> Self {
        Self {
            project,
            location,
            service,
            minutes: 60,
            read: Load::default(),
        }
    }

    pub fn busy(&self) -> bool {
        self.read.value.is_busy()
    }

    pub fn cancel(&mut self) {
        self.read.cancel();
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let (location, service, minutes) = (self.location.clone(), self.service.clone(), self.minutes);
        let work = async move {
            let all =
                GRAPHS.map(|(measure, _, _)| cloud.metrics.series(&project, &location, &service, measure, minutes));
            let found = futures::future::join_all(all).await;
            // When nothing at all came, what was read before stays.
            if let Some(Err(e)) = found.first().filter(|_| found.iter().all(Result::is_err)) {
                return Err(e.clone());
            }
            let now = OffsetDateTime::now_utc().unix_timestamp();
            let whole = |points: Vec<(i64, f64)>| stretches(&points, now, minutes);
            Ok(found.into_iter().map(|r| r.map(whole)).collect::<Read>())
        };
        load::start_with(
            self,
            cx,
            load::place(|h: &mut Self| &mut h.read),
            work,
            |_, found, _| found,
        );
    }

    fn look(&mut self, minutes: u32, cx: &mut Context<Self>) {
        self.minutes = minutes;
        // The bars of another time would be read as those of this one.
        self.read = Load::default();
        self.load(cx);
    }

    /// Why a graph is missing or old, when one is.
    fn failure(&self) -> Option<CloudError> {
        let refused = || self.read.get()?.iter().find_map(|r| r.as_ref().err().cloned());
        self.read.value.error().cloned().or_else(refused)
    }

    fn graph(&self, place: usize) -> Graph {
        let (measure, id, title) = GRAPHS[place];
        let found = self.read.get().and_then(|all| all.get(place));
        let values = match found {
            Some(Ok(values)) => values,
            // Why is said once, above the graphs.
            Some(Err(_)) => return Graph::new(id, title, "Not read"),
            None if self.busy() => return Graph::new(id, title, "Reading"),
            None => return Graph::new(id, title, "Not read"),
        };
        let (latest, most) = (
            values.iter().rev().flatten().next(),
            values.iter().flatten().copied().reduce(f64::max),
        );
        let (Some(latest), Some(most)) = (latest, most) else {
            return Graph::new(id, title, "Nothing in this time");
        };
        let words = format!("Latest {}, highest {}", said(measure, *latest), said(measure, most));
        let from = match self.minutes {
            60 => "1 hour ago".into(),
            m => format!("{} hours ago", m / 60),
        };
        let graph = Graph::new(id, title, words)
            .bars(values, move |v| said(measure, v))
            .ends(from, "Now");
        graph.hue(match measure {
            Measure::Requests => Hue::Green,
            Measure::Errors => Hue::Red,
            Measure::Latency => Hue::Violet,
            Measure::Instances => Hue::Blue,
        })
    }
}

impl Render for Vitals {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = cx.entity().downgrade();
        let range = segments(
            "run-range",
            [(60, "1 hour"), (360, "6 hours"), (1440, "24 hours")],
            self.minutes,
            move |minutes, _, cx| {
                let minutes = *minutes;
                page.update(cx, |h, cx| h.look(minutes, cx)).ok();
            },
        );
        let again = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let column = v_flex().pt(space::LG).gap(space::MD).child(h_flex().child(range));
        match self.failure().filter(|_| !self.busy()) {
            // Nothing was read at all: one message in the place of four empty graphs.
            Some(e) if self.read.get().is_none() => column.child(states::error("run-graphs-error", &e, again, cx)),
            failed => {
                let graphs = (0..GRAPHS.len()).map(|i| self.graph(i));
                let note = failed.map(|e| {
                    let text = format!("Not every graph was read. {e}");
                    missing("run-graphs-missing", text, ("run-graphs-again", &again), [])
                });
                column
                    .children(note)
                    .child(div().grid().grid_cols(2).gap(space::XL).children(graphs))
            }
        }
    }
}
