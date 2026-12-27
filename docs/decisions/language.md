# The language of the interface

- **Chosen**: a language is one file in `crates/kanisub-ui/locales`. The program finds the languages from the files that are there, and the name of a language is in its own file. It can be chosen in the View menu and in the preferences. "Same as the System" is the default and follows the language of Windows the moment it changes.
- **Reason**: a third language can be added without changing code ([how](../languages.md)), and translators see every text in one place.
- **Not chosen**: separate YAML files by group, as first planned in i18n.md, because a single file is easier to compare; and a table of language names in the code, because it would have to change with every new language.
- **To change it later**: the file can be split if the texts become too many to look after. The keys need not change.

## What the tests check

`tools/check.ps1` fails when

- a language misses a key, has an extra key or an empty text, or its inserted values do not match the English
- there is a key the code does not use, or the code uses a key that is not there. So always write the full key in the code and never put it together
- after switching the language with every panel, every view, every menu and every dialog open, an old text is left, whether seen or read by a screen reader (`src/language.rs`). A new dialog that is not in this test does not compile

- a text breaks the writing rules below (`src/wording.rs`). The test gives the key, the text and the rule

Error messages that come from Windows or FFmpeg are shown as they are, not translated.

## Writing rules

- **Names** in English, that is commands, menus, buttons and dialog titles, use Title Case: `Save Subtitles as…`. Small words such as `a`, `the`, `of`, `to`, `with` are in lower case unless they come first.
- **Everything else** in English, that is labels, checkboxes, choices, tooltips and messages, has a capital only on the first word and on proper names: `Show the toolbar`. If a checkbox is also a command in a menu, it has the same name as in the menu.
- **`…`** ends a command that still asks something before it acts, such as opening a dialog or choosing a file, the same in every language. Do not use `...`, and do not use it in dialog titles or in messages saying that something is going on.
- **Spelling** in English is American, by the en_US dictionary that comes with the program.
- A command has one name everywhere: menus, tooltips, the list of hotkeys and the preferences. The list of hotkeys puts the name of the menu in front when the name alone is too short: `Sort All Lines › Start Time`
- Tools keep the names subtitle makers already know, such as Timing Post-Processor.

## Words used in Thai

Aegisub's `po/th.po` was used as a source of terms. No sentences were copied. One word is used for one thing everywhere.

| English | Thai | Note |
|---|---|---|
| subtitles | ซับ | What people who make subtitles say, and shorter than "คำบรรยาย" (captions) |
| line | บรรทัด | One entry in the grid |
| row | แถว | A row of text within a line |
| too wide | ล้นภาพ | |
| audio panel | แผงเสียง | |
| commit | ยืนยัน | Not "บันทึก", which means saving the file |
| actor | ตัวละคร | As in `th.po` |
| comment | คอมเมนต์ | "ความคิดเห็น" in `th.po` suggests an opinion |
| override tag | แท็ก | |
| tab (an open file) | แท็บ | Never short for a tag: แท็ก is in a line, แท็บ is in the row of files |
| keyframe, timecode | คีย์เฟรม, ไทม์โค้ด | |
| charset | ชุดอักขระ | As in `th.po` |
| character | อักขระ | When counting. "ตัวอักษร" is for their looks and size |
| hotkey | ปุ่มลัด | As in `th.po` |
| lead-in, lead-out | เผื่อเวลาต้นบรรทัด, ท้ายบรรทัด | The English word is in brackets for people who know it |
| preferences | การตั้งค่า | As in `th.po` |
| script properties | คุณสมบัติสคริปต์ | As in `th.po` |
| proposal, take, throw away | คำแปลที่เสนอ, รับ, ทิ้ง | From an AI app. Not "ข้อเสนอ", which is an offer |
| MCP | MCP | The name of the feature everywhere |
| AI app | แอป AI | What connects through MCP. Not "โปรแกรม AI" |
| glossary | คลังศัพท์ | Not "อภิธานศัพท์", which nobody says while working |
| mark (a line that does not follow the glossary) | เตือน | |
