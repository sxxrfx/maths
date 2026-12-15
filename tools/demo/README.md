# Demo media

Everything in `site/media/` is drawn from the real app, run against a scratch store so your own data stays out of it.

1. **A scratch store.** Copy the store (or run `tools/setup.sh` with `MATHS_HOME` pointing at an empty folder), then fill it with five weeks of study:

   ```sh
   mkdir -p /tmp/demo/data
   sqlite3 ~/maths/data/maths.db ".backup /tmp/demo/data/maths.db"
   python3 tools/demo/seed.py /tmp/demo 2026-12-15 2027-01-18
   ```

   `seed.py` walks each day with `MATHS_TODAY` set, reads and finishes sections, sets and grades exercises, watches videos and logs every block, with a few skipped days.

2. **Snapshots.** The app renders any page to a 1760×1240 PNG from that store without opening a window:

   ```sh
   export MATHS_HOME=/tmp/demo MATHS_TODAY=2027-01-19
   app=tools/bar/.build/release/MathsBar
   $app --snapshot frames/s0.png
   $app --snapshot frames/calendar.png --tab calendar
   $app --snapshot frames/departments.png --tab resources --view departments --course la
   $app --snapshot shots/focus.png --layout focus
   $app --snapshot shots/light.png --light
   ```

   `render.swift` lists the frames the video needs in `pages`: the home page after 0, 1 and 2 finished blocks (`s0`, `s1`, `s2`, logged with `maths log` between snapshots), then `calendar`, `deadlines`, `courses`, `resources`, `departments` and `subject`.

3. **The video.** `render.swift` draws each frame (wallpaper, menu bar, the panel under the ring, a cursor, a terminal and captions) and writes raw frames for ffmpeg:

   ```sh
   cp tools/demo/render.swift /tmp/render/main.swift
   swiftc -O -o /tmp/render/render /tmp/render/main.swift tools/bar/Sources/MathsBar/MenuBarIcon.swift
   /tmp/render/render frames site/media/icon.png - |
     ffmpeg -f rawvideo -pix_fmt bgra -s 1920x1080 -r 30 -i - \
       -c:v libx264 -crf 20 -pix_fmt yuv420p -movflags +faststart site/media/demo.mp4
   ffmpeg -i site/media/demo.mp4 -vf "fps=12,scale=1280:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse" site/media/demo.gif
   ```

   `render frames icon.png out 4,13,30` writes single moments as PNGs to check the layout.

4. **The banner.** `banner.swift` draws the 2400×1280 image used on the GitHub profile and as the site's preview image, from the home snapshot and the app icon. Build it the same way as `render.swift`.

`site/media/hero.svg`, the animated header of the README, is hand-written SVG; the integral sign in it is the outline of the glyph the app icon uses.
