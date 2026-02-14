## ADDED Requirements

### Requirement: Type annotation syntax on function parameters

Function parameters SHALL use `name: type` syntax to specify their type. The colon SHALL appear immediately after the parameter name, followed by the type. Multiple parameters SHALL be separated by commas.

#### Scenario: Function with typed parameters

- **WHEN** source contains `fun add(a: i32, b: i32) { ... }`
- **THEN** the parser produces a function AST node with two parameters, each carrying the name and type annotation
- **AND** the parameter types are represented as AST type nodes for `i32`

#### Scenario: Function with no parameters

- **WHEN** source contains `fun main() { ... }`
- **THEN** the parser produces a function AST node with an empty parameter list
- **AND** this remains valid (no type annotation required when there are no parameters)

### Requirement: Return type annotation on functions

Function definitions SHALL support an optional return type annotation using `fun main(): type { ... }` syntax. If omitted, the return type defaults to `void`.

#### Scenario: Function with explicit return type

- **WHEN** source contains `fun add(a: i32, b: i32): i32 { ... }`
- **THEN** the parser produces a function AST node with return type `i32`

#### Scenario: Function with no return type annotation

- **WHEN** source contains `fun main() { ... }`
- **THEN** the parser produces a function AST node with return type `void` (explicit in the AST).

### Requirement: Type annotation on let bindings

Let bindings SHALL use `let name: type = expr;` syntax. The type annotation is required (no type inference in this phase). Let bindings SHALL introduce a local variable in the current scope.

#### Scenario: Let binding with integer type

- **WHEN** source contains `let x: u64 = 42;`
- **THEN** the parser produces a let statement AST node with name `x`, type `u64`, and initializer expression `42`

#### Scenario: Let binding with pointer type

- **WHEN** source contains `let ptr: *u8 = get_string();`
- **THEN** the parser produces a let statement AST node with name `ptr`, type `*u8`, and a call expression initializer

### Requirement: Supported primitive types

The type annotation system SHALL support the following primitive types:

- Unsigned integers: `u8`, `u16`, `u32`, `u64`
- Signed integers: `i8`, `i16`, `i32`, `i64`
- Floating point: `f32`, `f64`
- Boolean: `bool`

These types SHALL be recognized as keywords or built-in type names by the parser.

#### Scenario: All primitive integer types are valid

- **WHEN** source contains parameters typed as `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64`
- **THEN** the parser accepts all of them as valid type annotations

#### Scenario: Float types are valid

- **WHEN** source contains parameters typed as `f32` and `f64`
- **THEN** the parser accepts both as valid type annotations

#### Scenario: Bool type is valid

- **WHEN** source contains a parameter typed as `bool`
- **THEN** the parser accepts it as a valid type annotation

### Requirement: Raw pointer types

The type annotation system SHALL support raw pointer types using `*Type` for immutable raw pointers and `*mut Type` for mutable raw pointers, where `Type` is any supported type (including other pointer types for nested pointers).

#### Scenario: Immutable raw pointer

- **WHEN** source contains `let s: *u8 = ...;`
- **THEN** the parser produces a type node representing an immutable raw pointer to `u8`

#### Scenario: Mutable raw pointer

- **WHEN** source contains `let p: *mut i32 = ...;`
- **THEN** the parser produces a type node representing a mutable raw pointer to `i32`

#### Scenario: Nested pointer type

- **WHEN** source contains `let pp: **u8 = ...;`
- **THEN** the parser produces a type node representing an immutable raw pointer to an immutable raw pointer to `u8`

### Requirement: AST representation of types

Type annotations SHALL be represented in the AST as a dedicated type node (e.g., `TypeExpr` or `TypeAnnotation`). This node SHALL have variants for each supported type form: primitive types, and pointer types (with mutability and pointee type).

#### Scenario: AST type node for primitive

- **WHEN** the parser parses the type annotation `i32`
- **THEN** it produces a type AST node representing the primitive type `i32`

#### Scenario: AST type node for pointer

- **WHEN** the parser parses the type annotation `*mut f64`
- **THEN** it produces a type AST node representing a mutable raw pointer with pointee type `f64`

### Requirement: Invalid type annotations produce errors

When the parser encounters an unrecognized type name in a type annotation position, it SHALL produce a parse error with the span of the invalid type token.

#### Scenario: Unknown type name

- **WHEN** source contains `let x: Foo = ...;` and `Foo` is not a recognized type
- **THEN** the parser produces an error indicating an unknown type at the span of `Foo`
