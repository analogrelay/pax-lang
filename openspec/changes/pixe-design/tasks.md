## 1. Type Annotation Syntax (Parser & AST)

- [x] 1.1 Add type AST node (`TypeExpr` or similar) with variants for primitive types and raw pointer types (`*T`, `*mut T`)
- [x] 1.2 Add tokenizer support for type keywords (`u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64`, `f32`, `f64`, `bool`) and pointer syntax (`*`, `mut`)
- [x] 1.3 Add parser support for type annotations in function parameters (`name: type`)
- [x] 1.4 Add parser support for function return type annotations (`fun name(): type`)
- [x] 1.5 Add parser support for `let name: type = expr;` statements
- [x] 1.6 Update AST `FunDef` to carry typed parameter list and optional return type
- [x] 1.7 Add `LetStmt` AST node with name, type annotation, and initializer expression
- [x] 1.8 Add parser error handling for invalid/unknown type annotations
- [x] 1.9 Write parser unit tests for type annotations on functions and let bindings
- [x] 1.10 Update existing golden test baselines (`PAX_UPDATE_BASELINES=1 cargo test`)

## 2. PIX Extensions for Type Information

- [x] 2.1 Add `Param` instruction to PIX `Inst` enum with `name: Symbol`, `ty: Ref`, and `span: Span`
- [x] 2.2 Add `ret_ty: Ref` field to PIX `Func` instruction (defaulting to `Ref::TyVoid`)
- [x] 2.3 Add `Alloc` instruction to PIX `Inst` enum with `name: Symbol`, `ty: Ref`, and `span: Span` — creates a named typed local slot
- [x] 2.3a Add `Move` instruction to PIX `Inst` enum with `dst: Ref`, `src: Ref`, and `span: Span` — transfers ownership into a slot
- [x] 2.3b Add `Copy` instruction to PIX `Inst` enum with `src: Ref` and `span: Span` — copies a value from a slot (valid for Copy types)
- [x] 2.4 Add `TyPtr { pointee: Ref }` and `TyPtrMut { pointee: Ref }` instructions for raw pointer type construction
- [x] 2.5 Update `Inst::span()` and `Inst::is_error()` for new variants
- [x] 2.6 Update PIX size assertion if needed after adding new variants

## 3. PIX Generation Updates (PixGen)

- [x] 3.1 Update `PixGen::gen_fun` to emit `Param` instructions at the start of function bodies
- [x] 3.2 Update `PixGen::gen_fun` to set `ret_ty` on `Func` instructions from AST return type annotations
- [x] 3.3 Implement `PixGen::gen_let` to lower let bindings to `Alloc` + `Move` instruction sequences (emit `Alloc` for the slot, evaluate the initializer, emit `Move` to transfer the value into the slot)
- [x] 3.4 Implement type annotation lowering — map AST type nodes to PIX `Ref` values (predefined constants for primitives, `TyPtr`/`TyPtrMut` instructions for pointers)
- [x] 3.5 Add local binding scope frame to PixGen scope chain — register `Alloc` slots and resolve local name references via `Copy` instructions
- [x] 3.6 Update PIX text formatter (`PixFmt`) to display new instructions (`Param`, `Alloc`, `Move`, `Copy`, `TyPtr`, `TyPtrMut`, `ret_ty` field)
- [x] 3.7 Write unit tests for PixGen parameter lowering, return type lowering, and let binding lowering (Alloc/Move/Copy sequences)
- [x] 3.8 Add/update PIX snapshot tests for functions with parameters, return types, and let bindings
- [x] 3.9 Update existing PIX golden test baselines for any changed `Func` format

## 4. PIXe IR Foundation

- [x] 4.1 Create `pax/src/pixe/` module with `mod.rs`
- [x] 4.2 Define `pixe::Type` enum — `U8`, `U16`, `U32`, `U64`, `I8`, `I16`, `I32`, `I64`, `F32`, `F64`, `Bool`, `Void`, `Ptr(Box<Type>)`, `PtrMut(Box<Type>)`
- [x] 4.3 Define `pixe::Inst` enum — constants, arithmetic (`add`, `sub`, `mul`, `div`), comparison (`cmp.eq`), logic (`negate`, `bool.not`), function call (`call`), return (`ret`), ownership (`move`, `borrow`, `drop`)
- [x] 4.4 Define `pixe::BorrowKind` enum (`Shared`, `Exclusive`) and lifetime representation
- [x] 4.5 Define `PixeModule` — function table (`MonoVec<Func>` keyed by `Id<Func>`, each containing a per-function instruction stream and signature) and export table (`Id<Func>` → `Symbol` for externally-visible functions)
- [x] 4.6 Add span tracking on all PIXe instructions
- [x] 4.7 Write unit tests for PIXe type and instruction construction

## 5. PIX Evaluator (PIXe Generation)

- [x] 5.1 Create `pax/src/pixe/eval.rs` with evaluator struct accepting `PixStream` and root names, producing `PixeModule`
- [x] 5.2 Implement root discovery — find root function declarations in PIX `DeclStruct` body
- [x] 5.3 Implement reachability traversal — walk from roots, collecting reachable functions into the function table; populate export table for root/exported functions
- [x] 5.4 Implement symbolic name resolution — resolve `DeclVal` to concrete PIXe references (module-level functions and local `Alloc` slot values via `Copy`/`Move`)
- [x] 5.5 Implement type resolution — map PIX type `Ref` values to `pixe::Type` enum values
- [x] 5.6 Implement literal type coercion — `LitInt`/`LitFloat` to annotated type, `LitStr` to `Ptr(U8)`
- [x] 5.7 Implement basic comptime evaluation — constant folding for arithmetic on literal values
- [x] 5.8 Implement ownership operation emission — `move`, `borrow`, `drop` based on scope analysis
- [x] 5.9 Implement lifetime assignment — named lifetimes from scope structure
- [x] 5.10 Implement error handling — unresolved names, missing types, overflow, PIX error instructions
- [x] 5.11 Write unit tests for evaluator: name resolution, type resolution, literal coercion, comptime folding, error cases

## 6. PIXe Text Format

- [x] 6.1 Create `pax/src/pixe/fmt.rs` with PIXe text formatter that renders a `PixeModule`
- [x] 6.2 Implement typed SSA instruction display (`%N:type = op operands`, indexes per-function)
- [x] 6.3 Implement function signature display (`fun @name(params) -> ret_type [lifetimes]:`) with `pub` marker for exported functions
- [x] 6.4 Implement ownership operation display (`move`, `borrow shared/exclusive`, `drop`)
- [x] 6.5 Implement constant display (`const value`)
- [x] 6.6 Implement source location annotations (`at LINE:COL`)
- [x] 6.7 Implement function call display — resolve callee `Id<Func>` to name from function table
- [x] 6.8 Write unit tests for PIXe text format output

## 7. Pipeline Integration

- [x] 7.1 Add `--emit pixe` to `paxc` CLI `OutputKind` enum
- [x] 7.2 Update `pax/src/driver.rs` to run PIX evaluator after PIX generation
- [x] 7.3 Write PIXe output (rendered from `PixeModule`) to `.pixe` file when `--emit pixe` is requested
- [x] 7.4 Add PIXe snapshot tests using `insta` for end-to-end validation
- [x] 7.5 Ensure `cargo test` and `cargo clippy` pass with all changes
- [x] 7.6 Update `docs/ARCHITECTURE.md` to reflect the PIX → PIXe → Codegen pipeline
