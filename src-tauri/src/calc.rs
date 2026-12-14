use serde::Serialize;

use crate::tools::units;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickValue {
    pub kind: String,
    pub display: String,
    pub copy: String,
}

/// Inline calculator and unit conversion for the launcher.
/// Returns nothing when the text is not an expression.
pub fn quick_eval(input: &str) -> Option<QuickValue> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(value) = percent_of(text) {
        return Some(number_value("math", value));
    }
    if let Some(value) = unit_phrase(text) {
        return Some(value);
    }
    let mut parser = Parser {
        tokens: tokenize(text)?,
        index: 0,
    };
    let value = parser.parse_expr().ok()?;
    if parser.peek().is_some() || !value.is_finite() {
        return None;
    }
    Some(number_value("math", value))
}

fn number_value(kind: &str, value: f64) -> QuickValue {
    let display = format_number(value);
    QuickValue {
        kind: kind.into(),
        copy: display.clone(),
        display,
    }
}

fn format_number(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 && value.abs() < 1e15 {
        return format!("{}", value.round() as i64);
    }
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn percent_of(text: &str) -> Option<f64> {
    let lower = text.to_ascii_lowercase();
    let (left, right) = lower.split_once("% of ").or_else(|| lower.split_once("%of "))?;
    let percent: f64 = left.trim().parse().ok()?;
    let base: f64 = right.trim().parse().ok()?;
    if !percent.is_finite() || !base.is_finite() {
        return None;
    }
    Some(percent / 100.0 * base)
}

fn unit_phrase(text: &str) -> Option<QuickValue> {
    let lower = text.trim().to_ascii_lowercase();
    let (left, right) = [" to ", " in ", " as "]
        .iter()
        .find_map(|sep| lower.split_once(sep))?;
    let (number, from_name) = split_amount(left.trim())?;
    let from = lookup_unit(from_name)?;
    let to = lookup_unit(right.trim())?;
    if from.0 != to.0 {
        return None;
    }
    let value = units::convert(from.0, number, from.1, to.1).ok()?;
    let display = format!("{} {}", format_number(value), to.1);
    Some(QuickValue {
        kind: "unit".into(),
        copy: format_number(value),
        display,
    })
}

fn split_amount(text: &str) -> Option<(f64, &str)> {
    let text = text.trim();
    let split_at = text
        .find(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+'))?;
    let number: f64 = text[..split_at].trim().parse().ok()?;
    let unit = text[split_at..].trim();
    if unit.is_empty() || !number.is_finite() {
        return None;
    }
    Some((number, unit))
}

fn lookup_unit(name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.trim().trim_end_matches('.');
    Some(match name {
        "mm" | "millimetre" | "millimetres" | "millimeter" | "millimeters" => ("length", "mm"),
        "cm" | "centimetre" | "centimetres" | "centimeter" | "centimeters" => ("length", "cm"),
        "m" | "metre" | "metres" | "meter" | "meters" => ("length", "m"),
        "km" | "kilometre" | "kilometres" | "kilometer" | "kilometers" => ("length", "km"),
        "in" | "inch" | "inches" => ("length", "in"),
        "ft" | "foot" | "feet" => ("length", "ft"),
        "yd" | "yard" | "yards" => ("length", "yd"),
        "mi" | "mile" | "miles" => ("length", "mi"),
        "mg" | "milligram" | "milligrams" => ("mass", "mg"),
        "g" | "gram" | "grams" => ("mass", "g"),
        "kg" | "kilogram" | "kilograms" => ("mass", "kg"),
        "oz" | "ounce" | "ounces" => ("mass", "oz"),
        "lb" | "lbs" | "pound" | "pounds" => ("mass", "lb"),
        "c" | "°c" | "celsius" => ("temperature", "C"),
        "f" | "°f" | "fahrenheit" => ("temperature", "F"),
        "k" | "kelvin" => ("temperature", "K"),
        "b" | "byte" | "bytes" => ("data", "B"),
        "kb" | "kilobyte" | "kilobytes" => ("data", "KB"),
        "mb" | "megabyte" | "megabytes" => ("data", "MB"),
        "gb" | "gigabyte" | "gigabytes" => ("data", "GB"),
        "kib" | "kibibyte" | "kibibytes" => ("data", "KiB"),
        "mib" | "mebibyte" | "mebibytes" => ("data", "MiB"),
        "gib" | "gibibyte" | "gibibytes" => ("data", "GiB"),
        "ms" | "millisecond" | "milliseconds" => ("time", "ms"),
        "s" | "sec" | "second" | "seconds" => ("time", "s"),
        "min" | "mins" | "minute" | "minutes" => ("time", "min"),
        "h" | "hr" | "hour" | "hours" => ("time", "h"),
        "day" | "days" => ("time", "day"),
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Option<Vec<Tok>> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let start = index;
            index += 1;
            while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.') {
                index += 1;
            }
            let number: f64 = chars[start..index].iter().collect::<String>().parse().ok()?;
            if index < chars.len() && chars[index] == '%' {
                tokens.push(Tok::Num(number / 100.0));
                index += 1;
            } else {
                tokens.push(Tok::Num(number));
            }
            continue;
        }
        match ch {
            '+' | '-' | '*' | '/' | '^' => tokens.push(Tok::Op(ch)),
            '(' => tokens.push(Tok::LParen),
            ')' => tokens.push(Tok::RParen),
            _ => return None,
        }
        index += 1;
    }
    if tokens.is_empty() {
        None
    } else {
        Some(tokens)
    }
}

struct Parser {
    tokens: Vec<Tok>,
    index: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.index)
    }

    fn pop(&mut self) -> Option<Tok> {
        let token = self.tokens.get(self.index).cloned();
        if token.is_some() {
            self.index += 1;
        }
        token
    }

    fn parse_expr(&mut self) -> Result<f64, ()> {
        let mut value = self.parse_term()?;
        while let Some(Tok::Op('+')) | Some(Tok::Op('-')) = self.peek() {
            let op = self.pop();
            let right = self.parse_term()?;
            value = match op {
                Some(Tok::Op('+')) => value + right,
                Some(Tok::Op('-')) => value - right,
                _ => return Err(()),
            };
        }
        Ok(value)
    }

    fn parse_term(&mut self) -> Result<f64, ()> {
        let mut value = self.parse_power()?;
        while let Some(Tok::Op('*')) | Some(Tok::Op('/')) = self.peek() {
            let op = self.pop();
            let right = self.parse_power()?;
            value = match op {
                Some(Tok::Op('*')) => value * right,
                Some(Tok::Op('/')) if right != 0.0 => value / right,
                _ => return Err(()),
            };
        }
        Ok(value)
    }

    fn parse_power(&mut self) -> Result<f64, ()> {
        let mut value = self.parse_unary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.pop();
            let right = self.parse_power()?;
            value = value.powf(right);
        }
        Ok(value)
    }

    fn parse_unary(&mut self) -> Result<f64, ()> {
        if let Some(Tok::Op('-')) = self.peek() {
            self.pop();
            return Ok(-self.parse_unary()?);
        }
        if let Some(Tok::Op('+')) = self.peek() {
            self.pop();
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<f64, ()> {
        match self.pop() {
            Some(Tok::Num(value)) => Ok(value),
            Some(Tok::LParen) => {
                let value = self.parse_expr()?;
                match self.pop() {
                    Some(Tok::RParen) => Ok(value),
                    _ => Err(()),
                }
            }
            _ => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_percent_and_units() {
        let math = quick_eval("2*(3+4)").unwrap();
        assert_eq!(math.copy, "14");
        assert_eq!(quick_eval("20% of 80").unwrap().copy, "16");
        assert_eq!(quick_eval("2^3").unwrap().copy, "8");
        let miles = quick_eval("10 km to mi").unwrap();
        assert!(miles.display.contains("mi"));
        let value: f64 = miles.copy.parse().unwrap();
        assert!((value - 6.213712).abs() < 1e-4);
        assert_eq!(quick_eval("32 f to c").unwrap().copy, "0");
        assert!(quick_eval("hello").is_none());
        assert!(quick_eval("1/0").is_none());
    }
}
