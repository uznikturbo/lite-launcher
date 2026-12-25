pub fn eval(input: &str) -> Option<f64> {
    if !input.chars().any(|c| "+-*/%^".contains(c)) {
        return None;
    }

    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return None;
    }

    let mut parser = Parser { tokens, pos: 0 };
    let value = parser.parse_expr()?;
    if parser.pos == parser.tokens.len() && value.is_finite() {
        Some(value)
    } else {
        None
    }
}

pub fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-10 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.10}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Num(f64),
    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    Pow,
    LParen,
    RParen,
}

fn tokenize(s: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            c if c.is_whitespace() => i += 1,
            '+' => { tokens.push(Token::Plus); i += 1; }
            '-' => { tokens.push(Token::Minus); i += 1; }
            '*' => { tokens.push(Token::Mul); i += 1; }
            '/' => { tokens.push(Token::Div); i += 1; }
            '%' => { tokens.push(Token::Mod); i += 1; }
            '^' => { tokens.push(Token::Pow); i += 1; }
            '(' => { tokens.push(Token::LParen); i += 1; }
            ')' => { tokens.push(Token::RParen); i += 1; }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == ',') {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let num: f64 = raw.replace(',', ".").parse().ok()?;
                tokens.push(Token::Num(num));
            }
            _ => return None,
        }
    }
    Some(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.peek()?;
        self.pos += 1;
        Some(t)
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut left = self.parse_term()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => { self.next(); left += self.parse_term()?; }
                Some(Token::Minus) => { self.next(); left -= self.parse_term()?; }
                _ => break,
            }
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut left = self.parse_pow()?;
        loop {
            match self.peek() {
                Some(Token::Mul) => { self.next(); left *= self.parse_pow()?; }
                Some(Token::Div) => { 
                    self.next();
                    let r = self.parse_pow()?;
                    if r == 0.00 { return None; }
                    left /= r;
                }
                Some(Token::Mod) => {
                    self.next();
                    let r = self.parse_pow()?;
                    if r == 0.0 { return None; }
                    left %= r;
                }
                _ => break,
            }
        }
        Some(left)
    }

    fn parse_pow(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if let Some(Token::Pow) = self.peek() {
            self.next();
            let exp = self.parse_pow()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Token::Minus) => { self.next(); Some(-self.parse_unary()?) }
            Some(Token::Plus) => { self.next(); self.parse_unary() }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Num(n) => Some(n),
            Token::LParen => {
                let val = self.parse_expr()?;
                if self.next()? == Token::RParen {
                    Some(val)
                } else {
                    None
                }
            }
            _ => None
        }
    }
}

