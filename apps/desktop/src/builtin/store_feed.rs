//! Store front: the shelves that keep loading as you scroll past the last
//! block, like the store's endless "more content" feed. They are Steam's own
//! searches, so prices, language and content preferences follow the rest of
//! the store.

use super::home::{CATEGORIES, card_height, shelf_frame, shelf_head, shelf_insets};
use super::like_client::{column, flag, heading};
use super::{Load, Shared, Store, View};
use crate::client_look::{item, line_of_text};
use client::Command;
use egui::{CornerRadius, CursorIcon, Layout, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use extensions::Ctx;
use i18n::t;
use model::{AppId, art};
use store::search::{Found, Product, Results, Search};
use ui::{Theme, icons, widgets as w};

/// Cards across a shelf and lines of them, in the Steam-like layout.
const COLS: usize = 3;
const LINES: usize = 2;
/// The strip under a card's picture: its name on the left, its price on the right.
const STRIP: f32 = 38.0;
/// Lines of cards in the store's own layout.
const CLASSIC_LINES: usize = 2;

/// A shelf's heading: a translated UI string, or a Steam tag named by Steam.
#[derive(Clone)]
enum Title {
    Key(&'static str),
    Tag(u32, &'static str),
}

/// A shelf to walk through: its heading and Steam's search for it.
#[derive(Clone)]
struct Def {
    title: Title,
    query: Search,
}

/// A shelf that came back.
struct Shelf {
    title: Title,
    query: Search,
    /// Its games (apps only), in Steam's order.
    items: Vec<Found>,
}

/// A shelf being fetched.
struct Pending {
    title: Title,
    query: Search,
    slot: Shared<Results>,
    error: Option<String>,
}

/// The endless end of the front page: shelves started as they come into reach.
#[derive(Default)]
pub(super) struct Feed {
    /// Every shelf to go through, in order; built on first use.
    defs: Option<Vec<Def>>,
    shelves: Vec<Shelf>,
    pending: Option<Pending>,
    /// How many of `defs` were already started.
    next: usize,
    ended: bool,
}

/// What the end of what's drawn so far should show.
enum Tail {
    /// Nothing to load right now: the end isn't in reach yet.
    Idle,
    /// A shelf is on its way.
    Loading,
    /// Asking for the next shelf failed.
    Failed(String),
    /// Every shelf was shown.
    Ended,
}

impl Feed {
    /// Another language or currency: ask for everything again.
    pub(super) fn clear(&mut self) {
        *self = Feed::default();
    }
}

/// The store search behind one of the front page's lists ("Top Sellers",
/// "Specials", "New Releases", "Coming Soon"), for the pages that show the
/// whole list with its filters, a page at a time.
pub(super) fn section_search(id: &str) -> Option<Search> {
    let mut s = Search::default();
    match id {
        "specials" => s.picks.push(("specials".into(), "1".into())),
        "top_sellers" => s.picks.push(("filter".into(), "topsellers".into())),
        "new_releases" => s.sort = "Released_DESC".into(),
        "coming_soon" => s.picks.push(("filter".into(), "comingsoon".into())),
        _ => return None,
    }
    Some(s)
}

impl Store {
    /// Opens one of the front page's lists: in the Steam-like layout, the
    /// store's search for it (the whole list, more as you scroll); otherwise
    /// the front page's own copy of the list.
    pub(super) fn open_section(&mut self, id: &str) {
        match section_search(id) {
            Some(query) if self.client => self.open_products(&query),
            _ => self.open(View::Section(id.to_string())),
        }
    }

    /// A shelf's heading as it reads right now: translated UI strings, or the
    /// tag's name in the store's language once Steam sent the tag names.
    fn shelf_title(&mut self, title: &Title) -> String {
        match title {
            Title::Key(key) => i18n::tr(key).to_string(),
            Title::Tag(id, english) => self.tag_name(*id).unwrap_or_else(|| (*english).to_string()),
        }
    }

    /// The searches that make the feed's shelves, with their headings: the
    /// lists Steam's own search offers, then genres named as Steam names them.
    fn feed_defs(&mut self) -> Vec<Def> {
        let search = |picks: &[(&str, &str)], sort: &str| {
            let mut s = Search::default();
            for (p, v) in picks {
                s.picks.push((p.to_string(), v.to_string()));
            }
            s.sort = sort.to_string();
            s
        };
        let mut defs: Vec<Def> = Vec::new();
        let lists: [(&'static str, &[(&str, &str)], &str); 18] = [
            ("Top Sellers", &[("filter", "topsellers")], ""),
            ("Specials", &[("specials", "1")], ""),
            ("New Releases", &[], "Released_DESC"),
            ("New & trending", &[("filter", "popularnew")], ""),
            ("Coming Soon", &[("filter", "comingsoon")], ""),
            ("Free to Play", &[("tags", "113")], ""),
            ("Early Access", &[("tags", "493")], ""),
            ("Steam Deck Verified", &[("deck_compatibility", "3")], ""),
            ("Top Rated", &[], "Reviews_DESC"),
            ("Co-op", &[("tags", "1685")], ""),
            ("Online co-op", &[("tags", "3843")], ""),
            ("Multiplayer", &[("tags", "3859")], ""),
            ("Remote Play Together", &[("category2", "44")], ""),
            ("Full controller support", &[("controllersupport", "28")], ""),
            ("Steam Cloud", &[("category2", "23")], ""),
            ("Workshop", &[("category2", "30")], ""),
            ("Demos", &[("category1", "10")], ""),
            ("Soundtracks", &[("category1", "990")], ""),
        ];
        for (title, picks, sort) in lists {
            defs.push(Def { title: Title::Key(title), query: search(picks, sort) });
        }
        // Genres, with Steam's tag names in the store's language.
        let mut tags: Vec<(u32, &'static str)> = CATEGORIES.iter().map(|(id, _, en)| (*id, *en)).collect();
        tags.push((21978, "VR"));
        for (id, english) in tags {
            // Free to Play and Co-op already have a shelf above.
            if id == 113 || id == 1685 {
                continue;
            }
            let value = id.to_string();
            defs.push(Def { title: Title::Tag(id, english), query: search(&[("tags", value.as_str())], "") });
        }
        // Other orders after the first round: by reviews, then the newest, for
        // every list Steam doesn't shape with its own filter.
        let first = defs.clone();
        for sort in ["Reviews_DESC", "Released_DESC"] {
            for def in &first {
                if !def.query.sort.is_empty() || def.query.picks.iter().any(|(p, _)| p == "filter") {
                    continue;
                }
                let mut query = def.query.clone();
                query.sort = sort.to_string();
                defs.push(Def { title: def.title.clone(), query });
            }
        }
        defs
    }

    /// Take the feed out for a frame and build its shelves on first use.
    fn begin_feed(&mut self) -> Feed {
        let mut feed = std::mem::take(&mut self.feed);
        if feed.defs.is_none() {
            feed.defs = Some(self.feed_defs());
        }
        feed
    }

    /// Take in what arrived since the last frame.
    fn poll_feed(&mut self, feed: &mut Feed) {
        let mut got = None;
        if let Some(p) = &feed.pending {
            let mut slot = p.slot.lock().unwrap();
            if matches!(&*slot, Load::Ready(_) | Load::Failed(_)) {
                let done = std::mem::replace(&mut *slot, Load::Loading);
                got = Some(match done {
                    Load::Ready(r) => Ok(r),
                    Load::Failed(e) => Err(e),
                    Load::Loading => unreachable!(),
                });
            }
        }
        match got {
            Some(Ok(r)) => {
                let p = feed.pending.take().unwrap();
                let items: Vec<Found> = r.items.into_iter().filter(|i| matches!(i.product, Product::App(_))).collect();
                if !items.is_empty() {
                    feed.shelves.push(Shelf { title: p.title, query: p.query, items });
                }
                feed.next += 1;
            }
            Some(Err(e)) => {
                if let Some(p) = &mut feed.pending {
                    p.error = Some(e);
                }
            }
            None => {}
        }
    }

    /// Start the next shelf when its place comes into reach.
    fn tail(&mut self, feed: &mut Feed, near: bool) -> Tail {
        if let Some(p) = &feed.pending {
            return match &p.error {
                Some(e) => Tail::Failed(e.clone()),
                None => Tail::Loading,
            };
        }
        if feed.ended {
            return Tail::Ended;
        }
        if !near {
            return Tail::Idle;
        }
        let len = feed.defs.as_ref().map_or(0, |d| d.len());
        if feed.next >= len {
            feed.ended = true;
            return Tail::Ended;
        }
        let def = &feed.defs.as_ref().unwrap()[feed.next];
        let (title, query) = (def.title.clone(), def.query.clone());
        let api = self.api.clone();
        let page = query.clone();
        let slot = self.fetch(async move { api.search_page(&page, 0).await });
        feed.pending = Some(Pending { title, query, slot, error: None });
        Tail::Loading
    }

    fn retry_feed(&mut self, feed: &mut Feed) {
        if let Some(p) = &mut feed.pending {
            let api = self.api.clone();
            let query = p.query.clone();
            p.slot = self.fetch(async move { api.search_page(&query, 0).await });
            p.error = None;
        }
    }

    fn restart_feed(feed: &mut Feed) {
        feed.shelves.clear();
        feed.pending = None;
        feed.next = 0;
        feed.ended = false;
    }

    // ---------- the Steam-like layout ----------

    /// The extra shelves under the front page's last block. Loads the next one
    /// whenever the end of what's drawn comes into reach.
    pub(super) fn home_feed(&mut self, ui: &mut Ui, t: &Theme, ctx: &mut Ctx) {
        let mut feed = self.begin_feed();
        self.poll_feed(&mut feed);
        let mut see_more: Option<Search> = None;
        for (i, shelf) in feed.shelves.iter().enumerate() {
            if let Some(query) = self.feed_shelf(ui, t, ctx, i, shelf) {
                see_more = Some(query);
            }
            ui.add_space(t.px(44.0));
        }
        // The end of what's drawn: start the next shelf once it comes into reach.
        let (below, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.px(96.0)), Sense::hover());
        let near = below.top() < ui.clip_rect().bottom() + ui.clip_rect().height();
        let tail = self.tail(&mut feed, near);
        let mut retry = false;
        let mut restart = false;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(below));
        match &tail {
            Tail::Loading => {
                c.put(Rect::from_center_size(below.center(), Vec2::splat(t.px(28.0))), egui::Spinner::new().size(t.px(28.0)).color(t.online));
                ui.ctx().request_repaint();
            }
            Tail::Failed(e) => {
                c.vertical_centered(|ui| {
                    ui.label(w::body_m(t, e.as_str(), t.text_dim));
                    ui.add_space(t.px(8.0));
                    retry = w::button(ui, t, Some(icons::REFRESH), t!("Try again"), w::Kind::Secondary, w::Size::Md).clicked();
                });
            }
            Tail::Ended => {
                c.vertical_centered(|ui| {
                    ui.add_space(t.px(10.0));
                    ui.label(w::body_m(t, t!("You've reached the end"), t.text_dim));
                    ui.add_space(t.px(10.0));
                    restart = w::button(ui, t, Some(icons::REFRESH), t!("Start over"), w::Kind::Secondary, w::Size::Md).clicked();
                });
            }
            Tail::Idle => {}
        }
        if retry {
            self.retry_feed(&mut feed);
        }
        if restart {
            Self::restart_feed(&mut feed);
        }
        self.feed = feed;
        if let Some(query) = see_more {
            self.open_products(&query);
        }
    }

    /// One shelf: its heading, "See more", and its games three across, two
    /// lines. Returns its search when "See more" was clicked.
    fn feed_shelf(&mut self, ui: &mut Ui, t: &Theme, ctx: &mut Ctx, index: usize, shelf: &Shelf) -> Option<Search> {
        let margin = t.px(600.0);
        let reach = ui.clip_rect().bottom() + ui.clip_rect().height() + margin;
        let mut see_more = false;
        if ui.cursor().top() < reach {
            let title = self.shelf_title(&shelf.title);
            see_more = heading(ui, t, ("feed", index), &title, Some(t!("See more")));
        } else {
            ui.allocate_space(vec2(ui.available_width(), t.px(38.0)));
        }
        ui.add_space(t.px(12.0));
        let gap = t.px(16.0);
        let col_w = column(t, ui.available_rect_before_wrap()).width();
        let card_w = ((col_w - gap * (COLS as f32 - 1.0)) / COLS as f32).floor();
        let img_h = (card_w * 215.0 / 460.0).round();
        let card_h = img_h + t.px(STRIP);
        let height = card_h * LINES as f32 + gap * (LINES as f32 - 1.0);
        let (block, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let col = column(t, block);
        if block.top() >= reach {
            return see_more.then(|| shelf.query.clone());
        }
        // The games to show: apps only, and nothing the user's content
        // preferences hide. Ratings may still be on the way.
        let mut shown: Vec<(&Found, AppId, Option<bool>)> = Vec::new();
        for it in &shelf.items {
            if shown.len() >= COLS * LINES {
                break;
            }
            let Product::App(id) = it.product else { continue };
            match self.safe(id) {
                Some(false) => continue,
                v => shown.push((it, id, v)),
            }
        }
        let wishlist = ctx.state.wishlist.clone().unwrap_or_default();
        let round = CornerRadius::ZERO;
        for (i, (it, id, safe)) in shown.into_iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(col.left() + (card_w + gap) * (i % COLS) as f32, block.top() + (card_h + gap) * (i / COLS) as f32),
                vec2(card_w, card_h),
            );
            let img = rect.with_max_y(rect.top() + img_h);
            if !ui.is_rect_visible(rect) {
                if w::nearly_visible(ui, rect) && safe.is_some() {
                    w::preload(ui, img, &[&art::header(id), &it.picture]);
                }
                continue;
            }
            let y = img.bottom() + t.px(STRIP) / 2.0;
            if safe.is_none() {
                w::skeleton(ui, t, img, round);
                line_of_text(ui, pos2(rect.left() + t.px(12.0), y), &it.name, w::font_medium(t.px(14.0)), t.text, card_w - t.px(24.0));
                continue;
            }
            let c = &t.components.store_card;
            let r = ui.interact(rect, ui.scope_id().with(("feed-card", index, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let look = t.look(c, w::interact(ui, &r, false));
            w::paint_box(ui, t, rect, c, &look, 0.0);
            let header = art::header(id);
            if !w::paint_cover_first(ui, img, &[&header, &it.picture], round) {
                w::skeleton(ui, t, img, round);
            }
            self.micro(ui, id, img, round, r.hovered());
            let owned = self.owned.contains(&id);
            let wished = wishlist.iter().any(|(a, _)| *a == id);
            if owned {
                flag(ui, t, img, t!("In library"), t.play, false);
            } else if wished {
                flag(ui, t, img, t!("On wishlist"), t.accent, true);
            }
            let used = found_price(ui, t, pos2(rect.right(), y), t.px(STRIP), it);
            line_of_text(ui, pos2(rect.left() + t.px(12.0), y), &it.name, w::font_medium(t.px(14.0)), look.text, card_w - used - t.px(24.0));
            if ctx.state.steam_id != 0 && !owned {
                r.context_menu(|ui| {
                    if item(ui, t, if wished { t!("Remove from wishlist") } else { t!("Add to wishlist") }) {
                        ctx.send(if wished { Command::WishlistRemove { app_id: id } } else { Command::WishlistAdd { app_id: id } });
                    }
                });
            }
            if r.clicked() {
                self.open(View::App(id));
            }
        }
        see_more.then(|| shelf.query.clone())
    }

    // ---------- the store's own layout ----------

    /// The same extra shelves in the store's own layout (the default and
    /// custom themes): shelves of store cards, two lines at a time.
    pub(super) fn home_feed_classic(&mut self, ui: &mut Ui, t: &Theme, ctx: &mut Ctx) {
        let mut feed = self.begin_feed();
        self.poll_feed(&mut feed);
        let mut see_more: Option<Search> = None;
        for (i, shelf) in feed.shelves.iter().enumerate() {
            if let Some(query) = self.classic_shelf(ui, t, ctx, i, shelf) {
                see_more = Some(query);
            }
            ui.add_space(t.dense(48.0));
        }
        let (below, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.dense(96.0)), Sense::hover());
        let near = below.top() < ui.clip_rect().bottom() + ui.clip_rect().height();
        let tail = self.tail(&mut feed, near);
        let mut retry = false;
        let mut restart = false;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(below));
        match &tail {
            Tail::Loading => {
                c.put(Rect::from_center_size(below.center(), Vec2::splat(t.dense(28.0))), egui::Spinner::new().size(t.dense(28.0)).color(t.accent));
                ui.ctx().request_repaint();
            }
            Tail::Failed(e) => {
                c.vertical_centered(|ui| {
                    ui.label(w::body_m(t, e.as_str(), t.text_dim));
                    ui.add_space(t.dense(8.0));
                    retry = w::button(ui, t, Some(icons::REFRESH), t!("Try again"), w::Kind::Secondary, w::Size::Md).clicked();
                });
            }
            Tail::Ended => {
                c.vertical_centered(|ui| {
                    ui.add_space(t.dense(10.0));
                    ui.label(w::body_m(t, t!("You've reached the end"), t.text_dim));
                    ui.add_space(t.dense(10.0));
                    restart = w::button(ui, t, Some(icons::REFRESH), t!("Start over"), w::Kind::Secondary, w::Size::Md).clicked();
                });
            }
            Tail::Idle => {}
        }
        if retry {
            self.retry_feed(&mut feed);
        }
        if restart {
            Self::restart_feed(&mut feed);
        }
        self.feed = feed;
        if let Some(query) = see_more {
            self.open_products(&query);
        }
    }

    /// One shelf in the store's own layout: its heading and "See more", then
    /// store cards in the shelf's frame. Returns its search when "See more"
    /// was clicked.
    fn classic_shelf(&mut self, ui: &mut Ui, t: &Theme, ctx: &mut Ctx, index: usize, shelf: &Shelf) -> Option<Search> {
        let title = self.shelf_title(&shelf.title);
        let clicked = shelf_head(ui, t, &title);
        ui.add_space(t.dense(30.0));
        let gap = t.dense(21.0);
        let (side, _) = shelf_insets(t);
        let inner_w = ui.available_width() - side * 2.0;
        let per_row = (((inner_w + gap) / (t.dense(330.0) + gap)).floor() as usize).clamp(1, 4);
        let card_w = ((inner_w - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
        let item_h = card_height(t, card_w);
        let height = item_h * CLASSIC_LINES as f32 + gap * (CLASSIC_LINES as f32 - 1.0);
        let (inner, _) = shelf_frame(ui, t, &format!("feed-{index}"), height, false);
        let reach = ui.clip_rect().bottom() + ui.clip_rect().height() + t.dense(600.0);
        if inner.top() < reach {
            let mut shown: Vec<(&Found, AppId, Option<bool>)> = Vec::new();
            for it in &shelf.items {
                if shown.len() >= per_row * CLASSIC_LINES {
                    break;
                }
                let Product::App(id) = it.product else { continue };
                match self.safe(id) {
                    Some(false) => continue,
                    v => shown.push((it, id, v)),
                }
            }
            let wishlist = ctx.state.wishlist.clone().unwrap_or_default();
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(egui::Align::Min)));
            c.spacing_mut().item_spacing = vec2(gap, gap);
            for line in shown.chunks(per_row) {
                c.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (it, id, safe) in line {
                        if safe.is_none() {
                            let (r, _) = ui.allocate_exact_size(vec2(card_w, item_h), Sense::hover());
                            w::skeleton(ui, t, r, t.corner());
                            continue;
                        }
                        let owned = self.owned.contains(id);
                        let wished = wishlist.iter().any(|(a, _)| a == id);
                        let out = self.classic_card(ui, t, ctx, it, *id, card_w, owned, wished);
                        self.micro(ui, *id, out.2, t.corner_small(), out.3);
                        if out.0 {
                            ctx.send(if wished { Command::WishlistRemove { app_id: *id } } else { Command::WishlistAdd { app_id: *id } });
                        } else if out.1 {
                            self.open(View::App(*id));
                        }
                    }
                });
            }
        }
        ui.add_space(t.dense(22.0));
        clicked.then(|| shelf.query.clone())
    }

    /// A game on a feed shelf in the store's own layout, like the front
    /// page's cards: picture, name, wishlist, price. Returns (wishlist
    /// clicked, opened, picture, hovered).
    fn classic_card(&mut self, ui: &mut Ui, t: &Theme, ctx: &mut Ctx, it: &Found, id: AppId, width: f32, owned: bool, wished: bool) -> (bool, bool, Rect, bool) {
        let c = &t.components.store_card;
        let pad = t.padding_of(c).x;
        let gap = t.spacing.sm;
        let img_w = width - pad * 2.0;
        let img_h = (img_w * 197.0 / 379.0).round();
        let (title_h, row_h) = (t.dense(51.0), t.dense(44.0));
        let (rect, resp) = ui.allocate_exact_size(vec2(width, card_height(t, width)), Sense::click());
        let img = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(img_w, img_h));
        if !ui.is_rect_visible(rect) {
            w::preload(ui, img, &[&art::header(id), &it.picture]);
            return (false, false, img, false);
        }
        let look = t.look(c, w::interact(ui, &resp, false));
        w::paint_box(ui, t, rect, c, &look, 0.0);
        let header = art::header(id);
        if !w::paint_cover_first(ui, img, &[&header, &it.picture], t.corner_small()) {
            w::skeleton(ui, t, img, t.corner_small());
        }
        super::more::hover_wash(ui, t, img, &resp);
        if owned {
            super::in_library_badge(ui, t, img);
        }
        let title = Rect::from_min_size(pos2(img.left() + 2.0, img.bottom() + gap), vec2(img_w - 2.0, title_h));
        let mut tc = ui.new_child(egui::UiBuilder::new().max_rect(title).layout(Layout::left_to_right(egui::Align::Center)));
        tc.add(egui::Label::new(w::heading_m(t, &it.name, look.text)).truncate().selectable(false));
        let row = Rect::from_min_size(pos2(img.left(), title.bottom() + gap), vec2(img_w, row_h));
        let mut rc = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::right_to_left(egui::Align::Center)));
        rc.spacing_mut().item_spacing.x = t.dense(25.0);
        let mut wish = false;
        if !owned && ctx.state.steam_id != 0 {
            let tip = if wished { t!("Remove from wishlist") } else { t!("Add to wishlist") };
            wish = w::wishlist_button_sized(&mut rc, t, wished, None, Some(row_h)).on_hover_text(tip).clicked();
        }
        if owned {
            rc.label(w::body_l(t, t!("In library"), t.play));
        } else if !it.price.is_empty() {
            w::price(&mut rc, t, &it.price, it.old_price.as_deref(), it.discount);
        }
        if it.platforms.0 {
            rc.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(w::styled(icons::WINDOWS, ui::theme::TextStyle::new(t.typography.heading_s.size, Default::default()), t.text_dim));
            });
        }
        let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
        let open = resp.on_hover_cursor(CursorIcon::PointingHand).clicked();
        (wish, open, img, hovered)
    }
}

/// A price as the store writes it, ending at `right`, `height` tall: the
/// discount in its green box, the old price struck out over the new one.
/// Returns how wide it is.
fn found_price(ui: &Ui, t: &Theme, right: egui::Pos2, height: f32, it: &Found) -> f32 {
    if it.price.is_empty() {
        return 0.0;
    }
    let p = ui.painter();
    let pad = t.px(8.0);
    let now = p.layout_no_wrap(it.price.clone(), w::font_medium(t.px(if it.old_price.is_some() { 14.0 } else { 13.0 })), if it.old_price.is_some() { t.price_new } else { t.text });
    let Some(old) = it.old_price.as_deref() else {
        let at = pos2(right.x - pad - now.size().x, right.y - now.size().y / 2.0);
        let used = now.size().x + pad * 2.0;
        // On its own block, so it reads on any background.
        p.rect_filled(Rect::from_min_max(pos2(right.x - used, right.y - height / 2.0), pos2(right.x, right.y + height / 2.0)), CornerRadius::ZERO, t.bg.gamma_multiply(0.6));
        p.galley(at, now, t.text);
        return used;
    };
    let old = p.layout_no_wrap(old.to_string(), w::font(t.px(11.0)), t.price_old);
    let width = old.size().x.max(now.size().x) + pad * 2.0;
    let block = Rect::from_min_max(pos2(right.x - width, right.y - height / 2.0), pos2(right.x, right.y + height / 2.0));
    p.rect_filled(block, CornerRadius::ZERO, w::mix(t.tertiary, t.text_dim, 0.22));
    let at = pos2(block.right() - pad - old.size().x, block.top() + height * 0.29 - old.size().y / 2.0);
    let y = at.y + old.size().y / 2.0;
    p.hline(at.x..=at.x + old.size().x, y, Stroke::new(1.0, t.price_old));
    p.galley(at, old, t.price_old);
    p.galley(pos2(block.right() - pad - now.size().x, block.top() + height * 0.7 - now.size().y / 2.0), now, t.price_new);
    let pct = p.layout_no_wrap(format!("-{}%", it.discount), w::font_semibold(t.px(17.0)), t.discount_text);
    let cut = Rect::from_min_max(pos2(block.left() - pct.size().x - t.px(14.0), block.top()), block.left_bottom());
    p.rect_filled(cut, CornerRadius::ZERO, t.discount);
    p.galley(cut.center() - pct.size() / 2.0, pct, t.discount_text);
    block.right() - cut.left()
}
