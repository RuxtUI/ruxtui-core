use gpui::SharedString;

/// Steps wanted between the lowest and the highest line of the grid.
const STEPS: f64 = 4.;

/// Axis of the values, with clean numbers. It always has zero, or the sizes of the marks
/// would lie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Scale {
    /// Multiples of `step` at the ends.
    first: i64,
    last: i64,
    step: f64,
}

impl Scale {
    pub fn around(values: impl IntoIterator<Item = f64>) -> Self {
        let (min, max) = values.into_iter().fold((0f64, 0f64), |(min, max), value| {
            (min.min(value), max.max(value))
        });
        if min == max {
            return Self {
                first: 0,
                last: 1,
                step: 1.,
            };
        }
        let rough = (max - min) / STEPS;
        let power = 10f64.powf(rough.log10().floor());
        let step = [1., 2., 2.5, 5., 10.]
            .into_iter()
            .map(|factor| factor * power)
            .find(|step| *step >= rough * 0.999)
            .unwrap_or(10. * power);
        Self {
            first: (min / step).floor() as i64,
            last: (max / step).ceil() as i64,
            step,
        }
    }

    pub fn ticks(self) -> impl DoubleEndedIterator<Item = f64> {
        (self.first..=self.last).map(move |tick| tick as f64 * self.step)
    }

    /// Where a value is, from 0 at the bottom to 1 at the top.
    pub fn part(self, value: f64) -> f32 {
        let steps = (self.last - self.first) as f64;
        ((value / self.step - self.first as f64) / steps) as f32
    }
}

/// Up to two decimals, with a comma between thousands.
pub(super) fn format(value: f64) -> SharedString {
    let text = format!("{:.2}", value.abs());
    let (whole, decimals) = text.split_once('.').unwrap_or((&text, ""));
    let decimals = decimals.trim_end_matches('0');
    let mut result = String::new();
    if value < 0. && (whole != "0" || !decimals.is_empty()) {
        result.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    if !decimals.is_empty() {
        result.push('.');
        result.push_str(decimals);
    }
    result.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks(values: &[f64]) -> Vec<f64> {
        Scale::around(values.iter().copied()).ticks().collect()
    }

    #[test]
    fn the_axis_has_clean_numbers_and_zero() {
        assert_eq!(ticks(&[186., 305.]), [0., 100., 200., 300., 400.]);
        assert_eq!(ticks(&[40.]), [0., 10., 20., 30., 40.]);
        assert_eq!(ticks(&[-20., 30.]), [-20., 0., 20., 40.]);
        assert_eq!(ticks(&[-3.]), [-3., -2., -1., 0.]);
        assert_eq!(ticks(&[0.8]).len(), 5);
        assert_eq!(ticks(&[]), [0., 1.]);
    }

    #[test]
    fn places_values_between_the_ends() {
        let scale = Scale::around([-20., 30.]);
        assert_eq!(scale.part(-20.), 0.);
        assert_eq!(scale.part(10.), 0.5);
        assert_eq!(scale.part(40.), 1.);
    }

    #[test]
    fn writes_numbers_for_people() {
        for (value, expected) in [
            (0., "0"),
            (-0.001, "0"),
            (305., "305"),
            (1234567., "1,234,567"),
            (-1500.5, "-1,500.5"),
            (0.256, "0.26"),
        ] {
            assert_eq!(format(value), expected);
        }
    }
}
