use crate::error::{QError, QResult};
use crate::language::ast::{Expr, UnaryOperator};
use crate::language::{apply, builtins, ops};
use crate::language::{
    lexer::{Lexer, Token},
    parser::Parser,
};
use crate::types::column::Column;
use crate::types::value::{Value, MAX_LOGICAL_ITEMS};
use std::collections::HashMap;

pub struct Interpreter {
    variables: HashMap<String, Value>,
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            variables: HashMap::new(),
        }
    }

    /// Lex, parse and evaluate one line. `None` means there is nothing to print: the line had no
    /// tokens (blank or comment-only), or it ran and ended in `;` or in an assignment (`x:5`).
    pub fn eval_line(&mut self, input: &str) -> QResult<Option<Value>> {
        let tokens = Lexer::new(input).tokenize()?;
        if tokens == [Token::Eof] {
            return Ok(None);
        }
        let ast = Parser::new(tokens).parse()?;
        let silent = prints_nothing(&ast);
        let value = self.evaluate(ast)?;
        Ok((!silent).then_some(value))
    }

    /// Bind `name` to `value`, as `name:value` would.
    pub fn set(&mut self, name: &str, value: Value) {
        self.variables.insert(name.to_string(), value);
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.variables.get(name)
    }

    pub fn evaluate(&mut self, expr: Expr) -> QResult<Value> {
        self.eval(&expr)
    }

    /// Evaluate without consuming the tree, so one AST can be run again.
    pub fn eval(&mut self, expr: &Expr) -> QResult<Value> {
        match expr {
            Expr::Lit(value) => Ok(value.clone()),
            Expr::Symbol(name) => match self.variables.get(name) {
                Some(value) => Ok(value.clone()),
                // ponytail: no function values yet, so a bare builtin cannot be returned
                None if builtins::lookup(name).is_some() => {
                    Err(QError::Nyi(format!("{name} as a value")))
                }
                None => Err(QError::Undefined(name.clone())),
            },
            Expr::Apply { func, args } => self.evaluate_apply(func, args),
            Expr::BinaryOp {
                left,
                operator,
                right,
            } => {
                // q evaluates right to left, including side effects.
                let right_val = self.eval(right)?;
                let left_val = self.eval(left)?;
                ops::dyad(*operator, &left_val, &right_val)
            }
            Expr::UnaryOp { operator, operand } => {
                let val = self.eval(operand)?;
                match operator {
                    UnaryOperator::Negate => ops::monad_neg(&val),
                }
            }
            Expr::Sequence { statements, .. } => {
                // only the last value survives; the others are dropped at once, so a discarded
                // `v` does not hold a second reference that `v[0]:x` would copy the vector for
                let Some((last, rest)) = statements.split_last() else {
                    return Ok(Value::List(Default::default()));
                };
                for statement in rest {
                    self.eval(statement)?;
                }
                self.eval(last)
            }
            Expr::List(items) => {
                // right to left, like every other construct; stops at the first item that takes
                // the list past the size cap rather than building them all and checking at the end
                let mut vals = Vec::with_capacity(items.len());
                let mut total = 0u64;
                for item in items.iter().rev() {
                    let v = self.eval(item)?;
                    total = total.saturating_add(v.logical_size());
                    if total > MAX_LOGICAL_ITEMS as u64 {
                        return Err(QError::Limit(format!(
                            "value larger than {MAX_LOGICAL_ITEMS} items"
                        )));
                    }
                    vals.push(v);
                }
                vals.reverse();
                Value::list_checked(vals)
            }
            Expr::Assignment { name, value } => {
                let val = self.eval(value)?;
                self.variables.insert(name.clone(), val.clone());
                Ok(val)
            }
            Expr::IndexAssignment { name, index, value } => {
                self.evaluate_index_assignment(name, index.as_deref(), value)
            }
        }
    }

    /// `name[index]:value`. Out of line like `evaluate_apply`. The value is evaluated first,
    /// then the index, as q does; only then is the name read.
    #[inline(never)]
    fn evaluate_index_assignment(
        &mut self,
        name: &str,
        index: Option<&Expr>,
        value: &Expr,
    ) -> QResult<Value> {
        let value = self.eval(value)?;
        let index = index.map(|i| self.eval(i)).transpose()?;
        // Deliberately not q, which reads an undefined name as `()` ('length): the error a read gives.
        let target = self
            .variables
            .get_mut(name)
            .ok_or_else(|| QError::Undefined(name.to_string()))?;
        // `v[]:x` assigns every item
        let index = match index {
            Some(index) => index,
            None => match target {
                Value::Atom(_) => return Err(QError::Type),
                Value::Vector(c) => til(c.len()),
                Value::List(l) => til(l.len()),
            },
        };
        apply::amend(target, &index, &value)?;
        // The statement's value is what the index now reads (duplicates: the last one won).
        apply::apply(target, &[index])
    }

    /// Kept out of line so `eval`'s own stack frame, which every nesting level pays for,
    /// does not grow with this arm's locals.
    #[inline(never)]
    fn evaluate_apply(&mut self, func: &Expr, args: &[Expr]) -> QResult<Value> {
        // Arguments right to left, then the function, so a side effect in an
        // argument happens before the function or vector is read.
        let mut vals = Vec::with_capacity(args.len());
        for arg in args.iter().rev() {
            vals.push(self.eval(arg)?);
        }
        vals.reverse();
        if let Expr::Symbol(name) = func {
            // A variable wins over a builtin of the same name.
            if !self.variables.contains_key(name) {
                return builtins::call(name, &vals);
            }
        }
        let f = self.eval(func)?;
        apply::apply(&f, &vals)
    }
}

/// `0 1 .. n-1` as a long vector.
/// q prints nothing for a line that ends in `;` or whose last statement is an assignment; the
/// assignment still has a value (`y:x:3`, `1+x:5`), it is just not echoed at the top level.
fn prints_nothing(ast: &Expr) -> bool {
    match ast {
        Expr::Sequence { statements, silent } => {
            *silent || statements.last().is_some_and(prints_nothing)
        }
        Expr::Assignment { .. } | Expr::IndexAssignment { .. } => true,
        _ => false,
    }
}

fn til(n: usize) -> Value {
    Value::Vector(std::rc::Rc::new(Column::Long((0..n as i64).collect())))
}
