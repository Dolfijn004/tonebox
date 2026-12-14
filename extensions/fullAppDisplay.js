// NAME: Full App Display (Tonebox)
// AUTHOR: Gitte Tovie (Tonebox)
// DESCRIPTION: Shows the cover, the song, the artist and the progress large when Spotify's own window is full screen.
// LICENSE: MIT, the same licence as Tonebox. This file is Tonebox's own code.
//
// Tonebox draws its own full screen view: the button in its player bar opens it. This file is the
// extension itself, so the row on Tonebox's Extensions page switches something that really runs. It
// does the same job in Spotify's own window: when that window goes full screen, it shows a large
// cover with the title, the artist and the progress line, and it takes all of it away again when the
// window leaves full screen or the extension is switched off. It uses only the public Spicetify
// player API; no code is copied from another extension.
(function () {
  "use strict";
  if (window.__toneboxFullAppDisplay) return;

  const ID = "tonebox-full-app";
  const CSS =
    "#" + ID + "{position:fixed;inset:0;z-index:2147483000;display:flex;flex-direction:column;" +
    "align-items:center;justify-content:center;gap:18px;background:#000;color:#fff;font-family:inherit}" +
    "#" + ID + " img{width:min(46vh,46vw);height:min(46vh,46vw);object-fit:cover;border-radius:8px;" +
    "box-shadow:0 18px 60px rgba(0,0,0,.6)}" +
    "#" + ID + " .t{font-size:clamp(20px,3.2vh,40px);font-weight:700;text-align:center;max-width:80vw;" +
    "overflow:hidden;text-overflow:ellipsis;white-space:nowrap}" +
    "#" + ID + " .a{font-size:clamp(14px,2vh,22px);opacity:.7;text-align:center;max-width:80vw;" +
    "overflow:hidden;text-overflow:ellipsis;white-space:nowrap}" +
    "#" + ID + " .b{width:min(60vw,720px);height:4px;border-radius:2px;background:rgba(255,255,255,.25);overflow:hidden}" +
    "#" + ID + " .b i{display:block;height:100%;width:0;background:#1ed760}";

  let box = null;
  let tick = null;

  function song() {
    const p = window.Spicetify && Spicetify.Player;
    const d = p && p.data && p.data.item;
    if (!d) return null;
    const artists = (d.artists || []).map((a) => a.name).filter(Boolean).join(", ");
    const img = (d.metadata && d.metadata.image_url) || "";
    const dur = d.duration && d.duration.milliseconds ? d.duration.milliseconds : 0;
    return { name: d.name || "", artists: artists, img: img, dur: dur, ms: p.getProgress ? p.getProgress() : 0 };
  }

  function draw() {
    if (!box) return;
    const s = song();
    box.querySelector(".t").textContent = s ? s.name : "Nothing playing";
    box.querySelector(".a").textContent = s ? s.artists : "";
    const img = box.querySelector("img");
    const url = s && s.img ? s.img : "";
    if (img.getAttribute("src") !== url) {
      if (url) img.setAttribute("src", url);
      else img.removeAttribute("src");
    }
    const bar = box.querySelector(".b i");
    bar.style.width = s && s.dur > 0 ? Math.min(100, (s.ms / s.dur) * 100).toFixed(2) + "%" : "0%";
  }

  function start() {
    if (box) return;
    const style = document.createElement("style");
    style.id = ID + "-css";
    style.textContent = CSS;
    document.head.appendChild(style);
    box = document.createElement("div");
    box.id = ID;
    box.innerHTML = '<img alt=""><div class="t"></div><div class="a"></div><div class="b"><i></i></div>';
    document.body.appendChild(box);
    draw();
    tick = setInterval(draw, 500);
  }

  function stop() {
    if (tick) {
      clearInterval(tick);
      tick = null;
    }
    if (box) {
      box.remove();
      box = null;
    }
    const style = document.getElementById(ID + "-css");
    if (style) style.remove();
  }

  function onFull() {
    if (document.fullscreenElement) start();
    else stop();
  }

  document.addEventListener("fullscreenchange", onFull);
  onFull();

  window.__toneboxFullAppDisplay = {
    version: 1,
    get open() {
      return !!box;
    },
    stop: function () {
      document.removeEventListener("fullscreenchange", onFull);
      stop();
      delete window.__toneboxFullAppDisplay;
    },
  };
})();
