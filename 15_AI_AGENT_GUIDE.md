# 15. AI Agent Guide

## 15.1 Welcome

Welcome to the DevForge Rust Edition project! This guide will help you understand how to work on this project effectively.

## 15.2 First Steps

### Step 1: Read Context Files

**ALWAYS** read these files first (in order):

1. `PROJECT_CONTEXT.md` - Master context
2. `01_PROBLEM_STATEMENT.md` - Problem
3. `02_SRS.md` - Requirements
4. `03_ARCHITECTURE.md` - Architecture
5. `06_IMPROVEMENTS.md` - What to fix
6. `07_ROADMAP.md` - Current phase
7. Relevant module spec from `08_MODULE_SPECS/`
8. `12_CHANGELOG.md` - Recent changes
9. `13_DECISIONS_LOG.md` - Decisions made

### Step 2: Understand Current State

Check `PROJECT_CONTEXT.md` section 9 for:
- Current status
- Current phase
- Recent changes
- Next steps
- Blockers

### Step 3: Check Module Status

Check the relevant module spec for:
- Which components are done
- Which are in progress
- Which are not started

## 15.3 Working on the Project

### Before Making Changes

1. **Understand the requirement**: Read the SRS for the feature
2. **Understand the design**: Read the module spec
3. **Check decisions**: Read ADRs for relevant decisions
4. **Check recent changes**: Read changelog for context

### Making Changes

1. **Follow Rust idioms**: Use cargo fmt, clippy
2. **Write tests**: Unit tests for new code
3. **Document decisions**: Add ADR if architectural
4. **Update context**: Follow context update protocol

### After Making Changes

1. **Run tests**: `cargo test`
2. **Run linter**: `cargo clippy`
3. **Format code**: `cargo fmt`
4. **Update changelog**: Add entry
5. **Update module spec**: Check off completed items
6. **Update PROJECT_CONTEXT.md**: Update current state

## 15.4 Common Tasks

### Adding a New Feature

1. Check SRS for requirement
2. Check module spec for design
3. Implement in Rust
4. Add Tauri command
5. Implement frontend
6. Write tests
7. Update context files

### Fixing a Bug

1. Reproduce the bug
2. Find root cause
3. Fix in Rust
4. Add regression test
5. Update changelog

### Adding a Dependency

1. Check if really needed
2. Add to Cargo.toml
3. Document in 04_TECH_STACK.md
4. Add ADR if significant

### Refactoring

1. Ensure tests pass before
2. Make changes incrementally
3. Ensure tests pass after
4. Update module specs if design changes
5. Add ADR if architectural

## 15.5 Code Style

### Rust

```rust
// Use rustfmt defaults
// Use clippy lints
// Document public APIs with rustdoc

/// Brief description.
///
/// Detailed description if needed.
///
/// # Arguments
/// * `arg` - Description
///
/// # Returns
/// Description of return value
///
/// # Errors
/// When this function can fail
pub fn example(arg: &str) -> Result<String> {
    // Implementation
}
```

### TypeScript

```typescript
// Use Prettier defaults
// Use ESLint
// Document with JSDoc

/**
 * Brief description.
 *
 * @param arg - Description
 * @returns Description
 */
export function example(arg: string): string {
    // Implementation
}
```

## 15.6 Testing

### Running Tests

```bash
# Rust tests
cargo test

# Frontend tests
npm test

# Linting
cargo clippy
cargo fmt --check
npm run lint
```

### Writing Tests

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_example() {
        // Arrange
        let input = "test";
        
        // Act
        let result = example(input);
        
        // Assert
        assert_eq!(result, "expected");
    }
}
```

## 15.7 Git Workflow

### Branch Naming
- `feature/description` - New features
- `fix/description` - Bug fixes
- `refactor/description` - Refactoring
- `docs/description` - Documentation

### Commit Messages
```
type(scope): description

[optional body]

[optional footer]
```

Types: feat, fix, refactor, docs, test, chore

### Before Committing
1. Run tests
2. Run linter
3. Format code
4. Update context files
5. Review changes

## 15.8 Getting Help

### When Stuck

1. Check module specs for design
2. Check ADRs for decisions
3. Check original project for reference
4. Check Rust/Tauri docs
5. Ask the user

### Resources

- Rust Book: https://doc.rust-lang.org/book/
- Tauri Docs: https://tauri.app/
- Tokio Docs: https://tokio.rs/
- Serde Docs: https://serde.rs/

## 15.9 Common Pitfalls

### Pitfall 1: Translating TS Patterns Directly
**Problem**: Trying to write Rust like TypeScript
**Solution**: Learn Rust idioms, use ownership/borrowing

### Pitfall 2: Ignoring Error Handling
**Problem**: Using unwrap() everywhere
**Solution**: Use Result<T, E> and ? operator

### Pitfall 3: Blocking the Async Runtime
**Problem**: Running sync code in async context
**Solution**: Use tokio::task::spawn_blocking

### Pitfall 4: Not Updating Context
**Problem**: Making changes without updating .md files
**Solution**: Follow context update protocol

### Pitfall 5: Hardcoding Windows Paths
**Problem**: Using C:\ paths directly
**Solution**: Use dirs crate and PathBuf

## 15.10 Success Checklist

Before considering work complete:

- [ ] Code compiles (`cargo build`)
- [ ] Tests pass (`cargo test`)
- [ ] No clippy warnings (`cargo clippy`)
- [ ] Code formatted (`cargo fmt`)
- [ ] Context files updated
- [ ] Module spec status updated
- [ ] Changelog entry added
- [ ] ADR added (if architectural decision)
- [ ] Documentation updated (if API changed)

## 15.11 Emergency Procedures

### If Build Fails

1. Check error message
2. Check dependencies (Cargo.toml)
3. Check Rust version (`rustc --version`)
4. Clean and rebuild (`cargo clean && cargo build`)

### If Tests Fail

1. Run specific test (`cargo test test_name`)
2. Check test output
3. Debug with `dbg!()` macro
4. Check for flaky tests

### If Context is Out of Sync

1. Read all context files
2. Compare with actual code
3. Update context to match code
4. Document discrepancies

## 15.12 Final Notes

- **Quality over speed**: Take time to do it right
- **Document everything**: Future you (or AI) will thank you
- **Test thoroughly**: Bugs in Rust are rare but possible
- **Ask when unsure**: Better to ask than guess
- **Keep it simple**: Don't over-engineer

Welcome to the team! Let's build something great.