use serde::Serialize;

use crate::error::{fail, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitInfo {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitCategory {
    pub id: String,
    pub label: String,
    pub units: Vec<UnitInfo>,
}

pub fn catalog() -> Vec<UnitCategory> {
    vec![
        category(
            "length",
            "Length",
            &[
                ("mm", "Millimetres"),
                ("cm", "Centimetres"),
                ("m", "Metres"),
                ("km", "Kilometres"),
                ("in", "Inches"),
                ("ft", "Feet"),
                ("yd", "Yards"),
                ("mi", "Miles"),
            ],
        ),
        category(
            "mass",
            "Mass",
            &[
                ("mg", "Milligrams"),
                ("g", "Grams"),
                ("kg", "Kilograms"),
                ("oz", "Ounces"),
                ("lb", "Pounds"),
            ],
        ),
        category(
            "temperature",
            "Temperature",
            &[("C", "Celsius"), ("F", "Fahrenheit"), ("K", "Kelvin")],
        ),
        category(
            "data",
            "Data",
            &[
                ("B", "Bytes"),
                ("KB", "Kilobytes"),
                ("MB", "Megabytes"),
                ("GB", "Gigabytes"),
                ("KiB", "Kibibytes"),
                ("MiB", "Mebibytes"),
                ("GiB", "Gibibytes"),
            ],
        ),
        category(
            "time",
            "Time",
            &[
                ("ms", "Milliseconds"),
                ("s", "Seconds"),
                ("min", "Minutes"),
                ("h", "Hours"),
                ("day", "Days"),
            ],
        ),
    ]
}

fn category(id: &str, label: &str, units: &[(&str, &str)]) -> UnitCategory {
    UnitCategory {
        id: id.into(),
        label: label.into(),
        units: units
            .iter()
            .map(|(id, label)| UnitInfo {
                id: (*id).into(),
                label: (*label).into(),
            })
            .collect(),
    }
}

pub fn convert(category: &str, value: f64, from: &str, to: &str) -> AppResult<f64> {
    if !value.is_finite() {
        return Err(fail("Enter a finite number."));
    }
    if category == "temperature" {
        let celsius = to_celsius(value, from)?;
        return from_celsius(celsius, to);
    }
    let factors = factors(category)?;
    let from_factor = factor(factors, from)?;
    let to_factor = factor(factors, to)?;
    Ok(value * from_factor / to_factor)
}

fn factor(table: &[(&str, f64)], unit: &str) -> AppResult<f64> {
    table
        .iter()
        .find(|(id, _)| *id == unit)
        .map(|(_, value)| *value)
        .ok_or_else(|| fail(format!("Unknown unit \"{unit}\".")))
}

fn factors(category: &str) -> AppResult<&'static [(&'static str, f64)]> {
    match category {
        "length" => Ok(&[
            ("mm", 0.001),
            ("cm", 0.01),
            ("m", 1.0),
            ("km", 1000.0),
            ("in", 0.0254),
            ("ft", 0.3048),
            ("yd", 0.9144),
            ("mi", 1609.344),
        ]),
        "mass" => Ok(&[
            ("mg", 0.001),
            ("g", 1.0),
            ("kg", 1000.0),
            ("oz", 28.349_523_125),
            ("lb", 453.592_37),
        ]),
        "data" => Ok(&[
            ("B", 1.0),
            ("KB", 1000.0),
            ("MB", 1_000_000.0),
            ("GB", 1_000_000_000.0),
            ("KiB", 1024.0),
            ("MiB", 1_048_576.0),
            ("GiB", 1_073_741_824.0),
        ]),
        "time" => Ok(&[
            ("ms", 0.001),
            ("s", 1.0),
            ("min", 60.0),
            ("h", 3600.0),
            ("day", 86_400.0),
        ]),
        _ => Err(fail(format!("Unknown category \"{category}\"."))),
    }
}

fn to_celsius(value: f64, unit: &str) -> AppResult<f64> {
    match unit {
        "C" => Ok(value),
        "F" => Ok((value - 32.0) * 5.0 / 9.0),
        "K" => Ok(value - 273.15),
        _ => Err(fail(format!("Unknown unit \"{unit}\"."))),
    }
}

fn from_celsius(value: f64, unit: &str) -> AppResult<f64> {
    match unit {
        "C" => Ok(value),
        "F" => Ok(value * 9.0 / 5.0 + 32.0),
        "K" => Ok(value + 273.15),
        _ => Err(fail(format!("Unknown unit \"{unit}\"."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_are_exact_for_the_common_cases() {
        assert!((convert("length", 1.0, "km", "m").unwrap() - 1000.0).abs() < 1e-9);
        assert!((convert("temperature", 32.0, "F", "C").unwrap()).abs() < 1e-9);
        assert!((convert("temperature", 0.0, "C", "K").unwrap() - 273.15).abs() < 1e-9);
        assert!((convert("data", 1.0, "MiB", "B").unwrap() - 1_048_576.0).abs() < 1e-6);
        assert!((convert("time", 1.5, "h", "min").unwrap() - 90.0).abs() < 1e-9);
        assert!(convert("length", f64::NAN, "m", "cm").is_err());
    }
}
