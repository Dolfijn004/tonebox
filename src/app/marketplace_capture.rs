use super::*;
use egui::epaint::Primitive;
use std::collections::HashMap;

/// The actual Rust workspace draw tree with fictional tracks, never a browser mock or a logged-in player.
/// Opt-in output path under the checkout; normal tests only render in memory.
#[test]
fn fictional_native_marketplace_capture_and_layout() {
    for (name,file,w,h) in [
        (crate::themes::marketplace::STARRY,"starrynight-desktop",1366,800),
        (crate::themes::marketplace::SIENNA,"burntsienna-desktop",1366,800),
        (crate::themes::marketplace::STARRY,"starrynight-compact",960,640),
        ("mcloud","mcloud-desktop",1366,800),("Marketplace: Ziro","ziro-desktop",1366,800),("Marketplace: text","text-desktop",1366,800),("Terminal","terminal-desktop",1366,800),
        ("Marketplace: Dribbblish","dribbblish-desktop",1366,800),("Marketplace: Turntable","turntable-desktop",1366,800),("Marketplace: Flow","flow-ocean-desktop",1366,800),
        ("Winamp Classic","winamp-desktop",1366,800),("PioneerVFD","pioneer-desktop",1366,800),("Frutiger Aero (Classic)","aero-desktop",1366,800),("Frutiger Aero (Teal)","aero-teal-desktop",1366,800),("Frutiger Aero (Bliss)","aero-bliss-desktop",1366,800),
        ("Rhythia","rhythia-desktop",1366,800),("Mirage","mirage-desktop",1366,800),("Retrograde","retrograde-desktop",1366,800),("Dribbblish Dynamic","dynamic-desktop",1366,800),
        ("Marketplace: Flow","flow-compact",960,640),("Marketplace: Flow","flow-wide",1920,1080),("Marketplace: text","text-compact",960,640),("Marketplace: text","text-wide",1920,1080),
    ] {
        let ctx=egui::Context::default();
        let mut app=TonApp::test_app(&ctx);
        app.settings.builtin=name.into();
        let b=app.active_builtin();app.pal=b.map(|b|b.palette()).unwrap_or_else(Palette::default_dark);
        let scheme=match name {"Marketplace: Flow"=>"Ocean","Marketplace: Dribbblish"=>"dracula","Marketplace: Ziro"=>"blue-dark",_=>""};
        app.settings.scheme=scheme.into();
        if let Some(e)=crate::themes::catalog::selected(name){e.apply(scheme,&mut app.pal);}
        app.normalize_flow_palette();
        app.install_style(&ctx,crate::spicetify::Theme {name:name.into(),fonts:b.and_then(|b|b.font).into_iter().map(str::to_string).collect(),..Default::default()});
        let cover="fixture://local-art";app.images.fixture_cover(&ctx,cover);
        let artist=crate::bridge::Named {name:"Lumen Atlas".into(),..Default::default()};
        let album=crate::bridge::Named {name:"Night Telescope".into(),..Default::default()};
        app.have_state=true; app.state=PlayerState {name:"Meridian Lights".into(),img:cover.into(),big:cover.into(),uri:"spotify:track:fixture0".into(),artists:vec![artist.clone()],album:album.clone(),pos:65000.,dur:213000.,vol:0.66,can_next:true,can_prev:true,can_seek:true,..Default::default()};
        app.update_album_dynamic(&ctx);
        let names=["Meridian Lights","After the Beacon","Northbound","Low Orbit","Between Waves","Clockwork Harbour"];
        let tracks:Vec<_>=names.iter().enumerate().map(|(i,n)|Track{name:(*n).into(),artists:vec![artist.clone()],album:album.clone(),img:cover.into(),uri:format!("spotify:track:fixture{i}"),ms:213000.+i as f64*2000.,playable:true,..Default::default()}).collect();
        app.library=vec![Card {kind:"playlist".into(),name:"Night Telescope".into(),sub:"Playlist · Lumen Atlas".into(),img:cover.into(),uri:"spotify:playlist:fixture".into(),..Default::default()},Card {kind:"album".into(),name:"After the Beacon".into(),..Default::default()}];
        let page_uri="spotify:album:fixture";app.library_loaded=true; app.route=Route::Open(page_uri.into());app.queue=tracks.clone();app.right_mode=if name=="Marketplace: Turntable"{RightMode::NowPlaying}else{RightMode::Queue};
        app.pages.insert(page_uri.into(),PageData::Ready(Collection{name:"Night Telescope".into(),img:cover.into(),sub:"Album".into(),owner:"Lumen Atlas".into(),tracks,ctx:page_uri.into(),..Default::default()}));
        let mut tex:HashMap<egui::TextureId,egui::ColorImage>=HashMap::new();
        let mut capture=None;
        for i in 0..3 {
            let raw=egui::RawInput {screen_rect:Some(Rect::from_min_size(egui::Pos2::ZERO,vec2(w as f32,h as f32))),time:Some(8. + i as f64*0.8),..Default::default()};
            let mut out=ctx.run_ui(raw,|ui|{app.workspace_panels(ui);});
            for (id,deltas) in std::mem::take(&mut out.textures_delta.set) { for delta in deltas {
                let egui::ImageData::Color(im)=delta.image;
                if let Some([x,y])=delta.pos {
                    let t=tex.get_mut(&id).unwrap();for j in 0..im.height(){for k in 0..im.width(){t[(x+k,y+j)]=im[(k,j)];}}
                }else{tex.insert(id,(*im).clone());} }
            }
            if i==2 {
                let mesh=ctx.tessellate(out.shapes,out.pixels_per_point);
                assert!(mesh.len()>5);
                capture=Some(raster(w,h,&tex,mesh));
            }
        }
        let img=capture.unwrap();
        // Require more than a palette swatch or a blank panel; both images contain real text and UI.
        assert!(img.pixels().filter(|p| u8::max(p[0],u8::max(p[1],p[2]))>150).count()>1500,"{name} contains no readable UI");
        if std::env::var_os("TONEBOX_MARKETPLACE_PREVIEWS").is_some() {
            let dir=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/theme-previews");
            std::fs::create_dir_all(&dir).unwrap();img.save(dir.join(format!("{file}.png"))).unwrap();
        }
    }
}

// CPU reference rasterizer for egui's premultiplied meshes. Covers the native shapes, clip rects,
// font atlas and RGBA textures used by our fixture; not a GPU/display-driver acceptance test.
pub(super) fn raster(w:u32,h:u32,tex:&HashMap<egui::TextureId,egui::ColorImage>,shapes:Vec<egui::ClippedPrimitive>)->image::RgbImage {
    let mut dst=image::RgbImage::new(w,h);
    for clipped in shapes {
        let Primitive::Mesh(mesh)=clipped.primitive else {continue};
        let Some(t)=tex.get(&mesh.texture_id) else {continue};
        for ix in mesh.indices.chunks_exact(3) {
            let vs=[mesh.vertices[ix[0] as usize],mesh.vertices[ix[1] as usize],mesh.vertices[ix[2] as usize]];
            let [a,b,c]=vs.map(|v|v.pos);let cross=|v:Vec2,u:Vec2|v.x*u.y-v.y*u.x;
            let area=cross(b-a,c-a);if area.abs()<0.00001 {continue}
            let rect=Rect::from_min_max(a.min(b).min(c),a.max(b).max(c)).intersect(clipped.clip_rect).intersect(Rect::from_min_size(egui::Pos2::ZERO,vec2(w as f32,h as f32)));
            if !rect.is_positive(){continue}
            for y in rect.top().floor() as u32..(rect.bottom().ceil() as u32).min(h) {
                for x in rect.left().floor() as u32..(rect.right().ceil() as u32).min(w) {
                    let p=pos2(x as f32+0.5,y as f32+0.5); let f=cross(b-p,c-p)/area;let g=cross(c-p,a-p)/area;let z=1.-f-g;
                    if f<0. || g<0. || z<0. {continue}
                    let bary=[f,g,z];let interp=|u:[f32;3]| bary[0]*u[0]+bary[1]*u[1]+bary[2]*u[2];
                    let ux=(interp(vs.map(|v|v.uv.x))*t.width() as f32-0.5).clamp(0.,t.width() as f32-1.);
                    let uy=(interp(vs.map(|v|v.uv.y))*t.height() as f32-0.5).clamp(0.,t.height() as f32-1.);
                    let tx=ux as usize;let ty=uy as usize;let x1=(tx+1).min(t.width()-1);let y1=(ty+1).min(t.height()-1);
                    let fx=ux.fract();let fy=uy.fract();let samples=[t[(tx,ty)].to_array(),t[(x1,ty)].to_array(),t[(tx,y1)].to_array(),t[(x1,y1)].to_array()];
                    let channel=|i:usize| {let val=(samples[0][i] as f32*(1.-fx)+samples[1][i] as f32*fx)*(1.-fy)+(samples[2][i] as f32*(1.-fx)+samples[3][i] as f32*fx)*fy;interp(vs.map(|v|v.color.to_array()[i] as f32))*val/255.};
                    let alpha=channel(3)/255.;let d=dst.get_pixel_mut(x,y);
                    for i in 0..3 {d[i]=(channel(i)+d[i] as f32*(1.-alpha)).clamp(0.,255.) as u8;}
                }
            }
        }
    }
    dst
}
