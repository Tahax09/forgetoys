// SPDX-License-Identifier: MIT
//! Command Palette calculator: a bounded recursive-descent parser over a fixed grammar.
//! Nothing is evaluated as code; only numbers, operators, parentheses, the constants `pi`
//! and `e`, and a closed list of functions are accepted.
//!
//! Grammar (precedence low → high): `+ -`, `* / %`, unary `+ -`, `^` (right-associative),
//! function call / parentheses / number. Upstream PowerToys Run's calculator (Mages-based)
//! accepts a much larger language; this subset covers everyday arithmetic deterministically.

use serde::Serialize;

pub const INPUT_LIMIT: usize = 256;
const DEPTH_LIMIT: usize = 32;
const TOKEN_LIMIT: usize = 128;

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum CalcError {
    TooLong,
    Syntax,
    TooDeep,
    DivisionByZero,
    Domain,
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Ident(usize, usize),
    Op(char),
    Open,
    Close,
    Comma,
}

fn tokenize(input: &str) -> Result<Vec<Token>, CalcError> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if input[i..].starts_with('×') {
            i += '×'.len_utf8();
            tokens.push(Token::Op('*'));
            continue;
        }
        let c = bytes[i] as char;
        if !bytes[i].is_ascii() {
            return Err(CalcError::Syntax);
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let token = if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            // Optional exponent: 1e3, 2.5E-4.
            if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                let mark = i;
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                if i < bytes.len() && bytes[i].is_ascii_digit() {
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = mark;
                }
            }
            let text: String = input[start..i].chars().filter(|c| *c != '_').collect();
            let value: f64 = text.parse().map_err(|_| CalcError::Syntax)?;
            Token::Number(value)
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            Token::Ident(start, i)
        } else {
            i += 1;
            match c {
                '+' | '-' | '*' | '/' | '%' | '^' => Token::Op(c),
                '(' => Token::Open,
                ')' => Token::Close,
                ',' => Token::Comma,
                _ => return Err(CalcError::Syntax),
            }
        };
        tokens.push(token);
        if tokens.len() > TOKEN_LIMIT {
            return Err(CalcError::TooLong);
        }
    }
    Ok(tokens)
}

struct Parser<'a> {
    input: &'a str,
    tokens: Vec<Token>,
    position: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.position).copied()
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.peek();
        self.position += 1;
        token
    }

    fn enter(&mut self) -> Result<(), CalcError> {
        self.depth += 1;
        if self.depth > DEPTH_LIMIT {
            Err(CalcError::TooDeep)
        } else {
            Ok(())
        }
    }

    fn expression(&mut self) -> Result<f64, CalcError> {
        self.enter()?;
        let mut value = self.term()?;
        while let Some(Token::Op(op @ ('+' | '-'))) = self.peek() {
            self.position += 1;
            let right = self.term()?;
            value = if op == '+' {
                value + right
            } else {
                value - right
            };
        }
        self.depth -= 1;
        Ok(value)
    }

    fn term(&mut self) -> Result<f64, CalcError> {
        let mut value = self.unary()?;
        while let Some(Token::Op(op @ ('*' | '/' | '%'))) = self.peek() {
            self.position += 1;
            let right = self.unary()?;
            if (op == '/' || op == '%') && right == 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            value = match op {
                '*' => value * right,
                '/' => value / right,
                _ => value % right,
            };
        }
        Ok(value)
    }

    fn unary(&mut self) -> Result<f64, CalcError> {
        match self.peek() {
            Some(Token::Op('-')) => {
                self.position += 1;
                self.enter()?;
                let value = -self.unary()?;
                self.depth -= 1;
                Ok(value)
            }
            Some(Token::Op('+')) => {
                self.position += 1;
                self.enter()?;
                let value = self.unary()?;
                self.depth -= 1;
                Ok(value)
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<f64, CalcError> {
        let base = self.primary()?;
        if let Some(Token::Op('^')) = self.peek() {
            self.position += 1;
            self.enter()?;
            // Right-associative and binds tighter than unary minus on its left: -2^2 = -4.
            let exponent = self.unary()?;
            self.depth -= 1;
            return Ok(base.powf(exponent));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<f64, CalcError> {
        match self.next() {
            Some(Token::Number(value)) => Ok(value),
            Some(Token::Open) => {
                let value = self.expression()?;
                match self.next() {
                    Some(Token::Close) => Ok(value),
                    _ => Err(CalcError::Syntax),
                }
            }
            Some(Token::Ident(start, end)) => {
                let name = self.input[start..end].to_ascii_lowercase();
                match name.as_str() {
                    "pi" => return Ok(std::f64::consts::PI),
                    "e" => return Ok(std::f64::consts::E),
                    _ => {}
                }
                if self.next() != Some(Token::Open) {
                    return Err(CalcError::Syntax);
                }
                let mut args = vec![self.expression()?];
                while self.peek() == Some(Token::Comma) {
                    self.position += 1;
                    args.push(self.expression()?);
                    if args.len() > 8 {
                        return Err(CalcError::Syntax);
                    }
                }
                if self.next() != Some(Token::Close) {
                    return Err(CalcError::Syntax);
                }
                function(&name, &args)
            }
            _ => Err(CalcError::Syntax),
        }
    }
}

fn function(name: &str, args: &[f64]) -> Result<f64, CalcError> {
    let one = |f: fn(f64) -> f64| match args {
        [x] => Ok(f(*x)),
        _ => Err(CalcError::Syntax),
    };
    match name {
        "sqrt" => match args {
            [x] if *x < 0.0 => Err(CalcError::Domain),
            _ => one(f64::sqrt),
        },
        "abs" => one(f64::abs),
        "round" => one(f64::round),
        "floor" => one(f64::floor),
        "ceil" => one(f64::ceil),
        "ln" | "log" | "log10" | "log2" => match args {
            [x] if *x <= 0.0 => Err(CalcError::Domain),
            _ => one(match name {
                "ln" => f64::ln,
                "log2" => f64::log2,
                _ => f64::log10,
            }),
        },
        "sin" => one(f64::sin),
        "cos" => one(f64::cos),
        "tan" => one(f64::tan),
        "min" if !args.is_empty() => Ok(args.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" if !args.is_empty() => Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        _ => Err(CalcError::Syntax),
    }
}

/// Evaluates an arithmetic expression. A leading `=` is allowed.
pub fn evaluate(input: &str) -> Result<f64, CalcError> {
    if input.len() > INPUT_LIMIT {
        return Err(CalcError::TooLong);
    }
    let text = input.trim().strip_prefix('=').unwrap_or(input.trim());
    let tokens = tokenize(text)?;
    if tokens.is_empty() {
        return Err(CalcError::Syntax);
    }
    let mut parser = Parser {
        input: text,
        tokens,
        position: 0,
        depth: 0,
    };
    let value = parser.expression()?;
    if parser.position != parser.tokens.len() {
        return Err(CalcError::Syntax);
    }
    if value.is_nan() {
        return Err(CalcError::Domain);
    }
    if !value.is_finite() {
        return Err(CalcError::Overflow);
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}

/// True when the text looks like arithmetic rather than a name ("2+2", "=pi", "sqrt(2)").
pub fn looks_like_math(input: &str) -> bool {
    let text = input.trim();
    if text.starts_with('=') {
        return true;
    }
    let has_digit = text.chars().any(|c| c.is_ascii_digit());
    let has_operator = text
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '(' | '×'));
    has_digit && has_operator && evaluate(text).is_ok()
}

/// Formats with up to 12 significant digits, no exponent for ordinary magnitudes.
pub fn format(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return if value.is_nan() {
            "NaN".into()
        } else if value == 0.0 {
            "0".into()
        } else {
            value.to_string()
        };
    }
    let magnitude = value.abs();
    if magnitude != 0.0 && !(1e-6..1e15).contains(&magnitude) {
        return format!("{value:.6e}");
    }
    let digits = (12 - magnitude.log10().floor() as i32 - 1).clamp(0, 15) as usize;
    let mut text = format!("{value:.digits$}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".into();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(s: &str) -> String {
        format(evaluate(s).unwrap())
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(eval("1 + 2 * 3"), "7");
        assert_eq!(eval("(1 + 2) * 3"), "9");
        assert_eq!(eval("2 ^ 3 ^ 2"), "512");
        assert_eq!(eval("-2 ^ 2"), "-4");
        assert_eq!(eval("2 ^ -1"), "0.5");
        assert_eq!(eval("10 % 4"), "2");
        assert_eq!(eval("=7 / 2"), "3.5");
        assert_eq!(eval("0.1 + 0.2"), "0.3");
        assert_eq!(eval("1_000 * 3"), "3000");
        assert_eq!(eval("1e3 + 2.5E-1"), "1000.25");
        assert_eq!(eval("3 × 4"), "12");
        assert_eq!(eval("--3"), "3");
    }

    #[test]
    fn functions_and_constants() {
        assert_eq!(eval("sqrt(16)"), "4");
        assert_eq!(eval("round(pi * 100) / 100"), "3.14");
        assert_eq!(eval("max(1, 7, 3)"), "7");
        assert_eq!(eval("log(1000)"), "3");
        assert_eq!(eval("ln(e)"), "1");
        assert_eq!(eval("abs(-2.5)"), "2.5");
        assert_eq!(eval("cos(0)"), "1");
        assert_eq!(eval("SQRT(4)"), "2");
    }

    #[test]
    fn errors_are_explicit_and_nothing_executes() {
        use CalcError::*;
        for (input, error) in [
            ("1 / 0", DivisionByZero),
            ("5 % 0", DivisionByZero),
            ("sqrt(-1)", Domain),
            ("ln(0)", Domain),
            ("10 ^ 400", Overflow),
            ("1 +", Syntax),
            ("(1 + 2", Syntax),
            ("1 2", Syntax),
            ("system(1)", Syntax),
            ("open(\"/etc\")", Syntax),
            ("x", Syntax),
            ("", Syntax),
            ("1..2", Syntax),
            ("sqrt 4", Syntax),
            ("max()", Syntax),
        ] {
            assert_eq!(evaluate(input), Err(error), "{input}");
        }
        assert_eq!(evaluate(&"1+".repeat(200)), Err(TooLong));
        assert_eq!(
            evaluate(&format!("{}1{}", "(".repeat(40), ")".repeat(40))),
            Err(TooDeep)
        );
        assert_eq!(evaluate(&"-".repeat(40)), Err(TooDeep));
    }

    #[test]
    fn math_detection() {
        assert!(looks_like_math("2+2"));
        assert!(looks_like_math("=pi"));
        assert!(looks_like_math("sqrt(2)"));
        assert!(!looks_like_math("Safari"));
        assert!(!looks_like_math("2048"));
        assert!(!looks_like_math("x-ray 2"));
    }

    #[test]
    fn formatting() {
        assert_eq!(format(1.0 / 3.0), "0.333333333333");
        assert_eq!(format(123456789.123), "123456789.123");
        assert_eq!(format(1e20), "1.000000e20");
        assert_eq!(format(-0.0), "0");
    }

    #[test]
    fn property_total_on_random_input() {
        let mut rng = crate::Rng::new(0xCA1C);
        const POOL: &[char] = &[
            '1', '2', '0', '.', '+', '-', '*', '/', '%', '^', '(', ')', ' ', 'e', 'p', 'i', 's',
            'q', 'r', 't', ',', 'x', 'é',
        ];
        for _ in 0..50_000 {
            let len = rng.below(40) as usize;
            let text: String = (0..len)
                .map(|_| POOL[rng.below(POOL.len() as u64) as usize])
                .collect();
            if let Ok(value) = evaluate(&text) {
                assert!(value.is_finite(), "{text}");
            }
        }
    }
}
