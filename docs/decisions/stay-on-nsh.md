# Staying on nsh

- **Chosen**: go on building KaniSub on nsh 0.11.0, with the version pinned exactly.
- **Reason**: starting, typing and turning the wheel pass the limits of P-2 with 100,000 lines, everything measured is faster than Aegisub, and the same interface code runs in a browser.
- **Trade-off**: scrolling a whole page is a little over the limit of 4 ms, the edit box breaks Thai lines in the middle of syllables, and nsh is still at 0.x.
- **Not chosen**: writing a grid of our own on Direct2D, because it would be one more thing to look after and would have to be written again for the web, for time that users cannot see.
- **To change it later**: `kanisub-core` does not know nsh, so the interface layer can be replaced without touching the subtitle data.
