# Dictionaries

| File | What | From | License |
|---|---|---|---|
| `thai.fst` | 60,963 Thai words and how common each is | `words_th.txt` and `tnc_freq.txt` of [PyThaiNLP](https://github.com/PyThaiNLP/pythainlp) 5.4.1 | CC0-1.0 |
| `en_US.aff`, `en_US.dic` | American English | [LibreOffice dictionaries](https://github.com/LibreOffice/dictionaries), `en/` | like BSD, see `README_en_US.txt` |

To build `thai.fst` again:

    cargo run --release -p kanisub-core --example thai_dictionary words_th.txt tnc_freq.txt crates/kanisub-core/data/thai.fst

To see how often the speller is wrong about texts, a sentence a row:

    cargo run --release -p kanisub-core --example thai_quality sentences.txt
