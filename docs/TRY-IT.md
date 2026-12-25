# Try it

Open `dist/Maths.app` in this folder. It is separate from the old app, which goes on working and keeps its own data.

A small square appears in the menu bar and its page opens. Your plan and record are already in it, copied on 25 December 2026. To copy them again after studying with the old app:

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

If `dist/` is missing, `app/build.sh` makes it. To leave no trace, quit Maths, delete `dist/Maths.app` and move `~/Library/Application Support/Maths` to the Trash.
