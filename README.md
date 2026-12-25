# lite-launcher

A small keyboard-driven app launcher for Windows, written in Rust on top of the Win32 API (`windows-sys`).

## Features

- Fuzzy search over Start Menu shortcuts and your own aliases
- Inline calculator
- Configurable global hotkey
- The app list updates automatically when the Start Menu changes

## Build

Requires Windows and a [Rust toolchain](https://rustup.rs).

```sh
cargo build --release
```

The executable is written to `target\release\lite-launcher.exe`.

## Usage

Run the executable, then press **Ctrl+Space** (default) to show or hide the window.

| Key | Action |
| --- | --- |
| `Up` / `Down` | Move the selection |
| Mouse wheel | Scroll the list |
| `Enter` | Launch the selected item or copy the calculator result |
| `Esc` | Hide the window |

The window also hides when it loses focus.

### Calculator

Type an expression such as `2+2*10` or `(1+2)^2` and press `Enter` to copy the result. Supported operators: `+ - * / % ^` and parentheses. Both `.` and `,` work as the decimal separator.

Note: unary minus binds tighter than `^`, so `-2^2` evaluates to `4`. Use `-(2^2)` to get `-4`.

### Commands

| Command | Example | Description |
| --- | --- | --- |
| `:bind <hotkey>` | `:bind Alt+Space` | Change the global hotkey |
| `:alias <name>=<target>` | `:alias np=notepad.exe` | Add or update an alias |

Press `Enter` to apply a command.

A hotkey may combine `Ctrl`, `Alt`, `Shift` and `Win` with one of: a letter, a digit, `F1`–`F12`, `Space`, `Tab`, `Enter` or `Esc`.

An alias target is passed to the Windows shell as a single path, so command-line arguments are not supported.

## Configuration

Settings are stored in `%APPDATA%\lite-launcher\config.ini`:

```ini
[general]
hotkey=Ctrl+Space

[aliases]
np=notepad.exe
```
