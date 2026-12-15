const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

// Nav border once the page scrolls.
const nav = document.getElementById("nav");
const onScroll = () => nav.classList.toggle("is-scrolled", scrollY > 8);
addEventListener("scroll", onScroll, { passive: true });
onScroll();

// Star count from GitHub; the link works without it.
fetch("https://api.github.com/repos/sxxrfx/maths")
  .then((r) => (r.ok ? r.json() : null))
  .then((repo) => {
    if (!repo || !repo.stargazers_count) return;
    const el = document.getElementById("stars");
    el.textContent = repo.stargazers_count.toLocaleString();
    el.hidden = false;
  })
  .catch(() => {});

// Fade sections in, and count the stats up, as they scroll into view.
const countUp = (el) => {
  const end = Number(el.dataset.count);
  if (reduced) return;
  const start = performance.now();
  const tick = (now) => {
    const t = Math.min(1, (now - start) / 1400);
    el.textContent = Math.round(end * (1 - Math.pow(1 - t, 3))).toLocaleString();
    if (t < 1) requestAnimationFrame(tick);
  };
  el.textContent = "0";
  requestAnimationFrame(tick);
};
const seen = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add("in");
      entry.target.querySelectorAll("[data-count]").forEach(countUp);
      seen.unobserve(entry.target);
    }
  },
  { threshold: 0.15 }
);
document.querySelectorAll(".reveal, .stats-row").forEach((el) => seen.observe(el));

// Floating glyphs follow the pointer a little.
const float = document.getElementById("float");
if (float && !reduced && matchMedia("(pointer: fine)").matches) {
  addEventListener(
    "pointermove",
    (e) => {
      float.style.setProperty("--px", `${((e.clientX / innerWidth) - 0.5) * -24}px`);
      float.style.setProperty("--py", `${((e.clientY / innerHeight) - 0.5) * -18}px`);
    },
    { passive: true }
  );
}

// Demo video: pause control, and pause while off screen.
const video = document.getElementById("demo-video");
const toggle = document.getElementById("video-toggle");
let userPaused = reduced;
if (reduced) video.removeAttribute("autoplay");
const syncToggle = () => {
  toggle.classList.toggle("paused", video.paused);
  toggle.setAttribute("aria-label", video.paused ? "Play the video" : "Pause the video");
};
toggle.addEventListener("click", () => {
  userPaused = !video.paused;
  video.paused ? video.play() : video.pause();
});
video.addEventListener("play", syncToggle);
video.addEventListener("pause", syncToggle);
new IntersectionObserver(([entry]) => {
  if (entry.isIntersecting && !userPaused) video.play().catch(() => {});
  else if (!entry.isIntersecting) video.pause();
}).observe(video);
if (reduced) video.pause();
syncToggle();

// Tour: tabs switch the screenshot and advance on their own until clicked.
const tour = document.querySelector(".tour");
const tabs = [...tour.querySelectorAll("[role=tab]")];
const img = document.getElementById("tour-img");
const caption = document.getElementById("tour-caption");
const TOUR_MS = 6000;
tour.style.setProperty("--tour-ms", `${TOUR_MS}ms`);
tabs.forEach((tab) => {
  const preload = new Image();
  preload.src = `media/shots/${tab.dataset.shot}.webp`;
});
let current = 0;
let timer = null;
const show = (i) => {
  current = (i + tabs.length) % tabs.length;
  tabs.forEach((tab, j) => tab.setAttribute("aria-selected", String(j === current)));
  const tab = tabs[current];
  img.classList.add("swap");
  setTimeout(() => {
    img.src = `media/shots/${tab.dataset.shot}.webp`;
    img.alt = `The ${tab.textContent.trim()} page of the Maths app`;
    caption.textContent = tab.dataset.caption;
    img.classList.remove("swap");
  }, 180);
};
const schedule = () => {
  clearInterval(timer);
  if (!reduced) timer = setInterval(() => show(current + 1), TOUR_MS);
};
tabs.forEach((tab, i) =>
  tab.addEventListener("click", () => {
    show(i);
    clearInterval(timer);
    tour.classList.add("paused");
  })
);
new IntersectionObserver(([entry]) => {
  if (tour.classList.contains("paused")) return;
  if (entry.isIntersecting) {
    show(current);
    schedule();
  } else clearInterval(timer);
}, { threshold: 0.3 }).observe(tour);

// Layout marquee loops seamlessly with a second copy of the cards.
const marquee = document.getElementById("marquee");
if (!reduced) {
  [...marquee.children].forEach((fig) => {
    const copy = fig.cloneNode(true);
    copy.setAttribute("aria-hidden", "true");
    marquee.appendChild(copy);
  });
}

// Dark and light comparison slider.
const compare = document.getElementById("compare");
document.getElementById("compare-range").addEventListener("input", (e) => {
  compare.style.setProperty("--pos", `${e.target.value}%`);
});

// Terminal: types real commands and prints what the CLI answers.
const SESSION = [
  ["maths today", [
    ["o", "Tuesday 2027-01-19"],
    ["o", "Week: 3h 45m of 18h 45m · 3/15 blocks · streak 22 days"],
    ["", ""],
    ["o", "  [ ] 1 study  Proofs & Logic · read 3.4 Proofs Involving Conjunctions and Biconditionals · 7 exercises open"],
    ["o", "  [ ] 2 study  Linear Algebra · read 3F Duality"],
    ["o", "  [ ] 3 tutor  Proofs & Logic · read 3.4 Proofs Involving Conjunctions and Biconditionals · 7 exercises open"],
  ]],
  ["maths unit done proofs 3.4", [["ok", "proofs 3.4 done"]]],
  ["maths log proofs 90 --block 1", [["ok", "logged 90 min of proofs on 2027-01-19"]]],
  ["maths skill set proofs induction 4", [["ok", "proofs · induction: level 4/5"]]],
  ["maths day skip 2027-01-20", [["ok", "skipped 2027-01-20"]]],
  ["maths resource list --course real-analysis", [
    ["o", "Real Analysis (real-analysis) · next"],
    ["hl", "  ! #37  Abbott, Understanding Analysis (2nd, 2015)"],
    ["o", "         the plan follows it · gentle · MIT, Stanford"],
    ["o", "    #39  Lebl, Basic Analysis I (2018)"],
    ["o", "         gentle · free online · MIT, UC Berkeley"],
  ]],
  ["maths app set layout focus", [["ok", "layout is now focus"]]],
];
const term = document.getElementById("term");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const line = (cls, text) => {
  const div = document.createElement("div");
  if (cls) div.className = cls;
  div.textContent = text || " ";
  term.appendChild(div);
  while (term.scrollHeight > term.clientHeight && term.children.length > 1) term.firstChild.remove();
  return div;
};
const promptLine = () => {
  const div = line("", "");
  div.innerHTML = '<span class="p">❯</span> <span class="cmd"></span><span class="caret"></span>';
  return div;
};
const renderStatic = () => {
  for (const [cmd, out] of SESSION.slice(0, 4)) {
    const div = promptLine();
    div.querySelector(".cmd").textContent = cmd;
    div.querySelector(".caret").remove();
    out.forEach(([cls, text]) => line(cls, text));
  }
};
let termRunning = false;
const runTerm = async () => {
  if (termRunning) return;
  termRunning = true;
  for (;;) {
    for (const [cmd, out] of SESSION) {
      const div = promptLine();
      const span = div.querySelector(".cmd");
      await sleep(700);
      for (const ch of cmd) {
        span.textContent += ch;
        await sleep(38 + Math.random() * 45);
      }
      await sleep(350);
      div.querySelector(".caret").remove();
      for (const [cls, text] of out) {
        line(cls, text);
        await sleep(60);
      }
      await sleep(1300);
    }
    line("", "");
  }
};
if (reduced) renderStatic();
else new IntersectionObserver(([entry], obs) => {
  if (entry.isIntersecting) {
    runTerm();
    obs.disconnect();
  }
}, { threshold: 0.3 }).observe(term);

// Copy buttons in the install steps.
document.querySelectorAll(".copy").forEach((btn) =>
  btn.addEventListener("click", async () => {
    const text = btn.parentElement.querySelector("code").textContent;
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = "Copied";
      btn.classList.add("done");
      setTimeout(() => {
        btn.textContent = "Copy";
        btn.classList.remove("done");
      }, 1600);
    } catch {}
  })
);
