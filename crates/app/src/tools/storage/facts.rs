//! What is known about a file, in groups, as lines that can be copied.

use super::files::exact;
use crate::ui;
use crate::ui::actions::{CopyCell, CursorDown, CursorUp};
use cloud_core::format::{bytes, date_time, plural};
use cloud_core::storage::kind::kind;
use cloud_core::storage::{Object, words};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, FocusHandle, Focusable, Role, ScrollHandle, TestSupportExt as _, Window, div, relative};
use time::UtcOffset;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fact {
    pub name: String,
    pub value: String,
    /// More of it, on pointing and for a screen reader.
    pub exact: Option<String>,
    /// What is copied, when that is not the value.
    pub raw: Option<String>,
    /// What it means, below it.
    pub note: Option<String>,
    /// Something to look at twice.
    pub warn: bool,
}

pub type Group = (String, Vec<Fact>);

pub fn facts(o: &Object, zone: UtcOffset) -> Vec<Group> {
    let plain = |name: &str, value: &str| Fact {
        name: name.into(),
        value: value.into(),
        ..Fact::default()
    };
    let when = |name: &str, t: &str| Fact {
        name: name.into(),
        value: date_time(t, zone),
        exact: exact(t),
        raw: Some(t.into()),
        ..Fact::default()
    };
    let known = |all: Vec<Fact>| all.into_iter().filter(|f| !f.value.is_empty()).collect::<Vec<_>>();
    let mut file = vec![
        plain("Name", &o.name),
        plain("Address", &o.gs()),
        plain("Kind", kind(&o.content_type, &o.name).word()),
        Fact {
            name: "Size".into(),
            value: bytes(o.size),
            exact: Some(plural(o.size, "byte", "bytes")),
            raw: Some(o.size.to_string()),
            ..Fact::default()
        },
        Fact {
            exact: Some(words::class_costs(&o.storage_class).to_string()),
            raw: Some(o.storage_class.clone()),
            ..plain("Class", &words::class(&o.storage_class))
        },
        when("Created", &o.time_created),
        when("Changed", &o.updated),
        when("Replaced", &o.time_deleted),
        when("Deleted", &o.soft_delete_time),
        when("Can be restored until", &o.hard_delete_time),
        when("Own date", &o.custom_time),
    ];
    if let Some(why) = words::held(o) {
        file.push(plain("Protected", &why));
    }
    let web = vec![
        plain("Content type", &o.content_type),
        plain("Caching", &o.cache_control),
        plain("Disposition", &o.content_disposition),
        plain("Encoding", &o.content_encoding),
        plain("Language", &o.content_language),
    ];
    let own = o.metadata.iter().map(|(k, v)| plain(k, v)).collect();
    let mut inside = vec![
        plain("Generation", &o.generation.to_string()),
        plain("Metageneration", &o.metageneration.to_string()),
        plain("CRC32C", &o.crc32c),
        plain("MD5", &o.md5_hash),
        plain("ETag", &o.etag),
        plain("Encryption key", &o.kms_key_name),
    ];
    if o.component_count > 0 {
        inside.push(plain("Put together from", &plural(o.component_count, "part", "parts")));
    }
    vec![
        ("File".into(), known(file)),
        ("How browsers get it".into(), known(web)),
        ("Own fields".into(), own),
        ("For scripts".into(), known(inside)),
    ]
    .into_iter()
    .filter(|(_, facts): &Group| !facts.is_empty())
    .collect()
}

pub struct Facts {
    groups: Vec<Group>,
    label: &'static str,
    cursor: Option<usize>,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

impl Facts {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            groups: vec![],
            label: "",
            cursor: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    /// `access` says who can open it, as far as that is known.
    pub fn set(&mut self, o: Option<&Object>, access: &str, cx: &mut Context<Self>) {
        let mut groups = o.map_or_else(Vec::new, |o| facts(o, ui::local_offset()));
        if let Some((_, file)) = groups.first_mut().filter(|_| !access.is_empty()) {
            file.push(Fact {
                name: "Public".into(),
                value: access.into(),
                ..Fact::default()
            });
        }
        self.show(groups, "Everything about this file", cx);
    }

    /// `label` says what this is a list of.
    pub fn show(&mut self, groups: Vec<Group>, label: &'static str, cx: &mut Context<Self>) {
        (self.groups, self.label) = (groups, label);
        let all = self.groups.iter().map(|g| g.1.len()).sum::<usize>();
        self.cursor = self.cursor.filter(|c| *c < all);
        cx.notify();
    }

    fn get(&self, index: usize) -> Option<&Fact> {
        self.groups.iter().flat_map(|g| &g.1).nth(index)
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.groups.iter().map(|g| g.1.len()).sum::<usize>().saturating_sub(1);
        let to = self.cursor.map_or(0, |c| c.saturating_add_signed(by).min(last));
        self.cursor = Some(to);
        // A title stands above each group.
        let (mut before, mut titles) = (0, 0);
        for (_, facts) in &self.groups {
            titles += 1;
            if to < before + facts.len() {
                break;
            }
            before += facts.len();
        }
        self.scroll.scroll_to_item(to + titles);
        cx.notify();
    }

    fn copy(&self, index: usize, window: &mut Window, cx: &mut App) {
        if let Some(f) = self.get(index) {
            ui::copy(f.raw.clone().unwrap_or_else(|| f.value.clone()), cx);
            ui::notice::done(format!("Copied: {}", f.name), window, cx);
        }
    }

    fn render_fact(&self, index: usize, f: &Fact, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = cx.theme();
        let at_cursor = self.cursor == Some(index);
        let keyboard = at_cursor && self.focus.is_focused(window);
        let more = f.exact.iter().map(|e| format!(", {e}"));
        let more = more.chain(f.note.iter().map(|n| format!(". {n}"))).collect::<String>();
        let label = format!("{}: {}{more}", f.name, f.value);
        let exact = f.exact.clone();
        let group = ui::id(format!("fact-{index}"));
        h_flex()
            .id(group.clone())
            .group(group.clone())
            .test_support()
            .role(Role::ListItem)
            .aria_label(label)
            .aria_selected(at_cursor)
            .w_full()
            .max_w(gpui_kit::rems(60.))
            .items_start()
            .px_3()
            .py_1()
            .gap_2()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .hover(|s| s.bg(theme.list_hover))
            .when(at_cursor, |r| r.bg(theme.list_active))
            .when(keyboard, |r| r.border_color(theme.ring))
            .child(
                div()
                    .w(relative(0.34))
                    .flex_none()
                    .text_color(theme.muted_foreground)
                    .child(f.name.clone()),
            )
            .child(
                div()
                    .id("value")
                    .flex_1()
                    .min_w_0()
                    .when(f.warn, |d| d.text_color(theme.warning))
                    .child(
                        h_flex()
                            .items_start()
                            .gap_1()
                            .when(f.warn, |v| {
                                v.child(div().pt_0p5().child(Icon::new(IconName::Globe).small()))
                            })
                            .child(div().flex_1().min_w_0().child(f.value.clone())),
                    )
                    .children(
                        f.note
                            .clone()
                            .map(|n| div().text_color(theme.muted_foreground).child(n)),
                    )
                    .when_some(exact, |d, e| {
                        d.tooltip(move |window, cx| Tooltip::new(e.clone()).build(window, cx))
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .when(!at_cursor, |d| d.invisible().group_hover(group, |s| s.visible()))
                    .child(
                        Button::new(ui::id(format!("copy-fact-{index}")))
                            .xsmall()
                            .ghost()
                            .tab_stop(false)
                            .icon(IconName::Copy)
                            .accessibility_label(format!("Copy: {}", f.name))
                            .on_click(cx.listener(move |this, _, window, cx| this.copy(index, window, cx))),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cursor = Some(index);
                this.focus.focus(window, cx);
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Focusable for Facts {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Facts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut lines = vec![];
        let mut index = 0;
        for (i, (title, facts)) in self.groups.iter().enumerate() {
            lines.push(
                div()
                    .px_3()
                    .pt(gpui_kit::rems(if i == 0 { 0.25 } else { 1. }))
                    .pb_1()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .id(ui::id(format!("facts-{title}")))
                    .test_support()
                    .role(Role::Heading)
                    .aria_label(title.clone())
                    .child(title.clone())
                    .into_any_element(),
            );
            for f in facts {
                lines.push(self.render_fact(index, f, window, cx));
                index += 1;
            }
        }
        div()
            .size_full()
            .child(
                v_flex()
                    .id("facts")
                    .test_support()
                    .role(Role::List)
                    .aria_label(self.label)
                    .key_context("Facts")
                    .track_focus(&self.focus.clone().tab_stop(true))
                    .track_scroll(&self.scroll)
                    .size_full()
                    .overflow_y_scroll()
                    .pb_3()
                    .text_sm()
                    .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
                    .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
                    .on_action(cx.listener(|this, _: &CopyCell, window, cx| {
                        if let Some(i) = this.cursor {
                            this.copy(i, window, cx)
                        }
                    }))
                    .children(lines),
            )
            .vertical_scrollbar(&self.scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_described_with_units_and_without_empty_lines() {
        let o = Object {
            name: "photos/pier.jpg".into(),
            bucket: "pictures".into(),
            size: 18_359,
            content_type: "image/jpeg".into(),
            storage_class: "NEARLINE".into(),
            time_created: "2026-11-21T20:07:16Z".into(),
            generation: 17,
            metadata: [("photographer".to_string(), "M. Okafor".to_string())].into(),
            ..Object::default()
        };
        let all = facts(&o, UtcOffset::UTC);
        let find = |name: &str| all.iter().flat_map(|g| &g.1).find(|f| f.name == name);
        assert_eq!(find("Address").unwrap().value, "gs://pictures/photos/pier.jpg");
        let size = find("Size").unwrap();
        assert_eq!(
            (size.value.as_str(), size.exact.as_deref()),
            ("17.9 KB", Some("18,359 bytes"))
        );
        assert_eq!(size.raw.as_deref(), Some("18359"));
        assert_eq!(find("Created").unwrap().value, "21 Nov 2026, 20:07");
        assert_eq!(find("photographer").unwrap().value, "M. Okafor");
        assert!(find("Caching").is_none() && find("Deleted").is_none());
        assert_eq!(all.len(), 4);
    }
}
