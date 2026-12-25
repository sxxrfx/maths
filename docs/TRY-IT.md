# Try it

Open `dist/Maths.app` in this folder. It is separate from the old app, which goes on working and keeps its own data.

Today's page opens at the top of the screen. When you click away it closes, and then nothing of it is running. If you would rather have a square in the menu bar to click, choose Keep in the Menu Bar from the menu at the top right of the page. Your plan and record are already in it, copied on 25 December 2026. To copy them again after studying with the old app:

```sh
dist/Maths.app/Contents/Helpers/maths import ~/maths/data/maths.db --replace
```

Then press Start. Your tutor and the book open side by side, placed by the cua-driver already on this Mac. If macOS has not allowed cua-driver to move windows, they open where they last were. Press Finish when you are done.

The same from the command line, in this folder:

```sh
alias maths="$PWD/dist/Maths.app/Contents/Helpers/maths"
maths            # what is next
maths help       # everything else
```

If `dist/` is missing, `app/build.sh` makes it. To leave no trace, close it, delete `dist/Maths.app` and move `~/Library/Application Support/Maths` to the Trash.
