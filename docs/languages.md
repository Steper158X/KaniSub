# Adding a language to KaniSub

It takes one new file and no change to the code.

1. Copy `crates/kanisub-ui/locales/en.json` to a file named after the language code, such as `ja.json` or `pt-BR.json`
2. Translate the text after the `:` on every line. Do not change the keys before it
   - `language.name` is the name of the language in that language itself, such as `日本語`
   - `%{name}` and other words in `%{ }` are values the program fills in. They can move within the sentence, but all of them must be there, spelled the same
   - `\n` starts a new row
3. Run `cargo test -p kanisub-ui --lib`. If anything is missing or extra, the test names the key
4. Open the program. The new language is in the menu View > Language and in the preferences. Look that no text is cut off in a window of 1280 × 720

Use the same word for the same thing everywhere. If you take texts from another program, their license counts; for Aegisub it is explained in [licensing.md](licensing.md#translations).

The font of the interface is Tahoma. Letters that are not in Tahoma come from another font of Windows.
