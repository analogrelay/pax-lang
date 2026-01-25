# Pax Language Design

This document describes the high-level design goals, principles, and objectives for the Pax programming language.

## Vision

Pax is a modern systems programming language designed specifically for **OS/kernel development**. The language aims to provide better ergonomics and developer experience than existing systems languages while maintaining zero-cost abstractions and predictable performance. Pax draws inspiration from Rust, Zig, and C, combining memory safety, powerful compile-time metaprogramming, and low-level control.

## Design Principles

### 1. Zero-Cost Abstractions

High-level language features must compile down to code equivalent to what you would write by hand. If you don't use a feature, you don't pay for it.

- Generic functions monomorphize at compile time
- Inline expansion where beneficial
- No hidden runtime costs (no garbage collection, no implicit allocations)

### 2. Predictable Performance

Code should be easy to reason about in terms of performance:

- No hidden control flow (no exceptions, no implicit conversions)
- Explicit allocation and memory management
- Clear distinction between compile-time and runtime execution
- Ability to inspect generated code at each compilation stage

### 3. Explicit Control Flow

The language favors **explicit** operations over implicit magic:

- No implicit type coercions beyond widening primitives
- Error handling is explicit through `Result` types
- Side effects are visible in the code
- Memory allocation is apparent (no hidden copies)

### 4. Easy to Read

Syntax should be approachable and not overly verbose:

- C-family syntax (braces, semicolons) for familiarity
- Minimal punctuation noise
- Self-documenting code preferred over extensive comments
- Clear, unambiguous syntax

## Language Features

### Type System

- **Static typing** with compile-time type checking
- **Type inference** where types can be unambiguously determined
- **Generics and parametric polymorphism** for code reuse without runtime cost
- **No implicit conversions** (except safe primitive widening)

### Memory Management

The memory management story evolves in phases:

**Phase 1 (Current)**: Manual memory management with runtime safety checks

- Explicit allocation and deallocation
- Runtime bounds checking (like Zig's safety modes)
- Clear debug/release mode distinctions

**Phase 2 (Pre-1.0)**: Ownership and borrow checking

- Compile-time memory safety (like Rust)
- Ownership, borrowing, and lifetimes
- No runtime overhead for memory safety

The goal is to reach Phase 2 while learning from Rust's complexity and finding ways to make the system more approachable.

### Programming Paradigms

Pax is primarily **imperative/procedural** with support for:

- **Generic/parametric programming**: Type parameters and constraints
- Functions as values (where appropriate)
- Pattern matching (planned)
- Minimal object-oriented features (methods on types, no inheritance)

### Error Handling

**Result types** are the primary error handling mechanism:

- No exceptions or stack unwinding
- Errors are values that must be handled explicitly
- `panic` for unrecoverable errors (terminates program)

### Compile-Time Metaprogramming

**Comptime** is a first-class feature inspired by Zig:

- Code marked for compile-time execution runs in the compiler
- Generate types, functions, and data at compile time
- Enables powerful metaprogramming without macros
- Interpreted by the compiler's comptime evaluator

Example (conceptual):

```pax
comptime {
    // This runs at compile time
    let size = calculate_optimal_buffer();
}

let buffer: [u8; size]; // 'size' is known at compile time
```

### Built-in Functions

Built-in compiler primitives are prefixed with `@`:

```pax
fun main() {
    @println("Hello, World");  // Built-in I/O
    let size = @sizeof(i32);    // Compile-time size query
}
```

Built-ins provide:

- Early implementations of primitive operations (I/O, memory operations)
- Compile-time introspection
- Platform-specific functionality
- Compiler directives

### Syntax Design

Pax uses **C-family syntax** for familiarity:

- Braces `{}` for blocks
- Semicolons `;` for statement terminators (may become optional in the future)
- `fun` keyword for function definitions
- Expressions produce values, statements do not

Example:

```pax
fun factorial(n: i32) -> i32 {
    if n <= 1 {
        return 1;
    }
    return n * factorial(n - 1);
}
```

## Target Platforms

Pax is designed to run on:

- **Linux** (primary development platform)
- **macOS** (Darwin)
- **Windows**
- **Embedded systems** (bare-metal, no OS)
- **Operating system kernels**

The language must support:

- Freestanding environments (no standard library)
- Custom memory allocators
- Direct hardware access
- Interrupt handlers and low-level primitives

## Compilation Model

**Ahead-of-time (AOT) compilation** is the primary model:

- Compile to native code via Cranelift backend
- Separate compilation units (modules)
- Link-time optimization available

**Comptime interpretation** runs during compilation:

- Subset of language executed in compiler
- Generate code, types, and constants
- No runtime performance impact

## Comparison to Other Languages

### vs. Rust

- **Simpler**: Easier learning curve, more ergonomic borrow checker (eventually)
- **Comptime**: First-class compile-time execution vs. macro-based metaprogramming
- **Focus**: Specifically optimized for OS/kernel development

### vs. Zig

- **Static typing**: Full compile-time type checking vs. type inference focus
- **Ownership**: Will have ownership/borrowing for memory safety
- **Similar**: Comptime philosophy, explicit control flow, no hidden control flow

### vs. C

- **Memory safety**: Runtime checks now, compile-time safety later
- **Type safety**: Strong static typing prevents many C pitfalls
- **Modern features**: Generics, better error handling, metaprogramming
- **Compatible**: Can interface with C code and libraries

## Evolution Path

The language is evolving in phases:

1. **Current (Experimental)**: Basic syntax, parser, simple type system, manual memory management
2. **Next Steps**: Type inference, generics, PIX IR, basic code generation
3. **Pre-1.0**: Ownership and borrow checking, standard library, tooling
4. **1.0**: Stable language specification, production-ready compiler

Design decisions may change based on experience and feedback. This is an experimental research project.

## Design Non-Goals

What Pax is **not** trying to be:

- **Not a scripting language**: No dynamic typing, no REPL (though comptime is interpreted)
- **Not managed/GC language**: No garbage collection or runtime
- **Not beginner-focused**: Assumes systems programming knowledge
- **Not trying to replace all languages**: Focused on systems/kernel domain
- **Not backward compatible with anything**: Clean slate design

## Future Considerations

Features under consideration for future versions:

- **Pattern matching**: Rich destructuring and control flow
- **Traits/interfaces**: For polymorphism and abstraction
- **Async/await**: For concurrent programming (if needed for domain)
- **Module system**: Packages, versioning, dependencies
- **Inline assembly**: Direct assembly code integration
- **SIMD support**: Vector operations and optimization

These features must align with the core principles and demonstrate value for the target domain before inclusion.
