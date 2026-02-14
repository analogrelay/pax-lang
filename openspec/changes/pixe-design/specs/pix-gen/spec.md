## ADDED Requirements

### Requirement: PixGen lowers function parameter type annotations

PixGen SHALL lower function parameter type annotations from the AST into PIX `Param` instructions within the function's body. Each parameter's type annotation SHALL be converted to the appropriate `Ref` (predefined type constant for primitives, or a type construction instruction for pointer types).

#### Scenario: Function with primitive parameter types

- **WHEN** PixGen encounters `fun add(a: i32, b: i32) -> i32 { ... }`
- **THEN** it emits `Param { name: "a", ty: Ref::TyI32 }` and `Param { name: "b", ty: Ref::TyI32 }` at the start of the function body

#### Scenario: Function with pointer parameter type

- **WHEN** PixGen encounters `fun print(s: *u8) { ... }`
- **THEN** it emits a `TyPtr { pointee: Ref::TyU8 }` instruction, then `Param { name: "s", ty: Ref::Inst(%ptr_type) }`

### Requirement: PixGen lowers return type annotations

PixGen SHALL lower function return type annotations from the AST into the `ret_ty` field of the PIX `Func` instruction. If the function has no return type annotation, `ret_ty` SHALL default to `Ref::TyVoid`. The `ret_ty` value SHALL always be explicitly specified in the `Func` instruction.

#### Scenario: Explicit return type

- **WHEN** PixGen encounters `fun get_value() -> u64 { ... }`
- **THEN** the `Func` instruction carries `ret_ty: Ref::TyU64`

#### Scenario: No return type defaults to void

- **WHEN** PixGen encounters `fun do_stuff() { ... }`
- **THEN** the `Func` instruction carries `ret_ty: Ref::TyVoid`

### Requirement: PixGen lowers let bindings to Alloc/Move

PixGen SHALL lower let binding statements from the AST into a sequence of PIX instructions: the initializer expression is lowered first, then an `Alloc` instruction is emitted for the local slot, then a `Move` instruction transfers the initializer value into the slot.

#### Scenario: Let binding lowering order

- **WHEN** PixGen encounters `let x: i32 = 1 + 2;`
- **THEN** it emits instructions for `1`, `2`, `add`, then `Alloc { name: "x", ty: Ref::TyI32 }`, then `Move { dst: %alloc, src: %add_result }`

### Requirement: PixGen emits Copy for local variable reads

When PixGen encounters a reference to a local variable of a Copy type, it SHALL emit a `Copy` instruction reading from the variable's `Alloc` slot. For non-Copy types, it SHALL emit a `Move` instruction that transfers ownership out of the slot.

#### Scenario: Read of Copy-type local

- **WHEN** PixGen encounters `x + 1` where `x` is a local `i32` variable
- **THEN** it emits `Copy { src: %alloc_x }` to read the value, then `LitInt(1)`, then `Add`

### Requirement: PixGen registers Alloc slots in scope

PixGen SHALL register `Alloc` slots in the current scope so that subsequent name references resolve to the slot. When a `DeclVal` would normally be emitted for a name, PixGen SHALL first check if the name matches a local `Alloc` slot in scope.

#### Scenario: Local variable shadows namespace lookup

- **WHEN** PixGen encounters `let x: i32 = 42;` followed by a reference to `x`
- **THEN** the reference to `x` resolves to the local `Alloc` slot
- **AND** no `DeclVal("x")` instruction is emitted for the reference

## MODIFIED Requirements

### Requirement: Function lowering

PixGen SHALL lower function definitions (`FunDef` AST nodes) into `func` PIX instructions. Functions with parameters SHALL emit `Param` instructions at the start of the function body. Functions with return type annotations SHALL carry the return type in the `Func` instruction's `ret_ty` field. Functions without a return type annotation SHALL default to `Ref::TyVoid`.

#### Scenario: Simple function

- **WHEN** PixGen encounters `fun greet() { ... }`
- **THEN** PIX emits a `func` instruction with `ret_ty: Ref::TyVoid` and a body sub-body containing the block's instructions

#### Scenario: Function with parameters and return type

- **WHEN** PixGen encounters `fun add(a: i32, b: i32) -> i32 { a + b }`
- **THEN** PIX emits a `func` instruction with `ret_ty: Ref::TyI32` and a body beginning with two `Param` instructions followed by the function body instructions

### Requirement: Scope chain during generation

PixGen SHALL maintain a scope chain during AST traversal. The scope chain SHALL consist of scope frames pushed and popped as blocks, functions, and the module container are entered and exited. Scope types SHALL include at minimum:

1. **Namespace scope**: For the module-level container. Declarations are tracked by name (`Symbol`). Currently only functions are namespace-level declarations.
2. **Block scope**: Tracks the current block's contiguous instruction range.
3. **Local binding scope**: Tracks `Alloc` slots by name, mapping to their `Ref` values.

#### Scenario: Scope frames are popped at block end

- **WHEN** PixGen exits a block `{ ... }`
- **THEN** all scope frames pushed within that block are popped

#### Scenario: Let binding is visible within its scope

- **WHEN** `let x: i32 = 5;` appears in a block followed by `x + 1`
- **THEN** the reference to `x` in `x + 1` resolves to the `Alloc` slot for `x`

#### Scenario: Let binding is not visible outside its scope

- **WHEN** `let x: i32 = 5;` appears inside an inner block `{ let x: i32 = 5; }` followed by a reference to `x` in the outer block
- **THEN** the reference to `x` in the outer block does NOT resolve to the inner block's `Alloc` slot
