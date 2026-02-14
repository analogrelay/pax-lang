## ADDED Requirements

### Requirement: Function parameter declarations in PIX

The PIX `Func` instruction SHALL support parameter declarations within its body. Each parameter SHALL be represented as a new instruction (e.g., `Param`) carrying the parameter name (`Symbol`) and a type reference (`Ref`). Parameters SHALL appear at the beginning of the function's body `InstRange`, before the function's executable instructions.

#### Scenario: Function with two typed parameters

- **WHEN** source contains `fun add(a: i32, b: i32): i32 { ... }`
- **THEN** the PIX `Func` body begins with two `Param` instructions: `Param { name: "a", ty: Ref::TyI32 }` and `Param { name: "b", ty: Ref::TyI32 }`

#### Scenario: Function with no parameters

- **WHEN** source contains `fun main() { ... }`
- **THEN** the PIX `Func` body contains no `Param` instructions before its executable instructions

### Requirement: Return type annotation in PIX

The PIX `Func` instruction SHALL carry a return type reference (`Ref`). If the source function has no return type annotation, the return type SHALL default to `Ref::TyVoid`.

#### Scenario: Function with explicit return type

- **WHEN** source contains `fun add(a: i32, b: i32): i32 { ... }`
- **THEN** the PIX `Func` instruction carries `ret_ty: Ref::TyI32`

#### Scenario: Function with no return type

- **WHEN** source contains `fun main() { ... }`
- **THEN** the PIX `Func` instruction carries `ret_ty: Ref::TyVoid`

### Requirement: Local slot allocation instruction

PIX SHALL include an `Alloc` instruction for allocating named typed local slots. The `Alloc` instruction SHALL carry the variable name (`Symbol`) and a type reference (`Ref`). It represents the creation of storage for a local variable.

#### Scenario: Alloc for let binding

- **WHEN** source contains `let x: u64 = 42;`
- **THEN** PIX emits an `Alloc { name: "x", ty: Ref::TyU64 }` instruction to create storage for `x`

#### Scenario: Alloc introduces a named slot in scope

- **WHEN** an `Alloc` instruction is emitted for variable `x`
- **THEN** subsequent name references to `x` within the same scope resolve to this slot during evaluation

### Requirement: Move instruction

PIX SHALL include a `Move` instruction that transfers ownership of a value into a destination. The `Move` instruction SHALL carry a destination reference (`Ref` to an `Alloc` slot) and a source reference (`Ref` to the value being moved). For non-Copy types, the source is invalidated after the move. For Copy types, the source remains valid.

#### Scenario: Move value into local slot

- **WHEN** source contains `let x: u64 = 42;`
- **THEN** PIX emits `LitInt(42)`, `Alloc("x", @ty.u64)`, then `Move { dst: %alloc, src: %lit }` to move the value into the slot

#### Scenario: Move used for function argument passing

- **WHEN** a value is passed as an owned argument to a function call
- **THEN** PIX emits a `Move` instruction transferring the value to the call

### Requirement: Copy instruction

PIX SHALL include a `Copy` instruction that produces a copy of a value from a source. The `Copy` instruction SHALL carry a source reference (`Ref`). Copy is valid for Copy types; the source remains valid after the copy.

#### Scenario: Copy from local slot

- **WHEN** a local variable `x` of Copy type `i32` is used in an expression after its binding
- **THEN** PIX emits a `Copy { src: %alloc_x }` instruction to read the value

#### Scenario: Copy preserves source validity

- **WHEN** PIX emits `Copy { src: %0 }` where `%0` is an `Alloc` slot for a Copy type
- **THEN** `%0` remains valid and can be referenced by subsequent instructions

### Requirement: Pointer type construction instructions

PIX SHALL include instructions for constructing raw pointer types, since pointer types cannot be represented by predefined `Ref` constants alone (they wrap another type).

- `TyPtr { pointee: Ref }` — constructs an immutable raw pointer type `*T`
- `TyPtrMut { pointee: Ref }` — constructs a mutable raw pointer type `*mut T`

#### Scenario: Immutable pointer type

- **WHEN** source contains a type annotation `*u8`
- **THEN** PIX emits `TyPtr { pointee: Ref::TyU8 }` to represent the pointer type

#### Scenario: Mutable pointer type

- **WHEN** source contains a type annotation `*mut i32`
- **THEN** PIX emits `TyPtrMut { pointee: Ref::TyI32 }` to represent the pointer type

#### Scenario: Nested pointer type

- **WHEN** source contains a type annotation `**u8`
- **THEN** PIX emits `TyPtr { pointee: Ref::TyU8 }` then `TyPtr { pointee: Ref::Inst(%inner) }` to represent the nested pointer type
