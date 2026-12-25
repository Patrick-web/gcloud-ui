//! Changing what is known about a file: type, caching and the like, and own fields.
//! Old and new are shown before saving, and nothing is saved over somebody else's change.

use super::catalog::api;
use crate::state::AppState;
use crate::ui;
use cloud_core::storage::Object;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::storage::At;
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, Role, SharedString, Subscription, Task, TestSupportExt as _, Window, div, relative, rems,
};
use serde_json::{Map, Value, json};
use std::rc::Rc;

/// Label, name in the API, and an example.
const FIELDS: [(&str, &str, &str); 5] = [
    ("Content type", "contentType", "image/png"),
    ("Caching", "cacheControl", "public, max-age=3600"),
    (
        "Disposition",
        "contentDisposition",
        "attachment; filename=\"report.pdf\"",
    ),
    ("Encoding", "contentEncoding", "gzip"),
    ("Language", "contentLanguage", "en"),
];

fn known(o: &Object) -> [&str; 5] {
    [
        &o.content_type,
        &o.cache_control,
        &o.content_disposition,
        &o.content_encoding,
        &o.content_language,
    ]
}

/// What the fields say now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub web: Vec<String>,
    pub own: Vec<(String, String)>,
}

impl Draft {
    #[cfg(test)]
    fn of(o: &Object) -> Self {
        Self {
            web: known(o).map(String::from).to_vec(),
            own: o.metadata.clone().into_iter().collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub name: String,
    pub old: String,
    pub new: String,
}

/// The differences, and what to send for them. Only what differs is sent.
pub fn changes(o: &Object, draft: &Draft) -> Result<(Vec<Change>, Value), String> {
    let mut list = vec![];
    let mut body = Map::new();
    // An empty value takes the field away.
    let sent = |v: &str| match v.is_empty() {
        true => Value::Null,
        false => json!(v),
    };
    for (((label, name, _), old), new) in FIELDS.iter().zip(known(o)).zip(&draft.web) {
        let new = new.trim();
        if old != new {
            list.push(Change {
                name: (*label).into(),
                old: old.into(),
                new: new.into(),
            });
            body.insert((*name).into(), sent(new));
        }
    }
    let mut own = Map::new();
    let mut seen: Vec<&str> = vec![];
    for (name, new) in &draft.own {
        let name = name.trim();
        if name.is_empty() && new.trim().is_empty() {
            continue;
        }
        if name.is_empty() {
            return Err(format!("Give the field with the value \"{}\" a name.", new.trim()));
        }
        if seen.contains(&name) {
            return Err(format!("The field \"{name}\" is there twice."));
        }
        seen.push(name);
        let old = o.metadata.get(name);
        if old.map(String::as_str) != Some(new.as_str()) {
            list.push(Change {
                name: name.into(),
                old: old.cloned().unwrap_or_default(),
                new: new.clone(),
            });
            own.insert(name.into(), json!(new));
        }
    }
    for (name, old) in &o.metadata {
        if !seen.contains(&name.as_str()) {
            list.push(Change {
                name: name.clone(),
                old: old.clone(),
                new: String::new(),
            });
            own.insert(name.clone(), Value::Null);
        }
    }
    if !own.is_empty() {
        body.insert("metadata".into(), own.into());
    }
    Ok((list, body.into()))
}

struct Own {
    id: usize,
    name: Entity<InputState>,
    value: Entity<InputState>,
    _events: [Subscription; 2],
}

type Done = Rc<dyn Fn(Object, &mut Window, &mut App)>;

pub struct Edit {
    at: At,
    /// As it was read last. Saving works only while the server still has this one.
    object: Object,
    web: Vec<Entity<InputState>>,
    own: Vec<Own>,
    next: usize,
    /// Somebody else changed the file while it was edited.
    overtaken: bool,
    failed: Option<CloudError>,
    saving: Option<Task<()>>,
    done: Done,
    _events: Vec<Subscription>,
}

impl Edit {
    pub fn open(
        at: At,
        object: Object,
        done: impl Fn(Object, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let title = format!("Edit {}", cloud_core::storage::place::leaf(&object.name));
        let view = cx.new(|cx| Self::new(at, object, Rc::new(done), window, cx));
        let first = view.read(cx).web[0].clone();
        window.open_dialog(cx, move |dialog, window, _| {
            let rem = window.rem_size();
            let room = window.viewport_size();
            let width = (room.width - rems(2.).to_pixels(rem)).min(rems(42.).to_pixels(rem));
            dialog
                .title(title.clone())
                .on_ok(|_, _, _| false)
                .w(width)
                .child(view.clone())
        });
        first.update(cx, |s, cx| s.focus(window, cx));
    }

    fn new(at: At, object: Object, done: Done, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let web: Vec<_> = known(&object)
            .iter()
            .zip(FIELDS)
            .map(|(value, (_, _, example))| {
                let value = value.to_string();
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .default_value(value)
                        .placeholder(format!("For example {example}"))
                })
            })
            .collect();
        let events = web.iter().map(|i| Self::listen(i, window, cx)).collect();
        let mut this = Self {
            at,
            web,
            own: vec![],
            next: 0,
            overtaken: false,
            failed: None,
            saving: None,
            done,
            _events: events,
            object,
        };
        for (k, v) in this.object.metadata.clone() {
            this.add(k, v, window, cx);
        }
        this
    }

    fn listen(input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save(window, cx),
            InputEvent::Change => {
                this.failed = None;
                cx.notify();
            }
            _ => {}
        })
    }

    fn add(&mut self, name: String, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let mut field = |value: String, hint: &'static str| {
            cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(hint))
        };
        let (name, value) = (field(name, "Name"), field(value, "Value"));
        let events = [Self::listen(&name, window, cx), Self::listen(&value, window, cx)];
        self.own.push(Own {
            id: self.next,
            name,
            value,
            _events: events,
        });
        self.next += 1;
        cx.notify();
    }

    fn draft(&self, cx: &App) -> Draft {
        let text = |i: &Entity<InputState>| i.read(cx).value().to_string();
        Draft {
            web: self.web.iter().map(text).collect(),
            own: self.own.iter().map(|o| (text(&o.name), text(&o.value))).collect(),
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok((list, body)) = changes(&self.object, &self.draft(cx)) else {
            return;
        };
        if list.is_empty() || self.saving.is_some() {
            return;
        }
        self.failed = None;
        let (api, at, object) = (api(cx), self.at.clone(), self.object.clone());
        let call = AppState::cloud(cx).runtime.run(async move {
            match api.patch(&at, &object, body).await {
                Ok(o) => Ok((o, true)),
                // Read what is there now, so that it can be compared.
                Err(e) if e.kind == ErrorKind::Conflict => Ok((api.object(&at, &object.name, None).await?, false)),
                Err(e) => Err(e),
            }
        });
        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.saving = None;
                match result {
                    Ok((object, true)) => {
                        let done = this.done.clone();
                        window.close_dialog(cx);
                        window.defer(cx, move |window, cx| done(object, window, cx));
                    }
                    Ok((object, false)) => this.meet(object, window, cx),
                    Err(e) => this.failed = Some(e),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Takes over what somebody else changed, and keeps what was changed here.
    fn meet(&mut self, now: Object, window: &mut Window, cx: &mut Context<Self>) {
        let set = |input: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut Context<Self>| {
            let value = value.to_string();
            input.update(cx, |s, cx| s.set_value(value, window, cx));
        };
        let before = std::mem::replace(&mut self.object, now.clone());
        for ((input, old), new) in self.web.clone().iter().zip(known(&before)).zip(known(&now)) {
            if input.read(cx).value().trim() == old {
                set(input, new, window, cx);
            }
        }
        let mine = self.draft(cx).own;
        for (name, old) in &before.metadata {
            let at = mine.iter().position(|(n, v)| n.trim() == name && v == old);
            match (at, now.metadata.get(name)) {
                (Some(i), Some(new)) => set(&self.own[i].value.clone(), new, window, cx),
                // Emptied first, and removed below: the places of the others stay right.
                (Some(i), None) => {
                    set(&self.own[i].name.clone(), "", window, cx);
                    set(&self.own[i].value.clone(), "", window, cx);
                }
                _ => {}
            }
        }
        for (name, new) in &now.metadata {
            if !before.metadata.contains_key(name) && !mine.iter().any(|(n, _)| n.trim() == name) {
                self.add(name.clone(), new.clone(), window, cx);
            }
        }
        let empty = |o: &Own, cx: &App| o.name.read(cx).value().is_empty() && o.value.read(cx).value().is_empty();
        self.own.retain(|o| !empty(o, cx));
        self.overtaken = true;
    }

    fn render_own(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = self.own.iter().enumerate().map(|(i, o)| {
            let id = o.id;
            h_flex()
                .gap_2()
                .child(
                    div()
                        .w(relative(0.34))
                        .flex_none()
                        .child(Input::new(&o.name).aria_label(format!("Name of field {}", i + 1))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&o.value).aria_label(format!("Value of field {}", i + 1))),
                )
                .child(
                    Button::new(ui::id(format!("remove-field-{i}")))
                        .ghost()
                        .icon(IconName::X)
                        .accessibility_label(format!("Remove field {}", i + 1))
                        .tooltip("Remove this field")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.own.retain(|o| o.id != id);
                            cx.notify();
                        })),
                )
        });
        v_flex().gap_2().children(rows.collect::<Vec<_>>()).child(
            h_flex().child(
                Button::new("add-field")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .label("Add a field")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add(String::new(), String::new(), window, cx);
                        if let Some(o) = this.own.last() {
                            o.name.clone().update(cx, |s, cx| s.focus(window, cx));
                        }
                    })),
            ),
        )
    }

    fn render_changes(&self, list: &[Change], cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let word = |v: &str| match v.is_empty() {
            true => "nothing".to_string(),
            false => v.to_string(),
        };
        let muted = theme.muted_foreground;
        let rows = list.iter().map(|c| {
            let (old, new) = (word(&c.old), word(&c.new));
            h_flex()
                .id(ui::id(format!("change-{}", c.name)))
                .test_support()
                .role(Role::ListItem)
                .aria_label(format!("{}: from {old} to {new}", c.name))
                .items_start()
                .gap_2()
                .child(
                    div()
                        .w(relative(0.24))
                        .flex_none()
                        .text_color(muted)
                        .child(c.name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(muted)
                        .when(!c.old.is_empty(), |d| d.line_through())
                        .child(old),
                )
                .child(div().flex_none().text_color(muted).child("→"))
                .child(div().flex_1().min_w_0().child(new))
        });
        v_flex()
            .id("edit-changes")
            .test_support()
            .role(Role::List)
            .aria_label("What will change")
            .gap_1()
            .max_h(rems(9.))
            .overflow_y_scroll()
            .p_2p5()
            .rounded(theme.radius)
            .bg(theme.muted)
            .children(rows.collect::<Vec<_>>())
    }
}

impl Render for Edit {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = changes(&self.object, &self.draft(cx));
        let ready = result.as_ref().is_ok_and(|(list, _)| !list.is_empty());
        let saving = self.saving.is_some();
        let theme = cx.theme();
        let title = |text: &'static str| div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child(text);
        let web = FIELDS.iter().zip(&self.web).map(|((label, _, _), input)| {
            h_flex()
                .gap_2()
                .child(
                    div()
                        .w(relative(0.24))
                        .flex_none()
                        .text_color(theme.muted_foreground)
                        .child(*label),
                )
                .child(div().flex_1().min_w_0().child(Input::new(input).aria_label(*label)))
        });
        let web: Vec<_> = web.collect();
        let say = |text: SharedString, role, colour| {
            div()
                .id("edit-says")
                .test_support()
                .role(role)
                .aria_label(text.clone())
                .text_color(colour)
                .child(text)
        };
        let status = if let Some(e) = &self.failed {
            let text = format!("Nothing was saved. {}. {}", e.title(), e.explanation());
            Some(say(text.into(), Role::Alert, theme.danger))
        } else if let Err(why) = &result {
            Some(say(why.clone().into(), Role::Alert, theme.danger))
        } else if self.overtaken {
            let text = "Somebody changed this file meanwhile, so nothing was saved. The new values are here now. \
                        Look at the changes again before you save.";
            Some(say(text.into(), Role::Alert, theme.warning))
        } else if !ready {
            Some(say(
                "Nothing is changed yet.".into(),
                Role::Status,
                theme.muted_foreground,
            ))
        } else {
            None
        };
        let room = window.viewport_size().height / window.rem_size();
        v_flex()
            .gap_3()
            .pt_2()
            .pb_4()
            .text_sm()
            .child(
                v_flex()
                    .id("edit-fields")
                    .test_support()
                    // The buttons stay in sight in a small window.
                    .max_h(rems((room - 22.).clamp(8., 26.)))
                    .overflow_y_scroll()
                    .gap_2()
                    .p_0p5()
                    .child(title("How browsers get it"))
                    .children(web)
                    .child(title("Own fields").pt_2())
                    .child(self.render_own(cx)),
            )
            .children(status)
            .children(
                result
                    .ok()
                    .filter(|r| !r.0.is_empty())
                    .map(|(list, _)| self.render_changes(&list, cx)),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("edit-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("edit-save")
                            .primary()
                            .label("Save")
                            .loading(saving)
                            .disabled(!ready || saving)
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object() -> Object {
        Object {
            content_type: "image/jpeg".into(),
            cache_control: "public".into(),
            metadata: [("by", "Okafor"), ("album", "piers")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
            ..Object::default()
        }
    }

    #[test]
    fn only_what_differs_is_sent_and_an_empty_value_removes_it() {
        let o = object();
        let mut d = Draft::of(&o);
        assert_eq!(changes(&o, &d).unwrap(), (vec![], json!({})));
        d.web[0] = " image/png ".into();
        d.web[1].clear();
        d.own = vec![
            ("by".into(), "Lind".into()),
            ("year".into(), "2026".into()),
            (String::new(), String::new()),
        ];
        let (list, body) = changes(&o, &d).unwrap();
        assert_eq!(
            body,
            json!({"contentType": "image/png", "cacheControl": null,
                   "metadata": {"by": "Lind", "year": "2026", "album": null}})
        );
        let names: Vec<_> = list.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Content type", "Caching", "by", "year", "album"]);
        assert_eq!((list[2].old.as_str(), list[2].new.as_str()), ("Okafor", "Lind"));
    }

    #[test]
    fn a_field_needs_a_name_and_stands_there_once() {
        let o = object();
        let mut d = Draft::of(&o);
        d.own.push((" by ".into(), "x".into()));
        assert!(changes(&o, &d).unwrap_err().contains("twice"));
        d.own.pop();
        d.own.push((String::new(), "lost".into()));
        assert!(changes(&o, &d).unwrap_err().contains("\"lost\""));
    }
}
