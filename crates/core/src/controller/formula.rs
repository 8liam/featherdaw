//! The formula controller's expression language: a small arithmetic parser
//! that compiles to a bounded postfix program. Nothing is ever executed as
//! code; evaluation is a loop over a fixed-size stack, allocation free.
//!
//! Grammar, loosest binding first:
//!
//! ```text
//! expr    = term   (("+" | "-") term)*
//! term    = unary  (("*" | "/" | "%") unary)*
//! unary   = "-" unary | power
//! power   = atom   ("^" unary)?           right associative
//! atom    = number | name | name "(" expr ("," expr)* ")" | "(" expr ")"
//! ```
//!
//! Names are the inputs `a`, `b`, `c`, `time` (seconds), `beat` (playhead
//! beats) and the constant `pi`. Functions: sin, cos, tan, abs, sqrt, exp,
//! log, floor, ceil, frac, min, max, pow, clamp.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::{MAX_FORMULA_BYTES, MAX_FORMULA_NESTING, MAX_FORMULA_OPS, MAX_FORMULA_STACK};

/// A value a formula reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormulaVar {
    /// Input knob a.
    A,
    /// Input knob b.
    B,
    /// Input knob c.
    C,
    /// Seconds since the engine started.
    Time,
    /// Playhead position in beats.
    Beat,
}

/// A built-in function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormulaFunc {
    /// Sine of radians.
    Sin,
    /// Cosine of radians.
    Cos,
    /// Tangent of radians.
    Tan,
    /// Absolute value.
    Abs,
    /// Square root.
    Sqrt,
    /// e to the power.
    Exp,
    /// Natural logarithm.
    Log,
    /// Round down.
    Floor,
    /// Round up.
    Ceil,
    /// Fractional part, always 0.0 to 1.0.
    Frac,
    /// Smaller of two.
    Min,
    /// Larger of two.
    Max,
    /// First to the power of the second.
    Pow,
    /// First kept between the second and third.
    Clamp,
}

/// Names of the functions, as written in a formula.
const FUNCS: [(&str, FormulaFunc); 14] = [
    ("sin", FormulaFunc::Sin),
    ("cos", FormulaFunc::Cos),
    ("tan", FormulaFunc::Tan),
    ("abs", FormulaFunc::Abs),
    ("sqrt", FormulaFunc::Sqrt),
    ("exp", FormulaFunc::Exp),
    ("log", FormulaFunc::Log),
    ("floor", FormulaFunc::Floor),
    ("ceil", FormulaFunc::Ceil),
    ("frac", FormulaFunc::Frac),
    ("min", FormulaFunc::Min),
    ("max", FormulaFunc::Max),
    ("pow", FormulaFunc::Pow),
    ("clamp", FormulaFunc::Clamp),
];

/// Names of the inputs and constants.
const VARS: [(&str, FormulaVar); 5] = [
    ("a", FormulaVar::A),
    ("b", FormulaVar::B),
    ("c", FormulaVar::C),
    ("time", FormulaVar::Time),
    ("beat", FormulaVar::Beat),
];

/// Name of pi.
const PI_NAME: &str = "pi";

impl FormulaFunc {
    /// How many arguments it takes.
    pub fn arity(self) -> usize {
        match self {
            Self::Min | Self::Max | Self::Pow => 2,
            Self::Clamp => 3,
            _ => 1,
        }
    }
}

/// One step of a compiled formula.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FormulaOp {
    /// Push a number.
    Num(f64),
    /// Push an input.
    Var(FormulaVar),
    /// Negate the top.
    Neg,
    /// Add the top two.
    Add,
    /// Subtract the top from the one below.
    Sub,
    /// Multiply the top two.
    Mul,
    /// Divide the one below by the top.
    Div,
    /// Remainder of the one below by the top, never negative.
    Rem,
    /// The one below to the power of the top.
    Pow,
    /// Call a function on its arguments.
    Call(FormulaFunc),
}

/// Why a formula does not parse. Positions are byte offsets.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FormulaError {
    /// Nothing to evaluate.
    #[error("the formula is empty")]
    Empty,
    /// Longer than `MAX_FORMULA_BYTES`.
    #[error("the formula is longer than {MAX_FORMULA_BYTES} bytes")]
    TooLong,
    /// Too many operations, too deep a stack or too much nesting.
    #[error("the formula is too complex")]
    TooComplex,
    /// A character that has no meaning.
    #[error("unexpected character '{found}' at {at}")]
    UnexpectedChar {
        /// Offset.
        at: usize,
        /// The character.
        found: char,
    },
    /// A token in the wrong place, or the end too early.
    #[error("unexpected {found} at {at}")]
    Unexpected {
        /// Offset.
        at: usize,
        /// What was there.
        found: String,
    },
    /// A name that is no input, constant or function.
    #[error("unknown name '{name}' at {at}")]
    UnknownName {
        /// Offset.
        at: usize,
        /// The name.
        name: String,
    },
    /// A function called with the wrong number of arguments.
    #[error("{name} takes {expected} argument(s), got {found}")]
    Arity {
        /// The function.
        name: String,
        /// Arguments it takes.
        expected: usize,
        /// Arguments given.
        found: usize,
    },
    /// A malformed number.
    #[error("bad number at {at}")]
    BadNumber {
        /// Offset.
        at: usize,
    },
}

/// A parsed formula, ready to evaluate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Formula {
    ops: Vec<FormulaOp>,
}

/// What a formula reads when it is evaluated.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FormulaInputs {
    /// Knob a.
    pub a: f64,
    /// Knob b.
    pub b: f64,
    /// Knob c.
    pub c: f64,
    /// Seconds.
    pub time: f64,
    /// Beats.
    pub beat: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token<'a> {
    Num(f64),
    Name(&'a str),
    Op(char),
    Open,
    Close,
    Comma,
    End,
}

impl Token<'_> {
    fn describe(&self) -> String {
        match self {
            Token::Num(value) => format!("number {value}"),
            Token::Name(name) => format!("'{name}'"),
            Token::Op(op) => format!("'{op}'"),
            Token::Open => "'('".to_owned(),
            Token::Close => "')'".to_owned(),
            Token::Comma => "','".to_owned(),
            Token::End => "end of formula".to_owned(),
        }
    }
}

fn tokenize(text: &str) -> Result<Vec<(usize, Token<'_>)>, FormulaError> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        let start = at;
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        if byte.is_ascii_digit() || byte == b'.' {
            while at < bytes.len() && (bytes[at].is_ascii_digit() || bytes[at] == b'.') {
                at += 1;
            }
            if at < bytes.len() && matches!(bytes[at], b'e' | b'E') {
                let mut end = at + 1;
                if end < bytes.len() && matches!(bytes[end], b'+' | b'-') {
                    end += 1;
                }
                if end < bytes.len() && bytes[end].is_ascii_digit() {
                    at = end;
                    while at < bytes.len() && bytes[at].is_ascii_digit() {
                        at += 1;
                    }
                }
            }
            let value = text[start..at]
                .parse::<f64>()
                .map_err(|_| FormulaError::BadNumber { at: start })?;
            tokens.push((start, Token::Num(value)));
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at += 1;
            }
            tokens.push((start, Token::Name(&text[start..at])));
            continue;
        }
        let token = match byte {
            b'+' | b'-' | b'*' | b'/' | b'%' | b'^' => Token::Op(char::from(byte)),
            b'(' => Token::Open,
            b')' => Token::Close,
            b',' => Token::Comma,
            _ => {
                let found = text[start..].chars().next().unwrap_or('?');
                return Err(FormulaError::UnexpectedChar { at: start, found });
            }
        };
        tokens.push((start, token));
        at += 1;
    }
    tokens.push((text.len(), Token::End));
    Ok(tokens)
}

struct Parser<'a> {
    tokens: Vec<(usize, Token<'a>)>,
    next: usize,
    ops: Vec<FormulaOp>,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> (usize, Token<'a>) {
        self.tokens[self.next.min(self.tokens.len() - 1)]
    }

    fn bump(&mut self) -> (usize, Token<'a>) {
        let token = self.peek();
        self.next += 1;
        token
    }

    fn unexpected((at, token): (usize, Token<'_>)) -> FormulaError {
        FormulaError::Unexpected {
            at,
            found: token.describe(),
        }
    }

    fn emit(&mut self, op: FormulaOp) -> Result<(), FormulaError> {
        if self.ops.len() >= MAX_FORMULA_OPS {
            return Err(FormulaError::TooComplex);
        }
        self.ops.push(op);
        Ok(())
    }

    fn nested<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, FormulaError>,
    ) -> Result<T, FormulaError> {
        self.depth += 1;
        if self.depth > MAX_FORMULA_NESTING {
            return Err(FormulaError::TooComplex);
        }
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn expr(&mut self) -> Result<(), FormulaError> {
        self.nested(|this| {
            this.term()?;
            while let (_, Token::Op(op @ ('+' | '-'))) = this.peek() {
                this.bump();
                this.term()?;
                this.emit(if op == '+' {
                    FormulaOp::Add
                } else {
                    FormulaOp::Sub
                })?;
            }
            Ok(())
        })
    }

    fn term(&mut self) -> Result<(), FormulaError> {
        self.unary()?;
        while let (_, Token::Op(op @ ('*' | '/' | '%'))) = self.peek() {
            self.bump();
            self.unary()?;
            self.emit(match op {
                '*' => FormulaOp::Mul,
                '/' => FormulaOp::Div,
                _ => FormulaOp::Rem,
            })?;
        }
        Ok(())
    }

    fn unary(&mut self) -> Result<(), FormulaError> {
        if let (_, Token::Op('-')) = self.peek() {
            self.bump();
            return self.nested(|this| {
                this.unary()?;
                this.emit(FormulaOp::Neg)
            });
        }
        self.power()
    }

    fn power(&mut self) -> Result<(), FormulaError> {
        self.atom()?;
        if let (_, Token::Op('^')) = self.peek() {
            self.bump();
            self.nested(Self::unary)?;
            self.emit(FormulaOp::Pow)?;
        }
        Ok(())
    }

    fn atom(&mut self) -> Result<(), FormulaError> {
        let token = self.bump();
        match token.1 {
            Token::Num(value) => self.emit(FormulaOp::Num(value)),
            Token::Open => {
                self.expr()?;
                match self.bump() {
                    (_, Token::Close) => Ok(()),
                    other => Err(Self::unexpected(other)),
                }
            }
            Token::Name(name) => self.name(token.0, name),
            _ => Err(Self::unexpected(token)),
        }
    }

    fn name(&mut self, at: usize, name: &str) -> Result<(), FormulaError> {
        if let Some((_, func)) = FUNCS.iter().find(|(known, _)| *known == name) {
            match self.bump() {
                (_, Token::Open) => {}
                other => return Err(Self::unexpected(other)),
            }
            let mut found = 1;
            self.expr()?;
            while let (_, Token::Comma) = self.peek() {
                self.bump();
                self.expr()?;
                found += 1;
            }
            match self.bump() {
                (_, Token::Close) => {}
                other => return Err(Self::unexpected(other)),
            }
            if found != func.arity() {
                return Err(FormulaError::Arity {
                    name: name.to_owned(),
                    expected: func.arity(),
                    found,
                });
            }
            return self.emit(FormulaOp::Call(*func));
        }
        if name == PI_NAME {
            return self.emit(FormulaOp::Num(std::f64::consts::PI));
        }
        match VARS.iter().find(|(known, _)| *known == name) {
            Some((_, var)) => self.emit(FormulaOp::Var(*var)),
            None => Err(FormulaError::UnknownName {
                at,
                name: name.to_owned(),
            }),
        }
    }
}

/// Stack height after each op, or `None` when an op lacks operands.
fn stack_depth(ops: &[FormulaOp]) -> Option<usize> {
    let mut height = 0_usize;
    let mut deepest = 0;
    for op in ops {
        let (pops, pushes) = match op {
            FormulaOp::Num(_) | FormulaOp::Var(_) => (0, 1),
            FormulaOp::Neg => (1, 1),
            FormulaOp::Call(func) => (func.arity(), 1),
            _ => (2, 1),
        };
        height = height.checked_sub(pops)? + pushes;
        deepest = deepest.max(height);
    }
    (height == 1).then_some(deepest)
}

/// Parses a formula. See the module docs for the grammar.
pub fn parse_formula(text: &str) -> Result<Formula, FormulaError> {
    if text.len() > MAX_FORMULA_BYTES {
        return Err(FormulaError::TooLong);
    }
    if text.trim().is_empty() {
        return Err(FormulaError::Empty);
    }
    let mut parser = Parser {
        tokens: tokenize(text)?,
        next: 0,
        ops: Vec::new(),
        depth: 0,
    };
    parser.expr()?;
    match parser.bump() {
        (_, Token::End) => {}
        other => return Err(Parser::unexpected(other)),
    }
    match stack_depth(&parser.ops) {
        Some(depth) if depth <= MAX_FORMULA_STACK => Ok(Formula { ops: parser.ops }),
        _ => Err(FormulaError::TooComplex),
    }
}

fn call(func: FormulaFunc, args: &[f64]) -> f64 {
    let x = args[0];
    match func {
        FormulaFunc::Sin => x.sin(),
        FormulaFunc::Cos => x.cos(),
        FormulaFunc::Tan => x.tan(),
        FormulaFunc::Abs => x.abs(),
        FormulaFunc::Sqrt => x.sqrt(),
        FormulaFunc::Exp => x.exp(),
        FormulaFunc::Log => x.ln(),
        FormulaFunc::Floor => x.floor(),
        FormulaFunc::Ceil => x.ceil(),
        FormulaFunc::Frac => x.rem_euclid(1.0),
        FormulaFunc::Min => x.min(args[1]),
        FormulaFunc::Max => x.max(args[1]),
        FormulaFunc::Pow => x.powf(args[1]),
        FormulaFunc::Clamp => {
            let (low, high) = (args[1].min(args[2]), args[1].max(args[2]));
            x.clamp(low, high)
        }
    }
}

impl Formula {
    /// The compiled steps.
    pub fn ops(&self) -> &[FormulaOp] {
        &self.ops
    }

    /// The raw value. Not a number when the maths has none, such as 0 / 0.
    pub fn eval(&self, inputs: &FormulaInputs) -> f64 {
        eval_ops(&self.ops, inputs)
    }
}

/// Evaluates compiled steps on a fixed stack. Steps that came from
/// `parse_formula` always fit; anything else reads as 0.0.
pub fn eval_ops(ops: &[FormulaOp], inputs: &FormulaInputs) -> f64 {
    let mut stack = [0.0_f64; MAX_FORMULA_STACK];
    let mut height = 0_usize;
    for op in ops {
        let (pops, value) = match *op {
            FormulaOp::Num(value) => (0, value),
            FormulaOp::Var(var) => (
                0,
                match var {
                    FormulaVar::A => inputs.a,
                    FormulaVar::B => inputs.b,
                    FormulaVar::C => inputs.c,
                    FormulaVar::Time => inputs.time,
                    FormulaVar::Beat => inputs.beat,
                },
            ),
            FormulaOp::Neg => {
                if height < 1 {
                    return 0.0;
                }
                (1, -stack[height - 1])
            }
            FormulaOp::Call(func) => {
                let arity = func.arity();
                if height < arity {
                    return 0.0;
                }
                (arity, call(func, &stack[height - arity..height]))
            }
            binary => {
                if height < 2 {
                    return 0.0;
                }
                let (x, y) = (stack[height - 2], stack[height - 1]);
                let value = match binary {
                    FormulaOp::Add => x + y,
                    FormulaOp::Sub => x - y,
                    FormulaOp::Mul => x * y,
                    FormulaOp::Div => x / y,
                    FormulaOp::Rem => x.rem_euclid(y),
                    _ => x.powf(y),
                };
                (2, value)
            }
        };
        height -= pops;
        if height >= MAX_FORMULA_STACK {
            return 0.0;
        }
        stack[height] = value;
        height += 1;
    }
    if height == 1 { stack[0] } else { 0.0 }
}

/// A formula value as a controller output: 0.0 to 1.0, and 0.0 when it is
/// not a finite number.
pub fn formula_output(value: f64) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}
