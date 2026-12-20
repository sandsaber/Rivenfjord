//! Iterative math expression parser.
//!
//! Ported from `util/string/expression_parser.{h,cpp}`. Produces an AST of
//! [`Node`] variants (`Number`/`Variable`/`Operator`/`Function`) from a string
//! like `"sin(x) + 2*y"`. The AST is consumed by the voxel graph compiler to
//! lower expression strings into runtime graph nodes — there is no evaluator
//! here, only parsing and constant-folding.
//!
//! The C++ implementation uses inheritance (`NumberNode : Node`, etc.); the
//! Rust port collapses all node kinds into a single [`Node`] enum with
//! `Box<Node>` children, which is more idiomatic and avoids `Box<dyn>` virtual
//! dispatch.
//!
//! Every tree the parser builds is at most [`MAX_DEPTH`] deep, and deeper text
//! is refused with [`ErrorId::TooDeep`] before a node of that depth exists:
//! the recursive walks over a tree (including drop and graph expression
//! evaluation) are bounded on whatever thread runs them. The parser and
//! constant folder use explicit stacks. Parsing checks function nesting and the
//! depth of every node made. Parentheses make no node and are limited only
//! by the range of the precedence accumulator.

/// Operator kinds. Matches `OperatorNode::Operation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
}

/// AST node. One enum covers every node kind the parser produces. The C++
/// version uses a `Node` base + four subclasses; the Rust port folds that into
/// a single enum with `Box<Node>` children (idiomatic, no vtable cost).
#[derive(Debug, Clone)]
pub enum Node {
    /// Numeric literal.
    Number(f32),
    /// Named variable reference (e.g. `x`).
    Variable(String),
    /// Binary operator. `n0 op n1`.
    Operator {
        op: Op,
        n0: Box<Node>,
        n1: Box<Node>,
    },
    /// Function call. `function_id` references the caller-supplied
    /// [`Function`] table. The parser caps arguments at 4 (matching the C++
    /// `FixedArray<UniquePtr<Node>, 4>`); callers wanting more should extend
    /// the parser.
    Function {
        function_id: u32,
        args: Vec<Box<Node>>,
    },
}

/// Built-in error categories. Matches `ExpressionParser::ErrorID`, plus
/// [`TooDeep`](ErrorId::TooDeep), which the port adds: the C++ has no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ErrorId {
    #[default]
    None,
    Invalid,
    UnexpectedEnd,
    InvalidNumber,
    InvalidToken,
    UnexpectedToken,
    UnknownFunction,
    ExpectedArgument,
    TooFewArguments,
    TooManyArguments,
    UnclosedParenthesis,
    MissingOperandArguments,
    MultipleOperands,
    /// The expression is nested deeper than [`MAX_DEPTH`], by function calls
    /// or by operators, or its parentheses are more than the precedence
    /// counter holds.
    TooDeep,
}

/// A parse error with context. Matches `ExpressionParser::Error`.
#[derive(Debug, Clone, Default)]
pub struct Error {
    pub id: ErrorId,
    /// The byte offset in the source string where the error was detected.
    pub position: usize,
    /// The offending symbol (function name, unexpected token text, etc.).
    pub symbol: String,
}

impl Error {
    fn new(id: ErrorId, position: usize) -> Self {
        Self {
            id,
            position,
            symbol: String::new(),
        }
    }

    fn with_symbol(id: ErrorId, position: usize, symbol: impl Into<String>) -> Self {
        Self {
            id,
            position,
            symbol: symbol.into(),
        }
    }
}

/// Result of [`parse`]. On success `root` is `Some`; on error `error.id != None`.
#[derive(Debug, Default)]
pub struct ParseResult {
    pub root: Option<Box<Node>>,
    pub error: Error,
}

/// Caller-supplied function callback used by the constant-folder. Matches
/// `ExpressionParser::FunctionCallback`.
pub type FunctionCallback = fn(&[f32]) -> f32;

/// A function the parser recognises. The caller registers a table of these
/// (one per graph node that can appear in an expression); the parser matches
/// by `name`, validates argument count, and stores the resolved `id` in the
/// [`Node::Function`]. The `func` pointer is only used by the constant-folder.
#[derive(Debug, Clone, Copy)]
pub struct Function {
    pub name: &'static str,
    pub argument_count: u32,
    pub id: u32,
    pub func: Option<FunctionCallback>,
}

/// Parses an expression string into an AST. The AST is constant-folded in
/// place: any subtree whose operands are all `Number` literals collapses to a
/// single `Number`. Returns a [`ParseResult`] carrying either `root` or `error`.
///
/// Matches `ExpressionParser::parse`.
pub fn parse(text: &str, functions: &[Function]) -> ParseResult {
    let mut tokenizer = Tokenizer::new(text);
    let operand = match parse_expression(&mut tokenizer, functions) {
        Ok(operand) => operand,
        Err(error) => return ParseResult { root: None, error },
    };
    ParseResult {
        root: operand.map(|parsed| precompute_constants(parsed.node, functions)),
        error: Error::default(),
    }
}

/// Returns a list of unique variable names referenced in `node`, in
/// first-occurrence order. Matches `ExpressionParser::find_variables`.
pub fn find_variables(node: &Node, variables: &mut Vec<String>) {
    match node {
        Node::Number(_) => {}
        Node::Variable(name) => {
            if !variables.iter().any(|v| v == name) {
                variables.push(name.clone());
            }
        }
        Node::Operator { n0, n1, .. } => {
            find_variables(n0, variables);
            find_variables(n1, variables);
        }
        Node::Function { args, .. } => {
            for arg in args {
                find_variables(arg, variables);
            }
        }
    }
}

/// Pretty-prints the AST for debugging. Matches `ExpressionParser::tree_to_string`.
pub fn tree_to_string(node: &Node, functions: &[Function]) -> String {
    let mut out = String::new();
    write_node(node, functions, &mut out);
    out
}

fn write_node(node: &Node, functions: &[Function], out: &mut String) {
    match node {
        Node::Number(v) => {
            use std::fmt::Write;
            let _ = write!(out, "{v}");
        }
        Node::Variable(name) => out.push_str(name),
        Node::Operator { op, n0, n1 } => {
            out.push('(');
            write_node(n0, functions, out);
            out.push(' ');
            out.push_str(op_str(*op));
            out.push(' ');
            write_node(n1, functions, out);
            out.push(')');
        }
        Node::Function { function_id, args } => {
            let name = functions
                .iter()
                .find(|f| f.id == *function_id)
                .map(|f| f.name)
                .unwrap_or("<unknown>");
            out.push_str(name);
            out.push('(');
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_node(arg, functions, out);
            }
            out.push(')');
        }
    }
}

fn op_str(op: Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Subtract => "-",
        Op::Multiply => "*",
        Op::Divide => "/",
        Op::Power => "^",
    }
}

/// Returns `true` if the two trees are structurally equal (same shape, same
/// operators, same numbers, same variable names, same function ids). Matches
/// `ExpressionParser::is_tree_equal`.
pub fn is_tree_equal(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Number(x), Node::Number(y)) => x.to_bits() == y.to_bits(),
        (Node::Variable(x), Node::Variable(y)) => x == y,
        (
            Node::Operator {
                op: op_a,
                n0: a0,
                n1: a1,
            },
            Node::Operator {
                op: op_b,
                n0: b0,
                n1: b1,
            },
        ) => op_a == op_b && is_tree_equal(a0, b0) && is_tree_equal(a1, b1),
        (
            Node::Function {
                function_id: id_a,
                args: aa,
            },
            Node::Function {
                function_id: id_b,
                args: ba,
            },
        ) => {
            id_a == id_b
                && aa.len() == ba.len()
                && aa.iter().zip(ba).all(|(x, y)| is_tree_equal(x, y))
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f32),
    Name(String),
    Plus,
    Minus,
    Divide,
    Multiply,
    ParenthesisOpen,
    ParenthesisClose,
    Power,
    Comma,
}

struct Tokenizer<'a> {
    chars: &'a [u8],
    position: usize,
    error: ErrorId,
}

impl<'a> Tokenizer<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            chars: text.as_bytes(),
            position: 0,
            error: ErrorId::None,
        }
    }

    fn position(&self) -> usize {
        self.position
    }

    fn error(&self) -> ErrorId {
        self.error
    }

    fn get_next(&mut self) -> Option<Token> {
        while self.position < self.chars.len() {
            let c = self.chars[self.position];
            match c {
                b' ' | b'\t' => {
                    self.position += 1;
                }
                b'(' => {
                    self.position += 1;
                    return Some(Token::ParenthesisOpen);
                }
                b')' => {
                    self.position += 1;
                    return Some(Token::ParenthesisClose);
                }
                b',' => {
                    self.position += 1;
                    return Some(Token::Comma);
                }
                b'+' => {
                    self.position += 1;
                    return Some(Token::Plus);
                }
                b'-' => {
                    self.position += 1;
                    return Some(Token::Minus);
                }
                b'*' => {
                    self.position += 1;
                    return Some(Token::Multiply);
                }
                b'/' => {
                    self.position += 1;
                    return Some(Token::Divide);
                }
                b'^' => {
                    self.position += 1;
                    return Some(Token::Power);
                }
                _ if is_name_starter(c) => {
                    let name = self.take_name();
                    return Some(Token::Name(name));
                }
                _ if is_digit(c) => match self.take_number() {
                    Ok(value) => return Some(Token::Number(value)),
                    Err(()) => {
                        self.error = ErrorId::InvalidNumber;
                        return None;
                    }
                },
                _ => {
                    self.error = ErrorId::InvalidToken;
                    return None;
                }
            }
        }
        None
    }

    fn take_name(&mut self) -> String {
        let start = self.position;
        while self.position < self.chars.len() && is_name_char(self.chars[self.position]) {
            self.position += 1;
        }
        // Names are ASCII-only (the C++ parser matches `[A-Za-z_]` then
        // `[A-Za-z0-9_]`); using `from_utf8` here is safe in practice.
        String::from_utf8(self.chars[start..self.position].to_vec()).unwrap_or_default()
    }

    fn take_number(&mut self) -> Result<f32, ()> {
        let start = self.position;
        while self.position < self.chars.len() && is_digit(self.chars[self.position]) {
            self.position += 1;
        }
        let int_end = self.position;
        let mut float_end = int_end;
        if float_end < self.chars.len() && self.chars[float_end] == b'.' {
            float_end += 1;
            self.position = float_end;
            while self.position < self.chars.len() && is_digit(self.chars[self.position]) {
                self.position += 1;
            }
            float_end = self.position;
        }
        let bytes = &self.chars[start..float_end];
        let text = std::str::from_utf8(bytes).map_err(|_| ())?;
        // Parse manually so the C++ behaviour (integer + decimal parts) is
        // preserved exactly: an `int_end == start` slice is an error, while
        // the standard parser would reject things like `12.` differently.
        let int_part: f32 = std::str::from_utf8(&self.chars[start..int_end])
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
            .ok_or(())?;
        let mut value = int_part;
        if float_end != int_end {
            // Decimal part after the `.`.
            let decimal_text =
                std::str::from_utf8(&self.chars[int_end + 1..float_end]).map_err(|_| ())?;
            if !decimal_text.is_empty() {
                let decimals: f32 = decimal_text.parse::<f32>().map_err(|_| ())?;
                let scale = 10f32.powi(decimal_text.len() as i32);
                value += decimals / scale;
            }
        }
        // Reject identifiers glued to numbers (`12abc`).
        if self.position < self.chars.len() && is_name_starter(self.chars[self.position]) {
            return Err(());
        }
        let _ = text;
        Ok(value)
    }
}

fn is_name_starter(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}

fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

fn is_name_char(c: u8) -> bool {
    is_name_starter(c) || is_digit(c)
}

// ---------------------------------------------------------------------------
// Parser (operator-precedence and function-call stacks)
// ---------------------------------------------------------------------------

const MAX_PRECEDENCE: i32 = 100;

/// Deepest tree the parser builds, counted in nodes along the longest path
/// from the root to a leaf: a literal or a variable is 1, so a sum of 256
/// terms and 255 nested function calls both reach it. Deeper text is refused
/// with [`ErrorId::TooDeep`]. This is what bounds every recursive walk over a
/// built tree, on any thread's stack.
pub const MAX_DEPTH: u32 = 256;

fn op_precedence(op: Op) -> i32 {
    match op {
        Op::Add | Op::Subtract => 1,
        Op::Multiply | Op::Divide => 2,
        Op::Power => 3,
    }
}

fn token_to_op(token: &Token) -> Option<Op> {
    match token {
        Token::Plus => Some(Op::Add),
        Token::Minus => Some(Op::Subtract),
        Token::Multiply => Some(Op::Multiply),
        Token::Divide => Some(Op::Divide),
        Token::Power => Some(Op::Power),
        _ => None,
    }
}

struct OpEntry {
    precedence: i32,
    op: Op,
}

/// An operand with the depth of its tree.
struct Operand {
    node: Box<Node>,
    depth: u32,
}

/// Depth of a node over children of the given depths, or [`ErrorId::TooDeep`]
/// when it would pass [`MAX_DEPTH`]. Asked before the node is made: its
/// folding and its drop recurse as deep as the tree.
fn node_depth(children: impl IntoIterator<Item = u32>) -> Result<u32, ErrorId> {
    let depth = 1 + children.into_iter().max().unwrap_or(0);
    if depth > MAX_DEPTH {
        Err(ErrorId::TooDeep)
    } else {
        Ok(depth)
    }
}

fn pop_expression_operator(
    operations_stack: &mut Vec<OpEntry>,
    operand_stack: &mut Vec<Operand>,
) -> Result<(), ErrorId> {
    // All current operators are binary: right popped first, then left, so the
    // operand order on the stack (left below right) is preserved. An operator
    // without its two operands is what a text like `x +` or `+` leaves.
    let (Some(operator), Some(right), Some(left)) = (
        operations_stack.pop(),
        operand_stack.pop(),
        operand_stack.pop(),
    ) else {
        return Err(ErrorId::MissingOperandArguments);
    };
    let depth = node_depth([left.depth, right.depth])?;
    operand_stack.push(Operand {
        node: Box::new(Node::Operator {
            op: operator.op,
            n0: left.node,
            n1: right.node,
        }),
        depth,
    });
    Ok(())
}

/// Operator and operand stacks for one expression or function argument.
#[derive(Default)]
struct ParseState {
    operators: Vec<OpEntry>,
    operands: Vec<Operand>,
    precedence_base: i32,
    has_operand: bool,
    last_was_name: bool,
}

impl ParseState {
    fn finish(mut self, position: usize) -> Result<Option<Operand>, Error> {
        if self.precedence_base != 0 {
            return Err(Error::new(ErrorId::UnclosedParenthesis, position));
        }
        while !self.operators.is_empty() {
            pop_expression_operator(&mut self.operators, &mut self.operands)
                .map_err(|id| Error::new(id, position))?;
        }
        if self.operands.len() > 1 {
            return Err(Error::new(ErrorId::MultipleOperands, position));
        }
        Ok(self.operands.pop())
    }
}

/// The interrupted expression and arguments of an open function call.
/// Keeping them on a vector avoids consuming thread stack for each call.
struct CallFrame<'a> {
    outer: ParseState,
    function: &'a Function,
    args: Vec<Operand>,
}

fn parse_expression(
    tokenizer: &mut Tokenizer,
    functions: &[Function],
) -> Result<Option<Operand>, Error> {
    let mut state = ParseState::default();
    let mut calls: Vec<CallFrame<'_>> = Vec::new();

    while let Some(token) = tokenizer.get_next() {
        let position = tokenizer.position();
        if let Some(op) = token_to_op(&token) {
            if !state.has_operand {
                return Err(Error::new(ErrorId::MissingOperandArguments, position));
            }
            let precedence = state.precedence_base + op_precedence(op);
            while state
                .operators
                .last()
                .is_some_and(|last| precedence <= last.precedence)
            {
                pop_expression_operator(&mut state.operators, &mut state.operands)
                    .map_err(|id| Error::new(id, position))?;
            }
            state.operators.push(OpEntry { precedence, op });
            state.has_operand = false;
            state.last_was_name = false;
            continue;
        }

        match token {
            Token::Number(_) | Token::Name(_) => {
                if state.has_operand {
                    return Err(Error::new(ErrorId::MultipleOperands, position));
                }
                state.last_was_name = matches!(token, Token::Name(_));
                state.operands.push(Operand {
                    node: operand_to_node(token),
                    depth: 1,
                });
                state.has_operand = true;
            }
            Token::ParenthesisOpen => {
                if state.last_was_name {
                    let Some(callee) = state.operands.pop() else {
                        return Err(Error::new(ErrorId::UnexpectedToken, position));
                    };
                    let Node::Variable(name) = *callee.node else {
                        return Err(Error::new(ErrorId::UnexpectedToken, position));
                    };
                    let function = functions.iter().find(|f| f.name == name).ok_or_else(|| {
                        Error::with_symbol(ErrorId::UnknownFunction, position, name)
                    })?;
                    if calls.len() + 1 >= MAX_DEPTH as usize {
                        return Err(Error::new(ErrorId::TooDeep, position));
                    }
                    state.has_operand = false;
                    state.last_was_name = false;
                    calls.push(CallFrame {
                        outer: std::mem::take(&mut state),
                        function,
                        args: Vec::new(),
                    });
                } else {
                    if state.has_operand {
                        return Err(Error::new(ErrorId::MultipleOperands, position));
                    }
                    state.precedence_base = state
                        .precedence_base
                        .checked_add(MAX_PRECEDENCE)
                        .ok_or_else(|| Error::new(ErrorId::TooDeep, position))?;
                }
            }
            Token::ParenthesisClose if state.precedence_base > 0 => {
                if !state.has_operand {
                    return Err(Error::new(ErrorId::MissingOperandArguments, position));
                }
                state.precedence_base -= MAX_PRECEDENCE;
                state.last_was_name = false;
            }
            Token::Comma | Token::ParenthesisClose => {
                let Some(call) = calls.last_mut() else {
                    return Err(Error::new(ErrorId::UnexpectedToken, position));
                };
                let closing = matches!(token, Token::ParenthesisClose);
                let argument_count = call.function.argument_count as usize;
                if let Some(arg) = std::mem::take(&mut state).finish(position)? {
                    call.args.push(arg);
                } else if !(closing && argument_count == 0) {
                    return Err(Error::with_symbol(
                        ErrorId::ExpectedArgument,
                        position,
                        call.function.name,
                    ));
                }
                if call.args.len() > argument_count
                    || (!closing && call.args.len() == argument_count)
                {
                    return Err(Error::with_symbol(
                        ErrorId::TooManyArguments,
                        position,
                        call.function.name,
                    ));
                }
                if closing {
                    if call.args.len() < argument_count {
                        return Err(Error::with_symbol(
                            ErrorId::TooFewArguments,
                            position,
                            call.function.name,
                        ));
                    }
                    let depth = node_depth(call.args.iter().map(|arg| arg.depth))
                        .map_err(|id| Error::new(id, position))?;
                    let Some(call) = calls.pop() else {
                        return Err(Error::new(ErrorId::UnexpectedToken, position));
                    };
                    let operand = Operand {
                        node: Box::new(Node::Function {
                            function_id: call.function.id,
                            args: call.args.into_iter().map(|arg| arg.node).collect(),
                        }),
                        depth,
                    };
                    state = call.outer;
                    state.operands.push(operand);
                    state.has_operand = true;
                    state.last_was_name = false;
                }
            }
            _ => return Err(Error::new(ErrorId::UnexpectedToken, position)),
        }
    }

    let position = tokenizer.position();
    if let Err(id) = tokenizer.error().try_into_none() {
        return Err(Error::new(id, position));
    }
    if !calls.is_empty() {
        return Err(Error::new(ErrorId::UnclosedParenthesis, position));
    }
    state.finish(position)
}

fn operand_to_node(token: Token) -> Box<Node> {
    match token {
        Token::Number(v) => Box::new(Node::Number(v)),
        Token::Name(name) => Box::new(Node::Variable(name)),
        _ => unreachable!("operand_to_node only handles Number/Name"),
    }
}

/// Constant-folds an AST in postorder, without recursion on the thread stack.
fn precompute_constants(node: Box<Node>, functions: &[Function]) -> Box<Node> {
    enum Work {
        Visit(Box<Node>),
        Operator(Op),
        Function { id: u32, arg_count: usize },
    }

    let mut work = vec![Work::Visit(node)];
    let mut values: Vec<Box<Node>> = Vec::new();
    while let Some(task) = work.pop() {
        match task {
            Work::Visit(node) => match *node {
                Node::Number(_) | Node::Variable(_) => values.push(node),
                Node::Operator { op, n0, n1 } => {
                    work.push(Work::Operator(op));
                    work.push(Work::Visit(n1));
                    work.push(Work::Visit(n0));
                }
                Node::Function { function_id, args } => {
                    work.push(Work::Function {
                        id: function_id,
                        arg_count: args.len(),
                    });
                    work.extend(args.into_iter().rev().map(Work::Visit));
                }
            },
            Work::Operator(op) => {
                let (Some(n1), Some(n0)) = (values.pop(), values.pop()) else {
                    unreachable!("both operator children have been visited");
                };
                let node = match (n0.as_ref(), n1.as_ref()) {
                    (Node::Number(a), Node::Number(b)) => Node::Number(match op {
                        Op::Add => a + b,
                        Op::Subtract => a - b,
                        Op::Multiply => a * b,
                        Op::Divide => a / b,
                        Op::Power => a.powf(*b),
                    }),
                    _ => Node::Operator { op, n0, n1 },
                };
                values.push(Box::new(node));
            }
            Work::Function { id, arg_count } => {
                let args = values.split_off(values.len() - arg_count);
                let callback = functions.iter().find(|f| f.id == id).and_then(|f| f.func);
                if let Some(callback) = callback {
                    let constants: Option<Vec<f32>> = args
                        .iter()
                        .map(|arg| match arg.as_ref() {
                            Node::Number(value) => Some(*value),
                            _ => None,
                        })
                        .collect();
                    if let Some(constants) = constants {
                        values.push(Box::new(Node::Number(callback(&constants))));
                        continue;
                    }
                }
                values.push(Box::new(Node::Function {
                    function_id: id,
                    args,
                }));
            }
        }
    }
    let Some(root) = values.pop() else {
        unreachable!("the root has been visited");
    };
    root
}

// Small helper trait to convert ErrorId into a Result-friendly type.
trait ErrorIdExt {
    fn try_into_none(self) -> std::result::Result<(), ErrorId>;
}
impl ErrorIdExt for ErrorId {
    fn try_into_none(self) -> std::result::Result<(), ErrorId> {
        if self == ErrorId::None {
            Ok(())
        } else {
            Err(self)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sin_fn(args: &[f32]) -> f32 {
        args[0].sin()
    }

    fn sample_functions() -> Vec<Function> {
        vec![Function {
            name: "sin",
            argument_count: 1,
            id: 1,
            func: Some(sin_fn),
        }]
    }

    #[test]
    fn parses_simple_arithmetic_with_variable_to_preserve_tree_shape() {
        // Use a variable so the constant-folder doesn't collapse the tree;
        // pure-literal expressions get folded (see constant_folds_*).
        let result = parse("x + 2 * 3", &[]);
        let root = result.root.unwrap();
        // Precedence: x + (2*3). The 2*3 sub-expression IS folded to 6.
        match *root {
            Node::Operator {
                op: Op::Add,
                n0,
                n1,
            } => {
                assert!(matches!(*n0, Node::Variable(_)));
                assert!(matches!(*n1, Node::Number(6.0)));
            }
            other => panic!("expected add operator, got {other:?}"),
        }
    }

    #[test]
    fn constant_folds_when_all_operands_are_literals() {
        let result = parse("1 + 2 * 3", &[]);
        assert_eq!(result.error.id, ErrorId::None);
        // 1 + 6 = 7, folded into a single Number node.
        match *result.root.unwrap() {
            Node::Number(v) => assert_eq!(v, 7.0),
            other => panic!("expected folded number, got {other:?}"),
        }
    }

    #[test]
    fn keeps_variable_subtrees_intact() {
        let result = parse("x * 2 + 1", &[]);
        match *result.root.unwrap() {
            Node::Operator { op: Op::Add, .. } => {}
            other => panic!("expected add at the root, got {other:?}"),
        }
    }

    #[test]
    fn parenthesised_subexpression_overrides_precedence() {
        let result = parse("(1 + 2) * 3", &[]);
        // 3 * 3 = 9, fully folded.
        match *result.root.unwrap() {
            Node::Number(v) => assert_eq!(v, 9.0),
            other => panic!("expected folded number, got {other:?}"),
        }
    }

    #[test]
    fn parses_function_call_with_constant_argument() {
        let result = parse("sin(0)", &sample_functions());
        // sin(0) = 0, folded via the registered callback.
        match *result.root.unwrap() {
            Node::Number(v) => assert!((v - 0.0).abs() < 1e-6),
            other => panic!("expected folded sin(0)=0, got {other:?}"),
        }
    }

    #[test]
    fn parses_function_call_with_variable_argument() {
        let result = parse("sin(x)", &sample_functions());
        match *result.root.unwrap() {
            Node::Function { function_id, args } => {
                assert_eq!(function_id, 1);
                assert_eq!(args.len(), 1);
                assert!(matches!(*args[0], Node::Variable(_)));
            }
            other => panic!("expected function node, got {other:?}"),
        }
    }

    #[test]
    fn grouping_after_an_operator_does_not_call_the_previous_variable() {
        let with_group = parse("x * (y + 3)", &[]).root.unwrap();
        let expected = parse("x * ((y + 3))", &[]).root.unwrap();
        assert!(is_tree_equal(&with_group, &expected));
        assert_eq!(tree_to_string(&with_group, &[]), "(x * (y + 3))");
    }

    #[test]
    fn malformed_operand_sequences_return_errors() {
        for text in [
            "1(2)",
            "(x)y",
            "sin(x)y",
            "sin(x)(y)",
            "x + ()",
            "x + (*y)",
            "x + (y *)",
            "sin((x, y))",
            "sin((x)",
            "+x",
            "x + + y",
        ] {
            let result = parse(text, &sample_functions());
            assert_ne!(result.error.id, ErrorId::None, "{text}");
            assert!(result.root.is_none(), "{text}");
        }
    }

    #[test]
    fn errors_on_unknown_function() {
        let result = parse("foo(x)", &[]);
        assert_eq!(result.error.id, ErrorId::UnknownFunction);
        assert_eq!(result.error.symbol, "foo");
    }

    #[test]
    fn errors_on_too_few_arguments() {
        let funcs = vec![Function {
            name: "add",
            argument_count: 2,
            id: 7,
            func: None,
        }];
        let result = parse("add(1)", &funcs);
        assert_eq!(result.error.id, ErrorId::TooFewArguments);
    }

    #[test]
    fn errors_on_unclosed_parenthesis() {
        let result = parse("(1 + 2", &[]);
        assert_eq!(result.error.id, ErrorId::UnclosedParenthesis);
    }

    #[test]
    fn errors_on_invalid_token() {
        let result = parse("1 + @", &[]);
        assert_eq!(result.error.id, ErrorId::InvalidToken);
    }

    #[test]
    fn find_variables_returns_unique_names_in_order() {
        let result = parse("a + b * a + sin(c)", &sample_functions());
        let root = result.root.unwrap();
        let mut vars = Vec::new();
        find_variables(&root, &mut vars);
        assert_eq!(
            vars,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
    }

    #[test]
    fn tree_to_string_round_trips_simple_expression() {
        let result = parse("a + b", &[]);
        let root = result.root.unwrap();
        let printed = tree_to_string(&root, &[]);
        assert!(printed.contains("a"));
        assert!(printed.contains("b"));
        assert!(printed.contains('+'));
    }

    #[test]
    fn is_tree_equal_compares_structure() {
        let a = parse("x + y", &[]).root.unwrap();
        let b = parse("x + y", &[]).root.unwrap();
        let c = parse("x * y", &[]).root.unwrap();
        assert!(is_tree_equal(&a, &b));
        assert!(!is_tree_equal(&a, &c));
    }

    #[test]
    fn decimal_numbers_parse_correctly() {
        let result = parse("1.5 + 0.5", &[]);
        // 1.5 + 0.5 = 2.0, folded.
        match *result.root.unwrap() {
            Node::Number(v) => assert!((v - 2.0).abs() < 1e-6),
            other => panic!("expected folded number, got {other:?}"),
        }
    }

    /// `terms` summands joined by `+`: `x+1+...+1`, a tree `terms` nodes deep
    /// that keeps its shape: `x` is a variable, so nothing folds.
    fn sum_chain(terms: usize) -> String {
        format!("x+{}1", "1+".repeat(terms - 2))
    }

    /// `calls` nested `sin` calls around `x`: a tree `calls + 1` nodes deep.
    fn nested_sin(calls: usize) -> String {
        format!("{}x{}", "sin(".repeat(calls), ")".repeat(calls))
    }

    /// Depth of a tree, counted over an explicit stack: the test must not be
    /// the one to overflow on a tree that should not have been built.
    fn tree_depth(root: &Node) -> u32 {
        let mut deepest = 0;
        let mut stack = vec![(root, 1)];
        while let Some((node, depth)) = stack.pop() {
            deepest = deepest.max(depth);
            match node {
                Node::Number(_) | Node::Variable(_) => {}
                Node::Operator { n0, n1, .. } => {
                    stack.push((n0.as_ref(), depth + 1));
                    stack.push((n1.as_ref(), depth + 1));
                }
                Node::Function { args, .. } => {
                    stack.extend(args.iter().map(|arg| (arg.as_ref(), depth + 1)));
                }
            }
        }
        deepest
    }

    #[test]
    fn admits_a_tree_at_the_depth_limit() {
        // 256 summands: 255 operators over a variable.
        let result = parse(&sum_chain(MAX_DEPTH as usize), &[]);
        assert_eq!(result.error.id, ErrorId::None);
        assert_eq!(tree_depth(&result.root.unwrap()), MAX_DEPTH);
        // 255 nested calls reach the same depth.
        let result = parse(&nested_sin(MAX_DEPTH as usize - 1), &sample_functions());
        assert_eq!(result.error.id, ErrorId::None);
        assert_eq!(tree_depth(&result.root.unwrap()), MAX_DEPTH);
    }

    #[test]
    fn refuses_a_tree_one_deeper_than_the_limit() {
        // The first is refused by the final drain of the operator stack, the
        // second in the loop. Before the limit the others built trees tens of
        // thousands of nodes deep.
        for text in [
            sum_chain(MAX_DEPTH as usize + 1),
            sum_chain(MAX_DEPTH as usize + 2),
            format!("x+{}", "1+".repeat(60_000)),
            format!("x+{}", "1+".repeat(100_000)),
            format!("x+{}1", "1+".repeat(300_000)),
        ] {
            let result = parse(&text, &[]);
            assert_eq!(result.error.id, ErrorId::TooDeep, "{} bytes", text.len());
            assert!(result.root.is_none());
        }
    }

    #[test]
    fn refuses_a_constant_tree_past_the_limit() {
        // Before the limit the folder recursed as deep as the text.
        for text in [format!("{}1", "1+".repeat(100_000)), "1+".repeat(100_000)] {
            let result = parse(&text, &[]);
            assert_eq!(result.error.id, ErrorId::TooDeep, "{} bytes", text.len());
            assert!(result.root.is_none());
        }
    }

    #[test]
    fn nested_function_calls_parse_and_fold_on_a_256_kib_stack() {
        std::thread::Builder::new().stack_size(256 * 1024).spawn(|| {
            let functions = sample_functions();
            let depth = MAX_DEPTH as usize - 1;
            let result = parse(&nested_sin(depth), &functions);
            assert_eq!(result.error.id, ErrorId::None);
            assert_eq!(tree_depth(&result.root.unwrap()), MAX_DEPTH);
            let text = format!("{}1{}", "sin(".repeat(depth), ")".repeat(depth));
            let result = parse(&text, &functions);
            let expected = (0..depth).fold(1.0_f32, |value, _| value.sin());
            assert!(matches!(result.root.as_deref(), Some(Node::Number(value)) if value.to_bits() == expected.to_bits()));
            let result = parse(&nested_sin(depth + 1), &functions);
            assert_eq!(result.error.id, ErrorId::TooDeep);
        }).unwrap().join().unwrap();
    }

    #[test]
    fn refuses_function_calls_nested_past_the_limit() {
        // Refused where the parser would recurse, before it does: 256 calls
        // open, and a text of 30 000 unclosed ones.
        for text in [nested_sin(MAX_DEPTH as usize), "sin(".repeat(30_000)] {
            let result = parse(&text, &sample_functions());
            assert_eq!(result.error.id, ErrorId::TooDeep, "{} bytes", text.len());
            assert!(result.root.is_none());
        }
    }

    #[test]
    fn a_function_is_as_deep_as_its_deepest_argument() {
        let functions = vec![
            Function {
                name: "sin",
                argument_count: 1,
                id: 1,
                func: Some(sin_fn),
            },
            Function {
                name: "max",
                argument_count: 2,
                id: 2,
                func: None,
            },
        ];
        let result = parse(
            &format!("max({}, x)", sum_chain(MAX_DEPTH as usize - 1)),
            &functions,
        );
        assert_eq!(result.error.id, ErrorId::None);
        assert_eq!(tree_depth(&result.root.unwrap()), MAX_DEPTH);
        // One node more under the call, in either argument, is one too many.
        for text in [
            format!("max({}, x)", sum_chain(MAX_DEPTH as usize)),
            format!("max(x, {})", sum_chain(MAX_DEPTH as usize)),
            format!("sin({})", sum_chain(MAX_DEPTH as usize)),
        ] {
            let result = parse(&text, &functions);
            assert_eq!(result.error.id, ErrorId::TooDeep);
            assert!(result.root.is_none());
        }
    }

    #[test]
    fn parentheses_are_iterative_and_their_counter_is_checked() {
        // Parentheses make no node and the parser does not recurse for them.
        let result = parse(
            &format!("{}x{}", "(".repeat(100_000), ")".repeat(100_000)),
            &[],
        );
        assert_eq!(result.error.id, ErrorId::None);
        assert_eq!(tree_depth(&result.root.unwrap()), 1);
        // The precedence accumulator is an `i32` raised by 100: the first
        // parenthesis it cannot hold is refused, where the C++ `int` wraps.
        let open_parentheses = (i32::MAX as usize / MAX_PRECEDENCE as usize) + 1;
        let result = parse(&"(".repeat(open_parentheses), &[]);
        assert_eq!(result.error.id, ErrorId::TooDeep);
        assert!(result.root.is_none());
    }

    #[test]
    fn a_leading_minus_chain_is_a_missing_operand() {
        // There is no unary minus: the second one finds no operand to pair.
        let result = parse(&format!("{} + x", "-".repeat(100_000)), &[]);
        assert_eq!(result.error.id, ErrorId::MissingOperandArguments);
        assert!(result.root.is_none());
    }
}
