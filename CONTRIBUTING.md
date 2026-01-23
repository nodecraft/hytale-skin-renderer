# Contributing to Hytale Skin Renderer

Thank you for your interest in contributing to the Hytale Skin Renderer! We welcome contributions from the community.

## Table of Contents

- [Code of Conduct](#code-of-conduct)
- [Getting Started](#getting-started)
- [Development Setup](#development-setup)
- [Development Guidelines](#development-guidelines)
- [Submitting Changes](#submitting-changes)
- [Reporting Bugs](#reporting-bugs)
- [Suggesting Enhancements](#suggesting-enhancements)

## Code of Conduct

This project adheres to a Code of Conduct that all contributors are expected to follow. Please read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before contributing.

## Getting Started

1. Fork the repository on GitHub
2. Clone your fork locally
3. Create a new branch for your changes
4. Make your changes
5. Test your changes
6. Submit a pull request

## Development Setup

### Prerequisites

- Rust 1.70 or later (2021 edition)
- FFmpeg (for GIF and WebM encoding)
- Git

### Building from Source

```bash
# Clone your fork
git clone https://github.com/YOUR_USERNAME/hytale-skin-renderer.git
cd hytale-skin-renderer

# Build the project
cargo build

# Run tests
cargo test

# Build with GPU support (optional)
cargo build --features gpu
```

### Running the CLI

```bash
# Run the CLI tool
cargo run -- --help

# Example: render a still image
cargo run -- --pipeline body --output test.png
```

### Project Structure

Please familiarize yourself with the project structure documented in `AGENTS.md`:

- `src/` - Core library modules
- `src/renderer/` - Rendering engine submodules
- `tests/` - Test suites
- `docs/` - Additional documentation
- `assets/` - Protected game assets (not included in repository)
- `references/` - Third-party reference code (not included in repository)

## Development Guidelines

### Code Style

- Follow Rust standard conventions
- Use `rustfmt` for code formatting (4-space indentation)
- Use `clippy` for linting and best practices
- Run `cargo fmt` before committing
- Run `cargo clippy` and address warnings

```bash
# Format code
cargo fmt

# Run clippy
cargo clippy -- -D warnings
```

### Naming Conventions

- `snake_case` for modules, functions, variables, and files
- `CamelCase` for types, traits, and enums
- `SCREAMING_SNAKE_CASE` for constants

### Documentation

- Add doc comments (`///`) for public APIs
- Include examples in doc comments where appropriate
- Keep module-level documentation concise
- Update relevant documentation in `docs/` when adding features

### Testing

- Write tests for new functionality
- Ensure all tests pass before submitting a PR
- Add integration tests for major features
- Keep test fixtures in `tests/fixtures/`

```bash
# Run all tests
cargo test

# Run specific test suite
cargo test --test integration
cargo test --test geometry_tests
```

### Commit Messages

We follow the [Conventional Commits](https://www.conventionalcommits.org/) specification:

```
<type>: <description>

[optional body]

[optional footer]
```

**Types:**
- `feat:` - New feature
- `fix:` - Bug fix
- `docs:` - Documentation changes
- `style:` - Code style changes (formatting, no logic changes)
- `refactor:` - Code refactoring
- `perf:` - Performance improvements
- `test:` - Adding or updating tests
- `chore:` - Maintenance tasks
- `ci:` - CI/CD changes
- `wip:` - Work in progress (use sparingly)

**Examples:**
```bash
git commit -m "feat: add perspective camera support"
git commit -m "fix: correct depth buffer calculation in rasterizer"
git commit -m "docs: update readme with new camera presets"
git commit -m "refactor: simplify tint gradient lookup logic"
```

**Skip CI:**
Add `[ci skip]` or `[skip ci]` to skip CI workflows for documentation-only changes:
```bash
git commit -m "docs: fix typo in readme [ci skip]"
```

## Submitting Changes

### Pull Request Process

1. **Update Documentation**: Ensure relevant documentation is updated
2. **Add Tests**: Include tests for new functionality
3. **Run Tests**: Verify all tests pass locally
4. **Update CHANGELOG**: Add entry to `CHANGELOG.md` under "Unreleased"
5. **Create PR**: Submit a pull request with a clear description

### Pull Request Guidelines

- **Title**: Use conventional commit format (e.g., `feat: add webm export`)
- **Description**: Clearly describe what changes were made and why
- **Link Issues**: Reference any related issues using `#issue_number`
- **Screenshots**: Include before/after screenshots for visual changes
- **Breaking Changes**: Clearly mark any breaking changes

### PR Template

```markdown
## Description
Brief description of changes

## Type of Change
- [ ] Bug fix
- [ ] New feature
- [ ] Breaking change
- [ ] Documentation update

## Testing
- [ ] All tests pass locally
- [ ] Added new tests for new functionality

## Screenshots (if applicable)
Before/after screenshots or example renders

## Checklist
- [ ] Code follows project style guidelines
- [ ] Documentation updated
- [ ] CHANGELOG.md updated
- [ ] Tests added/updated
```

## Reporting Bugs

### Before Submitting a Bug Report

- Check the [issue tracker](https://github.com/nodecraft/hytale-skin-renderer/issues) for existing reports
- Try the latest version to see if the bug still exists
- Collect information about the bug

### Bug Report Template

```markdown
**Describe the bug**
A clear description of what the bug is.

**To Reproduce**
Steps to reproduce the behavior:
1. Run command '...'
2. With arguments '...'
3. See error

**Expected behavior**
What you expected to happen.

**Actual behavior**
What actually happened.

**Environment:**
- OS: [e.g., Windows 11, Ubuntu 22.04, macOS 14]
- Rust version: [e.g., 1.75.0]
- Project version: [e.g., 0.1.0]

**Additional context**
Any other relevant information (logs, screenshots, etc.)
```

## Suggesting Enhancements

We welcome enhancement suggestions! Please submit them as GitHub issues with:

- Clear description of the enhancement
- Use cases and benefits
- Possible implementation approach (if you have ideas)
- Any potential drawbacks or concerns

### Enhancement Template

```markdown
**Feature Description**
Clear description of the proposed feature.

**Use Case**
Why is this feature needed? What problem does it solve?

**Proposed Solution**
How should this feature work?

**Alternatives Considered**
Other approaches you've considered.

**Additional Context**
Screenshots, mockups, or examples.
```

## Adding New Cosmetic Categories

If you're adding support for a new cosmetic category, please refer to the detailed guide in `docs/ADDING_COSMETICS.md`.

## Code Review Process

1. **Automated Checks**: CI workflows must pass (build, tests, clippy)
2. **Manual Review**: Maintainers will review your code
3. **Feedback**: Address any feedback or requested changes
4. **Approval**: Once approved, your PR will be merged

## Additional Resources

- [TECHNICAL_DOC.md](docs/TECHNICAL_DOC.md) - Technical architecture documentation
- [ADDING_COSMETICS.md](docs/ADDING_COSMETICS.md) - Guide for adding cosmetics
- [AGENTS.md](AGENTS.md) - Repository guidelines and structure
- [Rust Book](https://doc.rust-lang.org/book/) - Learning Rust
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) - API design

## Questions?

If you have questions that aren't covered in this guide:

- Open a [GitHub Discussion](https://github.com/nodecraft/hytale-skin-renderer/discussions)
- Check existing issues and pull requests
- Reach out to maintainers

## License

By contributing to this project, you agree that your contributions will be licensed under the MIT License.

Thank you for contributing to Hytale Skin Renderer!
