use crate::{
    ast::{BlockStmt, CallExpr, Expr, FunDef, Item, Lit, Mod, Stmt},
    codegen::writer::CommentWriter,
    error::ResultExt,
    output::{OutputKind, OutputWriter},
    ErrorKind, Result, Session, Symbol,
};
use cranelift_codegen::{
    ir::{types, AbiParam, Function, InstBuilder, Signature, UserFuncName},
    isa::CallConv,
    settings::{self, Configurable},
    write::decorate_function,
    Context as ClifContext,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule, ObjectProduct};
use std::{collections::HashMap, fmt::Write, path::PathBuf, str::FromStr};
use target_lexicon::Triple;

/// Manages Cranelift code generation state
pub struct CodegenContext<'a> {
    session: &'a Session,
    module: ObjectModule,
    ctx: ClifContext,
    func_ctx: FunctionBuilderContext,
    /// Maps string literal content to its DataId
    string_pool: HashMap<String, DataId>,
    /// Maps builtin function names to their FuncId
    builtins: HashMap<Symbol, FuncId>,
}

impl<'a> CodegenContext<'a> {
    /// Create a new code generation context targeting aarch64-apple-darwin
    pub fn new(session: &'a Session) -> Result<Self> {
        // Create target triple
        let triple = Triple::from_str("aarch64-apple-darwin")
            .map_err(|e| ErrorKind::Codegen.with_detail(format!("Invalid target triple: {}", e)))?;

        // Create ISA with default settings
        let mut flag_builder = settings::builder();
        flag_builder.set("opt_level", "none").map_err(|e| {
            ErrorKind::Codegen.with_detail(format!("Failed to set optimization level: {}", e))
        })?;
        flag_builder.set("is_pic", "true").map_err(|e| {
            ErrorKind::Codegen.with_detail(format!("Failed to set PIC mode: {}", e))
        })?;
        let isa_flags = settings::Flags::new(flag_builder);
        let isa = cranelift_codegen::isa::lookup(triple)
            .map_err(|e| ErrorKind::Codegen.with_detail(format!("ISA lookup failed: {}", e)))?
            .finish(isa_flags)
            .map_err(|e| ErrorKind::Codegen.with_detail(format!("ISA creation failed: {}", e)))?;

        // Create module builder
        let builder =
            ObjectBuilder::new(isa, "pax_module", cranelift_module::default_libcall_names())
                .map_err(|e| {
                    ErrorKind::Codegen.with_detail(format!("Module builder creation failed: {}", e))
                })?;
        let module = ObjectModule::new(builder);

        Ok(Self {
            session,
            module,
            ctx: ClifContext::new(),
            func_ctx: FunctionBuilderContext::new(),
            string_pool: HashMap::new(),
            builtins: HashMap::new(),
        })
    }

    /// Compile a complete Pax module
    pub fn compile_module(mut self, module: &Mod) -> Result<ObjectProduct> {
        for item in &module.items {
            match item {
                Item::Fun(fun_def) => self.compile_function(fun_def)?,
            }
        }

        let product = self.module.finish();

        Ok(product)
    }

    /// Compile a function definition
    fn compile_function(&mut self, fun_def: &FunDef) -> Result<()> {
        let name = fun_def.name.to_string();
        let is_main = name == "main";

        let mut comments = CommentWriter::new();
        comments.global_comment(format!("symbol: {}", name));

        // Build function signature
        let mut sig = Signature::new(CallConv::AppleAarch64);
        if is_main {
            // main returns i32
            sig.returns.push(AbiParam::new(types::I32));
        }
        // All other functions return void (no return values)

        // Declare the function
        let func_id = self
            .module
            .declare_function(&name, Linkage::Export, &sig)
            .map_err(|e| {
                ErrorKind::Codegen
                    .with_detail(format!("Failed to declare function '{}': {}", name, e))
            })?;

        // Create function and build it
        self.ctx.func = Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), sig);

        {
            let mut builder = FunctionBuilder::new(&mut self.ctx.func, &mut self.func_ctx);
            let entry_block = builder.create_block();
            builder.append_block_params_for_function_params(entry_block);
            builder.switch_to_block(entry_block);
            builder.seal_block(entry_block);

            // Compile the function body
            compile_block(
                &mut self.module,
                &mut self.string_pool,
                &mut self.builtins,
                &mut builder,
                &mut comments,
                &fun_def.body,
            )?;

            // For main, return 0; for others, just return
            if is_main {
                let zero = builder.ins().iconst(types::I32, 0);
                builder.ins().return_(&[zero]);
            } else {
                builder.ins().return_(&[]);
            }

            builder.finalize();
        }

        // If we're outputting Cranelift IR, capture it
        if self.session.outputs().enabled(OutputKind::CRANELIFT_IR) {
            let file_name = format!("{}.clif/{}.clif", self.session.outputs().name, name);
            let file = self.session.outputs().create(PathBuf::from(file_name))?;
            write_function_ir(&self.ctx.func, comments, file).wrap(
                ErrorKind::Io,
                format!(
                    "failed to write Cranelift IR for function '{}' to file",
                    name
                ),
            )?;
        }

        // Define the function in the module
        self.module
            .define_function(func_id, &mut self.ctx)
            .map_err(|e| {
                ErrorKind::Codegen
                    .with_detail(format!("Failed to define function '{}': {}", name, e))
            })?;

        self.ctx.clear();
        Ok(())
    }

    /// Get or create a data object for a string literal
    fn get_or_create_string_data(&mut self, content: &str) -> Result<DataId> {
        // Check if we already have this string
        if let Some(&data_id) = self.string_pool.get(content) {
            return Ok(data_id);
        }

        // Create new data object
        let mut data_desc = DataDescription::new();

        // Create null-terminated C string
        let mut bytes = content.as_bytes().to_vec();
        bytes.push(0); // null terminator

        data_desc.define(bytes.into_boxed_slice());

        // Generate a unique name for the string data
        let data_name = format!("str_{}", self.string_pool.len());
        let data_id = self
            .module
            .declare_data(&data_name, Linkage::Local, false, false)
            .map_err(|e| {
                ErrorKind::Codegen.with_detail(format!("Failed to declare string data: {}", e))
            })?;

        self.module.define_data(data_id, &data_desc).map_err(|e| {
            ErrorKind::Codegen.with_detail(format!("Failed to define string data: {}", e))
        })?;

        // Cache it
        self.string_pool.insert(content.to_string(), data_id);

        Ok(data_id)
    }
}

fn write_function_ir(
    func: &Function,
    mut comments: CommentWriter,
    mut file: OutputWriter,
) -> std::fmt::Result {
    writeln!(file, ";; cspell:disable")?;
    writeln!(file, ";; Cranelift IR for function: {}", func.name)?;
    decorate_function(&mut comments, &mut file, func)?;
    Ok(())
}

/// Compile a block of statements
fn compile_block(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    builtins: &mut HashMap<Symbol, FuncId>,
    builder: &mut FunctionBuilder,
    comments: &mut CommentWriter,
    block: &BlockStmt,
) -> Result<()> {
    for stmt in &block.statements {
        compile_stmt(module, string_pool, builtins, builder, comments, stmt)?;
    }
    Ok(())
}

/// Compile a statement
fn compile_stmt(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    builtins: &mut HashMap<Symbol, FuncId>,
    builder: &mut FunctionBuilder,
    comments: &mut CommentWriter,
    stmt: &Stmt,
) -> Result<()> {
    match stmt {
        Stmt::Expr(expr_stmt) => {
            // Evaluate expression and discard result
            compile_expr(
                module,
                string_pool,
                builtins,
                builder,
                comments,
                &expr_stmt.expr,
            )?;
            Ok(())
        }
        Stmt::Block(block_stmt) => {
            compile_block(module, string_pool, builtins, builder, comments, block_stmt)
        }
        Stmt::Let(_) => {
            // TODO: Implement let binding codegen
            Err(crate::ErrorKind::Codegen.with_detail("let bindings not yet supported in codegen"))
        }
    }
}

/// Compile an expression, returning the Cranelift value
fn compile_expr(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    builtins: &mut HashMap<Symbol, FuncId>,
    builder: &mut FunctionBuilder,
    comments: &mut CommentWriter,
    expr: &Expr,
) -> Result<cranelift_codegen::ir::Value> {
    match expr {
        Expr::Lit(lit_expr) => {
            compile_literal(module, string_pool, builder, comments, &lit_expr.value)
        }
        Expr::Call(call_expr) => {
            compile_call(module, string_pool, builtins, builder, comments, call_expr)
        }
        Expr::Name(_) => {
            Err(ErrorKind::Codegen.with_detail("Standalone name expressions are not yet supported"))
        }
        Expr::Bin(_) => {
            Err(ErrorKind::Codegen.with_detail("Binary expressions are not yet supported"))
        }
        Expr::Unary(_) => {
            Err(ErrorKind::Codegen.with_detail("Unary expressions are not yet supported"))
        }
    }
}

/// Compile a literal expression
fn compile_literal(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    builder: &mut FunctionBuilder,
    comments: &mut CommentWriter,
    lit: &Lit,
) -> Result<cranelift_codegen::ir::Value> {
    match lit {
        Lit::Str(sym) => {
            // Get the string content and strip quotes
            let content = sym.to_string();
            let unquoted = content.trim_matches('"');

            // Get or create a data object for this string
            let data_id = get_or_create_string_data(module, string_pool, unquoted)?;

            // Create a global value reference to the string data
            let global_val = module.declare_data_in_func(data_id, builder.func);
            comments.comment_on(global_val, format!("literal: \"{}\"", unquoted));

            // Load the address of the global data
            let ptr = builder.ins().global_value(types::I64, global_val);
            comments.comment_on(ptr, format!("string literal: {}", unquoted));
            Ok(ptr)
        }
        Lit::Int(_) => {
            Err(ErrorKind::Codegen.with_detail("Integer literals are not yet supported"))
        }
        Lit::Float(_) => {
            Err(ErrorKind::Codegen.with_detail("Float literals are not yet supported"))
        }
    }
}

/// Compile a function call expression
fn compile_call(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    builtins: &mut HashMap<Symbol, FuncId>,
    builder: &mut FunctionBuilder,
    comments: &mut CommentWriter,
    call_expr: &CallExpr,
) -> Result<cranelift_codegen::ir::Value> {
    // Check if this is a builtin function call
    if let Expr::Name(name) = &*call_expr.callee {
        let name_str = name.name.to_string();
        if name_str.starts_with('@') {
            return compile_builtin_call(
                module,
                string_pool,
                builtins,
                builder,
                name.name,
                &call_expr.arguments,
                comments,
            );
        }
    }

    Err(ErrorKind::Codegen.with_detail("Only builtin function calls are currently supported"))
}

/// Compile a builtin function call
fn compile_builtin_call(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    builtins: &mut HashMap<Symbol, FuncId>,
    builder: &mut FunctionBuilder,
    builtin_name: Symbol,
    arguments: &[Expr],
    comments: &mut CommentWriter,
) -> Result<cranelift_codegen::ir::Value> {
    let builtin_str = builtin_name.to_string();
    match builtin_str.as_str() {
        "@println" => {
            // Declare __paxrt_println if not already declared
            if !builtins.contains_key(&builtin_name) {
                let mut sig = Signature::new(CallConv::AppleAarch64);
                sig.params.push(AbiParam::new(types::I64)); // const char* parameter
                                                            // void return (no return values)

                let func_id = module
                    .declare_function("__paxrt_println", Linkage::Import, &sig)
                    .map_err(|e| {
                        ErrorKind::Codegen.with_detail(format!(
                            "Failed to declare builtin function '__paxrt_println': {}",
                            e
                        ))
                    })?;

                builtins.insert(builtin_name, func_id);
            }

            let func_id = builtins[&builtin_name];
            let local_func = module.declare_func_in_func(func_id, builder.func);
            comments.comment_on(local_func, format!("builtin: {}", builtin_name));

            // Compile arguments
            if arguments.len() != 1 {
                return Err(ErrorKind::Codegen.with_detail("@println expects exactly 1 argument"));
            }

            let arg_val = compile_expr(
                module,
                string_pool,
                builtins,
                builder,
                comments,
                &arguments[0],
            )?;

            // Call the function
            let _call = builder.ins().call(local_func, &[arg_val]);

            // Since __paxrt_println returns void, we return a dummy value (0)
            // This value won't be used since the call is in an expression statement
            let dummy = builder.ins().iconst(types::I32, 0);
            Ok(dummy)
        }
        _ => {
            Err(ErrorKind::Codegen
                .with_detail(format!("Unknown builtin function: {}", builtin_str)))
        }
    }
}

/// Get or create a data object for a string literal
fn get_or_create_string_data(
    module: &mut ObjectModule,
    string_pool: &mut HashMap<String, DataId>,
    content: &str,
) -> Result<DataId> {
    // Check if we already have this string
    if let Some(&data_id) = string_pool.get(content) {
        return Ok(data_id);
    }

    // Create new data object
    let mut data_desc = DataDescription::new();

    // Create null-terminated C string
    let mut bytes = content.as_bytes().to_vec();
    bytes.push(0); // null terminator

    data_desc.define(bytes.into_boxed_slice());

    // Generate a unique name for the string data
    let data_name = format!("str_{}", string_pool.len());
    let data_id = module
        .declare_data(&data_name, Linkage::Local, false, false)
        .map_err(|e| {
            ErrorKind::Codegen.with_detail(format!("Failed to declare string data: {}", e))
        })?;

    module.define_data(data_id, &data_desc).map_err(|e| {
        ErrorKind::Codegen.with_detail(format!("Failed to define string data: {}", e))
    })?;

    // Cache it
    string_pool.insert(content.to_string(), data_id);

    Ok(data_id)
}
