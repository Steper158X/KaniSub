# Several files in one window

- **Chosen**: every file is a tab of the one main window. Each tab has an `Editor` of its own; what all tabs share is in `Window`, which every `Editor` has a hold of. Only the tab in view plays, decodes and draws.

## What belongs to the file and what to the window

- **An `Editor` for each tab**, and not one `Editor` that has its file swapped. Reading, saving, looking for a video and asking a question all go on after the user went elsewhere, and each holds the `Editor` it was started for. With one `Editor` every place that waits would have to look afterwards which file is on screen now, and one that is forgotten writes into the wrong file. With one for each tab it cannot come out wrong: the work ends where it began.
- **`Window`** (`src/tabs.rs`) has what there is once: the settings, the recent files, the keys, the menus, which tool is open, what was copied. `Editor` gives way to it (`Deref`), so `editor.settings` goes on working, and the definition says on which side something is.
- **What the user chose is always the window's.** `kept()` gives the same value for the same key, whichever tab asks. `once()` does that for the few other things there may be only one of: the dictionary, the texts looked for before, the stored styles. All else that an `Editor` makes is the tab's own. So a new panel gets it right without thinking of tabs: `signal()` is of the file, `kept()` is of the window.
- **The view is made anew for the tab in view.** Nothing of another tab can stay on screen, and a tab in the background costs no drawing. What only the view knows is put aside on leaving and given back on coming: the caret and what is selected in the text, how far the grid is scrolled, and what had the keyboard.
- **Tools that stay open** are the window's, and show the tab in view. **A dialog** is the tab's; while it is open no other tab can be chosen.

## Video and sound

- Going away stops playing. The decoder, the pictures, the sound output and the threads that draw the spectrum end. The tab keeps the place in the file, the times of the frames, the scenes, the zoom and the peaks of the sound.
- Coming back opens them again beside the interface, at the frame that was shown. The text can be written in before the picture is there.
- **What stays is limited.** The last picture is kept up to the size of one in 1080p, so that something is there at once on coming back. Peaks are kept up to 96 MB for all tabs in the background together, which is many hours of sound; past that those of the tab left longest ago go, and are read from the disk again. libass goes after five seconds, because the user may only have had a look at another tab.
- **A tab that is only passed through does nothing.** Its lines are measured once it was in view for a fifth of a second. With ten tabs, going through them with `Ctrl+Tab` started libass ten times before, and each step took 54 ms in place of 41.
- What was still opening is let in and laid to rest at once. What a file names is not looked for before its tab is in view: it may bring a question, and a video nobody sees.

## Handing a file over

- A file opened in Explorer or a file manager starts KaniSub. That one looks for a window of the same data folder, hands the files to it and ends without showing anything, after about 30 ms. Without files on the command line it opens a window of its own.
- **The way** is a pipe on Windows and a socket on Linux for each window, found and guarded as those for [AI programs](ai-programs.md) are: only the same user can open them. A window whose setting says "in a window of its own" has none, so nobody finds it.
- **Of several windows the one used last gets the files**: each knows when it last had the keyboard. The files are taken only when the interface says so. One that hangs for five seconds gets nothing, also not later, and the KaniSub that was started opens them itself.
- **Several files opened together** start a KaniSub each. They take turns, with a lock that the system lets go of when its holder ends, so that the first has its window before the next one looks for it. All end in one window.
- **A window takes files once it was on the screen.** One that is asked to come forward while it is still being made may never show with nsh 0.11.0; that was seen in four of six trials with five files, and in none of nine since.
- **Coming forward**: Windows lets only the program the user is with pass that on, so the one that was started allows it to the window. On Linux it hands over the token the desktop gave it (`XDG_ACTIVATION_TOKEN`). A desktop that gives none may only mark the window as wanting attention.
- **Not in the Flatpak**: each start has a sandbox of its own there, with other process numbers and other folders for sockets. A file opened in the file manager opens a window. **Not in a browser** either, which opens no files by itself.
- **A file that is open already is looked for only among the tabs of its window.** Two windows can still have the same file, as before.
- **Not the single instance of nsh**: with that there could be no second window at all, also for those who want one for each file.

## Names

- **A long name is cut before the number of the episode**, or before its last word when it has none, and the first part gives way sooner. So "[Group] A Long Series Name - 03 (1080p).ass" is `A L… 03 (1080…` in the narrowest tab. Cut at the end, all episodes looked the same. `naming::telling` finds the place, by the same rules as the name of the series for the glossary.
- **The group in front is left out** in the row, where it takes the place of the series. The tooltip, the list of all tabs and screen readers have the whole name.
- **It depends on nothing but the name itself.** Leaving out what the open files have in common shows more, but then every name changes when one more file is opened or closed.

## Unsaved work

- A tab with unsaved work asks before it closes. The window, and "Close Other Tabs", ask once and name every unsaved file, each with a tick. What is ticked is saved one after the other; if one cannot be saved, nothing closes and its tab comes into view.
- After a crash the copies of all tabs are in one question, because they were one session. Each opens in a tab.

## What it costs

20,000 lines in every tab, no video, on the computer of [performance.md](../performance.md):

| | Before tabs | One tab | Ten tabs |
|---|---:|---:|---:|
| Start until the script is seen | 338 ms | 343 ms | |
| Type a key | 3.35 ms | 3.41 ms | 3.49 ms |
| Scroll one page | 4.31 ms | 4.23 ms | 4.33 ms |
| Turn the wheel | 2.38 ms | 2.41 ms | 2.50 ms |
| Go to another tab until its first picture | | | 40.5 ms (p95 of the whole 56 ms) |

Going to a tab takes the same with 100 lines as with 20,000: it is the making of the view. Medians of 300 to 450 keys and pages, 10 starts and 120 changes of tab; one run with ten tabs.

A tab in the background takes 2 to 5 MB with a script of 350 lines, and about 37 MB with a video of 20 minutes in 1080p and its sound, most of it peaks. In view the same video takes about 200 MB.

## Not chosen

- **One `Editor`, its file swapped**: see above.
- **Keeping the views of all tabs, hidden**: coming back would be free, but every change of a setting would go through all of them, and the parts of the system that are there once (the picture, the keys) would each need to be told who may use them.
- **A second window of the same process**: the web has none, and it goes against [one window](detached-video.md).
