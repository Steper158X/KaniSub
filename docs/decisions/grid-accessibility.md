# The grid and screen readers

- **Chosen**: the grid is one control that tells the current line. It does not expose every cell.
- **Reason**: when any program is listening to UI Automation, telling it that every cell changed took 61 % of the time of scrolling one page (from 12.5 down to 4.8 ms).
- **Trade-off**: a screen reader cannot read cell by cell.
- **Not chosen**: always exposing every cell.
- **To change it later**: add the option "Detailed grid for screen readers", without hiding rows.
