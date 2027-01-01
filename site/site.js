// Presentation video: YouTube's player only loads once the visitor asks for it. Ctrl + click and the
// like still open the link.
{
  const video = document.querySelector("a.video");
  video?.addEventListener("click", (e) => {
    if (e.ctrlKey || e.shiftKey || e.metaKey) return;
    e.preventDefault();
    const player = document.createElement("iframe");
    player.className = "video";
    player.title = video.dataset.title;
    player.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
    // YouTube refuses to play (error 153) without the address of the page.
    player.referrerPolicy = "strict-origin-when-cross-origin";
    player.src = `https://www.youtube-nocookie.com/embed/${video.dataset.video}?autoplay=1&rel=0`;
    video.replaceWith(player);
    player.focus();
  });
}

// Demo on the home page: a playhead runs along the timeline and shows one step after another, on its
// own and in a loop.
{
  const demo = document.querySelector(".demo");
  if (demo) {
    const STEP_MS = 4000;
    const steps = [...demo.querySelectorAll(".step")];
    const keys = [...demo.querySelectorAll(".keys button")];
    const head = demo.querySelector(".head");
    const play = demo.querySelector(".play");
    // Visitors who asked for less motion get the same steps, but the playhead jumps from key to key.
    const calm = matchMedia("(prefers-reduced-motion: reduce)");
    let time = 0; // in steps: 2.5 = halfway through the third one
    let playing = false;
    let visible = true;
    let last = 0;
    let shown = -1;

    const draw = () => {
      const i = Math.floor(time);
      // Each key sits in the middle of its column.
      head.style.transform = `translateX(${(((calm.matches ? i : time) + 0.5) / steps.length) * 100}%)`;
      if (i === shown) return;
      shown = i;
      steps.forEach((s, n) => s.classList.toggle("on", n === i));
      keys.forEach((k, n) => (n === i ? k.setAttribute("aria-current", "step") : k.removeAttribute("aria-current")));
    };
    const tick = (now) => {
      if (!playing || !visible) return;
      // A tab left in the background must not jump ahead when it comes back.
      time = (time + Math.min(now - last, 1000) / STEP_MS) % steps.length;
      last = now;
      draw();
      requestAnimationFrame(tick);
    };
    const run = () => {
      last = performance.now();
      requestAnimationFrame(tick);
    };
    const setPlaying = (on) => {
      if (on === playing) return;
      playing = on;
      demo.classList.toggle("playing", on);
      play.setAttribute("aria-label", on ? play.dataset.pause : play.dataset.play);
      // Screen readers announce a step the visitor picked, not the ones that scroll by.
      demo.querySelector(".steps").setAttribute("aria-live", on ? "off" : "polite");
      if (on && visible) run();
    };
    const goTo = (i) => {
      time = (i + steps.length) % steps.length;
      draw();
    };

    play.addEventListener("click", () => setPlaying(!playing));
    keys.forEach((k, i) =>
      k.addEventListener("click", (e) => {
        // With the keyboard (no click count), the step must not change under the reader.
        if (!e.detail) setPlaying(false);
        goTo(i);
      }),
    );
    demo.addEventListener("keydown", (e) => {
      const move = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
      if (!move) return;
      e.preventDefault();
      setPlaying(false);
      goTo(shown + move);
      if (keys.includes(document.activeElement)) keys[shown].focus();
    });
    new IntersectionObserver(([entry]) => {
      const was = visible;
      visible = entry.isIntersecting;
      if (visible && !was && playing) run();
    }).observe(demo);

    draw();
    setPlaying(true);
  }
}

// Version and size of the latest release. The download link does not depend on it: if GitHub does not
// answer, the text written in the page stays.
{
  const out = document.querySelector("[data-release]");
  if (out) {
    fetch("https://api.github.com/repos/WowiLoveSchwepps/PlanetStudio/releases/latest")
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((release) => {
        const fr = document.documentElement.lang === "fr";
        const zip = release.assets.find((a) => a.name === "PlanetStudio-windows-x64.zip");
        const size = (zip.size / 1e6).toLocaleString(fr ? "fr" : "en", { maximumFractionDigits: 1 });
        out.textContent = `Version ${release.tag_name.replace(/^v/, "")} · ${size} ${fr ? "Mo" : "MB"}`;
      })
      .catch(() => {});
  }
}
