//! Account-scoped navigation for Spotify's real lists. No catalogue search by title, background
//! crawler, library write or attempt to retrieve protected tracks through another service.
use super::*;

const HUB: &str = "https://open.spotify.com/genre/0JQ5DAt0tbjZptfcdMSKl3";
const DISCOVER: &str = "https://open.spotify.com/playlist-format/discover-weekly";

/// Accept only an actual playlist on Spotify's canonical host, not arbitrary outbound URLs.
pub(super) fn playlist_uri(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let id = if let Some(id) = raw.strip_prefix("spotify:playlist:") {
        id
    } else {
        let path = raw
            .strip_prefix("https://open.spotify.com/")?
            .split(['?', '#'])
            .next()?
            .trim_end_matches('/');
        let mut parts = path.split('/');
        let mut kind = parts.next()?;
        if let Some(locale) = kind.strip_prefix("intl-") {
            if locale.len() != 2 || !locale.bytes().all(|b| b.is_ascii_alphabetic()) {
                return None;
            }
            kind = parts.next()?;
        }
        if kind != "playlist" {
            return None;
        }
        let id = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        id
    };
    (id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| format!("spotify:playlist:{id}"))
}

pub(super) fn spotify_link(ui: &mut Ui, uri: &str) {
    if let Some(uri) = playlist_uri(uri) {
        ui.hyperlink_to(
            "Open playlist on Spotify",
            format!(
                "https://open.spotify.com/playlist/{}",
                &uri["spotify:playlist:".len()..]
            ),
        );
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Pins(BTreeMap<String, Vec<(String, String)>>);
impl Pins {
    fn list(&self, account: &str) -> &[(String, String)] {
        if account.is_empty() {
            return &[];
        }
        self.0.get(account).map(Vec::as_slice).unwrap_or_default()
    }
    fn toggle(&mut self, account: &str, uri: &str, title: &str) -> bool {
        if account.is_empty() || playlist_uri(uri).as_deref() != Some(uri) {
            return false;
        }
        let pins = self.0.entry(account.to_string()).or_default();
        if let Some(i) = pins.iter().position(|(id, _)| id == uri) {
            pins.remove(i);
            return true;
        }
        if pins.len() >= 24 {
            return false;
        }
        let label: String = title
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        let label = if label.trim().is_empty() {
            format!("Linked Spotify playlist (…{})", &uri[uri.len() - 6..])
        } else {
            label
        };
        pins.push((uri.to_string(), label));
        true
    }
}
#[derive(Default)]
pub(super) struct Mixes {
    pub(super) account: String,
    status: String,
    next: Option<usize>,
    pending: bool,
    rows: Vec<(bool, Card)>, // true only when the provider itself marks the entry personalized.
    retry: Option<Instant>,
    input: String,
    expanded: bool,
    views: HashMap<String, (Instant, u32)>,
}
impl Mixes {
    pub(super) fn identify(&mut self, account: &str) -> bool {
        if self.account == account {
            return false;
        }
        *self = Self {
            account: account.into(),
            ..Self::default()
        };
        true
    }
    pub(super) fn accept(&mut self, offset: usize, page: bridge::LibraryPage) {
        if self.account.is_empty()
            || self.account != page.account
            || (offset != 0 && self.next != Some(offset))
        {
            return;
        }
        self.pending = false;
        self.status = page.status;
        self.retry =
            (page.retry != 0).then(|| Instant::now() + Duration::from_secs(u64::from(page.retry)));
        if self.status == "changed" {
            self.rows.clear();
            self.next = None;
        }
        if self.status != "ok" {
            return;
        }
        if offset == 0 {
            self.rows.clear();
        }
        for c in page.cards {
            if playlist_uri(&c.uri).is_none() || c.kind != "playlist" {
                continue;
            }
            let targeted = page.personalized.contains(&c.uri);
            if let Some((old, _)) = self.rows.iter_mut().find(|(_, r)| r.uri == c.uri) {
                *old |= targeted;
            } else {
                self.rows.push((targeted, c));
            }
        }
        self.rows.sort_by_key(|(personal, _)| !personal);
        self.next = page.next.filter(|n| *n > offset);
    }
    pub(super) fn page_read(&mut self, uri: &str, retry: u32) {
        self.views.insert(uri.into(), (Instant::now(), retry));
    }
    pub(super) fn can_retry_page(&self, uri: &str) -> bool {
        self.views
            .get(uri)
            .is_none_or(|(at, sec)| at.elapsed() >= Duration::from_secs(u64::from(*sec)))
    }
    pub(super) fn revisit_due(&self, uri: &str) -> bool {
        self.views.get(uri).is_some_and(|(at, sec)| {
            at.elapsed() >= Duration::from_secs(u64::from(*sec).max(15 * 60))
        })
    }
}

impl TonApp {
    pub(super) fn mix_pin(&mut self, ui: &mut Ui, uri: &str, name: &str) {
        let who = &self.mixes.account;
        if self.conn != Conn::Connected
            || who.is_empty()
            || playlist_uri(uri).as_deref() != Some(uri)
        {
            return;
        }
        let list = self.settings.mix_pins.list(who);
        let pinned = list.iter().any(|(id, _)| id == uri);
        let label = if pinned {
            "Remove ToneBox pin"
        } else {
            "Pin to ToneBox Home"
        };
        if ui.add_enabled(pinned || list.len()<24,egui::Button::new(label)).on_hover_text("On this device and Spotify account only. Does not change your Spotify library. Up to 24 links.").clicked()
            && self.settings.mix_pins.toggle(who,uri,name) {self.save_settings();}
    }
    pub(super) fn made_for_you(&mut self, ui: &mut Ui, pad: f32) {
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Made For You").font(bold(22.0)).color(self.c("text")));
                ui.label("Your Discover Weekly, Release Radar and Daily Mixes are chosen by Spotify.");
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to("Discover Weekly on Spotify", DISCOVER);
                    ui.label("·");
                    ui.hyperlink_to("All mixes on Spotify", HUB).on_hover_text("Opens Made For You for the account signed in to Spotify.");
                });
                let pins = self.settings.mix_pins.list(&self.mixes.account).to_vec();
                let mut open_pin=None;
                if !pins.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong("Pinned in ToneBox:");
                        for (uri,name) in &pins {
                            if ui.link(name).clicked() {open_pin=Some(uri.clone());}
                        }
                    });
                }
                if let Some(uri)=open_pin { self.go(Route::Open(uri)); }
                let n = self.mixes.rows.len();
                if !self.mixes.expanded && n > 0 {
                    let mut selected = None;
                    let cards: Vec<_> = self.mixes.rows.iter().filter(|(_,c)| !pins.iter().any(|(id,_)|id==&c.uri)).take(3).cloned().collect();
                    let width = (ui.available_width()-16.).clamp(120.,212.);
                    ui.horizontal_wrapped(|ui| {
                        for (personal,card) in &cards {
                            let (r,response)=ui.allocate_exact_size(vec2(width,54.),Sense::click());
                            let p=ui.painter().clone();
                            p.rect_filled(r,6.,self.c(if response.hovered(){"highlight-elevated"}else{"main-elevated"}));
                            let cover=Rect::from_min_size(r.min+vec2(4.,4.),Vec2::splat(46.));
                            self.cov(&p,cover,&card.img,4.,false);
                            let x=r.left()+58.; let w=r.width()-63.;
                            text_clip(&p,pos2(x,r.top()+10.),Align2::LEFT_TOP,&card.name,bold(14.),self.c("text"),w);
                            text_clip(&p,pos2(x,r.top()+30.),Align2::LEFT_TOP,if *personal{"Personalized playlist"}else{"Saved · Spotify"},regular(12.),self.c("subtext"),w);
                            response.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,true,&card.name));
                            if response.on_hover_text(&card.name).clicked(){selected=Some(card.uri.clone());}
                        }
                    });
                    if let Some(uri)=selected {self.go(Route::Open(uri));}
                }
                let label = if self.mixes.expanded { format!("Hide saved lists ({n})") } else { format!("Browse saved lists ({n}) or paste a playlist link") };
                if ui.button(label).clicked() { self.mixes.expanded = !self.mixes.expanded; }
                if !self.mixes.expanded {return;}
                ui.add_space(6.);
                let disconnected = self.conn != Conn::Connected || self.mixes.account.is_empty();
                if disconnected {ui.label("Connect your Spotify app to see its saved playlists here.");}
                else if self.mixes.pending || self.mixes.status.is_empty() {ui.label("Reading your Spotify library…");}
                else if self.mixes.status != "ok" {
                    ui.label(if self.mixes.status=="limited" {"Spotify asked ToneBox to wait before refreshing."} else {"Couldn't read your saved playlists."});
                } else if n == 0 {
                    ui.label(if self.mixes.next.is_some() {"No Spotify mixes or Spotify-created playlists on this page of your library."} else {"No Spotify mixes or Spotify-created playlists found in your library."});
                }
                let mut selected = None;
                for targeted in [true,false] {
                    let mut group = self.mixes.rows.iter().filter(|(p,_)| *p==targeted).peekable();
                    if group.peek().is_none() {continue;}
                    ui.strong(if targeted {"Saved personalized playlists"} else {"Saved playlists by Spotify"});
                    for (_,c) in group {
                        if ui.link(&c.name).clicked() {selected=Some(c.uri.clone());}
                    }
                }
                if let Some(uri) = selected {self.go(Route::Open(uri));}
                if !disconnected && !self.mixes.pending
                    && self.mixes.retry.is_none_or(|t|Instant::now() >= t)
                    && (self.mixes.next.is_some() || (!self.mixes.status.is_empty() && self.mixes.status != "ok")) {
                    let offset=self.mixes.next.unwrap_or(0);
                    if ui.button(if self.mixes.status=="ok" { "Check next library page" } else {"Retry library page"}).clicked(){
                        self.mixes.pending=true;
                        self.bridge.send(Cmd::MixPage(offset, self.mixes.account.clone()));
                    }
                }
                ui.label("Missing a mix? Find it on Spotify, then paste its playlist link here.");
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.mixes.input).char_limit(2048).desired_width(235.).hint_text("Spotify playlist link or URI"));
                    let uri = playlist_uri(&self.mixes.input);
                    if ui.add_enabled(!disconnected && uri.is_some(), egui::Button::new("Open in ToneBox")).clicked() {
                        self.go(Route::Open(uri.clone().unwrap()));
                    }
                    if let Some(uri)=uri { spotify_link(ui,&uri); }
                    else if !self.mixes.input.trim().is_empty() {ui.label("Use a full open.spotify.com playlist link or spotify:playlist: URI.");}
                });
            });
        });
        ui.add_space(16.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const URI: &str = "spotify:playlist:aaaaaaaaaaaaaaaaaaaaaa";
    fn page(account: &str, personal: bool, next: Option<usize>) -> bridge::LibraryPage {
        bridge::LibraryPage {
            account: account.into(),
            status: "ok".into(),
            next,
            cards: vec![Card {
                uri: URI.into(),
                kind: "playlist".into(),
                name: "Fixture mix".into(),
                ..Default::default()
            }],
            personalized: if personal { vec![URI.into()] } else { vec![] },
            ..Default::default()
        }
    }
    #[test]
    fn exact_playlist_links_only() {
        for s in [
            URI,
            "https://open.spotify.com/playlist/aaaaaaaaaaaaaaaaaaaaaa?si=share",
            " https://open.spotify.com/intl-nl/playlist/aaaaaaaaaaaaaaaaaaaaaa/#x ",
        ] {
            assert_eq!(playlist_uri(s).as_deref(), Some(URI));
        }
        for s in [
            "https://open.spotify.com.evil/playlist/aaaaaaaaaaaaaaaaaaaaaa",
            "https://open.spotify.com@elsewhere/playlist/aaaaaaaaaaaaaaaaaaaaaa",
            "http://open.spotify.com/playlist/aaaaaaaaaaaaaaaaaaaaaa",
            "spotify:track:aaaaaaaaaaaaaaaaaaaaaa",
            "spotify:playlist:a",
            "spotify:playlist:aaaaaaaaaaaaaaaaaaaaa%",
            "https://open.spotify.com/playlist/aaaaaaaaaaaaaaaaaaaaaa/extra",
            "https://open.spotify.com/intl-/playlist/aaaaaaaaaaaaaaaaaaaaaa",
            "spotify://playlist/aaaaaaaaaaaaaaaaaaaaaa",
            "spotify:playlist:aaaaaaaaaaaaaaaaaaaaaa?test",
        ] {
            assert!(playlist_uri(s).is_none(), "{s}");
        }
    }
    #[test]
    fn local_pins_survive_restart_with_account_isolation_and_no_spotify_write() {
        let mut settings = Settings::default();
        assert!(!settings.mix_pins.toggle("", URI, "wrong account"));
        assert!(!settings.mix_pins.toggle("A", "https://bad/", "bad URI"));
        assert!(settings.mix_pins.toggle("A", URI, "Écoutes du lundi"));
        let saved = serde_json::to_string(&settings).unwrap();
        let mut restored: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!(
            restored.mix_pins.list("A"),
            [(URI.into(), "Écoutes du lundi".into())]
        );
        assert!(restored.mix_pins.list("B").is_empty() && restored.mix_pins.list("").is_empty());
        for i in 1..24 {
            assert!(
                restored
                    .mix_pins
                    .toggle("A", &format!("spotify:playlist:{i:022}"), "test")
            );
        }
        assert!(
            !restored
                .mix_pins
                .toggle("A", "spotify:playlist:aaaaaaaaaaaaaaaaaaaaab", "25th")
        );
        assert!(restored.mix_pins.toggle("A", URI, "remove"));
        assert!(restored.mix_pins.list("A").iter().all(|(id, _)| id != URI));
        assert!(
            serde_json::from_str::<Settings>("{}")
                .unwrap()
                .mix_pins
                .list("A")
                .is_empty()
        );
    }
    #[test]
    fn dedupe_refresh_paging_stale_accounts_guest_and_rate_limit() {
        let mut m = Mixes::default();
        m.accept(0, page("", true, None));
        assert!(m.rows.is_empty());
        assert!(m.identify("A"));
        m.accept(0, page("A", true, Some(300)));
        m.accept(300, page("A", false, None));
        assert_eq!(m.rows.len(), 1);
        assert!(m.rows[0].0);
        m.page_read(URI, 120);
        assert!(!m.can_retry_page(URI));
        assert!(!m.revisit_due(URI));
        m.input = URI.into();
        m.identify("B");
        assert!(m.rows.is_empty() && m.input.is_empty() && m.views.is_empty());
        m.accept(0, page("A", true, None));
        assert!(m.rows.is_empty());
        m.accept(600, page("B", true, None));
        assert!(m.rows.is_empty());
        m.accept(0, page("B", false, None));
        assert!(!m.rows[0].0);
        m.views
            .insert(URI.into(), (Instant::now() - Duration::from_secs(901), 0));
        assert!(m.revisit_due(URI));
        m.accept(
            0,
            bridge::LibraryPage {
                account: "B".into(),
                status: "limited".into(),
                retry: 180,
                ..Default::default()
            },
        );
        assert!(m.retry.unwrap() > Instant::now());
        assert_eq!(m.rows.len(), 1);
        m.identify("");
        assert!(m.rows.is_empty());
    }
    fn text_boxes(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
        fn visit(s: &egui::Shape, boxes: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => {
                    boxes.push((t.galley.text().into(), t.visual_bounding_rect()))
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        visit(s, boxes)
                    }
                }
                _ => {}
            }
        }
        let mut boxes = vec![];
        for s in shapes {
            visit(&s.shape, &mut boxes);
        }
        boxes
    }
    #[test]
    fn real_home_to_saved_mix_to_restricted_page_without_an_account_or_playback() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.install_style(&ctx, crate::spicetify::Theme::default());
        app.mixes.identify("fixture");
        app.mixes.accept(0, page("fixture", true, None));
        app.library_loaded = true;
        app.route = Route::Home;
        let size = vec2(1280., 760.);
        let viewport = Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut tex: HashMap<egui::TextureId, egui::ColorImage> = HashMap::new();
        let mut frame = |app: &mut TonApp, tick: f64, events: Vec<egui::Event>, capture: bool| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    time: Some(tick),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.workspace_panels(ui);
                },
            );
            let boxes = text_boxes(&out.shapes);
            for (id, ds) in std::mem::take(&mut out.textures_delta.set) {
                for d in ds {
                    let egui::ImageData::Color(im) = d.image;
                    if let Some([x, y]) = d.pos {
                        let t = tex.get_mut(&id).unwrap();
                        for j in 0..im.height() {
                            for k in 0..im.width() {
                                t[(x + k, y + j)] = im[(k, j)];
                            }
                        }
                    } else {
                        tex.insert(id, (*im).clone());
                    }
                }
            }
            if capture && let Some(path) = std::env::var_os("TONEBOX_PERSONAL_PREVIEW") {
                let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
                super::super::marketplace_capture::raster(
                    size.x as u32,
                    size.y as u32,
                    &tex,
                    shapes,
                )
                .save(path)
                .unwrap();
            }
            boxes
        };
        frame(&mut app, 1., vec![], false);
        let b = frame(&mut app, 2., vec![], true);
        assert!(b.iter().any(|(s, _)| s == "Discover Weekly on Spotify"));
        let p = b
            .iter()
            .find(|(s, _)| s == "Fixture mix")
            .expect("visible on real Home even when collapsed")
            .1
            .center();
        let btn = |on| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed: on,
            modifiers: Default::default(),
        };
        frame(
            &mut app,
            3.,
            vec![egui::Event::PointerMoved(p), btn(true)],
            false,
        );
        frame(&mut app, 3.1, vec![btn(false)], false);
        assert!(matches!(&app.route,Route::Open(u) if u==URI));
        assert!(matches!(app.pages.get(URI), Some(PageData::Loading)));
        app.pages.insert(
            URI.into(),
            PageData::Ready(Collection {
                ctx: URI.into(),
                name: "Fixture mix".into(),
                items_status: "unavailable".into(),
                ..Default::default()
            }),
        );
        let b = frame(&mut app, 4., vec![], false);
        assert!(b.iter().any(|(s, _)| s == "Fixture mix"));
        assert!(b.iter().any(|(s, _)| s == "Open playlist on Spotify"));
        assert!(
            !b.iter().any(|(s, _)| s.contains("0 songs")
                || s.contains("Recommended for")
                || s == "Save")
        );
        app.route = Route::Home;
        app.home_chip = 2;
        assert!(
            !frame(&mut app, 5., vec![], false)
                .iter()
                .any(|(s, _)| s == "Made For You")
        );
    }
}
