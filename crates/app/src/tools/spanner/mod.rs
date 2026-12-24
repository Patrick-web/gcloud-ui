mod view;

use super::{Tool, ToolInfo};
use crate::state::PaletteEntry;
use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, AppContext as _, Entity, Focusable as _, Window};
use view::SpannerView;

pub const INFO: ToolInfo = ToolInfo {
    id: "spanner",
    name: "Spanner",
    icon: IconName::Database,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Spanner(cx.new(|cx| SpannerView::new(project, window, cx))))
    },
};

struct Spanner(Entity<SpannerView>);

impl Tool for Spanner {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.focus_handle(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.load(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy()
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).has_data()
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.cancel(cx));
    }

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        self.0.read(cx).palette()
    }

    fn console_url(&self, cx: &App) -> String {
        cloud_core::console::spanner(self.0.read(cx).project(), None, None, None)
    }
}
