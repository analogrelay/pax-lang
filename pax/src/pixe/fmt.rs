//! PIXe text formatter — renders a `PixeModule` as human-readable text.
//!
//! The text format uses:
//! - `%N:type = operation operands` for typed SSA instructions
//! - `[export] fun name[@id](params) -> ret_type [lifetimes]:` for function signatures
//! - `at LINE:COL` for source location annotations
//! - Instruction indexes restart at `%0` per function

use std::fmt::Write;

use crate::monovec::Id;
use crate::sources::{Sources, Span};

use super::{BorrowKind, Func, Inst, PixeModule, Type};

/// Formats a PIXe module as human-readable text for debugging and snapshot testing.
pub struct PixeFmt<'a> {
    module: &'a PixeModule,
    sources: &'a Sources,
    output: String,
}

impl<'a> PixeFmt<'a> {
    /// Creates a new formatter for the given PIXe module.
    pub fn new(module: &'a PixeModule, sources: &'a Sources) -> Self {
        Self {
            module,
            sources,
            output: String::new(),
        }
    }

    /// Formats the entire PIXe module and returns the text output.
    pub fn format(mut self) -> String {
        for (func_id, func) in self.module.functions.iter() {
            if func_id.index() > 0 {
                self.output.push('\n');
            }
            self.fmt_func(func_id, func);
        }
        self.output
    }

    /// Formats a function definition including signature and body.
    fn fmt_func(&mut self, func_id: Id<Func>, func: &Func) {
        // Determine if this function is exported
        let is_exported = self.module.exports.iter().any(|(id, _)| *id == func_id);

        // Render signature
        if is_exported {
            write!(
                self.output,
                "export fun {}[@{}](",
                func.name,
                func_id.index()
            )
            .unwrap();
        } else {
            write!(self.output, "fun {}[@{}](", func.name, func_id.index()).unwrap();
        }

        // Parameters
        for (i, (name, ty)) in func.params.iter().enumerate() {
            if i > 0 {
                self.output.push_str(", ");
            }
            write!(self.output, "{}: {}", name, ty).unwrap();
        }

        write!(self.output, ") -> {}", func.ret_ty).unwrap();

        // Lifetimes
        if !func.lifetimes.is_empty() {
            self.output.push_str(" [");
            for (i, lt) in func.lifetimes.iter().enumerate() {
                if i > 0 {
                    self.output.push_str(", ");
                }
                write!(self.output, "{}", lt.0).unwrap();
            }
            self.output.push(']');
        }

        writeln!(self.output, ":").unwrap();

        // Body
        for (inst_id, inst) in func.body.iter() {
            self.fmt_inst(inst_id, inst);
        }
    }

    /// Formats a single instruction.
    fn fmt_inst(&mut self, id: Id<Inst>, inst: &Inst) {
        let loc = self.resolve_loc(inst.span());

        match inst {
            // Constants
            Inst::ConstInt { value, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = const {} at {}",
                    id.index(),
                    ty,
                    value,
                    loc
                )
                .unwrap();
            }
            Inst::ConstFloat { value, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = const {} at {}",
                    id.index(),
                    ty,
                    format_float(*value),
                    loc
                )
                .unwrap();
            }
            Inst::ConstPtr { data, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = const \"{}\" at {}",
                    id.index(),
                    ty,
                    data,
                    loc
                )
                .unwrap();
            }

            // Arithmetic
            Inst::Add { lhs, rhs, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = add %{}, %{} at {}",
                    id.index(),
                    ty,
                    lhs.index(),
                    rhs.index(),
                    loc
                )
                .unwrap();
            }
            Inst::Sub { lhs, rhs, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = sub %{}, %{} at {}",
                    id.index(),
                    ty,
                    lhs.index(),
                    rhs.index(),
                    loc
                )
                .unwrap();
            }
            Inst::Mul { lhs, rhs, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = mul %{}, %{} at {}",
                    id.index(),
                    ty,
                    lhs.index(),
                    rhs.index(),
                    loc
                )
                .unwrap();
            }
            Inst::Div { lhs, rhs, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = div %{}, %{} at {}",
                    id.index(),
                    ty,
                    lhs.index(),
                    rhs.index(),
                    loc
                )
                .unwrap();
            }

            // Comparison
            Inst::CmpEq { lhs, rhs, .. } => {
                writeln!(
                    self.output,
                    "  %{}:bool = cmp.eq %{}, %{} at {}",
                    id.index(),
                    lhs.index(),
                    rhs.index(),
                    loc
                )
                .unwrap();
            }

            // Logic
            Inst::Negate { operand, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = negate %{} at {}",
                    id.index(),
                    ty,
                    operand.index(),
                    loc
                )
                .unwrap();
            }
            Inst::BoolNot { operand, .. } => {
                writeln!(
                    self.output,
                    "  %{}:bool = bool.not %{} at {}",
                    id.index(),
                    operand.index(),
                    loc
                )
                .unwrap();
            }

            // Control flow
            Inst::Call {
                callee, args, ty, ..
            } => {
                let callee_name = self.resolve_func_name(*callee);
                write!(
                    self.output,
                    "  %{}:{} = call {}[@{}](",
                    id.index(),
                    ty,
                    callee_name,
                    callee.index()
                )
                .unwrap();
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        self.output.push_str(", ");
                    }
                    write!(self.output, "%{}", arg.index()).unwrap();
                }
                writeln!(self.output, ") at {}", loc).unwrap();
            }
            Inst::Ret { value, .. } => {
                if let Some(val) = value {
                    writeln!(self.output, "  ret %{} at {}", val.index(), loc).unwrap();
                } else {
                    writeln!(self.output, "  ret at {}", loc).unwrap();
                }
            }

            // Ownership
            Inst::Move { src, ty, .. } => {
                writeln!(
                    self.output,
                    "  %{}:{} = move %{} at {}",
                    id.index(),
                    ty,
                    src.index(),
                    loc
                )
                .unwrap();
            }
            Inst::Borrow {
                src,
                kind,
                lifetime,
                ty,
                ..
            } => {
                let (kind_str, type_display) = match kind {
                    BorrowKind::Shared => {
                        ("borrow.const", format!("&const[{}] {}", lifetime.0, ty))
                    }
                    BorrowKind::Exclusive => ("borrow.mut", format!("&mut[{}] {}", lifetime.0, ty)),
                };
                writeln!(
                    self.output,
                    "  %{}:{} = {} %{} at {}",
                    id.index(),
                    type_display,
                    kind_str,
                    src.index(),
                    loc
                )
                .unwrap();
            }
            Inst::Drop { value, .. } => {
                writeln!(self.output, "  drop %{} at {}", value.index(), loc).unwrap();
            }
        }
    }

    /// Resolves a function ID to its name from the function table.
    fn resolve_func_name(&self, id: Id<Func>) -> String {
        if let Some(func) = self.module.functions.get(id) {
            func.name.to_string()
        } else {
            format!("<unknown@{}>", id.index())
        }
    }

    /// Resolves a span to a "LINE:COL" string.
    fn resolve_loc(&self, span: Span) -> String {
        let source_file = self.sources.get(span.start.source);
        let content = source_file.content.as_str();
        let offset = span.start.offset;

        let mut line = 1;
        let mut col = 1;
        for (i, ch) in content.char_indices() {
            if i >= offset {
                break;
            }
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }

        format!("{line}:{col}")
    }
}

/// Formats a float value for display, ensuring it always has a decimal point.
fn format_float(value: f64) -> String {
    let s = value.to_string();
    if s.contains('.') {
        s
    } else {
        format!("{}.0", s)
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monovec::MonoVec;
    use crate::pixe::Lifetime;
    use crate::session::SessionContext;
    use crate::sources::{Loc, SourceId, Sources, Span};
    use crate::Symbol;
    use std::sync::Arc;

    /// Creates a Sources instance with a dummy source file.
    fn make_sources(content: &str) -> Arc<Sources> {
        let sources = Arc::new(Sources::new());
        sources.add_source("test".into(), content.into());
        sources
    }

    /// Creates a Span with the given byte offset into source 0.
    fn span_offset(offset: usize) -> Span {
        let loc = Loc {
            source: SourceId::new(0),
            offset,
        };
        Span::new(loc, 0)
    }

    fn with_session<F: FnOnce()>(f: F) {
        let sources = make_sources("fun main(): void {\n  let x: i32 = 42;\n}\n");
        let ctx = SessionContext::new(sources);
        ctx.enter(|_| f());
    }

    #[test]
    fn fmt_empty_module() {
        with_session(|| {
            let sources = make_sources("");
            let module = PixeModule::new();
            let output = PixeFmt::new(&module, &sources).format();
            assert_eq!(output, "");
        });
    }

    #[test]
    fn fmt_empty_exported_function() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\n");
            let mut module = PixeModule::new();

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert_eq!(output, "export fun main[@0]() -> void:\n");
        });
    }

    #[test]
    fn fmt_internal_function() {
        with_session(|| {
            let sources = make_sources("fun helper(): void {}\n");
            let mut module = PixeModule::new();

            let func = Func {
                name: Symbol::intern("helper"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: span_offset(0),
            };

            module.functions.push(func);
            // Not added to exports

            let output = PixeFmt::new(&module, &sources).format();
            assert_eq!(output, "fun helper[@0]() -> void:\n");
        });
    }

    #[test]
    fn fmt_function_with_params_and_return() {
        with_session(|| {
            let sources = make_sources("fun add(a: i32, b: i32): i32 {}\n");
            let mut module = PixeModule::new();

            let func = Func {
                name: Symbol::intern("add"),
                params: vec![
                    (Symbol::intern("a"), Type::I32),
                    (Symbol::intern("b"), Type::I32),
                ],
                ret_ty: Type::I32,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("add")));

            let output = PixeFmt::new(&module, &sources).format();
            assert_eq!(output, "export fun add[@0](a: i32, b: i32) -> i32:\n");
        });
    }

    #[test]
    fn fmt_function_with_lifetimes() {
        with_session(|| {
            let sources = make_sources("fun example(): void {}\n");
            let mut module = PixeModule::new();

            let func = Func {
                name: Symbol::intern("example"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![Lifetime(Symbol::intern("'a"))],
                body: MonoVec::new(),
                span: span_offset(0),
            };

            module.functions.push(func);

            let output = PixeFmt::new(&module, &sources).format();
            assert_eq!(output, "fun example[@0]() -> void ['a]:\n");
        });
    }

    #[test]
    fn fmt_const_int() {
        with_session(|| {
            let sources = make_sources("fun main(): void {\n  let x: i32 = 42;\n}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(34), // points to "42" in source
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%0:i32 = const 42 at 2:16"));
        });
    }

    #[test]
    fn fmt_const_string() {
        with_session(|| {
            let sources = make_sources("fun main(): void {\n  let s: *u8 = \"hello\";\n}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            body.push(Inst::ConstPtr {
                data: Symbol::intern("hello"),
                ty: Type::Ptr(Box::new(Type::U8)),
                span: span_offset(34),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%0:*u8 = const \"hello\""));
        });
    }

    #[test]
    fn fmt_arithmetic() {
        with_session(|| {
            let sources = make_sources("fun add(a: i32, b: i32): i32 { a + b }\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            let c0 = body.push(Inst::ConstInt {
                value: 0,
                ty: Type::I32,
                span: span_offset(0),
            });
            let c1 = body.push(Inst::ConstInt {
                value: 0,
                ty: Type::I32,
                span: span_offset(0),
            });
            body.push(Inst::Add {
                lhs: c0,
                rhs: c1,
                ty: Type::I32,
                span: span_offset(32),
            });

            let func = Func {
                name: Symbol::intern("add"),
                params: vec![
                    (Symbol::intern("a"), Type::I32),
                    (Symbol::intern("b"), Type::I32),
                ],
                ret_ty: Type::I32,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("add")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%2:i32 = add %0, %1"));
        });
    }

    #[test]
    fn fmt_move_instruction() {
        with_session(|| {
            let sources = make_sources("fun main(): void {\n  let x: i32 = 42;\n}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            let c0 = body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(34),
            });
            body.push(Inst::Move {
                src: c0,
                ty: Type::I32,
                span: span_offset(20),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%1:i32 = move %0"));
        });
    }

    #[test]
    fn fmt_borrow_const() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            let c0 = body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(0),
            });
            body.push(Inst::Borrow {
                src: c0,
                kind: BorrowKind::Shared,
                lifetime: Lifetime(Symbol::intern("'a")),
                ty: Type::I32,
                span: span_offset(0),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![Lifetime(Symbol::intern("'a"))],
                body,
                span: span_offset(0),
            };

            module.functions.push(func);

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%1:&const['a] i32 = borrow.const %0"));
        });
    }

    #[test]
    fn fmt_borrow_mut() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            let c0 = body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(0),
            });
            body.push(Inst::Borrow {
                src: c0,
                kind: BorrowKind::Exclusive,
                lifetime: Lifetime(Symbol::intern("'b")),
                ty: Type::I32,
                span: span_offset(0),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![Lifetime(Symbol::intern("'b"))],
                body,
                span: span_offset(0),
            };

            module.functions.push(func);

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%1:&mut['b] i32 = borrow.mut %0"));
        });
    }

    #[test]
    fn fmt_drop() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            let c0 = body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(0),
            });
            body.push(Inst::Drop {
                value: c0,
                span: span_offset(0),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            module.functions.push(func);

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("  drop %0 at 1:1"));
            // Drop should NOT have a %N:type = prefix
            assert!(!output.contains("%1"));
        });
    }

    #[test]
    fn fmt_function_call() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\nfun helper(x: i32): i32 {}\n");
            let mut module = PixeModule::new();

            // Helper function
            let helper_func = Func {
                name: Symbol::intern("helper"),
                params: vec![(Symbol::intern("x"), Type::I32)],
                ret_ty: Type::I32,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: span_offset(21),
            };
            let helper_id = module.functions.push(helper_func);

            // Main function that calls helper
            let mut main_body = MonoVec::new();
            let c0 = main_body.push(Inst::ConstInt {
                value: 5,
                ty: Type::I32,
                span: span_offset(0),
            });
            let m0 = main_body.push(Inst::Move {
                src: c0,
                ty: Type::I32,
                span: span_offset(0),
            });
            main_body.push(Inst::Call {
                callee: helper_id,
                args: vec![m0],
                ty: Type::I32,
                span: span_offset(0),
            });

            let main_func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body: main_body,
                span: span_offset(0),
            };
            let main_id = module.functions.push(main_func);
            module.exports.push((main_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("call helper[@0](%1)"));
        });
    }

    #[test]
    fn fmt_ret_with_value() {
        with_session(|| {
            let sources = make_sources("fun main(): i32 { 42 }\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            let c0 = body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(19),
            });
            body.push(Inst::Ret {
                value: Some(c0),
                span: span_offset(19),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::I32,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("  ret %0 at"));
        });
    }

    #[test]
    fn fmt_ret_void() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            body.push(Inst::Ret {
                value: None,
                span: span_offset(0),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            module.functions.push(func);

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("  ret at 1:1"));
        });
    }

    #[test]
    fn fmt_multiple_functions() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\nfun helper(): i32 {}\n");
            let mut module = PixeModule::new();

            let main_func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: span_offset(0),
            };
            let main_id = module.functions.push(main_func);
            module.exports.push((main_id, Symbol::intern("main")));

            let helper_func = Func {
                name: Symbol::intern("helper"),
                params: vec![],
                ret_ty: Type::I32,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: span_offset(21),
            };
            module.functions.push(helper_func);

            let output = PixeFmt::new(&module, &sources).format();
            // Should have both functions with a blank line separating them
            assert!(output.contains("export fun main[@0]() -> void:\n"));
            assert!(output.contains("\nfun helper[@1]() -> i32:\n"));
        });
    }

    #[test]
    fn fmt_source_location() {
        with_session(|| {
            let sources = make_sources("fun main(): void {\n  let x: i32 = 42;\n}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            // Offset 34 is the '4' in '42' on line 2, col 16
            body.push(Inst::ConstInt {
                value: 42,
                ty: Type::I32,
                span: span_offset(34),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("at 2:16"));
        });
    }

    #[test]
    fn fmt_pointer_types() {
        with_session(|| {
            let sources = make_sources("fun main(): void {}\n");
            let mut module = PixeModule::new();

            let mut body = MonoVec::new();
            body.push(Inst::ConstPtr {
                data: Symbol::intern("data"),
                ty: Type::Ptr(Box::new(Type::U8)),
                span: span_offset(0),
            });
            body.push(Inst::ConstInt {
                value: 0,
                ty: Type::PtrMut(Box::new(Type::I32)),
                span: span_offset(0),
            });

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body,
                span: span_offset(0),
            };

            module.functions.push(func);

            let output = PixeFmt::new(&module, &sources).format();
            assert!(output.contains("%0:*u8 = const \"data\""));
            assert!(output.contains("%1:*mut i32 = const 0"));
        });
    }
}
