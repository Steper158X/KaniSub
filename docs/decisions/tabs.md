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
- What was still opening is let in and laid to rest at once. What a file names is not looked for before its tab is in view: it may bring a question, and a video nobody sees.

## Handing a file over

- A file opened in Explorer or a file manager starts KaniSub. If the setting says tabs, that KaniSub looks for a window of the same data folder, hands the files to it and ends without showing anything. Without files on the command line it opens a window of its own.
- **Not the single instance of nsh**: with that there could be no second window at all, also for those who want one for each file.

## Not chosen

- **One `Editor`, its file swapped**: see above.
- **Keeping the views of all tabs, hidden**: coming back would be free, but every change of a setting would go through all of them, and the parts of the system that are there once (the picture, the keys) would each need to be told who may use them.
- **A second window of the same process**: the web has none, and it goes against [one window](detached-video.md).
