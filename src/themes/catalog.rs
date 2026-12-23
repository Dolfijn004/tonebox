//! All 14 entries in the pinned official collection. The optional JavaScript never executes here.
use super::marketplace::{SIENNA, STARRY};
use crate::spicetify::{Palette,parse_hex};
use std::{collections::BTreeMap,sync::OnceLock};
pub const PREFIX:&str="Marketplace: ";
#[derive(Debug)] pub struct Entry { pub name:&'static str, pub authors:&'static str, pub profile:&'static str, pub schemes: Vec<(&'static str,BTreeMap<&'static str,&'static str>)> }
pub fn all()-> &'static [Entry] {
 static DB: OnceLock<Vec<Entry>>=OnceLock::new(); DB.get_or_init(||vec![
    entry("SharkBlue","Mr Biscuit","SharkBlue",include_str!("../../themes/marketplace/SharkBlue/color.ini")),
    entry("BurntSienna","pjaspinski",SIENNA,include_str!("../../themes/marketplace/BurntSienna/color.ini")),
    entry("Default","Blacksuan19","Default",include_str!("../../themes/marketplace/Default/color.ini")),
    entry("Dreary","CharlieS1103","Dreary Golden",include_str!("../../themes/marketplace/Dreary/color.ini")),
    entry("Dribbblish","khanhas & harbassan","Dribbblish",include_str!("../../themes/marketplace/Dribbblish/color.ini")),
    entry("Matte","darkthemer","Matte Porcelain",include_str!("../../themes/marketplace/Matte/color.ini")),
    entry("Onepunch","okarin001","Onepunch Paper",include_str!("../../themes/marketplace/Onepunch/color.ini")),
    entry("Sleek","harbassan","Vanta Black",include_str!("../../themes/marketplace/Sleek/color.ini")),
    entry("text","darkthemer","text (Terminal)",include_str!("../../themes/marketplace/text/color.ini")),
    entry("Turntable","Grason Chan","Turntable",include_str!("../../themes/marketplace/Turntable/color.ini")),
    entry("Ziro","schnensch0","Ziro",include_str!("../../themes/marketplace/Ziro/color.ini")),
    entry("Flow","Ian Liao & Victoria Zhang & Yu Sung Lee & Alex Casieri","Flow",include_str!("../../themes/marketplace/Flow/color.ini")),
    entry("Blossom","Robatortas","Blossom",include_str!("../../themes/marketplace/Blossom/color.ini")),
    entry("StarryNight","Brandon Chen & Julissa Laignelet",STARRY,include_str!("../../themes/marketplace/StarryNight/color.ini")),
 ])
}
fn entry(name:&'static str, authors:&'static str, profile:&'static str, ini:&'static str)->Entry {
 let mut schemes: Vec<(&str,BTreeMap<&str,&str>)>=Vec::new();
 for line in ini.lines() {
  let s=line.split(';').next().unwrap_or("").trim().trim_start_matches('\u{feff}').trim();
  if let Some(h)=s.strip_prefix('[').and_then(|v|v.strip_suffix(']')) {schemes.push((h,BTreeMap::new()));}
  else if let Some((k,v))=s.split_once('=') && let Some((_,cols))=schemes.last_mut() && parse_hex(v.trim()).is_some() {cols.insert(k.trim(),v.trim());}
 }
 Entry {name,authors,profile,schemes}
}
pub fn selected(key:&str)->Option<&'static Entry>{let name=key.strip_prefix(PREFIX)?;all().iter().find(|e|e.name==name)}
pub fn key(name:&str)->String{format!("{PREFIX}{name}")}
impl Entry {
 pub fn scheme(&self,s:&str)->Option<&(&'static str,BTreeMap<&'static str,&'static str>)> {
     self.schemes.iter().find(|(n,_)|*n==s).or_else(||self.schemes.first())
 }
 /// Source keys retain their exact values; missing Tonebox-only colour roles inherit sensible defaults.
 pub fn apply(&self,which:&str,p:&mut Palette) {
     let Some((_,c))=self.scheme(which) else{return};
     for (k,v) in c { if let Some(col)=parse_hex(v){p.colors.insert(k.to_string(),col);}}
     for (dest,from) in [("accent","button"),("accent-active","button-active"),("main-elevated","card"),("highlight","selected-row"),("highlight-elevated","tab-active")] {
       if !c.contains_key(dest) && let Some(v)=c.get(from).and_then(|v|parse_hex(v)){p.colors.insert(dest.into(),v);}
     }
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn official_14_and_every_real_scheme_apply_offline(){
    let db=all();assert_eq!(db.len(),14);assert_eq!(db.iter().map(|t|t.schemes.len()).sum::<usize>(),115);
    for e in db {assert!(!e.authors.is_empty());assert_eq!(selected(&key(e.name)).unwrap().name,e.name);for (name,c) in &e.schemes{
      assert_eq!(c.is_empty(),e.name=="Turntable","{} / {name}",e.name);let mut p=Palette::default_dark();e.apply(name,&mut p);
      for (k,v) in c {assert_eq!(p.get(k),parse_hex(v).unwrap(),"{} / {name} / {k}",e.name);}
    }}
    let e=selected("Marketplace: StarryNight").unwrap();let mut p=Palette::default_dark();e.apply("Orange",&mut p);assert_eq!(p.get("star"),parse_hex("ffe234").unwrap());
    assert!(selected("Marketplace: not-a-real-theme").is_none());
 }
}
