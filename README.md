<p align="center"><img src="docs/assets/banner.png" alt="ritsuryo: Japanese statutory periods and taxes for Rust and the browser, compiled from proved Lean 4 code" width="880"></p>
<p align="center"><strong>Proved Japanese statutory computation, in Rust and the browser</strong></p>
<p align="center"><a href="https://crates.io/crates/ritsuryo"><img src="https://img.shields.io/crates/v/ritsuryo" alt="crates.io"></a> <a href="https://github.com/conao3/rust-ritsuryo/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-ritsuryo/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-ritsuryo" alt="License: Apache-2.0"></a> <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-edition%202024-orange" alt="Rust edition 2024"></a> <a href="lean/lean-toolchain"><img src="https://img.shields.io/badge/Lean-v4.37.1-blue" alt="Lean v4.37.1"></a> <a href="https://github.com/conao3/rust-ritsuryo/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-ritsuryo?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#quick-start">Quick start</a> | <a href="#browser-app">Browser app</a> | <a href="#capabilities">Capabilities</a> | <a href="#license">License</a></p>
<h1>ritsuryo</h1>

Japanese statutory deadlines and tax calculations involve subtle rules for month-end truncation, public holiday rollovers, progressive income brackets, and qualified invoice rounding that easily drift across hand-coded implementations. `ritsuryo` compiles proved Lean 4 models of Japanese civil-law periods, income tax, invoice tax, and appeal deadlines into both a native Rust crate and a browser WebAssembly app.

## Quick start

Add the Rust library from crates.io (`0.1.2`):

```bash
cargo add ritsuryo
```

Run the interactive browser app locally on `http://localhost:8080` or build the WebAssembly bundle (`ritsuryo-wasm` is workspace-local with `publish = false`):

```bash
# Serve the live web app on localhost:8080
nix run github:conao3/rust-ritsuryo

# Build the static WebAssembly web bundle
nix build .#web
```

Try the hosted version online at [conao3.github.io/rust-ritsuryo](https://conao3.github.io/rust-ritsuryo/).

## Browser app

The WebAssembly frontend executes the same proved calculation core directly in the browser with zero server round-trips.

<table>
  <tr>
    <td align="center">
      <img src="images/income-tax.png" alt="Income tax calculator in ritsuryo" width="280"><br>
      <sub>Income tax</sub>
    </td>
    <td align="center">
      <img src="images/invoice-tax.png" alt="Qualified invoice tax calculator in ritsuryo" width="280"><br>
      <sub>Invoice tax</sub>
    </td>
    <td align="center">
      <img src="images/appeal-deadline.png" alt="Appeal deadline calculator in ritsuryo" width="280"><br>
      <sub>Appeal deadline</sub>
    </td>
  </tr>
</table>

## Capabilities

- **Civil-law statutory periods**: Computes start dates, month-end rules, and holiday rollovers under Japanese civil-law period provisions.
- **Income tax calculation**: Evaluates Japanese statutory income tax schedules using proved arithmetic definitions.
- **Qualified invoice tax**: Calculates consumption tax amounts under Japan's qualified invoice system.
- **Appeal deadlines**: Determines statutory filing deadlines for administrative and judicial appeals.
- **Shared Rust and WebAssembly targets**: Compiles a single Lean 4 proved core to native Rust (`ritsuryo`) and browser WebAssembly (`ritsuryo-wasm`).

## License

Licensed under the [Apache License, Version 2.0](LICENSE). Copyright `conao3`.
