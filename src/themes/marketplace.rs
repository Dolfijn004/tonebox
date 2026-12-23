//! Reviewed visual ports, not a browser or a theme.js interpreter.
//! Sources, original authors and licenses live in themes/marketplace/.
use super::{BuiltinTheme, Mood};
use eframe::egui::{self, Color32, Painter, Rect, Stroke, pos2, vec2};

pub const STARRY: &str = "StarryNight · Base";
pub const SIENNA: &str = "BurntSienna · Base";
pub const PIN: &str = "78a2b38413c2b4fb64b44ffeab2bc41b04dd11ce";
pub static THEMES: &[BuiltinTheme] = &[
    BuiltinTheme { name:"mcloud",mood:Mood::Dark,origin:"mcloud · bulutakbulutt · Dark",font:None,colors:&[
        ("text","#f5f5f7"),("subtext","#a6a6aa"),("main","#1e1e1e"),("sidebar","#272727"),("main-elevated","#29292b"),
        ("highlight","#38383b"),("highlight-elevated","#38383b"),("card","#1e1e1e"),("button","#fa2d48"),("button-active","#ff4059"),
        ("accent","#fa2d48"),("accent-active","#ff4059"),("notification","#333336"),("notification-error","#e75159"),("border-inactive","#484848"),("shadow","#000000")] },

    BuiltinTheme { name: STARRY, mood: Mood::Dark, origin: "StarryNight · B. Chen & J. Laignelet", font: None, colors: &[
        ("text","#ffffff"),("subtext","#adb5bd"),("main","#000000"),("sidebar","#142b44"),
        ("main-elevated","#152238"),("highlight","#191919"),("highlight-elevated","#152238"),
        ("card","#152238"),("button","#fff3c4"),("button-active","#fff3c4"),("accent","#fff3c4"),
        ("accent-active","#fff3c4"),("notification","#4687d6"),("notification-error","#e22134"),
        ("border-inactive","#415067"),("shadow","#000000")] },
    BuiltinTheme { name: SIENNA, mood: Mood::Dark, origin: "BurntSienna · pjaspinski", font: Some("Montserrat"), colors: &[
        ("text","#ffffff"),("subtext","#b3b3b3"),("main","#303336"),("sidebar","#242629"),
        ("main-elevated","#3a3d42"),("highlight","#3a3d42"),("highlight-elevated","#46494d"),
        ("card","#282828"),("button","#ef8450"),("button-active","#ef8450"),("accent","#ef8450"),
        ("accent-active","#ef8450"),("notification","#4687d6"),("notification-error","#e22134"),
        ("border-inactive","#535353"),("shadow","#000000")] },
];

pub fn credit(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        STARRY => Some(("Brandon Chen & Julissa Laignelet · shooting stars: Delroy Prithvi", "StarryNight")),
        SIENNA => Some(("pjaspinski", "BurntSienna")),
        _ => None,
    }
}
pub fn source_url(dir: &str) -> String {
    format!("https://github.com/spicetify/spicetify-themes/tree/{PIN}/{dir}")
}
pub fn docked(name: &str, w: f32, h: f32) -> bool { name == STARRY && w >= 1080.0 && h >= 625.0 }
fn noise(i: u32) -> f32 {
    let n = i.wrapping_add(1).wrapping_mul(0x9e3779b9);
    let n = (n ^ (n >> 15)).wrapping_mul(0x85ebca6b);
    (n ^ (n >> 13)) as f32 / u32::MAX as f32
}
pub fn stars(w: f32, h: f32) -> usize {
    ((w.max(0.0) * h.max(0.0) / 4000.).ceil() as usize).min(1600)
}
/// Static positions with four twinkle groups; the sky is entirely local and never rotates cover artwork.
pub fn sky(p: &Painter, r: Rect, top: Color32, bottom: Color32, stars_rgb: [Color32;3], time: f32, motion: bool) {
    let mut m = egui::Mesh::default();
    for (pt,c) in [(r.left_top(),top),(r.right_top(),top),(r.left_bottom(),bottom),(r.right_bottom(),bottom)] {
        m.colored_vertex(pt,c);
    }
    m.add_triangle(0,1,2);m.add_triangle(1,2,3);p.add(egui::Shape::mesh(m));
    let tint = |c:Color32,a:f32| Color32::from_rgba_unmultiplied(c.r(),c.g(),c.b(),(a.clamp(0.,1.)*255.) as u8);
    for n in 0..stars(r.width(),r.height()) as u32 {
        let s=n*5;
        let pt=r.min+vec2(noise(s)*r.width()*0.99,noise(s+1)*r.height()*0.99);
        let radius=if noise(s+2)<0.5 {0.5} else {1.0};
        let alpha=0.5+noise(s+3)*0.5;
        p.circle_filled(pt,radius,tint(stars_rgb[0],alpha));
        if n%5==0 && motion {
            let group=(n/5%4) as f32;
            let glow=(0.5+0.5*(time*1.35+group*1.57).sin())*0.19;
            p.circle_filled(pt,radius+1.6,tint(stars_rgb[1],glow));
        }
    }
    if !motion {return}
    // Four staggered trails, upper/right edge to lower-left, fading in their last 30%.
    for i in 0..4u32 {
        let span=3.0+(i%4) as f32;
        let tt=time-i as f32*1.6;
        if tt<0. {continue}
        let cycle=(tt/span).floor() as u32;
        let t=tt.rem_euclid(span)/span;
        let k=cycle.wrapping_mul(32).wrapping_add(i*3);
        let start=if noise(k)<0.75 {pos2(r.left()+r.width()*(0.1+0.9*noise(k+1)),r.top()-4.)}
                  else {pos2(r.right()+4.,r.top()+r.height()*0.5*noise(k+1))};
        let head=start+vec2(-1.,1.)*(1060.66*t);
        let a=((1.-t)/0.3).min(1.);
        for j in 0..16 {
            let v=j as f32/16.;
            let tail=head+vec2(1.,-1.)*v*100.;
            p.line_segment([tail,tail+vec2(1.,-1.)*(100./16.)],Stroke::new(1.6,tint(stars_rgb[2],a*(1.-v)*0.75)));
        }
        p.circle_filled(head,1.7,tint(stars_rgb[2],a));
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn vault_is_local_and_layout_has_small_screen_fallback() {
   assert!(docked(STARRY,1080.,625.));assert!(!docked(STARRY,1079.,625.));assert!(!docked(STARRY,1080.,624.));
   assert!(!docked(SIENNA,1800.,1000.));assert_eq!(stars(1000.,800.),200);assert_eq!(stars(12000.,8000.),1600);
   assert!(THEMES.iter().all(|t|credit(t.name).is_some() || t.name=="mcloud"));
 }
 #[test] fn sky_is_reproducible_and_native_motion_can_be_disabled() {
   fn count(motion:bool) -> usize {
     let ctx=egui::Context::default();
     let out=ctx.run_ui(Default::default(),|ui| {
       let p=ui.ctx().debug_painter();
       sky(&p,Rect::from_min_size(pos2(0.,0.),vec2(1000.,800.)),Color32::BLACK,Color32::BLUE,[Color32::WHITE;3],7.,motion);
     });
     out.shapes.len()
   }
   assert_eq!(count(false),201);assert!(count(true)>count(false));
 }
}
