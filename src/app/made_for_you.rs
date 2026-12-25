//! Account-scoped navigation for Spotify's real lists. No catalogue search by title, background
//! crawler, library write or attempt to retrieve protected tracks through another service.
use super::*;

#[path = "weekly.rs"]
mod weekly;
pub(super) use weekly::WeeklyView;

const HUB: &str = "https://open.spotify.com/genre/0JQ5DAt0tbjZptfcdMSKl3";
pub(super) const DISCOVER: &str = "https://open.spotify.com/playlist-format/discover-weekly";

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
#[serde(default)]
struct AccountLibrary {
    weekly_uri: Option<String>, // explicit source only; never persist its tracks
    links: Vec<(String, String)>,
    pinned: Vec<String>,
    unpinned: Vec<String>, // explicit overrides for Spotify's existing pin marks
    hidden_shortcuts: Vec<String>,
    hidden_history: Vec<String>, // explicit local removal of a history-only source URI
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Pins(BTreeMap<String, AccountLibrary>);

const AUTO_INDEX_UNTIL: usize = 3000;
const MAX_INDEX_OFFSET: usize = 12000;
const SHORTCUTS: [(&str, &str); 2] = [(DISCOVER, "Discover Weekly"), (HUB, "Made For You mixes")];
pub(super) fn official_shortcut(uri: &str) -> Option<&'static str> {
    SHORTCUTS.iter().find(|(u, _)| *u == uri).map(|(u, _)| *u)
}
impl Pins {
    fn account(&self, account: &str) -> Option<&AccountLibrary> {
        if account.is_empty() {
            None
        } else {
            self.0.get(account)
        }
    }
    pub(super) fn weekly_uri(&self, account: &str) -> Option<&str> {
        self.account(account)?
            .weekly_uri
            .as_deref()
            .filter(|u| playlist_uri(u).as_deref() == Some(*u))
    }
    fn set_weekly(&mut self, account: &str, raw: Option<&str>) -> bool {
        if account.is_empty() {
            return false;
        }
        let uri = match raw {
            Some(x) => match playlist_uri(x) {
                Some(uri) => Some(uri),
                None => return false,
            },
            None => None,
        };
        self.0.entry(account.to_string()).or_default().weekly_uri = uri;
        true
    }
    fn add(&mut self, account: &str, uri: &str, title: &str) -> bool {
        if account.is_empty() || playlist_uri(uri).as_deref() != Some(uri) {
            return false;
        }
        let a = self.0.entry(account.into()).or_default();
        a.hidden_history.retain(|u| u != uri);
        let label: String = title
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        if let Some((_, name)) = a.links.iter_mut().find(|(u, _)| u == uri) {
            if !label.trim().is_empty() {
                *name = label;
            }
            return true;
        }
        if a.links.len() >= 100 {
            return false;
        }
        let name = if label.trim().is_empty() {
            format!("Spotify playlist (…{})", &uri[uri.len() - 6..])
        } else {
            label
        };
        a.links.push((uri.into(), name));
        true
    }
    pub(super) fn migrate(&mut self, account: &str, legacy: &mut Vec<String>) -> bool {
        if account.is_empty() || legacy.is_empty() {
            return false;
        }
        let pinned = &mut self.0.entry(account.into()).or_default().pinned;
        for uri in std::mem::take(legacy) {
            if !pinned.contains(&uri) {
                pinned.push(uri);
            }
        }
        true
    }
    fn inherited_weekly_pin(&self, account: &str, uri: &str) -> bool {
        self.weekly_uri(account) == Some(uri)
            && self.account(account).is_some_and(|a| {
                !a.hidden_shortcuts.iter().any(|u| u == DISCOVER)
                    && !a.unpinned.iter().any(|u| u == DISCOVER)
            })
    }
    fn pinned(&self, account: &str, card: &Card) -> bool {
        self.account(account).map_or(card.pinned, |a| {
            (card.pinned
                || a.pinned.contains(&card.uri)
                || self.inherited_weekly_pin(account, &card.uri))
                && !a.unpinned.contains(&card.uri)
        })
    }
    fn toggle(&mut self, account: &str, card: &Card, local_only: bool) -> bool {
        if account.is_empty() {
            return false;
        }
        let pinned = self.pinned(account, card);
        if !pinned
            && local_only
            && official_shortcut(&card.uri).is_none()
            && card.kind == "playlist"
            && !self.add(account, &card.uri, &card.name)
        {
            return false;
        }
        let a = self.0.entry(account.into()).or_default();
        if pinned {
            a.pinned.retain(|u| u != &card.uri);
            if card.pinned && !a.unpinned.contains(&card.uri) {
                a.unpinned.push(card.uri.clone());
            }
        } else {
            a.unpinned.retain(|u| u != &card.uri);
            if !card.pinned && !a.pinned.contains(&card.uri) {
                a.pinned.push(card.uri.clone());
            }
        }
        true
    }
    fn remove_local(&mut self, account: &str, uri: &str) {
        if account.is_empty() {
            return;
        }
        let a = self.0.entry(account.into()).or_default();
        a.links.retain(|(u, _)| u != uri);
        a.pinned.retain(|u| u != uri);
        a.unpinned.retain(|u| u != uri);
        if official_shortcut(uri).is_some() && !a.hidden_shortcuts.iter().any(|u| u == uri) {
            a.hidden_shortcuts.push(uri.into());
        }
    }
    fn history_hidden(&self, account: &str, uri: &str) -> bool {
        self.account(account)
            .is_some_and(|a| a.hidden_history.iter().any(|u| u == uri))
    }
    fn hide_history(&mut self, account: &str, uri: &str) {
        if account.is_empty() || playlist_uri(uri).is_none() {
            return;
        }
        let hidden = &mut self.0.entry(account.into()).or_default().hidden_history;
        if !hidden.iter().any(|u| u == uri) {
            if hidden.len() >= 100 {
                hidden.remove(0);
            }
            hidden.push(uri.into());
        }
    }
    fn cards(&self, account: &str) -> Vec<Card> {
        if account.is_empty() {
            return vec![];
        }
        let a = self.account(account);
        SHORTCUTS
            .iter()
            .filter(|(u, _)| !(*u == DISCOVER && self.weekly_uri(account).is_some()))
            .filter(|(u, _)| !a.is_some_and(|a| a.hidden_shortcuts.iter().any(|v| v == u)))
            .map(|(uri, name)| Card {
                kind: "playlist".into(),
                uri: (*uri).into(),
                name: (*name).into(),
                sub: if *uri == DISCOVER {
                    if self.weekly_uri(account).is_some() {
                        "Weekly mix · Linked in ToneBox"
                    } else {
                        "Weekly mix · Choose your source"
                    }
                } else {
                    "Spotify shortcut · Opens in Spotify"
                }
                .into(),
                pinned: *uri == DISCOVER,
                ..Default::default()
            })
            .chain(self.weekly_uri(account).map(|uri| Card {
                kind: "playlist".into(),
                uri: uri.into(),
                name: "Discover Weekly".into(),
                sub: "Linked weekly playlist".into(),
                ..Default::default()
            }))
            .chain(
                a.into_iter()
                    .flat_map(|a| &a.links)
                    .filter(|(u, _)| playlist_uri(u).as_deref() == Some(u))
                    .map(|(uri, name)| Card {
                        kind: "playlist".into(),
                        uri: uri.clone(),
                        name: name.clone(),
                        sub: "Spotify link · On this device".into(),
                        ..Default::default()
                    }),
            )
            .collect()
    }
    fn update_title(&mut self, account: &str, uri: &str, title: &str) -> bool {
        if account.is_empty() || title.trim().is_empty() {
            return false;
        }
        let Some(a) = self.0.get_mut(account) else {
            return false;
        };
        let Some((_, name)) = a.links.iter_mut().find(|(u, _)| u == uri) else {
            return false;
        };
        let next: String = title
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        if *name == next || next.trim().is_empty() {
            false
        } else {
            *name = next;
            true
        }
    }
}

#[derive(Default)]
pub(super) struct Mixes {
    pub(super) account: String,
    status: String,
    next: Option<usize>,
    pending: bool,
    extra: Vec<Card>,
    history: Vec<Card>,
    history_protected: std::collections::HashSet<String>,
    index_truncated: bool,
    history_at: Option<Instant>,
    history_ticket: Option<u64>,
    history_due: bool,
    auto_due: Option<Instant>,
    protected: std::collections::HashSet<String>,
    retry: Option<Instant>,
    input: String,
    title: String,
    expanded: bool,
    pub(super) weekly: WeeklyView,
    pub(super) weekly_setup: bool,
    weekly_input: String,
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
        if self.status != "ok" {
            if self.status == "changed" {
                self.extra.clear();
                self.protected.clear();
                self.history.clear();
                self.history_at = None;
                self.history_ticket = None;
                self.history_due = false;
                self.auto_due = None;
                self.next = None;
            }
            return;
        }
        if offset == 0 {
            self.extra.clear();
            self.protected.clear();
            self.history.clear();
            self.history_protected.clear();
            self.history_at = None;
            self.history_ticket = None;
            self.history_due = true;
        }
        self.protected.extend(page.personalized);
        self.protected.extend(page.spotify);
        if offset != 0 {
            for card in page.cards {
                if !self.extra.iter().any(|c| c.uri == card.uri) {
                    self.extra.push(card);
                }
            }
        }
        self.index_truncated = page.truncated;
        self.next = page.next.filter(|n| *n > offset && *n < MAX_INDEX_OFFSET);
        self.auto_due = self
            .next
            .filter(|n| *n < AUTO_INDEX_UNTIL)
            .map(|_| Instant::now() + Duration::from_millis(200));
    }
    pub(super) fn take_auto_page(&mut self, now: Instant) -> Option<usize> {
        if self.account.is_empty()
            || self.pending
            || self.history_ticket.is_some()
            || self.status != "ok"
            || self.retry.is_some_and(|t| now < t)
            || !self.auto_due.is_some_and(|t| now >= t)
        {
            return None;
        }
        let next = self.next.filter(|n| *n < AUTO_INDEX_UNTIL)?;
        self.auto_due = None;
        self.pending = true;
        Some(next)
    }
    pub(super) fn next_discovery_wake(&self, now: Instant) -> Option<Duration> {
        if self.pending || self.history_ticket.is_some() || self.status != "ok" {
            return None;
        }
        if self.history_due {
            return Some(Duration::from_millis(50));
        }
        self.auto_due
            .map(|t| t.saturating_duration_since(now))
            .or_else(|| {
                self.history_at
                    .map(|t| WeeklyView::TTL.saturating_sub(now.saturating_duration_since(t)))
            })
    }
    pub(super) fn take_history(&mut self) -> Option<u64> {
        if self.account.is_empty() || !self.history_due || self.pending || self.status != "ok" {
            return None;
        }
        self.history_due = false;
        static TICKET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let t = TICKET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.history_ticket = Some(t);
        Some(t)
    }
    pub(super) fn accept_history(&mut self, ticket: u64, page: bridge::LibraryPage, now: Instant) {
        if self.account.is_empty()
            || self.account != page.account
            || self.history_ticket != Some(ticket)
        {
            return;
        }
        self.history_ticket = None;
        self.history.clear();
        self.history_protected.clear();
        self.history_at = None;
        if page.status != "ok" {
            if page.retry != 0 {
                self.retry = Some(now + Duration::from_secs(u64::from(page.retry)));
                self.status = "limited".into();
                self.auto_due = None;
            }
            return;
        }
        let mut seen = std::collections::HashSet::new();
        self.history = page
            .cards
            .into_iter()
            .take(50)
            .filter(|c| {
                c.kind == "playlist"
                    && playlist_uri(&c.uri).as_deref() == Some(&c.uri)
                    && seen.insert(c.uri.clone())
            })
            .collect();
        self.history_protected.extend(page.personalized);
        self.history_protected.extend(page.spotify);
        self.history_at = Some(now);
    }
    pub(super) fn expire_history(&mut self, now: Instant) {
        if self
            .history_at
            .is_some_and(|t| now.saturating_duration_since(t) >= WeeklyView::TTL)
        {
            self.history.clear();
            self.history_protected.clear();
            self.history_at = None;
            self.history_due = true;
        }
    }
    pub(super) fn page_read(&mut self, uri: &str, retry: u32) {
        self.views.insert(uri.into(), (Instant::now(), retry));
    }
    pub(super) fn reading(&self) -> bool {
        self.pending || self.status.is_empty() || self.status == "recovering"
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
    pub(super) fn provider_library_contains(&self, uri: &str) -> bool {
        self.library
            .iter()
            .chain(&self.mixes.extra)
            .any(|c| c.uri == uri)
    }
    pub(super) fn library_with_links(&self) -> Vec<Card> {
        let mut seen = std::collections::HashSet::new();
        let mut rows: Vec<Card> = self
            .library
            .iter()
            .chain(&self.mixes.extra)
            .chain(self.mixes.history.iter().filter(|c| {
                !self
                    .settings
                    .mix_pins
                    .history_hidden(&self.mixes.account, &c.uri)
            }))
            .cloned()
            .chain(self.settings.mix_pins.cards(&self.mixes.account))
            .filter(|c| seen.insert(c.uri.clone()))
            .collect();
        let provider: std::collections::HashSet<&str> = self
            .library
            .iter()
            .chain(&self.mixes.extra)
            .map(|c| c.uri.as_str())
            .collect();
        let real_weekly_visible = rows.iter().any(|c| {
            playlist_uri(&c.uri).is_some() && c.name.eq_ignore_ascii_case("Discover Weekly")
        });
        for c in &mut rows {
            if c.uri == DISCOVER && real_weekly_visible {
                c.name = "Identify my weekly mix".into();
            }
            if self.settings.mix_pins.weekly_uri(&self.mixes.account) == Some(c.uri.as_str()) {
                if !provider.contains(c.uri.as_str())
                    && let WeeklyView::Ready(p, _) = &self.mixes.weekly
                    && p.ctx == c.uri
                    && !p.name.is_empty()
                {
                    c.name = p.name.clone();
                }
                c.sub = format!(
                    "Weekly mix • {}",
                    c.sub.split('•').nth(1).map(str::trim).unwrap_or("Spotify")
                );
            }
            if !provider.contains(c.uri.as_str())
                && let Some(PageData::Ready(p)) = self.pages.get(&c.uri)
                && !self.mixes.account.is_empty()
                && p.source_account == self.mixes.account
            {
                if !p.img.is_empty() {
                    c.img = p.img.clone();
                }
                if !p.name.is_empty() {
                    c.name = p.name.clone();
                }
            }
            if !self.mixes.account.is_empty() {
                c.pinned = self.settings.mix_pins.pinned(&self.mixes.account, c);
            } else if self.settings.lib_pinned.contains(&c.uri) {
                c.pinned = true;
            }
        }
        // A visible disambiguator, not a new identity. Keep both same-title actual playlists.
        let mut groups = HashMap::<String, Vec<String>>::new();
        for c in &rows {
            if playlist_uri(&c.uri).is_some() {
                groups
                    .entry(c.name.trim().to_lowercase())
                    .or_default()
                    .push(c.uri.clone());
            }
        }
        for ids in groups.values_mut() {
            ids.sort();
        }
        for c in &mut rows {
            let Some(ids) = groups
                .get(&c.name.trim().to_lowercase())
                .filter(|ids| ids.len() > 1 && playlist_uri(&c.uri).is_some())
            else {
                continue;
            };
            let suffix = &c.uri[c.uri.len() - 6..];
            let marker = if ids.iter().filter(|u| u.ends_with(suffix)).count() > 1 {
                format!(
                    "#{} …{}",
                    ids.iter().position(|u| u == &c.uri).unwrap_or(0) + 1,
                    suffix
                )
            } else {
                format!("…{suffix}")
            };
            c.sub = format!("{marker}  {}", c.sub);
        }
        rows
    }
    pub(super) fn sidebar_display_name(card: &Card) -> String {
        if card.sub.starts_with('…') || card.sub.starts_with('#') {
            let marker = card.sub.split("  ").next().unwrap_or("");
            format!("{}  {marker}", card.name)
        } else {
            card.name.clone()
        }
    }
    pub(super) fn toggle_sidebar_pin(&mut self, card: &Card) -> bool {
        let local = !self.provider_library_contains(&card.uri);
        // Use the authoritative provider pin state, not the display clone's overridden bit.
        let mut c = card.clone();
        c.pinned = self
            .library
            .iter()
            .chain(&self.mixes.extra)
            .find(|p| p.uri == c.uri)
            .is_some_and(|p| p.pinned)
            || card.uri == DISCOVER
            || self
                .settings
                .mix_pins
                .inherited_weekly_pin(&self.mixes.account, &card.uri);
        self.settings
            .mix_pins
            .toggle(&self.mixes.account, &c, local)
    }
    pub(super) fn sidebar_pinned(&self, card: &Card) -> bool {
        self.library_with_links()
            .iter()
            .find(|c| c.uri == card.uri)
            .is_some_and(|c| c.pinned)
    }
    pub(super) fn can_open_without_playlist_action(&self, uri: &str) -> bool {
        self.is_weekly_sidebar_uri(uri)
            || official_shortcut(uri).is_some()
            || self.mixes.protected.contains(uri)
            || (playlist_uri(uri).is_some() && !self.provider_library_contains(uri))
            || self
                .pages
                .get(uri)
                .is_some_and(|p| matches!(p,PageData::Ready(c) if !c.items_status.is_empty()))
    }
    pub(super) fn is_weekly_sidebar_uri(&self, uri: &str) -> bool {
        uri == DISCOVER || self.settings.mix_pins.weekly_uri(&self.mixes.account) == Some(uri)
    }
    pub(super) fn open_sidebar_card(&mut self, ctx: &egui::Context, uri: &str) {
        if self.is_weekly_sidebar_uri(uri) {
            self.go(Route::Weekly);
        } else if let Some(url) = official_shortcut(uri) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        } else {
            if self.conn == Conn::Connected
                && !self.mixes.account.is_empty()
                && !self.provider_library_contains(uri)
                && let Some(c) = self.mixes.history.iter().find(|c| c.uri == uri)
                && self
                    .settings
                    .mix_pins
                    .add(&self.mixes.account, uri, &c.name)
            {
                // The selected real URI is a local navigation bookmark, not playlist contents.
                #[cfg(test)]
                if !self.offline_fixture {
                    self.save_settings();
                }
                #[cfg(not(test))]
                self.save_settings();
            }
            self.go(Route::Open(uri.into()));
        }
    }
    pub(super) fn remove_sidebar_link(&mut self, uri: &str) {
        if !self.provider_library_contains(uri) && self.mixes.history.iter().any(|c| c.uri == uri) {
            self.settings
                .mix_pins
                .hide_history(&self.mixes.account, uri);
        }
        self.settings
            .mix_pins
            .remove_local(&self.mixes.account, uri);
        if self.is_weekly_sidebar_uri(uri) {
            self.settings.mix_pins.set_weekly(&self.mixes.account, None);
            self.mixes.weekly = WeeklyView::Empty;
            self.mixes.weekly_setup = false;
            self.mixes.weekly_input.clear();
        }
        #[cfg(test)]
        if self.offline_fixture {
            return;
        }
        self.save_settings();
    }
    pub(super) fn playlist_metadata_update(&mut self, uri: &str, title: &str) {
        if self
            .settings
            .mix_pins
            .update_title(&self.mixes.account, uri, title)
        {
            self.save_settings();
        }
    }
    pub(super) fn sidebar_link_controls(&mut self, ui: &mut Ui) {
        if self.conn != Conn::Connected { return; }
        if self.mixes.account.is_empty() {
            ui.label("Waiting for your Spotify account.");
            if ui.link("Refresh library").clicked() { self.bridge.send(Cmd::Refresh); }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .link(if self.mixes.expanded {
                    "Close Spotify links"
                } else {
                    "Add Spotify link"
                })
                .clicked()
            {
                self.mixes.expanded = !self.mixes.expanded;
            }
            if !self.mixes.pending
                && self.mixes.status != "recovering"
                && self.mixes.retry.is_none_or(|t| Instant::now() >= t)
                && ui.link("Refresh library").clicked()
            {
                self.mixes.pending = true;
                self.bridge
                    .send(Cmd::MixPage(0, self.mixes.account.clone()));
            }
        });
        if self.mixes.expanded {
            ui.label("Paste a playlist link shared by Spotify.");
            ui.add(
                egui::TextEdit::singleline(&mut self.mixes.input)
                    .char_limit(2048)
                    .desired_width((ui.available_width() - 12.).max(60.))
                    .hint_text("Spotify playlist URL / URI"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.mixes.title)
                    .char_limit(160)
                    .desired_width((ui.available_width() - 12.).max(60.))
                    .hint_text("Label (optional)"),
            );
            let uri = playlist_uri(&self.mixes.input);
            if ui
                .add_enabled(uri.is_some(), egui::Button::new("Add to Your Library"))
                .clicked()
            {
                if let Some(uri) = uri {
                    if self
                        .settings
                        .mix_pins
                        .add(&self.mixes.account, &uri, &self.mixes.title)
                    {
                        self.save_settings();
                        self.mixes.input.clear();
                        self.mixes.title.clear();
                        self.mixes.expanded = false;
                        self.go(Route::Open(uri));
                    } else {
                        self.notice = Some((
                            "Local playlist link limit reached (100)".into(),
                            Instant::now(),
                        ));
                    }
                }
            }
            ui.hyperlink_to("Find more mixes on Spotify", HUB);
            if ui.link("Restore Spotify shortcuts").clicked() {
                if let Some(a) = self.settings.mix_pins.0.get_mut(&self.mixes.account) {
                    a.hidden_shortcuts.clear();
                    self.save_settings();
                }
            }
        }
        if self.mixes.pending || self.mixes.auto_due.is_some() && self.mixes.status == "ok" {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Finding more saved playlists…");
            });
        } else if matches!(
            self.mixes.status.as_str(),
            "failed" | "unavailable" | "changed"
        ) {
            ui.label("Couldn't refresh Spotify's library. Try Refresh library.");
        } else if self.mixes.status == "limited"
            && self.mixes.retry.is_some_and(|t| Instant::now() < t)
        {
            ui.label("Spotify asked us to wait before refreshing.");
        } else if self.mixes.index_truncated {
            ui.label("Showing the first 12,000 accessible library entries. Add an exact Spotify link for others.");
        } else if self.mixes.retry.is_none_or(|t| Instant::now() >= t) {
            let next = self.mixes.next;
            ui.horizontal_wrapped(|ui| {
                if let Some(offset) = next {
                    if ui.link("Load more library items").clicked() {
                        self.mixes.pending = true;
                        self.bridge
                            .send(Cmd::MixPage(offset, self.mixes.account.clone()));
                    }
                }
            });
        }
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
                sub: "Playlist · Spotify fixture".into(),
                ..Default::default()
            }],
            personalized: if personal { vec![URI.into()] } else { vec![] },
            ..Default::default()
        }
    }
    fn weekly_collection(who: &str) -> Collection {
        Collection {
            ctx: URI.into(),
            source_account: who.into(),
            name: "Tuesday's list".into(),
            tracks: vec![Track {
                name: "Synthetic, no media".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    #[test]
    fn weekly_link_is_user_confirmed_per_account_not_inferred_from_english_title() {
        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        a.mixes.identify("A");
        let p = page("A", true, None);
        a.library = p.cards.clone();
        a.library.push(Card {
            kind: "playlist".into(),
            name: "Discover Weekly".into(),
            uri: "spotify:playlist:aaaaaaaaaaaaaaaaaaaaab".into(),
            ..Default::default()
        });
        a.mixes.accept(0, p);
        assert_eq!(
            a.weekly_candidates(),
            vec![
                (
                    "spotify:playlist:aaaaaaaaaaaaaaaaaaaaab".into(),
                    "Discover Weekly".into()
                ),
                (URI.into(), "Fixture mix".into())
            ]
        );
        assert!(a.settings.mix_pins.weekly_uri("A").is_none());
        assert!(!a.settings.mix_pins.set_weekly("", Some(URI)));
        assert!(!a.settings.mix_pins.set_weekly("A", Some(DISCOVER)));
        assert!(a.settings.mix_pins.set_weekly("A", Some(URI)));
        let v = serde_json::to_string(&a.settings).unwrap();
        assert!(!v.contains("Synthetic, no media"));
        let p: Settings = serde_json::from_str(&v).unwrap();
        assert_eq!(p.mix_pins.weekly_uri("A"), Some(URI));
        assert_eq!(p.mix_pins.weekly_uri("B"), None);
        a.mixes.weekly_input = "A's unsubmitted input".into();
        // A live account transition clears both the index and the first provider page.
        a.mixes.identify("B");
        a.library.clear();
        assert!(a.mixes.weekly_input.is_empty() && a.weekly_candidates().is_empty());
        a.settings.mix_pins.set_weekly("A", None);
        assert_eq!(a.settings.mix_pins.weekly_uri("A"), None);
    }
    #[test]
    fn first_launch_indexes_bounded_real_rows_and_history_without_auto_binding() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.mixes.identify("free-fixture");
        let real = Card {
            kind: "playlist".into(),
            uri: URI.into(),
            name: "Discover Weekly".into(),
            sub: "Playlist • Spotify".into(),
            ..Default::default()
        };
        let other = "spotify:playlist:bbbbbbbbbbbbbbbbbbbbbb";
        let history_uri = "spotify:playlist:cccccccccccccccccccccc";
        let mut second = real.clone();
        second.uri = other.into();
        app.library = vec![real.clone()];
        app.library_loaded = true;
        app.mixes.accept(
            0,
            bridge::LibraryPage {
                account: "free-fixture".into(),
                status: "ok".into(),
                next: Some(300),
                personalized: vec![URI.into()],
                ..Default::default()
            },
        );
        let now = Instant::now();
        assert_eq!(app.mixes.take_auto_page(now), None);
        let t = app.mixes.take_history().unwrap();
        assert_eq!(app.mixes.take_auto_page(now + Duration::from_secs(3)), None);
        let remembered = Card {
            kind: "playlist".into(),
            uri: history_uri.into(),
            name: "Actually present in history".into(),
            ..Default::default()
        };
        app.mixes.accept_history(
            t,
            bridge::LibraryPage {
                account: "free-fixture".into(),
                status: "ok".into(),
                cards: vec![real.clone(), remembered.clone(), remembered],
                ..Default::default()
            },
            now,
        );
        assert_eq!(
            app.mixes.take_auto_page(now + Duration::from_secs(3)),
            Some(300)
        );
        assert_eq!(app.mixes.take_auto_page(now + Duration::from_secs(4)), None);
        app.mixes.accept(
            300,
            bridge::LibraryPage {
                account: "free-fixture".into(),
                status: "ok".into(),
                cards: vec![real.clone(), second.clone()],
                next: Some(3000),
                ..Default::default()
            },
        );
        assert!(
            app.mixes
                .take_auto_page(Instant::now() + Duration::from_secs(3))
                .is_none()
        );
        let rows = app.library_with_links();
        assert_eq!(
            rows.iter().filter(|c| c.name == "Discover Weekly").count(),
            2
        );
        assert_eq!(rows.iter().filter(|c| c.uri == URI).count(), 1);
        assert_eq!(rows.iter().filter(|c| c.uri == history_uri).count(), 1);
        assert_eq!(
            rows.iter().find(|c| c.uri == DISCOVER).unwrap().name,
            "Identify my weekly mix"
        );
        assert!(
            rows.iter()
                .find(|c| c.uri == URI)
                .unwrap()
                .sub
                .starts_with("…aaaaaa")
        );
        assert!(
            rows.iter()
                .find(|c| c.uri == other)
                .unwrap()
                .sub
                .starts_with("…bbbbbb")
        );
        assert!(app.settings.mix_pins.weekly_uri("free-fixture").is_none());
        // Both actual entries are openable directly without choosing a weekly source or playback.
        let (tx, rx) = std::sync::mpsc::channel();
        app.bridge.tx = tx;
        app.open_sidebar_card(&ctx, URI);
        app.open_sidebar_card(&ctx, other);
        assert_eq!(app.route, Route::Open(other.into()));
        let cmds = rx.try_iter().collect::<Vec<_>>();
        assert_eq!(cmds.len(), 2);
        assert!(matches!(&cmds[0],Cmd::Open(u) if u==URI));
        assert!(matches!(&cmds[1],Cmd::Open(u) if u==other));
        // User-selected actual source collapses the alias and preserves the previous pin.
        assert!(
            app.settings
                .mix_pins
                .set_weekly("free-fixture", Some(other))
        );
        let linked = app.library_with_links();
        assert_eq!(linked.iter().filter(|c| c.uri == other).count(), 1);
        assert!(!linked.iter().any(|c| c.uri == DISCOVER));
        assert!(linked.iter().find(|c| c.uri == other).unwrap().pinned);
        assert!(app.toggle_sidebar_pin(&second));
        assert!(!app.sidebar_pinned(&second));
        app.open_sidebar_card(&ctx, other);
        assert_eq!(app.route, Route::Weekly);
        // Settings persist only selected URI/local pin state (not this discovery history or list).
        let saved = serde_json::to_string(&app.settings).unwrap();
        assert!(!saved.contains(history_uri));
        assert!(!saved.contains("Actually present in history"));
        app.open_sidebar_card(&ctx, history_uri);
        assert_eq!(app.route, Route::Open(history_uri.into()));
        let explicitly_opened = serde_json::to_string(&app.settings).unwrap();
        assert!(explicitly_opened.contains(history_uri));
        app.remove_sidebar_link(history_uri);
        assert!(
            !app.library_with_links()
                .iter()
                .any(|c| c.uri == history_uri)
        );
        assert!(
            app.settings
                .mix_pins
                .history_hidden("free-fixture", history_uri)
        );
        assert!(
            app.settings
                .mix_pins
                .add("free-fixture", history_uri, "User restored it")
        );
        assert!(
            app.library_with_links()
                .iter()
                .any(|c| c.uri == history_uri)
        );
        assert!(
            !app.settings
                .mix_pins
                .cards("premium-fixture")
                .iter()
                .any(|c| c.uri == history_uri)
        );
        let restored: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.mix_pins.weekly_uri("free-fixture"), Some(other));
        assert!(restored.mix_pins.weekly_uri("premium-fixture").is_none());
        app.mixes.expire_history(now + WeeklyView::TTL);
        assert!(app.mixes.history.is_empty());
        app.mixes.identify("premium-fixture");
        app.library.clear();
        app.mixes.accept_history(
            t,
            bridge::LibraryPage {
                account: "free-fixture".into(),
                status: "ok".into(),
                cards: vec![real],
                ..Default::default()
            },
            Instant::now(),
        );
        assert!(
            !app.library_with_links()
                .iter()
                .any(|c| c.uri == URI || c.uri == other || c.uri == history_uri)
        );
    }
    #[test]
    fn live_logout_clears_all_discovered_sidebar_sources_and_old_history_events() {
        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        let (tx, rx) = std::sync::mpsc::channel();
        a.bridge.rx = rx;
        let p = page("A", true, None);
        a.mixes.identify("A");
        a.library = p.cards.clone();
        a.mixes.accept(0, p);
        let stale = a.mixes.take_history().unwrap();
        tx.send(Evt::State(PlayerState {
            live_account: Some("".into()),
            ..Default::default()
        }))
        .unwrap();
        tx.send(Evt::MixHistory(stale, page("A", true, None)))
            .unwrap();
        a.pump(&ctx);
        assert!(a.mixes.account.is_empty());
        assert!(a.library.is_empty());
        assert!(a.mixes.history.is_empty());
        assert!(!a.library_with_links().iter().any(|c| c.uri == URI));
    }
    #[test]
    fn native_weekly_choose_library_row_fetch_once_and_receive_ordered_result() {
        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        a.install_style(&ctx, crate::spicetify::Theme::default());
        let (tx, cmd) = std::sync::mpsc::channel();
        a.bridge.tx = tx;
        let (events, rx) = std::sync::mpsc::channel();
        a.bridge.rx = rx;
        a.mixes.identify("fixture");
        let p = page("fixture", true, None);
        a.library = p.cards.clone();
        a.mixes.accept(0, p);
        a.library_loaded = true;
        a.settings.show_npv = false;
        a.open_sidebar_card(&ctx, DISCOVER);
        let mut textures = HashMap::<egui::TextureId, egui::ColorImage>::new();
        let frame = |a: &mut TonApp,
                     time: f64,
                     events: Vec<egui::Event>,
                     textures: &mut HashMap<_, _>,
                     save: bool| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 760.))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    a.workspace_panels(ui);
                },
            );
            for (id, deltas) in std::mem::take(&mut out.textures_delta.set) {
                for d in deltas {
                    let egui::ImageData::Color(im) = d.image;
                    if let Some([x, y]) = d.pos {
                        let t: &mut egui::ColorImage = textures.get_mut(&id).unwrap();
                        for j in 0..im.height() {
                            for k in 0..im.width() {
                                t[(x + k, y + j)] = im[(k, j)];
                            }
                        }
                    } else {
                        textures.insert(id, (*im).clone());
                    }
                }
            }
            assert!(
                !out.platform_output
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::OutputCommand::OpenUrl(_)))
            );
            let boxes = text_boxes(&out.shapes);
            if save && let Some(path) = std::env::var_os("TONEBOX_WEEKLY_NATIVE_PREVIEW") {
                let mesh = ctx.tessellate(out.shapes, out.pixels_per_point);
                super::super::marketplace_capture::raster(1280, 760, textures, mesh)
                    .save(path)
                    .unwrap();
            }
            boxes
        };
        frame(&mut a, 1., vec![], &mut textures, false);
        let shown = frame(&mut a, 2., vec![], &mut textures, false);
        let pos = shown
            .iter()
            .filter(|(s, _)| s == "Fixture mix")
            .max_by(|a, b| a.1.center().x.total_cmp(&b.1.center().x))
            .unwrap()
            .1
            .center();
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(
            &mut a,
            3.,
            vec![egui::Event::PointerMoved(pos), click(true)],
            &mut textures,
            false,
        );
        frame(&mut a, 3.1, vec![click(false)], &mut textures, false);
        frame(&mut a, 3.2, vec![], &mut textures, false);
        let [
            Cmd::Weekly {
                account,
                uri,
                ticket,
            },
        ] = &cmd.try_iter().collect::<Vec<_>>()[..]
        else {
            panic!("expected exactly one authorized metadata read")
        };
        assert_eq!(uri, URI);
        assert_eq!(account, "fixture");
        let mut c = weekly_collection("fixture");
        c.tracks = (1..=6)
            .map(|i| Track {
                uri: format!("spotify:track:{i:022}"),
                name: format!("Fixture track {i:02}"),
                album: bridge::Named {
                    name: "Synthetic album".into(),
                    ..Default::default()
                },
                artists: vec![bridge::Named {
                    name: "Test artist".into(),
                    ..Default::default()
                }],
                ms: 150000.,
                playable: true,
                ..Default::default()
            })
            .collect();
        c.name = "Weekly mix (synthetic preview)".into();
        events
            .send(Evt::Weekly(account.clone(), uri.clone(), *ticket, Ok(c)))
            .unwrap();
        a.pump(&ctx);
        let verified = frame(&mut a, 4., vec![], &mut textures, true);
        assert!(verified.iter().any(|(s, _)| s == "Fixture track 06"));
        assert!(!cmd.try_iter().any(|c| matches!(
            c,
            Cmd::Play { .. }
                | Cmd::Weekly { .. }
                | Cmd::Open(_)
                | Cmd::Edit { .. }
                | Cmd::Recommendations { .. }
        )));
        let switched = PlayerState {
            live_account: Some("other".into()),
            ..Default::default()
        };
        events.send(Evt::State(switched)).unwrap();
        a.pump(&ctx);
        assert!(a.mixes.account.is_empty());
        assert!(
            !frame(&mut a, 5., vec![], &mut textures, false)
                .iter()
                .any(|(s, _)| s.contains("Fixture track"))
        );
    }
    #[test]
    fn weekly_cache_ttl_stale_tickets_revocation_and_account_isolation() {
        let now = Instant::now();
        let mut v = WeeklyView::Empty;
        let old = v.begin(now, false).unwrap();
        assert!(v.begin(now, true).is_none());
        v.accept(old, "A", URI, Ok(weekly_collection("A")), now);
        assert!(matches!(v, WeeklyView::Ready(_, _)));
        assert!(v.begin(now, false).is_none());
        assert!(v.begin(now + Duration::from_secs(29), true).is_none());
        v.expire(now + WeeklyView::TTL);
        assert!(matches!(v, WeeklyView::Empty));
        let current = v.begin(now + WeeklyView::TTL, false).unwrap();
        assert_ne!(old, current);
        v.accept(old, "A", URI, Ok(weekly_collection("A")), now);
        assert!(matches!(v,WeeklyView::Loading(id) if id==current));
        v.accept(current, "A", URI, Ok(weekly_collection("B")), now);
        assert!(matches!(v, WeeklyView::Unavailable(_, _)));
        let next = v.begin(now + Duration::from_secs(61), true).unwrap();
        let mut denied = weekly_collection("A");
        denied.items_status = "limited".into();
        denied.retry_seconds = 301;
        v.accept(next, "A", URI, Ok(denied), now);
        assert!(v.begin(now + Duration::from_secs(300), true).is_none());
        let again = v.begin(now + Duration::from_secs(301), true).unwrap();
        let mut malformed = weekly_collection("A");
        malformed.tracks.resize(101, Track::default());
        v.accept(again, "A", URI, Ok(malformed), now);
        assert!(matches!(v, WeeklyView::Unavailable(_, _)));
    }
    #[test]
    fn weekly_native_readable_and_refused_frames_never_emit_play_on_open() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.install_style(&ctx, crate::spicetify::Theme::default());
        app.mixes.identify("A");
        app.settings.mix_pins.set_weekly("A", Some(URI));
        app.route = Route::Weekly;
        let now = Instant::now();
        let id = app.mixes.weekly.begin(now, false).unwrap();
        app.mixes
            .weekly
            .accept(id, "A", URI, Ok(weekly_collection("A")), now);
        let frame = |app: &mut TonApp| {
            let o = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100., 760.))),
                    ..Default::default()
                },
                |ui| app.weekly_page(ui),
            );
            assert!(
                !o.platform_output
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::OutputCommand::OpenUrl(_)))
            );
            text_boxes(&o.shapes)
                .into_iter()
                .map(|(s, _)| s)
                .collect::<Vec<_>>()
        };
        let ok = frame(&mut app);
        assert!(ok.iter().any(|s| s == "Synthetic, no media"));
        assert!(!ok.iter().any(|s| s == "Open playlist on Spotify"));
        app.mixes.weekly = WeeklyView::Unavailable("unavailable".into(), now);
        let denied = frame(&mut app);
        assert!(denied.iter().any(|s| s.contains("has not shared")));
        assert!(denied.iter().any(|s| s == "Open playlist on Spotify"));
        assert!(
            !denied
                .iter()
                .any(|s| s.contains("Synthetic, no media") || s.contains("is empty"))
        );
        app.mixes.identify("");
        assert!(
            frame(&mut app)
                .iter()
                .any(|s| s.contains("Connect your Spotify"))
        );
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
        let card = Card {
            kind: "playlist".into(),
            uri: URI.into(),
            name: "Écoutes du lundi".into(),
            ..Default::default()
        };
        assert!(!settings.mix_pins.toggle("", &card, true));
        assert!(!settings.mix_pins.add("A", "https://bad/", "bad URI"));
        assert!(settings.mix_pins.toggle("A", &card, true));
        let saved = serde_json::to_string(&settings).unwrap();
        let mut restored: Settings = serde_json::from_str(&saved).unwrap();
        assert!(restored.mix_pins.pinned("A", &card));
        assert!(!restored.mix_pins.pinned("B", &card));
        assert!(!restored.mix_pins.cards("B").iter().any(|c| c.uri == URI));
        assert!(restored.mix_pins.cards("").is_empty());
        assert!(restored.mix_pins.toggle("A", &card, true));
        assert!(!restored.mix_pins.pinned("A", &card));
        // Unpin keeps the ordinary library row. Remove is a separate local action.
        assert!(restored.mix_pins.cards("A").iter().any(|c| c.uri == URI));
        restored.mix_pins.remove_local("A", URI);
        assert!(restored.mix_pins.cards("A").iter().all(|c| c.uri != URI));
        let mut legacy = vec!["spotify:playlist:aaaaaaaaaaaaaaaaaaaaab".into()];
        assert!(restored.mix_pins.migrate("A", &mut legacy));
        assert!(legacy.is_empty());
        let provider = Card {
            pinned: true,
            ..card.clone()
        };
        assert!(restored.mix_pins.pinned("A", &provider));
        restored.mix_pins.toggle("A", &provider, false);
        assert!(!restored.mix_pins.pinned("A", &provider));
        assert!(restored.mix_pins.pinned("B", &provider));
        assert!(
            serde_json::from_str::<Settings>("{}")
                .unwrap()
                .mix_pins
                .cards("A")
                .len()
                == 2
        );
    }
    #[test]
    fn dedupe_refresh_paging_stale_accounts_guest_and_rate_limit() {
        let mut m = Mixes::default();
        m.accept(0, page("", true, None));
        assert!(m.extra.is_empty());
        assert!(m.identify("A"));
        m.accept(0, page("A", true, Some(300)));
        assert!(m.protected.contains(URI));
        m.accept(300, page("A", false, Some(600)));
        m.accept(600, page("A", false, None));
        assert_eq!(m.extra.len(), 1);
        m.page_read(URI, 120);
        assert!(!m.can_retry_page(URI));
        assert!(!m.revisit_due(URI));
        m.input = URI.into();
        m.identify("B");
        assert!(m.extra.is_empty() && m.input.is_empty() && m.views.is_empty());
        m.accept(0, page("A", true, None));
        assert!(m.extra.is_empty());
        m.accept(600, page("B", true, None));
        assert!(m.extra.is_empty());
        m.accept(0, page("B", false, Some(300)));
        m.accept(300, page("B", false, None));
        assert_eq!(m.extra.len(), 1);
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
        assert_eq!(m.extra.len(), 1);
        m.accept(0, page("B", false, None));
        assert!(m.extra.is_empty());
        m.identify("");
        assert!(m.extra.is_empty());
    }
    #[test]
    fn ordinary_sidebar_order_and_real_identity_with_zero_one_and_many_local_links() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.mixes.identify("A");
        let p = page("A", true, None);
        let real = p.cards[0].clone();
        assert_eq!(app.sidebar_rows().len(), 3); // Liked Songs + two clearly labelled shortcuts.
        app.settings.mix_pins.add("A", URI, "A pasted mix");
        assert_eq!(app.sidebar_rows().len(), 4);
        app.library.push(real.clone());
        assert_eq!(
            app.sidebar_rows().iter().filter(|c| c.uri == URI).count(),
            1
        );
        assert!(app.sidebar_rows().iter().any(|c| c.name == "Fixture mix"));
        let shortcut = Card {
            uri: DISCOVER.into(),
            name: "Discover Weekly".into(),
            kind: "playlist".into(),
            ..Default::default()
        };
        assert!(app.sidebar_pinned(&shortcut));
        app.toggle_sidebar_pin(&shortcut);
        assert!(!app.sidebar_pinned(&shortcut));
        app.toggle_sidebar_pin(&shortcut);
        for i in 1..13 {
            let uri = format!("spotify:playlist:{i:022}");
            app.settings.mix_pins.add("A", &uri, &format!("Z{i:02}"));
        }
        for sort in ["", "name", "creator", "added"] {
            app.settings.lib_sort = sort.into();
            let rows = app.sidebar_rows();
            assert_eq!(rows[1].uri, DISCOVER);
            assert_eq!(rows.iter().filter(|c| c.uri == URI).count(), 1);
        }
        app.toggle_sidebar_pin(&shortcut);
        assert!(!app.sidebar_pinned(&shortcut));
        app.lib_filter = Some("album");
        assert!(app.sidebar_rows().is_empty());
        app.lib_filter = Some("playlist");
        app.lib_query = "Z03".into();
        assert_eq!(app.sidebar_rows().len(), 1);
        app.mixes.identify("B");
        app.lib_query.clear();
        assert!(!app.sidebar_rows().iter().any(|c| c.name == "Z03"));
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
    fn native_discover_opens_in_tonebox_in_both_sidebar_modes() {
        for width in [800., 1280., 1920.] {
            for expanded in [false, true] {
                let ctx = egui::Context::default();
                let mut app = TonApp::test_app(&ctx);
                app.install_style(&ctx, crate::spicetify::Theme::default());
                app.settings.show_left = expanded;
                app.settings.show_npv = false;
                app.library_loaded = true;
                app.mixes.identify("fixture");
                app.route = Route::Home;
                let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 760.));
                let base = mix(app.c("card"), app.c("accent"), 0.28);
                fn cover_center(shape: &egui::Shape, base: Color32) -> Option<egui::Pos2> {
                    match shape {
                        egui::Shape::Rect(r)
                            if r.fill == base && (r.rect.width() - 48.).abs() < 1. =>
                        {
                            Some(r.rect.center())
                        }
                        egui::Shape::Vec(s) => s.iter().find_map(|s| cover_center(s, base)),
                        _ => None,
                    }
                }
                let frame = |app: &mut TonApp, time: f64, events: Vec<egui::Event>| {
                    ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            app.workspace_panels(ui);
                        },
                    )
                };
                frame(&mut app, 1., vec![]);
                let show = frame(&mut app, 2., vec![]);
                let pos = show
                    .shapes
                    .iter()
                    .find_map(|s| cover_center(&s.shape, base))
                    .expect("shortcut cover rendered in actual sidebar");
                let click = |down| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: down,
                    modifiers: Default::default(),
                };
                frame(
                    &mut app,
                    3.,
                    vec![egui::Event::PointerMoved(pos), click(true)],
                );
                let out = frame(&mut app, 3.1, vec![click(false)]);
                assert!(
                    !out.platform_output
                        .commands
                        .iter()
                        .any(|c| matches!(c,egui::OutputCommand::OpenUrl(u) if u.url==DISCOVER)),
                    "{width}, expanded={expanded}"
                );
                assert!(matches!(app.route, Route::Weekly));
                assert!(app.pages.is_empty());
            }
        }
    }
    #[test]
    fn real_sidebar_to_saved_mix_to_restricted_page_without_an_account_or_playback() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.install_style(&ctx, crate::spicetify::Theme::default());
        app.mixes.identify("fixture");
        let p = page("fixture", true, None);
        app.library = p.cards.clone();
        app.mixes.accept(0, p);
        let shortcut = Card {
            uri: DISCOVER.into(),
            name: "Discover Weekly".into(),
            kind: "playlist".into(),
            ..Default::default()
        };
        assert!(app.sidebar_pinned(&shortcut));
        app.library.push(Card {
            kind: "playlist".into(),
            uri: "spotify:playlist:aaaaaaaaaaaaaaaaaaaaab".into(),
            name: "After Hours".into(),
            sub: "Playlist".into(),
            ..Default::default()
        });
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
        assert!(b.iter().any(|(s, _)| s == "Discover Weekly"));
        let p = b
            .iter()
            .find(|(s, r)| s == "Fixture mix" && r.center().x < 390.)
            .expect("visible in the real library")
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
        let b = frame(&mut app, 5., vec![], false);
        assert!(!b.iter().any(|(s, _)| s == "Made For You"));
        app.lib_filter = Some("album");
        assert!(
            !frame(&mut app, 6., vec![], false)
                .iter()
                .any(|(s, _)| s == "Discover Weekly")
        );
        app.lib_filter = None;
        app.settings.show_left = false;
        frame(&mut app, 7., vec![], false);
        assert_eq!(app.sidebar_rows()[1].uri, DISCOVER);
    }
}
