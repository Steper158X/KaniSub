# Row height of the grid

- **Chosen**: 1.7 times the font size. That is 19 px at the default size of 11 px, and it grows with the letters.
- **Reason**: as dense as Aegisub, and the Thai tone marks of Tahoma are not cut off in real screenshots.
- **Not chosen**: the minimum of 22 px that [ux.md](../aegisub/ux.md) recommends, because about 14 % fewer lines would be seen.
- **To change it later**: one value in `grid.rs`. It has to be checked again if the font changes.
