# Menus and dialogs

- **Chosen**: draw the menu bar and the dialogs ourselves in the main window, and use the system's file dialogs.
- **Reason**: the system's menus do not follow the dark theme and do not exist on the web. This way it works the same everywhere, and the language changes at once.
- **Not chosen**: Win32 menus and separate dialog windows.
- **To change it later**: the menu entries are data in `menu.rs` and can be used to build the system's menus.
