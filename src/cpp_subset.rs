use std::collections::HashMap;

use anyhow::{anyhow, bail, Context, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CType {
    signed: bool,
    bits: u8,
}

impl CType {
    const INT: Self = Self {
        signed: true,
        bits: 32,
    };
    const UINT: Self = Self {
        signed: false,
        bits: 32,
    };
    const ULONG: Self = Self {
        signed: false,
        bits: 64,
    };

    fn cast(self, value: CValue) -> CValue {
        let mask = if self.bits == 64 {
            u64::MAX
        } else {
            (1u64 << self.bits) - 1
        };
        CValue {
            raw: value.raw & mask,
            ty: self,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CValue {
    raw: u64,
    ty: CType,
}

impl CValue {
    fn signed(value: i64) -> Self {
        CType::INT.cast(Self {
            raw: value as u64,
            ty: CType::INT,
        })
    }

    fn unsigned(value: u64) -> Self {
        Self {
            raw: value,
            ty: CType::ULONG,
        }
    }

    fn as_i64(self) -> i64 {
        if !self.ty.signed {
            return self.raw as i64;
        }
        match self.ty.bits {
            32 => (self.raw as u32 as i32) as i64,
            _ => self.raw as i64,
        }
    }

    fn as_u64(self) -> u64 {
        if self.ty.bits == 32 {
            self.raw & 0xFFFF_FFFF
        } else {
            self.raw
        }
    }

    fn truthy(self) -> bool {
        self.as_u64() != 0
    }

    fn to_output_i64(self) -> i64 {
        if self.ty.signed {
            self.as_i64()
        } else {
            self.as_u64() as i64
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Number(u64),
    Symbol(char),
    Operator(String),
    Marker,
    Eof,
}

#[derive(Debug, Clone)]
enum Expr {
    Literal(CValue),
    Variable(String),
    Call(String),
    Unary {
        op: String,
        value: Box<Expr>,
    },
    Binary {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Cast {
        ty: CType,
        value: Box<Expr>,
    },
}

#[derive(Debug, Clone)]
enum Statement {
    Block(Vec<Statement>),
    Declaration {
        ty: CType,
        name: String,
        value: Option<Expr>,
    },
    Assignment {
        name: String,
        value: Expr,
    },
    Return(Expr),
    While {
        condition: Expr,
        body: Box<Statement>,
    },
    If {
        condition: Expr,
        then_branch: Box<Statement>,
        else_branch: Option<Box<Statement>>,
    },
    Expression(Expr),
    Marker,
    Empty,
}

#[derive(Debug, Clone)]
struct Function {
    return_type: CType,
    body: Statement,
    has_marker: bool,
}

#[derive(Debug, Clone)]
struct Program {
    globals: Vec<(CType, String, Option<Expr>)>,
    functions: HashMap<String, Function>,
}

pub fn execute(source: &str, block_id: &str) -> Result<i64> {
    let marked_source = source.replace(&format!("acc€var<{}>", block_id), "__ACC_RETURN_MARKER__;");
    let cleaned = strip_comments(&marked_source);
    let tokens = tokenize(&cleaned)?;
    let mut parser = Parser::new(tokens);
    let program = parser.parse_program()?;

    let entry = program
        .functions
        .iter()
        .find_map(|(name, function)| function.has_marker.then(|| name.clone()))
        .or_else(|| {
            program
                .functions
                .contains_key("main")
                .then(|| "main".to_string())
        })
        .ok_or_else(|| anyhow!("Nessuna funzione con acc€var<{}> e nessun main()", block_id))?;

    let mut executor = Executor::new(program)?;
    let value = executor.call_function(&entry, 0)?;
    Ok(value.to_output_i64())
}

fn strip_comments(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut output = String::with_capacity(source.len());
    let mut index = 0;
    let mut in_block = false;

    while index < bytes.len() {
        if in_block {
            if index + 1 < bytes.len() && bytes[index] == b'*' && bytes[index + 1] == b'/' {
                in_block = false;
                index += 2;
            } else {
                if bytes[index] == b'\n' {
                    output.push('\n');
                }
                index += 1;
            }
            continue;
        }

        if index + 1 < bytes.len() && bytes[index] == b'/' && bytes[index + 1] == b'/' {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if index + 1 < bytes.len() && bytes[index] == b'/' && bytes[index + 1] == b'*' {
            in_block = true;
            index += 2;
            continue;
        }

        output.push(bytes[index] as char);
        index += 1;
    }

    output
}

fn tokenize(source: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            let ident: String = chars[start..index].iter().collect();
            if ident == "__ACC_RETURN_MARKER__" {
                tokens.push(Token::Marker);
            } else {
                tokens.push(Token::Ident(ident));
            }
            continue;
        }

        if ch.is_ascii_digit() {
            let start = index;
            index += 1;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            let number: String = chars[start..index].iter().collect();
            tokens.push(Token::Number(number.parse::<u64>()?));
            continue;
        }

        if index + 1 < chars.len() {
            let pair: String = chars[index..index + 2].iter().collect();
            if matches!(pair.as_str(), "==" | "!=" | "<=" | ">=" | "&&" | "||") {
                tokens.push(Token::Operator(pair));
                index += 2;
                continue;
            }
        }

        if "+-*/%<>=!".contains(ch) {
            tokens.push(Token::Operator(ch.to_string()));
        } else if "(){};,".contains(ch) {
            tokens.push(Token::Symbol(ch));
        } else {
            bail!("Carattere C++ non supportato: {:?}", ch);
        }
        index += 1;
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn parse_program(&mut self) -> Result<Program> {
        let mut globals = Vec::new();
        let mut functions = HashMap::new();

        while !self.is_eof() {
            let ty = self.parse_type()?;
            let name = self.expect_ident()?;
            if self.consume_symbol('(') {
                self.expect_symbol(')')?;
                let body = self.parse_statement()?;
                let has_marker = statement_contains_marker(&body);
                functions.insert(
                    name,
                    Function {
                        return_type: ty,
                        body,
                        has_marker,
                    },
                );
            } else {
                let value = if self.consume_operator("=") {
                    Some(self.parse_expression(0)?)
                } else {
                    None
                };
                self.expect_symbol(';')?;
                globals.push((ty, name, value));
            }
        }

        Ok(Program { globals, functions })
    }

    fn parse_statement(&mut self) -> Result<Statement> {
        if self.consume_symbol(';') {
            return Ok(Statement::Empty);
        }
        if self.consume_symbol('{') {
            let mut statements = Vec::new();
            while !self.consume_symbol('}') {
                if self.is_eof() {
                    bail!("Blocco C++ non chiuso");
                }
                statements.push(self.parse_statement()?);
            }
            return Ok(Statement::Block(statements));
        }
        if matches!(self.peek(), Token::Marker) {
            self.position += 1;
            self.consume_symbol(';');
            return Ok(Statement::Marker);
        }
        if self.consume_ident("return") {
            let expression = self.parse_expression(0)?;
            self.expect_symbol(';')?;
            return Ok(Statement::Return(expression));
        }
        if self.consume_ident("while") {
            self.expect_symbol('(')?;
            let condition = self.parse_expression(0)?;
            self.expect_symbol(')')?;
            let body = Box::new(self.parse_statement()?);
            return Ok(Statement::While { condition, body });
        }
        if self.consume_ident("if") {
            self.expect_symbol('(')?;
            let condition = self.parse_expression(0)?;
            self.expect_symbol(')')?;
            let then_branch = Box::new(self.parse_statement()?);
            let else_branch = if self.consume_ident("else") {
                Some(Box::new(self.parse_statement()?))
            } else {
                None
            };
            return Ok(Statement::If {
                condition,
                then_branch,
                else_branch,
            });
        }
        if self.is_type_start() {
            let ty = self.parse_type()?;
            let name = self.expect_ident()?;
            let value = if self.consume_operator("=") {
                Some(self.parse_expression(0)?)
            } else {
                None
            };
            self.expect_symbol(';')?;
            return Ok(Statement::Declaration { ty, name, value });
        }

        if let Token::Ident(name) = self.peek().clone() {
            if matches!(self.peek_n(1), Token::Operator(op) if op == "=") {
                self.position += 2;
                let value = self.parse_expression(0)?;
                self.expect_symbol(';')?;
                return Ok(Statement::Assignment { name, value });
            }
        }

        let expression = self.parse_expression(0)?;
        self.expect_symbol(';')?;
        Ok(Statement::Expression(expression))
    }

    fn parse_expression(&mut self, min_precedence: u8) -> Result<Expr> {
        let mut left = self.parse_unary()?;

        loop {
            let Token::Operator(operator) = self.peek().clone() else {
                break;
            };
            let Some(precedence) = binary_precedence(&operator) else {
                break;
            };
            if precedence < min_precedence || operator == "=" {
                break;
            }
            self.position += 1;
            let right = self.parse_expression(precedence + 1)?;
            left = Expr::Binary {
                op: operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        if let Token::Operator(operator) = self.peek().clone() {
            if matches!(operator.as_str(), "-" | "+" | "!") {
                self.position += 1;
                return Ok(Expr::Unary {
                    op: operator,
                    value: Box::new(self.parse_unary()?),
                });
            }
        }

        if matches!(self.peek(), Token::Symbol('(')) {
            let checkpoint = self.position;
            self.position += 1;
            if self.is_type_start() {
                if let Ok(ty) = self.parse_type() {
                    if self.consume_symbol(')') {
                        return Ok(Expr::Cast {
                            ty,
                            value: Box::new(self.parse_unary()?),
                        });
                    }
                }
            }
            self.position = checkpoint;
        }

        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        match self.next().clone() {
            Token::Number(number) => Ok(Expr::Literal(CValue::signed(number as i64))),
            Token::Ident(name) => {
                if self.consume_symbol('(') {
                    self.expect_symbol(')')?;
                    Ok(Expr::Call(name))
                } else {
                    Ok(Expr::Variable(name))
                }
            }
            Token::Symbol('(') => {
                let value = self.parse_expression(0)?;
                self.expect_symbol(')')?;
                Ok(value)
            }
            other => bail!("Espressione C++ non valida vicino a {:?}", other),
        }
    }

    fn parse_type(&mut self) -> Result<CType> {
        if self.consume_ident("unsigned") {
            if self.consume_ident("long") {
                self.consume_ident("int");
                return Ok(CType::ULONG);
            }
            self.consume_ident("int");
            return Ok(CType::UINT);
        }
        if self.consume_ident("long") {
            self.consume_ident("int");
            return Ok(CType {
                signed: true,
                bits: 64,
            });
        }
        if self.consume_ident("int") {
            return Ok(CType::INT);
        }
        bail!("Tipo C++ non supportato vicino a {:?}", self.peek())
    }

    fn is_type_start(&self) -> bool {
        matches!(self.peek(), Token::Ident(name) if matches!(name.as_str(), "int" | "long" | "unsigned"))
    }

    fn consume_ident(&mut self, expected: &str) -> bool {
        if matches!(self.peek(), Token::Ident(value) if value == expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self) -> Result<String> {
        match self.next().clone() {
            Token::Ident(value) => Ok(value),
            other => bail!("Identificatore atteso, trovato {:?}", other),
        }
    }

    fn consume_symbol(&mut self, expected: char) -> bool {
        if matches!(self.peek(), Token::Symbol(value) if *value == expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect_symbol(&mut self, expected: char) -> Result<()> {
        if self.consume_symbol(expected) {
            Ok(())
        } else {
            bail!("Simbolo {:?} atteso, trovato {:?}", expected, self.peek())
        }
    }

    fn consume_operator(&mut self, expected: &str) -> bool {
        if matches!(self.peek(), Token::Operator(value) if value == expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.position).unwrap_or(&Token::Eof)
    }

    fn peek_n(&self, offset: usize) -> &Token {
        self.tokens
            .get(self.position + offset)
            .unwrap_or(&Token::Eof)
    }

    fn next(&mut self) -> &Token {
        let position = self.position;
        self.position += 1;
        self.tokens.get(position).unwrap_or(&Token::Eof)
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek(), Token::Eof)
    }
}

fn statement_contains_marker(statement: &Statement) -> bool {
    match statement {
        Statement::Marker => true,
        Statement::Block(items) => items.iter().any(statement_contains_marker),
        Statement::While { body, .. } => statement_contains_marker(body),
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => {
            statement_contains_marker(then_branch)
                || else_branch
                    .as_deref()
                    .map(statement_contains_marker)
                    .unwrap_or(false)
        }
        _ => false,
    }
}

fn binary_precedence(operator: &str) -> Option<u8> {
    match operator {
        "||" => Some(1),
        "&&" => Some(2),
        "==" | "!=" => Some(3),
        "<" | ">" | "<=" | ">=" => Some(4),
        "+" | "-" => Some(5),
        "*" | "/" | "%" => Some(6),
        _ => None,
    }
}

struct Executor {
    globals: HashMap<String, CValue>,
    functions: HashMap<String, Function>,
}

#[derive(Debug)]
enum Flow {
    Continue,
    Return(CValue),
}

impl Executor {
    fn new(program: Program) -> Result<Self> {
        let mut executor = Self {
            globals: HashMap::new(),
            functions: program.functions,
        };
        let mut locals = HashMap::new();
        for (ty, name, expression) in program.globals {
            let value = match expression {
                Some(expression) => executor.eval_expr(&expression, &mut locals, 0)?,
                None => CValue::signed(0),
            };
            executor.globals.insert(name, ty.cast(value));
        }
        Ok(executor)
    }

    fn call_function(&mut self, name: &str, depth: usize) -> Result<CValue> {
        if depth > 64 {
            bail!("Limite di chiamate funzione superato");
        }
        let function = self
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| anyhow!("Funzione C++ non trovata: {}", name))?;
        let mut locals = HashMap::new();
        match self.exec_statement(&function.body, &mut locals, depth + 1)? {
            Flow::Return(value) => Ok(function.return_type.cast(value)),
            Flow::Continue => Ok(function.return_type.cast(CValue::signed(0))),
        }
    }

    fn exec_statement(
        &mut self,
        statement: &Statement,
        locals: &mut HashMap<String, CValue>,
        depth: usize,
    ) -> Result<Flow> {
        match statement {
            Statement::Block(statements) => {
                for statement in statements {
                    if let Flow::Return(value) = self.exec_statement(statement, locals, depth)? {
                        return Ok(Flow::Return(value));
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::Declaration { ty, name, value } => {
                let value = match value {
                    Some(expression) => self.eval_expr(expression, locals, depth)?,
                    None => CValue::signed(0),
                };
                locals.insert(name.clone(), ty.cast(value));
                Ok(Flow::Continue)
            }
            Statement::Assignment { name, value } => {
                let value = self.eval_expr(value, locals, depth)?;
                if let Some(current) = locals.get_mut(name) {
                    *current = current.ty.cast(value);
                } else if let Some(current) = self.globals.get_mut(name) {
                    *current = current.ty.cast(value);
                } else {
                    bail!("Variabile C++ non dichiarata: {}", name);
                }
                Ok(Flow::Continue)
            }
            Statement::Return(expression) => {
                Ok(Flow::Return(self.eval_expr(expression, locals, depth)?))
            }
            Statement::While { condition, body } => {
                for _ in 0..100_000 {
                    if !self.eval_expr(condition, locals, depth)?.truthy() {
                        return Ok(Flow::Continue);
                    }
                    if let Flow::Return(value) = self.exec_statement(body, locals, depth)? {
                        return Ok(Flow::Return(value));
                    }
                }
                bail!("Ciclo while oltre il limite di sicurezza")
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                if self.eval_expr(condition, locals, depth)?.truthy() {
                    self.exec_statement(then_branch, locals, depth)
                } else if let Some(else_branch) = else_branch {
                    self.exec_statement(else_branch, locals, depth)
                } else {
                    Ok(Flow::Continue)
                }
            }
            Statement::Expression(expression) => {
                self.eval_expr(expression, locals, depth)?;
                Ok(Flow::Continue)
            }
            Statement::Marker | Statement::Empty => Ok(Flow::Continue),
        }
    }

    fn eval_expr(
        &mut self,
        expression: &Expr,
        locals: &mut HashMap<String, CValue>,
        depth: usize,
    ) -> Result<CValue> {
        match expression {
            Expr::Literal(value) => Ok(*value),
            Expr::Variable(name) => locals
                .get(name)
                .copied()
                .or_else(|| self.globals.get(name).copied())
                .ok_or_else(|| anyhow!("Variabile C++ non trovata: {}", name)),
            Expr::Call(name) => self.call_function(name, depth + 1),
            Expr::Unary { op, value } => {
                let value = self.eval_expr(value, locals, depth)?;
                match op.as_str() {
                    "+" => Ok(value),
                    "-" => Ok(CValue::signed(value.as_i64().wrapping_neg())),
                    "!" => Ok(CValue::signed((!value.truthy()) as i64)),
                    _ => bail!("Operatore unario non supportato: {}", op),
                }
            }
            Expr::Cast { ty, value } => {
                let value = self.eval_expr(value, locals, depth)?;
                Ok(ty.cast(value))
            }
            Expr::Binary { op, left, right } => {
                if op == "&&" {
                    let left = self.eval_expr(left, locals, depth)?;
                    if !left.truthy() {
                        return Ok(CValue::signed(0));
                    }
                    return Ok(CValue::signed(
                        self.eval_expr(right, locals, depth)?.truthy() as i64,
                    ));
                }
                if op == "||" {
                    let left = self.eval_expr(left, locals, depth)?;
                    if left.truthy() {
                        return Ok(CValue::signed(1));
                    }
                    return Ok(CValue::signed(
                        self.eval_expr(right, locals, depth)?.truthy() as i64,
                    ));
                }

                let left = self.eval_expr(left, locals, depth)?;
                let right = self.eval_expr(right, locals, depth)?;
                eval_binary(op, left, right)
            }
        }
    }
}

fn eval_binary(operator: &str, left: CValue, right: CValue) -> Result<CValue> {
    let unsigned = !left.ty.signed || !right.ty.signed;
    let bits = left.ty.bits.max(right.ty.bits);
    let result_type = CType {
        signed: !unsigned,
        bits,
    };

    let comparison = |value: bool| Ok(CValue::signed(value as i64));

    if unsigned {
        let a = left.as_u64();
        let b = right.as_u64();
        let value = match operator {
            "+" => a.wrapping_add(b),
            "-" => a.wrapping_sub(b),
            "*" => a.wrapping_mul(b),
            "/" => {
                if b == 0 {
                    bail!("Divisione per zero");
                }
                a / b
            }
            "%" => {
                if b == 0 {
                    bail!("Modulo per zero");
                }
                a % b
            }
            "==" => return comparison(a == b),
            "!=" => return comparison(a != b),
            "<" => return comparison(a < b),
            ">" => return comparison(a > b),
            "<=" => return comparison(a <= b),
            ">=" => return comparison(a >= b),
            _ => bail!("Operatore non supportato: {}", operator),
        };
        Ok(result_type.cast(CValue::unsigned(value)))
    } else {
        let a = left.as_i64();
        let b = right.as_i64();
        let value = match operator {
            "+" => a.wrapping_add(b),
            "-" => a.wrapping_sub(b),
            "*" => a.wrapping_mul(b),
            "/" => {
                if b == 0 {
                    bail!("Divisione per zero");
                }
                if a == i64::MIN && b == -1 {
                    i64::MIN
                } else {
                    a / b
                }
            }
            "%" => {
                if b == 0 {
                    bail!("Modulo per zero");
                }
                if a == i64::MIN && b == -1 {
                    0
                } else {
                    a % b
                }
            }
            "==" => return comparison(a == b),
            "!=" => return comparison(a != b),
            "<" => return comparison(a < b),
            ">" => return comparison(a > b),
            "<=" => return comparison(a <= b),
            ">=" => return comparison(a >= b),
            _ => bail!("Operatore non supportato: {}", operator),
        };
        Ok(result_type.cast(CValue::signed(value)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_user_random_sample() {
        let code = r#"
unsigned long int statoCasuale = 123456789;

unsigned int mioRand() {
    statoCasuale = statoCasuale * 1103515245 + 12345;
    return (unsigned int)(statoCasuale / 65536) % 32768;
}

int generaNumero() {
    int numero = 0;
    while (numero == 0) {
        numero = (int)(mioRand() % 201) - 100;
    }
    if (numero < 0) {
        return 2; acc€var<€1>
    } else {
        int resto = mioRand() % 3;
        if (resto == 0) return 1; acc€var<€1>
        if (resto == 1) return 0; acc€var<€1>
        return -1; acc€var<€1>
    }
}
"#;
        let result = execute(code, "€1").unwrap();
        assert!(matches!(result, -1 | 0 | 1 | 2));
    }

    #[test]
    fn supports_acc_variable_substitution_after_preprocessing() {
        let code = r#"
int value() {
    return 14 + 1; acc€var<€2>
}
"#;
        assert_eq!(execute(code, "€2").unwrap(), 15);
    }
}
