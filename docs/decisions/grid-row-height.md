# Row height of the grid

- **Chosen**: 1.7 times the font size. That is 19 px at the default size of 11 px, and it grows with the letters.
- **Reason**: many lines fit on the screen, and the Thai tone marks of Tahoma are not cut off in real screenshots.
- **Not chosen**: at least 22 px, as first planned, because about 14 % fewer lines would be seen.
- **To change it later**: one value in `grid.rs`. It has to be checked again if the font changes.
