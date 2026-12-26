# Guessing the charset

- **Chosen**: look at the BOM, then try strict UTF-8. If that fails, guess with `chardetng` and say whether the guess is sure. When it is not, return the choices with sample text. The caller keeps the original bytes, so another one can always be chosen.
- **Different from Aegisub**: UTF-16 without a BOM can be read. UTF-8 with some damaged bytes still counts as UTF-8, and the number of places and the first damaged line are given, instead of guessing another charset for the whole file. A file is not refused for being over 100 MB.
- **Reason**: a wrong guess that nobody notices, saved over the file, ruins all the subtitles. One or two Thai words are too short to guess right, so Windows-874 is among the choices every time the guess is not sure.
- **To change it later**: the rule for "sure" is in one place, the function `guesses`.
