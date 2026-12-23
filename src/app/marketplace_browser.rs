use super::*;
use std::sync::OnceLock;
use serde::Deserialize;

#[derive(Deserialize)] struct Snapshot { snapshot_utc:String, cards:Vec<CardRef> }
#[derive(Deserialize)] struct CardRef { name:String,repo:String,rev:String,entry:u32,author:String,license:String,archived:bool,impact:String,summary:String }
fn manifest()->&'static Snapshot{
    static DATA:OnceLock<Snapshot>=OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../themes/marketplace/marketplace-cards.json")).expect("validated offline Marketplace snapshot"))
}
fn matches(c:&CardRef,q:&str,deep:bool)->bool{
    (!deep || c.impact=="editorial-reviewed" || c.impact=="declared-layout" || c.impact=="declared-motion")
    && (q.is_empty() || [&c.name,&c.repo,&c.author,&c.summary].iter().any(|s|s.to_lowercase().contains(q)))
}
/// A pinned source reference, never a path that the native player fetches or executes.
fn source(c:&CardRef)->Option<String>{
    let mut parts=c.repo.split('/');
    if ![parts.next()?,parts.next()?].iter().all(|p|!p.is_empty() && *p!="." && *p!=".." && p.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'_'|b'.'|b'-'))) || parts.next().is_some() ||
       c.rev.len()!=40 || !c.rev.bytes().all(|b|b.is_ascii_hexdigit()) {return None}
    Some(format!("https://github.com/{}/tree/{}",c.repo,c.rev))
}
fn local_profile(c:&CardRef)->Option<&'static str>{
    use crate::themes::{external,extras_visual,album_dynamic};
    external::match_listing(&c.repo,&c.name).or_else(||extras_visual::match_listing(&c.repo,&c.name)).or_else(||match (c.repo.as_str(),c.name.as_str()){
        ("mcloudHQ/mcloud","mcloud")=>Some("mcloud"),
        ("jesuisban22-code/spicetify-terminal","Terminal")=>Some("Terminal"),
        ("JulienMaille/dribbblish-dynamic-theme","Dribbblish Dynamic")=>Some(album_dynamic::NAME),
        _=>None,
    })
}
/// Exact repo + manifest title; unrelated projects can share the displayed title.
pub(super) fn browse(ui:&mut Ui) -> Option<(String,Option<String>)> {
    let m=manifest();let mut choice=None;
    ui.collapsing(format!("Browse {} Marketplace listings · offline snapshot",m.cards.len()), |ui|{
        ui.label(format!("Indexed {}. A listing is not an installed or fully compatible native theme. Original scripts never run from this list.",m.snapshot_utc));
        let id=ui.make_persistent_id("market-browse-search");
        let (mut query,mut deep,mut page)=ui.data_mut(|d|d.get_temp::<(String,bool,usize)>(id).unwrap_or_default());
        let search=ui.add(egui::TextEdit::singleline(&mut query).hint_text("Search name, author, repository or feature"));
        let filter=ui.checkbox(&mut deep,"Only reviewed or declared layout / motion effects");if search.changed() || filter.changed(){page=0;}
        let q=query.trim().to_lowercase();
        let hits:Vec<_>=m.cards.iter().filter(|c|matches(c,&q,deep)).collect();
        const PER:usize=8;
        let pages=hits.len().div_ceil(PER).max(1);page=page.min(pages-1);
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(page>0,egui::Button::new("Previous")).clicked(){page-=1;}
            ui.label(format!("Page {} of {pages} · {} matches",page+1,hits.len()));
            if ui.add_enabled(page+1<pages,egui::Button::new("Next")).clicked(){page+=1;}
        });
        if hits.is_empty(){ui.label("No matches. Try a repository, creator or shorter name.");}
        for c in hits.iter().skip(page*PER).take(PER) {
            ui.push_id((&c.repo,c.entry),|ui|{
                ui.separator();ui.label(egui::RichText::new(&c.name).strong());ui.label(format!("{} · {} · {}",c.repo,c.author,if matches!(c.license.as_str(),""|"NOASSERTION"|"unresolved") {"licence not verified · no redistribution"}else {&c.license}));
                if !c.summary.is_empty(){ui.label(&c.summary);}
                let native=crate::themes::catalog::all().iter().find(|e|c.repo=="spicetify/spicetify-themes" && e.name==c.name);
                ui.horizontal_wrapped(|ui|{
                    if let Some(e)=native {if ui.button(if e.name=="Default" {"Use bundled colour scheme"}else{"Use native adaptation"}).clicked(){choice=Some((crate::themes::catalog::key(e.name),Some(e.schemes[0].0.into())));}}
                    else if let Some(profile)=local_profile(c){if ui.button("Use native adaptation").clicked(){choice=Some((profile.into(),None));}}
                    else {ui.label(if c.archived {"Archived · source only"}else{"Source only · no native port linked"});}
                    if let Some(url)=source(c){ui.hyperlink_to("Original source",url);}
                });
            });
        }
        ui.data_mut(|d|d.insert_temp(id,(query,deep,page)));
    });
    choice
}
#[cfg(test)] mod tests{
 use super::*;
 #[test] fn sources_are_pinned_and_same_name_projects_are_not_collapsed(){
        let m=manifest();assert_eq!(m.cards.len(),276);
        let mut ids=std::collections::BTreeSet::new();
        for c in &m.cards{assert!(source(c).is_some(),"{}",c.repo);assert!(ids.insert((&c.repo,c.entry)));}
        assert_eq!(m.cards.iter().filter(|c|c.name=="Terminal").count(),4);
        let profiles:Vec<_>=m.cards.iter().filter_map(local_profile).collect();assert_eq!(profiles.len(),9);for p in profiles{assert!(crate::themes::find(p).is_some(),"{p}");}
        assert_eq!(m.cards.iter().filter(|c|c.name=="Terminal").filter_map(local_profile).count(),1);
        assert!(m.cards.iter().any(|c|matches(c,"winamp",true)));assert!(m.cards.iter().all(|c|!matches(c,"no-such-theme-1234",false)));
 }
}
