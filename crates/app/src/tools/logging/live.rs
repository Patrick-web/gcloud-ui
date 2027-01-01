//! Live: new lines are added at the top as they are written.

use super::page::Logs;
use crate::clock;
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::desk::strip;
use crate::ui::tokens::height;
use cloud_core::CloudError;
use cloud_core::logging::live::{EVERY, Heard, Live};
use cloud_core::logging::read::{Page, Step, Time};
use cloud_gcp::mpsc;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div};

/// The longest time that Live starts with: what was before is read like every search.
const BEFORE: i64 = 3600;

impl Logs {
    /// Live, and back.
    pub(super) fn live(&mut self, cx: &mut Context<Self>) {
        match self.live {
            Some(_) => self.stop_live(cx),
            None if self.reading.mistake().is_some() => {}
            None => self.start_live(cx),
        }
    }

    fn start_live(&mut self, cx: &mut Context<Self>) {
        self.live = Some(Live::new(clock::now()));
        match self.reading.ask().time {
            // A time that ended has no new lines: Live looks from its start to now.
            Time::Between(from, _) => {
                let back = (clock::now() - from).whole_seconds().clamp(60, BEFORE);
                self.search(Time::Last(back), cx);
            }
            _ => self.live_on(cx),
        }
    }

    /// The search is another one: Live listens for that, and not for a time that has ended.
    pub(super) fn live_on(&mut self, cx: &mut Context<Self>) {
        if self.live.is_none() {
            return;
        }
        if matches!(self.reading.ask().time, Time::Between(..)) || self.reading.mistake().is_some() {
            self.live = None;
            self.listening = None;
            return cx.notify();
        }
        self.live = Some(Live::new(clock::now()));
        self.listen(cx);
    }

    /// What is on screen stays, and the time is the one it covers.
    fn stop_live(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live.take() else { return };
        self.listening = None;
        // Lines that still waited are not shown, so the time ends before them.
        let end = match live.waiting() {
            0 => clock::now(),
            _ => self.reading.window().1,
        };
        let before = self.reading.ask().time;
        self.reading.fix(end);
        self.before_live = Some((before, self.reading.ask().time));
        self.list(cx);
    }

    /// Google sends the lines. When it refuses or ends that, the log is read again every few seconds.
    fn listen(&mut self, cx: &mut Context<Self>) {
        let cloud = AppState::cloud(cx);
        let (api, project) = (cloud.logging.clone(), self.project.clone());
        let filter = self.reading.wanted().to_string();
        let (out, mut parts) = mpsc::channel::<Heard>(16);
        let call = cloud.runtime.run(async move { api.tail(&project, filter, out).await });
        self.listening = Some(cx.spawn(async move |this, cx| {
            while let Some(heard) = parts.recv().await {
                if this.update(cx, |this, cx| this.heard(heard, cx)).is_err() {
                    return;
                }
            }
            let ended = call.await;
            this.update(cx, |this, cx| this.read_again(ended.err(), cx)).ok();
        }));
        cx.notify();
    }

    fn read_again(&mut self, why: Option<CloudError>, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live else { return };
        live.fall_back();
        // A search that Google can't read is said by the list. Asking again helps nothing.
        if why.is_some_and(|e| e.kind == cloud_core::ErrorKind::Invalid) {
            self.live = None;
            self.listening = None;
            return cx.notify();
        }
        let cloud = AppState::cloud(cx);
        let project = self.project.clone();
        self.listening = Some(cx.spawn(async move |this, cx| {
            loop {
                let mut next: Option<Step> = None;
                loop {
                    let asked = this.update(cx, |this, _| {
                        let live = this.live.as_ref()?;
                        Some(next.take().unwrap_or_else(|| live.step(&this.reading, None)))
                    });
                    let Ok(Some(step)) = asked else { return };
                    let (api, project, first) = (cloud.logging.clone(), project.clone(), step.clone());
                    let page = cloud.runtime.run(async move { api.lines(&project, step).await }).await;
                    // The next page belongs to the same question.
                    if let Ok(Page { next: Some(token), .. }) = &page {
                        next = Some(Step {
                            token: Some(token.clone()),
                            ..first
                        });
                    }
                    if this.update(cx, |this, cx| this.read(page, cx)).is_err() {
                        return;
                    }
                    if next.is_none() {
                        break;
                    }
                }
                cx.background_executor().timer(EVERY).await;
            }
        }));
        cx.notify();
    }

    fn read(&mut self, page: Result<Page, CloudError>, cx: &mut Context<Self>) {
        match page {
            Ok(page) => {
                let heard = Heard {
                    lines: page.lines,
                    left_out: vec![],
                };
                self.heard(heard, cx);
            }
            Err(e) => {
                if let Some(live) = &mut self.live {
                    live.failed(&e);
                }
            }
        }
        cx.notify();
    }

    /// New lines go into the list at once while its top is on screen. Otherwise they wait, so
    /// that what one reads does not move away.
    fn heard(&mut self, heard: Heard, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live else { return };
        live.hear(heard, &self.reading, clock::now());
        match self.desk.listing.read(cx).at_top(cx) {
            true => self.bring(false, cx),
            false => cx.notify(),
        }
    }

    fn bring(&mut self, to_top: bool, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live else { return };
        if live.waiting() > 0 {
            live.bring(&mut self.reading, clock::now());
            self.list(cx);
        }
        if to_top {
            self.desk.listing.update(cx, |l, cx| l.to_top(cx));
        }
    }

    /// The button that starts and stops Live.
    pub(super) fn render_live(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.live.is_some();
        let wrong = !on && self.reading.mistake().is_some();
        let button = Button::new("live")
            .fitted()
            .outline()
            .selected(on)
            .disabled(wrong)
            .label(if on { "Stop live" } else { "Live" })
            .on_click(cx.listener(|this, _, window, cx| {
                this.to_list(window, cx);
                this.live(cx);
            }));
        let button = match (on, wrong) {
            (true, _) => button.tooltip("Keep what is here and add no more lines"),
            (_, true) => button.tooltip("Live needs a search that Google can read"),
            _ => button.tooltip("Add new lines at the top as they are written"),
        };
        button.into_any_element()
    }

    /// The button behind which new lines wait. It floats over the list, so that nothing moves
    /// when it appears.
    pub(super) fn render_new_lines(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offer = self.live.as_ref().and_then(Live::offer)?;
        let button = Button::new("new-lines")
            .fitted()
            .outline()
            .icon(IconName::ArrowUp)
            .label(offer)
            .tooltip("They wait while the list is scrolled down. Show them, at the top")
            .on_click(cx.listener(|this, _, _, cx| this.bring(true, cx)));
        // The button is see-through by itself: the lines below it must not show in it.
        let back = div().occlude().bg(cx.theme().background).rounded(cx.theme().radius);
        let over = h_flex().absolute().w_full().justify_center().top(height::toolbar());
        Some(over.child(back.child(button)).into_any_element())
    }

    /// How Live reads when Google sends nothing.
    pub(super) fn render_live_said(&self) -> Option<AnyElement> {
        let live = self.live.as_ref()?;
        let tone = if live.troubled() { Tone::Warning } else { Tone::Quiet };
        Some(strip("live-way", tone, live.said()?).into_any_element())
    }
}
