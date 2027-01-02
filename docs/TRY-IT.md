# Using it, and the way back

Maths is installed in `~/Applications/Maths.app` since 27 December 2026. It opens when you log in, as the old app did, and waits as a small square in the menu bar. The `maths` command belongs to it, and the tutors read their instructions from `~/maths` as before.

Click the square to see today's page and press Start. Your tutor and the book open side by side, placed by the cua-driver already on this Mac. If macOS has not allowed cua-driver to move windows, they open where they last were. Press Finish when you are done.

On study days a reminder at 08:30 names the next section. macOS asks once whether Maths may send it. If you allow it later, it is set at the next start or at midnight.

```sh
maths            # what is next
maths help       # everything else
maths login off  # do not open it when you log in
```

## The way back

The old app, its settings, its command and a copy of its record are in `~/maths-old-2026-12-26`. The old record itself never left `~/maths/data/maths.db`. These commands bring the old app back as it was that day:

```sh
old=~/maths-old-2026-12-26
maths login off; maths setting remind off; maths quit
rm ~/.cargo/bin/maths                      # only a link to the new app
cp -p "$old/maths" ~/.cargo/bin/maths
cp -Rp "$old/MathsBar.app" ~/Applications/
cp -p "$old/local.maths.bar.plist" ~/Library/LaunchAgents/
defaults import local.maths.bar "$old/settings.plist"
git -C ~/maths switch pre-v2/2026-12-25
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.maths.bar.plist
```

What you recorded in the new app stays in `~/Library/Application Support/Maths`. The old app does not know of it.

And to the new one again:

```sh
launchctl bootout gui/$(id -u)/local.maths.bar
rm ~/Library/LaunchAgents/local.maths.bar.plist
rm -r ~/Applications/MathsBar.app          # the backup folder has it
ln -sf ~/Applications/Maths.app/Contents/Helpers/maths ~/.cargo/bin/maths
git -C ~/maths switch in-use
maths login on; maths setting remind 08:30; maths app
```

## A newer build

`app/build.sh` makes `dist/Maths.app`. Keep the app and the record as they are, then put the new one in place:

```sh
old=~/maths-old-$(date +%F); mkdir "$old"
maths quit
cp -Rp ~/Applications/Maths.app "$old/"
cp -p ~/Library/Application\ Support/Maths/maths.record "$old/"
ditto dist/Maths.app ~/Applications/Maths.app
maths app
```

## The way back from 2 January 2027

The covers, the calendar and a page for everything came that day. `~/maths-old-2027-01-02` has the app and the record from before. Nothing recorded was changed: covers, the length of each video and the page numbers of one book were added where there were none. The app from before reads that record too, so going back needs only the app:

```sh
maths quit
ditto ~/maths-old-2027-01-02/Maths.app ~/Applications/Maths.app
maths app
```

To have the record of that day as well, which loses what was recorded since, copy `maths.record` from the same folder to `~/Library/Application Support/Maths` before `maths app`.
