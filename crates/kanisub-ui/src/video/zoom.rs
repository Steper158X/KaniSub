//! How large the picture is and which part of it shows. Everything here is in
//! pixels of the screen, so that at 100 % each pixel of the video is one.

/// One step of the zoom, and how far it goes, in percent.
const STEP: f64 = 12.5;
const LEAST: f64 = 12.5;
const MOST: f64 = 1000.0;

/// How the picture lies in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Zoom {
    /// In percent. `None` is as large as the panel lets it be.
    pub percent: Option<f64>,
    /// How far its middle is from the panel's.
    pub away: (f64, f64),
}

pub type Size = (f64, f64);

/// Left, top, width and height in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Zoom {
    /// How much larger than it is the `picture` shows in the `panel`.
    pub fn scale(self, picture: Size, panel: Size) -> f64 {
        match self.percent {
            Some(percent) => percent / 100.0,
            None => (panel.0 / picture.0.max(1.0)).min(panel.1 / picture.1.max(1.0)).max(0.0),
        }
    }

    pub fn area(self, picture: Size, panel: Size) -> Area {
        let scale = self.scale(picture, panel);
        let (width, height) = ((picture.0 * scale).round(), (picture.1 * scale).round());
        let place = |panel: f64, size: f64, away: f64| {
            // What is larger than the panel leaves no gap at its side.
            let most = ((size - panel) / 2.0).max(0.0);
            ((panel - size) / 2.0 + away.clamp(-most, most)).round()
        };
        Area { left: place(panel.0, width, self.away.0), top: place(panel.1, height, self.away.1), width, height }
    }

    /// Moves the picture by so much, as far as it goes.
    pub fn moved(self, by: Size, picture: Size, panel: Size) -> Self {
        let from = self.area(picture, panel);
        let away = |panel: f64, start: f64, size: f64, by: f64| {
            let most = ((size - panel) / 2.0).max(0.0);
            (start + by - (panel - size) / 2.0).clamp(-most, most)
        };
        let away = (away(panel.0, from.left, from.width, by.0), away(panel.1, from.top, from.height, by.1));
        Zoom { away, ..self }
    }

    /// Another size, with what is at `point` of the panel still there.
    pub fn at(self, percent: Option<f64>, point: Size, picture: Size, panel: Size) -> Self {
        let from = self.area(picture, panel);
        let percent = percent.map(|percent| percent.clamp(LEAST, MOST));
        let new = Zoom { percent, away: (0.0, 0.0) };
        if percent.is_none() {
            return new;
        }
        let to = new.area(picture, panel);
        let shift = |point: f64, start: f64, size: f64, new_start: f64, new_size: f64| {
            let part = (point - start) / size.max(1.0);
            point - part * new_size - new_start
        };
        let by = (
            shift(point.0, from.left, from.width, to.left, to.width),
            shift(point.1, from.top, from.height, to.top, to.height),
        );
        new.moved(by, picture, panel)
    }

    /// The size `by` steps on from this one.
    pub fn step(self, by: i32, picture: Size, panel: Size) -> f64 {
        let now = self.scale(picture, panel) * 100.0 / STEP;
        // Between two steps, the nearer one counts.
        let from = match by > 0 {
            true => (now + 0.01).floor(),
            false => (now - 0.01).ceil(),
        };
        ((from + f64::from(by)) * STEP).clamp(LEAST, MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: Size = (1920.0, 1080.0);
    const PANEL: Size = (960.0, 700.0);

    #[test]
    fn it_fits_the_panel_until_told_otherwise() {
        let area = Zoom::default().area(PICTURE, PANEL);
        assert_eq!(area, Area { left: 0.0, top: 80.0, width: 960.0, height: 540.0 });
        // A panel without room is no reason to divide by zero.
        assert_eq!(Zoom::default().area(PICTURE, (0.0, 0.0)).width, 0.0);
    }

    #[test]
    fn steps_are_multiples_of_an_eighth() {
        let fits = Zoom { percent: Some(53.0), ..Zoom::default() };
        assert_eq!(fits.step(1, PICTURE, PANEL), 62.5);
        assert_eq!(fits.step(-1, PICTURE, PANEL), 50.0);
        assert_eq!(Zoom::default().step(1, PICTURE, PANEL), 62.5);
        assert_eq!(Zoom::default().step(-1, PICTURE, PANEL), 37.5);
        assert_eq!(Zoom::default().step(-9, PICTURE, PANEL), 12.5);
        assert_eq!(Zoom::default().step(999, PICTURE, PANEL), 1000.0);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let point = (700.0, 300.0);
        let mut zoom = Zoom::default();
        let on_picture = |zoom: Zoom| {
            let area = zoom.area(PICTURE, PANEL);
            (point.0 - area.left) / area.width
        };
        let before = on_picture(zoom);
        for percent in [100.0, 200.0, 400.0] {
            zoom = zoom.at(Some(percent), point, PICTURE, PANEL);
            assert!((on_picture(zoom) - before).abs() < 0.001, "{percent}");
        }
        assert_eq!(zoom.at(None, point, PICTURE, PANEL), Zoom::default());
    }

    #[test]
    fn a_picture_leaves_no_gap() {
        let zoom = Zoom { percent: Some(100.0), ..Zoom::default() }.moved((5000.0, -5000.0), PICTURE, PANEL);
        let area = zoom.area(PICTURE, PANEL);
        assert_eq!((area.left, area.top), (0.0, 700.0 - 1080.0));
        // One that is smaller than the panel stays in its middle.
        let small = Zoom { percent: Some(25.0), ..Zoom::default() }.moved((50.0, 50.0), PICTURE, PANEL);
        assert_eq!(small.away, (0.0, 0.0));
    }
}
